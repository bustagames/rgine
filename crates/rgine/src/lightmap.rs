//! Deterministic offline UV bake for an authored static receiver.
use crate::workspace::{Workspace, atomic_write};
use anyhow::{Context, Result, ensure};
use clap::Args;
use glam::{Vec2, Vec3};
use rgine_runtime::Mesh;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Args, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Request {
    #[arg(long)]
    scene: String,
    #[arg(long)]
    entity: String,
    /// Square output edge. Use a non-overlapping UV layout on the receiver.
    #[arg(long, default_value_t = 128)]
    #[serde(default = "default_size")]
    size: u32,
}

fn default_size() -> u32 {
    128
}

pub fn bake(workspace: &Workspace, request: Request) -> Result<Value> {
    ensure!(
        (16..=512).contains(&request.size),
        "lightmap size must be between 16 and 512"
    );
    let project = workspace.load()?;
    let scene = project
        .scenes
        .get(&request.scene)
        .context("unknown scene")?;
    let entity = scene
        .entities
        .iter()
        .find(|entity| entity.id == request.entity)
        .context("unknown entity")?;
    ensure!(
        !entity.movable && entity.skin.is_none(),
        "lightmap receiver must be a static mesh"
    );
    let asset = entity
        .components
        .asset
        .as_ref()
        .context("lightmap receiver needs a mesh")?;
    let source = project
        .sources
        .get(&project.manifest.assets[asset].path)
        .context("missing receiver mesh")?;
    let mesh = Mesh::decode(source)?;
    ensure!(
        mesh.has_uv,
        "lightmap receiver needs an RGM2 or RGM3 UV layout"
    );
    let occluders: Vec<_> = scene
        .entities
        .iter()
        .filter(|other| other.components.occluder && other.id != entity.id)
        .map(|other| {
            (
                Vec3::from_array(other.position),
                Vec3::from_array(other.components.bounds.unwrap()) * 0.5,
            )
        })
        .collect();
    let offset = Vec3::from_array(entity.position);
    let light = &scene.lighting;
    let sun = Vec3::from_array(light.direction).normalize_or_zero();
    let size = request.size;
    let mut pixels = vec![0_u8; (size * size * 4) as usize];
    let mut spent = 0_u64;
    let mut covered = 0;
    for (triangle, vertices) in mesh.vertices.as_chunks::<3>().0.iter().enumerate() {
        let uv = vertices.map(|v| Vec2::new(v[6], v[7]));
        let position = vertices.map(|v| Vec3::new(v[0], v[1], v[2]) + offset);
        let a = uv[1] - uv[0];
        let b = uv[2] - uv[0];
        let area = a.perp_dot(b);
        if area.abs() < 1e-12 {
            continue;
        }
        let bounds_lo = (uv[0].min(uv[1]).min(uv[2]) * size as f32).floor();
        let bounds_hi = (uv[0].max(uv[1]).max(uv[2]) * size as f32).ceil();
        let x = bounds_lo.x as u32..(bounds_hi.x as u32).min(size);
        let y = bounds_lo.y as u32..(bounds_hi.y as u32).min(size);
        spent += (x.len() * y.len()) as u64;
        ensure!(
            spent <= 16_777_216,
            "lightmap UV workload exceeds the bake limit"
        );
        let normal = (position[1] - position[0])
            .cross(position[2] - position[0])
            .normalize_or_zero();
        let normals = mesh
            .normals
            .get(3 * triangle..3 * triangle + 3)
            .map_or([normal; 3], |values| {
                [values[0].into(), values[1].into(), values[2].into()]
            });
        for row in y {
            for column in x.clone() {
                let texel = (Vec2::new(column as f32, row as f32) + 0.5) / size as f32;
                let from = texel - uv[0];
                let v = from.perp_dot(b) / area;
                let w = a.perp_dot(from) / area;
                let u = 1. - v - w;
                if u < 0. || v < 0. || w < 0. {
                    continue;
                }
                let norm = (normals[0] * u + normals[1] * v + normals[2] * w).normalize_or_zero();
                let point = position[0] * u + position[1] * v + position[2] * w;
                let blocked = occluders
                    .iter()
                    .any(|&(center, half)| ray_box(point + norm * 0.001, sun, center, half));
                let diffuse = if blocked { 0. } else { norm.dot(sun).max(0.) };
                let irradiance = (Vec3::from_array(light.ambient)
                    + diffuse * Vec3::from_array(light.sunlight))
                .clamp(Vec3::ZERO, Vec3::ONE);
                let at = ((row * size + column) * 4) as usize;
                covered += usize::from(pixels[at + 3] == 0);
                pixels[at..at + 4].copy_from_slice(
                    &irradiance
                        .extend(1.)
                        .to_array()
                        .map(|value| (value * 255.).round() as u8),
                );
            }
        }
    }
    ensure!(
        covered > 0,
        "no lightmap texels were covered by the receiver UVs"
    );
    // Fill a small UV border so the first couple of filtered levels do not
    // mix empty black texels into a lit chart.
    for _ in 0..4 {
        let previous = pixels.clone();
        for y in 0..size as i32 {
            for x in 0..size as i32 {
                let index = ((y * size as i32 + x) * 4) as usize;
                if previous[index + 3] != 0 {
                    continue;
                }
                for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let (near_x, near_y) = (x + dx, y + dy);
                    if !(0..size as i32).contains(&near_x) || !(0..size as i32).contains(&near_y) {
                        continue;
                    }
                    let near = ((near_y * size as i32 + near_x) * 4) as usize;
                    if previous[near + 3] != 0 {
                        pixels[index..index + 4].copy_from_slice(&previous[near..near + 4]);
                        break;
                    }
                }
            }
        }
    }
    let mut bytes = Vec::new();
    {
        let mut png = png::Encoder::new(&mut bytes, size, size);
        png.set_color(png::ColorType::Rgba);
        png.set_depth(png::BitDepth::Eight);
        let mut writer = png.write_header()?;
        writer.write_image_data(&pixels)?;
        writer.finish()?;
    }
    let digest = blake3::hash(&bytes).to_hex().to_string();
    let path = workspace
        .artifacts()?
        .join("cache")
        .join(format!("lightmap-{digest}.png"));
    atomic_write(&path, &bytes)?;
    Ok(
        json!({"path":path,"digest":digest,"revision":project.revision,"scene":request.scene,
        "entity":request.entity,"size":size,"coveredTexels":covered,"format":"linear-rgba8"}),
    )
}

fn ray_box(origin: Vec3, direction: Vec3, center: Vec3, half: Vec3) -> bool {
    let (mut enter, mut exit) = (0.001_f32, f32::INFINITY);
    for axis in 0..3 {
        let point = origin[axis] - center[axis];
        let ray = direction[axis];
        if ray.abs() <= 1e-8 {
            if point.abs() >= half[axis] {
                return false;
            }
        } else {
            let low = (-half[axis] - point) / ray;
            let high = (half[axis] - point) / ray;
            enter = enter.max(low.min(high));
            exit = exit.min(low.max(high));
        }
    }
    enter < exit
}
