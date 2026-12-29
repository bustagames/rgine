//! Scene-owned material maps and probe data for the solid pass.
use super::*;
use anyhow::Context;
use rgine_runtime::{MAX_LIGHT_PROBES, MAX_MESH_SURFACES, MAX_REFLECTION_PROBES};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct ProductionMaterials {
    pub bindings: wgpu::BindGroup,
    pub bytes: u64,
}

const PROBE_START: usize = 1 + MAX_MESH_SURFACES * 4;
const REFLECTION_START: usize = PROBE_START + MAX_LIGHT_PROBES * 5;
const UNIFORM_ROWS: usize = REFLECTION_START + MAX_REFLECTION_PROBES * 2;

impl ProductionMaterials {
    pub fn new(renderer: &Renderer, game: &Session, scene: &Scene, solid: &Solid) -> Result<Self> {
        let graphics = &scene.graphics;
        let color = graphics.color_assets();
        let data = graphics.data_assets();
        let textures = |ids, srgb| {
            texture_array(
                &renderer.device,
                &renderer.queue,
                &game.assets,
                ids,
                graphics.texture_size(ids, &game.assets),
                srgb,
            )
        };
        let color_view = textures(&color, true)?;
        let data_view = textures(&data, false)?;
        let color_layers = layers(&color);
        let data_layers = layers(&data);
        let layer = |layers: &BTreeMap<&str, f32>, id: &Option<String>| {
            id.as_deref().map_or(0., |id| layers[id])
        };
        let mut values = [[0.; 4]; UNIFORM_ROWS];
        values[0] = [
            graphics.light_probes.len() as f32,
            graphics.reflection_probes.len() as f32,
            f32::from(graphics.dynamic_bounce && renderer.tier == rgine_runtime::Tier::Advanced),
            0.,
        ];
        for (i, surface) in graphics.surfaces.values().enumerate() {
            let at = 1 + 4 * i;
            let emissive = surface
                .emissive
                .unwrap_or(if surface.emissive_texture.is_some() {
                    [1.; 3]
                } else {
                    [0.; 3]
                });
            values[at] = Vec3::from_array(surface.base_color)
                .extend(surface.roughness)
                .to_array();
            values[at + 1] = Vec3::from_array(emissive)
                .extend(surface.metallic)
                .to_array();
            values[at + 2] = [
                layer(&color_layers, &surface.base_color_texture),
                layer(&data_layers, &surface.normal_texture),
                layer(&data_layers, &surface.metallic_roughness_texture),
                layer(&data_layers, &surface.occlusion_texture),
            ];
            values[at + 3] = [
                layer(&color_layers, &surface.emissive_texture),
                layer(&data_layers, &surface.lightmap),
                surface.normal_strength,
                surface.lightmap_strength,
            ];
        }
        for (i, probe) in graphics.light_probes.iter().enumerate() {
            let at = PROBE_START + i * 5;
            values[at] = Vec3::from_array(probe.position)
                .extend(probe.radius.recip())
                .to_array();
            values[at + 1] = Vec3::from_array(probe.upper).extend(0.).to_array();
            values[at + 2] = Vec3::from_array(probe.lower).extend(0.).to_array();
            if let Some(bounce) = probe.bounce {
                values[at + 3] = Vec3::from_array(bounce.normal)
                    .normalize()
                    .extend(1.)
                    .to_array();
                values[at + 4] = Vec3::from_array(bounce.albedo).extend(0.).to_array();
            }
        }
        for (i, probe) in graphics.reflection_probes.iter().enumerate() {
            let at = REFLECTION_START + i * 2;
            values[at] = Vec3::from_array(probe.position)
                .extend(probe.radius.recip())
                .to_array();
            values[at + 1] = [
                probe.intensity,
                color_layers[probe.panorama.as_str()],
                0.,
                0.,
            ];
        }
        let device = &renderer.device;
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mesh surfaces and probes"),
            contents: bytemuck::cast_slice(&values),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mesh surfaces and probes"),
            layout: &solid.pipeline.get_bind_group_layout(3),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&color_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&data_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        Ok(Self {
            bindings,
            bytes: graphics.texture_bytes(&game.assets),
        })
    }
}

