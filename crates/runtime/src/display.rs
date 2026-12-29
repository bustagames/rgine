use crate::Viewport;
use anyhow::{Context, Result, ensure};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Cameras that one scene can draw.
pub const MAX_CAMERAS: usize = 8;

/// Keeps a scene readable on displays that are wider than its layout.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlayArea {
    /// The widest shape of the area, as width and height. `[9, 16]` keeps a
    /// portrait scene portrait. A narrower display shows the scene on all of it.
    pub max_aspect: [f32; 2],
    /// PNG asset that repeats over the rest of the display, which is black without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
    /// Height of one repetition as a fraction of the display's height.
    #[serde(default = "pattern_size")]
    pub pattern_size: f32,
}

fn pattern_size() -> f32 {
    0.25
}

impl PlayArea {
    pub(crate) fn validate(&self) -> Result<()> {
        let [width, height] = self.max_aspect;
        ensure!(
            width > 0. && height > 0. && (0.1..=10.).contains(&(width / height)),
            "play_area: max_aspect needs a positive width and height with a ratio from 0.1 to 10"
        );
        ensure!(
            (0.01..=4.).contains(&self.pattern_size),
            "play_area: pattern_size must be in [0.01,4]"
        );
        Ok(())
    }

    /// The centred part of a display that the scene uses.
    pub fn region(&self, display: Viewport) -> Region {
        let [width, height] = self.max_aspect.map(f64::from);
        let widest = (f64::from(display.height) * width / height).round() as u32;
        let width = widest.clamp(1, display.width.max(1));
        let left = (display.width - width.min(display.width)) / 2;
        Region::new(display, [left, 0], [width, display.height])
    }
}

/// A part of a display, with the insets that reach into it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    pub left: u32,
    pub top: u32,
    pub viewport: Viewport,
}

impl Region {
    fn new(display: Viewport, [left, top]: [u32; 2], [width, height]: [u32; 2]) -> Self {
        let [t, r, b, l] = display.insets;
        Self {
            left,
            top,
            viewport: Viewport {
                width,
                height,
                insets: [
                    t.saturating_sub(top).min(height),
                    (left + width + r).saturating_sub(display.width).min(width),
                    (top + height + b)
                        .saturating_sub(display.height)
                        .min(height),
                    l.saturating_sub(left).min(width),
                ],
            },
        }
    }
}

impl From<Viewport> for Region {
    fn from(viewport: Viewport) -> Self {
        Self {
            left: 0,
            top: 0,
            viewport,
        }
    }
}

/// How a camera draws. A camera without one uses the style of its scene.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum ViewStyle {
    /// Low resolution, enlarged by whole numbers without filtering.
    Pixel {
        width: u32,
        height: u32,
        lock: PixelLock,
    },
    /// The full resolution of the display.
    Realistic {},
}

impl ViewStyle {
    fn grid(self) -> Option<PixelGrid> {
        match self {
            Self::Pixel {
                width,
                height,
                lock,
            } => Some(PixelGrid {
                width,
                height,
                lock,
            }),
            Self::Realistic {} => None,
        }
    }
}

/// One view of a scene. Cameras draw in list order, each over the ones before.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Camera {
    pub id: String,
    /// The main camera follows the player or the script's `camera`, and sets
    /// `event.viewport`. It draws sprites, tiles and particles. The first
    /// camera is the main one if none is marked.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub main: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view_style: Option<ViewStyle>,
    /// Left, top, width and height as fractions of the display.
    #[serde(default = "whole")]
    pub area: [f32; 4],
    /// World x, y, z, yaw and pitch in degrees. The script can replace it in
    /// `cameras`. A camera without a pose looks where the main camera does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pose: Option<[f64; 5]>,
    /// Vertical field of view in degrees. Defaults to that of the scene.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vertical_fov: Option<f32>,
    /// Makes the camera orthographic: distance does not change the size of things.
    /// The value is the height of its view in world units. A fitted camera sets its
    /// own height.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orthographic_height: Option<f32>,
    /// Keeps a box of the world, or a rectangle of the sprites, inside an element of
    /// the HUD on every screen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit: Option<crate::CameraFit>,
    /// Whether it draws the 3D world. Without it, the main camera shows the
    /// cameras behind it wherever it has no sprite.
    #[serde(default = "yes")]
    pub world: bool,
}

fn whole() -> [f32; 4] {
    [0., 0., 1., 1.]
}

fn yes() -> bool {
    true
}

