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
//!   64 MiB VRAM-capped LRU [`GpuTexturePool`] inside `iced_wgpu::primitive::Storage` via
//!   [`IssGpuPipeline`].

mod pipeline;
mod pool;
mod shaders;
mod subtree;

use std::any::{Any, TypeId};
use std::sync::Arc;

use iced::{Color, Rectangle};
use iced_wgpu::primitive::Renderer as _;

pub use iced_wgpu::wgpu;
pub use pipeline::{GpuOp, IssGpuPipeline, IssGpuPrimitive};
pub use pool::{
    bucket_dim, bytes_per_pixel, physical_size, GpuTexturePool, PoolAccounting, PoolStats,
    PooledGpuTexture, PooledTextureHandle, DEFAULT_MAX_IDLE_FRAMES, DEFAULT_MAX_VRAM_BYTES,
    MAX_TEXTURE_DIM, TEXTURE_BUCKET_QUANTUM,
};
pub use shaders::{
    BlitMode, BlitUniforms, ColorFilterUniforms, GaussianBlurUniforms, MaskCompositeUniforms,
    MixBlendUniforms, TransformUniforms, TransformWarpUniforms, BLIT_SDF_WGSL, COLOR_FILTER_WGSL,
    GAUSSIAN_BLUR_WGSL, MASK_COMPOSITE_WGSL, MIX_BLEND_WGSL, TRANSFORM_WARP_WGSL,
};
pub use subtree::{
    capture_or_reuse_overlay_gpu_backdrop, clear_overlay_gpu_backdrop_cache,
    current_gpu_backdrop_snapshot, draw_gpu_with_mix_blend, flush_active_gpu_backdrop,
    has_active_gpu_backdrop, run_gpu_backdrop_group_clipped, CaptureCacheKeyGuard, CapturedSubtree,
    GpuBackdropSnapshot, GpuSubtreeCapture,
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
            wgpu_r.draw_primitive(bounds, primitive);
        }
        true
    } else {
        false
    }
}

/// Enqueues a rounded-rect SDF textured RGBA8 blit onto a live `wgpu` renderer.
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn draw_gpu_blit_rgba<Renderer: 'static>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    rgba: Arc<[u8]>,
    width: u32,
    height: u32,
    border_radius: [f32; 4],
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
    rgba: Arc<[u8]>,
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
    border_radius: [f32; 4],
    opacity: f32,
) -> bool {
    let linear = color.into_linear();
    draw_gpu_primitive(
        renderer,
        bounds,
        IssGpuPrimitive::solid_sdf(linear, border_radius, opacity),
    )
}

/// Enqueues a captured RGBA8 subtree blit with explicit sRGB format flag, SDF rounded clip, and opacity.
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn draw_gpu_blit_captured<Renderer: 'static>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    rgba: Arc<[u8]>,
    width: u32,
    height: u32,
    border_radius: [f32; 4],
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

/// Enqueues a single-pass CSS mask composite (`src_rgba * mask_r8 * opacity`) onto a live `wgpu` renderer.
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn draw_gpu_mask_composite<Renderer: 'static>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    src_rgba: Arc<[u8]>,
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
    src_rgba: Arc<[u8]>,
    dst_rgba: Arc<[u8]>,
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
    src_rgba: Arc<[u8]>,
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
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn draw_gpu_filter_chain<Renderer: 'static>(
    renderer: &mut Renderer,
    bounds: Rectangle,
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
