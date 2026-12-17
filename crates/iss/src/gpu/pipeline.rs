//! Shared [`IssGpuPipeline`] and [`IssGpuPrimitive`] wired into `iced_wgpu::primitive`.
//!
//! Pipelines, samplers, bind group layouts, and uniform buffers are created once per
//! `iced_wgpu::Engine` and cached inside `iced_wgpu::primitive::Storage` with zero per-frame
//! pipeline recompilations and strict `max_bind_groups <= 2` compliance.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use iced_graphics::Viewport;
use iced_wgpu::primitive;
use iced_wgpu::wgpu;

use iced::Rectangle;
use iss_core::ResolvedCorners;

use super::pool::{
    bucket_dim, bytes_per_pixel, next_view_id, physical_size, GpuTexturePool, PoolStats,
    PooledTextureHandle, DEFAULT_MAX_IDLE_FRAMES,
};
use super::shaders::{
    BlitUniforms, ColorFilterUniforms, GaussianBlurUniforms, GradientUniforms,
    MaskCompositeUniforms, MixBlendUniforms, TransformWarpUniforms, BLIT_SDF_WGSL,
    COLOR_FILTER_WGSL, GAUSSIAN_BLUR_WGSL, GRADIENT_WGSL, MASK_COMPOSITE_WGSL, MIX_BLEND_WGSL,
    TRANSFORM_WARP_WGSL,
};
use super::subtree::{
    current_active_gpu_context, get_or_register_live_gpu_device, readback_gpu_texture_rgba,
    release_live_gpu_device, BlurCacheKey, GpuPixelSource, OrderedBlurCacheKey, PendingBlurJob,
    PendingOrderedFilterJob, RegisteredGpuContext,
};

static NEXT_PRIMITIVE_ID: AtomicU64 = AtomicU64::new(1);
static ORDERED_FILTER_SUBMITS: AtomicU64 = AtomicU64::new(0);
static ORDERED_FILTER_CACHE_HITS: AtomicU64 = AtomicU64::new(0);

/// Returns `(ordered_filter_encoder_submits, ordered_blur_cache_hits)` for GPU perf tests.
#[doc(hidden)]
#[inline]
pub fn _ordered_filter_stats() -> (u64, u64) {
    (
        ORDERED_FILTER_SUBMITS.load(Ordering::Relaxed),
        ORDERED_FILTER_CACHE_HITS.load(Ordering::Relaxed),
    )
}

/// Resets `OrderedFilterChain` submit and blur-cache hit counters.
#[doc(hidden)]
#[inline]
pub fn _reset_ordered_filter_stats() {
    ORDERED_FILTER_SUBMITS.store(0, Ordering::Relaxed);
    ORDERED_FILTER_CACHE_HITS.store(0, Ordering::Relaxed);
}

/// Reusable 64-byte uniform buffer paired with prebuilt `@group(0)` bind groups for both
/// linear and nearest samplers (zero per-frame buffer or bind-group allocation after warmup).
struct UniformSlot {
    buffer: wgpu::Buffer,
    bg_linear: wgpu::BindGroup,
    bg_nearest: wgpu::BindGroup,
}

/// Reusable uniform buffer paired with a single linear-sampler `@group(0)` bind group
/// (for passes that never bind a nearest sampler: `TransformWarp` and `ColorFilter`).
struct LinearUniformSlot {
    buffer: wgpu::Buffer,
    bg_linear: wgpu::BindGroup,
}

#[derive(Debug, Clone, Copy)]
enum PreparedKind {
    Blit { premultiplied: bool, nearest: bool },
    TransformWarp,
    MaskComposite { dual_bg_idx: usize },
    MixBlend { dual_bg_idx: usize },
    GaussianBlurV,
    ColorFilter { dual_bg_idx: usize },
    AnalyticalGradient { dual_bg_idx: Option<usize> },
}

#[derive(Debug, Clone, Copy)]
enum PreparedTex {
    None,
    Pooled(PooledTextureHandle),
    Direct(usize),
}

#[derive(Debug, Clone, Copy)]
enum ResolvedSource {
    Direct {
        bg_idx: usize,
        view_idx: usize,
        bucket_w: u32,
        bucket_h: u32,
        is_srgb: bool,
    },
    Pooled {
        handle: PooledTextureHandle,
        is_srgb: bool,
    },
}

impl ResolvedSource {
    #[inline]
    fn bucket_dims(self) -> (u32, u32) {
        match self {
            Self::Direct { bucket_w, bucket_h, .. } => (bucket_w, bucket_h),
            Self::Pooled { handle, .. } => (handle.bucket_w, handle.bucket_h),
        }
    }

    #[inline]
    fn is_srgb(self) -> bool {
        match self {
            Self::Direct { is_srgb, .. } | Self::Pooled { is_srgb, .. } => is_srgb,
        }
    }

    #[inline]
    fn to_prepared_tex(self) -> PreparedTex {
        match self {
            Self::Direct { bg_idx, .. } => PreparedTex::Direct(bg_idx),
            Self::Pooled { handle, .. } => PreparedTex::Pooled(handle),
        }
    }
}

const MAX_BLUR_CACHE_ENTRIES: usize = 128;
const MAX_BLUR_CACHE_BYTES: usize = 32 * 1024 * 1024;
const MAX_MASK_CACHE_ENTRIES: usize = 64;
const MAX_MASK_CACHE_BYTES: usize = 8 * 1024 * 1024;
const MAX_GRADIENT_STOP_CACHE_ENTRIES: usize = 64;
const MAX_DUAL_BG_CACHE_ENTRIES: usize = 256;

const FALLBACK_WHITE_VIEW_ID: u64 = 1;
const FALLBACK_STOP_TABLE_VIEW_ID: u64 = 2;

type MaskCacheKey = (usize, u32, u32);
type DualBgCacheKey = (u8, u64, u64);

struct CachedDualBindGroup {
    bg: wgpu::BindGroup,
    last_used_frame: u64,
}

struct CachedGradientStopTex {
    _tex: wgpu::Texture,
    view: wgpu::TextureView,
    view_id: u64,
    last_used_frame: u64,
}

struct BlurTexSlot {
    _tex: wgpu::Texture,
    view: wgpu::TextureView,
    view_id: u64,
    bind_group: wgpu::BindGroup,
    format: wgpu::TextureFormat,
    bucket_w: u32,
    bucket_h: u32,
    byte_size: usize,
    last_used_frame: u64,
}

struct CachedBlurOutput {
    slot: BlurTexSlot,
    w: u32,
    h: u32,
    last_used_frame: u64,
    just_created: bool,
}

struct CachedMaskTex {
    _keep_alive: Arc<[u8]>,
    _tex: wgpu::Texture,
    view: wgpu::TextureView,
    view_id: u64,
    bucket_w: u32,
    bucket_h: u32,
    byte_size: usize,
    last_used_frame: u64,
}

#[inline]
fn compute_blur_downscale(rw: u32, rh: u32, blur_sigma: f32) -> (u32, u32, u32) {
    let sched = crate::backend::blur_math::BlurSchedule::compute_region(rw, rh, blur_sigma);
    (sched.ds_width, sched.ds_height, sched.downscale)
}

#[inline]
fn blur_axis_params(blur_sigma: f32, src_dim: u32, out_dim: u32) -> (f32, f32, f32) {
    let ds = ((src_dim.max(1) as f32) / (out_dim.max(1) as f32)).max(1.0);
    let var_box = (ds * ds - 1.0) / 12.0;
    let var_res = (blur_sigma * blur_sigma - var_box).max(0.0);
    let sigma_ds = (var_res.sqrt() / ds).max(0.15);
    let radius = (sigma_ds * 3.0).ceil().clamp(1.0, 64.0);
    (1.0, sigma_ds, radius)
}

