//! Bounded local light uniforms and an atlas shared by all cameras.
use super::*;

const LIGHT_ROWS: usize = 6;
const SHADOW_SLOTS: usize = 3;
const FACES: usize = SHADOW_SLOTS * 6;
const MATRICES: usize = 1 + LIGHT_ROWS * rgine_runtime::MAX_LOCAL_LIGHTS;

pub(super) struct LocalLights {
    buffer: wgpu::Buffer,
    shadow_image: wgpu::TextureView,
    pub bindings: wgpu::BindGroup,
    atlas: Option<Atlas>,
}

struct Face {
    camera: wgpu::Buffer,
    bindings: wgpu::BindGroup,
    projection: Mat4,
    tile: usize,
}

struct Atlas {
    depth: wgpu::TextureView,
    tile: u32,
    slots: u32,
    faces: Vec<Face>,
}

struct Light {
    center: Vec3,
    radiance: Vec3,
    range: f32,
    normal: Vec3,
    cone: [f32; 3],
    right: Vec3,
    up: Vec3,
}

impl From<&rgine_runtime::LocalLight> for Light {
    fn from(light: &rgine_runtime::LocalLight) -> Self {
        use rgine_runtime::LocalLight::*;
        let (position, color, range, intensity) = match *light {
            Point {
                position,
                color,
                range,
                intensity,
                ..
            }
            | Spot {
                position,
                color,
                range,
                intensity,
                ..
            }
            | Area {
                position,
                color,
                range,
                intensity,
                ..
            } => (position, color, range, intensity),
        };
        let mut result = Self {
            center: position.into(),
            radiance: Vec3::from_array(color) * intensity,
            range,
            normal: Vec3::ZERO,
            cone: [0.; 3],
            right: Vec3::ZERO,
            up: Vec3::ZERO,
        };
        match *light {
            Point { .. } => {}
            Spot {
                direction,
                inner_angle,
                outer_angle,
                ..
            } => {
                result.normal = Vec3::from_array(direction).normalize();
                result.cone = [
                    inner_angle.to_radians().cos(),
                    outer_angle.to_radians().cos(),
                    1.,
                ];
            }
            Area {
                direction,
                up,
                size,
                ..
            } => {
                result.normal = Vec3::from_array(direction).normalize();
                let right = Vec3::from_array(up).cross(result.normal).normalize();
                result.right = right * (size[0] * 0.25);
                result.up = result.normal.cross(right) * (size[1] * 0.25);
                result.cone[2] = 2.;
            }
        }
        result
    }
}

impl Light {
    fn rows(&self) -> [[f32; 4]; LIGHT_ROWS] {
        [
            self.center.extend(self.range.recip()).to_array(),
            self.radiance.extend(0.).to_array(),
            self.normal.extend(0.).to_array(),
            Vec3::from_array(self.cone).extend(0.).to_array(),
            self.right.extend(0.).to_array(),
            self.up.extend(0.).to_array(),
        ]
    }

    fn project(&self, direction: Vec3, angle: f32) -> Mat4 {
        let up = if direction.y.abs() > 0.98 {
            Vec3::Z
        } else {
            Vec3::Y
        };
        Mat4::perspective_rh(angle, 1., (self.range * 0.01).min(0.05), self.range)
            * Mat4::look_to_rh(self.center, direction, up)
    }
}

fn active<'a>(
    scene: &'a Scene,
    hidden: &'a [String],
) -> impl Iterator<Item = (&'a rgine_runtime::LocalLight, Light)> {
    scene
        .lighting
        .local_lights
        .iter()
        .filter(|light| {
            light
                .entity()
                .is_none_or(|id| !hidden.iter().any(|h| h == id))
        })
        .map(|light| (light, Light::from(light)))
        .filter(|(_, light)| light.radiance != Vec3::ZERO)
        .take(rgine_runtime::MAX_LOCAL_LIGHTS)
}

pub(super) type LightRows = [[f32; 4]; MATRICES];
const _: () = assert!(size_of::<LightRows>() as u64 == rgine_runtime::GPU_MATERIAL_LIGHT_BYTES);

pub(super) fn material_lights(scene: &Scene, hidden: &[String]) -> LightRows {
    let mut rows = [[0.; 4]; MATRICES];
    for (i, (_, light)) in active(scene, hidden).enumerate() {
        let at = 1 + LIGHT_ROWS * i;
        rows[at..at + LIGHT_ROWS].copy_from_slice(&light.rows());
        rows[0][0] = (i + 1) as f32;
    }
    rows
}

fn image(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
    read: bool,
) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("local shadow atlas"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | if read {
                    wgpu::TextureUsages::TEXTURE_BINDING
                } else {
                    wgpu::TextureUsages::empty()
                },
            view_formats: &[],
        })
        .create_view(&Default::default())
}

