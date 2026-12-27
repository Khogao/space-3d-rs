use bytemuck::{Pod, Zeroable};
use eframe::egui_wgpu;
use glam::{DVec3, Mat4, Vec3};
use wgpu::util::DeviceExt;

use crate::galaxy::StarVertex;
use crate::spacecraft_meshes::MeshVertex;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Uniforms {
    pub view_proj: [[f32; 4]; 4],
    pub cam_right: [f32; 4],
    pub cam_up: [f32; 4],
    pub cam_pos_gal: [f32; 4],
    pub sun_rel: [f32; 4],
    pub params: [f32; 4],
    pub m31_offset: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct MeshInstance {
    pub pos_scale: [f32; 4], // xyz = rel_pos, w = scale
    pub rot: [f32; 4],       // x = yaw, y = pitch, z = roll, w = 0
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct BodyInstance {
    pub rel_pos: [f32; 3],
    pub radius: f32,
    pub color: [f32; 3],
    pub style_id: f32,
    pub extra: [f32; 4], // x: tex_id (0..11 or -1), y: spin_rad, z: tilt_rad, w: atmo_strength
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct LineVertex {
    pub rel_pos: [f32; 3],
    pub color: [f32; 4],
}

const BLIT_WGSL: &str = r#"
@group(0) @binding(0) var t_mesh: texture_2d<f32>;
@group(0) @binding(1) var s_mesh: sampler;

struct BlitOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_blit(@builtin(vertex_index) vid: u32) -> BlitOut {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    var out: BlitOut;
    let p = pos[vid];
    out.clip_pos = vec4<f32>(p, 0.0, 1.0);
    out.uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return out;
}

@fragment
fn fs_blit(in: BlitOut) -> @location(0) vec4<f32> {
    let c = textureSample(t_mesh, s_mesh, in.uv);
    if (c.a < 0.01) { discard; }
    return c;
}
"#;

pub struct MeshOffscreenTarget {
    pub size: [u32; 2],
    pub color_view: wgpu::TextureView,
    pub depth_view: wgpu::TextureView,
    pub blit_bg: wgpu::BindGroup,
}

pub struct CosmicGpuResources {
    pub uniform_buf: wgpu::Buffer,
    pub bind_group: wgpu::BindGroup,
    pub star_pipeline: wgpu::RenderPipeline,
    pub star_buf: wgpu::Buffer,
    pub star_count: u32,
    pub belt_pipeline: wgpu::RenderPipeline,
    pub belt_buf: wgpu::Buffer,
    pub belt_count: u32,
    pub m31_pipeline: wgpu::RenderPipeline,
    pub m31_buf: wgpu::Buffer,
    pub m31_count: u32,
    pub body_pipeline: wgpu::RenderPipeline,
    pub body_buf: wgpu::Buffer,
    pub body_capacity: usize,
    pub line_pipeline: wgpu::RenderPipeline,
    pub line_buf: wgpu::Buffer,
    pub line_capacity: usize,
    pub mesh_pipeline: wgpu::RenderPipeline,
    pub blit_pipeline: wgpu::RenderPipeline,
    pub blit_bgl: wgpu::BindGroupLayout,
    pub blit_sampler: wgpu::Sampler,
    pub mesh_target: Option<MeshOffscreenTarget>,
    pub mesh_drawn_this_frame: bool,
    pub mesh_inst_buf: wgpu::Buffer,
    pub mesh_inst_capacity: usize,
    pub meshes: [Option<(wgpu::Buffer, u32)>; 8], // 0=ISS, 1=JWST, 2=Parker, 3=Voyager, 4=Hubble, 5=Juno, 6=Pioneer, 7=Tiangong
}

impl CosmicGpuResources {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target_format: wgpu::TextureFormat,
        stars: &[StarVertex],
        belts: &[StarVertex],
        m31: &[StarVertex],
        mesh_data: [Option<&[MeshVertex]>; 8],
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("space_3d_wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders.wgsl").into()),
        });

        // Decode embedded 12-tile 2048x1024 NASA photographic planet atlas (pure Rust JPEG decode!)
        let atlas_img = image::load_from_memory_with_format(
            include_bytes!("../assets/planets_atlas.jpg"),
            image::ImageFormat::Jpeg,
        )
        .expect("Failed to decode embedded NASA planets_atlas.jpg")
        .to_rgba8();
        let (aw, ah) = atlas_img.dimensions();
        let atlas_tex = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("nasa_planets_atlas"),
                size: wgpu::Extent3d {
                    width: aw,
                    height: ah,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &atlas_img,
        );
        let atlas_view = atlas_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let atlas_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("nasa_atlas_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("cosmic_uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cosmic_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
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
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cosmic_bg"),
            layout: &bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&atlas_sampler),
                },
            ],
        });

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("cosmic_layout"),
            bind_group_layouts: &[&bgl],
            push_constant_ranges: &[],
        });

        let depth_test_write = Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth24Plus,
            depth_write_enabled: true,
            depth_compare: wgpu::CompareFunction::Less,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        });

        // 1. Additive Blending GPU Spectral Star Pipeline
        let star_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("star_pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_star"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<StarVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x3,
                        1 => Float32x3,
                        2 => Float32,
                        3 => Float32
                    ],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_star"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent::OVER,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // 1b. Sun-anchored Asteroid Belt & Kuiper Belt Pipeline
        let belt_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("belt_pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_belt"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<StarVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x3,
                        1 => Float32x3,
                        2 => Float32,
                        3 => Float32
                    ],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_star"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // 1c. Andromeda Galaxy (M31) Merger Pipeline
        let m31_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("m31_pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_m31"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<StarVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x3,
                        1 => Float32x3,
                        2 => Float32,
                        3 => Float32
                    ],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_star"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent::OVER,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // 2. Analytic Raycast Planet / Sun / Sgr A* Pipeline (alpha-blended, depth-sorted back-to-front on CPU!)
        let body_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("body_pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_body"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<BodyInstance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x3,
                        1 => Float32,
                        2 => Float32x3,
                        3 => Float32,
                        4 => Float32x4
                    ],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_body"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // 3. 3D Orbit Lines & Distance Ruler Pipeline
        let line_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("line_pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_line"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<LineVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x3,
                        1 => Float32x4
                    ],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_line"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::LineList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // 4. Offscreen Depth-Buffered PBR 3D Spacecraft Mesh Pipeline (Rgba8Unorm + Depth24Plus)
        let mesh_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("mesh_pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_mesh"),
                compilation_options: Default::default(),
                buffers: &[
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<MeshVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![
                            0 => Float32x3,
                            1 => Float32x3,
                            2 => Float32x4
                        ],
                    },
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<MeshInstance>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![
                            3 => Float32x4,
                            4 => Float32x4
                        ],
                    },
                ],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_mesh"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: depth_test_write,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // 5. Fullscreen Alpha-Blended Blit Pipeline to composite offscreen 3D spacecraft into main pass
        let blit_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("mesh_blit_wgsl"),
            source: wgpu::ShaderSource::Wgsl(BLIT_WGSL.into()),
        });
        let blit_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("blit_bgl"),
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
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let blit_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("blit_layout"),
            bind_group_layouts: &[&blit_bgl],
            push_constant_ranges: &[],
        });
        let blit_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("blit_pipeline"),
            layout: Some(&blit_layout),
            vertex: wgpu::VertexState {
                module: &blit_shader,
                entry_point: Some("vs_blit"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &blit_shader,
                entry_point: Some("fs_blit"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let blit_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("blit_sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let star_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("milky_way_stars"),
            contents: bytemuck::cast_slice(stars),
            usage: wgpu::BufferUsages::VERTEX,
        });

        let belt_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("solar_belts"),
            contents: bytemuck::cast_slice(belts),
            usage: wgpu::BufferUsages::VERTEX,
        });

        let m31_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("andromeda_m31"),
            contents: bytemuck::cast_slice(m31),
            usage: wgpu::BufferUsages::VERTEX,
        });

        let body_capacity = 1024;
        let body_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("body_instances"),
            size: (body_capacity * std::mem::size_of::<BodyInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let line_capacity = 16384;
        let line_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("orbit_lines"),
            size: (line_capacity * std::mem::size_of::<LineVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let mesh_inst_capacity = 64;
        let mesh_inst_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mesh_instances"),
            size: (mesh_inst_capacity * std::mem::size_of::<MeshInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let meshes: [Option<(wgpu::Buffer, u32)>; 8] = std::array::from_fn(|idx| {
            mesh_data[idx].filter(|v| !v.is_empty()).map(|v| {
                let buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("spacecraft_mesh_buf"),
                    contents: bytemuck::cast_slice(v),
                    usage: wgpu::BufferUsages::VERTEX,
                });
                (buf, v.len() as u32)
            })
        });

        Self {
            uniform_buf,
            bind_group,
            star_pipeline,
            star_buf,
            star_count: stars.len() as u32,
            belt_pipeline,
            belt_buf,
            belt_count: belts.len() as u32,
            m31_pipeline,
            m31_buf,
            m31_count: m31.len() as u32,
            body_pipeline,
            body_buf,
            body_capacity,
            line_pipeline,
            line_buf,
            line_capacity,
            mesh_pipeline,
            blit_pipeline,
            blit_bgl,
            blit_sampler,
            mesh_target: None,
            mesh_drawn_this_frame: false,
            mesh_inst_buf,
            mesh_inst_capacity,
            meshes,
        }
    }
}

