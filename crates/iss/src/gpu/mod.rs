//! First-class `wgpu` GPU rendering & WGSL shader pipeline infrastructure for ISS v0.3+.
//!
//! Architecture summary (primary-source verified against Iced 0.14.0):
//! - Uses `iced_wgpu::wgpu` (`wgpu 27.0.1`) directly with zero duplicate `wgpu` crates and
//!   `#![forbid(unsafe_code)]`.
//! - Respects Iced's `wgpu::Limits { max_bind_groups: 2 }` across all WGSL pipelines.
//! - Provides safe, zero-`unsafe` [`downcast_wgpu_mut`] dispatching directly to
//!   `iced_wgpu::Renderer` (including `iced::Renderer::Primary(wgpu)` when both `wgpu` and
//!   `tiny-skia` features are compiled in).
//! - Caches all compiled `RenderPipeline`s, samplers, uniform buffers, and a 64px-bucketed,
//!   64 MiB VRAM-capped LRU `GpuTexturePool` inside `iced_wgpu::primitive::Storage` via
//!   [`IssGpuPipeline`].

#[allow(dead_code)]
mod pipeline;
#[allow(dead_code)]
mod pool;
#[allow(dead_code)]
mod shaders;
#[allow(dead_code)]
pub(crate) mod subtree;

use std::any::{Any, TypeId};
use std::sync::atomic::AtomicU64;
use std::sync::Arc;

use iced::{Color, Rectangle};
use iced_wgpu::primitive::Renderer as _;
use iss_core::ResolvedCorners;

pub use iced_wgpu::wgpu;
pub use pipeline::{GpuOp, IssGpuPipeline, IssGpuPrimitive};
pub use pool::{
    bucket_dim, bytes_per_pixel, physical_size, PoolAccounting, DEFAULT_MAX_IDLE_FRAMES,
    DEFAULT_MAX_VRAM_BYTES, TEXTURE_BUCKET_QUANTUM,
};
pub use shaders::{
    BlitMode, BlitUniforms, ColorFilterUniforms, GaussianBlurUniforms, MaskCompositeUniforms,
    MixBlendUniforms, TransformUniforms, TransformWarpUniforms, BLIT_SDF_WGSL, COLOR_FILTER_WGSL,
    GAUSSIAN_BLUR_WGSL, MASK_COMPOSITE_WGSL, MIX_BLEND_WGSL, TRANSFORM_WARP_WGSL,
};
pub use subtree::{
    capture_or_reuse_overlay_gpu_backdrop, current_active_gpu_context,
    current_gpu_backdrop_snapshot, current_live_gpu_device_epoch, draw_gpu_with_mix_blend,
    flush_active_gpu_backdrop, flush_active_gpu_backdrop_for_cover, get_cached_text_shadow,
    gpu_perf_stats, has_active_gpu_backdrop, insert_cached_text_shadow, reset_gpu_perf_stats,
    run_gpu_backdrop_group_clipped, set_overlay_base_scene_sig, ActiveGpuScopeGuard,
    BackdropPreGlassKeyGuard, CaptureCacheKeyGuard, FrameZeroHandshakeGuard, GpuBackdropClipGuard,
    GpuDeviceContext, GpuPerfStats, GpuPixelSource, GpuSubtreeCapture,
};