fn bindings(
    device: &wgpu::Device,
    pipeline: &wgpu::RenderPipeline,
    buffer: &wgpu::Buffer,
    shadow: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("local lights and shadow atlas"),
        layout: &pipeline.get_bind_group_layout(2),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(shadow),
            },
        ],
    })
}

impl LocalLights {
    pub fn new(device: &wgpu::Device, pipeline: &wgpu::RenderPipeline) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("local lights"),
            size: ((MATRICES + FACES * 4) * 16) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shadow_image = image(device, 1, 1, wgpu::TextureFormat::Rgba8Unorm, true);
        let bound = bindings(device, pipeline, &buffer, &shadow_image);
        Self {
            buffer,
            shadow_image,
            bindings: bound,
            atlas: None,
        }
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "rebuild the scene's local light resources"
    )]
    pub fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pipeline: &wgpu::RenderPipeline,
        caster: &wgpu::RenderPipeline,
        atlas_texture: &MaterialTexture,
        tier: rgine_runtime::Tier,
        scene: &Scene,
        hidden: &[String],
    ) {
        let max_slots = match tier {
            rgine_runtime::Tier::Portable => 0,
            rgine_runtime::Tier::Standard => 1,
            rgine_runtime::Tier::Advanced => SHADOW_SLOTS,
        };
        let mut data = [[0.; 4]; MATRICES + FACES * 4];
        let mut slots = 0;
        let mut faces = Vec::new();
        for (i, (source, light)) in active(scene, hidden).enumerate() {
            let at = 1 + LIGHT_ROWS * i;
            data[at..at + LIGHT_ROWS].copy_from_slice(&light.rows());
            data[0][0] = (i + 1) as f32;
            if slots == max_slots || !source.casts_shadows() {
                continue;
            }
            data[at + 3][3] = (slots + 1) as f32;
            let mut add = |face: usize, projection: Mat4| {
                let tile = slots * 6 + face;
                let offset = MATRICES + tile * 4;
                data[offset..offset + 4].copy_from_slice(&projection.to_cols_array_2d());
                let camera = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("local shadow camera"),
                    size: view::CAMERA_BYTES,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let bindings = MaterialTexture::bindings(
                    device,
                    caster,
                    &camera,
                    &atlas_texture.view,
                    &atlas_texture.sampler,
                );
                faces.push(Face {
                    camera,
                    bindings,
                    projection,
                    tile,
                });
            };
            if let rgine_runtime::LocalLight::Spot { outer_angle, .. } = source {
                add(
                    0,
                    light.project(light.normal, (2. * outer_angle).to_radians()),
                );
            } else {
                for (face, normal) in [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z]
                    .into_iter()
                    .enumerate()
                {
                    add(face, light.project(normal, std::f32::consts::FRAC_PI_2));
                }
            }
            slots += 1;
        }
        let tile = if slots == 0 { 1 } else { 512 };
        data[0][1] = tile as f32;
        let size = (tile, slots as u32);
        let before = self
            .atlas
            .as_ref()
            .map_or((1, 0), |map| (map.tile, map.slots));
        if before != size {
            let (width, height) = if slots == 0 {
                (1, 1)
            } else {
                (tile * 3, tile * size.1 * 2)
            };
            self.shadow_image = image(device, width, height, wgpu::TextureFormat::Rgba8Unorm, true);
            self.bindings = bindings(device, pipeline, &self.buffer, &self.shadow_image);
            self.atlas = (slots > 0).then(|| Atlas {
                depth: image(
                    device,
                    width,
                    height,
                    wgpu::TextureFormat::Depth24Plus,
                    false,
                ),
                tile,
                slots: size.1,
                faces: Vec::new(),
            });
        }
        if let Some(atlas) = &mut self.atlas {
            atlas.faces = faces;
        }
        queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&data));
    }

    pub fn bytes(&self) -> u64 {
        self.atlas.as_ref().map_or(0, |atlas| {
            u64::from(atlas.tile).pow(2) * u64::from(atlas.slots) * 6 * 8
        })
    }

    pub fn has_shadows(&self) -> bool {
        self.atlas.is_some()
    }

    pub fn shadow_faces(&self) -> usize {
        self.atlas.as_ref().map_or(0, |atlas| atlas.faces.len())
    }
}

impl Renderer {
    pub(super) fn cast_local_shadows(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &View,
        mut uniforms: [[f32; 4]; 12],
        timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'_>>,
    ) -> u32 {
        let Some(solid) = &self.solid else {
            return 0;
        };
        let Some(atlas) = &solid.local_lights.atlas else {
            return 0;
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("local shadow depth"),
            timestamp_writes,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &solid.local_lights.shadow_image,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 1.,
                        g: 0.,
                        b: 0.,
                        a: 1.,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &atlas.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&solid.local_shadow);
        let mut count = 0;
        let tile = atlas.tile as f32;
        for face in &atlas.faces {
            uniforms[..4].copy_from_slice(&face.projection.to_cols_array_2d());
            self.queue
                .write_buffer(&face.camera, 0, bytemuck::cast_slice(&uniforms));
            pass.set_viewport(
                (face.tile % 3) as f32 * tile,
                (face.tile / 3) as f32 * tile,
                tile,
                tile,
                0.,
                1.,
            );
            count += self
                .geometry(
                    &mut pass,
                    view,
                    &face.bindings,
                    None,
                    GeometryPass::UnculledWorld,
                )
                .vertices;
        }
        count
    }
}

