//! Shared [`IssGpuPipeline`] and [`IssGpuPrimitive`] wired into `iced_wgpu::primitive`.
//!
//! Pipelines, samplers, bind group layouts, and uniform buffers are created once per
//! `iced_wgpu::Engine` and cached inside `iced_wgpu::primitive::Storage` with zero per-frame
//! pipeline recompilations and strict `max_bind_groups <= 2` compliance.

use std::borrow::Cow;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use iced_graphics::Viewport;
use iced_wgpu::primitive;
use iced_wgpu::wgpu;

use iced::Rectangle;

use super::pool::{physical_size, GpuTexturePool, PoolStats, PooledTextureHandle};
use super::shaders::{
    BlitUniforms, ColorFilterUniforms, GaussianBlurUniforms, MaskCompositeUniforms,
    MixBlendUniforms, TransformWarpUniforms, BLIT_SDF_WGSL, COLOR_FILTER_WGSL, GAUSSIAN_BLUR_WGSL,
    MASK_COMPOSITE_WGSL, MIX_BLEND_WGSL, TRANSFORM_WARP_WGSL,
};

static NEXT_PRIMITIVE_ID: AtomicU64 = AtomicU64::new(1);

/// Reusable 64-byte uniform buffer paired with prebuilt `@group(0)` bind groups for both
/// linear and nearest samplers (zero per-frame buffer or bind-group allocation after warmup).
struct UniformSlot {
    buffer: wgpu::Buffer,
    bg_linear: wgpu::BindGroup,
    bg_nearest: wgpu::BindGroup,
}

#[derive(Debug, Clone, Copy)]
enum PreparedKind {
    Blit { premultiplied: bool, nearest: bool },
    TransformWarp,
    MaskComposite { dual_bg_idx: usize },
    MixBlend { dual_bg_idx: usize },
    GaussianBlurV,
    ColorFilter { dual_bg_idx: usize },
}

#[derive(Debug, Clone, Copy)]
struct PreparedDraw {
    id: u64,
    uniform_slot: usize,
    texture: Option<PooledTextureHandle>,
    kind: PreparedKind,
}

/// Shared ISS `wgpu` rendering pipeline stored once per `iced_wgpu::Engine` in `primitive::Storage`.
pub struct IssGpuPipeline {
    format: wgpu::TextureFormat,
    blit_straight_pipeline: wgpu::RenderPipeline,
    blit_premul_pipeline: wgpu::RenderPipeline,
    transform_warp_pipeline: wgpu::RenderPipeline,
    mask_composite_pipeline: wgpu::RenderPipeline,
    mix_blend_pipeline: wgpu::RenderPipeline,
    gaussian_blur_h_pipeline: wgpu::RenderPipeline,
    gaussian_blur_v_pipeline: wgpu::RenderPipeline,
    color_filter_pipeline: wgpu::RenderPipeline,
    params_layout: wgpu::BindGroupLayout,
    warp_params_layout: wgpu::BindGroupLayout,
    color_filter_params_layout: wgpu::BindGroupLayout,
    texture_layout: wgpu::BindGroupLayout,
    dual_texture_layout: wgpu::BindGroupLayout,
    linear_sampler: wgpu::Sampler,
    nearest_sampler: wgpu::Sampler,
    _fallback_white_tex: wgpu::Texture,
    fallback_white_view: wgpu::TextureView,
    fallback_white_bg: wgpu::BindGroup,
    pool: GpuTexturePool,
    uniform_pool: Vec<UniformSlot>,
    uniform_cursor: usize,
    warp_uniform_pool: Vec<UniformSlot>,
    warp_uniform_cursor: usize,
    color_filter_uniform_pool: Vec<UniformSlot>,
    color_filter_uniform_cursor: usize,
    dual_bind_groups: Vec<wgpu::BindGroup>,
    prepared: Vec<PreparedDraw>,
    pipeline_compiles: u32,
}

impl IssGpuPipeline {
    /// Returns the target `wgpu::TextureFormat` this pipeline was compiled for.
    #[inline]
    pub fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    /// Returns the total number of times WGSL pipelines were compiled (always `1` per `Engine`).
    #[inline]
    pub fn pipeline_compiles(&self) -> u32 {
        self.pipeline_compiles
    }

    /// Returns live residency and cache-hit statistics for the shared [`GpuTexturePool`].
    #[inline]
    pub fn pool_stats(&self) -> PoolStats {
        self.pool.stats()
    }

    /// Returns the count of currently pinned (`will-change`) pooled GPU textures.
    #[inline]
    pub fn pinned_slots(&self) -> usize {
        self.pool.pinned_slots()
    }

    /// Exposes the shared [`GpuTexturePool`] for Milestones G3-G6 passes.
    #[inline]
    pub fn pool(&self) -> &GpuTexturePool {
        &self.pool
    }

    /// Exposes mutable access to the shared [`GpuTexturePool`] during `prepare()`.
    #[inline]
    pub fn pool_mut(&mut self) -> &mut GpuTexturePool {
        &mut self.pool
    }

    /// Shared `@group(1)` 2D texture bind group layout (`binding 0: texture_2d<f32>`).
    #[inline]
    pub fn texture_layout(&self) -> &wgpu::BindGroupLayout {
        &self.texture_layout
    }

    fn acquire_uniform_slot(&mut self, device: &wgpu::Device) -> usize {
        let idx = self.uniform_cursor;
        self.uniform_cursor += 1;
        if idx >= self.uniform_pool.len() {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("iss::gpu blit uniform buffer"),
                size: BlitUniforms::BYTE_SIZE as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bg_linear = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("iss::gpu params bind group (linear)"),
                layout: &self.params_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.linear_sampler),
                    },
                ],
            });
            let bg_nearest = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("iss::gpu params bind group (nearest)"),
                layout: &self.params_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.nearest_sampler),
                    },
                ],
            });
            self.uniform_pool.push(UniformSlot {
                buffer,
                bg_linear,
                bg_nearest,
            });
        }
        idx
    }

    fn acquire_warp_uniform_slot(&mut self, device: &wgpu::Device) -> usize {
        let idx = self.warp_uniform_cursor;
        self.warp_uniform_cursor += 1;
        if idx >= self.warp_uniform_pool.len() {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("iss::gpu transform warp uniform buffer"),
                size: TransformWarpUniforms::BYTE_SIZE as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bg_linear = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("iss::gpu warp params bind group (linear)"),
                layout: &self.warp_params_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.linear_sampler),
                    },
                ],
            });
            let bg_nearest = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("iss::gpu warp params bind group (nearest)"),
                layout: &self.warp_params_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.nearest_sampler),
                    },
                ],
            });
            self.warp_uniform_pool.push(UniformSlot {
                buffer,
                bg_linear,
                bg_nearest,
            });
        }
        idx
    }

    fn acquire_color_filter_uniform_slot(&mut self, device: &wgpu::Device) -> usize {
        let idx = self.color_filter_uniform_cursor;
        self.color_filter_uniform_cursor += 1;
        if idx >= self.color_filter_uniform_pool.len() {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("iss::gpu color filter uniform buffer"),
                size: ColorFilterUniforms::BYTE_SIZE as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bg_linear = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("iss::gpu color filter params bind group (linear)"),
                layout: &self.color_filter_params_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.linear_sampler),
                    },
                ],
            });
            let bg_nearest = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("iss::gpu color filter params bind group (nearest)"),
                layout: &self.color_filter_params_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.nearest_sampler),
                    },
                ],
            });
            self.color_filter_uniform_pool.push(UniformSlot {
                buffer,
                bg_linear,
                bg_nearest,
            });
        }
        idx
    }

    fn create_blit_pipeline(
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        shader: &wgpu::ShaderModule,
        format: wgpu::TextureFormat,
        blend: wgpu::BlendState,
        label: &'static str,
    ) -> wgpu::RenderPipeline {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(blend),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Cw,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        })
    }
}

