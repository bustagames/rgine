//! Places finished camera images on the output, one texel at a time.
use rgine_runtime::{Image, PlayArea, PostProcessing, Presentation, ToneMapping, Viewport};
use wgpu::util::DeviceExt;

/// The image of one camera before it reaches the output.
pub(super) struct Target {
    pub size: wgpu::Extent3d,
    pub color: wgpu::TextureView,
    pub bytes: u64,
    grade: wgpu::Buffer,
    bindings: wgpu::BindGroup,
}

/// The image that repeats beside the play area of a scene.
pub(super) struct Pattern {
    asset: String,
    size: [u32; 2],
    pub bytes: u64,
    placement: wgpu::Buffer,
    bindings: wgpu::BindGroup,
}

pub(super) struct Compositor {
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    repeat: wgpu::Sampler,
    pattern: wgpu::RenderPipeline,
    opaque: wgpu::RenderPipeline,
    transparent: wgpu::RenderPipeline,
}

fn uniforms(device: &wgpu::Device, label: &str) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: 32,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl Pattern {
    pub fn shows(&self, asset: &str) -> bool {
        self.asset == asset
    }
}

impl Compositor {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("camera composition"),
            source: wgpu::ShaderSource::Wgsl(include_str!("compositor.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("camera image layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("camera composition"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = |entry, blend| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("camera composition"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vertex"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                cache: None,
                multiview: None,
            })
        };
        let opaque = pipeline("fragment", None);
        let pattern = pipeline("pattern", None);
        // Sprites blended over a clear image leave premultiplied colours.
        let transparent = pipeline(
            "fragment",
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("nearest camera image"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let repeat = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("play area pattern"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            layout,
            sampler,
            repeat,
            pattern,
            opaque,
            transparent,
        }
    }

    pub fn pattern(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        asset: &str,
        image: &Image,
    ) -> Pattern {
        let texture = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("play area pattern"),
                size: wgpu::Extent3d {
                    width: image.width,
                    height: image.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &image.rgba,
        );
        let color = texture.create_view(&Default::default());
        let placement = uniforms(device, "play area pattern");
        let bindings = self.bindings(device, &color, &self.repeat, &placement);
        Pattern {
            asset: asset.into(),
            size: [image.width, image.height],
            bytes: image.rgba.len() as u64,
            placement,
            bindings,
        }
    }

    /// Fill the output before the first camera. Repetitions are centred on the
    /// play area, so both sides mirror each other.
    #[allow(clippy::too_many_arguments, reason = "inputs of one timed pass")]
    pub fn surround(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        pattern: &Pattern,
        area: &PlayArea,
        surface: Viewport,
        output: (&wgpu::TextureView, wgpu::TextureFormat),
        timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'_>>,
    ) {
        let [width, height] = pattern.size.map(|side| side as f32);
        let down = 1. / area.pattern_size;
        let across = down * surface.width as f32 / surface.height as f32 * height / width;
        let (view, format) = output;
        let placement = [
            [across, down, 0.5 - across * 0.5, 0.],
            [0., 0., f32::from(!format.is_srgb()), 0.],
        ];
        queue.write_buffer(&pattern.placement, 0, bytemuck::cast_slice(&placement));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("play area pattern"),
            timestamp_writes,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pattern);
        pass.set_bind_group(0, &pattern.bindings, &[]);
        pass.draw(0..3, 0..1);
    }

    fn bindings(
        &self,
        device: &wgpu::Device,
        color: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
        settings: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("camera image"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(color),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: settings.as_entire_binding(),
                },
            ],
        })
    }

    pub fn target(
        &self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        size: wgpu::Extent3d,
    ) -> Target {
        let color = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("camera image"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let grade = uniforms(device, "display grade");
        let bindings = self.bindings(device, &color, &self.sampler, &grade);
        Target {
            size,
            color,
            bytes: u64::from(size.width)
                * u64::from(size.height)
                * if format == super::HDR_FORMAT { 8 } else { 4 },
            grade,
            bindings,
        }
    }

    pub fn prepare(
        &self,
        queue: &wgpu::Queue,
        target: &Target,
        post: Option<PostProcessing>,
        source_gamma: bool,
        output_gamma: bool,
    ) {
        let settings = post.unwrap_or_default();
        let tone = match settings.tone_mapping {
            ToneMapping::None => 0.,
            ToneMapping::Reinhard => 1.,
            ToneMapping::Aces => 2.,
        };
        let params = [
            [
                settings.exposure,
                settings.saturation,
                settings.vignette,
                settings.bloom,
            ],
            [
                tone,
                f32::from(source_gamma),
                f32::from(output_gamma),
                f32::from(post.is_some()),
            ],
        ];
        queue.write_buffer(&target.grade, 0, bytemuck::cast_slice(&params));
    }

    /// The first camera clears the output, so that its bars are black. Later
    /// cameras keep what is behind them.
    #[allow(
        clippy::too_many_arguments,
        reason = "composition inputs for one timed camera pass"
    )]
    pub fn place(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &Target,
        output: &wgpu::TextureView,
        layout: Presentation,
        first: bool,
        opaque: bool,
        timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'_>>,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("camera composition"),
            timestamp_writes,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: output,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: if first {
                        wgpu::LoadOp::Clear(wgpu::Color::BLACK)
                    } else {
                        wgpu::LoadOp::Load
                    },
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(if opaque {
            &self.opaque
        } else {
            &self.transparent
        });
        pass.set_bind_group(0, &target.bindings, &[]);
        pass.set_viewport(
            layout.left as f32,
            layout.top as f32,
            (f64::from(layout.viewport.width) * layout.scale) as f32,
            (f64::from(layout.viewport.height) * layout.scale) as f32,
            0.,
            1.,
        );
        pass.draw(0..3, 0..1);
    }
}
