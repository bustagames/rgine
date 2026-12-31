//! Presentation-only button feedback. Hit rectangles stay at their authored size.
use crate::ui_layout::{HudLayout, HudRect, PlacedHudNode, inside};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Effect {
    Scale,
    Tint,
    None,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Button {
    effect: Effect,
    sound: Option<String>,
}

impl Button {
    pub(crate) fn read(tag: &str, attrs: &BTreeMap<String, String>) -> Option<Self> {
        (tag == "button" || attrs.contains_key("data-button")).then(|| {
            let effect = match attrs.get("data-button-feedback").map(String::as_str) {
                Some("none") => Effect::None,
                Some("tint") => Effect::Tint,
                _ => Effect::Scale,
            };
            let sound = match attrs.get("data-button-sound").map(String::as_str) {
                Some("none") => None,
                Some(id) => Some(id.into()),
                None => Some("default".into()),
            };
            Self { effect, sound }
        })
    }

    pub(crate) fn sound(&self) -> Option<String> {
        self.sound.clone()
    }
}

#[derive(Default)]
pub(crate) struct Feedback {
    hover: Option<String>,
    contacts: BTreeMap<u32, (String, bool, u64)>,
    animations: BTreeMap<String, Animation>,
}

struct Animation {
    from: f32,
    target: f32,
    start: u64,
    duration: u64,
    pulse: bool,
}

impl Animation {
    fn value(&self, tick: u64) -> f32 {
        let elapsed = tick.saturating_sub(self.start);
        if self.pulse && elapsed >= 3 {
            let t = ((elapsed - 3) as f32 / 6.).min(1.);
            return -1. + (self.target + 1.) * t;
        }
        let t = (elapsed as f32 / self.duration as f32).min(1.);
        let end = if self.pulse { -1. } else { self.target };
        self.from + (end - self.from) * t
    }
}

impl Feedback {
    pub(crate) fn hover(&mut self, node: Option<&PlacedHudNode>, tick: u64) {
        let next = node
            .filter(|node| node.button.is_some())
            .map(|node| node.id.clone());
        if self.hover != next {
            let old = std::mem::replace(&mut self.hover, next);
            for id in old.into_iter().chain(self.hover.clone()) {
                self.update(&id, tick, 8, false);
            }
        }
    }

    fn update(&mut self, id: &str, tick: u64, duration: u64, pulse: bool) {
        let target = if self
            .contacts
            .values()
            .any(|(node, inside, _)| node == id && *inside)
        {
            -1.
        } else if self.hover.as_deref() == Some(id) {
            1.
        } else {
            0.
        };
        if self.animations.len() >= 128 && !self.animations.contains_key(id) {
            return;
        }
        let from = self.animations.get(id).map_or(0., |a| a.value(tick));
        self.animations.insert(
            id.into(),
            Animation {
                from,
                target,
                start: tick,
                duration,
                pulse,
            },
        );
    }

    pub(crate) fn down(&mut self, id: u32, node: &PlacedHudNode, tick: u64) {
        if node.button.is_some() {
            self.contacts.insert(id, (node.id.clone(), true, tick));
            self.update(&node.id, tick, 14, false);
        }
    }

    pub(crate) fn drag(
        &mut self,
        id: u32,
        node: Option<&PlacedHudNode>,
        [x, y]: [f32; 2],
        tick: u64,
    ) {
        if let Some((name, was_inside, _)) = self.contacts.get_mut(&id) {
            let inside = node.is_some_and(|node| node.hit(x, y));
            if *was_inside != inside {
                *was_inside = inside;
                let name = name.clone();
                self.update(&name, tick, 14, false);
            }
        }
    }

    pub(crate) fn up(&mut self, id: u32, clicked: bool, tick: u64) {
        if let Some((name, _, down)) = self.contacts.remove(&id) {
            let quick = clicked && tick.saturating_sub(down) < 10;
            self.update(&name, tick, if quick { 3 } else { 14 }, quick);
        }
    }

    pub(crate) fn tap(&mut self, id: &str, tick: u64) {
        self.update(id, tick, 3, true);
    }

    pub(crate) fn apply(&mut self, layout: &mut HudLayout, tick: u64) {
        let nodes = &layout.nodes;
        self.animations.retain(|id, a| {
            (a.target != 0. || tick.saturating_sub(a.start) <= a.duration.max(9))
                && nodes.iter().any(|node| &node.id == id)
        });
        for (id, animation) in &self.animations {
            let Some(node) = layout.nodes.iter().find(|node| &node.id == id) else {
                continue;
            };
            let Some(button) = &node.button else { continue };
            let value = animation.value(tick);
            let pivot = [
                node.rect.x + node.rect.width / 2.,
                node.rect.y + node.rect.height / 2.,
            ];
            let (scale, tint) = match button.effect {
                Effect::Scale => (1. + value * if value < 0. { 0.08 } else { 0.04 }, 1.),
                Effect::Tint => (1., 1. + value * if value < 0. { 0.25 } else { 0.14 }),
                Effect::None => continue,
            };
            let transform = |rect: &mut HudRect| {
                rect.x = pivot[0] + (rect.x - pivot[0]) * scale;
                rect.y = pivot[1] + (rect.y - pivot[1]) * scale;
                rect.width *= scale;
                rect.height *= scale;
            };
            for node in layout
                .nodes
                .iter_mut()
                .filter(|node| node.id == *id || inside(&node.id, id))
            {
                transform(&mut node.rect);
                if let Some(size) = &mut node.font_size {
                    *size *= scale;
                }
                if let Some(shadow) = &mut node.shadow {
                    shadow.offset = shadow.offset.map(|v| v * scale);
                }
                for color in [&mut node.background, &mut node.color, &mut node.color_end]
                    .into_iter()
                    .flatten()
                {
                    tint_color(color, tint);
                }
                for (_, color) in &mut node.runs {
                    tint_color(color, tint);
                }
                node.image_tint *= tint;
            }
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(range) = layout.button_paint.get(id) {
                for item in &mut std::sync::Arc::make_mut(&mut layout.paint)[range.clone()] {
                    let [a, b, c, d, e, f] = item.matrix;
                    item.matrix = [
                        a * scale,
                        b * scale,
                        c * scale,
                        d * scale,
                        pivot[0] + (e - pivot[0]) * scale,
                        pivot[1] + (f - pivot[1]) * scale,
                    ];
                    item.tint *= tint;
                }
            }
        }
    }
}

fn tint_color(color: &mut [f32; 4], amount: f32) {
    for channel in &mut color[..3] {
        *channel = (*channel * amount).min(1.);
    }
}

/// A short synthesized UI tick, encoded as mono PCM for the native mixer.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn click_wav() -> &'static [u8] {
    use std::sync::OnceLock;
    static CLICK: OnceLock<Vec<u8>> = OnceLock::new();
    CLICK.get_or_init(|| {
        const RATE: u32 = 24_000;
        const SAMPLES: u32 = 720;
        let mut wav = Vec::with_capacity(44 + SAMPLES as usize * 2);
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + SAMPLES * 2).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        wav.extend_from_slice(&RATE.to_le_bytes());
        wav.extend_from_slice(&(RATE * 2).to_le_bytes());
        wav.extend_from_slice(b"\x02\0\x10\0data");
        wav.extend_from_slice(&(SAMPLES * 2).to_le_bytes());
        for i in 0..SAMPLES {
            let phase = i as f32 / SAMPLES as f32;
            let wave = (std::f32::consts::TAU * (35. * phase - 9. * phase * phase)).sin();
            let sample = (wave * (1. - phase).powi(4) * 4800.) as i16;
            wav.extend_from_slice(&sample.to_le_bytes());
        }
        wav
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_layout::{HudPointerRouter, MOUSE};
    use rgine_runtime::{Pointer, PointerPhase};

    #[test]
    fn synthesized_click_plays_in_the_native_mixer() -> anyhow::Result<()> {
        let mut mixer = rgine_runtime::AudioMixer::new(24_000, 2)?;
        mixer.play_wav(click_wav(), 1., 0.)?;
        assert_eq!(mixer.active_voices(), 1);
        Ok(())
    }

    #[test]
    fn button_feedback_uses_the_original_hit_box_and_plays_once() {
        let rect = HudRect {
            x: 10.,
            y: 10.,
            width: 100.,
            height: 50.,
        };
        let mut node = PlacedHudNode::empty("button".into(), rect);
        node.action = Some("go".into());
        node.button = Button::read("button", &BTreeMap::new());
        let layout = HudLayout {
            nodes: vec![node],
            ..HudLayout::default()
        };
        let mut router = HudPointerRouter::default();
        let event = |router: &mut HudPointerRouter, id, phase, x, tick| {
            router.route_at(
                Some(&layout),
                Pointer {
                    id,
                    phase,
                    x,
                    y: 30.,
                },
                id == MOUSE,
                tick,
            )
        };
        let width = |router: &mut HudPointerRouter, tick| {
            let mut drawn = layout.clone();
            router.show_feedback(&mut drawn, tick);
            drawn.nodes[0].rect.width
        };
        event(&mut router, MOUSE, PointerPhase::Move, 11., 0);
        assert!(width(&mut router, 8) > 100.);
        let down = event(&mut router, MOUSE, PointerPhase::Down, 11., 8);
        assert!(down.action.is_none() && down.sound.is_none());
        assert!(width(&mut router, 22) < 100.);
        let up = event(&mut router, MOUSE, PointerPhase::Up, 11., 22);
        assert_eq!(up.action.as_deref(), Some("go"));
        assert_eq!(up.sound.as_deref(), Some("default"));
        assert!(width(&mut router, 26) > width(&mut router, 22));
        router.clear();

        event(&mut router, 2, PointerPhase::Down, 70., 40);
        event(&mut router, 2, PointerPhase::Move, 2., 55);
        assert!(width(&mut router, 60) < 100.);
        assert_eq!(width(&mut router, 70), 100.);
        let outside = event(&mut router, 2, PointerPhase::Up, 2., 70);
        assert!(outside.sound.is_none() && outside.action.is_none());
        event(&mut router, 3, PointerPhase::Down, 60., 80);
        let tap = event(&mut router, 3, PointerPhase::Up, 60., 81);
        assert_eq!(tap.sound.as_deref(), Some("default"));
        assert!(width(&mut router, 84) < 100.);
        assert_eq!(width(&mut router, 91), 100.);
    }
}