impl primitive::Pipeline for IssGpuPipeline {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let linear_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("iss::gpu linear sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let nearest_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("iss::gpu nearest sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        // Group 0: Uniforms + Sampler (strictly <= max_bind_groups: 2)
        let params_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("iss::gpu params bind group layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(BlitUniforms::BYTE_SIZE as u64),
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

        let warp_params_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("iss::gpu warp params bind group layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: wgpu::BufferSize::new(
                                TransformWarpUniforms::BYTE_SIZE as u64,
                            ),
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

        let color_filter_params_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("iss::gpu color filter params bind group layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: wgpu::BufferSize::new(
                                ColorFilterUniforms::BYTE_SIZE as u64,
                            ),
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

        // Group 1: Source Texture
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("iss::gpu texture bind group layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });

        // Group 1 (dual texture): Source + Mask / Backdrop (strictly <= max_bind_groups: 2)
        let dual_texture_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("iss::gpu dual texture bind group layout"),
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
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                ],
            });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("iss::gpu blit pipeline layout"),
            bind_group_layouts: &[&params_layout, &texture_layout],
            push_constant_ranges: &[],
        });

        let dual_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("iss::gpu dual texture pipeline layout"),
            bind_group_layouts: &[&params_layout, &dual_texture_layout],
            push_constant_ranges: &[],
        });

        let warp_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("iss::gpu transform warp pipeline layout"),
            bind_group_layouts: &[&warp_params_layout, &texture_layout],
            push_constant_ranges: &[],
        });

        let color_filter_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("iss::gpu color filter pipeline layout"),
                bind_group_layouts: &[&color_filter_params_layout, &dual_texture_layout],
                push_constant_ranges: &[],
            });

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("iss::gpu blit_sdf wgsl"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(BLIT_SDF_WGSL)),
        });

        let warp_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("iss::gpu transform_warp wgsl"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(TRANSFORM_WARP_WGSL)),
        });

        let mask_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("iss::gpu mask_composite wgsl"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(MASK_COMPOSITE_WGSL)),
        });

        let mix_blend_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("iss::gpu mix_blend wgsl"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(MIX_BLEND_WGSL)),
        });

        let blur_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("iss::gpu gaussian_blur wgsl"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(GAUSSIAN_BLUR_WGSL)),
        });

        let color_filter_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("iss::gpu color_filter wgsl"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(COLOR_FILTER_WGSL)),
        });

        let straight_blend = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
        };

        let blit_straight_pipeline = Self::create_blit_pipeline(
            device,
            &pipeline_layout,
            &shader,
            format,
            straight_blend,
            "iss::gpu blit straight pipeline",
        );

        let blit_premul_pipeline = Self::create_blit_pipeline(
            device,
            &pipeline_layout,
            &shader,
            format,
            wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
            "iss::gpu blit premul pipeline",
        );

        let transform_warp_pipeline = Self::create_blit_pipeline(
            device,
            &warp_pipeline_layout,
            &warp_shader,
            format,
            wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
            "iss::gpu transform warp pipeline",
        );

        let mask_composite_pipeline = Self::create_blit_pipeline(
            device,
            &dual_pipeline_layout,
            &mask_shader,
            format,
            wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
            "iss::gpu mask composite pipeline",
        );

        let mix_blend_pipeline = Self::create_blit_pipeline(
            device,
            &dual_pipeline_layout,
            &mix_blend_shader,
            format,
            wgpu::BlendState::REPLACE,
            "iss::gpu mix blend pipeline",
        );

        let gaussian_blur_h_pipeline = Self::create_blit_pipeline(
            device,
            &pipeline_layout,
            &blur_shader,
            format,
            wgpu::BlendState::REPLACE,
            "iss::gpu gaussian blur H pipeline",
        );

        let gaussian_blur_v_pipeline = Self::create_blit_pipeline(
            device,
            &pipeline_layout,
            &blur_shader,
            format,
            wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
            "iss::gpu gaussian blur V pipeline",
        );

        let color_filter_pipeline = Self::create_blit_pipeline(
            device,
            &color_filter_pipeline_layout,
            &color_filter_shader,
            format,
            wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
            "iss::gpu color filter pipeline",
        );

        // 1x1 opaque white fallback texture so solid-SDF passes reuse the exact 2-group layout.
        let fallback_white_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("iss::gpu 1x1 white fallback texture"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &fallback_white_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &[255u8, 255, 255, 255],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        let fallback_white_view =
            fallback_white_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let fallback_white_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("iss::gpu 1x1 white bind group"),
            layout: &texture_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&fallback_white_view),
            }],
        });

        Self {
            format,
            blit_straight_pipeline,
            blit_premul_pipeline,
            transform_warp_pipeline,
            mask_composite_pipeline,
            mix_blend_pipeline,
            gaussian_blur_h_pipeline,
            gaussian_blur_v_pipeline,
            color_filter_pipeline,
            params_layout,
            warp_params_layout,
            color_filter_params_layout,
            texture_layout,
            dual_texture_layout,
            linear_sampler,
            nearest_sampler,
            _fallback_white_tex: fallback_white_tex,
            fallback_white_view,
            fallback_white_bg,
            pool: GpuTexturePool::default(),
            uniform_pool: Vec::new(),
            uniform_cursor: 0,
            warp_uniform_pool: Vec::new(),
            warp_uniform_cursor: 0,
            color_filter_uniform_pool: Vec::new(),
            color_filter_uniform_cursor: 0,
            dual_bind_groups: Vec::new(),
            prepared: Vec::new(),
            pipeline_compiles: 1,
        }
    }

    fn trim(&mut self) {
        self.prepared.clear();
        self.dual_bind_groups.clear();
        self.uniform_cursor = 0;
        self.warp_uniform_cursor = 0;
        self.color_filter_uniform_cursor = 0;
        self.pool.end_frame();
    }
}

