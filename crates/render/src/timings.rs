use super::*;
use std::sync::mpsc;

#[derive(Debug)]
pub struct AdapterUnavailable;

impl std::fmt::Display for AdapterUnavailable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("no compatible graphics adapter is available")
    }
}

impl std::error::Error for AdapterUnavailable {}

/// Resolve completed batches of timestamp pairs. Normal rendering allocates no queries.
const BATCH_FRAMES: u32 = wgpu::QUERY_SET_MAX_QUERIES / 2;

pub struct Offscreen {
    pub(super) renderer: Renderer,
    view: wgpu::TextureView,
    size: [u32; 2],
    resolve: Option<wgpu::Buffer>,
    readback: Option<wgpu::Buffer>,
    pending: Option<std::ops::Range<u32>>,
    pub backend: String,
    pub adapter: String,
    pub tier: rgine_runtime::Tier,
}

impl Offscreen {
    pub fn gpu_assets(&self) -> GpuAssets {
        self.renderer.gpu_assets()
    }

    /// Pass this to `Residency::track_gpu` after each frame.
    pub fn gpu_work(&mut self) -> rgine_runtime::GpuWork {
        self.renderer.gpu_work()
    }

    /// Memory behind every buffer and texture, render targets included. Only
    /// Vulkan and Direct3D 12 report it, in builds with `gpu-counters`.
    pub fn allocated_bytes(&self) -> Option<u64> {
        let counters = self.renderer.device.get_internal_counters().hal;
        let bytes = counters.buffer_memory.read() + counters.texture_memory.read();
        u64::try_from(bytes).ok().filter(|bytes| *bytes > 0)
    }

    /// Wait until every submitted frame has ended.
    pub fn wait(&self) -> Result<()> {
        self.renderer.device.poll(wgpu::PollType::Wait)?;
        Ok(())
    }

    pub fn mesh_draw_calls(&self) -> u32 {
        self.renderer.mesh_draw_calls
    }

    pub fn mesh_instances(&self) -> u32 {
        self.renderer.mesh_instances
    }

    pub fn occluded_entities(&self) -> u32 {
        self.renderer.occluded_entities
    }

    pub fn render_target_bytes(&self) -> u64 {
        self.renderer.target_bytes()
    }

    pub fn graphics_report(&self, scene: &rgine_runtime::Scene) -> serde_json::Value {
        self.renderer.graphics_report(scene)
    }

    pub fn gpu_particle_stats(&self) -> Option<(u32, u64, u64)> {
        self.renderer
            .sprites
            .as_ref()
            .and_then(crate::sprites::Batch::gpu_particle_stats)
    }

    pub fn instance_upload_bytes(&self) -> u64 {
        self.renderer.instance_upload_bytes
    }

    pub fn skin_upload_bytes(&self) -> u64 {
        self.renderer.skin_upload_bytes
    }

    pub fn timestamps_supported(&self) -> bool {
        self.readback.is_some()
    }

    pub fn new(frames: u32) -> Result<Self> {
        Self::with_size(frames, [1280, 720])
    }

    pub fn with_size(frames: u32, size: [u32; 2]) -> Result<Self> {
        Self::for_tiers(frames, size, &Default::default())
    }