#[inline]
fn is_identity_color_filter(m: &[f32; 12], staged: bool) -> bool {
    if staged {
        (m[0] - 1.0).abs() <= 1e-4
            && (m[1] - 1.0).abs() <= 1e-4
            && m[2] <= 1e-4
            && m[3] <= 1e-4
            && (m[4] - 1.0).abs() <= 1e-4
            && m[5] <= 1e-4
            && m[8] < 0.5
    } else {
        m.iter()
            .zip(ColorFilterUniforms::IDENTITY_MATRIX.iter())
            .all(|(&a, &b)| (a - b).abs() <= 1e-4)
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn enqueue_pending_blur_job(
    src_rgba: &GpuPixelSource,
    width: u32,
    height: u32,
    is_srgb: bool,
    src_region: Option<[u32; 4]>,
    blur_sigma: f32,
    blur_edge_mode: u8,
) {
    if blur_sigma < 0.15 {
        return;
    }
    let Some(src_id) = src_rgba.cache_identity() else {
        return;
    };
    let w = width.max(1);
    let h = height.max(1);
    let [rx, ry, rw_in, rh_in] = match src_region {
        Some([x, y, rw, rh]) => [x.min(w), y.min(h), rw.max(1), rh.max(1)],
        None => [0, 0, w, h],
    };
    let rw = rx.saturating_add(rw_in).min(w).saturating_sub(rx).max(1);
    let rh = ry.saturating_add(rh_in).min(h).saturating_sub(ry).max(1);
    let (out_w, out_h, ds) = compute_blur_downscale(rw, rh, blur_sigma);
    let key: BlurCacheKey = (
        src_id,
        rx,
        ry,
        rw,
        rh,
        blur_sigma.to_bits(),
        blur_edge_mode,
        out_w,
        out_h,
    );
    if let Some(ctx) = current_active_gpu_context() {
        ctx.enqueue_pending_blur_job(PendingBlurJob {
            key,
            src_rgba: src_rgba.clone(),
            width: w,
            height: h,
            is_srgb,
            rx,
            ry,
            rw,
            rh,
            blur_sigma,
            blur_edge_mode,
            out_w,
            out_h,
            ds,
        });
    }
}

struct OrderedFilterPlan<'a> {
    w: u32,
    h: u32,
    rx: u32,
    ry: u32,
    rw: u32,
    rh: u32,
    offscreen_steps: usize,
    fused_terminal_ops: Option<&'a [iss_core::values::ColorFilterOp]>,
    cache_key: Option<OrderedBlurCacheKey>,
}

#[allow(clippy::too_many_arguments)]
fn compute_ordered_filter_plan<'a>(
    src_rgba: &GpuPixelSource,
    width: u32,
    height: u32,
    is_srgb: bool,
    src_region: Option<[u32; 4]>,
    blur_edge_mode: u8,
    passes: &'a iss_core::storage::SmallCow<iss_core::values::FilterPass, 4>,
    scale_factor: f32,
    parent_rounded_clip: Option<([f32; 4], [f32; 4])>,
) -> OrderedFilterPlan<'a> {
    use crate::backend::blur_math::BlurSchedule;
    use iss_core::values::{ColorFilterOp, FilterPass};

    let w = width.max(1);
    let h = height.max(1);
    let [rx, ry, rw_in, rh_in] = match src_region {
        Some([x, y, rw, rh]) => [x.min(w), y.min(h), rw.max(1), rh.max(1)],
        None => [0, 0, w, h],
    };
    let rw = rx.saturating_add(rw_in).min(w).saturating_sub(rx).max(1);
    let rh = ry.saturating_add(rh_in).min(h).saturating_sub(ry).max(1);

    let mut h64: u64 = 0xcbf2_9ce4_8422_2325;
    let mix_u8 = |acc: &mut u64, b: u8| {
        *acc ^= u64::from(b);
        *acc = acc.wrapping_mul(0x0000_0100_0000_01b3);
    };
    let mix_u32 = |acc: &mut u64, v: u32| {
        for b in v.to_le_bytes() {
            mix_u8(acc, b);
        }
    };
    mix_u8(&mut h64, u8::from(is_srgb));
    mix_u8(&mut h64, blur_edge_mode);
    mix_u32(&mut h64, scale_factor.to_bits());

    let mut offscreen_steps = 0usize;
    let mut sim_w = rw;
    let mut sim_h = rh;
    let mut sim_ds: f32 = 1.0;
    let mut sim_is_srgb = match src_rgba {
        GpuPixelSource::GpuTexture(tex) => tex.is_srgb(),
        GpuPixelSource::CpuRgba(_) => is_srgb,
    };

    if let Some((pbox, pradii)) = parent_rounded_clip {
        offscreen_steps += 1;
        mix_u8(&mut h64, 1);
        for v in pbox {
            mix_u32(&mut h64, v.to_bits());
        }
        for v in pradii {
            mix_u32(&mut h64, v.to_bits());
        }
        sim_is_srgb = false;
    } else {
        mix_u8(&mut h64, 0);
    }

    let pass_count = passes.len();
    let mut fused_terminal_ops: Option<&'a [ColorFilterOp]> = None;

    for (p_idx, pass) in passes.iter().enumerate() {
        let is_last = p_idx + 1 == pass_count;
        match pass {
            FilterPass::ColorSequence(ops) => {
                let all_ops = ops.as_slice();
                if is_last && all_ops.len() <= 8 {
                    if !all_ops.is_empty() {
                        fused_terminal_ops = Some(all_ops);
                    }
                    break;
                }
                let split_at = if is_last && !all_ops.is_empty() {
                    let rem = all_ops.len() % 8;
                    let tail_len = if rem == 0 { 8 } else { rem };
                    let head_len = all_ops.len() - tail_len;
                    fused_terminal_ops = Some(&all_ops[head_len..]);
                    head_len
                } else {
                    all_ops.len()
                };
                let chunk_steps = split_at.div_ceil(8);
                if chunk_steps > 0 {
                    offscreen_steps += chunk_steps;
                    mix_u8(&mut h64, 0xC1);
                    mix_u32(&mut h64, split_at as u32);
                    for op in &all_ops[..split_at] {
                        let (tag, val) = match *op {
                            ColorFilterOp::Brightness(v) => (1u8, v),
                            ColorFilterOp::Contrast(v) => (2, v),
                            ColorFilterOp::Grayscale(v) => (3, v),
                            ColorFilterOp::HueRotateDeg(v) => (4, v),
                            ColorFilterOp::Invert(v) => (5, v),
                            ColorFilterOp::Opacity(v) => (6, v),
                            ColorFilterOp::Saturate(v) => (7, v),
                            ColorFilterOp::Sepia(v) => (8, v),
                        };
                        mix_u8(&mut h64, tag);
                        mix_u32(&mut h64, val.to_bits());
                    }
                    sim_is_srgb = false;
                }
                if is_last {
                    break;
                }
            }
            FilterPass::Blur { sigma_px } => {
                let raw_sigma_phys = (*sigma_px * scale_factor.max(0.01)).max(0.0);
                let sigma_phys = raw_sigma_phys / sim_ds;
                if sigma_phys < 0.05 {
                    continue;
                }
                let sched = BlurSchedule::compute_region(sim_w, sim_h, sigma_phys);
                let mut rem_ds = sched.downscale;
                while rem_ds > 1 {
                    sim_w = sim_w.div_ceil(2).max(1);
                    sim_h = sim_h.div_ceil(2).max(1);
                    sim_ds *= 2.0;
                    rem_ds /= 2;
                }
                sim_is_srgb = false;
                offscreen_steps += 1;
                mix_u8(&mut h64, 0xB2);
                mix_u32(&mut h64, sigma_px.to_bits());
            }
            FilterPass::DropShadow(ds) => {
                let _ = sim_is_srgb;
                sim_w = rw;
                sim_h = rh;
                sim_ds = 1.0;
                sim_is_srgb = false;
                offscreen_steps += 1;
                mix_u8(&mut h64, 0xD3);
                mix_u32(&mut h64, ds.offset_x.to_bits());
                mix_u32(&mut h64, ds.offset_y.to_bits());
                mix_u32(&mut h64, ds.blur_sigma.to_bits());
                for c in [ds.color.r, ds.color.g, ds.color.b, ds.color.a] {
                    mix_u8(&mut h64, c);
                }
            }
        }
    }

    let cache_key = if offscreen_steps > 0 {
        src_rgba
            .cache_identity()
            .map(|src_id| (src_id, rx, ry, rw, rh, h64))
    } else {
        None
    };

    OrderedFilterPlan {
        w,
        h,
        rx,
        ry,
        rw,
        rh,
        offscreen_steps,
        fused_terminal_ops,
        cache_key,
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn enqueue_pending_ordered_filter_job(
    src_rgba: &GpuPixelSource,
    width: u32,
    height: u32,
    is_srgb: bool,
    src_region: Option<[u32; 4]>,
    blur_edge_mode: u8,
    passes: &iss_core::storage::SmallCow<iss_core::values::FilterPass, 4>,
    scale_factor: f32,
    parent_rounded_clip: Option<([f32; 4], [f32; 4])>,
    pin_key: Option<u64>,
) {
    let plan = compute_ordered_filter_plan(
        src_rgba,
        width,
        height,
        is_srgb,
        src_region,
        blur_edge_mode,
        passes,
        scale_factor,
        parent_rounded_clip,
    );
    let Some(key) = plan.cache_key else {
        return;
    };
    if let Some(ctx) = current_active_gpu_context() {
        let capture_depth = crate::frame_context::FrameContext::with(|fc| {
            fc.backend.wgpu.offscreen_capture_depth.get()
        });
        ctx.enqueue_pending_ordered_job(PendingOrderedFilterJob {
            capture_depth,
            key,
            src_rgba: src_rgba.clone(),
            width,
            height,
            is_srgb,
            src_region,
            blur_edge_mode,
            passes: passes.clone(),
            scale_factor,
            parent_rounded_clip,
            pin_key,
        });
    }
}

#[derive(Debug, Clone, Copy)]
struct PreparedDraw {
    uniform_slot: usize,
    texture: PreparedTex,
    kind: PreparedKind,
}

/// Shared ISS `wgpu` rendering pipeline stored once per `iced_wgpu::Engine` in `primitive::Storage`.
pub struct IssGpuPipeline {
    ctx: RegisteredGpuContext,
    device_epoch: u64,
    format: wgpu::TextureFormat,
    blit_straight_pipeline: wgpu::RenderPipeline,
    blit_premul_pipeline: wgpu::RenderPipeline,
    transform_warp_pipeline: wgpu::RenderPipeline,
    mask_composite_pipeline: wgpu::RenderPipeline,
    mix_blend_pipeline: wgpu::RenderPipeline,
    gaussian_blur_h_pipeline: wgpu::RenderPipeline,
    gaussian_blur_v_pipeline: wgpu::RenderPipeline,
    gaussian_blur_unorm_pipeline: wgpu::RenderPipeline,
    color_filter_pipeline: wgpu::RenderPipeline,
    color_filter_unorm_pipeline: wgpu::RenderPipeline,
    color_filter_unorm_over_pipeline: wgpu::RenderPipeline,
    gradient_pipeline: wgpu::RenderPipeline,
    params_layout: wgpu::BindGroupLayout,
    warp_params_layout: wgpu::BindGroupLayout,
    color_filter_params_layout: wgpu::BindGroupLayout,
    gradient_params_layout: wgpu::BindGroupLayout,
    texture_layout: wgpu::BindGroupLayout,
    dual_texture_layout: wgpu::BindGroupLayout,
    gradient_textures_layout: wgpu::BindGroupLayout,
    linear_sampler: wgpu::Sampler,
    nearest_sampler: wgpu::Sampler,
    _fallback_white_tex: wgpu::Texture,
    fallback_white_view: wgpu::TextureView,
    fallback_white_bg: wgpu::BindGroup,
    _fallback_stop_table_tex: wgpu::Texture,
    fallback_stop_table_view: wgpu::TextureView,
    fallback_gradient_bg: wgpu::BindGroup,
    pool: GpuTexturePool,
    uniform_pool: Vec<UniformSlot>,
    uniform_cursor: usize,
    warp_uniform_pool: Vec<LinearUniformSlot>,
    warp_uniform_cursor: usize,
    color_filter_uniform_pool: Vec<LinearUniformSlot>,
    color_filter_uniform_cursor: usize,
    gradient_uniform_pool: Vec<LinearUniformSlot>,
    gradient_uniform_cursor: usize,
    gradient_stop_cache: HashMap<u64, CachedGradientStopTex>,
    dual_bg_cache: HashMap<DualBgCacheKey, CachedDualBindGroup>,
    dual_bind_groups: Vec<wgpu::BindGroup>,
    direct_bind_groups: Vec<wgpu::BindGroup>,
    direct_views: Vec<wgpu::TextureView>,
    direct_view_ids: Vec<u64>,
    prepared: HashMap<u64, PreparedDraw>,
    blur_cache: HashMap<BlurCacheKey, CachedBlurOutput>,
    ordered_blur_cache: HashMap<OrderedBlurCacheKey, CachedBlurOutput>,
    blur_cache_bytes: usize,
    blur_free_pool: Vec<BlurTexSlot>,
    blur_free_bytes: usize,
    mask_cache: HashMap<MaskCacheKey, CachedMaskTex>,
    mask_cache_bytes: usize,
    frame_index: u64,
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
            self.warp_uniform_pool.push(LinearUniformSlot { buffer, bg_linear });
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
            self.color_filter_uniform_pool
                .push(LinearUniformSlot { buffer, bg_linear });
        }
        idx
    }

    fn acquire_gradient_uniform_slot(&mut self, device: &wgpu::Device) -> usize {
        let idx = self.gradient_uniform_cursor;
        self.gradient_uniform_cursor += 1;
        if idx >= self.gradient_uniform_pool.len() {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("iss::gpu gradient uniform buffer"),
                size: GradientUniforms::BYTE_SIZE as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bg_linear = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("iss::gpu gradient params bind group"),
                layout: &self.gradient_params_layout,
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
            self.gradient_uniform_pool
                .push(LinearUniformSlot { buffer, bg_linear });
        }
        idx
    }

    /// Acquires a 64px-bucketed `BlurTexSlot` from `blur_free_pool` (or recycles a stale
    /// `blur_cache` slot of matching bucket) before allocating a fresh GPU texture, enforcing
    /// the hard `MAX_BLUR_CACHE_BYTES` VRAM ceiling.
    fn acquire_blur_output_slot(
        &mut self,
        device: &wgpu::Device,
        out_w: u32,
        out_h: u32,
    ) -> BlurTexSlot {
        self.acquire_blur_output_slot_with_format(device, out_w, out_h, self.format)
    }

    /// Acquires a 64px-bucketed `BlurTexSlot` matching `format` from `blur_free_pool` (or recycles
    /// a stale `blur_cache` / `ordered_blur_cache` slot) before allocating a fresh GPU texture,
    /// enforcing the hard `MAX_BLUR_CACHE_BYTES` VRAM ceiling.
    fn acquire_blur_output_slot_with_format(
        &mut self,
        device: &wgpu::Device,
        out_w: u32,
        out_h: u32,
        format: wgpu::TextureFormat,
    ) -> BlurTexSlot {
        let bw = bucket_dim(out_w);
        let bh = bucket_dim(out_h);
        let cur_frame = self.frame_index;

        // 1. Reuse an already-freed bucketed texture slot (0 GPU allocations).
        if let Some(pos) = self
            .blur_free_pool
            .iter()
            .position(|s| s.bucket_w == bw && s.bucket_h == bh && s.format == format)
        {
            let mut slot = self.blur_free_pool.swap_remove(pos);
            self.blur_free_bytes = self.blur_free_bytes.saturating_sub(slot.byte_size);
            slot.last_used_frame = cur_frame;
            return slot;
        }

        let byte_size = (bw as usize)
            .saturating_mul(bh as usize)
            .saturating_mul(bytes_per_pixel(format));

        // 2. Enforce VRAM budget across `blur_cache + ordered_blur_cache + blur_free_pool`;
        //    if an evicted stale cache entry matches `(bw, bh, format)`, recycle it immediately.
        while self
            .blur_cache_bytes
            .saturating_add(self.blur_free_bytes)
            .saturating_add(byte_size)
            > MAX_BLUR_CACHE_BYTES
        {
            if let Some(stale_ord_key) = self
                .ordered_blur_cache
                .iter()
                .filter(|(_, v)| v.last_used_frame < cur_frame)
                .min_by_key(|(_, v)| v.last_used_frame)
                .map(|(k, _)| *k)
                && let Some(mut evicted) = self.ordered_blur_cache.remove(&stale_ord_key)
            {
                self.blur_cache_bytes = self
                    .blur_cache_bytes
                    .saturating_sub(evicted.slot.byte_size);
                if evicted.slot.bucket_w == bw
                    && evicted.slot.bucket_h == bh
                    && evicted.slot.format == format
                {
                    evicted.slot.last_used_frame = cur_frame;
                    return evicted.slot;
                }
                continue;
            }
            if let Some(stale_key) = self
                .blur_cache
                .iter()
                .filter(|(_, v)| v.last_used_frame < cur_frame)
                .min_by_key(|(_, v)| v.last_used_frame)
                .map(|(k, _)| *k)
                && let Some(mut evicted) = self.blur_cache.remove(&stale_key)
            {
                self.blur_cache_bytes = self
                    .blur_cache_bytes
                    .saturating_sub(evicted.slot.byte_size);
                if evicted.slot.bucket_w == bw
                    && evicted.slot.bucket_h == bh
                    && evicted.slot.format == format
                {
                    evicted.slot.last_used_frame = cur_frame;
                    return evicted.slot;
                }
                continue;
            }
            if let Some(pos) = self
                .blur_free_pool
                .iter()
                .enumerate()
                .min_by_key(|(_, s)| s.last_used_frame)
                .map(|(i, _)| i)
            {
                let dropped = self.blur_free_pool.swap_remove(pos);
                self.blur_free_bytes = self.blur_free_bytes.saturating_sub(dropped.byte_size);
                continue;
            }
            break;
        }

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("iss::gpu pooled blur_cache output"),
            size: wgpu::Extent3d {
                width: bw,
                height: bh,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let view_id = next_view_id();
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("iss::gpu pooled blur_cache bind group"),
            layout: &self.texture_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            }],
        });
        BlurTexSlot {
            _tex: texture,
            view,
            view_id,
            bind_group,
            format,
            bucket_w: bw,
            bucket_h: bh,
            byte_size,
            last_used_frame: cur_frame,
        }
    }

    /// Inserts a rendered blur output into `blur_cache`, recycling evicted slots into
    /// `blur_free_pool` while respecting entry and VRAM byte ceilings.
    fn insert_blur_cache(
        &mut self,
        key: BlurCacheKey,
        slot: BlurTexSlot,
        w: u32,
        h: u32,
    ) {
        let cur_frame = self.frame_index;
        if let Some(prev) = self.blur_cache.remove(&key) {
            self.blur_cache_bytes = self.blur_cache_bytes.saturating_sub(prev.slot.byte_size);
            if prev.last_used_frame < cur_frame {
                let mut recycled = prev.slot;
                recycled.last_used_frame = cur_frame;
                self.blur_free_bytes = self.blur_free_bytes.saturating_add(recycled.byte_size);
                self.blur_free_pool.push(recycled);
            }
        }
        while self.blur_cache.len() >= MAX_BLUR_CACHE_ENTRIES
            || self
                .blur_cache_bytes
                .saturating_add(slot.byte_size)
                > MAX_BLUR_CACHE_BYTES
        {
            let oldest_k = self
                .blur_cache
                .iter()
                .min_by_key(|(_, v)| (v.last_used_frame == cur_frame, v.last_used_frame))
                .map(|(k, _)| *k);
            let Some(k) = oldest_k else {
                break;
            };
            if let Some(evicted) = self.blur_cache.remove(&k) {
                self.blur_cache_bytes = self
                    .blur_cache_bytes
                    .saturating_sub(evicted.slot.byte_size);
                if evicted.last_used_frame < cur_frame
                    && self
                        .blur_cache_bytes
                        .saturating_add(self.blur_free_bytes)
                        .saturating_add(evicted.slot.byte_size)
                        <= MAX_BLUR_CACHE_BYTES
                {
                    let mut recycled = evicted.slot;
                    recycled.last_used_frame = cur_frame;
                    self.blur_free_bytes =
                        self.blur_free_bytes.saturating_add(recycled.byte_size);
                    self.blur_free_pool.push(recycled);
                }
            }
        }
        self.blur_cache_bytes = self.blur_cache_bytes.saturating_add(slot.byte_size);
        self.blur_cache.insert(
            key,
            CachedBlurOutput {
                slot,
                w,
                h,
                last_used_frame: cur_frame,
                just_created: false,
            },
        );
    }

    fn insert_ordered_blur_cache(
        &mut self,
        key: OrderedBlurCacheKey,
        slot: BlurTexSlot,
        w: u32,
        h: u32,
        just_created: bool,
    ) {
        let cur_frame = self.frame_index;
        if let Some(prev) = self.ordered_blur_cache.remove(&key) {
            self.blur_cache_bytes = self.blur_cache_bytes.saturating_sub(prev.slot.byte_size);
            if prev.last_used_frame < cur_frame {
                let mut recycled = prev.slot;
                recycled.last_used_frame = cur_frame;
                self.blur_free_bytes = self.blur_free_bytes.saturating_add(recycled.byte_size);
                self.blur_free_pool.push(recycled);
            }
        }
        while self.ordered_blur_cache.len().saturating_add(self.blur_cache.len())
            >= MAX_BLUR_CACHE_ENTRIES
            || self.blur_cache_bytes.saturating_add(slot.byte_size) > MAX_BLUR_CACHE_BYTES
        {
            let oldest_ord = self
                .ordered_blur_cache
                .iter()
                .min_by_key(|(_, v)| (v.last_used_frame == cur_frame, v.last_used_frame))
                .map(|(k, _)| *k);
            if let Some(k) = oldest_ord {
                if let Some(evicted) = self.ordered_blur_cache.remove(&k) {
                    self.blur_cache_bytes = self
                        .blur_cache_bytes
                        .saturating_sub(evicted.slot.byte_size);
                    if evicted.last_used_frame < cur_frame
                        && self
                            .blur_cache_bytes
                            .saturating_add(self.blur_free_bytes)
                            .saturating_add(evicted.slot.byte_size)
                            <= MAX_BLUR_CACHE_BYTES
                    {
                        let mut recycled = evicted.slot;
                        recycled.last_used_frame = cur_frame;
                        self.blur_free_bytes =
                            self.blur_free_bytes.saturating_add(recycled.byte_size);
                        self.blur_free_pool.push(recycled);
                    }
                }
                continue;
            }
            let oldest_blur = self
                .blur_cache
                .iter()
                .min_by_key(|(_, v)| (v.last_used_frame == cur_frame, v.last_used_frame))
                .map(|(k, _)| *k);
            let Some(k) = oldest_blur else {
                break;
            };
            if let Some(evicted) = self.blur_cache.remove(&k) {
                self.blur_cache_bytes = self
                    .blur_cache_bytes
                    .saturating_sub(evicted.slot.byte_size);
            }
        }
        self.blur_cache_bytes = self.blur_cache_bytes.saturating_add(slot.byte_size);
        self.ordered_blur_cache.insert(
            key,
            CachedBlurOutput {
                slot,
                w,
                h,
                last_used_frame: cur_frame,
                just_created,
            },
        );
    }

    /// Resolves an `R8Unorm` CSS mask texture via bounded ABA-safe GPU cache (0 `write_texture`
    /// uploads on warm frames for static `mask-*` nodes), pushing a cloned view into
    /// `self.direct_views` and returning `(view_idx, bucket_w, bucket_h)`.
    fn resolve_mask_r8(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mask_r8: &Arc<[u8]>,
        w: u32,
        h: u32,
    ) -> Option<(usize, u32, u32)> {
        let mask_len = (w as usize).saturating_mul(h as usize);
        if mask_r8.len() < mask_len {
            return None;
        }
        let ptr_key = Arc::as_ptr(mask_r8) as *const u8 as usize;
        let cache_key: MaskCacheKey = (ptr_key, w, h);
        let cur_frame = self.frame_index;

        if let Some(entry) = self
            .mask_cache
            .get_mut(&cache_key)
            .filter(|e| Arc::ptr_eq(&e._keep_alive, mask_r8))
        {
            entry.last_used_frame = cur_frame;
            let view_idx = self.direct_views.len();
            self.direct_views.push(entry.view.clone());
            self.direct_view_ids.push(entry.view_id);
            return Some((view_idx, entry.bucket_w, entry.bucket_h));
        }

        let bw = bucket_dim(w);
        let bh = bucket_dim(h);
        let byte_size = (bw as usize).saturating_mul(bh as usize);

        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("iss::gpu cached R8Unorm mask texture"),
            size: wgpu::Extent3d {
                width: bw,
                height: bh,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        super::subtree::record_gpu_upload(mask_len);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &tex,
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
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        let view_id = next_view_id();
        let view_idx = self.direct_views.len();
        self.direct_views.push(view.clone());
        self.direct_view_ids.push(view_id);

        if byte_size <= MAX_MASK_CACHE_BYTES {
            if let Some(old) = self.mask_cache.remove(&cache_key) {
                self.mask_cache_bytes = self.mask_cache_bytes.saturating_sub(old.byte_size);
            }
            while self.mask_cache.len() >= MAX_MASK_CACHE_ENTRIES
                || self.mask_cache_bytes.saturating_add(byte_size) > MAX_MASK_CACHE_BYTES
            {
                let oldest_k = self
                    .mask_cache
                    .iter()
                    .min_by_key(|(_, v)| (v.last_used_frame == cur_frame, v.last_used_frame))
                    .map(|(k, _)| *k);
                let Some(k) = oldest_k else {
                    break;
                };
                if let Some(evicted) = self.mask_cache.remove(&k) {
                    self.mask_cache_bytes =
                        self.mask_cache_bytes.saturating_sub(evicted.byte_size);
                }
            }
            self.mask_cache_bytes = self.mask_cache_bytes.saturating_add(byte_size);
            self.mask_cache.insert(
                cache_key,
                CachedMaskTex {
                    _keep_alive: Arc::clone(mask_r8),
                    _tex: tex,
                    view,
                    view_id,
                    bucket_w: bw,
                    bucket_h: bh,
                    byte_size,
                    last_used_frame: cur_frame,
                },
            );
        }

        Some((view_idx, bw, bh))
    }

    /// Drains all queued `FilterChain` and `GaussianBlur` jobs on the main context and runs
    /// every uncached job inside ONE shared `CommandEncoder` + ONE `queue.submit()`, reusing
    /// a single `mid_h` pooled texture per `(bucket_w, bucket_h)` bucket across sequential passes.
    fn drain_and_run_pending_blur_jobs(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) {
        let pending_jobs: Vec<PendingBlurJob> = self
            .ctx
            .main_ctx()
            .map(|c| c.drain_pending_blur_jobs())
            .unwrap_or_default();
        if pending_jobs.is_empty() {
            return;
        }
        let mut batch_encoder: Option<wgpu::CommandEncoder> = None;
        let mut mid_by_bucket: Vec<((u32, u32), PooledTextureHandle)> = Vec::new();
        let mut ds_by_stage_bucket: Vec<((u8, u32, u32), PooledTextureHandle)> = Vec::new();
        for job in pending_jobs {
            if self.blur_cache.contains_key(&job.key) {
                continue;
            }
            if !job.src_rgba.matches_device_epoch(self.device_epoch) {
                continue;
            }
            let Some(job_src) = self.resolve_pixel_source(
                device,
                queue,
                &job.src_rgba,
                job.width,
                job.height,
                job.is_srgb,
                None,
            ) else {
                continue;
            };
            let (jbw, jbh) = job_src.bucket_dims();
            let (stride_x, sigma_x, radius_x) = blur_axis_params(job.blur_sigma, job.rw, job.out_w);
            let (stride_y, sigma_y, radius_y) = blur_axis_params(job.blur_sigma, job.rh, job.out_h);

            let mid_bucket = (bucket_dim(job.out_w), bucket_dim(job.out_h));
            let mid_h = if let Some(&(_, existing)) =
                mid_by_bucket.iter().find(|&&(b, _)| b == mid_bucket)
            {
                existing
            } else {
                let h = self.pool.acquire(
                    device,
                    &self.texture_layout,
                    job.out_w,
                    job.out_h,
                    self.format,
                );
                mid_by_bucket.push((mid_bucket, h));
                h
            };

            let src_uv_rect = [
                (job.rx as f32) / (jbw as f32),
                (job.ry as f32) / (jbh as f32),
                (job.rx.saturating_add(job.rw) as f32) / (jbw as f32),
                (job.ry.saturating_add(job.rh) as f32) / (jbh as f32),
            ];
            // Cascaded 2x2 box downsampling for ds in {2, 4, 8} so every source texel
            // contributes to the prefilter even at ds >= 4 (zero thin-glyph dropout).
            let mut ds_steps: Vec<(PooledTextureHandle, usize, u32, u32)> = Vec::new();
            if job.ds > 1 {
                let mut rem_ds = job.ds;
                let mut stage_idx: u8 = 0;
                let mut step_w = job.rw;
                let mut step_h = job.rh;
                let mut step_uv = src_uv_rect;
                while rem_ds > 1 {
                    let next_w = if rem_ds == 2 {
                        job.out_w
                    } else {
                        step_w.div_ceil(2).max(1)
                    };
                    let next_h = if rem_ds == 2 {
                        job.out_h
                    } else {
                        step_h.div_ceil(2).max(1)
                    };
                    let stage_key = (stage_idx, bucket_dim(next_w), bucket_dim(next_h));
                    let ds_h = if let Some(&(_, existing)) =
                        ds_by_stage_bucket.iter().find(|&&(k, _)| k == stage_key)
                    {
                        existing
                    } else {
                        let h = self.pool.acquire(
                            device,
                            &self.texture_layout,
                            next_w,
                            next_h,
                            self.format,
                        );
                        ds_by_stage_bucket.push((stage_key, h));
                        h
                    };
                    let u_ds = GaussianBlurUniforms::box_downsample(step_uv, next_w, next_h);
                    let slot_ds = self.acquire_uniform_slot(device);
                    queue.write_buffer(&self.uniform_pool[slot_ds].buffer, 0, &u_ds.to_bytes());
                    ds_steps.push((ds_h, slot_ds, next_w, next_h));
                    step_w = next_w;
                    step_h = next_h;
                    step_uv = [
                        0.0,
                        0.0,
                        (next_w as f32) / (ds_h.bucket_w as f32),
                        (next_h as f32) / (ds_h.bucket_h as f32),
                    ];
                    rem_ds /= 2;
                    stage_idx = stage_idx.saturating_add(1);
                }
            }

            let out_slot = self.acquire_blur_output_slot(device, job.out_w, job.out_h);
            let (h_uv_rect, h_step_u) = if let Some(&(ds_h, _, _, _)) = ds_steps.last() {
                (
                    [
                        0.0,
                        0.0,
                        (job.out_w as f32) / (ds_h.bucket_w as f32),
                        (job.out_h as f32) / (ds_h.bucket_h as f32),
                    ],
                    stride_x / (ds_h.bucket_w as f32),
                )
            } else {
                (src_uv_rect, stride_x / (jbw as f32))
            };
            let u_h = GaussianBlurUniforms {
                uv_rect: h_uv_rect,
                step_uv: [h_step_u, 0.0],
                sigma: sigma_x,
                radius_px: radius_x,
                tint_color: [1.0, 1.0, 1.0, 1.0],
                tint_mode: false,
                edge_mode: job.blur_edge_mode,
            };
            let slot_h = self.acquire_uniform_slot(device);
            queue.write_buffer(&self.uniform_pool[slot_h].buffer, 0, &u_h.to_bytes());
            let u_v = GaussianBlurUniforms {
                uv_rect: [
                    0.0,
                    0.0,
                    (job.out_w as f32) / (mid_h.bucket_w as f32),
                    (job.out_h as f32) / (mid_h.bucket_h as f32),
                ],
                step_uv: [0.0, stride_y / (mid_h.bucket_h as f32)],
                sigma: sigma_y,
                radius_px: radius_y,
                tint_color: [1.0, 1.0, 1.0, 1.0],
                tint_mode: false,
                edge_mode: job.blur_edge_mode,
            };
            let slot_v = self.acquire_uniform_slot(device);
            queue.write_buffer(&self.uniform_pool[slot_v].buffer, 0, &u_v.to_bytes());

            let ds_resolved: Option<Vec<(_, _, u32, u32)>> = ds_steps
                .iter()
                .map(|&(ds_h, slot_ds, sw, sh)| {
                    Some((self.pool.get(ds_h)?, self.uniform_pool.get(slot_ds)?, sw, sh))
                })
                .collect();
            let encoded = if let (
                Some(src_bg),
                Some(mid_tex),
                Some(u_slot_h),
                Some(u_slot_v),
                Some(ds_list),
            ) = (
                self.resolved_bind_group(job_src),
                self.pool.get(mid_h),
                self.uniform_pool.get(slot_h),
                self.uniform_pool.get(slot_v),
                ds_resolved,
            ) {
                let enc = batch_encoder.get_or_insert_with(|| {
                    device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("iss::gpu batched blur encoder"),
                    })
                });
                let mut h_src_bg = src_bg;
                for (ds_tex, u_slot_ds, sw, sh) in ds_list {
                    {
                        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("iss::gpu batched blur box-downsample pass"),
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                view: &ds_tex.view,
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
                        pass.set_viewport(0.0, 0.0, sw as f32, sh as f32, 0.0, 1.0);
                        pass.set_scissor_rect(0, 0, sw, sh);
                        pass.set_pipeline(&self.gaussian_blur_h_pipeline);
                        pass.set_bind_group(0, &u_slot_ds.bg_linear, &[]);
                        pass.set_bind_group(1, h_src_bg, &[]);
                        pass.draw(0..6, 0..1);
                    }
                    h_src_bg = &ds_tex.bind_group;
                }
                {
                        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("iss::gpu batched blur H pass"),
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
                        pass.set_viewport(0.0, 0.0, job.out_w as f32, job.out_h as f32, 0.0, 1.0);
                        pass.set_scissor_rect(0, 0, job.out_w, job.out_h);
                        pass.set_pipeline(&self.gaussian_blur_h_pipeline);
                        pass.set_bind_group(0, &u_slot_h.bg_linear, &[]);
                        pass.set_bind_group(1, h_src_bg, &[]);
                        pass.draw(0..6, 0..1);
                    }
                    {
                        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("iss::gpu batched blur V pass"),
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                view: &out_slot.view,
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
                        pass.set_viewport(0.0, 0.0, job.out_w as f32, job.out_h as f32, 0.0, 1.0);
                        pass.set_scissor_rect(0, 0, job.out_w, job.out_h);
                        pass.set_pipeline(&self.gaussian_blur_h_pipeline);
                        pass.set_bind_group(0, &u_slot_v.bg_linear, &[]);
                        pass.set_bind_group(1, &mid_tex.bind_group, &[]);
                        pass.draw(0..6, 0..1);
                    }
                    true
            } else {
                false
            };
            if encoded {
                self.insert_blur_cache(job.key, out_slot, job.out_w, job.out_h);
            } else {
                self.blur_free_bytes = self.blur_free_bytes.saturating_add(out_slot.byte_size);
                self.blur_free_pool.push(out_slot);
            }
        }
        if let Some(enc) = batch_encoder {
            queue.submit([enc.finish()]);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn resolve_pixel_source(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        source: &GpuPixelSource,
        w: u32,
        h: u32,
        use_srgb: bool,
        pin_key: Option<u64>,
    ) -> Option<ResolvedSource> {
        if w > super::pool::MAX_TEXTURE_DIM || h > super::pool::MAX_TEXTURE_DIM {
            return None;
        }
        match source {
            GpuPixelSource::GpuTexture(tex) => {
                if self.device_epoch != 0 && tex.device_epoch == self.device_epoch {
                    let bg_idx = self.direct_bind_groups.len();
                    self.direct_bind_groups.push(tex.slot.bind_group.clone());
                    let view_idx = self.direct_views.len();
                    self.direct_views.push(tex.slot.view.clone());
                    self.direct_view_ids.push(tex.slot.view_id);
                    return Some(ResolvedSource::Direct {
                        bg_idx,
                        view_idx,
                        bucket_w: tex.bucket_w(),
                        bucket_h: tex.bucket_h(),
                        is_srgb: tex.is_srgb(),
                    });
                }
                // Cross-device emergency fallback (unit test switched devices on Frame 0).
                let fallback_bytes = readback_gpu_texture_rgba(tex);
                let expected_len = (w as usize).saturating_mul(h as usize).saturating_mul(4);
                if fallback_bytes.len() < expected_len {
                    return None;
                }
                let tex_format = if tex.is_srgb() {
                    wgpu::TextureFormat::Rgba8UnormSrgb
                } else {
                    wgpu::TextureFormat::Rgba8Unorm
                };
                let handle = self.pool.acquire_pinned(
                    device,
                    &self.texture_layout,
                    w,
                    h,
                    tex_format,
                    pin_key,
                );
                if let Some(ptex) = self.pool.get(handle) {
                    super::subtree::record_gpu_upload(expected_len);
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &ptex.texture,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        &fallback_bytes[..expected_len],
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
                Some(ResolvedSource::Pooled {
                    handle,
                    is_srgb: tex.is_srgb(),
                })
            }
            GpuPixelSource::CpuRgba(rgba) => {
                let expected_len = (w as usize).saturating_mul(h as usize).saturating_mul(4);
                if rgba.len() < expected_len {
                    return None;
                }
                let tex_format = if use_srgb {
                    wgpu::TextureFormat::Rgba8UnormSrgb
                } else {
                    wgpu::TextureFormat::Rgba8Unorm
                };
                let handle = self.pool.acquire_pinned(
                    device,
                    &self.texture_layout,
                    w,
                    h,
                    tex_format,
                    pin_key,
                );
                if let Some(ptex) = self.pool.get(handle) {
                    super::subtree::record_gpu_upload(expected_len);
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &ptex.texture,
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
                Some(ResolvedSource::Pooled {
                    handle,
                    is_srgb: use_srgb,
                })
            }
        }
    }

    #[inline]
    fn resolved_view(&self, src: ResolvedSource) -> Option<&wgpu::TextureView> {
        match src {
            ResolvedSource::Direct { view_idx, .. } => self.direct_views.get(view_idx),
            ResolvedSource::Pooled { handle, .. } => self.pool.get(handle).map(|t| &t.view),
        }
    }

    #[inline]
    fn resolved_view_id(&self, src: ResolvedSource) -> u64 {
        match src {
            ResolvedSource::Direct { view_idx, .. } => {
                self.direct_view_ids.get(view_idx).copied().unwrap_or(0)
            }
            ResolvedSource::Pooled { handle, .. } => {
                self.pool.get(handle).map_or(0, |t| t.view_id)
            }
        }
    }

    #[inline]
    fn lookup_cached_dual_bg(&mut self, key: DualBgCacheKey) -> Option<usize> {
        if key.1 == 0 || key.2 == 0 {
            return None;
        }
        let cur_frame = self.frame_index;
        let bg = self.dual_bg_cache.get_mut(&key).map(|entry| {
            entry.last_used_frame = cur_frame;
            entry.bg.clone()
        })?;
        let idx = self.dual_bind_groups.len();
        self.dual_bind_groups.push(bg);
        Some(idx)
    }

    #[inline]
    fn push_and_cache_dual_bg(&mut self, key: DualBgCacheKey, bg: wgpu::BindGroup) -> usize {
        if key.1 != 0 && key.2 != 0 {
            let cur_frame = self.frame_index;
            if self.dual_bg_cache.len() >= MAX_DUAL_BG_CACHE_ENTRIES
                && !self.dual_bg_cache.contains_key(&key)
                && let Some(oldest_k) = self
                    .dual_bg_cache
                    .iter()
                    .min_by_key(|(_, v)| (v.last_used_frame == cur_frame, v.last_used_frame))
                    .map(|(k, _)| *k)
                {
                    self.dual_bg_cache.remove(&oldest_k);
                }
            self.dual_bg_cache.insert(
                key,
                CachedDualBindGroup {
                    bg: bg.clone(),
                    last_used_frame: cur_frame,
                },
            );
        }
        let idx = self.dual_bind_groups.len();
        self.dual_bind_groups.push(bg);
        idx
    }

    /// Resolves a >16-stop `Rgba32Float` gradient stop table via bounded cross-frame GPU cache,
    /// returning `(direct_view_idx, view_id)` with zero texture alloc or upload on warm frames.
    fn resolve_gradient_stop_table(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        interp: iss_core::GradientInterp,
        stops: &[iss_core::values::ResolvedGradientStop],
    ) -> (usize, u64) {
        let stop_count = stops.len().min(1024) as u32;
        let interp_code = crate::backgrounds::gpu_interp_code(interp);
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        crate::effects::fnv1a_u64(&mut h, &interp_code.to_le_bytes());
        crate::effects::fnv1a_u64(&mut h, &stop_count.to_le_bytes());
        for st in stops.iter().take(stop_count as usize) {
            crate::effects::fnv1a_u64(
                &mut h,
                &[st.color.r, st.color.g, st.color.b, st.color.a],
            );
            crate::effects::fnv1a_u64(&mut h, &st.t.to_bits().to_le_bytes());
            crate::effects::fnv1a_u64(&mut h, &st.hint_ratio.to_bits().to_le_bytes());
        }

        let cur_frame = self.frame_index;
        if let Some(entry) = self.gradient_stop_cache.get_mut(&h) {
            entry.last_used_frame = cur_frame;
            let vidx = self.direct_views.len();
            self.direct_views.push(entry.view.clone());
            self.direct_view_ids.push(entry.view_id);
            return (vidx, entry.view_id);
        }

        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("iss::gpu cached gradient stop table rgba32float"),
            size: wgpu::Extent3d {
                width: stop_count,
                height: 2,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let row_bytes = (stop_count as usize) * 16;
        let mut table_bytes = vec![0u8; row_bytes * 2];
        for (i, st) in stops.iter().take(stop_count as usize).enumerate() {
            let c = crate::backgrounds::prepare_gpu_stop_color(st.color, interp);
            let base0 = i * 16;
            for (k, v) in c.into_iter().enumerate() {
                table_bytes[base0 + k * 4..base0 + k * 4 + 4].copy_from_slice(&v.to_le_bytes());
            }
            let base1 = row_bytes + i * 16;
            for (k, v) in [st.t, st.hint_ratio, 0.0, 0.0].into_iter().enumerate() {
                table_bytes[base1 + k * 4..base1 + k * 4 + 4].copy_from_slice(&v.to_le_bytes());
            }
        }
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &table_bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row_bytes as u32),
                rows_per_image: Some(2),
            },
            wgpu::Extent3d {
                width: stop_count,
                height: 2,
                depth_or_array_layers: 1,
            },
        );
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        let view_id = next_view_id();
        let vidx = self.direct_views.len();
        self.direct_views.push(view.clone());
        self.direct_view_ids.push(view_id);

        if self.gradient_stop_cache.len() >= MAX_GRADIENT_STOP_CACHE_ENTRIES
            && let Some(oldest_k) = self
                .gradient_stop_cache
                .iter()
                .min_by_key(|(_, v)| (v.last_used_frame == cur_frame, v.last_used_frame))
                .map(|(k, _)| *k)
            {
                self.gradient_stop_cache.remove(&oldest_k);
            }
        self.gradient_stop_cache.insert(
            h,
            CachedGradientStopTex {
                _tex: tex,
                view,
                view_id,
                last_used_frame: cur_frame,
            },
        );
        (vidx, view_id)
    }

    #[inline]
    fn resolve_or_cache_white_dual_bg(
        &mut self,
        device: &wgpu::Device,
        src: ResolvedSource,
        label: &'static str,
    ) -> Option<usize> {
        let bg_key = (0u8, self.resolved_view_id(src), FALLBACK_WHITE_VIEW_ID);
        if let Some(hit) = self.lookup_cached_dual_bg(bg_key) {
            return Some(hit);
        }
        let src_view = self.resolved_view(src)?;
        let dual_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &self.dual_texture_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(src_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&self.fallback_white_view),
                },
            ],
        });
        Some(self.push_and_cache_dual_bg(bg_key, dual_bg))
    }

    #[allow(clippy::too_many_arguments)]
    fn encode_ordered_filter_offscreen_stages(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder_opt: &mut Option<wgpu::CommandEncoder>,
        src_rgba: &GpuPixelSource,
        w: u32,
        h: u32,
        is_srgb: bool,
        rx: u32,
        ry: u32,
        rw: u32,
        rh: u32,
        blur_edge_mode: u8,
        passes: &iss_core::storage::SmallCow<iss_core::values::FilterPass, 4>,
        scale_factor: f32,
        parent_rounded_clip: Option<([f32; 4], [f32; 4])>,
        pin_key: Option<u64>,
        offscreen_steps: usize,
        cache_out_key: Option<(OrderedBlurCacheKey, bool)>,
    ) -> Option<(ResolvedSource, [f32; 4], u32, u32, bool)> {
        use crate::backend::blur_math::BlurSchedule;
        use iss_core::values::FilterPass;

        #[allow(clippy::large_enum_variant)]
        enum StageTarget {
            Pooled(PooledTextureHandle),
            Cached(OrderedBlurCacheKey, bool, BlurTexSlot),
        }

        let init_src = self.resolve_pixel_source(device, queue, src_rgba, w, h, is_srgb, pin_key)?;
        let (init_bw, init_bh) = init_src.bucket_dims();
        let mut cur_src = init_src;
        let mut cur_w = rw;
        let mut cur_h = rh;
        let mut cur_downscale: f32 = 1.0;
        let mut cur_uv = [
            (rx as f32) / (init_bw as f32),
            (ry as f32) / (init_bh as f32),
            (rx.saturating_add(rw) as f32) / (init_bw as f32),
            (ry.saturating_add(rh) as f32) / (init_bh as f32),
        ];
        let mut cur_is_srgb = init_src.is_srgb();

        if offscreen_steps == 0 {
            return Some((cur_src, cur_uv, cur_w, cur_h, cur_is_srgb));
        }

        let final_step = offscreen_steps - 1;
        let mut step_idx = 0usize;

        let acquire_stage_target =
            |pl: &mut Self, step: usize, tw: u32, th: u32| -> StageTarget {
                if step == final_step
                    && let Some((ck, pre_batched)) = cache_out_key
                {
                    StageTarget::Cached(
                        ck,
                        pre_batched,
                        pl.acquire_blur_output_slot_with_format(
                            device,
                            tw,
                            th,
                            wgpu::TextureFormat::Rgba8Unorm,
                        ),
                    )
                } else {
                    StageTarget::Pooled(pl.pool.acquire(
                        device,
                        &pl.texture_layout,
                        tw,
                        th,
                        wgpu::TextureFormat::Rgba8Unorm,
                    ))
                }
            };

        let finish_stage_target =
            |pl: &mut Self, target: StageTarget, tw: u32, th: u32| -> (ResolvedSource, [f32; 4]) {
                match target {
                    StageTarget::Pooled(handle) => (
                        ResolvedSource::Pooled {
                            handle,
                            is_srgb: false,
                        },
                        [
                            0.0,
                            0.0,
                            (tw as f32) / (handle.bucket_w as f32),
                            (th as f32) / (handle.bucket_h as f32),
                        ],
                    ),
                    StageTarget::Cached(ck, pre_batched, slot) => {
                        let bw = slot.bucket_w;
                        let bh = slot.bucket_h;
                        let bg_idx = pl.direct_bind_groups.len();
                        pl.direct_bind_groups.push(slot.bind_group.clone());
                        let view_idx = pl.direct_views.len();
                        pl.direct_views.push(slot.view.clone());
                        pl.direct_view_ids.push(slot.view_id);
                        pl.insert_ordered_blur_cache(ck, slot, tw, th, pre_batched);
                        (
                            ResolvedSource::Direct {
                                bg_idx,
                                view_idx,
                                bucket_w: bw,
                                bucket_h: bh,
                                is_srgb: false,
                            },
                            [0.0, 0.0, (tw as f32) / (bw as f32), (th as f32) / (bh as f32)],
                        )
                    }
                }
            };

        let make_encoder_desc = || wgpu::CommandEncoderDescriptor {
            label: Some("iss::gpu batched ordered filter chain encoder"),
        };

        if let Some((parent_box_phys, parent_radii_phys)) = parent_rounded_clip {
            let target = acquire_stage_target(self, step_idx, cur_w, cur_h);
            step_idx += 1;
            let u_bytes = ColorFilterUniforms::pack_parent_rounded_clip_bytes(
                parent_box_phys,
                parent_radii_phys,
                cur_uv,
                [cur_w as f32, cur_h as f32],
                cur_is_srgb,
            );
            let u_slot = self.acquire_color_filter_uniform_slot(device);
            queue.write_buffer(&self.color_filter_uniform_pool[u_slot].buffer, 0, &u_bytes);
            if let Some(bg_idx) =
                self.resolve_or_cache_white_dual_bg(device, cur_src, "iss::gpu parent preclip bg")
            {
                let dst_view_opt = match &target {
                    StageTarget::Pooled(h) => self.pool.get(*h).map(|t| &t.view),
                    StageTarget::Cached(_, _, slot) => Some(&slot.view),
                };
                if let (Some(dst_view), Some(u_bind), Some(dual_bg)) = (
                    dst_view_opt,
                    self.color_filter_uniform_pool.get(u_slot),
                    self.dual_bind_groups.get(bg_idx),
                ) {
                    let enc = encoder_opt
                        .get_or_insert_with(|| device.create_command_encoder(&make_encoder_desc()));
                    let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("iss::gpu parent rounded preclip pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: dst_view,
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
                    rp.set_viewport(0.0, 0.0, cur_w as f32, cur_h as f32, 0.0, 1.0);
                    rp.set_scissor_rect(0, 0, cur_w, cur_h);
                    rp.set_pipeline(&self.color_filter_unorm_pipeline);
                    rp.set_bind_group(0, &u_bind.bg_linear, &[]);
                    rp.set_bind_group(1, dual_bg, &[]);
                    rp.draw(0..6, 0..1);
                }
            }
            let (ns, nuv) = finish_stage_target(self, target, cur_w, cur_h);
            cur_src = ns;
            cur_uv = nuv;
            cur_is_srgb = false;
        }

        let pass_count = passes.len();
        for (p_idx, pass) in passes.iter().enumerate() {
            let is_last = p_idx + 1 == pass_count;
            match pass {
                FilterPass::ColorSequence(ops) => {
                    let all_ops = ops.as_slice();
                    if is_last && all_ops.len() <= 8 {
                        break;
                    }
                    let split_at = if is_last && !all_ops.is_empty() {
                        let rem = all_ops.len() % 8;
                        let tail_len = if rem == 0 { 8 } else { rem };
                        all_ops.len() - tail_len
                    } else {
                        all_ops.len()
                    };
                    for chunk in all_ops[..split_at].chunks(8) {
                        let target = acquire_stage_target(self, step_idx, cur_w, cur_h);
                        step_idx += 1;
                        let u_bytes = ColorFilterUniforms::pack_ordered_bytes(
                            chunk,
                            cur_uv,
                            [0.0; 4],
                            [cur_w as f32, cur_h as f32],
                            1.0,
                            cur_is_srgb,
                            false,
                            false,
                            [1.0, 1.0],
                            0,
                        );
                        let u_slot = self.acquire_color_filter_uniform_slot(device);
                        queue.write_buffer(
                            &self.color_filter_uniform_pool[u_slot].buffer,
                            0,
                            &u_bytes,
                        );
                        if let Some(bg_idx) = self.resolve_or_cache_white_dual_bg(
                            device,
                            cur_src,
                            "iss::gpu ordered color stage dual bg",
                        ) {
                            let dst_view_opt = match &target {
                                StageTarget::Pooled(h) => self.pool.get(*h).map(|t| &t.view),
                                StageTarget::Cached(_, _, slot) => Some(&slot.view),
                            };
                            if let (Some(dst_view), Some(u_bind), Some(dual_bg)) = (
                                dst_view_opt,
                                self.color_filter_uniform_pool.get(u_slot),
                                self.dual_bind_groups.get(bg_idx),
                            ) {
                                let enc = encoder_opt.get_or_insert_with(|| {
                                    device.create_command_encoder(&make_encoder_desc())
                                });
                                let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                                    label: Some("iss::gpu ordered color stage pass"),
                                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                        view: dst_view,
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
                                rp.set_viewport(0.0, 0.0, cur_w as f32, cur_h as f32, 0.0, 1.0);
                                rp.set_scissor_rect(0, 0, cur_w, cur_h);
                                rp.set_pipeline(&self.color_filter_unorm_pipeline);
                                rp.set_bind_group(0, &u_bind.bg_linear, &[]);
                                rp.set_bind_group(1, dual_bg, &[]);
                                rp.draw(0..6, 0..1);
                            }
                        }
                        let (ns, nuv) = finish_stage_target(self, target, cur_w, cur_h);
                        cur_src = ns;
                        cur_uv = nuv;
                        cur_is_srgb = false;
                    }
                    if is_last {
                        break;
                    }
                }
                FilterPass::Blur { sigma_px } => {
                    let raw_sigma_phys = (*sigma_px * scale_factor.max(0.01)).max(0.0);
                    let sigma_phys = raw_sigma_phys / cur_downscale;
                    if sigma_phys < 0.05 {
                        continue;
                    }
                    if cur_is_srgb {
                        let srgb_dst = self.pool.acquire(
                            device,
                            &self.texture_layout,
                            cur_w,
                            cur_h,
                            wgpu::TextureFormat::Rgba8Unorm,
                        );
                        let u_bytes = ColorFilterUniforms::pack_ordered_bytes(
                            &[],
                            cur_uv,
                            [0.0; 4],
                            [cur_w as f32, cur_h as f32],
                            1.0,
                            true,
                            false,
                            false,
                            [1.0, 1.0],
                            0,
                        );
                        let u_slot = self.acquire_color_filter_uniform_slot(device);
                        queue.write_buffer(
                            &self.color_filter_uniform_pool[u_slot].buffer,
                            0,
                            &u_bytes,
                        );
                        if let Some(bg_idx) = self.resolve_or_cache_white_dual_bg(
                            device,
                            cur_src,
                            "iss::gpu srgb-entry dual bg",
                        ) && let (Some(dst_tex), Some(u_bind), Some(dual_bg)) = (
                            self.pool.get(srgb_dst),
                            self.color_filter_uniform_pool.get(u_slot),
                            self.dual_bind_groups.get(bg_idx),
                        ) {
                            let enc = encoder_opt.get_or_insert_with(|| {
                                device.create_command_encoder(&make_encoder_desc())
                            });
                            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                                label: Some("iss::gpu srgb-entry pass"),
                                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                    view: &dst_tex.view,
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
                            rp.set_viewport(0.0, 0.0, cur_w as f32, cur_h as f32, 0.0, 1.0);
                            rp.set_scissor_rect(0, 0, cur_w, cur_h);
                            rp.set_pipeline(&self.color_filter_unorm_pipeline);
                            rp.set_bind_group(0, &u_bind.bg_linear, &[]);
                            rp.set_bind_group(1, dual_bg, &[]);
                            rp.draw(0..6, 0..1);
                        }
                        cur_src = ResolvedSource::Pooled {
                            handle: srgb_dst,
                            is_srgb: false,
                        };
                        cur_uv = [
                            0.0,
                            0.0,
                            (cur_w as f32) / (srgb_dst.bucket_w as f32),
                            (cur_h as f32) / (srgb_dst.bucket_h as f32),
                        ];
                    }

                    let sched = BlurSchedule::compute_region(cur_w, cur_h, sigma_phys);
                    let mut rem_ds = sched.downscale;
                    while rem_ds > 1 {
                        let next_w = cur_w.div_ceil(2).max(1);
                        let next_h = cur_h.div_ceil(2).max(1);
                        let ds_dst = self.pool.acquire(
                            device,
                            &self.texture_layout,
                            next_w,
                            next_h,
                            wgpu::TextureFormat::Rgba8Unorm,
                        );
                        let u_ds = GaussianBlurUniforms::box_downsample(cur_uv, next_w, next_h);
                        let slot_ds = self.acquire_uniform_slot(device);
                        queue.write_buffer(
                            &self.uniform_pool[slot_ds].buffer,
                            0,
                            &u_ds.to_bytes(),
                        );
                        if let (Some(src_bg), Some(dst_tex), Some(u_slot)) = (
                            self.resolved_bind_group(cur_src),
                            self.pool.get(ds_dst),
                            self.uniform_pool.get(slot_ds),
                        ) {
                            let enc = encoder_opt.get_or_insert_with(|| {
                                device.create_command_encoder(&make_encoder_desc())
                            });
                            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                                label: Some("iss::gpu ordered box downsample"),
                                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                    view: &dst_tex.view,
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
                            rp.set_viewport(0.0, 0.0, next_w as f32, next_h as f32, 0.0, 1.0);
                            rp.set_scissor_rect(0, 0, next_w, next_h);
                            rp.set_pipeline(&self.gaussian_blur_unorm_pipeline);
                            rp.set_bind_group(0, &u_slot.bg_linear, &[]);
                            rp.set_bind_group(1, src_bg, &[]);
                            rp.draw(0..6, 0..1);
                        }
                        cur_src = ResolvedSource::Pooled {
                            handle: ds_dst,
                            is_srgb: false,
                        };
                        cur_w = next_w;
                        cur_h = next_h;
                        cur_downscale *= 2.0;
                        cur_uv = [
                            0.0,
                            0.0,
                            (cur_w as f32) / (ds_dst.bucket_w as f32),
                            (cur_h as f32) / (ds_dst.bucket_h as f32),
                        ];
                        rem_ds /= 2;
                    }

                    let (cur_bw, _cur_bh) = cur_src.bucket_dims();
                    let mid_h = self.pool.acquire(
                        device,
                        &self.texture_layout,
                        cur_w,
                        cur_h,
                        wgpu::TextureFormat::Rgba8Unorm,
                    );
                    let target = acquire_stage_target(self, step_idx, cur_w, cur_h);
                    step_idx += 1;
                    let u_h = GaussianBlurUniforms {
                        uv_rect: cur_uv,
                        step_uv: [1.0 / (cur_bw as f32), 0.0],
                        sigma: sched.sigma_ds,
                        radius_px: sched.radius_ds as f32,
                        tint_color: [1.0; 4],
                        tint_mode: false,
                        edge_mode: blur_edge_mode,
                    };
                    let slot_h = self.acquire_uniform_slot(device);
                    queue.write_buffer(&self.uniform_pool[slot_h].buffer, 0, &u_h.to_bytes());
                    let mid_uv = [
                        0.0,
                        0.0,
                        (cur_w as f32) / (mid_h.bucket_w as f32),
                        (cur_h as f32) / (mid_h.bucket_h as f32),
                    ];
                    let u_v = GaussianBlurUniforms {
                        uv_rect: mid_uv,
                        step_uv: [0.0, 1.0 / (mid_h.bucket_h as f32)],
                        sigma: sched.sigma_ds,
                        radius_px: sched.radius_ds as f32,
                        tint_color: [1.0; 4],
                        tint_mode: false,
                        edge_mode: blur_edge_mode,
                    };
                    let slot_v = self.acquire_uniform_slot(device);
                    queue.write_buffer(&self.uniform_pool[slot_v].buffer, 0, &u_v.to_bytes());
                    let out_view_opt = match &target {
                        StageTarget::Pooled(h) => self.pool.get(*h).map(|t| &t.view),
                        StageTarget::Cached(_, _, slot) => Some(&slot.view),
                    };
                    if let (Some(src_bg), Some(mid_tex), Some(out_view), Some(uh), Some(uv)) = (
                        self.resolved_bind_group(cur_src),
                        self.pool.get(mid_h),
                        out_view_opt,
                        self.uniform_pool.get(slot_h),
                        self.uniform_pool.get(slot_v),
                    ) {
                        let enc = encoder_opt
                            .get_or_insert_with(|| device.create_command_encoder(&make_encoder_desc()));
                        {
                            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                                label: Some("iss::gpu ordered blur H"),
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
                            rp.set_viewport(0.0, 0.0, cur_w as f32, cur_h as f32, 0.0, 1.0);
                            rp.set_scissor_rect(0, 0, cur_w, cur_h);
                            rp.set_pipeline(&self.gaussian_blur_unorm_pipeline);
                            rp.set_bind_group(0, &uh.bg_linear, &[]);
                            rp.set_bind_group(1, src_bg, &[]);
                            rp.draw(0..6, 0..1);
                        }
                        {
                            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                                label: Some("iss::gpu ordered blur V"),
                                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                    view: out_view,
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
                            rp.set_viewport(0.0, 0.0, cur_w as f32, cur_h as f32, 0.0, 1.0);
                            rp.set_scissor_rect(0, 0, cur_w, cur_h);
                            rp.set_pipeline(&self.gaussian_blur_unorm_pipeline);
                            rp.set_bind_group(0, &uv.bg_linear, &[]);
                            rp.set_bind_group(1, &mid_tex.bind_group, &[]);
                            rp.draw(0..6, 0..1);
                        }
                    }
                    let (ns, nuv) = finish_stage_target(self, target, cur_w, cur_h);
                    cur_src = ns;
                    cur_uv = nuv;
                    cur_is_srgb = false;
                }
                FilterPass::DropShadow(ds) => {
                    if cur_w != rw || cur_h != rh || cur_is_srgb {
                        let up_dst = self.pool.acquire(
                            device,
                            &self.texture_layout,
                            rw,
                            rh,
                            wgpu::TextureFormat::Rgba8Unorm,
                        );
                        let u_bytes = ColorFilterUniforms::pack_ordered_bytes(
                            &[],
                            cur_uv,
                            [0.0; 4],
                            [rw as f32, rh as f32],
                            1.0,
                            cur_is_srgb,
                            false,
                            false,
                            [1.0, 1.0],
                            0,
                        );
                        let u_slot = self.acquire_color_filter_uniform_slot(device);
                        queue.write_buffer(
                            &self.color_filter_uniform_pool[u_slot].buffer,
                            0,
                            &u_bytes,
                        );
                        if let Some(bg_idx) = self.resolve_or_cache_white_dual_bg(
                            device,
                            cur_src,
                            "iss::gpu ordered ds upsample dual bg",
                        ) && let (Some(dst_tex), Some(u_bind), Some(dual_bg)) = (
                            self.pool.get(up_dst),
                            self.color_filter_uniform_pool.get(u_slot),
                            self.dual_bind_groups.get(bg_idx),
                        ) {
                            let enc = encoder_opt.get_or_insert_with(|| {
                                device.create_command_encoder(&make_encoder_desc())
                            });
                            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                                label: Some("iss::gpu ordered ds upsample pass"),
                                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                    view: &dst_tex.view,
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
                            rp.set_viewport(0.0, 0.0, rw as f32, rh as f32, 0.0, 1.0);
                            rp.set_scissor_rect(0, 0, rw, rh);
                            rp.set_pipeline(&self.color_filter_unorm_pipeline);
                            rp.set_bind_group(0, &u_bind.bg_linear, &[]);
                            rp.set_bind_group(1, dual_bg, &[]);
                            rp.draw(0..6, 0..1);
                        }
                        cur_src = ResolvedSource::Pooled {
                            handle: up_dst,
                            is_srgb: false,
                        };
                        cur_w = rw;
                        cur_h = rh;
                        cur_downscale = 1.0;
                        cur_uv = [
                            0.0,
                            0.0,
                            (cur_w as f32) / (up_dst.bucket_w as f32),
                            (cur_h as f32) / (up_dst.bucket_h as f32),
                        ];
                        cur_is_srgb = false;
                    }

                    let sf = scale_factor.max(0.01);
                    let ds_sigma = (ds.blur_sigma * sf).max(0.0);
                    let dx_phys = ds.offset_x * sf;
                    let dy_phys = ds.offset_y * sf;
                    let tint_srgb = [
                        f32::from(ds.color.r) / 255.0,
                        f32::from(ds.color.g) / 255.0,
                        f32::from(ds.color.b) / 255.0,
                        f32::from(ds.color.a) / 255.0,
                    ];

                    let sched = BlurSchedule::compute_region(cur_w, cur_h, ds_sigma);
                    let mut shadow_src = cur_src;
                    let mut shadow_w = cur_w;
                    let mut shadow_h = cur_h;
                    let mut shadow_uv = cur_uv;
                    if ds_sigma >= 0.05 {
                        let mut rem_ds = sched.downscale;
                        while rem_ds > 1 {
                            let next_w = shadow_w.div_ceil(2).max(1);
                            let next_h = shadow_h.div_ceil(2).max(1);
                            let ds_dst = self.pool.acquire(
                                device,
                                &self.texture_layout,
                                next_w,
                                next_h,
                                wgpu::TextureFormat::Rgba8Unorm,
                            );
                            let u_ds =
                                GaussianBlurUniforms::box_downsample(shadow_uv, next_w, next_h);
                            let slot_ds = self.acquire_uniform_slot(device);
                            queue.write_buffer(
                                &self.uniform_pool[slot_ds].buffer,
                                0,
                                &u_ds.to_bytes(),
                            );
                            if let (Some(src_bg), Some(dst_tex), Some(u_slot)) = (
                                self.resolved_bind_group(shadow_src),
                                self.pool.get(ds_dst),
                                self.uniform_pool.get(slot_ds),
                            ) {
                                let enc = encoder_opt.get_or_insert_with(|| {
                                    device.create_command_encoder(&make_encoder_desc())
                                });
                                let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                                    label: Some("iss::gpu ordered ds box downsample"),
                                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                        view: &dst_tex.view,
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
                                rp.set_viewport(0.0, 0.0, next_w as f32, next_h as f32, 0.0, 1.0);
                                rp.set_scissor_rect(0, 0, next_w, next_h);
                                rp.set_pipeline(&self.gaussian_blur_unorm_pipeline);
                                rp.set_bind_group(0, &u_slot.bg_linear, &[]);
                                rp.set_bind_group(1, src_bg, &[]);
                                rp.draw(0..6, 0..1);
                            }
                            shadow_src = ResolvedSource::Pooled {
                                handle: ds_dst,
                                is_srgb: false,
                            };
                            shadow_w = next_w;
                            shadow_h = next_h;
                            shadow_uv = [
                                0.0,
                                0.0,
                                (shadow_w as f32) / (ds_dst.bucket_w as f32),
                                (shadow_h as f32) / (ds_dst.bucket_h as f32),
                            ];
                            rem_ds /= 2;
                        }
                    }

                    let mid_ds = self.pool.acquire(
                        device,
                        &self.texture_layout,
                        shadow_w,
                        shadow_h,
                        wgpu::TextureFormat::Rgba8Unorm,
                    );
                    let target = acquire_stage_target(self, step_idx, cur_w, cur_h);
                    step_idx += 1;
                    let (shadow_bw, _shadow_bh) = shadow_src.bucket_dims();
                    let u_h = GaussianBlurUniforms {
                        uv_rect: shadow_uv,
                        step_uv: [1.0 / (shadow_bw as f32), 0.0],
                        sigma: if ds_sigma < 0.05 { 0.05 } else { sched.sigma_ds },
                        radius_px: if ds_sigma < 0.05 {
                            0.0
                        } else {
                            sched.radius_ds as f32
                        },
                        tint_color: [1.0; 4],
                        tint_mode: false,
                        edge_mode: 0,
                    };
                    let slot_h = self.acquire_uniform_slot(device);
                    queue.write_buffer(&self.uniform_pool[slot_h].buffer, 0, &u_h.to_bytes());
                    let mid_uv = [
                        0.0,
                        0.0,
                        (shadow_w as f32) / (mid_ds.bucket_w as f32),
                        (shadow_h as f32) / (mid_ds.bucket_h as f32),
                    ];
                    let u_v = GaussianBlurUniforms {
                        uv_rect: mid_uv,
                        step_uv: [0.0, 1.0 / (mid_ds.bucket_h as f32)],
                        sigma: u_h.sigma,
                        radius_px: u_h.radius_px,
                        tint_color: tint_srgb,
                        tint_mode: true,
                        edge_mode: 0,
                    };
                    let shift_u = (dx_phys / (cur_w as f32)) * mid_uv[2];
                    let shift_v = (dy_phys / (cur_h as f32)) * mid_uv[3];
                    let slot_v = self.acquire_uniform_slot(device);
                    queue.write_buffer(
                        &self.uniform_pool[slot_v].buffer,
                        0,
                        &u_v.to_bytes_shifted([shift_u, shift_v]),
                    );
                    let fg_bytes = ColorFilterUniforms::pack_ordered_bytes(
                        &[],
                        cur_uv,
                        [0.0; 4],
                        [cur_w as f32, cur_h as f32],
                        1.0,
                        cur_is_srgb,
                        false,
                        false,
                        [1.0, 1.0],
                        0,
                    );
                    let slot_fg = self.acquire_color_filter_uniform_slot(device);
                    queue.write_buffer(
                        &self.color_filter_uniform_pool[slot_fg].buffer,
                        0,
                        &fg_bytes,
                    );
                    if let Some(fg_bg_idx) = self.resolve_or_cache_white_dual_bg(
                        device,
                        cur_src,
                        "iss::gpu ordered ds fg bg",
                    ) {
                        let out_view_opt = match &target {
                            StageTarget::Pooled(h) => self.pool.get(*h).map(|t| &t.view),
                            StageTarget::Cached(_, _, slot) => Some(&slot.view),
                        };
                        if let (
                            Some(shadow_bg),
                            Some(mid_tex),
                            Some(out_view),
                            Some(uh),
                            Some(uv),
                            Some(ufg),
                            Some(fg_bg),
                        ) = (
                            self.resolved_bind_group(shadow_src),
                            self.pool.get(mid_ds),
                            out_view_opt,
                            self.uniform_pool.get(slot_h),
                            self.uniform_pool.get(slot_v),
                            self.color_filter_uniform_pool.get(slot_fg),
                            self.dual_bind_groups.get(fg_bg_idx),
                        ) {
                            let enc = encoder_opt.get_or_insert_with(|| {
                                device.create_command_encoder(&make_encoder_desc())
                            });
                            {
                                let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                                    label: Some("iss::gpu ordered ds blur H"),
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
                                rp.set_viewport(0.0, 0.0, shadow_w as f32, shadow_h as f32, 0.0, 1.0);
                                rp.set_scissor_rect(0, 0, shadow_w, shadow_h);
                                rp.set_pipeline(&self.gaussian_blur_unorm_pipeline);
                                rp.set_bind_group(0, &uh.bg_linear, &[]);
                                rp.set_bind_group(1, shadow_bg, &[]);
                                rp.draw(0..6, 0..1);
                            }
                            {
                                let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                                    label: Some("iss::gpu ordered ds comp"),
                                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                        view: out_view,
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
                                rp.set_viewport(0.0, 0.0, cur_w as f32, cur_h as f32, 0.0, 1.0);
                                rp.set_scissor_rect(0, 0, cur_w, cur_h);
                                rp.set_pipeline(&self.gaussian_blur_unorm_pipeline);
                                rp.set_bind_group(0, &uv.bg_linear, &[]);
                                rp.set_bind_group(1, &mid_tex.bind_group, &[]);
                                rp.draw(0..6, 0..1);
                                rp.set_pipeline(&self.color_filter_unorm_over_pipeline);
                                rp.set_bind_group(0, &ufg.bg_linear, &[]);
                                rp.set_bind_group(1, fg_bg, &[]);
                                rp.draw(0..6, 0..1);
                            }
                        }
                    }
                    let (ns, nuv) = finish_stage_target(self, target, cur_w, cur_h);
                    cur_src = ns;
                    cur_uv = nuv;
                    cur_is_srgb = false;
                }
            }
        }

        Some((cur_src, cur_uv, cur_w, cur_h, cur_is_srgb))
    }

    /// Drains all queued `OrderedFilterChain` jobs at the active `offscreen_capture_depth` and
    /// records every uncached job into ONE shared `wgpu::CommandEncoder` + ONE `queue.submit()`.
    fn drain_and_run_pending_ordered_jobs(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) {
        let Some(ctx) = self.ctx.any_ctx() else {
            return;
        };
        let cur_depth = crate::frame_context::FrameContext::with(|fc| {
            fc.backend.wgpu.offscreen_capture_depth.get()
        });
        let pending_jobs = ctx.drain_pending_ordered_jobs_for_depth(cur_depth);
        if pending_jobs.is_empty() {
            return;
        }
        let mut batch_encoder: Option<wgpu::CommandEncoder> = None;
        for job in pending_jobs {
            if self.ordered_blur_cache.contains_key(&job.key) {
                continue;
            }
            if !job.src_rgba.matches_device_epoch(self.device_epoch) {
                continue;
            }
            let plan = compute_ordered_filter_plan(
                &job.src_rgba,
                job.width,
                job.height,
                job.is_srgb,
                job.src_region,
                job.blur_edge_mode,
                &job.passes,
                job.scale_factor,
                job.parent_rounded_clip,
            );
            if plan.offscreen_steps == 0 {
                continue;
            }
            let _ = self.encode_ordered_filter_offscreen_stages(
                device,
                queue,
                &mut batch_encoder,
                &job.src_rgba,
                plan.w,
                plan.h,
                job.is_srgb,
                plan.rx,
                plan.ry,
                plan.rw,
                plan.rh,
                job.blur_edge_mode,
                &job.passes,
                job.scale_factor,
                job.parent_rounded_clip,
                job.pin_key,
                plan.offscreen_steps,
                Some((job.key, true)),
            );
        }
        if let Some(enc) = batch_encoder {
            ORDERED_FILTER_SUBMITS.fetch_add(1, Ordering::Relaxed);
            queue.submit([enc.finish()]);
        }
    }

    #[inline]
    fn resolved_bind_group(&self, src: ResolvedSource) -> Option<&wgpu::BindGroup> {
        match src {
            ResolvedSource::Direct { bg_idx, .. } => self.direct_bind_groups.get(bg_idx),
            ResolvedSource::Pooled { handle, .. } => self.pool.get(handle).map(|t| &t.bind_group),
        }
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

        // Group 1: Source Texture (shared canonically with live zero-readback offscreen context
        // so both main and nested offscreen pipelines accept the exact same `@group(1)` layout).
        let (ctx, texture_layout) =
            get_or_register_live_gpu_device(device, queue, format, || {
                device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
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
                })
            });
        let device_epoch = ctx.epoch();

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

        let gradient_params_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("iss::gpu gradient params bind group layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: wgpu::BufferSize::new(
                                GradientUniforms::BYTE_SIZE as u64,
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

        // Group 1 (gradient): Non-filterable Rgba32Float stop table (`textureLoad`) + filterable R8 clip mask
        let gradient_textures_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("iss::gpu gradient textures bind group layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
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

        let gradient_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("iss::gpu gradient pipeline layout"),
                bind_group_layouts: &[&gradient_params_layout, &gradient_textures_layout],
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

        let gradient_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("iss::gpu gradient wgsl"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(GRADIENT_WGSL)),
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

        let gaussian_blur_unorm_pipeline = Self::create_blit_pipeline(
            device,
            &pipeline_layout,
            &blur_shader,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::BlendState::REPLACE,
            "iss::gpu gaussian blur premul-srgb unorm pipeline",
        );

        let color_filter_pipeline = Self::create_blit_pipeline(
            device,
            &color_filter_pipeline_layout,
            &color_filter_shader,
            format,
            wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
            "iss::gpu color filter pipeline",
        );

        let color_filter_unorm_pipeline = Self::create_blit_pipeline(
            device,
            &color_filter_pipeline_layout,
            &color_filter_shader,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::BlendState::REPLACE,
            "iss::gpu color filter premul-srgb unorm pipeline",
        );

        let color_filter_unorm_over_pipeline = Self::create_blit_pipeline(
            device,
            &color_filter_pipeline_layout,
            &color_filter_shader,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
            "iss::gpu color filter premul-srgb over pipeline",
        );

        let gradient_pipeline = Self::create_blit_pipeline(
            device,
            &gradient_pipeline_layout,
            &gradient_shader,
            format,
            wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
            "iss::gpu analytical gradient pipeline",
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

        // 1x1 Rgba32Float dummy stop table so <=16-stop gradients allocate 0 GPU textures per frame.
        let fallback_stop_table_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("iss::gpu 1x1 rgba32float dummy stop table"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let fallback_stop_table_view =
            fallback_stop_table_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let fallback_gradient_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("iss::gpu fallback gradient textures bind group"),
            layout: &gradient_textures_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&fallback_stop_table_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&fallback_white_view),
                },
            ],
        });

        Self {
            ctx,
            device_epoch,
            format,
            blit_straight_pipeline,
            blit_premul_pipeline,
            transform_warp_pipeline,
            mask_composite_pipeline,
            mix_blend_pipeline,
            gaussian_blur_h_pipeline,
            gaussian_blur_v_pipeline,
            gaussian_blur_unorm_pipeline,
            color_filter_pipeline,
            color_filter_unorm_pipeline,
            color_filter_unorm_over_pipeline,
            gradient_pipeline,
            params_layout,
            warp_params_layout,
            color_filter_params_layout,
            gradient_params_layout,
            texture_layout,
            dual_texture_layout,
            gradient_textures_layout,
            linear_sampler,
            nearest_sampler,
            _fallback_white_tex: fallback_white_tex,
            fallback_white_view,
            fallback_white_bg,
            _fallback_stop_table_tex: fallback_stop_table_tex,
            fallback_stop_table_view,
            fallback_gradient_bg,
            pool: GpuTexturePool::default(),
            uniform_pool: Vec::new(),
            uniform_cursor: 0,
            warp_uniform_pool: Vec::new(),
            warp_uniform_cursor: 0,
            color_filter_uniform_pool: Vec::new(),
            color_filter_uniform_cursor: 0,
            gradient_uniform_pool: Vec::new(),
            gradient_uniform_cursor: 0,
            gradient_stop_cache: HashMap::new(),
            dual_bg_cache: HashMap::new(),
            dual_bind_groups: Vec::new(),
            direct_bind_groups: Vec::new(),
            direct_views: Vec::new(),
            direct_view_ids: Vec::new(),
            prepared: HashMap::new(),
            blur_cache: HashMap::new(),
            ordered_blur_cache: HashMap::new(),
            blur_cache_bytes: 0,
            blur_free_pool: Vec::new(),
            blur_free_bytes: 0,
            mask_cache: HashMap::new(),
            mask_cache_bytes: 0,
            frame_index: 0,
            pipeline_compiles: 1,
        }
    }

    fn trim(&mut self) {
        self.frame_index = self.frame_index.wrapping_add(1);
        let cur = self.frame_index;
        for entry in self.ordered_blur_cache.values_mut() {
            entry.just_created = false;
        }
        if self
            .ordered_blur_cache
            .values()
            .any(|v| cur.saturating_sub(v.last_used_frame) > 4)
        {
            let expired_ord_keys: Vec<OrderedBlurCacheKey> = self
                .ordered_blur_cache
                .iter()
                .filter(|(_, v)| cur.saturating_sub(v.last_used_frame) > 4)
                .map(|(k, _)| *k)
                .collect();
            for k in expired_ord_keys {
                if let Some(evicted) = self.ordered_blur_cache.remove(&k) {
                    self.blur_cache_bytes = self
                        .blur_cache_bytes
                        .saturating_sub(evicted.slot.byte_size);
                    let mut recycled = evicted.slot;
                    recycled.last_used_frame = cur;
                    self.blur_free_bytes = self.blur_free_bytes.saturating_add(recycled.byte_size);
                    self.blur_free_pool.push(recycled);
                }
            }
        }
        if self
            .blur_cache
            .values()
            .any(|v| cur.saturating_sub(v.last_used_frame) > 4)
        {
            let expired_blur_keys: Vec<BlurCacheKey> = self
                .blur_cache
                .iter()
                .filter(|(_, v)| cur.saturating_sub(v.last_used_frame) > 4)
                .map(|(k, _)| *k)
                .collect();
            for k in expired_blur_keys {
                if let Some(evicted) = self.blur_cache.remove(&k) {
                    self.blur_cache_bytes = self
                        .blur_cache_bytes
                        .saturating_sub(evicted.slot.byte_size);
                    let mut recycled = evicted.slot;
                    recycled.last_used_frame = cur;
                    self.blur_free_bytes = self.blur_free_bytes.saturating_add(recycled.byte_size);
                    self.blur_free_pool.push(recycled);
                }
            }
        }
        let mut i = self.blur_free_pool.len();
        while i > 0 {
            i -= 1;
            if cur.saturating_sub(self.blur_free_pool[i].last_used_frame) > DEFAULT_MAX_IDLE_FRAMES
            {
                let dropped = self.blur_free_pool.swap_remove(i);
                self.blur_free_bytes = self.blur_free_bytes.saturating_sub(dropped.byte_size);
            }
        }
        while self.blur_cache_bytes.saturating_add(self.blur_free_bytes) > MAX_BLUR_CACHE_BYTES {
            let Some(pos) = self
                .blur_free_pool
                .iter()
                .enumerate()
                .min_by_key(|(_, s)| s.last_used_frame)
                .map(|(idx, _)| idx)
            else {
                break;
            };
            let dropped = self.blur_free_pool.swap_remove(pos);
            self.blur_free_bytes = self.blur_free_bytes.saturating_sub(dropped.byte_size);
        }
        let mut evicted_mask_bytes = 0usize;
        self.mask_cache.retain(|_, v| {
            let keep = cur.saturating_sub(v.last_used_frame) <= DEFAULT_MAX_IDLE_FRAMES;
            if !keep {
                evicted_mask_bytes = evicted_mask_bytes.saturating_add(v.byte_size);
            }
            keep
        });
        self.mask_cache_bytes = self.mask_cache_bytes.saturating_sub(evicted_mask_bytes);
        self.gradient_stop_cache
            .retain(|_, v| cur.saturating_sub(v.last_used_frame) <= DEFAULT_MAX_IDLE_FRAMES);
        self.dual_bg_cache
            .retain(|_, v| cur.saturating_sub(v.last_used_frame) <= DEFAULT_MAX_IDLE_FRAMES);
        if let Some(ctx) = self.ctx.main_ctx() {
            ctx.clear_pending_blur_jobs();
            ctx.clear_pending_ordered_jobs();
            ctx.end_frame_evict_idle_textures();
        }
        self.prepared.clear();
        self.dual_bind_groups.clear();
        self.direct_bind_groups.clear();
        self.direct_views.clear();
        self.direct_view_ids.clear();
        self.uniform_cursor = 0;
        self.warp_uniform_cursor = 0;
        self.color_filter_uniform_cursor = 0;
        self.gradient_uniform_cursor = 0;
        self.pool.end_frame();
        crate::frame_context::FrameContext::with(
            crate::frame_context::FrameContext::end_gpu_text_frame,
        );
    }
}