/// Downcasts a generic Iced `&mut Renderer` to `&mut iced_wgpu::Renderer` using 100% safe `Any`.
///
/// Handles both:
/// - Direct `iced_wgpu::Renderer` (pure `--no-default-features --features wgpu` builds), and
/// - `iced::Renderer::Primary(wgpu)` (`iced_renderer::fallback::Renderer<iced_wgpu::Renderer,
///   iced_tiny_skia::Renderer>` when both `wgpu` and `tiny-skia` features are enabled).
///
/// Mutually exclusive with `effects::downcast_skia_mut`: when the live renderer is `wgpu`,
/// `downcast_wgpu_mut` returns `Some` and `downcast_skia_mut` returns `None`.
#[inline]
pub fn downcast_wgpu_mut<Renderer: 'static>(
    renderer: &mut Renderer,
) -> Option<&mut iced_wgpu::Renderer> {
    if TypeId::of::<Renderer>() == TypeId::of::<iced_wgpu::Renderer>() {
        return (renderer as &mut dyn Any).downcast_mut::<iced_wgpu::Renderer>();
    }
    #[cfg(feature = "tiny-skia")]
    if TypeId::of::<Renderer>() == TypeId::of::<iced::Renderer>() {
        if let Some(iced::Renderer::Primary(wgpu_renderer)) =
            (renderer as &mut dyn Any).downcast_mut::<iced::Renderer>()
        {
            return Some(wgpu_renderer);
        }
    }
    #[cfg(not(feature = "tiny-skia"))]
    if TypeId::of::<Renderer>() == TypeId::of::<iced::Renderer>()
        && TypeId::of::<iced::Renderer>() != TypeId::of::<iced_wgpu::Renderer>()
    {
        static WARNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if !WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
            const MSG: &str = "iss backend feature mismatch: `iced` has both `wgpu` and \
                `tiny-skia` enabled (so `iced::Renderer` is the fallback enum), while `iss` \
                was compiled with `wgpu` only (`default-features = false`). Keep `iss` default \
                features enabled, or set `iced = { version = \"0.14\", default-features = false, \
                features = [\"wgpu\"] }` so both crates agree on the renderer type.";
            eprintln!("[iss] WARNING: {MSG}");
            debug_assert!(false, "{MSG}");
        }
    }
    None
}

/// Returns `true` when `renderer` is backed by a live `iced_wgpu::Renderer`.
#[inline]
pub fn is_wgpu_renderer<Renderer: 'static>(renderer: &mut Renderer) -> bool {
    downcast_wgpu_mut(renderer).is_some()
}

/// Submits an [`IssGpuPrimitive`] onto a live `wgpu` renderer inside `bounds`.
///
/// Returns `true` if `renderer` is `wgpu` and the primitive was enqueued, or `false` if
/// `renderer` is not `wgpu` (allowing callers to fall back cleanly to `tiny-skia` or quads).
#[inline]
pub fn draw_gpu_primitive<Renderer: 'static>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    primitive: IssGpuPrimitive,
) -> bool {
    if let Some(wgpu_r) = downcast_wgpu_mut(renderer) {
        if bounds.x.is_finite()
            && bounds.y.is_finite()
            && bounds.width.is_finite()
            && bounds.height.is_finite()
            && bounds.width > 0.0
            && bounds.height > 0.0
        {
            match primitive.op() {
                GpuOp::FilterChain {
                    src_rgba,
                    width,
                    height,
                    is_srgb,
                    src_region,
                    blur_sigma,
                    blur_edge_mode,
                    ..
                } => {
                    pipeline::enqueue_pending_blur_job(
                        src_rgba,
                        *width,
                        *height,
                        *is_srgb,
                        *src_region,
                        *blur_sigma,
                        *blur_edge_mode,
                    );
                }
                GpuOp::GaussianBlur {
                    src_rgba,
                    width,
                    height,
                    is_srgb,
                    sigma,
                    clamp_edge,
                    ..
                } => {
                    pipeline::enqueue_pending_blur_job(
                        src_rgba,
                        *width,
                        *height,
                        *is_srgb,
                        None,
                        *sigma,
                        if *clamp_edge { 1 } else { 0 },
                    );
                }
                _ => {}
            }
            wgpu_r.draw_primitive(bounds, primitive);
        }
        true
    } else {
        false
    }
}

/// Enqueues a zero-draw Frame 0 device registration handshake primitive on a live `wgpu` renderer.
#[inline]
pub fn draw_gpu_device_handshake<Renderer: 'static>(
    renderer: &mut Renderer,
    confirmed_device: Arc<AtomicU64>,
) -> bool {
    draw_gpu_primitive(
        renderer,
        Rectangle::new(iced::Point::ORIGIN, iced::Size::new(1.0, 1.0)),
        IssGpuPrimitive::device_handshake(confirmed_device),
    )
}