/// A camera with its style resolved from the scene and the project.
#[derive(Clone, Debug)]
pub struct SceneView {
    pub id: String,
    pub main: bool,
    pub grid: Option<PixelGrid>,
    pub area: [f32; 4],
    pub pose: Option<[f64; 5]>,
    pub vertical_fov: Option<f32>,
    pub orthographic_height: Option<f32>,
    pub fit: Option<crate::CameraFit>,
    pub world: bool,
    play_area: Option<PlayArea>,
}

impl SceneView {
    pub(crate) fn resolve(
        project: Option<PixelGrid>,
        scene: Option<ViewStyle>,
        cameras: &[Camera],
        play_area: Option<&PlayArea>,
    ) -> Result<Vec<Self>> {
        let default = scene.map_or(project, ViewStyle::grid);
        let positive = |grid: Option<PixelGrid>| {
            ensure!(
                grid.is_none_or(|grid| grid.width > 0 && grid.height > 0),
                "pixel dimensions must be positive"
            );
            Ok(())
        };
        positive(default)?;
        if cameras.is_empty() {
            return Ok(vec![Self {
                id: "main".into(),
                main: true,
                grid: default,
                area: whole(),
                pose: None,
                vertical_fov: None,
                orthographic_height: None,
                fit: None,
                world: true,
                play_area: play_area.cloned(),
            }]);
        }
        ensure!(
            cameras.len() <= MAX_CAMERAS,
            "a scene can have at most {MAX_CAMERAS} cameras"
        );
        let mut ids = BTreeSet::new();
        ensure!(
            cameras.iter().filter(|camera| camera.main).count() <= 1,
            "only one camera can be the main camera"
        );
        let main = cameras.iter().position(|camera| camera.main).unwrap_or(0);
        let mut views = Vec::with_capacity(cameras.len());
        for (index, camera) in cameras.iter().enumerate() {
            let id = &camera.id;
            ensure!(
                crate::project::valid_id(id) && ids.insert(id),
                "camera {id} needs a valid and unique ID"
            );
            let [x, y, width, height] = camera.area;
            ensure!(
                x >= 0.
                    && y >= 0.
                    && width > 0.
                    && height > 0.
                    && x + width <= 1.0001
                    && y + height <= 1.0001,
                "camera {id}: area must be inside the display, with fractions from 0 to 1"
            );
            let main = index == main;
            ensure!(
                camera.pose.is_none_or(|pose| valid_pose(&pose))
                    && !(main && camera.pose.is_some()),
                "camera {id}: a pose needs five finite numbers with a pitch within 90 degrees, and the main camera takes its pose from the player or script"
            );
            ensure!(
                camera
                    .vertical_fov
                    .is_none_or(|fov| (1.0..=150.0).contains(&fov)),
                "camera {id}: vertical_fov must be in [1,150] degrees"
            );
            ensure!(
                camera
                    .orthographic_height
                    .is_none_or(|height| (0.001..=1.0e6).contains(&height)),
                "camera {id}: orthographic_height must be in [0.001,1000000] world units"
            );
            ensure!(
                camera.orthographic_height.is_none() || camera.vertical_fov.is_none(),
                "camera {id}: vertical_fov does not apply to an orthographic camera"
            );
            if let Some(fit) = &camera.fit {
                ensure!(
                    crate::project::valid_id(&fit.area),
                    "camera {id}: fit needs the name of a camera area"
                );
                fit.target()
                    .validate()
                    .and_then(|()| check_fit(fit.target(), main, camera.world))
                    .with_context(|| format!("camera {id}"))?;
            }
            ensure!(
                main || camera.world,
                "camera {id}: only the main camera can leave out the world"
            );
            let grid = camera.view_style.map_or(default, ViewStyle::grid);
            positive(grid)?;
            views.push(Self {
                id: id.clone(),
                main,
                grid,
                area: camera.area,
                pose: camera.pose,
                vertical_fov: camera.vertical_fov,
                orthographic_height: camera.orthographic_height,
                fit: camera.fit.clone(),
                world: camera.world,
                play_area: play_area.cloned(),
            });
        }
        Ok(views)
    }