#[cfg(all(test, not(target_arch = "wasm32"), feature = "game-modules"))]
mod tests {
    use crate::capture;
    use anyhow::Result;
    use rgine_runtime::{Project, Session};
    use serde_json::{Value, json};
    use std::io::Cursor;

    fn pixel(lights: Value, x: usize, pbr: bool) -> Result<[u8; 4]> {
        pixel_with(false, lights, x, pbr)
    }

    fn pixel_with(hidden: bool, lights: Value, x: usize, pbr: bool) -> Result<[u8; 4]> {
        let scene = json!({
            "version":1, "id":"room", "gameplay":"render-test", "data":{"probe":if hidden {"hidden-light"} else {"passive"}}, "fixed_camera":true,
            "entities":[{"id":"wall", "position":[0., 0.55, -5.],
                "components":{"bounds":[20., 20., 0.2], "color":[255,255,255],
                    "pbr":pbr.then(|| json!({"roughness":0.5}))}},
                {"id":"lamp", "position":[0., 0., 50.], "movable":false}],
            "lighting":{"ambient":[0.,0.,0.], "local_lights":lights}
        });
        let mut game = Session::start(
            Project::read(|path| {
                Ok(match path {
                    "game.toml" => br#"version=1
name="Lighting probe"
description="Engine-owned local light verification"
entry="room"
actions=[]
[scenes]
room="room.json"
[[modules]]
id="render-test"
interface="v1"
state_version=1
scenes=["room"]
capabilities=["scene-state"]
"#
                    .to_vec(),
                    "room.json" => serde_json::to_vec(&scene)?,
                    _ => anyhow::bail!("unexpected fixture file"),
                })
            })?,
            1,
        )?;
        game.step(&rgine_runtime::Input {
            viewport: Some(rgine_runtime::Viewport {
                width: 160,
                height: 120,
                insets: [0; 4],
            }),
            ..Default::default()
        })?;
        let image = capture(&game)?;
        let mut reader = png::Decoder::new(Cursor::new(image.png)).read_info()?;
        let mut pixels = vec![0; reader.output_buffer_size().expect("fixture size")];
        reader.next_frame(&mut pixels)?;
        let start = (60 * 160 + x) * 4;
        Ok(pixels[start..start + 4].try_into()?)
    }

    #[test]
    #[ignore = "requires an offscreen graphics adapter"]
    fn a_light_follows_its_entity_and_leaves_its_slot() -> Result<()> {
        // The nine lamp lights fill all eight slots until the lamp hides.
        let mut lights = vec![
            json!({"kind":"point","position":[0.,0.55,-3.],"color":[1.,0.,0.],"range":5.,"entity":"lamp"});
            9
        ];
        lights.push(json!({"kind":"point","position":[0.,0.55,-3.],"color":[0.,0.,1.],"range":5.}));
        let on = pixel(json!(lights), 80, false)?;
        assert!(on[0] > 100 && on[2] == 0, "{on:?}");
        let off = pixel_with(true, json!(lights), 80, false)?;
        assert!(off[0] == 0 && off[2] > 100, "{off:?}");
        Ok(())
    }

    #[test]
    #[ignore = "requires an offscreen graphics adapter"]
    fn point_range_and_spot_cone_render_on_diffuse_and_pbr_meshes() -> Result<()> {
        let point = |range| {
            json!([{"kind":"point","position":[0.,0.55,-3.],
            "color":[1.,0.,0.],"range":range}])
        };
        let spot = |direction| {
            json!([{"kind":"spot","position":[0.,0.55,-3.],
            "color":[0.,0.,1.],"range":5.,"direction":direction,"inner_angle":10.,"outer_angle":24.}])
        };
        assert_eq!(pixel(point(1.), 80, false)?[..3], [0; 3]);
        let red = pixel(point(5.), 80, false)?;
        assert!(red[0] > 100 && red[1..3] == [0, 0], "{red:?}");
        let blue = pixel(spot([0., 0., -1.]), 80, true)?;
        assert!(blue[2] > 100 && blue[..2] == [0, 0], "{blue:?}");
        assert_eq!(pixel(spot([0., 0., -1.]), 130, true)?[..3], [0; 3]);
        assert_eq!(pixel(spot([0., 0., 1.]), 80, true)?[..3], [0; 3]);
        Ok(())
    }
}