pub struct CosmicPaintCallback {
    pub uniforms: Uniforms,
    pub bodies: Vec<BodyInstance>,
    pub lines: Vec<LineVertex>,
    pub draw_stars: bool,
    pub mesh_draws: Vec<(u8, MeshInstance)>, // (archetype 0..7, instance transform)
    pub upload_iss: Option<Vec<MeshVertex>>,
}

impl egui_wgpu::CallbackTrait for CosmicPaintCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen_descriptor: &egui_wgpu::ScreenDescriptor,
        egui_encoder: &mut wgpu::CommandEncoder,
        resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(gpu) = resources.get_mut::<CosmicGpuResources>() {
            if let Some(ref verts) = self.upload_iss {
                if !verts.is_empty() && gpu.meshes[0].is_none() {
                    let buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("iss_mesh_buf_wasm"),
                        contents: bytemuck::cast_slice(verts),
                        usage: wgpu::BufferUsages::VERTEX,
                    });
                    gpu.meshes[0] = Some((buf, verts.len() as u32));
                }
            }
            queue.write_buffer(&gpu.uniform_buf, 0, bytemuck::bytes_of(&self.uniforms));
            let bc = self.bodies.len().min(gpu.body_capacity);
            if bc > 0 {
                queue.write_buffer(&gpu.body_buf, 0, bytemuck::cast_slice(&self.bodies[..bc]));
            }
            let lc = self.lines.len().min(gpu.line_capacity);
            if lc > 0 {
                queue.write_buffer(&gpu.line_buf, 0, bytemuck::cast_slice(&self.lines[..lc]));
            }

            gpu.mesh_drawn_this_frame = false;
            let w = screen_descriptor.size_in_pixels[0].max(1);
            let h = screen_descriptor.size_in_pixels[1].max(1);
            if !self.mesh_draws.is_empty() && w > 1 && h > 1 {
                // Group valid instances by archetype 0..8 into one contiguous upload slice
                let mut packed: Vec<MeshInstance> = Vec::with_capacity(self.mesh_draws.len().min(gpu.mesh_inst_capacity));
                let mut ranges: [(u8, u32, u32); 8] = [(0, 0, 0); 8];
                let mut num_groups = 0usize;
                for arch in 0u8..8u8 {
                    if gpu.meshes[arch as usize].is_none() {
                        continue;
                    }
                    let start = packed.len() as u32;
                    for &(a, inst) in &self.mesh_draws {
                        if a == arch && packed.len() < gpu.mesh_inst_capacity {
                            packed.push(inst);
                        }
                    }
                    let end = packed.len() as u32;
                    if end > start {
                        ranges[num_groups] = (arch, start, end);
                        num_groups += 1;
                    }
                }

                if !packed.is_empty() {
                    queue.write_buffer(&gpu.mesh_inst_buf, 0, bytemuck::cast_slice(&packed));
                    let need_recreate = gpu
                        .mesh_target
                        .as_ref()
                        .is_none_or(|t| t.size != [w, h]);
                    if need_recreate {
                        let color_tex = device.create_texture(&wgpu::TextureDescriptor {
                            label: Some("mesh_offscreen_color"),
                            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                            mip_level_count: 1,
                            sample_count: 1,
                            dimension: wgpu::TextureDimension::D2,
                            format: wgpu::TextureFormat::Rgba8Unorm,
                            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                            view_formats: &[],
                        });
                        let color_view = color_tex.create_view(&wgpu::TextureViewDescriptor::default());
                        let depth_tex = device.create_texture(&wgpu::TextureDescriptor {
                            label: Some("mesh_offscreen_depth"),
                            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                            mip_level_count: 1,
                            sample_count: 1,
                            dimension: wgpu::TextureDimension::D2,
                            format: wgpu::TextureFormat::Depth24Plus,
                            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                            view_formats: &[],
                        });
                        let depth_view = depth_tex.create_view(&wgpu::TextureViewDescriptor::default());
                        let blit_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                            label: Some("mesh_blit_bg"),
                            layout: &gpu.blit_bgl,
                            entries: &[
                                wgpu::BindGroupEntry {
                                    binding: 0,
                                    resource: wgpu::BindingResource::TextureView(&color_view),
                                },
                                wgpu::BindGroupEntry {
                                    binding: 1,
                                    resource: wgpu::BindingResource::Sampler(&gpu.blit_sampler),
                                },
                            ],
                        });
                        gpu.mesh_target = Some(MeshOffscreenTarget {
                            size: [w, h],
                            color_view,
                            depth_view,
                            blit_bg,
                        });
                    }

                    if let Some(ref target) = gpu.mesh_target {
                        let mut pass = egui_encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("spacecraft_mesh_pass"),
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                view: &target.color_view,
                                resolve_target: None,
                                ops: wgpu::Operations {
                                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                                    store: wgpu::StoreOp::Store,
                                },
                            })],
                            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                                view: &target.depth_view,
                                depth_ops: Some(wgpu::Operations {
                                    load: wgpu::LoadOp::Clear(1.0),
                                    store: wgpu::StoreOp::Discard,
                                }),
                                stencil_ops: None,
                            }),
                            occlusion_query_set: None,
                            timestamp_writes: None,
                        });
                        pass.set_pipeline(&gpu.mesh_pipeline);
                        pass.set_bind_group(0, &gpu.bind_group, &[]);
                        pass.set_vertex_buffer(1, gpu.mesh_inst_buf.slice(..));
                        for &(arch, start, end) in ranges.iter().take(num_groups) {
                            if let Some((ref buf, count)) = gpu.meshes[arch as usize] {
                                if count >= 3 {
                                    pass.set_vertex_buffer(0, buf.slice(..));
                                    pass.draw(0..count, start..end);
                                    gpu.mesh_drawn_this_frame = true;
                                }
                            }
                        }
                    }
                }
            }
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        resources: &egui_wgpu::CallbackResources,
    ) {
        if let Some(gpu) = resources.get::<CosmicGpuResources>() {
            if self.draw_stars && gpu.star_count > 0 {
                render_pass.set_pipeline(&gpu.star_pipeline);
                render_pass.set_bind_group(0, &gpu.bind_group, &[]);
                render_pass.set_vertex_buffer(0, gpu.star_buf.slice(..));
                render_pass.draw(0..6, 0..gpu.star_count);
            }
            if gpu.m31_count > 0 && self.uniforms.m31_offset[3] > 0.5 {
                render_pass.set_pipeline(&gpu.m31_pipeline);
                render_pass.set_bind_group(0, &gpu.bind_group, &[]);
                render_pass.set_vertex_buffer(0, gpu.m31_buf.slice(..));
                render_pass.draw(0..6, 0..gpu.m31_count);
            }
            if gpu.belt_count > 0 && self.uniforms.params[3] < 8.0 {
                render_pass.set_pipeline(&gpu.belt_pipeline);
                render_pass.set_bind_group(0, &gpu.bind_group, &[]);
                render_pass.set_vertex_buffer(0, gpu.belt_buf.slice(..));
                render_pass.draw(0..6, 0..gpu.belt_count);
            }
            let lc = self.lines.len().min(gpu.line_capacity) as u32;
            if lc >= 2 {
                render_pass.set_pipeline(&gpu.line_pipeline);
                render_pass.set_bind_group(0, &gpu.bind_group, &[]);
                render_pass.set_vertex_buffer(0, gpu.line_buf.slice(..));
                render_pass.draw(0..lc, 0..1);
            }
            let bc = self.bodies.len().min(gpu.body_capacity) as u32;
            if bc > 0 {
                render_pass.set_pipeline(&gpu.body_pipeline);
                render_pass.set_bind_group(0, &gpu.bind_group, &[]);
                render_pass.set_vertex_buffer(0, gpu.body_buf.slice(..));
                render_pass.draw(0..6, 0..bc);
            }
            // Composite offscreen Depth24Plus 3D spacecraft mesh cleanly over the scene
            if gpu.mesh_drawn_this_frame {
                if let Some(ref target) = gpu.mesh_target {
                    render_pass.set_pipeline(&gpu.blit_pipeline);
                    render_pass.set_bind_group(0, &target.blit_bg, &[]);
                    render_pass.draw(0..3, 0..1);
                }
            }
        }
    }
}

