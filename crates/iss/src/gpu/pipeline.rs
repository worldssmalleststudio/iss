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
    BlitUniforms, TransformWarpUniforms, BLIT_SDF_WGSL, TRANSFORM_WARP_WGSL,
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
    params_layout: wgpu::BindGroupLayout,
    warp_params_layout: wgpu::BindGroupLayout,
    texture_layout: wgpu::BindGroupLayout,
    linear_sampler: wgpu::Sampler,
    nearest_sampler: wgpu::Sampler,
    _fallback_white_tex: wgpu::Texture,
    _fallback_white_view: wgpu::TextureView,
    fallback_white_bg: wgpu::BindGroup,
    pool: GpuTexturePool,
    uniform_pool: Vec<UniformSlot>,
    uniform_cursor: usize,
    warp_uniform_pool: Vec<UniformSlot>,
    warp_uniform_cursor: usize,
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

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("iss::gpu blit pipeline layout"),
            bind_group_layouts: &[&params_layout, &texture_layout],
            push_constant_ranges: &[],
        });

        let warp_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("iss::gpu transform warp pipeline layout"),
            bind_group_layouts: &[&warp_params_layout, &texture_layout],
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
            params_layout,
            warp_params_layout,
            texture_layout,
            linear_sampler,
            nearest_sampler,
            _fallback_white_tex: fallback_white_tex,
            _fallback_white_view: fallback_white_view,
            fallback_white_bg,
            pool: GpuTexturePool::default(),
            uniform_pool: Vec::new(),
            uniform_cursor: 0,
            warp_uniform_pool: Vec::new(),
            warp_uniform_cursor: 0,
            prepared: Vec::new(),
            pipeline_compiles: 1,
        }
    }

    fn trim(&mut self) {
        self.prepared.clear();
        self.uniform_cursor = 0;
        self.warp_uniform_cursor = 0;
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
}

/// First-class `iced_wgpu::primitive::Primitive` hosting ISS GPU rendering passes.
#[derive(Debug, Clone)]
pub struct IssGpuPrimitive {
    id: u64,
    op: GpuOp,
}

impl IssGpuPrimitive {
    /// Creates a new primitive carrying `op` with a unique monotonic frame-lookup identifier.
    #[inline]
    pub fn new(op: GpuOp) -> Self {
        Self {
            id: NEXT_PRIMITIVE_ID.fetch_add(1, Ordering::Relaxed),
            op,
        }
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
            } => {
                let w = (*width).max(1);
                let h = (*height).max(1);
                let expected_len = (w as usize).saturating_mul(h as usize).saturating_mul(4);
                if rgba.len() < expected_len {
                    return;
                }
                let tex_format = if pipeline.format.is_srgb() {
                    wgpu::TextureFormat::Rgba8UnormSrgb
                } else {
                    wgpu::TextureFormat::Rgba8Unorm
                };
                let handle = pipeline.pool.acquire(
                    device,
                    &pipeline.texture_layout,
                    w,
                    h,
                    tex_format,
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
                let expected_len = (w as usize).saturating_mul(h as usize).saturating_mul(4);
                if rgba.len() < expected_len {
                    return;
                }
                let tex_format = if *is_srgb {
                    wgpu::TextureFormat::Rgba8UnormSrgb
                } else {
                    wgpu::TextureFormat::Rgba8Unorm
                };
                let handle = pipeline.pool.acquire(
                    device,
                    &pipeline.texture_layout,
                    w,
                    h,
                    tex_format,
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
        }
        true
    }
}