    /// Where this camera draws on a surface, and at which resolution.
    pub fn layout(&self, display: Viewport) -> Presentation {
        let play = self
            .play_area
            .as_ref()
            .map_or(display.into(), |area| area.region(display));
        let surface = play.viewport;
        let span = |size: u32, start: f32, length: f32| {
            let at = |v: f64| (f64::from(size) * v).round().clamp(0., f64::from(size)) as u32;
            let (start, length) = (f64::from(start), f64::from(length));
            let first = at(start).min(size.saturating_sub(1));
            (first, at(start + length).saturating_sub(first).max(1))
        };
        let [x, y, w, h] = self.area;
        let (left, width) = span(surface.width, x, w);
        let (top, height) = span(surface.height, y, h);
        let region = Region::new(surface, [left, top], [width, height]).viewport;
        let mut layout = self.grid.map_or(
            Presentation {
                viewport: region,
                scale: 1.,
                left: 0,
                top: 0,
            },
            |grid| grid.layout(region),
        );
        layout.left += play.left + left;
        layout.top += play.top + top;
        layout
    }
}

/// Whether a camera draws what it is asked to fit.
pub(crate) fn check_fit(target: crate::FitTarget, main: bool, world: bool) -> Result<()> {
    ensure!(
        main || target.rect.is_none(),
        "only the main camera draws sprites, so only it can fit a rect"
    );
    ensure!(
        world || target.volume.is_none(),
        "a camera without the world cannot fit a box"
    );
    Ok(())
}

