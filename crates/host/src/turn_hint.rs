//! Asks the player of a phone to turn it when a scene opens that needs the
//! other orientation. The web player has the same picture in `turn-hint.js`.
use crate::{
    platform::Display,
    ui_flow::{BoxShape, Fill, Matrix, Paint, Shape},
    ui_layout::{HudLayout, HudRect},
};
use rgine_runtime::Orientation;
use std::{
    f32::consts::{FRAC_PI_2, PI},
    sync::Arc,
    time::{Duration, Instant},
};

/// The screen turns and the sensors answer before the hint decides.
const SETTLE: Duration = Duration::from_millis(500);
/// A screen that did not turn by now belongs to a shared or fixed display.
const PATIENCE: Duration = Duration::from_secs(3);
const SHOWN: Duration = Duration::from_secs(4);
/// The phone in the picture turns once in this time.
const CYCLE: f32 = 1.8;

const YELLOW: [f32; 4] = [1., 0.82, 0.18, 1.];
const WHITE: [f32; 4] = [1.; 4];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Off,
    /// The scene opened. Keeps whether the display had the other shape then.
    Waiting {
        since: Instant,
        settled: Option<Instant>,
        other: bool,
    },
    Showing {
        since: Instant,
        /// Quarters clockwise that turn the picture upright for the player.
        turn: u8,
    },
}

#[derive(Debug)]
pub(crate) struct TurnHint {
    wanted: Orientation,
    step: Step,
}

impl Default for TurnHint {
    fn default() -> Self {
        Self {
            wanted: Orientation::Dynamic,
            step: Step::Off,
        }
    }
}

impl TurnHint {
    /// `turn` counts the quarters clockwise that would turn the screen upright
    /// for the player, if the device knows how it is held.
    pub fn follow(
        &mut self,
        wanted: Orientation,
        display: Display,
        turn: Option<u8>,
        now: Instant,
    ) {
        let [width, height] = [display.viewport.width, display.viewport.height];
        let fits = match wanted {
            Orientation::Dynamic => true,
            Orientation::Landscape => width >= height,
            Orientation::Portrait => height >= width,
        };
        if self.wanted != wanted {
            self.wanted = wanted;
            self.step = if wanted == Orientation::Dynamic {
                Step::Off
            } else {
                Step::Waiting {
                    since: now,
                    settled: None,
                    other: !fits,
                }
            };
        }
        match &mut self.step {
            Step::Off => {}
            Step::Waiting {
                since,
                settled,
                other,
            } => {
                if !fits {
                    *settled = None;
                    if now.duration_since(*since) > PATIENCE {
                        self.step = Step::Off;
                    }
                    return;
                }
                if now.duration_since(*settled.get_or_insert(now)) < SETTLE {
                    return;
                }
                // Without a sensor, the player still holds the device as before.
                // Android and iOS turn an upright phone to the left.
                let guess = match (*other, wanted) {
                    (false, _) => 0,
                    (true, Orientation::Portrait) => 1,
                    (true, _) => 3,
                };
                let turn = turn.unwrap_or(guess);
                self.step = if turn % 2 == 1 {
                    Step::Showing { since: now, turn }
                } else {
                    Step::Off
                };
            }
            Step::Showing { since, turn: shown } => {
                let turned = turn.is_some_and(|turn| turn % 2 == 0);
                if turned || !fits || now.duration_since(*since) > SHOWN {
                    self.step = Step::Off;
                } else if let Some(turn) = turn {
                    *shown = turn;
                }
            }
        }
    }

    /// Whether it needs to know how the device is held.
    pub fn waits(&self) -> bool {
        self.step != Step::Off
    }

    pub fn shows(&self) -> bool {
        matches!(self.step, Step::Showing { .. })
    }

    pub fn dismiss(&mut self) {
        self.step = Step::Off;
    }

    pub fn layout(&self, display: Display, now: Instant) -> Option<HudLayout> {
        let Step::Showing { since, turn } = self.step else {
            return None;
        };
        let seconds = now.duration_since(since).as_secs_f32();
        Some(HudLayout {
            paint: Arc::new(picture(self.wanted, turn, seconds, display)),
            ..Default::default()
        })
    }
}