/// Extensible GPU operation dispatched through [`IssGpuPrimitive`] onto [`IssGpuPipeline`].
///
/// Milestones G3 (Transforms/Zoom), G4 (Effects/Blend/Masks/Text-Shadow), G5 (Filters & Overlay
/// Backdrop-Blur), and G6 (Vector SVG) plug cleanly into new variants here while sharing one
/// cached `IssGpuPipeline` and `GpuTexturePool`.
#[derive(Debug, Clone)]
pub enum GpuOp {
    /// Textured RGBA8 blit with rounded-rect SDF antialiasing and group opacity.
    BlitRgba {
        rgba: Arc<[u8]>,
        width: u32,
        height: u32,
        border_radius: [f32; 4],
        opacity: f32,
        premultiplied: bool,
        nearest: bool,
        is_srgb_override: Option<bool>,
    },
    /// Analytical rounded-rect SDF solid fill (proof-of-concept GPU primitive & mask base).
    SolidSdf {
        color: [f32; 4],
        border_radius: [f32; 4],
        opacity: f32,
    },
    /// 4x4 projective transform warp (Milestone G3: `rotate`, `scale`, `skew`, `transform`,
    /// `transform-origin`, `perspective`, `perspective-origin`, `transform-style`).
    TransformWarp {
        rgba: Arc<[u8]>,
        width: u32,
        height: u32,
        is_srgb: bool,
        premultiplied: bool,
        /// Row-major 3x3 inverse homography mapping `dst_uv [0..1] -> src_norm [0..1]`.
        inv_homography: [f32; 9],
        opacity: f32,
    },
    /// Single-pass CSS Masking Level 1 composite (`src_rgba * mask_r8 * opacity`).
    MaskComposite {
        src_rgba: Arc<[u8]>,
        mask_r8: Arc<[u8]>,
        width: u32,
        height: u32,
        is_srgb: bool,
        premultiplied: bool,
        opacity: f32,
    },
    /// Single-pass W3C Compositing & Blending Level 1/2 across all 18 `mix-blend-mode`s.
    MixBlend {
        src_rgba: Arc<[u8]>,
        dst_rgba: Arc<[u8]>,
        width: u32,
        height: u32,
        src_is_srgb: bool,
        dst_is_srgb: bool,
        mode_id: u8,
    },
    /// Separable 2-pass GPU Gaussian blur (H-pass in `prepare()`, V-pass + optional tint in `draw()`).
    GaussianBlur {
        src_rgba: Arc<[u8]>,
        width: u32,
        height: u32,
        is_srgb: bool,
        sigma: f32,
        /// Optional shadow tint `[r, g, b, a]` in sRGB (`None` preserves blurred RGBA colors).
        tint_srgb: Option<[f32; 4]>,
        clamp_edge: bool,
    },
    /// Full W3C Filter Effects Level 1/2 chain: optional 2-pass separable GPU Gaussian blur
    /// (zero or mirror-edge) followed by single-pass pre-folded sRGB color matrix, optional
    /// `R8Unorm` mask, analytical rounded-rect SDF clip, and `opacity` / `backdrop-opacity`.
    FilterChain {
        src_rgba: Arc<[u8]>,
        width: u32,
        height: u32,
        is_srgb: bool,
        /// Normalized `[u0, v0, u1, v1]` crop sub-rect inside `(width, height)`.
        crop_rect: [f32; 4],
        blur_sigma: f32,
        /// `0 = zero` (element filter), `1 = clamp`, `2 = mirror` (`backdrop-blur-*`).
        blur_edge_mode: u8,
        color_matrix: [f32; 12],
        color_opacity: f32,
        opacity: f32,
        border_radius: [f32; 4],
        mask_r8: Option<Arc<[u8]>>,
    },
}

/// First-class `iced_wgpu::primitive::Primitive` hosting ISS GPU rendering passes.
#[derive(Debug, Clone)]
pub struct IssGpuPrimitive {
    id: u64,
    pin_key: Option<u64>,
    op: GpuOp,
}

impl IssGpuPrimitive {
    /// Creates a new primitive carrying `op` with a unique monotonic frame-lookup identifier.
    ///
    /// Automatically captures any active ambient CSS `will-change` pin key (`#180`).
    #[inline]
    pub fn new(op: GpuOp) -> Self {
        Self {
            id: NEXT_PRIMITIVE_ID.fetch_add(1, Ordering::Relaxed),
            pin_key: crate::interactivity::current_will_change_pin_key(),
            op,
        }
    }

    /// Attaches an explicit CSS `will-change` texture pool pin key to this primitive.
    #[inline]
    pub fn with_pin_key(mut self, pin_key: Option<u64>) -> Self {
        self.pin_key = pin_key;
        self
    }

    /// Constructs a textured RGBA8 blit primitive with rounded-rect SDF clipping and opacity.
    #[inline]
    pub fn blit_rgba(
        rgba: Arc<[u8]>,
        width: u32,
        height: u32,
        border_radius: [f32; 4],
        opacity: f32,
        premultiplied: bool,
        nearest: bool,
    ) -> Self {
        Self::new(GpuOp::BlitRgba {
            rgba,
            width,
            height,
            border_radius,
            opacity,
            premultiplied,
            nearest,
            is_srgb_override: None,
        })
    }

    /// Constructs a textured RGBA8 blit primitive from a captured subtree with explicit sRGB flag.
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn blit_captured(
        rgba: Arc<[u8]>,
        width: u32,
        height: u32,
        border_radius: [f32; 4],
        opacity: f32,
        premultiplied: bool,
        is_srgb: bool,
    ) -> Self {
        Self::new(GpuOp::BlitRgba {
            rgba,
            width,
            height,
            border_radius,
            opacity,
            premultiplied,
            nearest: false,
            is_srgb_override: Some(is_srgb),
        })
    }

    /// Constructs a single-pass CSS mask composite primitive (`src_rgba * mask_r8 * opacity`).
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn mask_composite(
        src_rgba: Arc<[u8]>,
        mask_r8: Arc<[u8]>,
        width: u32,
        height: u32,
        is_srgb: bool,
        premultiplied: bool,
        opacity: f32,
    ) -> Self {
        Self::new(GpuOp::MaskComposite {
            src_rgba,
            mask_r8,
            width,
            height,
            is_srgb,
            premultiplied,
            opacity,
        })
    }

