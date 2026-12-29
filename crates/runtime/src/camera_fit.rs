//! Cameras that move until a part of the world fills an area of the HUD.
//!
//! The HUD's layout decides where the area is, so it differs on every screen. The
//! host measures it and the session places the camera. A box in the world needs the
//! direction of the camera and gives its position. Sprites need a scale and an offset.
use crate::{Scene, SceneView, Viewport};
use anyhow::{Result, ensure};
use glam::{DVec2, DVec3, Vec3};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Distance from a camera to the nearest thing that it draws.
pub const CAMERA_NEAR: f32 = 0.05;
/// Distance to the farthest thing that it draws, unless a fitted box needs more.
pub const CAMERA_FAR: f32 = 500.;
/// Named areas that one HUD can report.
pub const MAX_CAMERA_AREAS: usize = 32;

/// Rectangles by name, as left, top, width and height in fractions of the display.
pub type CameraAreas = BTreeMap<String, [f32; 4]>;

/// Moves a camera so that a part of the world fits a HUD element, as large as
/// possible and centred in it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CameraFit {
    /// Name of the HUD element with this `data-camera-area`. Until the HUD shows
    /// one, the camera uses its whole view inside the safe area.
    pub area: String,
    /// Box in the world. The camera keeps its yaw and pitch. A perspective camera
    /// changes its position, and an orthographic one its position and height.
    #[serde(default, rename = "box", skip_serializing_if = "Option::is_none")]
    pub volume: Option<FitBox>,
    /// Left, top, width and height in the pixels of the main camera's sprites. Its
    /// sprites, tiles, particles and 2D lights are moved and scaled together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rect: Option<[f32; 4]>,
}

/// A box with sides along the world axes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FitBox {
    pub center: [f32; 3],
    pub size: [f32; 3],
}

/// What a game shows in a camera's area instead of what the scene declares.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FitTarget {
    #[serde(default, rename = "box")]
    pub volume: Option<FitBox>,
    #[serde(default)]
    pub rect: Option<[f32; 4]>,
}

impl FitTarget {
    pub(crate) fn validate(&self) -> Result<()> {
        ensure!(
            self.volume.is_some() || self.rect.is_some(),
            "a camera fit needs a box, a rect or both"
        );
        if let Some(FitBox { center, size }) = self.volume {
            ensure!(
                center.iter().all(|n| n.abs() <= 1.0e6)
                    && size.iter().all(|n| (0. ..=1.0e6).contains(n))
                    && size.iter().filter(|&&n| n > 0.).count() >= 2,
                "a box needs a center and size within 1000000, and a size above 0 on at least two axes"
            );
        }
        if let Some([x, y, width, height]) = self.rect {
            ensure!(
                x.abs() <= 1.0e6
                    && y.abs() <= 1.0e6
                    && (1.0e-3..=1.0e6).contains(&width)
                    && (1.0e-3..=1.0e6).contains(&height),
                "a rect needs a left and top within 1000000 and a width and height from 0.001 to 1000000"
            );
        }
        Ok(())
    }
}

impl CameraFit {
    pub(crate) fn target(&self) -> FitTarget {
        FitTarget {
            volume: self.volume,
            rect: self.rect,
        }
    }
}

pub(crate) fn validate_areas(areas: &CameraAreas) -> Result<()> {
    ensure!(
        areas.len() <= MAX_CAMERA_AREAS,
        "more than {MAX_CAMERA_AREAS} camera areas"
    );
    for (name, area) in areas {
        ensure!(crate::project::valid_id(name), "invalid camera area {name}");
        ensure!(
            area.iter().all(|n| n.abs() <= 100.) && area[2] > 0. && area[3] > 0.,
            "camera area {name} needs a left, top, width and height in fractions of the display"
        );
    }
    Ok(())
}

/// Scales and moves the 2D layer of the main camera: `place * scale + offset` is the
/// place in the camera's viewport.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct SpriteFit {
    pub scale: f32,
    pub offset: [f32; 2],
}

impl Default for SpriteFit {
    fn default() -> Self {
        Self {
            scale: 1.,
            offset: [0.; 2],
        }
    }
}

impl SpriteFit {
    pub fn apply(self, place: [f32; 2]) -> [f32; 2] {
        [0, 1].map(|axis| place[axis] * self.scale + self.offset[axis])
    }