impl Drop for IssGpuPipeline {
    fn drop(&mut self) {
        let _ = crate::frame_context::FrameContext::try_with(|fc| fc.clear_viewport_scale());
        if let Some(ctx) = self.ctx.main_ctx() {
            release_live_gpu_device(ctx);
        }
    }
}

/// Extensible GPU operation dispatched through [`IssGpuPrimitive`] onto [`IssGpuPipeline`].
///
/// Milestones G3 (Transforms/Zoom), G4 (Effects/Blend/Masks/Text-Shadow), G5 (Filters & Overlay
/// Backdrop-Blur), and G6 (Vector SVG) plug cleanly into new variants here while sharing one
/// cached `IssGpuPipeline` and `GpuTexturePool`.
/// Shape-following alpha-silhouette drop shadow composited inside [`GpuOp::FilterChain`]
/// AFTER element blur/color filters and BEFORE `mask-*` and `opacity-*` (matching W3C Filter
/// Effects Level 1, `tiny-skia`, and Chrome).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GpuDropShadow {
    pub dx_phys: f32,
    pub dy_phys: f32,
    pub blur_sigma_phys: f32,
    pub color_srgb: [f32; 4],
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone)]
pub enum GpuOp {
    /// Zero-draw Frame 0 device registration handshake for `IssBackdropHost` cross-overlay capture.
    DeviceHandshake {
        confirmed_device: Arc<AtomicU64>,
    },
    /// Textured RGBA8 blit with rounded-rect SDF antialiasing and group opacity.
    BlitRgba {
        rgba: GpuPixelSource,
        width: u32,
        height: u32,
        border_radius: ResolvedCorners,
        opacity: f32,
        premultiplied: bool,
        nearest: bool,
        is_srgb_override: Option<bool>,
        /// Optional logical offset + size `[off_x, off_y, box_w, box_h]` relative to the quad
        /// origin anchoring the rounded-rect SDF clip to a larger box (`inner_bounds`) when
        /// capturing a viewport-clamped `clip_bounds` sub-rect.
        sdf_box_rect: Option<[f32; 4]>,
        /// Optional normalized `[u0, v0, u1, v1]` crop within `[0..width, 0..height]`.
        uv_crop: Option<[f32; 4]>,
    },
    /// Analytical rounded-rect SDF solid fill (proof-of-concept GPU primitive & mask base).
    SolidSdf {
        color: [f32; 4],
        border_radius: ResolvedCorners,
        opacity: f32,
    },
    /// 4x4 projective transform warp (Milestone G3: `rotate`, `scale`, `skew`, `transform`,
    /// `transform-origin`, `perspective`, `perspective-origin`, `transform-style`).
    TransformWarp {
        rgba: GpuPixelSource,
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
        src_rgba: GpuPixelSource,
        mask_r8: Arc<[u8]>,
        width: u32,
        height: u32,
        is_srgb: bool,
        premultiplied: bool,
        opacity: f32,
    },
    /// Single-pass W3C Compositing & Blending Level 1/2 across all 18 `mix-blend-mode`s.
    MixBlend {
        src_rgba: GpuPixelSource,
        dst_rgba: GpuPixelSource,
        width: u32,
        height: u32,
        src_is_srgb: bool,
        dst_is_srgb: bool,
        mode_id: u8,
    },
    /// Separable 2-pass GPU Gaussian blur (H-pass in `prepare()`, V-pass + optional tint in `draw()`).
    GaussianBlur {
        src_rgba: GpuPixelSource,
        width: u32,
        height: u32,
        is_srgb: bool,
        sigma: f32,
        /// Optional shadow tint `[r, g, b, a]` in sRGB (`None` preserves blurred RGBA colors).
        tint_srgb: Option<[f32; 4]>,
        clamp_edge: bool,
    },
    /// Full W3C Filter Effects Level 1/2 chain: optional 2-pass separable GPU Gaussian blur
    /// (zero or mirror-edge, with automatic GPU downscaling for large blur radii) followed by
    /// single-pass pre-folded sRGB color matrix, optional `R8Unorm` mask, analytical rounded-rect
    /// SDF clip, and `opacity` / `backdrop-opacity`.
    FilterChain {
        src_rgba: GpuPixelSource,
        width: u32,
        height: u32,
        is_srgb: bool,
        /// Optional physical pixel sub-rect `[rx, ry, rw, rh]` inside `src_rgba` (zero-copy GPU crop).
        src_region: Option<[u32; 4]>,
        /// Normalized `[u0, v0, u1, v1]` crop sub-rect inside `src_region` (or `(width, height)`).
        crop_rect: [f32; 4],
        blur_sigma: f32,
        /// `0 = zero` (element filter), `1 = clamp`, `2 = mirror` (`backdrop-blur-*`).
        blur_edge_mode: u8,
        color_matrix: [f32; 12],
        /// When `true`, `color_matrix` packs W3C Filter Effects Level 1 per-stage parameters
        /// evaluated in order with per-stage `[0, 1]` clamping in `COLOR_FILTER_WGSL`.
        staged_color_filter: bool,
        /// Optional shape-following `drop-shadow(...)` composited after blur and before mask/opacity.
        drop_shadow: Option<GpuDropShadow>,
        color_opacity: f32,
        opacity: f32,
        border_radius: ResolvedCorners,
        mask_r8: Option<Arc<[u8]>>,
    },
    /// Ordered multi-stage W3C Filter Effects Level 1/2 chain executing every [`FilterPass`] in
    /// exact authored order in premultiplied sRGB (`Rgba8Unorm`) with unified [`BlurSchedule`]
    /// variance-compensated downscaling and optional analytical circle/ellipse SDF or R8 clip mask.
    OrderedFilterChain {
        src_rgba: GpuPixelSource,
        width: u32,
        height: u32,
        is_srgb: bool,
        src_region: Option<[u32; 4]>,
        crop_rect: [f32; 4],
        blur_edge_mode: u8,
        passes: iss_core::storage::SmallCow<iss_core::values::FilterPass, 4>,
        scale_factor: f32,
        opacity: f32,
        border_radius: ResolvedCorners,
        mask_r8: Option<Arc<[u8]>>,
        clip_sdf_kind: u8,
        clip_sdf_params: [f32; 4],
        /// Optional parent rounded-clip `(box_rect_in_src_region_phys, radii_phys)` applied
        /// BEFORE filter/blur passes so rounded-overflow corners never bleed unclipped pixels.
        parent_rounded_clip: Option<([f32; 4], [f32; 4])>,
    },
    /// GPU-native analytical N-stop, repeating, OKLab/OKLCH/HSL/sRGB gradient pass (`GRADIENT_WGSL`).
    /// Uses `<= 16` inline stops in uniforms, and a non-filterable `Rgba32Float` `textureLoad`
    /// table at `@group(1) @binding(0)` when `stops.len() > 16` (`wgpu::Features::empty()`).
    AnalyticalGradient {
        gradient: iss_core::values::ConcreteGradient,
        border_radius: ResolvedCorners,
        opacity: f32,
        anchor_logical: [f32; 2],
        tile_size_logical: [f32; 2],
        stride_logical: [f32; 2],
        repeat_mode: u32,
        mask_r8: Option<(Arc<[u8]>, u32, u32)>,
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

    #[inline]
    pub(super) fn pin_key(&self) -> Option<u64> {
        self.pin_key
    }

    /// Constructs a zero-draw Frame 0 device registration handshake primitive.
    #[inline]
    pub fn device_handshake(confirmed_device: Arc<AtomicU64>) -> Self {
        Self::new(GpuOp::DeviceHandshake { confirmed_device })
    }

    /// Constructs a textured RGBA8 blit primitive with rounded-rect SDF clipping and opacity.
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn blit_rgba(
        rgba: impl Into<GpuPixelSource>,
        width: u32,
        height: u32,
        border_radius: ResolvedCorners,
        opacity: f32,
        premultiplied: bool,
        nearest: bool,
    ) -> Self {
        Self::new(GpuOp::BlitRgba {
            rgba: rgba.into(),
            width,
            height,
            border_radius,
            opacity,
            premultiplied,
            nearest,
            is_srgb_override: None,
            sdf_box_rect: None,
            uv_crop: None,
        })
    }

    /// Constructs a textured RGBA8 blit primitive from a captured subtree with explicit sRGB flag.
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn blit_captured(
        rgba: impl Into<GpuPixelSource>,
        width: u32,
        height: u32,
        border_radius: ResolvedCorners,
        opacity: f32,
        premultiplied: bool,
        is_srgb: bool,
    ) -> Self {
        Self::new(GpuOp::BlitRgba {
            rgba: rgba.into(),
            width,
            height,
            border_radius,
            opacity,
            premultiplied,
            nearest: false,
            is_srgb_override: Some(is_srgb),
            sdf_box_rect: None,
            uv_crop: None,
        })
    }

    /// Anchors a `BlitRgba` primitive's rounded-rect SDF clip to an explicit logical box
    /// `[off_x, off_y, box_w, box_h]` relative to the drawn quad origin.
    #[inline]
    pub fn with_sdf_box_rect(mut self, sdf_box_rect: Option<[f32; 4]>) -> Self {
        if let GpuOp::BlitRgba {
            sdf_box_rect: ref mut slot,
            ..
        } = self.op
        {
            *slot = sdf_box_rect;
        }
        self
    }

    /// Crops a `BlitRgba` primitive's sampled texture region to normalized `[u0, v0, u1, v1]`.
    #[inline]
    pub fn with_uv_crop(mut self, uv_crop: Option<[f32; 4]>) -> Self {
        if let GpuOp::BlitRgba {
            uv_crop: ref mut slot,
            ..
        } = self.op
        {
            *slot = uv_crop;
        }
        self
    }

    /// Constructs a single-pass CSS mask composite primitive (`src_rgba * mask_r8 * opacity`).
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn mask_composite(
        src_rgba: impl Into<GpuPixelSource>,
        mask_r8: Arc<[u8]>,
        width: u32,
        height: u32,
        is_srgb: bool,
        premultiplied: bool,
        opacity: f32,
    ) -> Self {
        Self::new(GpuOp::MaskComposite {
            src_rgba: src_rgba.into(),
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
        src_rgba: impl Into<GpuPixelSource>,
        dst_rgba: impl Into<GpuPixelSource>,
        width: u32,
        height: u32,
        src_is_srgb: bool,
        dst_is_srgb: bool,
        mode_id: u8,
    ) -> Self {
        Self::new(GpuOp::MixBlend {
            src_rgba: src_rgba.into(),
            dst_rgba: dst_rgba.into(),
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
        src_rgba: impl Into<GpuPixelSource>,
        width: u32,
        height: u32,
        is_srgb: bool,
        sigma: f32,
        tint_srgb: Option<[f32; 4]>,
        clamp_edge: bool,
    ) -> Self {
        Self::new(GpuOp::GaussianBlur {
            src_rgba: src_rgba.into(),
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
        src_rgba: impl Into<GpuPixelSource>,
        width: u32,
        height: u32,
        is_srgb: bool,
        crop_rect: [f32; 4],
        blur_sigma: f32,
        blur_edge_mode: u8,
        color_matrix: [f32; 12],
        color_opacity: f32,
        opacity: f32,
        border_radius: ResolvedCorners,
        mask_r8: Option<Arc<[u8]>>,
    ) -> Self {
        Self::filter_chain_region(
            src_rgba,
            width,
            height,
            is_srgb,
            None,
            crop_rect,
            blur_sigma,
            blur_edge_mode,
            color_matrix,
            color_opacity,
            opacity,
            border_radius,
            mask_r8,
        )
    }

    /// Constructs a full W3C filter / backdrop-filter chain primitive over an optional physical
    /// sub-rect `src_region` (`[rx, ry, rw, rh]`) inside `src_rgba` (zero-copy GPU crop).
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn filter_chain_region(
        src_rgba: impl Into<GpuPixelSource>,
        width: u32,
        height: u32,
        is_srgb: bool,
        src_region: Option<[u32; 4]>,
        crop_rect: [f32; 4],
        blur_sigma: f32,
        blur_edge_mode: u8,
        color_matrix: [f32; 12],
        color_opacity: f32,
        opacity: f32,
        border_radius: ResolvedCorners,
        mask_r8: Option<Arc<[u8]>>,
    ) -> Self {
        Self::new(GpuOp::FilterChain {
            src_rgba: src_rgba.into(),
            width,
            height,
            is_srgb,
            src_region,
            crop_rect,
            blur_sigma,
            blur_edge_mode,
            color_matrix,
            staged_color_filter: false,
            drop_shadow: None,
            color_opacity,
            opacity,
            border_radius,
            mask_r8,
        })
    }

    /// Enables exact W3C per-stage `[0, 1]` color filter clamping in `COLOR_FILTER_WGSL`
    /// (interpreting `color_matrix` as packed stage parameters).
    #[inline]
    pub fn with_staged_color_filter(mut self, staged: bool) -> Self {
        if let GpuOp::FilterChain {
            ref mut staged_color_filter,
            ..
        } = self.op
        {
            *staged_color_filter = staged;
        }
        self
    }

    /// Attaches a shape-following `drop-shadow(...)` composited after blur and before mask/opacity.
    #[inline]
    pub fn with_drop_shadow(mut self, ds: Option<GpuDropShadow>) -> Self {
        if let GpuOp::FilterChain {
            ref mut drop_shadow,
            ..
        } = self.op
        {
            *drop_shadow = ds;
        }
        self
    }

    /// Constructs an ordered multi-stage filter chain primitive executing `passes` in exact
    /// authored order in premultiplied sRGB (`Rgba8Unorm`) with unified [`BlurSchedule`].
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn ordered_filter_chain(
        src_rgba: impl Into<GpuPixelSource>,
        width: u32,
        height: u32,
        is_srgb: bool,
        src_region: Option<[u32; 4]>,
        crop_rect: [f32; 4],
        blur_edge_mode: u8,
        passes: iss_core::storage::SmallCow<iss_core::values::FilterPass, 4>,
        scale_factor: f32,
        opacity: f32,
        border_radius: ResolvedCorners,
        mask_r8: Option<Arc<[u8]>>,
        clip_sdf_kind: u8,
        clip_sdf_params: [f32; 4],
    ) -> Self {
        Self::new(GpuOp::OrderedFilterChain {
            src_rgba: src_rgba.into(),
            width,
            height,
            is_srgb,
            src_region,
            crop_rect,
            blur_edge_mode,
            passes,
            scale_factor,
            opacity,
            border_radius,
            mask_r8,
            clip_sdf_kind,
            clip_sdf_params,
            parent_rounded_clip: None,
        })
    }

    /// Attaches a parent rounded-clip pre-mask `(box_rect_phys, radii_phys)` applied before any
    /// blur or color-filter pass in an [`GpuOp::OrderedFilterChain`].
    #[inline]
    pub fn with_parent_rounded_clip(
        mut self,
        parent_rounded_clip: Option<([f32; 4], [f32; 4])>,
    ) -> Self {
        if let GpuOp::OrderedFilterChain {
            parent_rounded_clip: ref mut slot,
            ..
        } = self.op
        {
            *slot = parent_rounded_clip;
        }
        self
    }

    /// Constructs an analytical rounded-rect SDF solid fill primitive.
    #[inline]
    pub fn solid_sdf(color: [f32; 4], border_radius: ResolvedCorners, opacity: f32) -> Self {
        Self::new(GpuOp::SolidSdf {
            color,
            border_radius,
            opacity,
        })
    }

    /// Constructs a 4x4 projective transform warp primitive over captured subtree pixels.
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn transform_warp(
        rgba: impl Into<GpuPixelSource>,
        width: u32,
        height: u32,
        is_srgb: bool,
        premultiplied: bool,
        inv_homography: [f32; 9],
        opacity: f32,
    ) -> Self {
        Self::new(GpuOp::TransformWarp {
            rgba: rgba.into(),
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
        let device_epoch = pipeline.ctx.ensure_active();
        let vp_scale = viewport.scale_factor();
        // Propagate HiDPI scale only from the main window pipeline, never from offscreen
        // sub-renderer captures (which render at oversampled transform scales such as 1.1x).
        if pipeline.ctx.main_ctx().is_some() {
            crate::effects::observe_viewport_scale(vp_scale);
        }
        let scale = vp_scale.clamp(0.5, 4.0);
        let (phys_w, phys_h) = physical_size(bounds.width, bounds.height, scale);
        let eff_scale = scale.clamp(1.0, 3.0);

        match &self.op {
            GpuOp::DeviceHandshake { confirmed_device } => {
                if device_epoch != 0 {
                    confirmed_device.store(device_epoch, Ordering::Relaxed);
                }
            }
            GpuOp::BlitRgba {
                rgba,
                width,
                height,
                border_radius,
                opacity,
                premultiplied,
                nearest,
                is_srgb_override,
                sdf_box_rect,
                uv_crop,
            } => {
                let w = (*width).max(1);
                let h = (*height).max(1);
                let use_srgb = is_srgb_override.unwrap_or_else(|| pipeline.format.is_srgb());
                let Some(src) = pipeline.resolve_pixel_source(
                    device,
                    queue,
                    rgba,
                    w,
                    h,
                    use_srgb,
                    self.pin_key,
                ) else {
                    return;
                };
                let (bw, bh) = src.bucket_dims();
                let uv_max_u = (w as f32) / (bw as f32);
                let uv_max_v = (h as f32) / (bh as f32);
                let uv_rect = match *uv_crop {
                    Some([u0, v0, u1, v1]) => [
                        u0 * uv_max_u,
                        v0 * uv_max_v,
                        u1 * uv_max_u,
                        v1 * uv_max_v,
                    ],
                    None => [0.0, 0.0, uv_max_u, uv_max_v],
                };
                let scaled_radii = border_radius.scale(eff_scale).to_array();
                let uniforms = match (*sdf_box_rect, *premultiplied) {
                    (Some([ox, oy, sw, sh]), true) => BlitUniforms::textured_offset_sdf(
                        uv_rect,
                        scaled_radii,
                        [phys_w as f32, phys_h as f32],
                        *opacity,
                        [
                            ox * eff_scale,
                            oy * eff_scale,
                            sw * eff_scale,
                            sh * eff_scale,
                        ],
                    ),
                    _ => BlitUniforms::textured(
                        uv_rect,
                        scaled_radii,
                        [phys_w as f32, phys_h as f32],
                        *opacity,
                        *premultiplied,
                    ),
                };
                let uniform_slot = pipeline.acquire_uniform_slot(device);
                queue.write_buffer(&pipeline.uniform_pool[uniform_slot].buffer, 0, &uniforms.to_bytes());
                pipeline.prepared.insert(
                    self.id,
                    PreparedDraw {
                        uniform_slot,
                        texture: src.to_prepared_tex(),
                        kind: PreparedKind::Blit {
                            premultiplied: *premultiplied,
                            nearest: *nearest,
                        },
                    },
                );
            }
            GpuOp::SolidSdf {
                color,
                border_radius,
                opacity,
            } => {
                let scaled_radii = border_radius.scale(eff_scale).to_array();
                let uniforms = BlitUniforms::solid_sdf(
                    *color,
                    scaled_radii,
                    [phys_w as f32, phys_h as f32],
                    *opacity,
                );
                let uniform_slot = pipeline.acquire_uniform_slot(device);
                queue.write_buffer(&pipeline.uniform_pool[uniform_slot].buffer, 0, &uniforms.to_bytes());
                pipeline.prepared.insert(
                    self.id,
                    PreparedDraw {
                        uniform_slot,
                        texture: PreparedTex::None,
                        kind: PreparedKind::Blit {
                            premultiplied: false,
                            nearest: false,
                        },
                    },
                );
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
                let Some(src) = pipeline.resolve_pixel_source(
                    device,
                    queue,
                    rgba,
                    w,
                    h,
                    *is_srgb,
                    self.pin_key,
                ) else {
                    return;
                };
                let (bw, bh) = src.bucket_dims();
                let uv_max_u = (w as f32) / (bw as f32);
                let uv_max_v = (h as f32) / (bh as f32);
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
                pipeline.prepared.insert(
                    self.id,
                    PreparedDraw {
                        uniform_slot,
                        texture: src.to_prepared_tex(),
                        kind: PreparedKind::TransformWarp,
                    },
                );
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
                let mask_len = (w as usize).saturating_mul(h as usize);
                if mask_r8.len() < mask_len {
                    return;
                }
                let Some(src) = pipeline.resolve_pixel_source(
                    device,
                    queue,
                    src_rgba,
                    w,
                    h,
                    *is_srgb,
                    self.pin_key,
                ) else {
                    return;
                };
                let Some((mask_view_idx, mask_bw, mask_bh)) =
                    pipeline.resolve_mask_r8(device, queue, mask_r8, w, h)
                else {
                    return;
                };
                let bg_key = (
                    0u8,
                    pipeline.resolved_view_id(src),
                    pipeline
                        .direct_view_ids
                        .get(mask_view_idx)
                        .copied()
                        .unwrap_or(0),
                );
                let dual_bg_idx = if let Some(hit) = pipeline.lookup_cached_dual_bg(bg_key) {
                    hit
                } else {
                    let (Some(src_view), Some(mask_view)) = (
                        pipeline.resolved_view(src),
                        pipeline.direct_views.get(mask_view_idx),
                    ) else {
                        return;
                    };
                    let dual_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("iss::gpu mask dual texture bind group"),
                        layout: &pipeline.dual_texture_layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(src_view),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(mask_view),
                            },
                        ],
                    });
                    pipeline.push_and_cache_dual_bg(bg_key, dual_bg)
                };

                let (src_bw, src_bh) = src.bucket_dims();
                let uniforms = MaskCompositeUniforms {
                    src_uv_rect: [
                        0.0,
                        0.0,
                        (w as f32) / (src_bw as f32),
                        (h as f32) / (src_bh as f32),
                    ],
                    mask_uv_rect: [
                        0.0,
                        0.0,
                        (w as f32) / (mask_bw as f32),
                        (h as f32) / (mask_bh as f32),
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
                pipeline.prepared.insert(
                    self.id,
                    PreparedDraw {
                        uniform_slot,
                        texture: PreparedTex::None,
                        kind: PreparedKind::MaskComposite { dual_bg_idx },
                    },
                );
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
                let Some(src) = pipeline.resolve_pixel_source(
                    device,
                    queue,
                    src_rgba,
                    w,
                    h,
                    *src_is_srgb,
                    self.pin_key,
                ) else {
                    return;
                };
                let Some(dst) = pipeline.resolve_pixel_source(
                    device,
                    queue,
                    dst_rgba,
                    w,
                    h,
                    *dst_is_srgb,
                    None,
                ) else {
                    return;
                };
                let bg_key = (
                    0u8,
                    pipeline.resolved_view_id(src),
                    pipeline.resolved_view_id(dst),
                );
                let dual_bg_idx = if let Some(hit) = pipeline.lookup_cached_dual_bg(bg_key) {
                    hit
                } else {
                    let (Some(src_view), Some(dst_view)) = (
                        pipeline.resolved_view(src),
                        pipeline.resolved_view(dst),
                    ) else {
                        return;
                    };
                    let dual_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("iss::gpu mix blend dual texture bind group"),
                        layout: &pipeline.dual_texture_layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(src_view),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(dst_view),
                            },
                        ],
                    });
                    pipeline.push_and_cache_dual_bg(bg_key, dual_bg)
                };

                let (src_bw, src_bh) = src.bucket_dims();
                let (dst_bw, dst_bh) = dst.bucket_dims();
                let uniforms = MixBlendUniforms {
                    src_uv_rect: [
                        0.0,
                        0.0,
                        (w as f32) / (src_bw as f32),
                        (h as f32) / (src_bh as f32),
                    ],
                    dst_uv_rect: [
                        0.0,
                        0.0,
                        (w as f32) / (dst_bw as f32),
                        (h as f32) / (dst_bh as f32),
                    ],
                    mode_id: *mode_id,
                    target_is_srgb: pipeline.format.is_srgb(),
                    src_is_srgb: src.is_srgb(),
                    dst_is_srgb: dst.is_srgb(),
                };
                let uniform_slot = pipeline.acquire_uniform_slot(device);
                queue.write_buffer(
                    &pipeline.uniform_pool[uniform_slot].buffer,
                    0,
                    &uniforms.to_bytes(),
                );
                pipeline.prepared.insert(
                    self.id,
                    PreparedDraw {
                        uniform_slot,
                        texture: PreparedTex::None,
                        kind: PreparedKind::MixBlend { dual_bg_idx },
                    },
                );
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
                let raw_sigma = sigma.max(0.0);
                let edge_mode = if *clamp_edge { 1u8 } else { 0u8 };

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

                if raw_sigma < 0.15 {
                    let Some(src) = pipeline.resolve_pixel_source(
                        device,
                        queue,
                        src_rgba,
                        w,
                        h,
                        *is_srgb,
                        self.pin_key,
                    ) else {
                        return;
                    };
                    let (src_bw, src_bh) = src.bucket_dims();
                    let u_v = GaussianBlurUniforms {
                        uv_rect: [
                            0.0,
                            0.0,
                            (w as f32) / (src_bw as f32),
                            (h as f32) / (src_bh as f32),
                        ],
                        step_uv: [0.0, 0.0],
                        sigma: 0.05,
                        radius_px: 0.0,
                        tint_color,
                        tint_mode,
                        edge_mode,
                    };
                    let slot_v = pipeline.acquire_uniform_slot(device);
                    queue.write_buffer(&pipeline.uniform_pool[slot_v].buffer, 0, &u_v.to_bytes());
                    pipeline.prepared.insert(
                        self.id,
                        PreparedDraw {
                            uniform_slot: slot_v,
                            texture: src.to_prepared_tex(),
                            kind: PreparedKind::GaussianBlurV,
                        },
                    );
                    return;
                }

                // Route `GaussianBlur` through the shared batched `CommandEncoder` + `blur_cache`
                // (with `compute_blur_downscale` when `sigma >= 4.0`) so warm static `text-shadow`
                // layers hit cache with 0 `queue.submit()` calls and 0 offscreen blur passes!
                let (out_w, out_h, ds) = compute_blur_downscale(w, h, raw_sigma);
                let cur_frame = pipeline.frame_index;
                pipeline.drain_and_run_pending_blur_jobs(device, queue);

                let cache_key = src_rgba.cache_identity().map(|sid| {
                    (
                        sid,
                        0,
                        0,
                        w,
                        h,
                        raw_sigma.to_bits(),
                        edge_mode,
                        out_w,
                        out_h,
                    )
                });

                let (tex_prep, uv_rect) = if let Some(cached) =
                    cache_key.and_then(|ck| pipeline.blur_cache.get_mut(&ck))
                {
                    cached.last_used_frame = cur_frame;
                    let bg_idx = pipeline.direct_bind_groups.len();
                    pipeline
                        .direct_bind_groups
                        .push(cached.slot.bind_group.clone());
                    let bw = cached.slot.bucket_w;
                    let bh = cached.slot.bucket_h;
                    let uv = [
                        0.0,
                        0.0,
                        (cached.w as f32) / (bw as f32),
                        (cached.h as f32) / (bh as f32),
                    ];
                    (PreparedTex::Direct(bg_idx), uv)
                } else {
                    // Direct unbatched miss (e.g. standalone unit tests calling `prepare` directly).
                    let Some(src) = pipeline.resolve_pixel_source(
                        device,
                        queue,
                        src_rgba,
                        w,
                        h,
                        *is_srgb,
                        self.pin_key,
                    ) else {
                        return;
                    };
                    let (src_bw, src_bh) = src.bucket_dims();
                    let (stride_x, sigma_x, radius_x) = blur_axis_params(raw_sigma, w, out_w);
                    let (stride_y, sigma_y, radius_y) = blur_axis_params(raw_sigma, h, out_h);

                    let mid_h = pipeline.pool.acquire(
                        device,
                        &pipeline.texture_layout,
                        out_w,
                        out_h,
                        pipeline.format,
                    );
                    let src_uv_rect = [
                        0.0,
                        0.0,
                        (w as f32) / (src_bw as f32),
                        (h as f32) / (src_bh as f32),
                    ];
                    // Cascaded 2x2 box downsampling for ds in {2, 4, 8}.
                    let mut ds_steps: Vec<(PooledTextureHandle, usize, u32, u32)> = Vec::new();
                    if ds > 1 {
                        let mut rem_ds = ds;
                        let mut step_w = w;
                        let mut step_h = h;
                        let mut step_uv = src_uv_rect;
                        while rem_ds > 1 {
                            let next_w = if rem_ds == 2 {
                                out_w
                            } else {
                                step_w.div_ceil(2).max(1)
                            };
                            let next_h = if rem_ds == 2 {
                                out_h
                            } else {
                                step_h.div_ceil(2).max(1)
                            };
                            let ds_h = pipeline.pool.acquire(
                                device,
                                &pipeline.texture_layout,
                                next_w,
                                next_h,
                                pipeline.format,
                            );
                            let u_ds = GaussianBlurUniforms::box_downsample(step_uv, next_w, next_h);
                            let slot_ds = pipeline.acquire_uniform_slot(device);
                            queue.write_buffer(
                                &pipeline.uniform_pool[slot_ds].buffer,
                                0,
                                &u_ds.to_bytes(),
                            );
                            ds_steps.push((ds_h, slot_ds, next_w, next_h));
                            step_w = next_w;
                            step_h = next_h;
                            step_uv = [
                                0.0,
                                0.0,
                                (next_w as f32) / (ds_h.bucket_w as f32),
                                (next_h as f32) / (ds_h.bucket_h as f32),
                            ];
                            rem_ds /= 2;
                        }
                    }
                    #[allow(clippy::large_enum_variant)]
                    enum BlurOutTarget {
                        Cached(BlurCacheKey, BlurTexSlot),
                        Pooled(PooledTextureHandle),
                    }
                    let out_target = if let Some(ck) = cache_key {
                        BlurOutTarget::Cached(
                            ck,
                            pipeline.acquire_blur_output_slot(device, out_w, out_h),
                        )
                    } else {
                        BlurOutTarget::Pooled(pipeline.pool.acquire(
                            device,
                            &pipeline.texture_layout,
                            out_w,
                            out_h,
                            pipeline.format,
                        ))
                    };

                    let (h_uv_rect, h_step_u) = if let Some(&(ds_h, _, _, _)) = ds_steps.last() {
                        (
                            [
                                0.0,
                                0.0,
                                (out_w as f32) / (ds_h.bucket_w as f32),
                                (out_h as f32) / (ds_h.bucket_h as f32),
                            ],
                            stride_x / (ds_h.bucket_w as f32),
                        )
                    } else {
                        (src_uv_rect, stride_x / (src_bw as f32))
                    };
                    let u_h = GaussianBlurUniforms {
                        uv_rect: h_uv_rect,
                        step_uv: [h_step_u, 0.0],
                        sigma: sigma_x,
                        radius_px: radius_x,
                        tint_color: [1.0, 1.0, 1.0, 1.0],
                        tint_mode: false,
                        edge_mode,
                    };
                    let slot_h = pipeline.acquire_uniform_slot(device);
                    queue.write_buffer(&pipeline.uniform_pool[slot_h].buffer, 0, &u_h.to_bytes());

                    let u_v_pass = GaussianBlurUniforms {
                        uv_rect: [
                            0.0,
                            0.0,
                            (out_w as f32) / (mid_h.bucket_w as f32),
                            (out_h as f32) / (mid_h.bucket_h as f32),
                        ],
                        step_uv: [0.0, stride_y / (mid_h.bucket_h as f32)],
                        sigma: sigma_y,
                        radius_px: radius_y,
                        tint_color: [1.0, 1.0, 1.0, 1.0],
                        tint_mode: false,
                        edge_mode,
                    };
                    let slot_v_pass = pipeline.acquire_uniform_slot(device);
                    queue.write_buffer(
                        &pipeline.uniform_pool[slot_v_pass].buffer,
                        0,
                        &u_v_pass.to_bytes(),
                    );

                    let ds_resolved: Option<Vec<(_, _, u32, u32)>> =
                        ds_steps
                            .iter()
                            .map(|&(ds_h, slot_ds, sw, sh)| {
                                Some((
                                    pipeline.pool.get(ds_h)?,
                                    pipeline.uniform_pool.get(slot_ds)?,
                                    sw,
                                    sh,
                                ))
                            })
                            .collect();
                    let out_view = match &out_target {
                        BlurOutTarget::Cached(_, slot) => Some(&slot.view),
                        BlurOutTarget::Pooled(handle) => {
                            pipeline.pool.get(*handle).map(|t| &t.view)
                        }
                    };
                    if let (
                        Some(src_bg),
                        Some(mid_tex),
                        Some(out_view),
                        Some(u_slot_h),
                        Some(u_slot_v),
                        Some(ds_list),
                    ) = (
                        pipeline.resolved_bind_group(src),
                        pipeline.pool.get(mid_h),
                        out_view,
                        pipeline.uniform_pool.get(slot_h),
                        pipeline.uniform_pool.get(slot_v_pass),
                        ds_resolved,
                    ) {
                        {
                            let mut encoder =
                                device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                                    label: Some("iss::gpu gaussian blur H+V encoder"),
                                });
                            let mut h_src_bg = src_bg;
                            for (ds_tex, u_slot_ds, sw, sh) in ds_list {
                                {
                                    let mut pass =
                                        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                                            label: Some(
                                                "iss::gpu gaussian blur box-downsample pass",
                                            ),
                                            color_attachments: &[Some(
                                                wgpu::RenderPassColorAttachment {
                                                    view: &ds_tex.view,
                                                    depth_slice: None,
                                                    resolve_target: None,
                                                    ops: wgpu::Operations {
                                                        load: wgpu::LoadOp::Clear(
                                                            wgpu::Color::TRANSPARENT,
                                                        ),
                                                        store: wgpu::StoreOp::Store,
                                                    },
                                                },
                                            )],
                                            depth_stencil_attachment: None,
                                            timestamp_writes: None,
                                            occlusion_query_set: None,
                                        });
                                    pass.set_viewport(0.0, 0.0, sw as f32, sh as f32, 0.0, 1.0);
                                    pass.set_scissor_rect(0, 0, sw, sh);
                                    pass.set_pipeline(&pipeline.gaussian_blur_h_pipeline);
                                    pass.set_bind_group(0, &u_slot_ds.bg_linear, &[]);
                                    pass.set_bind_group(1, h_src_bg, &[]);
                                    pass.draw(0..6, 0..1);
                                }
                                h_src_bg = &ds_tex.bind_group;
                            }
                            {
                                let mut pass =
                                    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                                        label: Some("iss::gpu gaussian blur H pass"),
                                        color_attachments: &[Some(
                                            wgpu::RenderPassColorAttachment {
                                                view: &mid_tex.view,
                                                depth_slice: None,
                                                resolve_target: None,
                                                ops: wgpu::Operations {
                                                    load: wgpu::LoadOp::Clear(
                                                        wgpu::Color::TRANSPARENT,
                                                    ),
                                                    store: wgpu::StoreOp::Store,
                                                },
                                            },
                                        )],
                                        depth_stencil_attachment: None,
                                        timestamp_writes: None,
                                        occlusion_query_set: None,
                                    });
                                pass.set_viewport(0.0, 0.0, out_w as f32, out_h as f32, 0.0, 1.0);
                                pass.set_scissor_rect(0, 0, out_w, out_h);
                                pass.set_pipeline(&pipeline.gaussian_blur_h_pipeline);
                                pass.set_bind_group(0, &u_slot_h.bg_linear, &[]);
                                pass.set_bind_group(1, h_src_bg, &[]);
                                pass.draw(0..6, 0..1);
                            }
                            {
                                let mut pass =
                                    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                                        label: Some("iss::gpu gaussian blur V pass"),
                                        color_attachments: &[Some(
                                            wgpu::RenderPassColorAttachment {
                                                view: out_view,
                                                depth_slice: None,
                                                resolve_target: None,
                                                ops: wgpu::Operations {
                                                    load: wgpu::LoadOp::Clear(
                                                        wgpu::Color::TRANSPARENT,
                                                    ),
                                                    store: wgpu::StoreOp::Store,
                                                },
                                            },
                                        )],
                                        depth_stencil_attachment: None,
                                        timestamp_writes: None,
                                        occlusion_query_set: None,
                                    });
                                pass.set_viewport(0.0, 0.0, out_w as f32, out_h as f32, 0.0, 1.0);
                                pass.set_scissor_rect(0, 0, out_w, out_h);
                                pass.set_pipeline(&pipeline.gaussian_blur_h_pipeline);
                                pass.set_bind_group(0, &u_slot_v.bg_linear, &[]);
                                pass.set_bind_group(1, &mid_tex.bind_group, &[]);
                                pass.draw(0..6, 0..1);
                            }
                            queue.submit([encoder.finish()]);
                        }
                    }

                    match out_target {
                        BlurOutTarget::Cached(ck, out_slot) => {
                            let bg_idx = pipeline.direct_bind_groups.len();
                            pipeline
                                .direct_bind_groups
                                .push(out_slot.bind_group.clone());
                            let bw = out_slot.bucket_w;
                            let bh = out_slot.bucket_h;
                            let uv = [
                                0.0,
                                0.0,
                                (out_w as f32) / (bw as f32),
                                (out_h as f32) / (bh as f32),
                            ];
                            pipeline.insert_blur_cache(ck, out_slot, out_w, out_h);
                            (PreparedTex::Direct(bg_idx), uv)
                        }
                        BlurOutTarget::Pooled(handle) => {
                            let bw = handle.bucket_w;
                            let bh = handle.bucket_h;
                            let uv = [
                                0.0,
                                0.0,
                                (out_w as f32) / (bw as f32),
                                (out_h as f32) / (bh as f32),
                            ];
                            (PreparedTex::Pooled(handle), uv)
                        }
                    }
                };

                if !tint_mode {
                    let uniforms = BlitUniforms::textured(
                        uv_rect,
                        [0.0; 4],
                        [phys_w as f32, phys_h as f32],
                        1.0,
                        true,
                    );
                    let uniform_slot = pipeline.acquire_uniform_slot(device);
                    queue.write_buffer(
                        &pipeline.uniform_pool[uniform_slot].buffer,
                        0,
                        &uniforms.to_bytes(),
                    );
                    pipeline.prepared.insert(
                        self.id,
                        PreparedDraw {
                            uniform_slot,
                            texture: tex_prep,
                            kind: PreparedKind::Blit {
                                premultiplied: true,
                                nearest: false,
                            },
                        },
                    );
                } else {
                    // 1-tap tinted draw (radius = 0 -> 0 blur loop iterations, exact alpha tint).
                    let u_v = GaussianBlurUniforms {
                        uv_rect,
                        step_uv: [0.0, 0.0],
                        sigma: 0.05,
                        radius_px: 0.0,
                        tint_color,
                        tint_mode: true,
                        edge_mode,
                    };
                    let slot_v = pipeline.acquire_uniform_slot(device);
                    queue.write_buffer(&pipeline.uniform_pool[slot_v].buffer, 0, &u_v.to_bytes());
                    pipeline.prepared.insert(
                        self.id,
                        PreparedDraw {
                            uniform_slot: slot_v,
                            texture: tex_prep,
                            kind: PreparedKind::GaussianBlurV,
                        },
                    );
                }
            }
            GpuOp::FilterChain {
                src_rgba,
                width,
                height,
                is_srgb,
                src_region,
                crop_rect,
                blur_sigma,
                blur_edge_mode,
                color_matrix,
                staged_color_filter,
                drop_shadow,
                color_opacity,
                opacity,
                border_radius,
                mask_r8,
            } => {
                let w = (*width).max(1);
                let h = (*height).max(1);
                let [rx, ry, rw, rh] = match *src_region {
                    Some([x, y, rw, rh]) => [x.min(w), y.min(h), rw.max(1), rh.max(1)],
                    None => [0, 0, w, h],
                };
                let rx_end = rx.saturating_add(rw).min(w);
                let ry_end = ry.saturating_add(rh).min(h);
                let rw = rx_end.saturating_sub(rx).max(1);
                let rh = ry_end.saturating_sub(ry).max(1);

                // Optional separable 2-pass GPU Gaussian blur (`src` -> `mid_h` -> `blurred`),
                // with:
                // 1. Batched single-`CommandEncoder` execution across all dirty `FilterChain`s
                //    and `GaussianBlur`s in the frame (N cards -> 1 `vkQueueSubmit` instead of N!).
                // 2. Pooled, VRAM-bounded `blur_cache` reuse across warm frames (0 `queue.submit()`
                //    calls and 0 `CpuRgba` uploads on warm hits!).
                // 3. Automatic 2x/4x GPU downscaling for large blur radii (`sigma >= 4px`).
                let (active_src, active_uv_rect, active_is_srgb) = if *blur_sigma >= 0.15 {
                    let (out_w, out_h, ds) = compute_blur_downscale(rw, rh, *blur_sigma);
                    let cur_frame = pipeline.frame_index;
                    pipeline.drain_and_run_pending_blur_jobs(device, queue);

                    let cache_key = src_rgba.cache_identity().map(|sid| {
                        (
                            sid,
                            rx,
                            ry,
                            rw,
                            rh,
                            blur_sigma.to_bits(),
                            *blur_edge_mode,
                            out_w,
                            out_h,
                        )
                    });
                    if let Some(cached) =
                        cache_key.and_then(|ck| pipeline.blur_cache.get_mut(&ck))
                    {
                        cached.last_used_frame = cur_frame;
                        let bg_idx = pipeline.direct_bind_groups.len();
                        pipeline
                            .direct_bind_groups
                            .push(cached.slot.bind_group.clone());
                        let view_idx = pipeline.direct_views.len();
                        pipeline.direct_views.push(cached.slot.view.clone());
                        pipeline.direct_view_ids.push(cached.slot.view_id);
                        let bw = cached.slot.bucket_w;
                        let bh = cached.slot.bucket_h;
                        let tex_u_scale = (cached.w as f32) / (bw as f32);
                        let tex_v_scale = (cached.h as f32) / (bh as f32);
                        (
                            ResolvedSource::Direct {
                                bg_idx,
                                view_idx,
                                bucket_w: bw,
                                bucket_h: bh,
                                is_srgb: pipeline.format.is_srgb(),
                            },
                            [
                                crop_rect[0] * tex_u_scale,
                                crop_rect[1] * tex_v_scale,
                                crop_rect[2] * tex_u_scale,
                                crop_rect[3] * tex_v_scale,
                            ],
                            pipeline.format.is_srgb(),
                        )
                    } else {
                        // Direct unbatched fallback (used by standalone unit tests calling
                        // `Primitive::prepare` directly without `draw_gpu_filter_chain*`).
                        let Some(src) = pipeline.resolve_pixel_source(
                            device,
                            queue,
                            src_rgba,
                            w,
                            h,
                            *is_srgb,
                            self.pin_key,
                        ) else {
                            return;
                        };
                        let (src_bw, src_bh) = src.bucket_dims();
                        let (stride_x, sigma_x, radius_x) = blur_axis_params(*blur_sigma, rw, out_w);
                        let (stride_y, sigma_y, radius_y) = blur_axis_params(*blur_sigma, rh, out_h);

                        let mid_h = pipeline.pool.acquire(
                            device,
                            &pipeline.texture_layout,
                            out_w,
                            out_h,
                            pipeline.format,
                        );
                        let blurred = pipeline.pool.acquire(
                            device,
                            &pipeline.texture_layout,
                            out_w,
                            out_h,
                            pipeline.format,
                        );
                        let src_uv_rect = [
                            (rx as f32) / (src_bw as f32),
                            (ry as f32) / (src_bh as f32),
                            (rx.saturating_add(rw) as f32) / (src_bw as f32),
                            (ry.saturating_add(rh) as f32) / (src_bh as f32),
                        ];
                        let ds_pass = if ds > 1 {
                            let ds_h = pipeline.pool.acquire(
                                device,
                                &pipeline.texture_layout,
                                out_w,
                                out_h,
                                pipeline.format,
                            );
                            let u_ds =
                                GaussianBlurUniforms::box_downsample(src_uv_rect, out_w, out_h);
                            let slot_ds = pipeline.acquire_uniform_slot(device);
                            queue.write_buffer(
                                &pipeline.uniform_pool[slot_ds].buffer,
                                0,
                                &u_ds.to_bytes(),
                            );
                            Some((ds_h, slot_ds))
                        } else {
                            None
                        };

                        let (h_uv_rect, h_step_u) = if let Some((ds_h, _)) = ds_pass {
                            (
                                [
                                    0.0,
                                    0.0,
                                    (out_w as f32) / (ds_h.bucket_w as f32),
                                    (out_h as f32) / (ds_h.bucket_h as f32),
                                ],
                                stride_x / (ds_h.bucket_w as f32),
                            )
                        } else {
                            (src_uv_rect, stride_x / (src_bw as f32))
                        };
                        let u_h = GaussianBlurUniforms {
                            uv_rect: h_uv_rect,
                            step_uv: [h_step_u, 0.0],
                            sigma: sigma_x,
                            radius_px: radius_x,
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
                                (out_w as f32) / (mid_h.bucket_w as f32),
                                (out_h as f32) / (mid_h.bucket_h as f32),
                            ],
                            step_uv: [0.0, stride_y / (mid_h.bucket_h as f32)],
                            sigma: sigma_y,
                            radius_px: radius_y,
                            tint_color: [1.0, 1.0, 1.0, 1.0],
                            tint_mode: false,
                            edge_mode: *blur_edge_mode,
                        };
                        let slot_v = pipeline.acquire_uniform_slot(device);
                        queue.write_buffer(&pipeline.uniform_pool[slot_v].buffer, 0, &u_v.to_bytes());

                        let ds_resolved = ds_pass.and_then(|(ds_h, slot_ds)| {
                            Some((pipeline.pool.get(ds_h)?, pipeline.uniform_pool.get(slot_ds)?))
                        });
                        if let (
                            Some(src_bg),
                            Some(mid_tex),
                            Some(blur_tex),
                            Some(u_slot_h),
                            Some(u_slot_v),
                        ) = (
                            pipeline.resolved_bind_group(src),
                            pipeline.pool.get(mid_h),
                            pipeline.pool.get(blurred),
                            pipeline.uniform_pool.get(slot_h),
                            pipeline.uniform_pool.get(slot_v),
                        )
                            && (ds_pass.is_none() || ds_resolved.is_some()) {
                                let mut encoder =
                                    device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                                        label: Some("iss::gpu filter_chain H+V blur encoder"),
                                    });
                                let h_src_bg = if let Some((ds_tex, u_slot_ds)) = ds_resolved {
                                    {
                                        let mut pass = encoder.begin_render_pass(
                                            &wgpu::RenderPassDescriptor {
                                                label: Some(
                                                    "iss::gpu filter_chain box-downsample pass",
                                                ),
                                                color_attachments: &[Some(
                                                    wgpu::RenderPassColorAttachment {
                                                        view: &ds_tex.view,
                                                        depth_slice: None,
                                                        resolve_target: None,
                                                        ops: wgpu::Operations {
                                                            load: wgpu::LoadOp::Clear(
                                                                wgpu::Color::TRANSPARENT,
                                                            ),
                                                            store: wgpu::StoreOp::Store,
                                                        },
                                                    },
                                                )],
                                                depth_stencil_attachment: None,
                                                timestamp_writes: None,
                                                occlusion_query_set: None,
                                            },
                                        );
                                        pass.set_viewport(
                                            0.0,
                                            0.0,
                                            out_w as f32,
                                            out_h as f32,
                                            0.0,
                                            1.0,
                                        );
                                        pass.set_scissor_rect(0, 0, out_w, out_h);
                                        pass.set_pipeline(&pipeline.gaussian_blur_h_pipeline);
                                        pass.set_bind_group(0, &u_slot_ds.bg_linear, &[]);
                                        pass.set_bind_group(1, src_bg, &[]);
                                        pass.draw(0..6, 0..1);
                                    }
                                    &ds_tex.bind_group
                                } else {
                                    src_bg
                                };
                                {
                                    let mut pass =
                                        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                                            label: Some("iss::gpu filter_chain blur H pass"),
                                            color_attachments: &[Some(
                                                wgpu::RenderPassColorAttachment {
                                                    view: &mid_tex.view,
                                                    depth_slice: None,
                                                    resolve_target: None,
                                                    ops: wgpu::Operations {
                                                        load: wgpu::LoadOp::Clear(
                                                            wgpu::Color::TRANSPARENT,
                                                        ),
                                                        store: wgpu::StoreOp::Store,
                                                    },
                                                },
                                            )],
                                            depth_stencil_attachment: None,
                                            timestamp_writes: None,
                                            occlusion_query_set: None,
                                        });
                                    pass.set_viewport(
                                        0.0,
                                        0.0,
                                        out_w as f32,
                                        out_h as f32,
                                        0.0,
                                        1.0,
                                    );
                                    pass.set_scissor_rect(0, 0, out_w, out_h);
                                    pass.set_pipeline(&pipeline.gaussian_blur_h_pipeline);
                                    pass.set_bind_group(0, &u_slot_h.bg_linear, &[]);
                                    pass.set_bind_group(1, h_src_bg, &[]);
                                    pass.draw(0..6, 0..1);
                                }
                                {
                                    let mut pass =
                                        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                                            label: Some("iss::gpu filter_chain blur V pass"),
                                            color_attachments: &[Some(
                                                wgpu::RenderPassColorAttachment {
                                                    view: &blur_tex.view,
                                                    depth_slice: None,
                                                    resolve_target: None,
                                                    ops: wgpu::Operations {
                                                        load: wgpu::LoadOp::Clear(
                                                            wgpu::Color::TRANSPARENT,
                                                        ),
                                                        store: wgpu::StoreOp::Store,
                                                    },
                                                },
                                            )],
                                            depth_stencil_attachment: None,
                                            timestamp_writes: None,
                                            occlusion_query_set: None,
                                        });
                                    pass.set_viewport(
                                        0.0,
                                        0.0,
                                        out_w as f32,
                                        out_h as f32,
                                        0.0,
                                        1.0,
                                    );
                                    pass.set_scissor_rect(0, 0, out_w, out_h);
                                    pass.set_pipeline(&pipeline.gaussian_blur_h_pipeline);
                                    pass.set_bind_group(0, &u_slot_v.bg_linear, &[]);
                                    pass.set_bind_group(1, &mid_tex.bind_group, &[]);
                                    pass.draw(0..6, 0..1);
                                }
                                queue.submit([encoder.finish()]);
                            }
                        let tex_u_scale = (out_w as f32) / (blurred.bucket_w as f32);
                        let tex_v_scale = (out_h as f32) / (blurred.bucket_h as f32);
                        (
                            ResolvedSource::Pooled {
                                handle: blurred,
                                is_srgb: pipeline.format.is_srgb(),
                            },
                            [
                                crop_rect[0] * tex_u_scale,
                                crop_rect[1] * tex_v_scale,
                                crop_rect[2] * tex_u_scale,
                                crop_rect[3] * tex_v_scale,
                            ],
                            pipeline.format.is_srgb(),
                        )
                    }
                } else {
                    let Some(src) = pipeline.resolve_pixel_source(
                        device,
                        queue,
                        src_rgba,
                        w,
                        h,
                        *is_srgb,
                        self.pin_key,
                    ) else {
                        return;
                    };
                    let (src_bw, src_bh) = src.bucket_dims();
                    let u0 = ((rx as f32) + crop_rect[0] * (rw as f32)) / (src_bw as f32);
                    let v0 = ((ry as f32) + crop_rect[1] * (rh as f32)) / (src_bh as f32);
                    let u1 = ((rx as f32) + crop_rect[2] * (rw as f32)) / (src_bw as f32);
                    let v1 = ((ry as f32) + crop_rect[3] * (rh as f32)) / (src_bh as f32);
                    (src, [u0, v0, u1, v1], src.is_srgb())
                };

                // Optional `drop-shadow(...)` composited AFTER element blur & color filter and
                // BEFORE `mask-*` + `opacity-*` (W3C Filter Effects Level 1 / Chrome / tiny-skia):
                // 1) H+V Gaussian blur of `active_src` alpha silhouette with shift `(dx, dy)` + tint -> `comp_tex`
                // 2) Premultiplied SourceOver composite of color-filtered `active_src` onto `comp_tex`
                // 3) Final draw pass applies `mask-*`, SDF clip, and `opacity-*` to the combined group.
                let (
                    final_src,
                    final_uv_rect,
                    final_is_srgb,
                    final_color_matrix,
                    final_staged,
                    final_color_opacity,
                ) = if let Some(ds) = *drop_shadow {
                    let ds_sigma = ds.blur_sigma_phys.max(0.0);
                    let (ds_out_w, ds_out_h, ds_factor) = if ds_sigma > 0.15 {
                        compute_blur_downscale(rw, rh, ds_sigma)
                    } else {
                        (rw, rh, 1)
                    };
                    let (
                        ds_stride_x,
                        ds_sigma_x,
                        ds_radius_x,
                        ds_stride_y,
                        ds_sigma_y,
                        ds_radius_y,
                    ) = if ds_sigma <= 0.15 {
                        (1.0, 0.05, 0.0, 1.0, 0.05, 0.0)
                    } else {
                        let (sx, sigx, rx) = blur_axis_params(ds_sigma, rw, ds_out_w);
                        let (sy, sigy, ry) = blur_axis_params(ds_sigma, rh, ds_out_h);
                        (sx, sigx, rx, sy, sigy, ry)
                    };

                    let mid_ds = pipeline.pool.acquire(
                        device,
                        &pipeline.texture_layout,
                        ds_out_w,
                        ds_out_h,
                        pipeline.format,
                    );
                    let comp_tex = pipeline.pool.acquire(
                        device,
                        &pipeline.texture_layout,
                        rw,
                        rh,
                        pipeline.format,
                    );
                    let tint_color = if pipeline.format.is_srgb() {
                        [
                            srgb_to_linear_ch(ds.color_srgb[0]),
                            srgb_to_linear_ch(ds.color_srgb[1]),
                            srgb_to_linear_ch(ds.color_srgb[2]),
                            ds.color_srgb[3],
                        ]
                    } else {
                        ds.color_srgb
                    };
                    let ds_down_pass = if ds_factor > 1 {
                        let ds_h = pipeline.pool.acquire(
                            device,
                            &pipeline.texture_layout,
                            ds_out_w,
                            ds_out_h,
                            pipeline.format,
                        );
                        let u_ds_down = GaussianBlurUniforms::box_downsample(
                            active_uv_rect,
                            ds_out_w,
                            ds_out_h,
                        );
                        let slot_ds_down = pipeline.acquire_uniform_slot(device);
                        queue.write_buffer(
                            &pipeline.uniform_pool[slot_ds_down].buffer,
                            0,
                            &u_ds_down.to_bytes(),
                        );
                        let u_ds_up = GaussianBlurUniforms {
                            uv_rect: [
                                0.0,
                                0.0,
                                (ds_out_w as f32) / (ds_h.bucket_w as f32),
                                (ds_out_h as f32) / (ds_h.bucket_h as f32),
                            ],
                            step_uv: [0.0, 0.0],
                            sigma: 0.05,
                            radius_px: 0.0,
                            tint_color,
                            tint_mode: true,
                            edge_mode: 0,
                        };
                        let ds_shift_u = (ds.dx_phys / (rw as f32))
                            * ((ds_out_w as f32) / (ds_h.bucket_w as f32));
                        let ds_shift_v = (ds.dy_phys / (rh as f32))
                            * ((ds_out_h as f32) / (ds_h.bucket_h as f32));
                        let slot_ds_up = pipeline.acquire_uniform_slot(device);
                        queue.write_buffer(
                            &pipeline.uniform_pool[slot_ds_up].buffer,
                            0,
                            &u_ds_up.to_bytes_shifted([ds_shift_u, ds_shift_v]),
                        );
                        Some((ds_h, slot_ds_down, slot_ds_up))
                    } else {
                        None
                    };

                    let (ds_h_uv_rect, ds_h_step_u) = if let Some((ds_h, _, _)) = ds_down_pass {
                        (
                            [
                                0.0,
                                0.0,
                                (ds_out_w as f32) / (ds_h.bucket_w as f32),
                                (ds_out_h as f32) / (ds_h.bucket_h as f32),
                            ],
                            ds_stride_x / (ds_h.bucket_w as f32),
                        )
                    } else {
                        let du_per_px = (active_uv_rect[2] - active_uv_rect[0]) / (rw as f32);
                        (active_uv_rect, ds_stride_x * du_per_px)
                    };

                    let u_ds_h = GaussianBlurUniforms {
                        uv_rect: ds_h_uv_rect,
                        step_uv: [ds_h_step_u, 0.0],
                        sigma: ds_sigma_x,
                        radius_px: ds_radius_x,
                        tint_color: [1.0, 1.0, 1.0, 1.0],
                        tint_mode: false,
                        edge_mode: 0,
                    };
                    let slot_ds_h = pipeline.acquire_uniform_slot(device);
                    queue.write_buffer(
                        &pipeline.uniform_pool[slot_ds_h].buffer,
                        0,
                        &u_ds_h.to_bytes(),
                    );

                    let slot_ds_v = pipeline.acquire_uniform_slot(device);
                    if ds_down_pass.is_some() {
                        // When downscaled, run Pass 2a strictly at `ds_out_w x ds_out_h` so V blur
                        // stays texel-center aligned (preserving exact bilinear tap-halving), then
                        // apply shift + tint during Pass 2b bilinear upsample into `comp_tex`.
                        let u_ds_v = GaussianBlurUniforms {
                            uv_rect: [
                                0.0,
                                0.0,
                                (ds_out_w as f32) / (mid_ds.bucket_w as f32),
                                (ds_out_h as f32) / (mid_ds.bucket_h as f32),
                            ],
                            step_uv: [0.0, ds_stride_y / (mid_ds.bucket_h as f32)],
                            sigma: ds_sigma_y,
                            radius_px: ds_radius_y,
                            tint_color: [1.0, 1.0, 1.0, 1.0],
                            tint_mode: false,
                            edge_mode: 0,
                        };
                        queue.write_buffer(
                            &pipeline.uniform_pool[slot_ds_v].buffer,
                            0,
                            &u_ds_v.to_bytes(),
                        );
                    } else {
                        let u_ds_v = GaussianBlurUniforms {
                            uv_rect: [
                                0.0,
                                0.0,
                                (ds_out_w as f32) / (mid_ds.bucket_w as f32),
                                (ds_out_h as f32) / (mid_ds.bucket_h as f32),
                            ],
                            step_uv: [0.0, ds_stride_y / (mid_ds.bucket_h as f32)],
                            sigma: ds_sigma_y,
                            radius_px: ds_radius_y,
                            tint_color,
                            tint_mode: true,
                            edge_mode: 0,
                        };
                        let ds_shift_u = (ds.dx_phys / (rw as f32))
                            * ((ds_out_w as f32) / (mid_ds.bucket_w as f32));
                        let ds_shift_v = (ds.dy_phys / (rh as f32))
                            * ((ds_out_h as f32) / (mid_ds.bucket_h as f32));
                        queue.write_buffer(
                            &pipeline.uniform_pool[slot_ds_v].buffer,
                            0,
                            &u_ds_v.to_bytes_shifted([ds_shift_u, ds_shift_v]),
                        );
                    }

                    let u_fg = ColorFilterUniforms {
                        color_matrix: *color_matrix,
                        uv_rect: active_uv_rect,
                        border_radius: [0.0; 4],
                        phys_size: [rw as f32, rh as f32],
                        opacity: 1.0,
                        color_opacity: *color_opacity,
                        src_is_srgb: active_is_srgb,
                        target_is_srgb: pipeline.format.is_srgb(),
                        has_mask: false,
                        mask_uv_max: [1.0, 1.0],
                    };
                    let slot_fg = pipeline.acquire_color_filter_uniform_slot(device);
                    queue.write_buffer(
                        &pipeline.color_filter_uniform_pool[slot_fg].buffer,
                        0,
                        &u_fg.to_bytes_with_mode(*staged_color_filter),
                    );

                    let ds_down_resolved = ds_down_pass.and_then(|(ds_h, slot_ds_down, slot_ds_up)| {
                        Some((
                            pipeline.pool.get(ds_h)?,
                            pipeline.uniform_pool.get(slot_ds_down)?,
                            pipeline.uniform_pool.get(slot_ds_up)?,
                        ))
                    });
                    if let (
                        Some(src_bg),
                        Some(src_view),
                        Some(mid_tex),
                        Some(comp_t),
                        Some(u_slot_h),
                        Some(u_slot_v),
                        Some(u_slot_fg),
                    ) = (
                        pipeline.resolved_bind_group(active_src),
                        pipeline.resolved_view(active_src),
                        pipeline.pool.get(mid_ds),
                        pipeline.pool.get(comp_tex),
                        pipeline.uniform_pool.get(slot_ds_h),
                        pipeline.uniform_pool.get(slot_ds_v),
                        pipeline.color_filter_uniform_pool.get(slot_fg),
                    )
                        && (ds_down_pass.is_none() || ds_down_resolved.is_some()) {
                            let fg_dual_bg =
                                device.create_bind_group(&wgpu::BindGroupDescriptor {
                                    label: Some("iss::gpu drop_shadow fg dual bind group"),
                                    layout: &pipeline.dual_texture_layout,
                                    entries: &[
                                        wgpu::BindGroupEntry {
                                            binding: 0,
                                            resource: wgpu::BindingResource::TextureView(src_view),
                                        },
                                        wgpu::BindGroupEntry {
                                            binding: 1,
                                            resource: wgpu::BindingResource::TextureView(
                                                &pipeline.fallback_white_view,
                                            ),
                                        },
                                    ],
                                });

                            let mut encoder =
                                device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                                    label: Some(
                                        "iss::gpu filter_chain drop_shadow composite encoder",
                                    ),
                                });
                            // Optional Pass 0: box-downsample before large drop-shadow blur
                            let ds_h_src_bg =
                                if let Some((ds_tex, u_slot_down, _)) = ds_down_resolved {
                                    {
                                        let mut pass = encoder.begin_render_pass(
                                            &wgpu::RenderPassDescriptor {
                                                label: Some(
                                                    "iss::gpu drop_shadow box-downsample pass",
                                                ),
                                                color_attachments: &[Some(
                                                    wgpu::RenderPassColorAttachment {
                                                        view: &ds_tex.view,
                                                        depth_slice: None,
                                                        resolve_target: None,
                                                        ops: wgpu::Operations {
                                                            load: wgpu::LoadOp::Clear(
                                                                wgpu::Color::TRANSPARENT,
                                                            ),
                                                            store: wgpu::StoreOp::Store,
                                                        },
                                                    },
                                                )],
                                                depth_stencil_attachment: None,
                                                timestamp_writes: None,
                                                occlusion_query_set: None,
                                            },
                                        );
                                        pass.set_viewport(
                                            0.0,
                                            0.0,
                                            ds_out_w as f32,
                                            ds_out_h as f32,
                                            0.0,
                                            1.0,
                                        );
                                        pass.set_scissor_rect(0, 0, ds_out_w, ds_out_h);
                                        pass.set_pipeline(&pipeline.gaussian_blur_h_pipeline);
                                        pass.set_bind_group(0, &u_slot_down.bg_linear, &[]);
                                        pass.set_bind_group(1, src_bg, &[]);
                                        pass.draw(0..6, 0..1);
                                    }
                                    &ds_tex.bind_group
                                } else {
                                    src_bg
                                };
                            // Pass 1: horizontal shadow silhouette blur -> mid_ds
                            {
                                let mut pass =
                                    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                                        label: Some("iss::gpu drop_shadow blur H pass"),
                                        color_attachments: &[Some(
                                            wgpu::RenderPassColorAttachment {
                                                view: &mid_tex.view,
                                                depth_slice: None,
                                                resolve_target: None,
                                                ops: wgpu::Operations {
                                                    load: wgpu::LoadOp::Clear(
                                                        wgpu::Color::TRANSPARENT,
                                                    ),
                                                    store: wgpu::StoreOp::Store,
                                                },
                                            },
                                        )],
                                        depth_stencil_attachment: None,
                                        timestamp_writes: None,
                                        occlusion_query_set: None,
                                    });
                                pass.set_viewport(
                                    0.0,
                                    0.0,
                                    ds_out_w as f32,
                                    ds_out_h as f32,
                                    0.0,
                                    1.0,
                                );
                                pass.set_scissor_rect(0, 0, ds_out_w, ds_out_h);
                                pass.set_pipeline(&pipeline.gaussian_blur_h_pipeline);
                                pass.set_bind_group(0, &u_slot_h.bg_linear, &[]);
                                pass.set_bind_group(1, ds_h_src_bg, &[]);
                                pass.draw(0..6, 0..1);
                            }
                            // Pass 2: vertical shadow blur (+ shift + tint -> comp_tex)
                            if let Some((ds_tex, _, u_slot_up)) = ds_down_resolved {
                                // Pass 2a: texel-aligned vertical blur at ds_out_w x ds_out_h -> ds_tex
                                {
                                    let mut pass =
                                        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                                            label: Some("iss::gpu drop_shadow blur V ds pass"),
                                            color_attachments: &[Some(
                                                wgpu::RenderPassColorAttachment {
                                                    view: &ds_tex.view,
                                                    depth_slice: None,
                                                    resolve_target: None,
                                                    ops: wgpu::Operations {
                                                        load: wgpu::LoadOp::Clear(
                                                            wgpu::Color::TRANSPARENT,
                                                        ),
                                                        store: wgpu::StoreOp::Store,
                                                    },
                                                },
                                            )],
                                            depth_stencil_attachment: None,
                                            timestamp_writes: None,
                                            occlusion_query_set: None,
                                        });
                                    pass.set_viewport(
                                        0.0,
                                        0.0,
                                        ds_out_w as f32,
                                        ds_out_h as f32,
                                        0.0,
                                        1.0,
                                    );
                                    pass.set_scissor_rect(0, 0, ds_out_w, ds_out_h);
                                    pass.set_pipeline(&pipeline.gaussian_blur_h_pipeline);
                                    pass.set_bind_group(0, &u_slot_v.bg_linear, &[]);
                                    pass.set_bind_group(1, &mid_tex.bind_group, &[]);
                                    pass.draw(0..6, 0..1);
                                }
                                // Pass 2b: 1-tap bilinear upsample + shift + tint -> comp_tex
                                {
                                    let mut pass =
                                        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                                            label: Some("iss::gpu drop_shadow upsample tint pass"),
                                            color_attachments: &[Some(
                                                wgpu::RenderPassColorAttachment {
                                                    view: &comp_t.view,
                                                    depth_slice: None,
                                                    resolve_target: None,
                                                    ops: wgpu::Operations {
                                                        load: wgpu::LoadOp::Clear(
                                                            wgpu::Color::TRANSPARENT,
                                                        ),
                                                        store: wgpu::StoreOp::Store,
                                                    },
                                                },
                                            )],
                                            depth_stencil_attachment: None,
                                            timestamp_writes: None,
                                            occlusion_query_set: None,
                                        });
                                    pass.set_viewport(0.0, 0.0, rw as f32, rh as f32, 0.0, 1.0);
                                    pass.set_scissor_rect(0, 0, rw, rh);
                                    pass.set_pipeline(&pipeline.gaussian_blur_h_pipeline);
                                    pass.set_bind_group(0, &u_slot_up.bg_linear, &[]);
                                    pass.set_bind_group(1, &ds_tex.bind_group, &[]);
                                    pass.draw(0..6, 0..1);
                                }
                            } else {
                                let mut pass =
                                    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                                        label: Some("iss::gpu drop_shadow blur V pass"),
                                        color_attachments: &[Some(
                                            wgpu::RenderPassColorAttachment {
                                                view: &comp_t.view,
                                                depth_slice: None,
                                                resolve_target: None,
                                                ops: wgpu::Operations {
                                                    load: wgpu::LoadOp::Clear(
                                                        wgpu::Color::TRANSPARENT,
                                                    ),
                                                    store: wgpu::StoreOp::Store,
                                                },
                                            },
                                        )],
                                        depth_stencil_attachment: None,
                                        timestamp_writes: None,
                                        occlusion_query_set: None,
                                    });
                                pass.set_viewport(0.0, 0.0, rw as f32, rh as f32, 0.0, 1.0);
                                pass.set_scissor_rect(0, 0, rw, rh);
                                pass.set_pipeline(&pipeline.gaussian_blur_h_pipeline);
                                pass.set_bind_group(0, &u_slot_v.bg_linear, &[]);
                                pass.set_bind_group(1, &mid_tex.bind_group, &[]);
                                pass.draw(0..6, 0..1);
                            }
                            // Pass 3: SourceOver composite of color-filtered foreground onto comp_tex
                            {
                                let mut pass =
                                    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                                        label: Some("iss::gpu drop_shadow fg SourceOver pass"),
                                        color_attachments: &[Some(
                                            wgpu::RenderPassColorAttachment {
                                                view: &comp_t.view,
                                                depth_slice: None,
                                                resolve_target: None,
                                                ops: wgpu::Operations {
                                                    load: wgpu::LoadOp::Load,
                                                    store: wgpu::StoreOp::Store,
                                                },
                                            },
                                        )],
                                        depth_stencil_attachment: None,
                                        timestamp_writes: None,
                                        occlusion_query_set: None,
                                    });
                                pass.set_viewport(0.0, 0.0, rw as f32, rh as f32, 0.0, 1.0);
                                pass.set_scissor_rect(0, 0, rw, rh);
                                pass.set_pipeline(&pipeline.color_filter_pipeline);
                                pass.set_bind_group(0, &u_slot_fg.bg_linear, &[]);
                                pass.set_bind_group(1, &fg_dual_bg, &[]);
                                pass.draw(0..6, 0..1);
                            }
                            queue.submit([encoder.finish()]);
                        }
                    (
                        ResolvedSource::Pooled {
                            handle: comp_tex,
                            is_srgb: pipeline.format.is_srgb(),
                        },
                        [
                            0.0,
                            0.0,
                            (rw as f32) / (comp_tex.bucket_w as f32),
                            (rh as f32) / (comp_tex.bucket_h as f32),
                        ],
                        pipeline.format.is_srgb(),
                        ColorFilterUniforms::IDENTITY_MATRIX,
                        false,
                        1.0,
                    )
                } else {
                    (
                        active_src,
                        active_uv_rect,
                        active_is_srgb,
                        *color_matrix,
                        *staged_color_filter,
                        *color_opacity,
                    )
                };

                // Fast path: identity color filter without mask (plain `backdrop-blur-*`,
                // `blur-*`, and Pass 4 of `drop-shadow`) routes directly to `blit_premul_pipeline`
                // with 0 `pow()` calls, 0 `create_bind_group` calls, and a 64B uniform.
                let scaled_radii = border_radius.scale(eff_scale).to_array();
                let mask_info = mask_r8
                    .as_ref()
                    .and_then(|mask_bytes| pipeline.resolve_mask_r8(device, queue, mask_bytes, rw, rh));
                if mask_info.is_none()
                    && final_is_srgb == pipeline.format.is_srgb()
                    && is_identity_color_filter(&final_color_matrix, final_staged)
                {
                    let combined_opacity = (*opacity * final_color_opacity).clamp(0.0, 1.0);
                    let blit_uniforms = BlitUniforms::textured(
                        final_uv_rect,
                        scaled_radii,
                        [phys_w as f32, phys_h as f32],
                        combined_opacity,
                        true,
                    );
                    let uniform_slot = pipeline.acquire_uniform_slot(device);
                    queue.write_buffer(
                        &pipeline.uniform_pool[uniform_slot].buffer,
                        0,
                        &blit_uniforms.to_bytes(),
                    );
                    pipeline.prepared.insert(
                        self.id,
                        PreparedDraw {
                            uniform_slot,
                            texture: final_src.to_prepared_tex(),
                            kind: PreparedKind::Blit {
                                premultiplied: true,
                                nearest: false,
                            },
                        },
                    );
                    return;
                }

                let (has_mask, mask_uv_max, mask_vidx, mask_view_id) = match mask_info {
                    Some((vidx, mbw, mbh)) => (
                        true,
                        [(rw as f32) / (mbw as f32), (rh as f32) / (mbh as f32)],
                        Some(vidx),
                        pipeline
                            .direct_view_ids
                            .get(vidx)
                            .copied()
                            .unwrap_or(0),
                    ),
                    None => (false, [1.0, 1.0], None, FALLBACK_WHITE_VIEW_ID),
                };
                let bg_key = (0u8, pipeline.resolved_view_id(final_src), mask_view_id);
                let dual_bg_idx = if let Some(hit) = pipeline.lookup_cached_dual_bg(bg_key) {
                    hit
                } else {
                    let Some(active_view) = pipeline.resolved_view(final_src) else {
                        return;
                    };
                    let mask_view = mask_vidx
                        .and_then(|vidx| pipeline.direct_views.get(vidx))
                        .unwrap_or(&pipeline.fallback_white_view);
                    let dual_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("iss::gpu color filter dual texture bind group"),
                        layout: &pipeline.dual_texture_layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(active_view),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(mask_view),
                            },
                        ],
                    });
                    pipeline.push_and_cache_dual_bg(bg_key, dual_bg)
                };

                let uniforms = ColorFilterUniforms {
                    color_matrix: final_color_matrix,
                    uv_rect: final_uv_rect,
                    border_radius: scaled_radii,
                    phys_size: [phys_w as f32, phys_h as f32],
                    opacity: *opacity,
                    color_opacity: final_color_opacity,
                    src_is_srgb: final_is_srgb,
                    target_is_srgb: pipeline.format.is_srgb(),
                    has_mask,
                    mask_uv_max,
                };
                let uniform_slot = pipeline.acquire_color_filter_uniform_slot(device);
                queue.write_buffer(
                    &pipeline.color_filter_uniform_pool[uniform_slot].buffer,
                    0,
                    &uniforms.to_bytes_with_mode(final_staged),
                );
                pipeline.prepared.insert(
                    self.id,
                    PreparedDraw {
                        uniform_slot,
                        texture: PreparedTex::None,
                        kind: PreparedKind::ColorFilter { dual_bg_idx },
                    },
                );
            }
            GpuOp::OrderedFilterChain {
                src_rgba,
                width,
                height,
                is_srgb,
                src_region,
                crop_rect,
                blur_edge_mode,
                passes,
                scale_factor,
                opacity,
                border_radius,
                mask_r8,
                clip_sdf_kind,
                clip_sdf_params,
                parent_rounded_clip,
            } => {
                pipeline.drain_and_run_pending_ordered_jobs(device, queue);

                let plan = compute_ordered_filter_plan(
                    src_rgba,
                    *width,
                    *height,
                    *is_srgb,
                    *src_region,
                    *blur_edge_mode,
                    passes,
                    *scale_factor,
                    *parent_rounded_clip,
                );
                let rw = plan.rw;
                let rh = plan.rh;
                let fused_terminal_ops = plan.fused_terminal_ops;
                let cur_frame = pipeline.frame_index;

                let (cur_src, cur_uv, cur_is_srgb) = if let Some(cached) =
                    plan.cache_key.and_then(|ck| pipeline.ordered_blur_cache.get_mut(&ck))
                {
                    if cached.just_created {
                        cached.just_created = false;
                    } else {
                        ORDERED_FILTER_CACHE_HITS.fetch_add(1, Ordering::Relaxed);
                    }
                    cached.last_used_frame = cur_frame;
                    let bg_idx = pipeline.direct_bind_groups.len();
                    pipeline
                        .direct_bind_groups
                        .push(cached.slot.bind_group.clone());
                    let view_idx = pipeline.direct_views.len();
                    pipeline.direct_views.push(cached.slot.view.clone());
                    pipeline.direct_view_ids.push(cached.slot.view_id);
                    let bw = cached.slot.bucket_w;
                    let bh = cached.slot.bucket_h;
                    (
                        ResolvedSource::Direct {
                            bg_idx,
                            view_idx,
                            bucket_w: bw,
                            bucket_h: bh,
                            is_srgb: false,
                        },
                        [
                            0.0,
                            0.0,
                            (cached.w as f32) / (bw as f32),
                            (cached.h as f32) / (bh as f32),
                        ],
                        false,
                    )
                } else {
                    let mut encoder_opt: Option<wgpu::CommandEncoder> = None;
                    let Some((src, uv, _cw, _ch, srgb)) =
                        pipeline.encode_ordered_filter_offscreen_stages(
                            device,
                            queue,
                            &mut encoder_opt,
                            src_rgba,
                            plan.w,
                            plan.h,
                            *is_srgb,
                            plan.rx,
                            plan.ry,
                            plan.rw,
                            plan.rh,
                            *blur_edge_mode,
                            passes,
                            *scale_factor,
                            *parent_rounded_clip,
                            self.pin_key,
                            plan.offscreen_steps,
                            plan.cache_key.map(|ck| (ck, false)),
                        )
                    else {
                        return;
                    };
                    if let Some(enc) = encoder_opt {
                        ORDERED_FILTER_SUBMITS.fetch_add(1, Ordering::Relaxed);
                        queue.submit([enc.finish()]);
                    }
                    (src, uv, srgb)
                };

                let sf = viewport.scale_factor();
                let phys_w = (bounds.width * sf).round().max(1.0) as u32;
                let phys_h = (bounds.height * sf).round().max(1.0) as u32;
                let mask_info = mask_r8
                    .as_ref()
                    .and_then(|m| pipeline.resolve_mask_r8(device, queue, m, rw, rh));
                let (has_mask, mask_uv_max, mask_vidx, mask_view_id) = match mask_info {
                    Some((vidx, mbw, mbh)) => (
                        true,
                        [(rw as f32) / (mbw as f32), (rh as f32) / (mbh as f32)],
                        Some(vidx),
                        pipeline
                            .direct_view_ids
                            .get(vidx)
                            .copied()
                            .unwrap_or(0),
                    ),
                    None => (false, [1.0, 1.0], None, FALLBACK_WHITE_VIEW_ID),
                };
                let bg_key = (0u8, pipeline.resolved_view_id(cur_src), mask_view_id);
                let dual_bg_idx = if let Some(hit) = pipeline.lookup_cached_dual_bg(bg_key) {
                    hit
                } else {
                    let Some(final_view) = pipeline.resolved_view(cur_src) else {
                        return;
                    };
                    let mask_view = mask_vidx
                        .and_then(|vidx| pipeline.direct_views.get(vidx))
                        .unwrap_or(&pipeline.fallback_white_view);
                    let dual_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("iss::gpu ordered filter terminal dual bg"),
                        layout: &pipeline.dual_texture_layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(final_view),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(mask_view),
                            },
                        ],
                    });
                    pipeline.push_and_cache_dual_bg(bg_key, dual_bg)
                };

                // Apply `crop_rect` inside `cur_uv` (maps expanded 3*sigma capture to element box).
                let final_uv = [
                    cur_uv[0] + (cur_uv[2] - cur_uv[0]) * crop_rect[0],
                    cur_uv[1] + (cur_uv[3] - cur_uv[1]) * crop_rect[1],
                    cur_uv[0] + (cur_uv[2] - cur_uv[0]) * crop_rect[2],
                    cur_uv[1] + (cur_uv[3] - cur_uv[1]) * crop_rect[3],
                ];
                let sdf_vec = if *clip_sdf_kind != 0 {
                    [
                        clip_sdf_params[0] * sf,
                        clip_sdf_params[1] * sf,
                        clip_sdf_params[2] * sf,
                        clip_sdf_params[3] * sf,
                    ]
                } else {
                    border_radius.scale(sf).to_array()
                };
                let u_bytes = ColorFilterUniforms::pack_ordered_bytes(
                    fused_terminal_ops.unwrap_or(&[]),
                    final_uv,
                    sdf_vec,
                    [phys_w as f32, phys_h as f32],
                    *opacity,
                    cur_is_srgb,
                    pipeline.format.is_srgb(),
                    has_mask,
                    mask_uv_max,
                    *clip_sdf_kind,
                );
                let uniform_slot = pipeline.acquire_color_filter_uniform_slot(device);
                queue.write_buffer(
                    &pipeline.color_filter_uniform_pool[uniform_slot].buffer,
                    0,
                    &u_bytes,
                );
                pipeline.prepared.insert(
                    self.id,
                    PreparedDraw {
                        uniform_slot,
                        texture: PreparedTex::None,
                        kind: PreparedKind::ColorFilter { dual_bg_idx },
                    },
                );
            }
            GpuOp::AnalyticalGradient {
                gradient,
                border_radius,
                opacity,
                anchor_logical,
                tile_size_logical,
                stride_logical,
                repeat_mode,
                mask_r8,
            } => {
                let stops = gradient.stops.as_slice();
                if stops.is_empty() {
                    return;
                }
                let sf = viewport.scale_factor();
                let (phys_w, phys_h) = physical_size(bounds.width, bounds.height, sf);
                let (kind_code, geom_phys) = match gradient.kind {
                    iss_core::values::ResolvedGradientKind::Linear { p0, p1 } => {
                        (0u32, [p0[0] * sf, p0[1] * sf, p1[0] * sf, p1[1] * sf])
                    }
                    iss_core::values::ResolvedGradientKind::Radial { center, rx, ry } => {
                        (1u32, [center[0] * sf, center[1] * sf, rx * sf, ry * sf])
                    }
                    iss_core::values::ResolvedGradientKind::Conic {
                        center,
                        from_angle_rad,
                    } => (2u32, [center[0] * sf, center[1] * sf, from_angle_rad, 0.0]),
                };
                let interp_code = crate::backgrounds::gpu_interp_code(gradient.interp);
                let stop_count = stops.len().min(1024) as u32;

                let mut inline_colors = [[0.0f32; 4]; 16];
                let mut inline_meta = [[0.0f32; 4]; 8];
                if stop_count <= 16 {
                    for (i, st) in stops.iter().enumerate() {
                        inline_colors[i] =
                            crate::backgrounds::prepare_gpu_stop_color(st.color, gradient.interp);
                        let slot = i >> 1;
                        if (i & 1) == 0 {
                            inline_meta[slot][0] = st.t;
                            inline_meta[slot][1] = st.hint_ratio;
                        } else {
                            inline_meta[slot][2] = st.t;
                            inline_meta[slot][3] = st.hint_ratio;
                        }
                    }
                }

                // Resolve optional R8 clip mask and >16-stop Rgba32Float table.
                let mask_info = mask_r8.as_ref().and_then(|(bytes, mw, mh)| {
                    pipeline
                        .resolve_mask_r8(device, queue, bytes, *mw, *mh)
                        .map(|(vidx, mbw, mbh)| (vidx, *mw, *mh, mbw, mbh))
                });
                let has_clip_mask = mask_info.is_some();
                let mask_uv_max = match mask_info {
                    Some((_, mw, mh, mbw, mbh)) => [
                        (mw as f32) / (mbw as f32),
                        (mh as f32) / (mbh as f32),
                    ],
                    None => [1.0, 1.0],
                };

                let dual_bg_idx = if stop_count > 16 || has_clip_mask {
                    let (stop_vidx, stop_view_id) = if stop_count > 16 {
                        let (vidx, vid) = pipeline.resolve_gradient_stop_table(
                            device,
                            queue,
                            gradient.interp,
                            stops,
                        );
                        (Some(vidx), vid)
                    } else {
                        (None, FALLBACK_STOP_TABLE_VIEW_ID)
                    };
                    let (mask_vidx, mask_view_id) = match mask_info {
                        Some((vidx, _, _, _, _)) => (
                            Some(vidx),
                            pipeline.direct_view_ids.get(vidx).copied().unwrap_or(0),
                        ),
                        None => (None, FALLBACK_WHITE_VIEW_ID),
                    };
                    let bg_key = (1u8, stop_view_id, mask_view_id);
                    if let Some(hit) = pipeline.lookup_cached_dual_bg(bg_key) {
                        Some(hit)
                    } else {
                        let stop_view = stop_vidx
                            .and_then(|vidx| pipeline.direct_views.get(vidx))
                            .unwrap_or(&pipeline.fallback_stop_table_view);
                        let mask_view = mask_vidx
                            .and_then(|vidx| pipeline.direct_views.get(vidx))
                            .unwrap_or(&pipeline.fallback_white_view);
                        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                            label: Some("iss::gpu gradient textures bind group"),
                            layout: &pipeline.gradient_textures_layout,
                            entries: &[
                                wgpu::BindGroupEntry {
                                    binding: 0,
                                    resource: wgpu::BindingResource::TextureView(stop_view),
                                },
                                wgpu::BindGroupEntry {
                                    binding: 1,
                                    resource: wgpu::BindingResource::TextureView(mask_view),
                                },
                            ],
                        });
                        Some(pipeline.push_and_cache_dual_bg(bg_key, bg))
                    }
                } else {
                    None
                };

                let u_bytes = GradientUniforms::pack_bytes(
                    kind_code,
                    gradient.repeating,
                    interp_code,
                    stop_count,
                    geom_phys,
                    gradient.repeat_start,
                    gradient.repeat_span,
                    [phys_w as f32, phys_h as f32],
                    border_radius.scale(sf).to_array(),
                    pipeline.format.is_srgb(),
                    has_clip_mask,
                    mask_uv_max,
                    *opacity,
                    [anchor_logical[0] * sf, anchor_logical[1] * sf],
                    [tile_size_logical[0] * sf, tile_size_logical[1] * sf],
                    [stride_logical[0] * sf, stride_logical[1] * sf],
                    *repeat_mode,
                    &inline_colors,
                    &inline_meta,
                );
                let uniform_slot = pipeline.acquire_gradient_uniform_slot(device);
                queue.write_buffer(
                    &pipeline.gradient_uniform_pool[uniform_slot].buffer,
                    0,
                    &u_bytes,
                );
                pipeline.prepared.insert(
                    self.id,
                    PreparedDraw {
                        uniform_slot,
                        texture: PreparedTex::None,
                        kind: PreparedKind::AnalyticalGradient { dual_bg_idx },
                    },
                );
            }
        }
    }

    fn draw(&self, pipeline: &Self::Pipeline, render_pass: &mut wgpu::RenderPass<'_>) -> bool {
        let Some(entry) = pipeline.prepared.get(&self.id) else {
            return true;
        };
        let tex_bg = match entry.texture {
            PreparedTex::Pooled(h) => pipeline
                .pool
                .get(h)
                .map_or(&pipeline.fallback_white_bg, |t| &t.bind_group),
            PreparedTex::Direct(idx) => pipeline
                .direct_bind_groups
                .get(idx)
                .unwrap_or(&pipeline.fallback_white_bg),
            PreparedTex::None => &pipeline.fallback_white_bg,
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
            PreparedKind::AnalyticalGradient { dual_bg_idx } => {
                let Some(u_slot) = pipeline.gradient_uniform_pool.get(entry.uniform_slot) else {
                    return true;
                };
                let tex_bg = match dual_bg_idx {
                    Some(idx) => {
                        let Some(bg) = pipeline.dual_bind_groups.get(idx) else {
                            return true;
                        };
                        bg
                    }
                    None => &pipeline.fallback_gradient_bg,
                };
                render_pass.set_pipeline(&pipeline.gradient_pipeline);
                render_pass.set_bind_group(0, &u_slot.bg_linear, &[]);
                render_pass.set_bind_group(1, tex_bg, &[]);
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