    /// Constructs a single-pass W3C `mix-blend-mode` composite primitive across all 18 modes.
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn mix_blend(
        src_rgba: Arc<[u8]>,
        dst_rgba: Arc<[u8]>,
        width: u32,
        height: u32,
        src_is_srgb: bool,
        dst_is_srgb: bool,
        mode_id: u8,
    ) -> Self {
        Self::new(GpuOp::MixBlend {
            src_rgba,
            dst_rgba,
            width,
            height,
            src_is_srgb,
            dst_is_srgb,
            mode_id,
        })
    }

    /// Constructs a separable 2-pass GPU Gaussian blur primitive (for `text-shadow` and G5 filters).
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn gaussian_blur(
        src_rgba: Arc<[u8]>,
        width: u32,
        height: u32,
        is_srgb: bool,
        sigma: f32,
        tint_srgb: Option<[f32; 4]>,
        clamp_edge: bool,
    ) -> Self {
        Self::new(GpuOp::GaussianBlur {
            src_rgba,
            width,
            height,
            is_srgb,
            sigma,
            tint_srgb,
            clamp_edge,
        })
    }

    /// Constructs a full W3C filter / backdrop-filter chain primitive (optional H+V GPU Gaussian
    /// blur + single-pass pre-folded sRGB color matrix + SDF rounded clip + optional mask).
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn filter_chain(
        src_rgba: Arc<[u8]>,
        width: u32,
        height: u32,
        is_srgb: bool,
        crop_rect: [f32; 4],
        blur_sigma: f32,
        blur_edge_mode: u8,
        color_matrix: [f32; 12],
        color_opacity: f32,
        opacity: f32,
        border_radius: [f32; 4],
        mask_r8: Option<Arc<[u8]>>,
    ) -> Self {
        Self::new(GpuOp::FilterChain {
            src_rgba,
            width,
            height,
            is_srgb,
            crop_rect,
            blur_sigma,
            blur_edge_mode,
            color_matrix,
            color_opacity,
            opacity,
            border_radius,
            mask_r8,
        })
    }

    /// Constructs an analytical rounded-rect SDF solid fill primitive.
    #[inline]
    pub fn solid_sdf(color: [f32; 4], border_radius: [f32; 4], opacity: f32) -> Self {
        Self::new(GpuOp::SolidSdf {
            color,
            border_radius,
            opacity,
        })
    }

    /// Constructs a 4x4 projective transform warp primitive over captured RGBA8 subtree pixels.
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn transform_warp(
        rgba: Arc<[u8]>,
        width: u32,
        height: u32,
        is_srgb: bool,
        premultiplied: bool,
        inv_homography: [f32; 9],
        opacity: f32,
    ) -> Self {
        Self::new(GpuOp::TransformWarp {
            rgba,
            width,
            height,
            is_srgb,
            premultiplied,
            inv_homography,
            opacity,
        })
    }

    #[inline]
    pub fn id(&self) -> u64 {
        self.id
    }

    #[inline]
    pub fn op(&self) -> &GpuOp {
        &self.op
    }
}

impl primitive::Primitive for IssGpuPrimitive {
    type Pipeline = IssGpuPipeline;

