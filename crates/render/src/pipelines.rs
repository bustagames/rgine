//! Pipelines that a scene creates when it first needs them.
use super::*;

/// Lit geometry, and its depth as seen by the sun.
pub(super) struct Solid {
    shader: wgpu::ShaderModule,
    pub pipeline: wgpu::RenderPipeline,
    pub smooth: wgpu::RenderPipeline,
    pub shadow: wgpu::RenderPipeline,
    pub local_shadow: wgpu::RenderPipeline,
    pub local_lights: local_lights::LocalLights,
}

impl Solid {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat, shader: wgpu::ShaderModule) -> Self {
        let targets = [Some(format.into())];
        let uniform = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let image = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let depth = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Depth,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let filtering = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let comparison = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison);
        let group = |label, entries: &[(wgpu::ShaderStages, wgpu::BindingType)]| {
            let entries: Vec<_> = entries
                .iter()
                .enumerate()
                .map(|(binding, &(visibility, ty))| wgpu::BindGroupLayoutEntry {
                    binding: binding as u32,
                    visibility,
                    ty,
                    count: None,
                })
                .collect();
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries: &entries,
            })
        };
        let scene = group(
            "solid scene",
            &[
                (wgpu::ShaderStages::VERTEX_FRAGMENT, uniform),
                (wgpu::ShaderStages::FRAGMENT, image),
                (wgpu::ShaderStages::FRAGMENT, filtering),
            ],
        );
        let sun = group(
            "solid sun",
            &[
                (wgpu::ShaderStages::FRAGMENT, uniform),
                (wgpu::ShaderStages::FRAGMENT, depth),
                (wgpu::ShaderStages::FRAGMENT, comparison),
            ],
        );
        let local = group(
            "solid local lights",
            &[
                (wgpu::ShaderStages::FRAGMENT, uniform),
                (
                    wgpu::ShaderStages::FRAGMENT,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
            ],
        );
        let array_image = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2Array,
            multisampled: false,
        };
        let production = group(
            "mesh surface maps",
            &[
                (wgpu::ShaderStages::FRAGMENT, uniform),
                (wgpu::ShaderStages::FRAGMENT, array_image),
                (wgpu::ShaderStages::FRAGMENT, array_image),
                (wgpu::ShaderStages::FRAGMENT, filtering),
            ],
        );
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("solid geometry bindings"),
            bind_group_layouts: &[&scene, &sun, &local, &production],
            push_constant_ranges: &[],
        });
        // The depth pass samples the atlas for cutouts, but does not read lighting.
        let shadow_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shadow caster bindings"),
            bind_group_layouts: &[&scene],
            push_constant_ranges: &[],
        });
        let local_targets = [Some(wgpu::TextureFormat::Rgba8Unorm.into())];
        let make_geometry = |depth_only: bool, smooth: bool, local_shadow: bool| {
            let legacy_layout = geometry_layout();
            let basis_layout = geometry_basis_layout();
            let buffers: &[wgpu::VertexBufferLayout<'_>] = if smooth {
                &basis_layout
            } else {
                &legacy_layout
            };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(if depth_only {
                    "shadow casters"
                } else if smooth {
                    "smooth solid geometry"
                } else {
                    "solid geometry"
                }),
                layout: Some(if depth_only { &shadow_layout } else { &layout }),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(if smooth { "vertex_smooth" } else { "vertex" }),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: Default::default(),
                multisample: Default::default(),
                cache: None,
                multiview: None,
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth24Plus,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: Default::default(),
                    bias: if depth_only {
                        wgpu::DepthBiasState {
                            constant: 2,
                            slope_scale: 1.7,
                            clamp: 0.,
                        }
                    } else {
                        Default::default()
                    },
                }),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(if local_shadow {
                        "local_shadow_fragment"
                    } else if depth_only {
                        "shadow_fragment"
                    } else if linear_attachment(format) {
                        "fragment"
                    } else {
                        "encode_srgb"
                    }),
                    compilation_options: Default::default(),
                    targets: if local_shadow {
                        &local_targets
                    } else if depth_only {
                        &[]
                    } else {
                        &targets
                    },
                }),
            })
        };
        let pipeline = make_geometry(false, false, false);
        Self {
            local_lights: local_lights::LocalLights::new(device, &pipeline),
            smooth: make_geometry(false, true, false),
            shadow: make_geometry(true, false, false),
            local_shadow: make_geometry(true, false, true),
            pipeline,
            shader,
        }
    }
}

