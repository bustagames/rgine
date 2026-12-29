//! Authored inputs for the engine's world passes.
use crate::{Asset, Residency, project::valid_id};
use anyhow::{Result, ensure};
use glam::Vec3;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_MESH_SURFACES: usize = 32;
pub const MAX_LIGHT_PROBES: usize = 8;
pub const MAX_REFLECTION_PROBES: usize = 4;

#[derive(Clone, Debug, Default, Deserialize, Serialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct SceneGraphics {
    pub surfaces: BTreeMap<String, MeshSurface>,
    /// Maximum dimension of the shared material texture arrays. Defaults to 256.
    pub texture_edge: Option<u32>,
    pub post: Option<PostProcessing>,
    pub light_probes: Vec<LightProbe>,
    pub reflection_probes: Vec<ReflectionProbe>,
    /// On the advanced tier, probes also reflect direct light received this frame.
    pub dynamic_bounce: bool,
}

impl SceneGraphics {
    pub fn is_empty(&self) -> bool {
        self.surfaces.is_empty()
            && self.texture_edge.is_none()
            && self.post.is_none()
            && self.light_probes.is_empty()
            && self.reflection_probes.is_empty()
            && !self.dynamic_bounce
    }

    pub(crate) fn validate(&self, assets: &BTreeMap<String, Asset>) -> Result<()> {
        ensure!(
            self.texture_edge.is_none_or(|n| (16..=512).contains(&n)),
            "graphics.texture_edge must be between 16 and 512"
        );
        ensure!(
            self.surfaces.len() <= MAX_MESH_SURFACES && self.surfaces.keys().all(|id| valid_id(id)),
            "graphics requires valid IDs and at most {MAX_MESH_SURFACES} mesh surfaces"
        );
        for (id, surface) in &self.surfaces {
            ensure!(surface.valid(), "invalid mesh surface {id}");
        }
        ensure!(
            self.light_probes.len() <= MAX_LIGHT_PROBES
                && self.light_probes.iter().all(LightProbe::valid),
            "invalid light probes or more than {MAX_LIGHT_PROBES} light probes"
        );
        ensure!(
            self.reflection_probes.len() <= MAX_REFLECTION_PROBES
                && self.reflection_probes.iter().all(ReflectionProbe::valid),
            "invalid reflection probes or more than {MAX_REFLECTION_PROBES} reflection probes"
        );
        ensure!(
            self.post.is_none_or(PostProcessing::valid),
            "invalid post-processing settings"
        );
        for id in self.color_assets().into_iter().chain(self.data_assets()) {
            ensure!(
                assets
                    .get(id)
                    .is_some_and(|asset| asset.path.ends_with(".png")),
                "graphics texture {id} must be a registered PNG asset"
            );
        }
        Ok(())
    }

    pub fn color_assets(&self) -> BTreeSet<&str> {
        self.surfaces
            .values()
            .flat_map(|surface| {
                [
                    surface.base_color_texture.as_deref(),
                    surface.emissive_texture.as_deref(),
                ]
                .into_iter()
                .flatten()
            })
            .chain(
                self.reflection_probes
                    .iter()
                    .map(|probe| probe.panorama.as_str()),
            )
            .collect()
    }

    pub fn data_assets(&self) -> BTreeSet<&str> {
        self.surfaces
            .values()
            .flat_map(|surface| {
                [
                    surface.normal_texture.as_deref(),
                    surface.metallic_roughness_texture.as_deref(),
                    surface.occlusion_texture.as_deref(),
                    surface.lightmap.as_deref(),
                ]
                .into_iter()
                .flatten()
            })
            .collect()
    }

    /// The dimensions at which the renderer uploads a group of material maps.
    pub fn texture_size(&self, names: &BTreeSet<&str>, assets: &Residency) -> [u32; 2] {
        let cap = self.texture_edge.unwrap_or(256).clamp(1, 512);
        names
            .iter()
            .filter_map(|id| assets.image(id))
            .fold([1, 1], |size, image| {
                [
                    size[0].max(image.width.min(cap)),
                    size[1].max(image.height.min(cap)),
                ]
            })
    }