    fn prepare(
        &self,
        pipeline: &mut Self::Pipeline,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        let scale = viewport.scale_factor().max(crate::effects::current_render_scale());
        let (phys_w, phys_h) = physical_size(bounds.width, bounds.height, scale);
        let eff_scale = scale.clamp(1.0, 3.0);

        match &self.op {
            GpuOp::BlitRgba {
                rgba,
                width,
                height,
                border_radius,
                opacity,
                premultiplied,
                nearest,
                is_srgb_override,
            } => {
                let w = (*width).max(1);
                let h = (*height).max(1);
                if w > super::pool::MAX_TEXTURE_DIM || h > super::pool::MAX_TEXTURE_DIM {
                    return;
                }
                let expected_len = (w as usize).saturating_mul(h as usize).saturating_mul(4);
                if rgba.len() < expected_len {
                    return;
                }
                let use_srgb = is_srgb_override.unwrap_or_else(|| pipeline.format.is_srgb());
                let tex_format = if use_srgb {
                    wgpu::TextureFormat::Rgba8UnormSrgb
                } else {
                    wgpu::TextureFormat::Rgba8Unorm
                };
                let handle = pipeline.pool.acquire_pinned(
                    device,
                    &pipeline.texture_layout,
                    w,
                    h,
                    tex_format,
                    self.pin_key,
                );
                if let Some(tex) = pipeline.pool.get(handle) {
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &tex.texture,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        &rgba[..expected_len],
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
                }
                let uv_max_u = (w as f32) / (handle.bucket_w as f32);
                let uv_max_v = (h as f32) / (handle.bucket_h as f32);
                let scaled_radii = border_radius.map(|r| r * eff_scale);
                let uniforms = BlitUniforms::textured(
                    [0.0, 0.0, uv_max_u, uv_max_v],
                    scaled_radii,
                    [phys_w as f32, phys_h as f32],
                    *opacity,
                    *premultiplied,
                );
                let uniform_slot = pipeline.acquire_uniform_slot(device);
                queue.write_buffer(&pipeline.uniform_pool[uniform_slot].buffer, 0, &uniforms.to_bytes());
                pipeline.prepared.push(PreparedDraw {
                    id: self.id,
                    uniform_slot,
                    texture: Some(handle),
                    kind: PreparedKind::Blit {
                        premultiplied: *premultiplied,
                        nearest: *nearest,
                    },
                });
            }
            GpuOp::SolidSdf {
                color,
                border_radius,
                opacity,
            } => {
                let scaled_radii = border_radius.map(|r| r * eff_scale);
                let uniforms = BlitUniforms::solid_sdf(
                    *color,
                    scaled_radii,
                    [phys_w as f32, phys_h as f32],
                    *opacity,
                );
                let uniform_slot = pipeline.acquire_uniform_slot(device);
                queue.write_buffer(&pipeline.uniform_pool[uniform_slot].buffer, 0, &uniforms.to_bytes());
                pipeline.prepared.push(PreparedDraw {
                    id: self.id,
                    uniform_slot,
                    texture: None,
                    kind: PreparedKind::Blit {
                        premultiplied: false,
                        nearest: false,
                    },
                });
            }
            GpuOp::TransformWarp {
                rgba,
                width,
                height,
                is_srgb,
                premultiplied,
                inv_homography,
                opacity,
            } => {
                let w = (*width).max(1);
                let h = (*height).max(1);
                if w > super::pool::MAX_TEXTURE_DIM || h > super::pool::MAX_TEXTURE_DIM {
                    return;
                }
                let expected_len = (w as usize).saturating_mul(h as usize).saturating_mul(4);
                if rgba.len() < expected_len {
                    return;
                }
                let tex_format = if *is_srgb {
                    wgpu::TextureFormat::Rgba8UnormSrgb
                } else {
                    wgpu::TextureFormat::Rgba8Unorm
                };
                let handle = pipeline.pool.acquire_pinned(
                    device,
                    &pipeline.texture_layout,
                    w,
                    h,
                    tex_format,
                    self.pin_key,
                );
                if let Some(tex) = pipeline.pool.get(handle) {
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &tex.texture,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        &rgba[..expected_len],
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
                }
                let uv_max_u = (w as f32) / (handle.bucket_w as f32);
                let uv_max_v = (h as f32) / (handle.bucket_h as f32);
                let uniforms = TransformWarpUniforms {
                    inv_homography: *inv_homography,
                    uv_rect: [0.0, 0.0, uv_max_u, uv_max_v],
                    src_phys_size: [w as f32, h as f32],
                    opacity: *opacity,
                    premultiplied: *premultiplied,
                };
                let uniform_slot = pipeline.acquire_warp_uniform_slot(device);
                queue.write_buffer(
                    &pipeline.warp_uniform_pool[uniform_slot].buffer,
                    0,
                    &uniforms.to_bytes(),
                );
                pipeline.prepared.push(PreparedDraw {
                    id: self.id,
                    uniform_slot,
                    texture: Some(handle),
                    kind: PreparedKind::TransformWarp,
                });
            }
            GpuOp::MaskComposite {
                src_rgba,
                mask_r8,
                width,
                height,
                is_srgb,
                premultiplied,
                opacity,
            } => {
                let w = (*width).max(1);
                let h = (*height).max(1);
                if w > super::pool::MAX_TEXTURE_DIM || h > super::pool::MAX_TEXTURE_DIM {
                    return;
                }
                let rgba_len = (w as usize).saturating_mul(h as usize).saturating_mul(4);
                let mask_len = (w as usize).saturating_mul(h as usize);
                if src_rgba.len() < rgba_len || mask_r8.len() < mask_len {
                    return;
                }
                let src_fmt = if *is_srgb {
                    wgpu::TextureFormat::Rgba8UnormSrgb
                } else {
                    wgpu::TextureFormat::Rgba8Unorm
                };
                let src_handle = pipeline.pool.acquire_pinned(
                    device,
                    &pipeline.texture_layout,
                    w,
                    h,
                    src_fmt,
                    self.pin_key,
                );
                let mask_handle = pipeline.pool.acquire(
                    device,
                    &pipeline.texture_layout,
                    w,
                    h,
                    wgpu::TextureFormat::R8Unorm,
                );
                if let Some(tex) = pipeline.pool.get(src_handle) {
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &tex.texture,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        &src_rgba[..rgba_len],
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
                }
                if let Some(tex) = pipeline.pool.get(mask_handle) {
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &tex.texture,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        &mask_r8[..mask_len],
                        wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(w),
                            rows_per_image: Some(h),
                        },
                        wgpu::Extent3d {
                            width: w,
                            height: h,
                            depth_or_array_layers: 1,
                        },
                    );
                }
                let (Some(src_tex), Some(mask_tex)) = (
                    pipeline.pool.get(src_handle),
                    pipeline.pool.get(mask_handle),
                ) else {
                    return;
                };
                let dual_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("iss::gpu mask dual texture bind group"),
                    layout: &pipeline.dual_texture_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&src_tex.view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&mask_tex.view),
                        },
                    ],
                });
                let dual_bg_idx = pipeline.dual_bind_groups.len();
                pipeline.dual_bind_groups.push(dual_bg);

                let uniforms = MaskCompositeUniforms {
                    src_uv_rect: [
                        0.0,
                        0.0,
                        (w as f32) / (src_handle.bucket_w as f32),
                        (h as f32) / (src_handle.bucket_h as f32),
                    ],
                    mask_uv_rect: [
                        0.0,
                        0.0,
                        (w as f32) / (mask_handle.bucket_w as f32),
                        (h as f32) / (mask_handle.bucket_h as f32),
                    ],
                    opacity: *opacity,
                    premultiplied: *premultiplied,
                };
                let uniform_slot = pipeline.acquire_uniform_slot(device);
                queue.write_buffer(
                    &pipeline.uniform_pool[uniform_slot].buffer,
                    0,
                    &uniforms.to_bytes(),
                );
                pipeline.prepared.push(PreparedDraw {
                    id: self.id,
                    uniform_slot,
                    texture: None,
                    kind: PreparedKind::MaskComposite { dual_bg_idx },
                });
            }
            GpuOp::MixBlend {
                src_rgba,
                dst_rgba,
                width,
                height,
                src_is_srgb,
                dst_is_srgb,
                mode_id,
            } => {
                let w = (*width).max(1);
                let h = (*height).max(1);
                if w > super::pool::MAX_TEXTURE_DIM || h > super::pool::MAX_TEXTURE_DIM {
                    return;
                }
                let expected_len = (w as usize).saturating_mul(h as usize).saturating_mul(4);
                if src_rgba.len() < expected_len || dst_rgba.len() < expected_len {
                    return;
                }
                let src_fmt = if *src_is_srgb {
                    wgpu::TextureFormat::Rgba8UnormSrgb
                } else {
                    wgpu::TextureFormat::Rgba8Unorm
                };
                let dst_fmt = if *dst_is_srgb {
                    wgpu::TextureFormat::Rgba8UnormSrgb
                } else {
                    wgpu::TextureFormat::Rgba8Unorm
                };
                let src_handle = pipeline.pool.acquire_pinned(
                    device,
                    &pipeline.texture_layout,
                    w,
                    h,
                    src_fmt,
                    self.pin_key,
                );
                let dst_handle =
                    pipeline
                        .pool
                        .acquire(device, &pipeline.texture_layout, w, h, dst_fmt);
                if let Some(tex) = pipeline.pool.get(src_handle) {
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &tex.texture,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        &src_rgba[..expected_len],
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
                }
                if let Some(tex) = pipeline.pool.get(dst_handle) {
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &tex.texture,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        &dst_rgba[..expected_len],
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
                }
                let (Some(src_tex), Some(dst_tex)) = (
                    pipeline.pool.get(src_handle),
                    pipeline.pool.get(dst_handle),
                ) else {
                    return;
                };
                let dual_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("iss::gpu mix blend dual texture bind group"),
                    layout: &pipeline.dual_texture_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&src_tex.view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&dst_tex.view),
                        },
                    ],
                });
                let dual_bg_idx = pipeline.dual_bind_groups.len();
                pipeline.dual_bind_groups.push(dual_bg);

                let uniforms = MixBlendUniforms {
                    src_uv_rect: [
                        0.0,
                        0.0,
                        (w as f32) / (src_handle.bucket_w as f32),
                        (h as f32) / (src_handle.bucket_h as f32),
                    ],
                    dst_uv_rect: [
                        0.0,
                        0.0,
                        (w as f32) / (dst_handle.bucket_w as f32),
                        (h as f32) / (dst_handle.bucket_h as f32),
                    ],
                    mode_id: *mode_id,
                    target_is_srgb: pipeline.format.is_srgb(),
                    src_is_srgb: *src_is_srgb,
                    dst_is_srgb: *dst_is_srgb,
                };
                let uniform_slot = pipeline.acquire_uniform_slot(device);
                queue.write_buffer(
                    &pipeline.uniform_pool[uniform_slot].buffer,
                    0,
                    &uniforms.to_bytes(),
                );
                pipeline.prepared.push(PreparedDraw {
                    id: self.id,
                    uniform_slot,
                    texture: None,
                    kind: PreparedKind::MixBlend { dual_bg_idx },
                });
            }
            GpuOp::GaussianBlur {
                src_rgba,
                width,
                height,
                is_srgb,
                sigma,
                tint_srgb,
                clamp_edge,
            } => {
                let w = (*width).max(1);
                let h = (*height).max(1);
                if w > super::pool::MAX_TEXTURE_DIM || h > super::pool::MAX_TEXTURE_DIM {
                    return;
                }
                let expected_len = (w as usize).saturating_mul(h as usize).saturating_mul(4);
                if src_rgba.len() < expected_len {
                    return;
                }
                let src_fmt = if *is_srgb {
                    wgpu::TextureFormat::Rgba8UnormSrgb
                } else {
                    wgpu::TextureFormat::Rgba8Unorm
                };
                let src_handle = pipeline.pool.acquire_pinned(
                    device,
                    &pipeline.texture_layout,
                    w,
                    h,
                    src_fmt,
                    self.pin_key,
                );
                let mid_handle = pipeline.pool.acquire(
                    device,
                    &pipeline.texture_layout,
                    w,
                    h,
                    pipeline.format,
                );
                if let Some(tex) = pipeline.pool.get(src_handle) {
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &tex.texture,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        &src_rgba[..expected_len],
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
                }

                let raw_sigma = sigma.max(0.0);
                let stride = if raw_sigma > 20.0 {
                    (raw_sigma / 20.0).ceil().min(8.0)
                } else {
                    1.0
                };
                let sigma_shader = (raw_sigma / stride).max(0.05);
                let radius = if raw_sigma <= 0.15 {
                    0.0
                } else {
                    (sigma_shader * 3.0).ceil().clamp(1.0, 64.0)
                };
                let edge_mode = if *clamp_edge { 1u8 } else { 0u8 };

                // Pass 1 (Horizontal blur): `src_handle` -> `mid_handle` offscreen inside `prepare()`.
                let u_h = GaussianBlurUniforms {
                    uv_rect: [
                        0.0,
                        0.0,
                        (w as f32) / (src_handle.bucket_w as f32),
                        (h as f32) / (src_handle.bucket_h as f32),
                    ],
                    step_uv: [stride / (src_handle.bucket_w as f32), 0.0],
                    sigma: sigma_shader,
                    radius_px: radius,
                    tint_color: [1.0, 1.0, 1.0, 1.0],
                    tint_mode: false,
                    edge_mode,
                };
                let slot_h = pipeline.acquire_uniform_slot(device);
                queue.write_buffer(&pipeline.uniform_pool[slot_h].buffer, 0, &u_h.to_bytes());

                if let (Some(src_tex), Some(mid_tex), Some(u_slot_h)) = (
                    pipeline.pool.get(src_handle),
                    pipeline.pool.get(mid_handle),
                    pipeline.uniform_pool.get(slot_h),
                ) {
                    let mut encoder =
                        device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                            label: Some("iss::gpu gaussian blur H encoder"),
                        });
                    {
                        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("iss::gpu gaussian blur H pass"),
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                view: &mid_tex.view,
                                depth_slice: None,
                                resolve_target: None,
                                ops: wgpu::Operations {
                                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                                    store: wgpu::StoreOp::Store,
                                },
                            })],
                            depth_stencil_attachment: None,
                            timestamp_writes: None,
                            occlusion_query_set: None,
                        });
                        pass.set_viewport(0.0, 0.0, w as f32, h as f32, 0.0, 1.0);
                        pass.set_scissor_rect(0, 0, w, h);
                        pass.set_pipeline(&pipeline.gaussian_blur_h_pipeline);
                        pass.set_bind_group(0, &u_slot_h.bg_linear, &[]);
                        pass.set_bind_group(1, &src_tex.bind_group, &[]);
                        pass.draw(0..6, 0..1);
                    }
                    queue.submit([encoder.finish()]);
                }

                // Pass 2 (Vertical blur + optional shadow tint): prepared for main `RenderPass`.
                let (tint_color, tint_mode) = match tint_srgb {
                    Some([r, g, b, a]) => {
                        if pipeline.format.is_srgb() {
                            (
                                [
                                    srgb_to_linear_ch(*r),
                                    srgb_to_linear_ch(*g),
                                    srgb_to_linear_ch(*b),
                                    *a,
                                ],
                                true,
                            )
                        } else {
                            ([*r, *g, *b, *a], true)
                        }
                    }
                    None => ([1.0, 1.0, 1.0, 1.0], false),
                };
                let u_v = GaussianBlurUniforms {
                    uv_rect: [
                        0.0,
                        0.0,
                        (w as f32) / (mid_handle.bucket_w as f32),
                        (h as f32) / (mid_handle.bucket_h as f32),
                    ],
                    step_uv: [0.0, stride / (mid_handle.bucket_h as f32)],
                    sigma: sigma_shader,
                    radius_px: radius,
                    tint_color,
                    tint_mode,
                    edge_mode,
                };
                let slot_v = pipeline.acquire_uniform_slot(device);
                queue.write_buffer(&pipeline.uniform_pool[slot_v].buffer, 0, &u_v.to_bytes());
                pipeline.prepared.push(PreparedDraw {
                    id: self.id,
                    uniform_slot: slot_v,
                    texture: Some(mid_handle),
                    kind: PreparedKind::GaussianBlurV,
                });
            }
            GpuOp::FilterChain {
                src_rgba,
                width,
                height,
                is_srgb,
                crop_rect,
                blur_sigma,
                blur_edge_mode,
                color_matrix,
                color_opacity,
                opacity,
                border_radius,
                mask_r8,
            } => {
                let w = (*width).max(1);
                let h = (*height).max(1);
                if w > super::pool::MAX_TEXTURE_DIM || h > super::pool::MAX_TEXTURE_DIM {
                    return;
                }
                let expected_len = (w as usize).saturating_mul(h as usize).saturating_mul(4);
                if src_rgba.len() < expected_len {
                    return;
                }
                let src_fmt = if *is_srgb {
                    wgpu::TextureFormat::Rgba8UnormSrgb
                } else {
                    wgpu::TextureFormat::Rgba8Unorm
                };
                let src_handle = pipeline.pool.acquire_pinned(
                    device,
                    &pipeline.texture_layout,
                    w,
                    h,
                    src_fmt,
                    self.pin_key,
                );
                if let Some(tex) = pipeline.pool.get(src_handle) {
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &tex.texture,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        &src_rgba[..expected_len],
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
                }

                // Optional separable 2-pass GPU Gaussian blur (`src_handle` -> `mid_h` -> `blurred`).
                let (active_handle, active_is_srgb) = if *blur_sigma >= 0.15 {
                    let raw_sigma = blur_sigma.max(0.15);
                    let stride = if raw_sigma > 20.0 {
                        (raw_sigma / 20.0).ceil().min(8.0)
                    } else {
                        1.0
                    };
                    let sigma_shader = (raw_sigma / stride).max(0.1);
                    let radius = (sigma_shader * 3.0).ceil().clamp(1.0, 64.0);

                    let mid_h = pipeline.pool.acquire(
                        device,
                        &pipeline.texture_layout,
                        w,
                        h,
                        pipeline.format,
                    );
                    let blurred = pipeline.pool.acquire(
                        device,
                        &pipeline.texture_layout,
                        w,
                        h,
                        pipeline.format,
                    );

                    let u_h = GaussianBlurUniforms {
                        uv_rect: [
                            0.0,
                            0.0,
                            (w as f32) / (src_handle.bucket_w as f32),
                            (h as f32) / (src_handle.bucket_h as f32),
                        ],
                        step_uv: [stride / (src_handle.bucket_w as f32), 0.0],
                        sigma: sigma_shader,
                        radius_px: radius,
                        tint_color: [1.0, 1.0, 1.0, 1.0],
                        tint_mode: false,
                        edge_mode: *blur_edge_mode,
                    };
                    let slot_h = pipeline.acquire_uniform_slot(device);
                    queue.write_buffer(&pipeline.uniform_pool[slot_h].buffer, 0, &u_h.to_bytes());

                    let u_v = GaussianBlurUniforms {
                        uv_rect: [
                            0.0,
                            0.0,
                            (w as f32) / (mid_h.bucket_w as f32),
                            (h as f32) / (mid_h.bucket_h as f32),
                        ],
                        step_uv: [0.0, stride / (mid_h.bucket_h as f32)],
                        sigma: sigma_shader,
                        radius_px: radius,
                        tint_color: [1.0, 1.0, 1.0, 1.0],
                        tint_mode: false,
                        edge_mode: *blur_edge_mode,
                    };
                    let slot_v = pipeline.acquire_uniform_slot(device);
                    queue.write_buffer(&pipeline.uniform_pool[slot_v].buffer, 0, &u_v.to_bytes());

                    if let (
                        Some(src_tex),
                        Some(mid_tex),
                        Some(blur_tex),
                        Some(u_slot_h),
                        Some(u_slot_v),
                    ) = (
                        pipeline.pool.get(src_handle),
                        pipeline.pool.get(mid_h),
                        pipeline.pool.get(blurred),
                        pipeline.uniform_pool.get(slot_h),
                        pipeline.uniform_pool.get(slot_v),
                    ) {
                        let mut encoder =
                            device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                                label: Some("iss::gpu filter_chain H+V blur encoder"),
                            });
                        {
                            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                                label: Some("iss::gpu filter_chain blur H pass"),
                                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                    view: &mid_tex.view,
                                    depth_slice: None,
                                    resolve_target: None,
                                    ops: wgpu::Operations {
                                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                                        store: wgpu::StoreOp::Store,
                                    },
                                })],
                                depth_stencil_attachment: None,
                                timestamp_writes: None,
                                occlusion_query_set: None,
                            });
                            pass.set_viewport(0.0, 0.0, w as f32, h as f32, 0.0, 1.0);
                            pass.set_scissor_rect(0, 0, w, h);
                            pass.set_pipeline(&pipeline.gaussian_blur_h_pipeline);
                            pass.set_bind_group(0, &u_slot_h.bg_linear, &[]);
                            pass.set_bind_group(1, &src_tex.bind_group, &[]);
                            pass.draw(0..6, 0..1);
                        }
                        {
                            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                                label: Some("iss::gpu filter_chain blur V pass"),
                                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                    view: &blur_tex.view,
                                    depth_slice: None,
                                    resolve_target: None,
                                    ops: wgpu::Operations {
                                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                                        store: wgpu::StoreOp::Store,
                                    },
                                })],
                                depth_stencil_attachment: None,
                                timestamp_writes: None,
                                occlusion_query_set: None,
                            });
                            pass.set_viewport(0.0, 0.0, w as f32, h as f32, 0.0, 1.0);
                            pass.set_scissor_rect(0, 0, w, h);
                            pass.set_pipeline(&pipeline.gaussian_blur_h_pipeline);
                            pass.set_bind_group(0, &u_slot_v.bg_linear, &[]);
                            pass.set_bind_group(1, &mid_tex.bind_group, &[]);
                            pass.draw(0..6, 0..1);
                        }
                        queue.submit([encoder.finish()]);
                    }
                    (blurred, pipeline.format.is_srgb())
                } else {
                    (src_handle, *is_srgb)
                };

                // Optional `R8Unorm` mask texture upload
                let mask_handle = mask_r8.as_ref().and_then(|mask_bytes| {
                    let mask_len = (w as usize).saturating_mul(h as usize);
                    if mask_bytes.len() < mask_len {
                        return None;
                    }
                    let mh = pipeline.pool.acquire(
                        device,
                        &pipeline.texture_layout,
                        w,
                        h,
                        wgpu::TextureFormat::R8Unorm,
                    );
                    if let Some(mtex) = pipeline.pool.get(mh) {
                        queue.write_texture(
                            wgpu::TexelCopyTextureInfo {
                                texture: &mtex.texture,
                                mip_level: 0,
                                origin: wgpu::Origin3d::ZERO,
                                aspect: wgpu::TextureAspect::All,
                            },
                            &mask_bytes[..mask_len],
                            wgpu::TexelCopyBufferLayout {
                                offset: 0,
                                bytes_per_row: Some(w),
                                rows_per_image: Some(h),
                            },
                            wgpu::Extent3d {
                                width: w,
                                height: h,
                                depth_or_array_layers: 1,
                            },
                        );
                    }
                    Some(mh)
                });

                let Some(active_tex) = pipeline.pool.get(active_handle) else {
                    return;
                };
                let (mask_view, has_mask, mask_uv_max) = match mask_handle
                    .and_then(|mh| pipeline.pool.get(mh).map(|t| (mh, t)))
                {
                    Some((mh, mtex)) => (
                        &mtex.view,
                        true,
                        [
                            (w as f32) / (mh.bucket_w as f32),
                            (h as f32) / (mh.bucket_h as f32),
                        ],
                    ),
                    None => (&pipeline.fallback_white_view, false, [1.0, 1.0]),
                };
                let dual_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("iss::gpu color filter dual texture bind group"),
                    layout: &pipeline.dual_texture_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&active_tex.view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(mask_view),
                        },
                    ],
                });
                let dual_bg_idx = pipeline.dual_bind_groups.len();
                pipeline.dual_bind_groups.push(dual_bg);

                let tex_u_scale = (w as f32) / (active_handle.bucket_w as f32);
                let tex_v_scale = (h as f32) / (active_handle.bucket_h as f32);
                let uv_rect = [
                    crop_rect[0] * tex_u_scale,
                    crop_rect[1] * tex_v_scale,
                    crop_rect[2] * tex_u_scale,
                    crop_rect[3] * tex_v_scale,
                ];
                let scaled_radii = border_radius.map(|r| r * eff_scale);
                let uniforms = ColorFilterUniforms {
                    color_matrix: *color_matrix,
                    uv_rect,
                    border_radius: scaled_radii,
                    phys_size: [phys_w as f32, phys_h as f32],
                    opacity: *opacity,
                    color_opacity: *color_opacity,
                    src_is_srgb: active_is_srgb,
                    target_is_srgb: pipeline.format.is_srgb(),
                    has_mask,
                    mask_uv_max,
                };
                let uniform_slot = pipeline.acquire_color_filter_uniform_slot(device);
                queue.write_buffer(
                    &pipeline.color_filter_uniform_pool[uniform_slot].buffer,
                    0,
                    &uniforms.to_bytes(),
                );
                pipeline.prepared.push(PreparedDraw {
                    id: self.id,
                    uniform_slot,
                    texture: None,
                    kind: PreparedKind::ColorFilter { dual_bg_idx },
                });
            }
        }
    }

    fn draw(&self, pipeline: &Self::Pipeline, render_pass: &mut wgpu::RenderPass<'_>) -> bool {
        let Some(entry) = pipeline.prepared.iter().find(|e| e.id == self.id) else {
            return true;
        };
        let tex_bg = match entry.texture.and_then(|h| pipeline.pool.get(h)) {
            Some(tex) => &tex.bind_group,
            None => &pipeline.fallback_white_bg,
        };

        match entry.kind {
            PreparedKind::Blit {
                premultiplied,
                nearest,
            } => {
                let Some(u_slot) = pipeline.uniform_pool.get(entry.uniform_slot) else {
                    return true;
                };
                let gpu_pipeline = if premultiplied {
                    &pipeline.blit_premul_pipeline
                } else {
                    &pipeline.blit_straight_pipeline
                };
                let params_bg = if nearest {
                    &u_slot.bg_nearest
                } else {
                    &u_slot.bg_linear
                };
                render_pass.set_pipeline(gpu_pipeline);
                render_pass.set_bind_group(0, params_bg, &[]);
                render_pass.set_bind_group(1, tex_bg, &[]);
                render_pass.draw(0..6, 0..1);
            }
            PreparedKind::TransformWarp => {
                let Some(u_slot) = pipeline.warp_uniform_pool.get(entry.uniform_slot) else {
                    return true;
                };
                render_pass.set_pipeline(&pipeline.transform_warp_pipeline);
                render_pass.set_bind_group(0, &u_slot.bg_linear, &[]);
                render_pass.set_bind_group(1, tex_bg, &[]);
                render_pass.draw(0..6, 0..1);
            }
            PreparedKind::MaskComposite { dual_bg_idx } => {
                let (Some(u_slot), Some(dual_bg)) = (
                    pipeline.uniform_pool.get(entry.uniform_slot),
                    pipeline.dual_bind_groups.get(dual_bg_idx),
                ) else {
                    return true;
                };
                render_pass.set_pipeline(&pipeline.mask_composite_pipeline);
                render_pass.set_bind_group(0, &u_slot.bg_linear, &[]);
                render_pass.set_bind_group(1, dual_bg, &[]);
                render_pass.draw(0..6, 0..1);
            }
            PreparedKind::MixBlend { dual_bg_idx } => {
                let (Some(u_slot), Some(dual_bg)) = (
                    pipeline.uniform_pool.get(entry.uniform_slot),
                    pipeline.dual_bind_groups.get(dual_bg_idx),
                ) else {
                    return true;
                };
                render_pass.set_pipeline(&pipeline.mix_blend_pipeline);
                render_pass.set_bind_group(0, &u_slot.bg_linear, &[]);
                render_pass.set_bind_group(1, dual_bg, &[]);
                render_pass.draw(0..6, 0..1);
            }
            PreparedKind::GaussianBlurV => {
                let Some(u_slot) = pipeline.uniform_pool.get(entry.uniform_slot) else {
                    return true;
                };
                render_pass.set_pipeline(&pipeline.gaussian_blur_v_pipeline);
                render_pass.set_bind_group(0, &u_slot.bg_linear, &[]);
                render_pass.set_bind_group(1, tex_bg, &[]);
                render_pass.draw(0..6, 0..1);
            }
            PreparedKind::ColorFilter { dual_bg_idx } => {
                let (Some(u_slot), Some(dual_bg)) = (
                    pipeline.color_filter_uniform_pool.get(entry.uniform_slot),
                    pipeline.dual_bind_groups.get(dual_bg_idx),
                ) else {
                    return true;
                };
                render_pass.set_pipeline(&pipeline.color_filter_pipeline);
                render_pass.set_bind_group(0, &u_slot.bg_linear, &[]);
                render_pass.set_bind_group(1, dual_bg, &[]);
                render_pass.draw(0..6, 0..1);
            }
        }
        true
    }
}

#[inline]
fn srgb_to_linear_ch(c: f32) -> f32 {
    let x = c.clamp(0.0, 1.0);
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}