    pub fn for_tiers(
        frames: u32,
        [width, height]: [u32; 2],
        range: &rgine_runtime::TierRange,
    ) -> Result<Self> {
        anyhow::ensure!(
            (1..=4096).contains(&width) && (1..=4096).contains(&height),
            "profile dimensions out of bounds"
        );
        anyhow::ensure!((1..=100_000).contains(&frames), "invalid sample count");
        let instance = wgpu::Instance::default();
        let adapter = match pollster::block_on(instance.request_adapter(&Default::default())) {
            Ok(adapter) => adapter,
            Err(wgpu::RequestAdapterError::NotFound { .. }) => {
                return Err(AdapterUnavailable.into());
            }
            Err(error) => return Err(error.into()),
        };
        let info = adapter.get_info();
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut renderer = pollster::block_on(Renderer::new(&adapter, format, true, range))?;
        let device = &renderer.device;
        let view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("offscreen profiling"),
                size,
                format,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let mut resolve = None;
        let mut readback = None;
        if device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            renderer.timestamps = Some(device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("geometry"),
                ty: wgpu::QueryType::Timestamp,
                count: (frames * 2).min(wgpu::QUERY_SET_MAX_QUERIES),
            }));
            resolve = Some(device.create_buffer(&wgpu::BufferDescriptor {
                size: 16 * u64::from(frames.min(BATCH_FRAMES)),
                label: None,
                mapped_at_creation: false,
                usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            }));
            readback = Some(device.create_buffer(&wgpu::BufferDescriptor {
                size: 16 * u64::from(frames),
                label: None,
                mapped_at_creation: false,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            }));
        }
        Ok(Self {
            tier: renderer.tier,
            renderer,
            view,
            size: [width, height],
            resolve,
            readback,
            pending: None,
            backend: format!("{:?}", info.backend),
            adapter: info.name,
        })
    }

    pub fn draw(
        &mut self,
        session: &Session,
        sample: Option<u32>,
    ) -> Result<(u32, std::time::Duration)> {
        let start = std::time::Instant::now();
        let r = &mut self.renderer;
        let query_range = sample.map(|index| {
            let first = index % BATCH_FRAMES * 2;
            first..first + 2
        });
        let encoder = r.draw(session, &self.view, self.size, query_range)?;
        r.queue.submit([encoder.finish()]);
        r.frame_submitted();
        let elapsed = start.elapsed();
        let triangles = r.submitted_triangles();
        if let Some(index) = sample
            && r.timestamps.is_some()
        {
            self.pending = Some(index - index % BATCH_FRAMES..index + 1);
        }
        if self
            .pending
            .as_ref()
            .is_some_and(|range| range.len() == BATCH_FRAMES as usize)
        {
            self.resolve_pending()?;
        }
        Ok((triangles, elapsed))
    }

    fn resolve_pending(&mut self) -> Result<()> {
        let r = &self.renderer;
        if let (Some(set), Some(resolve), Some(dest), Some(range)) =
            (&r.timestamps, &self.resolve, &self.readback, &self.pending)
        {
            // Metal can return zero fragment-end timestamps if resolved before
            // the last render command buffer completes. Wait once per batch.
            r.device.poll(wgpu::PollType::Wait)?;
            let count = range.end - range.start;
            let mut encoder = r.device.create_command_encoder(&Default::default());
            encoder.resolve_query_set(set, 0..count * 2, resolve, 0);
            encoder.copy_buffer_to_buffer(
                resolve,
                0,
                dest,
                16 * u64::from(range.start),
                16 * u64::from(count),
            );
            r.queue.submit([encoder.finish()]);
            self.pending = None;
        }
        Ok(())
    }

    pub fn finish(&mut self) -> Result<Vec<f64>> {
        self.resolve_pending()?;
        let r = &self.renderer;
        let Some(buffer) = &self.readback else {
            r.device.poll(wgpu::PollType::Wait)?;
            return Ok(vec![]);
        };
        let (tx, rx) = mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = tx.send(result);
            });
        r.device.poll(wgpu::PollType::Wait)?;
        rx.recv()??;
        let data = buffer.slice(..).get_mapped_range();
        let period = f64::from(r.queue.get_timestamp_period()) / 1_000_000.;
        let mut values = vec![];
        for &[begin, end] in bytemuck::cast_slice::<u8, [u64; 2]>(&data) {
            if begin != 0 && end != u64::MAX && end > begin {
                values.push((end - begin) as f64 * period);
            }
        }
        drop(data);
        buffer.unmap();
        Ok(values)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "game-modules")]
    use rgine_runtime::Input;
    use rgine_runtime::Project;
    use serde_json::json;
    #[cfg(feature = "game-modules")]
    use std::collections::BTreeMap;

    fn sample(path: &str) -> Result<Project> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
        let root = root.join(path);
        let manifest = std::fs::read_to_string(root.join("game.toml"))?;
        let (data_manifest, _) = manifest
            .split_once("[[modules]]")
            .unwrap_or((&manifest, ""));
        let authored = Project::read(|name| Ok(std::fs::read(root.join(name))?))?;
        Project::read(|name| {
            if name == "game.toml" {
                return Ok(data_manifest.as_bytes().to_vec());
            }
            if authored.manifest.scenes.values().any(|scene| scene == name) {
                let mut scene: serde_json::Value = serde_json::from_slice(&authored.sources[name])?;
                scene
                    .as_object_mut()
                    .expect("scene object")
                    .remove("gameplay");
                scene["static_scene"] = serde_json::Value::Bool(true);
                return Ok(serde_json::to_vec(&scene)?);
            }
            Ok(authored.sources[name].to_vec())
        })
    }

    /// Mesh sections with every kind of map, a baked lightmap and both kinds of probe.
    fn mapped_surfaces() -> Result<Project> {
        // Two sections of smooth geometry: one quad each, side by side.
        let mut panel = b"RGM3".to_vec();
        for word in [2_u32, 1, 2, 2, 2] {
            panel.extend(word.to_le_bytes());
        }
        for left in [-1., 0.] {
            for [u, v] in [[0., 0.], [1., 0.], [1., 1.], [0., 0.], [1., 1.], [0., 1.]] {
                let position = [left + u, v, 0.];
                let vertex = [1., 1., 1., u, 1. - v, 0., 0., 1., 1., 0., 0., 1.];
                for value in position.into_iter().chain(vertex) {
                    panel.extend(f32::to_le_bytes(value));
                }
            }
        }
        let map = |size: u32| -> Result<Vec<u8>> {
            let mut bytes = Vec::new();
            let mut encoder = png::Encoder::new(&mut bytes, size, size);
            encoder.set_color(png::ColorType::Rgba);
            encoder
                .write_header()?
                .write_image_data(&vec![128; (4 * size * size) as usize])?;
            Ok(bytes)
        };
        let materials = json!({"1":"tiles", "2":"lamp"});
        let scene = json!({"version":1, "id":"room", "static_scene":true, "entities":[
            {"id":"wall", "position":[0,0,-3],
             "components":{"asset":"panel", "mesh_materials":materials}},
            {"id":"door", "movable":true, "position":[0,0,-2],
             "components":{"asset":"panel", "mesh_materials":materials}}],
            "graphics":{"texture_edge":64, "surfaces":{
                "tiles":{"base_color_texture":"color", "normal_texture":"normal",
                    "metallic_roughness_texture":"rough", "occlusion_texture":"occlusion",
                    "lightmap":"baked"},
                "lamp":{"emissive_texture":"glow"}},
                "light_probes":[{"position":[0,1,-2], "radius":4, "upper":[1,1,1], "lower":[0,0,0]}],
                "reflection_probes":[{"position":[0,1,-2], "radius":4, "panorama":"around",
                    "intensity":1}]}});
        Project::read(|path| {
            Ok(match path {
                "game.toml" => br#"version=1
name="Mapped surfaces"
description="Engine-owned fixture for the memory of material maps"
entry="room"
actions=[]
[scenes]
room="room.json"
[assets]
panel={path="panel.rgm"}
color={path="color.png"}
glow={path="glow.png"}
around={path="around.png"}
normal={path="normal.png"}
rough={path="rough.png"}
occlusion={path="occlusion.png"}
baked={path="baked.png"}
"#
                .to_vec(),
                "room.json" => serde_json::to_vec(&scene)?,
                "panel.rgm" => panel.clone(),
                // The scene's limit shrinks this one. Smaller maps grow to fill their array.
                "color.png" => map(128)?,
                "glow.png" => map(16)?,
                path if path.ends_with(".png") => map(64)?,
                _ => anyhow::bail!("unexpected fixture file {path}"),
            })
        })
    }

    /// Bytes that the renderer allocates for a project's first scene and its material maps.
    fn admitted(target: &mut Offscreen, project: Project) -> Result<u64> {
        let game = Session::start(project, 1)?;
        target.draw(&game, None)?;
        let used = target.gpu_assets();
        let used = used.bytes() - used.sprite_bytes;
        let id = &game.frame.scene;
        let planned = rgine_runtime::scene_gpu_bytes(&game.project.scenes[id], &game.assets);
        assert!(
            used <= planned && planned <= used + used / 4 + 4096,
            "{} {id}: uses {used}, planned {planned}",
            game.project.manifest.name
        );
        Ok(used)
    }

    #[test]
    #[ignore = "requires an offscreen graphics adapter"]
    fn scene_admission_covers_what_the_renderer_allocates() -> Result<()> {
        let mut checked = 0;
        let mut target = Offscreen::with_size(1, [64, 64])?;
        for path in [
            "fixtures/lod",
            "fixtures/materials",
            "fixtures/memory",
            "fixtures/signal-vault",
            "fixtures/views",
        ] {
            let sample = sample(path)?;
            for id in sample.scenes.keys() {
                let mut project =
                    Project::read_cached(Some(&sample), |name| Ok(sample.sources[name].clone()))?;
                project.manifest.entry.clone_from(id);
                admitted(&mut target, project)?;
                checked += 1;
            }
        }
        assert!(checked > 5, "only {checked} scenes started");
        Ok(())
    }

    #[test]
    #[ignore = "requires an offscreen graphics adapter"]
    fn scene_admission_covers_material_maps_and_probes() -> Result<()> {
        let mut target = Offscreen::with_size(1, [64, 64])?;
        let used = admitted(&mut target, mapped_surfaces()?)?;
        // Three color and four data maps, each group with a blank layer, at 64 pixels with mips.
        let maps = 4 * 5461 * (3 + 1 + 4 + 1);
        assert!(used > maps, "uses {used}, the maps alone take {maps}");
        Ok(())
    }

    #[test]
    #[ignore = "requires an offscreen graphics adapter"]
    fn replaced_scenes_stay_pending_until_their_frames_end() -> Result<()> {
        let mut game = Session::start(sample("fixtures/contracts")?, 1)?;
        let mut target = Offscreen::with_size(1, [64, 64])?;
        target.draw(&game, None)?;
        game.assets.track_gpu(target.gpu_work());
        let live = target.gpu_assets().bytes();
        assert!(live > 0);
        // A new revision rebuilds the scene and drops what the first frame used.
        game.project.revision.push('x');
        target.draw(&game, None)?;
        let work = target.gpu_work();
        assert!(work.retired_bytes > 0 && work.submitted == 2);
        game.assets.track_gpu(rgine_runtime::GpuWork {
            completed: 1,
            ..work
        });
        assert_eq!(game.memory()["gpu"]["pendingBytes"], work.retired_bytes);
        target.finish()?;
        let work = target.gpu_work();
        assert_eq!((work.submitted, work.completed), (2, 2));
        game.assets.track_gpu(work);
        assert_eq!(game.memory()["gpu"]["pendingBytes"], 0);
        assert_eq!(game.memory()["gpu"]["bytes"], live);
        Ok(())
    }

    #[test]
    #[ignore = "requires an offscreen graphics adapter"]
    #[cfg(feature = "game-modules")]
    fn visibility_changes_keep_the_scene_material_texture() -> Result<()> {
        let mut atlas = Vec::new();
        let mut encoder = png::Encoder::new(&mut atlas, 1024, 1024);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()?
            .write_image_data(&[200; 1024 * 1024 * 4])?;
        let files = BTreeMap::from([
            (
                "game.toml",
                br#"version = 1
name = "Visibility"
description = "Toggle a static entity"
entry = "room"
actions = ["toggle"]
[scenes]
room = "room.json"
[assets.atlas]
path = "atlas.png"
[[modules]]
id = "render-test"
interface = "v1"
state_version = 1
scenes = ["room"]
capabilities = ["presentation"]
"#
                .to_vec(),
            ),
            (
                "room.json",
                br#"{"version":1,"id":"room","gameplay":"render-test","data":{"probe":"visibility"},"material_atlas":"atlas",
                    "material_mips":4,"entities":[{"id":"crate","position":[0,0.5,-3],
                    "components":{"bounds":[1,1,1],"color":[255,0,0]}}]}"#
                    .to_vec(),
            ),
            ("atlas.png", atlas),
        ]);
        let mut game = Session::start(Project::read(|path| Ok(files[path].clone()))?, 1)?;
        let toggle = Input {
            actions: vec!["toggle".into()],
            ..Default::default()
        };
        let mut target = Offscreen::with_size(1, [64, 64])?;
        let shown = target.draw(&game, None)?.0;
        assert!(shown > 0);
        let texture = target.renderer.material.view.clone();
        game.step(&toggle)?;
        assert_eq!(target.draw(&game, None)?.0, 0);
        game.step(&toggle)?;
        assert_eq!(target.draw(&game, None)?.0, shown);
        assert!(target.renderer.material.view == texture);
        Ok(())
    }
}