    /// The place in the 2D layer below a place in the viewport.
    pub fn invert(self, place: [f32; 2]) -> [f32; 2] {
        [0, 1].map(|axis| (place[axis] - self.offset[axis]) / self.scale)
    }
}

/// Where a camera is after it was fitted to its area.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Fitted {
    #[serde(skip)]
    pub(crate) main: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eye: Option<[f32; 3]>,
    /// World units from the bottom to the top of an orthographic camera's view.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<f32>,
    /// How far the camera has to draw to show the box.
    #[serde(skip)]
    pub(crate) reach: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sprites: Option<SpriteFit>,
}

/// How a camera projects the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lens {
    /// Vertical field of view in radians.
    Perspective(f32),
    /// World units from the bottom to the top of the view.
    Orthographic(f32),
}

/// Position, direction and projection of a camera at the shown moment.
#[derive(Clone, Copy, Debug)]
pub struct ShownCamera {
    pub eye: Vec3,
    pub direction: Vec3,
    pub lens: Lens,
    pub far: f32,
}

impl Lens {
    /// Half of the width and height that the camera sees, one unit ahead of a
    /// perspective camera or anywhere in front of an orthographic one.
    fn half(self, aspect: f64) -> DVec2 {
        let y = match self {
            Self::Perspective(fov) => {
                let (sin, cos) = crate::math::sin_cos(fov * 0.5);
                f64::from(sin) / f64::from(cos)
            }
            Self::Orthographic(height) => f64::from(height) * 0.5,
        };
        DVec2::new(y * aspect, y)
    }
}

pub(crate) fn aspect(viewport: Viewport) -> f64 {
    f64::from(viewport.width.max(1)) / f64::from(viewport.height.max(1))
}

/// The projection of a camera that is not fitted, on a viewport of this shape.
pub(crate) fn lens(scene: &Scene, camera: &SceneView, viewport: Viewport) -> Lens {
    let aspect = aspect(viewport) as f32;
    // A grid that is locked to its width shows the same width on every display.
    let locked = camera
        .grid
        .filter(|grid| matches!(grid.lock, crate::PixelLock::Width))
        .map(|grid| grid.width as f32 / grid.height as f32);
    if let Some(height) = camera.orthographic_height {
        return Lens::Orthographic(locked.map_or(height, |base| height * base / aspect));
    }
    let baseline = camera
        .vertical_fov
        .or(scene.vertical_fov)
        .unwrap_or(65.)
        .to_radians();
    let desired = locked.map_or(baseline, |base| {
        2. * ((baseline * 0.5).tan() * base / aspect).atan()
    });
    // The scene's minimum keeps gameplay visible on portrait displays.
    let minimum = if camera.main {
        scene.min_horizontal_fov.to_radians()
    } else {
        0.
    };
    let required = 2. * ((minimum * 0.5).tan() / aspect).atan();
    Lens::Perspective(desired.max(required).min(150_f32.to_radians()))
}

/// Right, up and forward of a camera without roll.
fn axes(direction: Vec3) -> [DVec3; 3] {
    let forward = direction.as_dvec3().normalize();
    let right = forward.cross(DVec3::Y).normalize();
    [right, right.cross(forward), forward]
}

/// A place in the camera's view, from -1 to 1 to the right and up.
fn clip([x, y]: [f64; 2]) -> DVec2 {
    DVec2::new(x * 2. - 1., 1. - y * 2.)
}

#[cfg(any(test, feature = "game-modules"))]
/// The world ray below a place in the viewport.
pub(crate) fn ray(camera: ShownCamera, viewport: Viewport, [x, y]: [f32; 2]) -> [Vec3; 2] {
    let [right, up, forward] = axes(camera.direction);
    let place = clip([
        f64::from(x) / f64::from(viewport.width.max(1)),
        f64::from(y) / f64::from(viewport.height.max(1)),
    ]) * camera.lens.half(aspect(viewport));
    let side = right * place.x + up * place.y;
    match camera.lens {
        Lens::Perspective(_) => [camera.eye, (forward + side).normalize().as_vec3()],
        Lens::Orthographic(_) => [(camera.eye.as_dvec3() + side).as_vec3(), forward.as_vec3()],
    }
}