/// Build floating-origin camera view-projection matrix (camera sits at origin (0,0,0) in f32!)
pub fn build_camera_matrices(
    target_ly: DVec3,
    yaw: f64,
    pitch: f64,
    dist_ly: f64,
    aspect: f32,
) -> (DVec3, Mat4, Vec3, Vec3) {
    let cp = pitch.cos();
    let dir = DVec3::new(cp * yaw.cos(), pitch.sin(), cp * yaw.sin());
    let cam_pos = target_ly + dir * dist_ly;

    // Camera-relative view matrix: camera is at (0,0,0), looking at -dir!
    let forward = (-dir).as_vec3().normalize();
    let world_up = Vec3::Y;
    let right = forward.cross(world_up).normalize_or_zero();
    let up = right.cross(forward).normalize_or_zero();

    let view = Mat4::look_to_rh(Vec3::ZERO, forward, up);
    // Adaptive dynamic near/far clip plane across 10 orders of magnitude (ISS -> Milky Way!)
    let near = (dist_ly * 0.002).clamp(1e-7, 100.0) as f32;
    let far = (dist_ly * 80.0).max(350_000.0) as f32;
    // Adaptive FOV across all aspect ratios:
    // - Portrait phones/tablets (< 0.85): widen vertical FOV up to 62° so horizontal scene isn't cropped
    // - Standard 16:9 / 16:10 / 4:3: keep 48°
    // - Ultrawide 21:9 & Super-Ultrawide 32:9 (> 2.05): gently narrow down to 42° to prevent fisheye edges
    let asp = aspect.max(0.2);
    let fov_deg = if asp < 0.85 {
        let t = ((0.85 - asp) / 0.45).clamp(0.0, 1.0);
        48.0 + t * 14.0
    } else if asp > 2.05 {
        let t = ((asp - 2.05) / 1.50).clamp(0.0, 1.0);
        48.0 - t * 6.0
    } else {
        48.0
    };
    let proj = Mat4::perspective_rh(fov_deg.to_radians(), asp, near, far);
    (cam_pos, proj * view, right, up)
}