fn water(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    shader: &wgpu::ShaderModule,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("animated reflective water"),
        layout: None,
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vertex"),
            compilation_options: Default::default(),
            buffers: &[wgpu::VertexBufferLayout {
                array_stride: size_of::<Vertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3],
            }],
        },
        primitive: Default::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth24Plus,
            depth_write_enabled: true,
            depth_compare: wgpu::CompareFunction::Less,
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(if linear_attachment(format) {
                "fragment"
            } else {
                "encode_srgb"
            }),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        cache: None,
        multiview: None,
    })
}

fn sky(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    shader: &wgpu::ShaderModule,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("atmospheric sky"),
        layout: None,
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vertex"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(if linear_attachment(format) {
                "fragment"
            } else {
                "encode_srgb"
            }),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        cache: None,
        multiview: None,
    })
}

impl Renderer {
    /// Create what the cameras of this scene need and earlier scenes did not.
    pub(super) fn prepare_pipelines(&mut self, project: &Project, scene: &Scene) -> Result<()> {
        let needed = shaders::needed(scene);
        let (device, format) = (&self.device, self.format);
        let module = |name| shaders::module(device, project, name);
        if self.solid.is_none() && needed.contains(shaders::SOLID) {
            let solid = Solid::new(device, format, module(shaders::SOLID)?);
            self.shadows.receive_solid(device, &solid.pipeline);
            self.solid = Some(solid);
        }
        if self.water.is_none() && needed.contains(shaders::WATER) {
            let water = water(device, format, &module(shaders::WATER)?);
            self.shadows.receive_water(device, &water);
            self.water = Some(water);
        }
        if self.sky.is_none() && needed.contains(shaders::SKY) {
            self.sky = Some(sky(device, format, &module(shaders::SKY)?));
        }
        if self.patterned_water.is_none() && needed.contains(shaders::WATER_PATTERN) {
            let shader = module(shaders::WATER_PATTERN)?;
            self.patterned_water =
                Some(water_pattern::PatternedWater::new(device, format, &shader));
        }
        if needed.contains(shaders::MATERIAL) {
            let entities = scene.entities.iter();
            let used: std::collections::BTreeSet<_> = entities
                .filter_map(|e| Some(&e.components.custom_material.as_ref()?.id))
                .collect();
            self.prepare_materials(project, used)?;
        }
        Ok(())
    }

    /// Compile the named game materials.
    pub(super) fn prepare_materials<'a>(
        &mut self,
        project: &Project,
        names: impl IntoIterator<Item = &'a String>,
    ) -> Result<()> {
        let materials = match &mut self.materials {
            Some(materials) => materials,
            none => {
                let copy = shaders::module(&self.device, project, shaders::SCENE_COPY)?;
                none.insert(materials::Materials::new(
                    &self.device,
                    self.format,
                    self.tier,
                    &copy,
                ))
            }
        };
        materials.compile(&self.device, project, names)
    }

    /// Create what highlighted entities need, unless the scene has none to outline.
    pub(super) fn prepare_outliner(&mut self, project: &Project, scene: &Scene) -> Result<()> {
        if self.outliner.is_some() || !shaders::needed(scene).contains(shaders::OUTLINE) {
            return Ok(());
        }
        if let Some(solid) = &self.solid {
            let shader = shaders::module(&self.device, project, shaders::OUTLINE)?;
            let outliner =
                outline::Outliner::new(&self.device, self.format, &solid.shader, &shader);
            self.outliner = Some(outliner);
        }
        Ok(())
    }
}