/// Which part of the camera's view an area covers, as left, top, right and bottom
/// from 0 to 1. The unit of `view` and `display` is the same.
pub(crate) fn window(
    area: Option<&[f32; 4]>,
    view: crate::Presentation,
    display: Viewport,
) -> [f64; 4] {
    let Viewport {
        width,
        height,
        insets,
    } = view.viewport;
    let [width, height] = [width, height].map(|n| f64::from(n.max(1)));
    let Some(area) = area else {
        let [top, right, bottom, left] = insets.map(f64::from);
        return [
            left / width,
            top / height,
            1. - right / width,
            1. - bottom / height,
        ];
    };
    let [x, y, w, h] = area.map(f64::from);
    let across =
        |at: f64| (at * f64::from(display.width) - f64::from(view.left)) / (width * view.scale);
    let down =
        |at: f64| (at * f64::from(display.height) - f64::from(view.top)) / (height * view.scale);
    [across(x), down(y), across(x + w), down(y + h)]
}

/// The corners of a box, along the axes of a camera.
fn corners(volume: FitBox, axes: [DVec3; 3]) -> [DVec3; 8] {
    let center = Vec3::from(volume.center).as_dvec3();
    let half = Vec3::from(volume.size).as_dvec3() * 0.5;
    std::array::from_fn(|corner| {
        let sign = |bit: usize| if corner >> bit & 1 == 0 { -1. } else { 1. };
        let place = center + half * DVec3::new(sign(0), sign(1), sign(2));
        DVec3::from_array(axes.map(|axis| axis.dot(place)))
    })
}

fn extent(values: impl Iterator<Item = f64>) -> [f64; 2] {
    values.fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], value| {
        [low.min(value), high.max(value)]
    })
}

/// Place a camera that looks from `eye` along `direction` so that the box fills the
/// window. Returns the new position, the height of an orthographic view and the
/// distance to the farthest corner.
pub(crate) fn fit_box(
    volume: FitBox,
    window: [f64; 4],
    (eye, direction): (Vec3, Vec3),
    lens: Lens,
    aspect: f64,
) -> (Vec3, Option<f32>, f32) {
    let axes = axes(direction);
    let points = corners(volume, axes);
    let [left, top, right, bottom] = window;
    let (first, last) = (clip([left, bottom]), clip([right, top]));
    let depth = extent(points.iter().map(|point| point.z));
    // Room for rounding, so that the front of the box is never cut.
    let near = f64::from(CAMERA_NEAR) * 2.;
    let mut place = [0.; 3];
    let mut height = None;
    match lens {
        Lens::Orthographic(_) => {
            let sides = [0, 1].map(|axis| extent(points.iter().map(|point| point[axis])));
            let needed = [0, 1].map(|axis| {
                let [low, high] = sides[axis];
                let shape = if axis == 0 { aspect } else { 1. };
                2. * (high - low) / ((last[axis] - first[axis]) * shape)
            });
            let tall = needed[0].max(needed[1]).max(1.0e-4);
            let half = DVec2::new(tall * aspect, tall) * 0.5;
            for axis in 0..2 {
                let middle = (sides[axis][0] + sides[axis][1]) * 0.5;
                place[axis] = middle - (first[axis] + last[axis]) * 0.5 * half[axis];
            }
            height = Some(tall as f32);
            // The distance does not change the size, so keep the author's.
            place[2] = axes[2].dot(eye.as_dvec3()).min(depth[0] - near);
        }
        Lens::Perspective(_) => {
            let half = lens.half(aspect);
            let edges = [0, 1].map(|axis| [first[axis] * half[axis], last[axis] * half[axis]]);
            // A corner is inside an edge of the window when the camera is on one side of
            // the plane through that corner with the slope of the edge. Two opposite
            // edges leave room for the camera up to a certain depth.
            let planes = [0, 1].map(|axis| {
                let [low, high] = edges[axis];
                let farthest = |slope: f64| points.iter().map(move |p| p[axis] - slope * p.z);
                [extent(farthest(high))[1], extent(farthest(low))[0]]
            });
            let room = |axis: usize| {
                let ([low, high], [from, to]) = (edges[axis], planes[axis]);
                (to - from) / (high - low)
            };
            place[2] = room(0).min(room(1)).min(depth[0] - near);
            for axis in 0..2 {
                let ([low, high], [from, to]) = (edges[axis], planes[axis]);
                let mut range = [from + high * place[2], to + low * place[2]];
                // Move sideways until both margins on the screen are equal.
                for _ in 0..48 {
                    let middle = (range[0] + range[1]) * 0.5;
                    let seen = |point: &DVec3| (point[axis] - middle) / (point.z - place[2]);
                    let [least, most] = extent(points.iter().map(seen));
                    let side = usize::from(least + most < low + high);
                    range[side] = middle;
                }
                place[axis] = (range[0] + range[1]) * 0.5;
            }
        }
    }
    let eye = axes[0] * place[0] + axes[1] * place[1] + axes[2] * place[2];
    (eye.as_vec3(), height, (depth[1] - place[2]) as f32)
}

