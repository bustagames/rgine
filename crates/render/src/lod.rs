use glam::{Mat4, Vec2, Vec3};
pub(super) use rgine_runtime::CAMERA_NEAR as NEAR;
use rgine_runtime::Lens;
use rgine_runtime::Mesh;

/// Where a camera looks from.
#[derive(Clone, Copy)]
pub(super) struct Sight {
    pub eye: Vec3,
    pub forward: Vec3,
    /// The camera is orthographic, so all of its rays have the same direction.
    pub parallel: bool,
}

impl Sight {
    pub fn new(eye: Vec3, forward: Vec3, lens: Lens) -> Self {
        Self {
            eye,
            forward,
            parallel: matches!(lens, Lens::Orthographic(_)),
        }
    }

    /// The way to a point from where the camera sees it.
    fn ray(self, point: Vec3) -> Vec3 {
        let way = point - self.eye;
        if self.parallel {
            self.forward * way.dot(self.forward)
        } else {
            way
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Bounds {
    min: Vec3,
    max: Vec3,
}

impl Bounds {
    pub(super) fn beyond_near(self, eye: Vec3, forward: Vec3) -> bool {
        let center = (self.min + self.max) * 0.5;
        let half = (self.max - self.min) * 0.5;
        (center - eye).dot(forward) - half.dot(forward.abs()) > NEAR
    }

    /// True when every corner is beyond the same opaque box along its eye ray.
    pub(super) fn hidden_by(
        self,
        occluder: Self,
        sight: Sight,
        [x, y, z, sin, cos]: [f32; 5],
        margin: f32,
    ) -> bool {
        // Rays of an orthographic camera are parallel, so none starts at the eye.
        let eye = sight.eye;
        if !sight.parallel && eye.cmpge(occluder.min).all() && eye.cmple(occluder.max).all() {
            return false;
        }
        // An inset guards against numerical error on a shared edge.
        let min = occluder.min + Vec3::splat(0.0001);
        let max = occluder.max - Vec3::splat(0.0001);
        if min.cmpge(max).any() {
            return false;
        }
        for px in [self.min.x - margin, self.max.x + margin] {
            for py in [self.min.y - margin, self.max.y + margin] {
                for pz in [self.min.z - margin, self.max.z + margin] {
                    let corner =
                        Vec3::new(px * cos - pz * sin + x, py + y, px * sin + pz * cos + z);
                    let ray = sight.ray(corner);
                    let eye = corner - ray;
                    let (mut enter, mut exit) = (0.0_f32, 0.9999_f32);
                    for axis in 0..3 {
                        if ray[axis].abs() < 1e-8 {
                            if eye[axis] <= min[axis] || eye[axis] >= max[axis] {
                                return false;
                            }
                        } else {
                            let a = (min[axis] - eye[axis]) / ray[axis];
                            let b = (max[axis] - eye[axis]) / ray[axis];
                            enter = enter.max(a.min(b));
                            exit = exit.min(a.max(b));
                        }
                    }
                    if enter >= exit {
                        return false;
                    }
                }
            }
        }
        true
    }

    pub(super) fn from_mesh(mesh: &Mesh) -> Self {
        mesh.vertices.iter().fold(
            Self {
                min: Vec3::splat(f32::INFINITY),
                max: Vec3::splat(f32::NEG_INFINITY),
            },
            |bounds, &[x, y, z, ..]| {
                let point = Vec3::new(x, y, z);
                Self {
                    min: bounds.min.min(point),
                    max: bounds.max.max(point),
                }
            },
        )
    }

    pub(super) fn from_box(center: Vec3, size: Vec3) -> Self {
        Self {
            min: center - size * 0.5,
            max: center + size * 0.5,
        }
    }

    /// Smallest and largest clip-space X and Y of the box, grown by `margin`
    /// world units. `None` means that the box reaches behind the camera.
    pub(super) fn screen_rect(
        &self,
        matrix: Mat4,
        [x, y, z, sin, cos]: [f32; 5],
        margin: f32,
    ) -> Option<[Vec2; 2]> {
        let mut low = Vec2::INFINITY;
        let mut high = Vec2::NEG_INFINITY;
        for corner in 0..8 {
            let side = |bit: i32, min: f32, max: f32| {
                if corner >> bit & 1 == 0 {
                    min - margin
                } else {
                    max + margin
                }
            };
            let px = side(0, self.min.x, self.max.x);
            let py = side(1, self.min.y, self.max.y);
            let pz = side(2, self.min.z, self.max.z);
            let world = Vec3::new(px * cos - pz * sin + x, py + y, px * sin + pz * cos + z);
            let clip = matrix * world.extend(1.);
            if clip.w <= NEAR {
                return None;
            }
            let point = clip.truncate().truncate() / clip.w;
            low = low.min(point);
            high = high.max(point);
        }
        Some([low, high])
    }

    pub(super) fn projected_height(
        &self,
        view: Mat4,
        projection_y: f32,
        parallel: bool,
        position: Vec3,
        sin: f32,
        cos: f32,
    ) -> f32 {
        let origin = view.transform_point3(position);
        let x_axis = view.transform_vector3(Vec3::new(cos, 0., sin));
        let z_axis = view.transform_vector3(Vec3::new(-sin, 0., cos));
        let mut low = f32::INFINITY;
        let mut high = f32::NEG_INFINITY;
        for x in [self.min.x, self.max.x] {
            for y in [self.min.y, self.max.y] {
                let edge = origin + x_axis * x + view.y_axis.truncate() * y;
                for z in [self.min.z, self.max.z] {
                    let point = edge + z_axis * z;
                    if point.z >= -NEAR {
                        return f32::INFINITY;
                    }
                    let height = if parallel {
                        point.y
                    } else {
                        point.y / -point.z
                    };
                    low = low.min(height);
                    high = high.max(height);
                }
            }
        }
        // Clip space spans two units vertically.
        (high - low) * projection_y * 0.5
    }
}

pub(super) fn screen_level<T>(levels: &[(f32, T)], height: f32, previous: usize) -> usize {
    if !height.is_finite() {
        return 0;
    }
    let desired = levels.partition_point(|(threshold, _)| height <= *threshold);
    if desired >= previous {
        return desired;
    }
    // Coarsen at the authored threshold. Require 10% more screen coverage
    // before returning to a finer level.
    let still_coarse =
        levels[..previous].partition_point(|(threshold, _)| height <= *threshold * 1.1);
    desired.max(still_coarse)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn from(eye: Vec3) -> Sight {
        Sight::new(eye, Vec3::NEG_Z, Lens::Perspective(1.))
    }

    #[test]
    fn parallel_rays_neither_shrink_nor_spread() {
        let sight = Sight::new(Vec3::ZERO, Vec3::NEG_Z, Lens::Orthographic(10.));
        let thing = Bounds::from_box(Vec3::ZERO, Vec3::ONE);
        let height =
            |z| thing.projected_height(Mat4::IDENTITY, 0.2, true, Vec3::new(0., 0., z), 0., 1.);
        assert!((height(-5.) - 0.1).abs() < 1e-6 && height(-5.) == height(-50.));
        // The wall is far from the axis of the camera and right before the thing.
        let wall = Bounds::from_box(Vec3::new(40., 0., -5.), Vec3::new(2., 2., 1.));
        assert!(thing.hidden_by(wall, sight, [40., 0., -20., 0., 1.], 0.));
        assert!(!thing.hidden_by(wall, sight, [41., 0., -20., 0., 1.], 0.));
        assert!(!thing.hidden_by(wall, sight, [40., 0., -2., 0., 1.], 0.));
    }

    #[test]
    fn projected_height_tracks_size_and_projection() {
        let small = Bounds {
            min: Vec3::splat(-0.5),
            max: Vec3::splat(0.5),
        };
        let large = Bounds {
            min: Vec3::splat(-1.),
            max: Vec3::splat(1.),
        };
        let height = |bounds: Bounds, projection| {
            bounds.projected_height(
                Mat4::IDENTITY,
                projection,
                false,
                Vec3::new(0., 0., -10.),
                0.,
                1.,
            )
        };
        assert!(height(large, 1.) > height(small, 1.) * 2.);
        assert_eq!(height(small, 2.), height(small, 1.) * 2.);
        assert!(
            large
                .projected_height(Mat4::IDENTITY, 1., false, Vec3::ZERO, 0., 1.)
                .is_infinite()
        );
    }

    #[test]
    fn screen_levels_hold_at_the_boundary_and_can_skip_levels() {
        let levels = [(0.25, 1), (0.1, 2)];
        assert_eq!(screen_level(&levels, 0.25, 0), 1);
        assert_eq!(screen_level(&levels, 0.26, 1), 1);
        assert_eq!(screen_level(&levels, 0.28, 1), 0);
        assert_eq!(screen_level(&levels, 0.09, 0), 2);
        assert_eq!(screen_level(&levels, 0.105, 2), 2);
        assert_eq!(screen_level(&levels, 0.12, 2), 1);
        assert_eq!(screen_level(&levels, f32::INFINITY, 2), 0);
    }

    #[test]
    fn a_box_hides_only_what_is_entirely_behind_it() {
        let wall = Bounds::from_box(Vec3::new(0., 0., -5.), Vec3::new(4., 4., 1.));
        let thing = Bounds {
            min: Vec3::splat(-0.5),
            max: Vec3::splat(0.5),
        };
        let hidden = |x: f32, z: f32, eye: Vec3, margin: f32| {
            thing.hidden_by(wall, from(eye), [x, 0., z, 0., 1.], margin)
        };
        assert!(hidden(0., -10., Vec3::ZERO, 0.));
        // In front, inside, partly beside and entirely beside.
        for (x, z) in [(0., -2.), (0., -5.), (4.5, -10.), (9., -10.)] {
            assert!(!hidden(x, z, Vec3::ZERO, 0.), "{x} {z}");
        }
        // Swaying meshes need their margin behind the box as well.
        assert!(hidden(2., -10., Vec3::ZERO, 0.));
        assert!(!hidden(2., -10., Vec3::ZERO, 2.));
        // The eye is inside the box, or on the far side with the mesh.
        assert!(!hidden(0., -10., Vec3::new(0., 0., -5.), 0.));
        assert!(!hidden(0., -10., Vec3::new(0., 0., -20.), 0.));
        // A quarter turn swaps the long side of the mesh.
        let plank = Bounds {
            min: Vec3::new(-5., -0.1, -0.1),
            max: Vec3::new(5., 0.1, 0.1),
        };
        assert!(!plank.hidden_by(wall, from(Vec3::ZERO), [0., 0., -10.9, 0., 1.], 0.));
        assert!(plank.hidden_by(wall, from(Vec3::ZERO), [0., 0., -10.9, 1., 0.], 0.));
    }
}