/// Enqueues a rounded-rect SDF textured RGBA8 blit onto a live `wgpu` renderer.
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn draw_gpu_blit_rgba<Renderer: 'static>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    rgba: impl Into<GpuPixelSource>,
    width: u32,
    height: u32,
    border_radius: ResolvedCorners,
    opacity: f32,
    premultiplied: bool,
    nearest: bool,
) -> bool {
    draw_gpu_primitive(
        renderer,
        bounds,
        IssGpuPrimitive::blit_rgba(
            rgba,
            width,
            height,
            border_radius,
            opacity,
            premultiplied,
            nearest,
        ),
    )
}

/// Enqueues a 4x4 projective transform warp primitive onto a live `wgpu` renderer.
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn draw_gpu_transform_warp<Renderer: 'static>(
    renderer: &mut Renderer,
    dst_bounds: Rectangle,
    rgba: impl Into<GpuPixelSource>,
    width: u32,
    height: u32,
    is_srgb: bool,
    premultiplied: bool,
    inv_homography: [f32; 9],
    opacity: f32,
) -> bool {
    draw_gpu_primitive(
        renderer,
        dst_bounds,
        IssGpuPrimitive::transform_warp(
            rgba,
            width,
            height,
            is_srgb,
            premultiplied,
            inv_homography,
            opacity,
        ),
    )
}

/// Enqueues an analytical rounded-rect SDF solid fill primitive onto a live `wgpu` renderer.
#[inline]
pub fn draw_gpu_solid_sdf<Renderer: 'static>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    color: Color,
    border_radius: ResolvedCorners,
    opacity: f32,
) -> bool {
    let packed = iced_graphics::color::pack(color).components();
    draw_gpu_primitive(
        renderer,
        bounds,
        IssGpuPrimitive::solid_sdf(packed, border_radius, opacity),
    )
}

/// Enqueues a captured subtree blit with explicit sRGB format flag, SDF rounded clip, and opacity.
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn draw_gpu_blit_captured<Renderer: 'static>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    rgba: impl Into<GpuPixelSource>,
    width: u32,
    height: u32,
    border_radius: ResolvedCorners,
    opacity: f32,
    premultiplied: bool,
    is_srgb: bool,
) -> bool {
    draw_gpu_primitive(
        renderer,
        bounds,
        IssGpuPrimitive::blit_captured(
            rgba,
            width,
            height,
            border_radius,
            opacity,
            premultiplied,
            is_srgb,
        ),
    )
}

/// Enqueues a captured subtree blit with explicit sRGB format flag, SDF rounded clip anchored
/// to `sdf_box_rect = [off_x, off_y, box_w, box_h]` relative to `bounds.xy`, and opacity.
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn draw_gpu_blit_captured_clipped<Renderer: 'static>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    rgba: impl Into<GpuPixelSource>,
    width: u32,
    height: u32,
    border_radius: ResolvedCorners,
    sdf_box_rect: [f32; 4],
    opacity: f32,
    premultiplied: bool,
    is_srgb: bool,
) -> bool {
    draw_gpu_primitive(
        renderer,
        bounds,
        IssGpuPrimitive::blit_captured(
            rgba,
            width,
            height,
            border_radius,
            opacity,
            premultiplied,
            is_srgb,
        )
        .with_sdf_box_rect(Some(sdf_box_rect)),
    )
}

/// Enqueues a single-pass CSS mask composite (`src * mask_r8 * opacity`) onto a live `wgpu` renderer.
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn draw_gpu_mask_composite<Renderer: 'static>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    src_rgba: impl Into<GpuPixelSource>,
    mask_r8: Arc<[u8]>,
    width: u32,
    height: u32,
    is_srgb: bool,
    premultiplied: bool,
    opacity: f32,
) -> bool {
    draw_gpu_primitive(
        renderer,
        bounds,
        IssGpuPrimitive::mask_composite(
            src_rgba,
            mask_r8,
            width,
            height,
            is_srgb,
            premultiplied,
            opacity,
        ),
    )
}