/// Scale and move sprites so that `rect` fills the window. On a pixel grid, whole
/// scales and offsets keep every texel the same size.
pub(crate) fn fit_rect(
    [x, y, width, height]: [f32; 4],
    [left, top, right, bottom]: [f64; 4],
    viewport: Viewport,
    grid: bool,
) -> SpriteFit {
    let size = [viewport.width, viewport.height].map(|n| f64::from(n.max(1)));
    let (low, high) = ([left, top], [right, bottom]);
    let (start, span) = ([x, y].map(f64::from), [width, height].map(f64::from));
    let ratio = [0, 1].map(|axis| (high[axis] - low[axis]) * size[axis] / span[axis]);
    let mut scale = ratio[0].min(ratio[1]);
    // A whole ratio stays whole if the area was rounded.
    if grid && scale >= 0.999 {
        scale = (scale + 0.001).floor();
    }
    let offset = [0, 1].map(|axis| {
        let middle = (low[axis] + high[axis]) * 0.5 * size[axis];
        let offset = middle - (start[axis] + span[axis] * 0.5) * scale;
        if grid { offset.round() } else { offset }
    });
    SpriteFit {
        scale: scale as f32,
        offset: offset.map(|n| n as f32),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: Viewport = Viewport {
        width: 900,
        height: 1600,
        insets: [0; 4],
    };

    /// The part of the view that the box covers, as left, top, right and bottom.
    fn seen(volume: FitBox, camera: ShownCamera, aspect: f64) -> [f64; 4] {
        let axes = axes(camera.direction);
        let eye = DVec3::from_array(axes.map(|axis| axis.dot(camera.eye.as_dvec3())));
        let half = camera.lens.half(aspect);
        let place = |point: DVec3, axis: usize| {
            let deep = match camera.lens {
                Lens::Perspective(_) => point.z - eye.z,
                Lens::Orthographic(_) => 1.,
            };
            assert!(
                point.z - eye.z >= f64::from(CAMERA_NEAR),
                "behind the camera"
            );
            (point[axis] - eye[axis]) / deep / half[axis]
        };
        let points = corners(volume, axes);
        let [left, right] = extent(points.iter().map(|&point| place(point, 0)));
        let [bottom, top] = extent(points.iter().map(|&point| place(point, 1)));
        [
            left * 0.5 + 0.5,
            0.5 - top * 0.5,
            right * 0.5 + 0.5,
            0.5 - bottom * 0.5,
        ]
    }

    #[test]
    fn a_box_touches_two_edges_of_any_window_and_is_centred_in_the_other_axis() {
        let boxes = [
            ([0., 0., 0.], [8., 1., 8.]),
            ([40., -3., 12.], [2., 9., 0.]),
            ([-5., 2., -300.], [0.1, 0.2, 60.]),
        ];
        let windows = [
            [0., 0., 1., 1.],
            [0.1, 0.25, 0.9, 0.6],
            [0.7, 0.05, 0.95, 0.9],
            [0., 0.8, 1., 1.],
        ];
        for (center, size) in boxes {
            for window in windows {
                for (yaw, pitch) in [(0., 0.), (35., -50.), (180., -89.9), (-120., 30.)] {
                    for lens in [
                        Lens::Perspective(65_f32.to_radians()),
                        Lens::Perspective(20_f32.to_radians()),
                        Lens::Orthographic(3.),
                    ] {
                        for aspect in [9. / 16., 16. / 9.] {
                            let volume = FitBox { center, size };
                            let direction = crate::session::view_direction(yaw, pitch);
                            let pose = (Vec3::new(1., 2., 3.), direction);
                            let (eye, height, reach) = fit_box(volume, window, pose, lens, aspect);
                            let camera = ShownCamera {
                                eye,
                                direction,
                                lens: height.map_or(lens, Lens::Orthographic),
                                far: reach,
                            };
                            let shown = seen(volume, camera, aspect);
                            let context = format!("{center:?} {window:?} {yaw} {pitch} {lens:?}");
                            let mut touches = 0;
                            for axis in 0..2 {
                                let before = shown[axis] - window[axis];
                                let after = window[axis + 2] - shown[axis + 2];
                                assert!(
                                    before > -1e-3 && after > -1e-3,
                                    "cut: {context} {shown:?}"
                                );
                                assert!(
                                    (before - after).abs() < 2e-3,
                                    "off centre: {context} {shown:?}"
                                );
                                touches += usize::from(before < 1e-3);
                            }
                            assert!(touches > 0, "smaller than the window: {context} {shown:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_box_around_the_near_plane_stays_in_front_of_the_camera() {
        // Seen along its length, the front face is tiny and the window is huge.
        let volume = FitBox {
            center: [0.; 3],
            size: [0.001, 0.001, 50.],
        };
        let (eye, ..) = fit_box(
            volume,
            [0., 0., 1., 1.],
            (Vec3::ZERO, Vec3::NEG_Z),
            Lens::Perspective(1.),
            1.,
        );
        assert!(eye.z >= 25. + CAMERA_NEAR);
    }

    #[test]
    fn an_orthographic_camera_keeps_its_distance_unless_the_box_is_behind_it() {
        let volume = FitBox {
            center: [0.; 3],
            size: [4., 4., 4.],
        };
        let place = |z| {
            let pose = (Vec3::new(9., 9., z), Vec3::NEG_Z);
            fit_box(volume, [0., 0., 1., 1.], pose, Lens::Orthographic(1.), 1.)
        };
        let (eye, height, _) = place(30.);
        assert_eq!((eye, height), (Vec3::new(0., 0., 30.), Some(4.)));
        assert!(place(-30.).0.z > 2.);
    }

    #[test]
    fn a_ray_meets_the_corner_of_the_box_at_the_edge_of_the_window() {
        let volume = FitBox {
            center: [3., 1., -2.],
            size: [6., 6., 0.],
        };
        for lens in [Lens::Perspective(0.8), Lens::Orthographic(2.)] {
            let window = [0.2, 0.1, 0.8, 0.5];
            let pose = (Vec3::new(0., 0., 9.), Vec3::NEG_Z);
            let (eye, height, far) = fit_box(volume, window, pose, lens, aspect(VIEW));
            let camera = ShownCamera {
                eye,
                direction: pose.1,
                lens: height.map_or(lens, Lens::Orthographic),
                far,
            };
            // The width limits the square, so its left edge is at the window's.
            let [origin, direction] = ray(camera, VIEW, [180., 480.]);
            let hit = origin + direction * ((-2. - origin.z) / direction.z);
            assert!(hit.abs_diff_eq(Vec3::new(0., 1., -2.), 1e-3), "{hit}");
        }
    }

    #[test]
    fn sprites_fill_the_window_with_whole_pixels_on_a_grid() {
        let window = [0.1, 0.25, 0.9, 0.75];
        let smooth = fit_rect([10., 20., 100., 50.], window, VIEW, false);
        assert_eq!(smooth.scale, 7.2);
        assert_eq!(smooth.apply([60., 45.]), [450., 800.]);
        assert_eq!(smooth.invert([450., 800.]), [60., 45.]);
        let whole = fit_rect([10., 20., 100., 50.], window, VIEW, true);
        assert_eq!((whole.scale, whole.offset), (7., [30., 485.]));
        // A grid smaller than the rectangle still shows all of it.
        let small = fit_rect([0., 0., 1800., 100.], window, VIEW, true);
        assert_eq!(small.scale, 0.4);
    }
}