/// A turning phone between two yellow arrows.
fn picture(wanted: Orientation, turn: u8, seconds: f32, display: Display) -> Vec<Paint> {
    let [width, height] = [display.viewport.width, display.viewport.height].map(|side| side as f32);
    let shade = BoxShape {
        rect: HudRect {
            x: 0.,
            y: 0.,
            width,
            height,
        },
        radius: 0.,
        border: [0.; 4],
        border_color: [0.; 4],
        fill: Fill::Color([0.05, 0.06, 0.12, 0.82]),
    };
    let mut paint = vec![Paint {
        matrix: [1., 0., 0., 1., 0., 0.],
        opacity: 1.,
        tint: 1.,
        clip: None,
        shape: Shape::Box(shade),
    }];
    // The picture is 200 units wide.
    let unit = display.hud_scale.min(width.min(height) * 0.8 / 200.);
    let around = |angle: f32| -> Matrix {
        let (sin, cos) = angle.sin_cos();
        [cos, sin, -sin, cos, width / 2., height / 2.]
            .map(|part| if part.abs() < 1e-6 { 0. } else { part })
    };
    // In the picture's own frame, the arrows go to the right for one quarter
    // clockwise and to the left for three.
    let side = if turn == 1 { 1. } else { -1. };
    let upright = around(f32::from(turn) * FRAC_PI_2);
    let rect = |x: f32, y: f32, width: f32, height: f32| HudRect {
        x: x * unit,
        y: y * unit,
        width: width * unit,
        height: height * unit,
    };
    // Clips are upright on the screen, and so is every quarter turn.
    let on_screen = |area: HudRect| {
        let [a, b, c, d, e, f] = upright;
        let place = |x: f32, y: f32| [a * x + c * y + e, b * x + d * y + f];
        let from = place(area.x, area.y);
        let to = place(area.x + area.width, area.y + area.height);
        HudRect {
            x: from[0].min(to[0]),
            y: from[1].min(to[1]),
            width: (from[0] - to[0]).abs(),
            height: (from[1] - to[1]).abs(),
        }
    };
    let solid = |rect: HudRect, radius: f32, border: f32, color, fill| BoxShape {
        rect,
        radius: radius * unit,
        border: [border * unit; 4],
        border_color: color,
        fill: Fill::Color(fill),
    };
    const RADIUS: f32 = 88.;
    const THICK: f32 = 9.;
    const HEAD: f32 = 17.;
    for half in [1., -1.] {
        // A quarter of a ring, from the top to one side or from the bottom to
        // the other.
        let quarter = |x: f32, y: f32| rect(x.min(0.), y.min(0.), x.abs(), y.abs());
        let reach = RADIUS + THICK;
        paint.push(Paint {
            matrix: upright,
            opacity: 1.,
            tint: 1.,
            clip: Some(on_screen(quarter(side * half * reach, -half * reach))),
            shape: Shape::Box(solid(
                rect(-RADIUS, -RADIUS, 2. * RADIUS, 2. * RADIUS),
                RADIUS,
                THICK,
                YELLOW,
                [0.; 4],
            )),
        });
        // Its head is half of a square that stands on a corner.
        let at = [side * half * (RADIUS - THICK / 2.), 0.];
        let edge = HEAD * std::f32::consts::SQRT_2;
        let (sin, cos) = (PI / 4.).sin_cos();
        let [a, b, c, d, e, f] = upright;
        let [x, y] = at.map(|part| part * unit);
        let turned = [
            a * cos + c * sin,
            b * cos + d * sin,
            c * cos - a * sin,
            d * cos - b * sin,
            a * x + c * y + e,
            b * x + d * y + f,
        ];
        let head = rect(
            at[0] - HEAD,
            if half > 0. { 0. } else { -HEAD },
            2. * HEAD,
            HEAD,
        );
        paint.push(Paint {
            matrix: turned,
            opacity: 1.,
            tint: 1.,
            clip: Some(on_screen(head)),
            shape: Shape::Box(solid(
                rect(-edge / 2., -edge / 2., edge, edge),
                0.,
                0.,
                [0.; 4],
                YELLOW,
            )),
        });
    }
    // The phone rests, turns and rests again.
    let part = ((seconds % CYCLE) / CYCLE * 2. - 0.4).clamp(0., 1.);
    let part = part * part * (3. - 2. * part);
    let start = if wanted == Orientation::Portrait {
        FRAC_PI_2
    } else {
        0.
    };
    let angle = f32::from(turn) * FRAC_PI_2 + start + side * part * FRAC_PI_2;
    let matrix = around(angle);
    for shape in [
        solid(
            rect(-31., -56., 62., 112.),
            11.,
            5.,
            WHITE,
            [0.14, 0.17, 0.3, 1.],
        ),
        solid(rect(-9., 43., 18., 3.), 1.5, 0., [0.; 4], WHITE),
    ] {
        paint.push(Paint {
            matrix,
            opacity: 1.,
            tint: 1.,
            clip: None,
            shape: Shape::Box(shape),
        });
    }
    paint
}