    pub fn texture_bytes(&self, assets: &Residency) -> u64 {
        [self.color_assets(), self.data_assets()]
            .iter()
            .map(|names| {
                if names.is_empty() {
                    return 0;
                }
                let [mut width, mut height] = self.texture_size(names, assets);
                let mut pixels = 0;
                loop {
                    pixels += u64::from(width) * u64::from(height);
                    if width == 1 && height == 1 {
                        break;
                    }
                    width = (width / 2).max(1);
                    height = (height / 2).max(1);
                }
                pixels * 4 * (names.len() + 1) as u64
            })
            .sum()
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct MeshSurface {
    pub base_color: [f32; 3],
    pub base_color_texture: Option<String>,
    pub normal_texture: Option<String>,
    pub normal_strength: f32,
    /// Roughness is green and metallic is blue, as in glTF.
    pub metallic_roughness_texture: Option<String>,
    pub roughness: f32,
    pub metallic: f32,
    /// Ambient occlusion is read from the red channel.
    pub occlusion_texture: Option<String>,
    pub emissive_texture: Option<String>,
    pub emissive: Option<[f32; 3]>,
    /// Linear irradiance, sampled in the mesh's UV coordinates.
    pub lightmap: Option<String>,
    pub lightmap_strength: f32,
}

impl Default for MeshSurface {
    fn default() -> Self {
        Self {
            base_color: [1.; 3],
            base_color_texture: None,
            normal_texture: None,
            normal_strength: 1.,
            metallic_roughness_texture: None,
            roughness: 0.5,
            metallic: 0.,
            occlusion_texture: None,
            emissive_texture: None,
            emissive: None,
            lightmap: None,
            lightmap_strength: 1.,
        }
    }
}

impl MeshSurface {
    fn valid(&self) -> bool {
        color(self.base_color, 1.)
            && self.emissive.is_none_or(|value| color(value, 32.))
            && (0. ..=1.).contains(&self.roughness)
            && (0. ..=1.).contains(&self.metallic)
            && (0. ..=4.).contains(&self.normal_strength)
            && (0. ..=32.).contains(&self.lightmap_strength)
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ToneMapping {
    None,
    Reinhard,
    #[default]
    Aces,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct PostProcessing {
    pub hdr: bool,
    pub tone_mapping: ToneMapping,
    /// Exposure in stops.
    pub exposure: f32,
    pub saturation: f32,
    pub vignette: f32,
    pub bloom: f32,
}

impl Default for PostProcessing {
    fn default() -> Self {
        Self {
            hdr: true,
            tone_mapping: ToneMapping::Aces,
            exposure: 0.,
            saturation: 1.,
            vignette: 0.,
            bloom: 0.,
        }
    }
}

impl PostProcessing {
    fn valid(self) -> bool {
        (-8. ..=8.).contains(&self.exposure)
            && (0. ..=2.).contains(&self.saturation)
            && (0. ..=1.).contains(&self.vignette)
            && (0. ..=4.).contains(&self.bloom)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LightProbe {
    pub position: [f32; 3],
    pub radius: f32,
    /// Baked hemispherical irradiance from above and below.
    pub upper: [f32; 3],
    pub lower: [f32; 3],
    /// Optional first-bounce surface used by the advanced tier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounce: Option<BounceSurface>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BounceSurface {
    pub normal: [f32; 3],
    pub albedo: [f32; 3],
}

impl LightProbe {
    fn valid(&self) -> bool {
        position(self.position)
            && (0.01..=1e4).contains(&self.radius)
            && color(self.upper, 32.)
            && color(self.lower, 32.)
            && self.bounce.is_none_or(|surface| {
                Vec3::from_array(surface.normal).try_normalize().is_some()
                    && color(surface.albedo, 1.)
            })
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReflectionProbe {
    pub position: [f32; 3],
    pub radius: f32,
    /// Baked equirectangular sRGB panorama.
    pub panorama: String,
    pub intensity: f32,
}

impl ReflectionProbe {
    fn valid(&self) -> bool {
        position(self.position)
            && (0.01..=1e4).contains(&self.radius)
            && (0. ..=32.).contains(&self.intensity)
    }
}

fn position(value: [f32; 3]) -> bool {
    value.into_iter().all(|v| v.abs() <= 1e6)
}

fn color(value: [f32; 3], limit: f32) -> bool {
    value.into_iter().all(|v| (0. ..=limit).contains(&v))
}