/// Enqueues a single-pass W3C `mix-blend-mode` composite across all 18 modes onto a live `wgpu` renderer.
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn draw_gpu_mix_blend<Renderer: 'static>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    src_rgba: impl Into<GpuPixelSource>,
    dst_rgba: impl Into<GpuPixelSource>,
    width: u32,
    height: u32,
    src_is_srgb: bool,
    dst_is_srgb: bool,
    mode_id: u8,
) -> bool {
    draw_gpu_primitive(
        renderer,
        bounds,
        IssGpuPrimitive::mix_blend(
            src_rgba,
            dst_rgba,
            width,
            height,
            src_is_srgb,
            dst_is_srgb,
            mode_id,
        ),
    )
}

/// Enqueues a separable 2-pass GPU Gaussian blur (with optional shadow tint) onto a live `wgpu` renderer.
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn draw_gpu_gaussian_blur<Renderer: 'static>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    src_rgba: impl Into<GpuPixelSource>,
    width: u32,
    height: u32,
    is_srgb: bool,
    sigma: f32,
    tint_srgb: Option<[f32; 4]>,
    clamp_edge: bool,
) -> bool {
    draw_gpu_primitive(
        renderer,
        bounds,
        IssGpuPrimitive::gaussian_blur(
            src_rgba,
            width,
            height,
            is_srgb,
            sigma,
            tint_srgb,
            clamp_edge,
        ),
    )
}

/// Enqueues a full W3C filter / backdrop-filter chain (optional H+V GPU Gaussian blur +
/// single-pass pre-folded sRGB color matrix + SDF rounded clip + optional mask) onto `wgpu`.
#[allow(clippy::too_many_arguments, dead_code)]
#[inline]
pub fn draw_gpu_filter_chain<Renderer: 'static>(
    renderer: &mut Renderer,
    bounds: Rectangle,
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
) -> bool {
    draw_gpu_primitive(
        renderer,
        bounds,
        IssGpuPrimitive::filter_chain(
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
        ),
    )
}

/// Enqueues an ordered multi-stage W3C Filter Effects Level 1/2 chain executing every
/// [`iss_core::values::FilterPass`] in exact authored order in premultiplied sRGB (`Rgba8Unorm`)
/// with unified [`crate::backend::blur_math::BlurSchedule`] downscaling.
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn draw_gpu_ordered_filter_chain<Renderer: 'static>(
    renderer: &mut Renderer,
    bounds: Rectangle,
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
) -> bool {
    draw_gpu_primitive(
        renderer,
        bounds,
        IssGpuPrimitive::ordered_filter_chain(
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
        ),
    )
}

/// Enqueues a full W3C filter / backdrop-filter chain over a zero-copy GPU physical pixel
/// sub-rect `src_region` (`[rx, ry, rw, rh]`) inside `src_rgba`.
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn draw_gpu_filter_chain_region<Renderer: 'static>(
    renderer: &mut Renderer,
    bounds: Rectangle,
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
) -> bool {
    draw_gpu_primitive(
        renderer,
        bounds,
        IssGpuPrimitive::filter_chain_region(
            src_rgba,
            width,
            height,
            is_srgb,
            src_region,
            crop_rect,
            blur_sigma,
            blur_edge_mode,
            color_matrix,
            color_opacity,
            opacity,
            border_radius,
            mask_r8,
        ),
    )
}

/// Enqueues an analytical N-stop, repeating, OKLab/OKLCH/HSL/sRGB gradient pass (`GRADIENT_WGSL`)
/// directly on `wgpu` with zero full-box CPU rasterization.
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn draw_gpu_gradient<Renderer: 'static>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    gradient: iss_core::values::ConcreteGradient,
    border_radius: ResolvedCorners,
    opacity: f32,
    anchor_logical: [f32; 2],
    tile_size_logical: [f32; 2],
    stride_logical: [f32; 2],
    repeat_mode: u32,
    mask_r8: Option<(Arc<[u8]>, u32, u32)>,
) -> bool {
    draw_gpu_primitive(
        renderer,
        bounds,
        IssGpuPrimitive::new(GpuOp::AnalyticalGradient {
            gradient,
            border_radius,
            opacity,
            anchor_logical,
            tile_size_logical,
            stride_logical,
            repeat_mode,
            mask_r8,
        }),
    )
}