#[cfg(test)]
mod tests {
    use super::*;
    use rgine_runtime::Viewport;

    const WIDE: Display = display(800, 400);
    const TALL: Display = display(400, 800);

    const fn display(width: u32, height: u32) -> Display {
        Display {
            viewport: Viewport {
                width,
                height,
                insets: [0; 4],
            },
            hud_scale: 1.,
        }
    }

    /// Open a landscape scene and report each 100 ms whether the hint shows.
    fn open(before: Display, turn: impl Fn(u32) -> Option<u8>) -> Vec<bool> {
        let mut hint = TurnHint::default();
        let start = Instant::now();
        hint.follow(Orientation::Dynamic, before, turn(0), start);
        assert!(!hint.waits());
        (0..60)
            .map(|step| {
                let now = start + Duration::from_millis(100) * step;
                let display = if step < 3 { before } else { WIDE };
                hint.follow(Orientation::Landscape, display, turn(step), now);
                assert_eq!(hint.layout(display, now).is_some(), hint.shows());
                hint.shows()
            })
            .collect()
    }

    #[test]
    fn the_hint_shows_until_the_phone_is_turned() {
        // It waits for the screen, and the first answer belongs to the old side.
        let seen = open(TALL, |step| Some(if step < 4 { 0 } else { 3 }));
        assert_eq!(seen.iter().position(|shown| *shown), Some(8));
        assert_eq!(seen.iter().filter(|shown| **shown).count(), 41);
        let seen = open(TALL, |step| {
            Some(if (4..20).contains(&step) { 3 } else { 0 })
        });
        assert_eq!(seen.iter().rposition(|shown| *shown), Some(19));
        // The phone is already held right.
        assert!(!open(WIDE, |_| Some(0)).contains(&true));
        assert!(!open(TALL, |_| Some(2)).contains(&true));
    }

    #[test]
    fn a_device_without_a_sensor_uses_the_display_of_the_scene_before() {
        assert_eq!(
            open(TALL, |_| None).iter().filter(|shown| **shown).count(),
            41
        );
        assert!(!open(WIDE, |_| None).contains(&true));
    }

    #[test]
    fn scenes_of_the_same_game_do_not_repeat_the_hint() {
        let mut hint = TurnHint::default();
        let mut now = Instant::now();
        let mut follow = |hint: &mut TurnHint, wanted, display, millis| {
            now += Duration::from_millis(millis);
            hint.follow(wanted, display, Some(3), now);
        };
        follow(&mut hint, Orientation::Landscape, WIDE, 0);
        follow(&mut hint, Orientation::Landscape, WIDE, 600);
        assert!(hint.shows());
        hint.dismiss();
        for _ in 0..20 {
            follow(&mut hint, Orientation::Landscape, WIDE, 600);
            assert!(!hint.waits());
        }
        // A display that cannot turn never shows it.
        follow(&mut hint, Orientation::Portrait, WIDE, 0);
        follow(&mut hint, Orientation::Portrait, WIDE, 3100);
        assert!(!hint.waits());
    }

    #[test]
    fn the_picture_stays_on_the_screen() {
        for turn in [1, 3] {
            for seconds in [0., 0.8, 1.7] {
                let paint = picture(Orientation::Landscape, turn, seconds, WIDE);
                assert_eq!(paint.len(), 7);
                for item in &paint {
                    assert!(item.matrix.iter().all(|part| part.is_finite()));
                    if let Some(clip) = item.clip {
                        assert!(clip.width > 0. && clip.height > 0.);
                        assert_eq!(
                            clip.within(HudRect {
                                x: 0.,
                                y: 0.,
                                width: 800.,
                                height: 400.
                            }),
                            clip
                        );
                    }
                }
            }
        }
    }
}