fn layers<'a>(ids: &BTreeSet<&'a str>) -> BTreeMap<&'a str, f32> {
    ids.iter()
        .enumerate()
        .map(|(i, &id)| (id, (i + 1) as f32))
        .collect()
}

fn texture_array(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    assets: &rgine_runtime::Residency,
    ids: &BTreeSet<&str>,
    [width, height]: [u32; 2],
    srgb: bool,
) -> Result<wgpu::TextureView> {
    let mip_levels = width.max(height).ilog2() + 1;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("material texture array"),
        size: wgpu::Extent3d {
            width,
            height,
            // WebGL2 binds a texture with one layer as a plain one, and an array
            // sampler then reads black.
            depth_or_array_layers: (ids.len() as u32 + 1).max(2),
        },
        mip_level_count: mip_levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: if srgb {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        },
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let decode: [f32; 256] = std::array::from_fn(|i| {
        let c = i as f32 / 255.;
        if !srgb {
            c
        } else if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    });
    for (layer, id) in std::iter::once(None)
        .chain(ids.iter().copied().map(Some))
        .enumerate()
    {
        let mut pixels = match id {
            Some(id) => {
                let image = assets
                    .image(id)
                    .with_context(|| format!("missing graphics texture {id}"))?;
                scale(
                    &image.rgba,
                    [image.width, image.height],
                    [width, height],
                    srgb,
                    &decode,
                )
            }
            None => vec![255; (width * height * 4) as usize],
        };
        let (mut w, mut h) = (width, height);
        for mip in 0..mip_levels {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: mip,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: layer as u32,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                &pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * 4),
                    rows_per_image: Some(h),
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
            if mip + 1 < mip_levels {
                let next = [(w / 2).max(1), (h / 2).max(1)];
                pixels = scale(&pixels, [w, h], next, srgb, &decode);
                [w, h] = next;
            }
        }
    }
    Ok(texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    }))
}

/// Resize one map. A smaller result averages the covered texels in linear light,
/// and a larger one repeats the nearest texel.
fn scale(source: &[u8], from: [u32; 2], to: [u32; 2], srgb: bool, decode: &[f32; 256]) -> Vec<u8> {
    if from == to {
        return source.to_vec();
    }
    let covered = |at: u32, from: u32, to: u32| {
        if to >= from {
            let nearest = (2 * at + 1) * from / (2 * to);
            nearest..nearest + 1
        } else {
            at * from / to..((at + 1) * from).div_ceil(to)
        }
    };
    let mut result = Vec::with_capacity((to[0] * to[1] * 4) as usize);
    for y in 0..to[1] {
        for x in 0..to[0] {
            let mut color = [0.; 4];
            let mut count = 0.;
            for row in covered(y, from[1], to[1]) {
                for col in covered(x, from[0], to[0]) {
                    let at = ((row * from[0] + col) * 4) as usize;
                    for (sum, &value) in color[..3].iter_mut().zip(&source[at..at + 3]) {
                        *sum += decode[value as usize];
                    }
                    color[3] += f32::from(source[at + 3]) / 255.;
                    count += 1.;
                }
            }
            for (channel, c) in color.into_iter().enumerate() {
                let c = c / count;
                let c = if !srgb || channel == 3 {
                    c
                } else if c <= 0.0031308 {
                    c * 12.92
                } else {
                    1.055 * c.powf(1. / 2.4) - 0.055
                };
                result.push((c * 255.).round() as u8);
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_scale_by_area_in_linear_light() {
        let linear: [f32; 256] = std::array::from_fn(|i| i as f32 / 255.);
        let row =
            |values: &[u8]| -> Vec<u8> { values.iter().flat_map(|v| [*v, *v, *v, 255]).collect() };
        let scaled = |values: &[u8], to| {
            scale(
                &row(values),
                [values.len() as u32, 1],
                [to, 1],
                false,
                &linear,
            )
        };
        assert_eq!(scaled(&[0, 255, 0, 255], 2), row(&[128, 128]));
        assert_eq!(scaled(&[0, 90, 180], 1), row(&[90]));
        // No texel is left out when the sizes do not divide.
        assert_eq!(scaled(&[0, 100, 200], 2), row(&[50, 150]));
        assert_eq!(scaled(&[10, 20], 4), row(&[10, 10, 20, 20]));
        assert_eq!(scaled(&[10, 20], 2), row(&[10, 20]));
    }
}