pub(crate) fn valid_pose(pose: &[f64; 5]) -> bool {
    pose.iter().all(|&n| (n as f32).is_finite()) && pose[4].abs() < 90.
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PixelGrid {
    pub width: u32,
    pub height: u32,
    pub lock: PixelLock,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum PixelLock {
    Width,
    Height,
    Fit,
    Expand,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Presentation {
    pub viewport: Viewport,
    pub scale: f64,
    pub left: u32,
    pub top: u32,
}

impl PixelGrid {
    /// A whole number of physical pixels per texel, except if even 1x won't fit.
    pub fn layout(self, surface: Viewport) -> Presentation {
        let sx = f64::from(surface.width) / f64::from(self.width);
        let sy = f64::from(surface.height) / f64::from(self.height);
        let ratio = match self.lock {
            PixelLock::Width => sx,
            PixelLock::Height => sy,
            PixelLock::Fit | PixelLock::Expand => sx.min(sy),
        };
        let scale = if ratio >= 1. { ratio.floor() } else { ratio };
        let axis = |size: u32, base: u32, free: bool, start: u32, end: u32| {
            let logical = if free {
                ((f64::from(size) / scale).floor() as u32).max(1)
            } else {
                base
            };
            let spare = size.saturating_sub((f64::from(logical) * scale).round() as u32);
            let offset = spare / 2;
            let inset = |n: u32| (f64::from(n) / scale).ceil() as u32;
            let first = inset(start.saturating_sub(offset)).min(logical - 1);
            let last = inset(end.saturating_sub(spare - offset)).min(logical - first - 1);
            (logical, offset, first, last)
        };
        let [t, r, b, l] = surface.insets;
        let (width, left, l, r) = axis(
            surface.width,
            self.width,
            matches!(self.lock, PixelLock::Height | PixelLock::Expand),
            l,
            r,
        );
        let (height, top, t, b) = axis(
            surface.height,
            self.height,
            matches!(self.lock, PixelLock::Width | PixelLock::Expand),
            t,
            b,
        );
        Presentation {
            viewport: Viewport {
                width,
                height,
                insets: [t, r, b, l],
            },
            scale,
            left,
            top,
        }
    }
}

/// Enlarges the HUD with the screen. Without it, one authored pixel of a HUD is
/// one logical pixel of the display on every screen.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UiScale {
    /// The screen that the HUD was designed for, in logical pixels. The HUD has
    /// its authored size there.
    pub width: u32,
    pub height: u32,
    pub lock: UiLock,
    /// The scale never goes below this. Defaults to 0.25.
    #[serde(default = "smallest_ui")]
    pub min: f32,
    /// The scale never goes above this. Defaults to 4.
    #[serde(default = "largest_ui")]
    pub max: f32,
}

/// What the HUD's scale follows.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum UiLock {
    Width,
    Height,
    /// The smaller of both ratios, so the whole design fits.
    Fit,
    /// The shorter side of each, so turning a phone keeps the scale.
    Short,
}

const UI_SCALES: std::ops::RangeInclusive<f32> = 0.25..=4.;

fn smallest_ui() -> f32 {
    *UI_SCALES.start()
}

fn largest_ui() -> f32 {
    *UI_SCALES.end()
}

impl UiScale {
    pub(crate) fn validate(self) -> Result<()> {
        ensure!(
            self.width > 0 && self.height > 0,
            "game.toml: ui_scale width and height must be positive"
        );
        ensure!(
            UI_SCALES.contains(&self.min) && UI_SCALES.contains(&self.max) && self.min <= self.max,
            "game.toml: ui_scale min and max must be in [0.25,4], with min up to max"
        );
        Ok(())
    }

    /// The scale on a screen of this size in logical pixels.
    pub fn factor(self, width: f32, height: f32) -> f32 {
        let (base_width, base_height) = (self.width as f32, self.height as f32);
        let (x, y) = (width / base_width, height / base_height);
        let ratio = match self.lock {
            UiLock::Width => x,
            UiLock::Height => y,
            UiLock::Fit => x.min(y),
            UiLock::Short => width.min(height) / base_width.min(base_height),
        };
        ratio.clamp(self.min, self.max)
    }
}

#[cfg(test)]
mod tests {
    use super::{PlayArea, SceneView, UiLock, UiScale};
    use crate::Viewport;

    #[test]
    fn a_play_area_narrows_only_wider_displays() {
        let area: PlayArea = serde_json::from_str(r#"{"max_aspect":[9,16]}"#).unwrap();
        area.validate().unwrap();
        let place = |width, height, insets| {
            let region = area.region(Viewport {
                width,
                height,
                insets,
            });
            let view = region.viewport;
            (
                [region.left, region.top, view.width, view.height],
                view.insets,
            )
        };
        assert_eq!(place(1600, 900, [0; 4]), ([547, 0, 506, 900], [0; 4]));
        // Insets beside the area do not reach into it.
        assert_eq!(
            place(1600, 900, [10, 60, 20, 550]),
            ([547, 0, 506, 900], [10, 0, 20, 3])
        );
        for (width, height) in [(900, 1600), (390, 844), (1, 1)] {
            let insets = if width > 1 { [40, 0, 30, 0] } else { [0; 4] };
            assert_eq!(
                place(width, height, insets),
                ([0, 0, width, height], insets)
            );
        }
        // A camera's own area is a part of the play area.
        let cameras = serde_json::from_str::<Vec<super::Camera>>(
            r#"[{"id":"main"},{"id":"corner","area":[0.5,0.5,0.5,0.5]}]"#,
        )
        .unwrap();
        let views = SceneView::resolve(None, None, &cameras, Some(&area)).unwrap();
        let corner = views[1].layout(Viewport {
            width: 1600,
            height: 900,
            insets: [0; 4],
        });
        assert_eq!([corner.left, corner.top], [800, 450]);
        assert_eq!([corner.viewport.width, corner.viewport.height], [253, 450]);
    }

    #[test]
    fn a_play_area_rejects_unusable_shapes() {
        for settings in [
            r#"{"max_aspect":[0,16]}"#,
            r#"{"max_aspect":[9,-16]}"#,
            r#"{"max_aspect":[1,100]}"#,
            r#"{"max_aspect":[9,16],"pattern_size":0}"#,
        ] {
            let area: PlayArea = serde_json::from_str(settings).unwrap();
            assert!(area.validate().is_err(), "{settings}");
        }
    }

    fn scale(lock: UiLock, width: f32, height: f32) -> f32 {
        let design = UiScale {
            width: 400,
            height: 800,
            lock,
            min: 0.5,
            max: 2.,
        };
        design.validate().unwrap();
        design.factor(width, height)
    }

    #[test]
    fn ui_scale_follows_the_locked_sides_within_its_limits() {
        assert_eq!(scale(UiLock::Width, 600., 800.), 1.5);
        assert_eq!(scale(UiLock::Height, 600., 1000.), 1.25);
        assert_eq!(scale(UiLock::Fit, 600., 1000.), 1.25);
        assert_eq!(scale(UiLock::Short, 500., 900.), 1.25);
        assert_eq!(scale(UiLock::Short, 900., 500.), 1.25);
        assert_eq!(scale(UiLock::Fit, 100., 100.), 0.5);
        assert_eq!(scale(UiLock::Fit, 4000., 8000.), 2.);
    }

    #[test]
    fn ui_scale_rejects_unusable_settings() {
        let read = |limits: &str| {
            let source = format!("{{\"width\":400,\"height\":800,\"lock\":\"fit\"{limits}}}");
            serde_json::from_str::<UiScale>(&source).unwrap().validate()
        };
        assert!(read("").is_ok());
        assert!(read(",\"min\":2,\"max\":1").is_err());
        assert!(read(",\"max\":9").is_err());
    }
}
