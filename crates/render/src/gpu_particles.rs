//! GPU expansion of the fixed-tick particle pool's immutable spawn records.
use super::*;
use rgine_runtime::ParticleRevision;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Instance {
    origin_velocity: [f32; 4],
    acceleration_size: [f32; 4],
    life: [u32; 2],
    atlas: [f32; 4],
    start_color: [f32; 4],
    end_color: [f32; 4],
    spin_lit: [f32; 2],
}

const _: () = assert!(size_of::<Instance>() as u64 == rgine_runtime::GPU_PARTICLE_RECORD_BYTES);

pub(super) struct GpuParticles {
    pipeline: wgpu::RenderPipeline,
    clock: wgpu::Buffer,
    clock_binding: wgpu::BindGroup,
    buffer: wgpu::Buffer,
    instances: Vec<Instance>,
    revision: Option<ParticleRevision>,
    atlas_grid: [u32; 2],
    pub capacity: usize,
    pub upload_bytes: u64,
}

impl GpuParticles {
    pub fn new(
        renderer: &Renderer,
        project: &Project,
        atlas: &wgpu::BindGroupLayout,
        lighting: &wgpu::BindGroupLayout,
        capacity: usize,
    ) -> Result<Self> {
        let device = &renderer.device;
        let shader = shaders::module(device, project, shaders::GPU_PARTICLES)?;
        let clock_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("particle viewport and tick"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(32),
                },
                count: None,
            }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("GPU particles"),
            bind_group_layouts: &[atlas, lighting, &clock_layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("GPU particles"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("particle_vertex"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        0=>Float32x4, 1=>Float32x4, 2=>Uint32x2, 3=>Float32x4,
                        4=>Float32x4, 5=>Float32x4, 6=>Float32x2
                    ],
                }],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth24Plus,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Always,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(if linear_attachment(renderer.format) {
                    "particle_fragment"
                } else {
                    "particle_encode_srgb"
                }),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: renderer.format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            cache: None,
            multiview: None,
        });
        let clock = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("particle viewport and tick"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let clock_binding = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("particle viewport and tick"),
            layout: &clock_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: clock.as_entire_binding(),
            }],
        });
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("particle spawn records"),
            size: (capacity * size_of::<Instance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Ok(Self {
            pipeline,
            clock,
            clock_binding,
            buffer,
            instances: Vec::with_capacity(capacity),
            revision: None,
            atlas_grid: [0; 2],
            capacity,
            upload_bytes: 0,
        })
    }

    pub fn prepare(&mut self, queue: &wgpu::Queue, game: &Session, grid: [u32; 2]) {
        self.upload_bytes = 0;
        if self.revision.as_ref() != game.particle_revision() || self.atlas_grid != grid {
            self.revision = game.particle_revision().cloned();
            self.atlas_grid = grid;
            self.instances.clear();
            self.instances.extend(game.particle_spawns().map(|p| {
                let [x, y] = p.start;
                let [vx, vy] = p.velocity;
                let [ax, ay] = p.acceleration;
                let [start_size, end_size] = p.size.map(|n| n as f32);
                let [u, v, width, height] = p.sprite.map(|n| n as f32);
                let [w, h] = grid.map(|n| n as f32);
                Instance {
                    origin_velocity: [x, y, vx, vy],
                    acceleration_size: [ax, ay, start_size, end_size],
                    life: [p.born as u32, p.lifetime],
                    atlas: [u / w, v / h, width / w, height / h],
                    start_color: p.visual.color[0],
                    end_color: p.visual.color[1],
                    spin_lit: [p.visual.spin, f32::from(p.lit)],
                }
            }));
            if !self.instances.is_empty() {
                let data = bytemuck::cast_slice(&self.instances);
                queue.write_buffer(&self.buffer, 0, data);
                self.upload_bytes = data.len() as u64;
            }
        }
        if !self.instances.is_empty() {
            // The life subtraction wraps in the shader, and lifetimes are under 600 ticks.
            let viewport = game.frame.viewport;
            let fit = game.frame.sprite_fit();
            let frame = [
                viewport.width,
                viewport.height,
                game.frame.tick as u32,
                rgine_runtime::TICK_RATE,
                fit.scale.to_bits(),
                fit.offset[0].to_bits(),
                fit.offset[1].to_bits(),
                0,
            ];
            queue.write_buffer(&self.clock, 0, bytemuck::cast_slice(&frame));
            self.upload_bytes += 32;
        }
    }

    pub fn count(&self) -> u32 {
        self.instances.len() as u32
    }

    pub fn bytes(&self) -> u64 {
        self.buffer.size() + self.clock.size()
    }

    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        atlas: &wgpu::BindGroup,
        lighting: &wgpu::BindGroup,
    ) {
        if self.instances.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, atlas, &[]);
        pass.set_bind_group(1, lighting, &[]);
        pass.set_bind_group(2, &self.clock_binding, &[]);
        pass.set_vertex_buffer(0, self.buffer.slice(..));
        pass.draw(0..6, 0..self.count());
    }
}
