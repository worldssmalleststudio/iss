//! Offscreen opacity, CSS mask, backdrop-group, and `mix-blend-mode` compositing.

use crate::frame_context::FrameContext;

/// Returns the confirmed `wgpu::Device` epoch of the enclosing `IssBackdropHost` (`0` if unconfirmed).
#[cfg(feature = "wgpu")]
#[inline]
pub(crate) fn current_overlay_confirmed_device_epoch() -> u64 {
    FrameContext::with(|ctx| ctx.overlay_confirmed_device_epoch.get())
}

/// Returns `true` when executing inside a `ScopedOverlay::draw` pass (Gap 8).
#[inline]
pub(crate) fn is_in_overlay_draw() -> bool {
    FrameContext::with(|ctx| ctx.overlay_draw_depth.get() > 0)
}

/// Returns the bounding box of the currently drawing `ScopedOverlay`.
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
#[inline]
pub(crate) fn current_overlay_draw_bounds() -> Rectangle {
    FrameContext::with(|ctx| ctx.overlay_draw_bounds.get())
}

/// Returns the root window/viewport dimensions recorded for the active `ScopedOverlay::draw` pass.
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
#[inline]
pub(crate) fn current_overlay_viewport_size() -> Option<iced::Size> {
    FrameContext::with(|ctx| ctx.overlay_viewport_size.get())
}

/// RAII guard entered around `ScopedOverlay::draw` so cross-overlay `backdrop-blur-*` can
/// lazily snapshot the already-recorded base-scene layers on both `wgpu` and `tiny-skia` and
/// evict transient snapshots immediately when overlay drawing ends (zero stale-frame leaks).
pub(crate) struct OverlayDrawGuard {
    prev_bounds: Rectangle,
    prev_viewport_size: Option<iced::Size>,
    prev_device_epoch: u64,
}

impl OverlayDrawGuard {
    #[inline]
    pub(crate) fn enter_with_device_epoch(
        bounds: Rectangle,
        viewport_size: Option<iced::Size>,
        device_epoch: u64,
    ) -> Self {
        let (prev_bounds, prev_viewport_size, prev_device_epoch) = FrameContext::with(|ctx| {
            let prev_b = ctx.overlay_draw_bounds.get();
            if ctx.overlay_draw_depth.get() == 0 {
                ctx.overlay_draw_bounds.set(bounds);
            } else {
                ctx.overlay_draw_bounds.set(prev_b.union(&bounds));
            }
            let prev_vp = ctx.overlay_viewport_size.get();
            if let Some(vp) = viewport_size {
                ctx.overlay_viewport_size.set(Some(vp));
            }
            let prev_e = ctx.overlay_confirmed_device_epoch.get();
            if device_epoch != 0 {
                ctx.overlay_confirmed_device_epoch.set(device_epoch);
            }
            ctx.overlay_draw_depth
                .set(ctx.overlay_draw_depth.get().saturating_add(1));
            (prev_b, prev_vp, prev_e)
        });
        Self {
            prev_bounds,
            prev_viewport_size,
            prev_device_epoch,
        }
    }
}

impl Drop for OverlayDrawGuard {
    #[inline]
    fn drop(&mut self) {
        let _ = FrameContext::try_with(|ctx| {
            ctx.overlay_draw_bounds.set(self.prev_bounds);
            ctx.overlay_viewport_size.set(self.prev_viewport_size);
            ctx.overlay_confirmed_device_epoch
                .set(self.prev_device_epoch);
            let remaining = ctx.overlay_draw_depth.get().saturating_sub(1);
            ctx.overlay_draw_depth.set(remaining);
            if remaining == 0 {
                // Note: on `wgpu`, `OVERLAY_GPU_BACKDROP_CACHE` is keyed by `base_scene_sig` and
                // cleared deterministically when `IssBackdropHost::overlay()` returns `None` (modal
                // closed), so warm modal frames reuse the captured base backdrop with 0 re-renders!
                #[cfg(feature = "tiny-skia")]
                if let Some(old) = ctx.backend.skia.overlay_backdrop_cache.borrow_mut().take() {
                    let mut sc = ctx.effects_scratch.borrow_mut();
                    if sc.backdrop_pool.len() < 4 {
                        sc.backdrop_pool.push(old.bgra);
                    }
                }
            }
        });
    }
}

/// RAII guard setting the active physical pixel scale factor (`0.5..=4.0`, default `1.0`)
/// on the current thread and restoring the previous value on drop.
/// Scoped RAII guard setting the active explicit HiDPI physical pixel scale factor.
pub(crate) struct RenderScaleGuard {
    prev: Option<f32>,
}

impl RenderScaleGuard {
    #[inline]
    pub(crate) fn enter(scale: f32) -> Self {
        let clamped = if scale.is_finite() && scale >= 0.5 {
            scale.clamp(0.5, 4.0)
        } else {
            1.0
        };
        let prev = FrameContext::with(|ctx| ctx.explicit_render_scale.replace(Some(clamped)));
        Self { prev }
    }
}

impl Drop for RenderScaleGuard {
    #[inline]
    fn drop(&mut self) {
        let _ = FrameContext::try_with(|ctx| ctx.explicit_render_scale.set(self.prev));
    }
}

/// Runs `f` with the active physical pixel scale factor (`1.0` default, e.g. `2.0` on HiDPI/Retina)
/// so offscreen compositing, shadows, transforms, filters, and SVG rasterization match the parent
/// surface's crisp physical pixel density.
pub fn with_render_scale<R>(scale: f32, f: impl FnOnce() -> R) -> R {
    let _guard = RenderScaleGuard::enter(scale);
    f()
}

/// Returns the active HiDPI physical pixel scale factor (automatically propagated from
/// `window::Event::Rescaled` and renderer `viewport.scale_factor()`, or overridden by
/// [`crate::scale_scope`] / [`with_render_scale`]; default `1.0`).
#[inline]
pub fn current_render_scale() -> f32 {
    FrameContext::with(FrameContext::effective_render_scale)
}

/// Records the renderer `viewport.scale_factor()` observed during `wgpu` `prepare()`.
#[cfg(feature = "wgpu")]
#[inline]
pub(crate) fn observe_viewport_scale(scale: f32) -> bool {
    FrameContext::with(|ctx| ctx.observe_viewport_scale(scale))
}

/// Returns the active inherited fallback opacity multiplier (`1.0` whenever offscreen compositing
/// handled ancestor opacity, or `< 1.0` on `wgpu` / non-offscreen backends).
#[inline]
pub(crate) fn current_inherited_fallback_opacity() -> f32 {
    FrameContext::with(|ctx| ctx.inherited_fallback_opacity.get())
}

/// RAII guard multiplying inherited fallback opacity for descendant widgets when an ancestor
/// `opacity-*` layer falls back to per-primitive alpha scaling (e.g. on `wgpu`).
pub(crate) struct FallbackOpacityGuard {
    prev: f32,
    active: bool,
}

impl FallbackOpacityGuard {
    #[inline]
    pub(crate) fn multiply(factor: f32) -> Self {
        if factor >= 0.999 {
            return Self {
                prev: 1.0,
                active: false,
            };
        }
        let f = factor.clamp(0.0, 1.0);
        let prev = FrameContext::with(|ctx| {
            let p = ctx.inherited_fallback_opacity.get();
            ctx.inherited_fallback_opacity
                .set((p * f).clamp(0.0, 1.0));
            p
        });
        Self { prev, active: true }
    }
}

impl Drop for FallbackOpacityGuard {
    #[inline]
    fn drop(&mut self) {
        if self.active {
            let _ = FrameContext::try_with(|ctx| ctx.inherited_fallback_opacity.set(self.prev));
        }
    }
}

#[inline]
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
pub(crate) fn is_fallback_opacity_forced() -> bool {
    FrameContext::with(|ctx| ctx.force_fallback_opacity.get())
}

/// Internal test helper forcing pure-opacity layers onto the `wgpu` fallback propagation path so
/// pixel tests can verify identical 50%-opacity behavior on both `tiny-skia` and `wgpu`.
#[doc(hidden)]
pub fn with_fallback_opacity_mode<R>(f: impl FnOnce() -> R) -> R {
    struct Reset(bool);
    impl Drop for Reset {
        fn drop(&mut self) {
            let _ = FrameContext::try_with(|ctx| ctx.force_fallback_opacity.set(self.0));
        }
    }
    let prev = FrameContext::with(|ctx| ctx.force_fallback_opacity.replace(true));
    let _g = Reset(prev);
    f()
}

use iced::advanced::image as adv_image;
use iced::widget::image as widget_image;
#[cfg(feature = "tiny-skia")]
use iced::Color;
use iced::{Padding, Rectangle};

use iss_core::values::MaskStack;
use iss_core::{MixBlendMode, ResolvedCorners};

#[cfg(feature = "tiny-skia")]
use super::blend::blend_rgba;
#[cfg(feature = "tiny-skia")]
use super::masks::eval_mask_field;
#[cfg(feature = "tiny-skia")]
use super::pixel_rect::PixelRect;
#[cfg(feature = "tiny-skia")]
use super::shadows::{rounded_rect_sdf, EffectsScratch, PooledRenderer};

// ============================================================================
// 5. Safe Offscreen Subtree Compositor (Opacity, Mask, Mix-Blend-Mode)
// ============================================================================

#[cfg(feature = "tiny-skia")]
#[derive(Clone, Copy)]
enum SkiaBackdropStackOp {
    Clip(Rectangle),
    Transform(iced::Transformation),
}

#[cfg(feature = "tiny-skia")]
#[inline]
fn replay_skia_backdrop_ops(skia: &mut iced_tiny_skia::Renderer, ops: &[SkiaBackdropStackOp]) {
    for &op in ops {
        match op {
            SkiaBackdropStackOp::Clip(clip) => iced::advanced::Renderer::start_layer(skia, clip),
            SkiaBackdropStackOp::Transform(tf) => {
                iced::advanced::Renderer::start_transformation(skia, tf);
            }
        }
    }
}

#[cfg(feature = "tiny-skia")]
#[inline]
fn unwind_skia_backdrop_ops(skia: &mut iced_tiny_skia::Renderer, ops: &[SkiaBackdropStackOp]) {
    for &op in ops.iter().rev() {
        match op {
            SkiaBackdropStackOp::Clip(_) => iced::advanced::Renderer::end_layer(skia),
            SkiaBackdropStackOp::Transform(_) => iced::advanced::Renderer::end_transformation(skia),
        }
    }
}

#[cfg(feature = "tiny-skia")]
pub(crate) struct BackdropFrame {
    pixmap: Option<tiny_skia::Pixmap>,
    cached_bgra: Option<std::rc::Rc<Vec<u8>>>,
    full_w: u32,
    full_h: u32,
    origin_x: i32,
    origin_y: i32,
    width: u32,
    height: u32,
    scale: f32,
    default_font: iced::Font,
    default_size: iced::Pixels,
    is_empty: bool,
    flush_key: Option<u64>,
    clip_bounds: Rectangle,
    clip_radii: ResolvedCorners,
    active_ops: Vec<SkiaBackdropStackOp>,
    capture_depth: u32,
    /// Deferred foreground layer batches sealed by `barrier_active_backdrop()` so post-glass
    /// siblings preserve strict z-order without software-rasterizing the foreground card unless
    /// a later `backdrop-filter` or `mix-blend-mode` actually reads the backdrop.
    deferred_fg_batches: Vec<Vec<iced_tiny_skia::Layer>>,
    /// Keeps strong `Paragraph` refs alive for any `Text::Paragraph` recorded inside
    /// `deferred_fg_batches` until replayed or flushed.
    deferred_fg_paragraphs: Vec<iced_graphics::text::Paragraph>,
}

/// RAII guard recording a clip layer pushed onto the active `tiny-skia` backdrop renderer so
/// [`flush_active_backdrop`] and [`draw_with_mix_blend`] preserve exact clip & transformation
/// stack depth and ordering when swapping out the active group renderer.
#[cfg(feature = "tiny-skia")]
pub(crate) struct SkiaBackdropClipGuard {
    pushed: bool,
}

#[cfg(feature = "tiny-skia")]
impl SkiaBackdropClipGuard {
    #[inline]
    pub(crate) fn push(clip: Rectangle) -> Self {
        let pushed = FrameContext::with(|ctx| {
            let cur_depth = ctx.backend.skia.offscreen_capture_depth.get();
            if let Some(top) = ctx.backend.skia.backdrop_stack.borrow_mut().last_mut()
                && cur_depth <= top.capture_depth
            {
                top.active_ops.push(SkiaBackdropStackOp::Clip(clip));
                true
            } else {
                false
            }
        });
        Self { pushed }
    }
}

#[cfg(feature = "tiny-skia")]
impl Drop for SkiaBackdropClipGuard {
    #[inline]
    fn drop(&mut self) {
        if self.pushed {
            let _ = FrameContext::try_with(|ctx| {
                if let Some(top) = ctx.backend.skia.backdrop_stack.borrow_mut().last_mut() {
                    let _ = top.active_ops.pop();
                }
            });
        }
    }
}

/// RAII guard recording a transformation pushed onto the active `tiny-skia` backdrop renderer
/// (e.g. `with_translation` fast paths) so [`flush_active_backdrop`] and [`draw_with_mix_blend`]
/// keep `iced_graphics::layer::Stack`'s transformation and clip stacks strictly balanced.
#[cfg(feature = "tiny-skia")]
pub(crate) struct SkiaBackdropTransformGuard {
    pushed: bool,
}

#[cfg(feature = "tiny-skia")]
impl SkiaBackdropTransformGuard {
    #[inline]
    pub(crate) fn push(tf: iced::Transformation) -> Self {
        let pushed = FrameContext::with(|ctx| {
            let cur_depth = ctx.backend.skia.offscreen_capture_depth.get();
            if let Some(top) = ctx.backend.skia.backdrop_stack.borrow_mut().last_mut()
                && cur_depth <= top.capture_depth
            {
                top.active_ops.push(SkiaBackdropStackOp::Transform(tf));
                true
            } else {
                false
            }
        });
        Self { pushed }
    }
}

#[cfg(feature = "tiny-skia")]
impl Drop for SkiaBackdropTransformGuard {
    #[inline]
    fn drop(&mut self) {
        if self.pushed {
            let _ = FrameContext::try_with(|ctx| {
                if let Some(top) = ctx.backend.skia.backdrop_stack.borrow_mut().last_mut() {
                    let _ = top.active_ops.pop();
                }
            });
        }
    }
}

/// Executes `renderer.with_translation(shift, f)` while recording the transformation on any
/// active `tiny-skia` or `wgpu` backdrop frame so renderer swaps inside `f` (e.g. nested
/// `backdrop-filter`, `filter`, or `mix-blend-mode` flushes) keep `layer::Stack` balanced.
#[inline]
pub(crate) fn with_backdrop_tracked_translation<R>(
    renderer: &mut R,
    shift: iced::Vector,
    f: impl FnOnce(&mut R),
) where
    R: iced::advanced::Renderer,
{
    #[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
    let tf = iced::Transformation::translate(shift.x, shift.y);
    #[cfg(feature = "wgpu")]
    let _gtf = crate::gpu::GpuBackdropTransformGuard::push(tf);
    #[cfg(feature = "tiny-skia")]
    let _stf = SkiaBackdropTransformGuard::push(tf);
    renderer.with_translation(shift, f);
}

#[cfg(feature = "tiny-skia")]
impl BackdropFrame {
    fn data(&self) -> Option<&[u8]> {
        if let Some(ref pm) = self.pixmap {
            Some(pm.data())
        } else {
            self.cached_bgra.as_deref().map(Vec::as_slice)
        }
    }

    fn ensure_pixmap_mut_from_pool(
        &mut self,
        pool: &mut Vec<Vec<u8>>,
    ) -> Option<&mut tiny_skia::Pixmap> {
        if self.pixmap.is_none() {
            let size = tiny_skia::IntSize::from_wh(self.full_w, self.full_h)?;
            let byte_len = (self.full_w as usize)
                .checked_mul(self.full_h as usize)?
                .checked_mul(4)?;
            let mut buf = pool.pop().unwrap_or_default();
            buf.clear();
            buf.resize(byte_len, 0);
            let mut pm = tiny_skia::Pixmap::from_vec(buf, size)?;
            if let Some(bgra) = self.cached_bgra.take()
                && pm.data().len() == bgra.len() {
                    pm.data_mut().copy_from_slice(&bgra);
                }
            self.pixmap = Some(pm);
        }
        self.pixmap.as_mut()
    }

    fn ensure_pixmap_mut(&mut self) -> Option<&mut tiny_skia::Pixmap> {
        if self.pixmap.is_none() {
            let mut pm = FrameContext::with(|ctx| {
                ctx.effects_scratch
                    .borrow_mut()
                    .acquire_backdrop_pixmap(self.full_w, self.full_h)
            })?;
            if let Some(bgra) = self.cached_bgra.take()
                && pm.data().len() == bgra.len() {
                    pm.data_mut().copy_from_slice(&bgra);
                }
            self.pixmap = Some(pm);
        }
        self.pixmap.as_mut()
    }
}

#[cfg(feature = "tiny-skia")]
pub(crate) struct OverlaySkiaBackdrop {
    bgra: Vec<u8>,
    full_w: u32,
    full_h: u32,
    scale: f32,
}

/// Returns `true` if a `mix-blend-mode` / `backdrop-filter` capture group is currently active.
#[inline]
pub(crate) fn has_active_backdrop() -> bool {
    #[cfg(feature = "wgpu")]
    if crate::gpu::has_active_gpu_backdrop() {
        return true;
    }
    #[cfg(feature = "tiny-skia")]
    {
        FrameContext::with(|ctx| !ctx.backend.skia.backdrop_stack.borrow().is_empty())
    }
    #[cfg(not(feature = "tiny-skia"))]
    {
        false
    }
}

/// Returns the enclosing backdrop group's logical bounds and rounded-clip radii when non-zero.
#[inline]
pub(crate) fn active_backdrop_rounded_clip() -> Option<(Rectangle, ResolvedCorners)> {
    #[cfg(feature = "wgpu")]
    if let Some(clip) = crate::gpu::active_gpu_backdrop_clip_radii() {
        return Some(clip);
    }
    #[cfg(feature = "tiny-skia")]
    {
        FrameContext::with(|ctx| {
            let stack = ctx.backend.skia.backdrop_stack.borrow();
            let top = stack.last()?;
            if top.clip_radii.is_zero() {
                return None;
            }
            Some((top.clip_bounds, top.clip_radii))
        })
    }
    #[cfg(not(feature = "tiny-skia"))]
    {
        None
    }
}

/// Downcasts a generic Iced `&mut Renderer` to `&mut iced_tiny_skia::Renderer` via the single
/// [`crate::backend::downcast_skia_mut`] adapter boundary.
#[cfg(feature = "tiny-skia")]
#[inline]
pub(crate) fn downcast_skia_mut<Renderer: 'static>(
    renderer: &mut Renderer,
) -> Option<&mut iced_tiny_skia::Renderer> {
    crate::backend::downcast_skia_mut(renderer)
}

/// Compile-time reciprocal table for fast integer un-premultiplication (`(c * LUT[a] + 128) >> 8`).
#[cfg(feature = "tiny-skia")]
const UNPREMUL_LUT: [u32; 256] = {
    let mut lut = [0u32; 256];
    let mut a = 1u32;
    while a < 256 {
        lut[a as usize] = (255 * 256 + a / 2) / a;
        a += 1;
    }
    lut
};

/// Converts premultiplied BGRA bytes from `tiny_skia::Pixmap` to straight RGBA bytes.
#[cfg(feature = "tiny-skia")]
fn bgra_premul_to_rgba_straight(
    src: &[u8],
    mask: Option<&[f32]>,
    opacity: f32,
) -> Vec<u8> {
    let px_count = src.len() / 4;
    let mut out = vec![0u8; src.len()];
    if mask.is_none() && opacity >= 0.999 {
        for (dst, s) in out.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
            let a = s[3];
            if a == 255 {
                dst[0] = s[2];
                dst[1] = s[1];
                dst[2] = s[0];
                dst[3] = 255;
            } else if a != 0 {
                let scale = UNPREMUL_LUT[a as usize];
                dst[0] = ((u32::from(s[2]) * scale + 128) >> 8).min(255) as u8;
                dst[1] = ((u32::from(s[1]) * scale + 128) >> 8).min(255) as u8;
                dst[2] = ((u32::from(s[0]) * scale + 128) >> 8).min(255) as u8;
                dst[3] = a;
            }
        }
        return out;
    }
    for i in 0..px_count {
        let base = i * 4;
        let a = src[base + 3];
        if a == 0 {
            continue;
        }
        let m = mask.map_or(1.0, |f| f[i]) * opacity;
        if m <= 1e-5 {
            continue;
        }
        let (r, g, b) = if a == 255 {
            (src[base + 2], src[base + 1], src[base])
        } else {
            let scale = UNPREMUL_LUT[a as usize];
            (
                ((u32::from(src[base + 2]) * scale + 128) >> 8).min(255) as u8,
                ((u32::from(src[base + 1]) * scale + 128) >> 8).min(255) as u8,
                ((u32::from(src[base]) * scale + 128) >> 8).min(255) as u8,
            )
        };
        let out_a = ((f32::from(a) * m).round().clamp(0.0, 255.0)) as u8;
        if out_a == 0 {
            continue;
        }
        out[base] = r;
        out[base + 1] = g;
        out[base + 2] = b;
        out[base + 3] = out_a;
    }
    out
}

/// Composites `src_data` premul-BGRA bytes onto `dst` premul-BGRA pixmap using `mode` over `[x0..x1, y0..y1]`.
#[cfg(feature = "tiny-skia")]
#[allow(clippy::too_many_arguments)]
fn blend_pixmap_region(
    dst: &mut tiny_skia::Pixmap,
    src_data: &[u8],
    mode: MixBlendMode,
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
) {
    let w = dst.width() as usize;
    let dst_data = dst.data_mut();
    if mode == MixBlendMode::Normal {
        for y in y0..y1 {
            let row = y * w;
            for x in x0..x1 {
                let i = (row + x) * 4;
                let sa = src_data[i + 3] as u32;
                if sa == 0 {
                    continue;
                }
                if sa == 255 || dst_data[i + 3] == 0 {
                    dst_data[i..i + 4].copy_from_slice(&src_data[i..i + 4]);
                    continue;
                }
                let inv_sa = 255 - sa;
                dst_data[i] = (src_data[i] as u32 + (dst_data[i] as u32 * inv_sa + 127) / 255).min(255) as u8;
                dst_data[i + 1] =
                    (src_data[i + 1] as u32 + (dst_data[i + 1] as u32 * inv_sa + 127) / 255).min(255) as u8;
                dst_data[i + 2] =
                    (src_data[i + 2] as u32 + (dst_data[i + 2] as u32 * inv_sa + 127) / 255).min(255) as u8;
                dst_data[i + 3] =
                    (sa + (dst_data[i + 3] as u32 * inv_sa + 127) / 255).min(255) as u8;
            }
        }
        return;
    }
    for y in y0..y1 {
        let row = y * w;
        for x in x0..x1 {
            let i = (row + x) * 4;
            let sa_u8 = src_data[i + 3];
            if sa_u8 == 0 {
                continue;
            }
            let sa = f32::from(sa_u8) / 255.0;
            let (sr, sg, sb) = if sa_u8 == 255 {
                (
                    f32::from(src_data[i + 2]) / 255.0,
                    f32::from(src_data[i + 1]) / 255.0,
                    f32::from(src_data[i]) / 255.0,
                )
            } else {
                let inv = 1.0 / f32::from(sa_u8);
                (
                    (f32::from(src_data[i + 2]) * inv).clamp(0.0, 1.0),
                    (f32::from(src_data[i + 1]) * inv).clamp(0.0, 1.0),
                    (f32::from(src_data[i]) * inv).clamp(0.0, 1.0),
                )
            };

            let da_u8 = dst_data[i + 3];
            let (dr, dg, db, da) = if da_u8 == 0 {
                (0.0, 0.0, 0.0, 0.0)
            } else if da_u8 == 255 {
                (
                    f32::from(dst_data[i + 2]) / 255.0,
                    f32::from(dst_data[i + 1]) / 255.0,
                    f32::from(dst_data[i]) / 255.0,
                    1.0,
                )
            } else {
                let inv = 1.0 / f32::from(da_u8);
                (
                    (f32::from(dst_data[i + 2]) * inv).clamp(0.0, 1.0),
                    (f32::from(dst_data[i + 1]) * inv).clamp(0.0, 1.0),
                    (f32::from(dst_data[i]) * inv).clamp(0.0, 1.0),
                    f32::from(da_u8) / 255.0,
                )
            };

            let out = blend_rgba(mode, [dr, dg, db, da], [sr, sg, sb, sa]);
            let oa = out[3];
            dst_data[i] = (out[2] * oa * 255.0).round().clamp(0.0, 255.0) as u8;
            dst_data[i + 1] = (out[1] * oa * 255.0).round().clamp(0.0, 255.0) as u8;
            dst_data[i + 2] = (out[0] * oa * 255.0).round().clamp(0.0, 255.0) as u8;
            dst_data[i + 3] = (oa * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// Unified HiDPI offscreen capture and blit buffer shared by all offscreen compositor passes
/// (`opacity`/`mask`, rounded-clip, 2D/3D transforms, `zoom`, element filters, and backdrop-filter
/// blitting).
///
/// Allocates physical pixel buffers at `(logical_w * scale).ceil() x (logical_h * scale).ceil()`,
/// renders children at physical `scale`, and blits back with `FilterMethod::Linear` when
/// `scale > 1.05` (and `Nearest` only when `scale <= 1.05` and pixel-aligned).
#[cfg(feature = "tiny-skia")]
pub(crate) struct OffscreenBuffer {
    pub(crate) origin_x: f32,
    pub(crate) origin_y: f32,
    pub(crate) phys_w: u32,
    pub(crate) phys_h: u32,
    pub(crate) scale: f32,
    offscreen: PooledRenderer,
}

#[cfg(feature = "tiny-skia")]
impl OffscreenBuffer {
    /// Active HiDPI render scale (active backdrop group scale if nested, else `current_render_scale().clamp(1.0, 3.0)`).
    #[inline]
    pub(crate) fn effective_scale() -> f32 {
        FrameContext::with(|ctx| {
            if let Some(top) = ctx.backend.skia.backdrop_stack.borrow().last() {
                top.scale
            } else {
                current_render_scale().clamp(1.0, 3.0)
            }
        })
    }

    /// Selects `FilterMethod::Nearest` when the handle is an exact 1:1 physical-pixel match at
    /// integer physical coordinates (mathematically identical to `Linear` at pixel centers while
    /// hitting `tiny-skia`'s fast unscaled blit path), and `FilterMethod::Linear` otherwise.
    #[inline]
    pub(crate) fn filter_method_for_handle(
        x0: f32,
        y0: f32,
        draw_w: f32,
        draw_h: f32,
        scale: f32,
        handle: &widget_image::Handle,
    ) -> (adv_image::FilterMethod, bool) {
        let cur_s = Self::effective_scale();
        let exact_1to1 = match handle {
            widget_image::Handle::Rgba { width, height, .. } => {
                (scale - cur_s).abs() < 1e-3
                    && (x0 * cur_s - (x0 * cur_s).round()).abs() < 1e-2
                    && (y0 * cur_s - (y0 * cur_s).round()).abs() < 1e-2
                    && (draw_w * cur_s - (*width as f32)).abs() < 0.05
                    && (draw_h * cur_s - (*height as f32)).abs() < 0.05
            }
            _ => false,
        };
        if exact_1to1 {
            (adv_image::FilterMethod::Nearest, cur_s <= 1.05)
        } else {
            let aligned = (x0 - x0.round()).abs() < 1e-4
                && (y0 - y0.round()).abs() < 1e-4
                && (draw_w - draw_w.round()).abs() < 1e-4
                && (draw_h - draw_h.round()).abs() < 1e-4;
            if scale <= 1.05 && aligned {
                (adv_image::FilterMethod::Nearest, true)
            } else {
                (adv_image::FilterMethod::Linear, false)
            }
        }
    }

    /// Captures a child draw closure into a pooled `iced_tiny_skia::Renderer` targeting a physical
    /// pixel grid of `(log_w * scale).ceil() x (log_h * scale).ceil()` anchored at `(x0, y0)`.
    /// When `flush_outer_backdrop` is `false` (subtree provably contains no `backdrop-filter` or
    /// `mix-blend-mode`), skips flushing any enclosing backdrop group.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn capture_with_scale_opts<Renderer>(
        renderer: &mut Renderer,
        x0: f32,
        y0: f32,
        log_w: f32,
        log_h: f32,
        scale: f32,
        capture_vp: Rectangle,
        flush_outer_backdrop: bool,
        draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
    ) -> Option<Self>
    where
        Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
    {
        use iced::advanced::text::Renderer as TextRenderer;

        let (default_font, default_size) = {
            let skia = downcast_skia_mut(renderer)?;
            (skia.default_font(), skia.default_size())
        };
        // If an outer backdrop group is active AND this captured subtree reads the backdrop
        // (e.g. a card combining `scale-*`/`opacity-*` with `backdrop-blur-*`), flush pending
        // backdrop pixels BEFORE entering offscreen capture so descendant `backdrop-filter` nodes
        // sample the live backdrop behind this subtree.
        if flush_outer_backdrop {
            let need_backdrop_flush = FrameContext::with(|ctx| {
                let cur_depth = ctx.backend.skia.offscreen_capture_depth.get();
                ctx.backend
                    .skia
                    .backdrop_stack
                    .borrow()
                    .last()
                    .is_some_and(|top| cur_depth <= top.capture_depth)
            });
            if need_backdrop_flush {
                flush_active_backdrop(renderer);
            }
        }
        let scale = if scale.is_finite() && scale > 0.05 {
            scale.clamp(0.05, 4.0)
        } else {
            1.0
        };
        let phys_w = (log_w * scale).ceil().clamp(0.0, 4096.0) as u32;
        let phys_h = (log_h * scale).ceil().clamp(0.0, 4096.0) as u32;
        if phys_w == 0 || phys_h == 0 {
            return None;
        }

        struct SkiaSwapBack<'a, R: 'static> {
            renderer: &'a mut R,
            offscreen: Option<PooledRenderer>,
            finished: bool,
        }
        impl<R: 'static> Drop for SkiaSwapBack<'_, R> {
            fn drop(&mut self) {
                if self.finished {
                    return;
                }
                let _ = FrameContext::try_with(|ctx| {
                    let d = &ctx.backend.skia.offscreen_capture_depth;
                    d.set(d.get().saturating_sub(1));
                });
                if let (Some(skia), Some(mut orig)) =
                    (downcast_skia_mut(self.renderer), self.offscreen.take())
                {
                    std::mem::swap(skia, &mut *orig);
                }
            }
        }
        impl<R: 'static> SkiaSwapBack<'_, R> {
            fn finish(mut self) -> PooledRenderer {
                self.finished = true;
                FrameContext::with(|ctx| {
                    let d = &ctx.backend.skia.offscreen_capture_depth;
                    d.set(d.get().saturating_sub(1));
                });
                let mut orig = self
                    .offscreen
                    .take()
                    .expect("saved main tiny-skia renderer");
                let skia = downcast_skia_mut(self.renderer).expect("checked tiny-skia");
                std::mem::swap(skia, &mut *orig);
                orig
            }
        }

        let mut offscreen = PooledRenderer::acquire(default_font, default_size);
        {
            let skia = downcast_skia_mut(renderer).expect("checked tiny-skia");
            std::mem::swap(skia, &mut *offscreen);
        }
        FrameContext::with(|ctx| {
            let d = &ctx.backend.skia.offscreen_capture_depth;
            d.set(d.get().saturating_add(1));
        });
        let guard = SkiaSwapBack {
            renderer,
            offscreen: Some(offscreen),
            finished: false,
        };
        guard
            .renderer
            .with_transformation(iced::Transformation::translate(-x0, -y0), |r| {
                draw_fn(r, &capture_vp);
            });
        let offscreen = guard.finish();

        Some(Self {
            origin_x: x0,
            origin_y: y0,
            phys_w,
            phys_h,
            scale,
            offscreen,
        })
    }

    /// Captures a child draw closure into a pooled `iced_tiny_skia::Renderer` (flushing any active
    /// enclosing backdrop first).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn capture_with_scale<Renderer>(
        renderer: &mut Renderer,
        x0: f32,
        y0: f32,
        log_w: f32,
        log_h: f32,
        scale: f32,
        capture_vp: Rectangle,
        draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
    ) -> Option<Self>
    where
        Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
    {
        Self::capture_with_scale_opts(
            renderer,
            x0,
            y0,
            log_w,
            log_h,
            scale,
            capture_vp,
            true,
            draw_fn,
        )
    }

    /// Captures a child draw closure at [`Self::effective_scale()`] with explicit backdrop-flush control.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn capture_opts<Renderer>(
        renderer: &mut Renderer,
        x0: f32,
        y0: f32,
        log_w: f32,
        log_h: f32,
        capture_vp: Rectangle,
        flush_outer_backdrop: bool,
        draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
    ) -> Option<Self>
    where
        Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
    {
        Self::capture_with_scale_opts(
            renderer,
            x0,
            y0,
            log_w,
            log_h,
            Self::effective_scale(),
            capture_vp,
            flush_outer_backdrop,
            draw_fn,
        )
    }

    #[inline]
    pub(crate) fn layers(&mut self) -> &[iced_tiny_skia::Layer] {
        self.offscreen.layers()
    }

    /// Rasterizes captured primitives into reused thread-local BGRA8 premultiplied scratch and
    /// passes `&[u8]` (`phys_w * phys_h * 4` bytes) to `f` with zero extra allocations.
    pub(crate) fn rasterize_bgra<R>(&mut self, f: impl FnOnce(&[u8]) -> R) -> Option<R> {
        self.rasterize_into_scratch(|byte_len, sc| f(&sc.pm_bytes[..byte_len]))
    }

    /// Rasterizes captured primitives into `EFFECTS_SCRATCH.pm_bytes[..byte_len]` and invokes `f`
    /// with `(byte_len, &mut EffectsScratch)` so callers can read `sc.pm_bytes` alongside mutable
    /// scratch fields (`mask_field`, `warp_dst_bytes`, etc.) with zero extra allocations.
    pub(crate) fn rasterize_into_scratch<R>(
        &mut self,
        f: impl FnOnce(usize, &mut EffectsScratch) -> R,
    ) -> Option<R> {
        let phys_w = self.phys_w;
        let phys_h = self.phys_h;
        let scale = self.scale;
        let local_vp = Rectangle {
            x: 0.0,
            y: 0.0,
            width: (phys_w as f32) / scale,
            height: (phys_h as f32) / scale,
        };
        FrameContext::with(|ctx| {
            let mut sc = ctx.effects_scratch.borrow_mut();
            let mut clip_mask = sc.take_clip_mask(phys_w, phys_h)?;
            let byte_len = (phys_w as usize).checked_mul(phys_h as usize)?.checked_mul(4)?;
            let pm_slice = sc.borrow_pixmap_bytes(phys_w, phys_h)?;
            let mut pixmap = tiny_skia::PixmapMut::from_bytes(pm_slice, phys_w, phys_h)?;
            let vp = iced_graphics::Viewport::with_physical_size(
                iced::Size::new(phys_w, phys_h),
                scale,
            );
            rasterize_skia_layers_fast(
                &mut self.offscreen,
                &mut pixmap,
                &mut clip_mask,
                &vp,
                local_vp,
                Color::TRANSPARENT,
            );
            sc.recycle_clip_mask(clip_mask);
            Some(f(byte_len, &mut sc))
        })
    }

    /// Returns a structural hash over the recorded offscreen `iced_tiny_skia` layers when all
    /// commands are cache-hashable (quads, raster/SVG images, `Text::Raw`, `Text::Cached`).
    #[inline]
    pub(crate) fn layers_hash(&mut self) -> Option<u64> {
        hash_skia_layers_with_text(self.offscreen.layers())
    }

    /// Blits a pre-built image handle into logical `(x0, y0, draw_w, draw_h)` with HiDPI-aware
    /// filtering (`Nearest` for exact 1:1 physical-pixel blits, `Linear` when scaling/subpixel)
    /// and explicit `opacity` (`0.0..=1.0`).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn blit_handle_with_opacity<Renderer>(
        renderer: &mut Renderer,
        x0: f32,
        y0: f32,
        draw_w: f32,
        draw_h: f32,
        scale: f32,
        opacity: f32,
        handle: widget_image::Handle,
    ) where
        Renderer: adv_image::Renderer<Handle = widget_image::Handle>,
    {
        let (filter, snap) =
            Self::filter_method_for_handle(x0, y0, draw_w, draw_h, scale, &handle);
        let draw_rect = Rectangle {
            x: x0,
            y: y0,
            width: draw_w,
            height: draw_h,
        };
        renderer.draw_image(
            adv_image::Image::new(handle)
                .filter_method(filter)
                .opacity(opacity.clamp(0.0, 1.0))
                .snap(snap),
            draw_rect,
            draw_rect,
        );
    }

    /// Blits a pre-built image handle into logical `(x0, y0, draw_w, draw_h)` with HiDPI-aware
    /// filtering (`Nearest` for exact 1:1 physical-pixel blits, `Linear` when scaling/subpixel).
    pub(crate) fn blit_handle<Renderer>(
        renderer: &mut Renderer,
        x0: f32,
        y0: f32,
        draw_w: f32,
        draw_h: f32,
        scale: f32,
        handle: widget_image::Handle,
    ) where
        Renderer: adv_image::Renderer<Handle = widget_image::Handle>,
    {
        Self::blit_handle_with_opacity(renderer, x0, y0, draw_w, draw_h, scale, 1.0, handle);
    }

    /// Packs straight RGBA8 pixels `(phys_w, phys_h)` into a handle and blits into logical bounds
    /// `(x0, y0, phys_w / scale, phys_h / scale)`.
    pub(crate) fn blit_rgba<Renderer>(
        renderer: &mut Renderer,
        x0: f32,
        y0: f32,
        phys_w: u32,
        phys_h: u32,
        scale: f32,
        rgba: Vec<u8>,
    ) where
        Renderer: adv_image::Renderer<Handle = widget_image::Handle>,
    {
        let handle = widget_image::Handle::from_rgba(phys_w, phys_h, rgba);
        Self::blit_handle(
            renderer,
            x0,
            y0,
            (phys_w as f32) / scale,
            (phys_h as f32) / scale,
            scale,
            handle,
        );
    }

    /// Blits straight RGBA8 pixels produced for this buffer back onto `renderer` at its exact
    /// logical origin and extent.
    pub(crate) fn blit_self_rgba<Renderer>(&self, renderer: &mut Renderer, rgba: Vec<u8>)
    where
        Renderer: adv_image::Renderer<Handle = widget_image::Handle>,
    {
        Self::blit_rgba(
            renderer,
            self.origin_x,
            self.origin_y,
            self.phys_w,
            self.phys_h,
            self.scale,
            rgba,
        );
    }
}

/// Renders an entire widget subtree into an offscreen HiDPI surface, applies group `opacity`,
/// optional CSS `mask-*` ([`MaskStack`]), and optional first-class AA `clip-path` geometry
/// (`clip_geom`), expanding capture bounds by `extra_outer_pad` so outer decorations are never
/// clipped.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_subtree_with_opacity_and_mask_with_pad<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    border_widths: [f32; 4],
    border_radius: ResolvedCorners,
    user_pad: Padding,
    opacity: f32,
    mask: Option<&MaskStack>,
    clip_geom: Option<(Rectangle, &iss_core::values::ResolvedClipGeometry)>,
    viewport: &Rectangle,
    extra_outer_pad: f32,
    flush_outer_backdrop: bool,
    draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    #[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
    let active_mask = mask.filter(|m| !m.is_empty());
    #[cfg(not(any(feature = "wgpu", feature = "tiny-skia")))]
    let _ = (mask, clip_geom, flush_outer_backdrop);
    #[cfg(all(feature = "wgpu", not(feature = "tiny-skia")))]
    let _ = flush_outer_backdrop;
    #[cfg(feature = "wgpu")]
    {
        let has_mask = active_mask.is_some();
        let active_clip = clip_geom.filter(|(_, g)| !g.is_none());
        let has_clip = active_clip.is_some();
        if !has_mask && !has_clip && is_fallback_opacity_forced() {
            return false;
        }
        if crate::gpu::is_wgpu_renderer(renderer) {
            let pad = extra_outer_pad.clamp(0.0, 220.0);
            let x0 = (bounds.x - pad).floor().max(viewport.x.floor());
            let y0 = (bounds.y - pad).floor().max(viewport.y.floor());
            let x1 = (bounds.x + bounds.width + pad)
                .ceil()
                .min((viewport.x + viewport.width).ceil());
            let y1 = (bounds.y + bounds.height + pad)
                .ceil()
                .min((viewport.y + viewport.height).ceil());
            let log_w = (x1 - x0).max(0.0);
            let log_h = (y1 - y0).max(0.0);
            if log_w < 1.0 || log_h < 1.0 {
                return true;
            }
            let capture_vp = Rectangle {
                x: x0,
                y: y0,
                width: log_w,
                height: log_h,
            };
            let scale = crate::gpu::GpuSubtreeCapture::effective_scale();
            let Some(cap) = crate::gpu::GpuSubtreeCapture::capture_with_scale(
                renderer,
                x0,
                y0,
                log_w,
                log_h,
                scale,
                capture_vp,
                draw_fn,
            ) else {
                return false;
            };
            let css_mask_r8 = active_mask.map(|m| {
                super::masks::cached_gpu_mask_r8(
                    m,
                    bounds,
                    border_widths,
                    border_radius,
                    user_pad,
                    x0,
                    y0,
                    cap.phys_w,
                    cap.phys_h,
                    cap.scale,
                )
            });
            if let Some((ref_box, geom)) = active_clip {
                if let Some((sdf_kind, sdf_params)) =
                    crate::backend::clip_mask::analytical_wgpu_clip_sdf(geom, ref_box, x0, y0)
                {
                    crate::gpu::draw_gpu_ordered_filter_chain(
                        renderer,
                        capture_vp,
                        cap.pixels,
                        cap.phys_w,
                        cap.phys_h,
                        cap.is_srgb,
                        None,
                        [0.0, 0.0, 1.0, 1.0],
                        0,
                        iss_core::storage::SmallCow::EMPTY,
                        cap.scale,
                        opacity,
                        ResolvedCorners::ZERO,
                        css_mask_r8,
                        sdf_kind,
                        sdf_params,
                    );
                } else {
                    let clip_r8 = crate::backend::clip_mask::cached_gpu_clip_mask_r8(
                        geom, ref_box, x0, y0, cap.phys_w, cap.phys_h, cap.scale,
                    );
                    let combined =
                        crate::backend::clip_mask::intersect_r8_masks(css_mask_r8, Some(clip_r8))
                            .expect("clip mask present");
                    crate::gpu::draw_gpu_mask_composite(
                        renderer,
                        capture_vp,
                        cap.pixels,
                        combined,
                        cap.phys_w,
                        cap.phys_h,
                        cap.is_srgb,
                        true,
                        opacity,
                    );
                }
            } else if let Some(mask_r8) = css_mask_r8 {
                crate::gpu::draw_gpu_mask_composite(
                    renderer,
                    capture_vp,
                    cap.pixels,
                    mask_r8,
                    cap.phys_w,
                    cap.phys_h,
                    cap.is_srgb,
                    true,
                    opacity,
                );
            } else {
                crate::gpu::draw_gpu_blit_captured(
                    renderer,
                    capture_vp,
                    cap.pixels,
                    cap.phys_w,
                    cap.phys_h,
                    ResolvedCorners::ZERO,
                    opacity,
                    true,
                    cap.is_srgb,
                );
            }
            return true;
        }
    }

    #[cfg(feature = "tiny-skia")]
    {
        let perf_t0 = crate::perf_trace::start();
        let has_mask = active_mask.is_some();
        let active_clip = clip_geom.filter(|(_, g)| !g.is_none());
        let has_clip = active_clip.is_some();
        if !has_mask && !has_clip && is_fallback_opacity_forced() {
            return false;
        }
        if downcast_skia_mut(renderer).is_none() {
            return false;
        }

        // Expand capture rect only when outer shadows, text-shadows, rings, or outlines exist
        // around `bounds`. For pure-opacity floating elements smaller than the viewport (e.g.
        // sliding/fading tooltips & badges), keep a constant unclamped capture size so the local
        // layer hash stays invariant across motion and hits `opacity_handle_cache` at ~100%.
        let pad = extra_outer_pad.clamp(0.0, 220.0);
        let raw_x0 = (bounds.x - pad).floor();
        let raw_y0 = (bounds.y - pad).floor();
        let raw_x1 = (bounds.x + bounds.width + pad).ceil();
        let raw_y1 = (bounds.y + bounds.height + pad).ceil();
        let raw_w = (raw_x1 - raw_x0).max(0.0);
        let raw_h = (raw_y1 - raw_y0).max(0.0);
        let keep_unclamped = !has_mask
            && !has_clip
            && raw_w <= viewport.width.min(1024.0)
            && raw_h <= viewport.height.min(1024.0)
            && raw_x1 > viewport.x
            && raw_y1 > viewport.y
            && raw_x0 < (viewport.x + viewport.width)
            && raw_y0 < (viewport.y + viewport.height);
        let (x0, y0, x1, y1) = if keep_unclamped {
            (raw_x0, raw_y0, raw_x1, raw_y1)
        } else {
            (
                raw_x0.max(viewport.x.floor()),
                raw_y0.max(viewport.y.floor()),
                raw_x1.min((viewport.x + viewport.width).ceil()),
                raw_y1.min((viewport.y + viewport.height).ceil()),
            )
        };
        let log_w = (x1 - x0).max(0.0);
        let log_h = (y1 - y0).max(0.0);
        if log_w < 1.0 || log_h < 1.0 {
            return true;
        }

        let capture_vp = Rectangle {
            x: x0,
            y: y0,
            width: log_w,
            height: log_h,
        };
        let Some(mut buf) = OffscreenBuffer::capture_opts(
            renderer,
            x0,
            y0,
            log_w,
            log_h,
            capture_vp,
            flush_outer_backdrop,
            draw_fn,
        ) else {
            return false;
        };

        let phys_w = buf.phys_w as usize;
        let phys_h = buf.phys_h as usize;
        let scale = buf.scale;
        if !has_mask && !has_clip {
            let scale_q = (scale * 64.0).round() as u32;
            let cache_key = buf.layers_hash().map(|lh| {
                (lh.rotate_left(7)
                    ^ ((u64::from(buf.phys_w) << 32) | u64::from(buf.phys_h))
                    ^ u64::from(scale_q).rotate_left(19))
                .wrapping_mul(0x517c_c1b7_2722_0a95)
            });
            let cached = cache_key.and_then(|key| {
                FrameContext::with(|ctx| {
                    let mut cache = ctx.backend.skia.opacity_handle_cache.borrow_mut();
                    let pos = cache.iter().position(|e| {
                        e.key == key && e.w == buf.phys_w && e.h == buf.phys_h && e.scale_q == scale_q
                    })?;
                    let entry = cache.remove(pos);
                    let h = entry.handle.clone();
                    cache.push(entry);
                    Some(h)
                })
            });
            let handle = if let Some(h) = cached {
                Some(h)
            } else {
                let rgba = buf.rasterize_into_scratch(|byte_len, sc| {
                    bgra_premul_to_rgba_straight(&sc.pm_bytes[..byte_len], None, 1.0)
                });
                rgba.map(|bytes| {
                    let h = widget_image::Handle::from_rgba(buf.phys_w, buf.phys_h, bytes);
                    if let Some(key) = cache_key {
                        FrameContext::with(|ctx| {
                            let mut cache = ctx.backend.skia.opacity_handle_cache.borrow_mut();
                            if cache.len() >= 16 {
                                cache.remove(0);
                            }
                            cache.push(CachedBackdropImage {
                                key,
                                w: buf.phys_w,
                                h: buf.phys_h,
                                scale_q,
                                handle: h.clone(),
                            });
                        });
                    }
                    h
                })
            };
            if let Some(h) = handle {
                let inv_s = 1.0 / scale;
                OffscreenBuffer::blit_handle_with_opacity(
                    renderer,
                    buf.origin_x,
                    buf.origin_y,
                    (buf.phys_w as f32) * inv_s,
                    (buf.phys_h as f32) * inv_s,
                    scale,
                    opacity,
                    h,
                );
            }
            crate::perf_trace::rec_opacity(perf_t0);
            return true;
        }
        let rgba = buf.rasterize_into_scratch(|byte_len, sc| {
            let EffectsScratch {
                ref pm_bytes,
                ref mut mask_field,
                ..
            } = *sc;
            let mask_slice = if has_mask || has_clip {
                if let Some(m) = active_mask {
                    eval_mask_field(
                        m,
                        bounds,
                        border_widths,
                        border_radius,
                        user_pad,
                        x0,
                        y0,
                        phys_w,
                        phys_h,
                        scale,
                        mask_field,
                    );
                } else {
                    mask_field.clear();
                    mask_field.resize(phys_w * phys_h, 1.0);
                }
                if let Some((ref_box, geom)) = active_clip {
                    let mut clip_buf = Vec::new();
                    crate::backend::clip_mask::rasterize_clip_mask_f32(
                        geom, ref_box, x0, y0, phys_w, phys_h, scale, &mut clip_buf,
                    );
                    for (m, c) in mask_field.iter_mut().zip(clip_buf.iter()) {
                        *m *= *c;
                    }
                }
                Some(&mask_field[..phys_w * phys_h])
            } else {
                None
            };
            bgra_premul_to_rgba_straight(&pm_bytes[..byte_len], mask_slice, opacity)
        });

        if let Some(rgba) = rgba {
            buf.blit_self_rgba(renderer, rgba);
        }
        crate::perf_trace::rec_opacity(perf_t0);
        true
    }
    #[cfg(not(feature = "tiny-skia"))]
    {
        let _ = (
            renderer,
            bounds,
            border_widths,
            border_radius,
            user_pad,
            opacity,
            mask,
            viewport,
            extra_outer_pad,
            draw_fn,
        );
        false
    }
}

#[cfg(feature = "tiny-skia")]
pub(crate) struct CachedFlush {
    key: u64,
    w: u32,
    h: u32,
    scale_q: u32,
    bgra: std::rc::Rc<Vec<u8>>,
}

#[cfg(feature = "tiny-skia")]
pub(crate) struct CachedBackdropImage {
    key: u64,
    w: u32,
    h: u32,
    scale_q: u32,
    handle: widget_image::Handle,
}

#[cfg(feature = "tiny-skia")]
pub(crate) struct CachedPremulImage {
    handle_id: adv_image::Id,
    target_w: u32,
    target_h: u32,
    filter_linear: bool,
    all_opaque: bool,
    bgra: std::rc::Rc<Vec<u8>>,
}

#[cfg(feature = "tiny-skia")]
#[derive(Default)]
pub(crate) struct AuxRasterScratch {
    pm_bytes: Vec<u8>,
    clip_mask: Option<tiny_skia::Mask>,
    vector_renderer: Option<iced_tiny_skia::Renderer>,
}

#[cfg(feature = "tiny-skia")]
impl AuxRasterScratch {
    fn take_mask(&mut self, w: u32, h: u32) -> Option<tiny_skia::Mask> {
        if let Some(m) = self.clip_mask.take()
            && m.width() == w
            && m.height() == h
        {
            return Some(m);
        }
        tiny_skia::Mask::new(w, h)
    }

    fn recycle_mask(&mut self, mask: tiny_skia::Mask) {
        self.clip_mask = Some(mask);
    }

    fn vector_renderer_mut(
        &mut self,
        default_font: iced::Font,
        default_size: iced::Pixels,
    ) -> &mut iced_tiny_skia::Renderer {
        self.vector_renderer
            .get_or_insert_with(|| iced_tiny_skia::Renderer::new(default_font, default_size))
    }
}

/// Cached rasterized glyph mask (color-independent `u8` alpha mask or premul BGRA color glyph)
/// for direct integer blitting onto premultiplied BGRA8 surfaces without per-glyph `draw_pixmap`.
#[cfg(feature = "tiny-skia")]
enum CachedGlyphPixels {
    Empty,
    Mask {
        left: i32,
        top: i32,
        width: u32,
        height: u32,
        alpha: Vec<u8>,
    },
    ColorBgra {
        left: i32,
        top: i32,
        width: u32,
        height: u32,
        bgra: Vec<u8>,
    },
}

#[cfg(feature = "tiny-skia")]
pub(crate) struct FastGlyphCache {
    swash: iced_graphics::text::cosmic_text::SwashCache,
    entries: std::collections::HashMap<
        iced_graphics::text::cosmic_text::CacheKey,
        CachedGlyphPixels,
    >,
}

#[cfg(feature = "tiny-skia")]
impl FastGlyphCache {
    pub(crate) fn new() -> Self {
        Self {
            swash: iced_graphics::text::cosmic_text::SwashCache::new(),
            entries: std::collections::HashMap::with_capacity(512),
        }
    }

    fn get_or_rasterize(
        &mut self,
        font_system: &mut iced_graphics::text::cosmic_text::FontSystem,
        key: iced_graphics::text::cosmic_text::CacheKey,
    ) -> &CachedGlyphPixels {
        if self.entries.len() >= 4096 && !self.entries.contains_key(&key) {
            self.entries.clear();
        }
        self.entries.entry(key).or_insert_with(|| {
            use iced_graphics::text::cosmic_text::SwashContent;
            let Some(img) = self.swash.get_image_uncached(font_system, key) else {
                return CachedGlyphPixels::Empty;
            };
            let w = img.placement.width;
            let h = img.placement.height;
            if w == 0 || h == 0 {
                return CachedGlyphPixels::Empty;
            }
            match img.content {
                SwashContent::Mask => CachedGlyphPixels::Mask {
                    left: img.placement.left,
                    top: img.placement.top,
                    width: w,
                    height: h,
                    alpha: img.data,
                },
                SwashContent::Color => {
                    let n = (w as usize) * (h as usize) * 4;
                    let mut bgra = vec![0u8; n];
                    for (d, s) in bgra.chunks_exact_mut(4).zip(img.data.chunks_exact(4)) {
                        let a = s[3];
                        if a == 255 {
                            d[0] = s[2];
                            d[1] = s[1];
                            d[2] = s[0];
                            d[3] = 255;
                        } else if a != 0 {
                            let a32 = u32::from(a);
                            d[0] = fast_div255(u32::from(s[2]) * a32);
                            d[1] = fast_div255(u32::from(s[1]) * a32);
                            d[2] = fast_div255(u32::from(s[0]) * a32);
                            d[3] = a;
                        }
                    }
                    CachedGlyphPixels::ColorBgra {
                        left: img.placement.left,
                        top: img.placement.top,
                        width: w,
                        height: h,
                        bgra,
                    }
                }
                SwashContent::SubpixelMask => CachedGlyphPixels::Empty,
            }
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_buffer(
        &mut self,
        buffer: &iced_graphics::text::cosmic_text::Buffer,
        position: iced::Point,
        color: Color,
        transformation: iced::Transformation,
        dst_data: &mut [u8],
        dst_w: usize,
        clip_x0: usize,
        clip_y0: usize,
        clip_x1: usize,
        clip_y1: usize,
    ) {
        let Ok(mut fs_guard) = iced_graphics::text::font_system().write() else {
            return;
        };
        let font_system = fs_guard.raw();
        let pos = position * transformation;
        let tf_scale = transformation.scale_factor();
        let [base_r, base_g, base_b, base_a_u8] = color.into_rgba8();
        let base_a = color.a;
        let dst_stride = dst_w * 4;

        for run in buffer.layout_runs() {
            let line_y_i = (run.line_y * tf_scale).round() as i32;
            for glyph in run.glyphs {
                let phys = glyph.physical((pos.x, pos.y), tf_scale);
                let (r, g, b, op_u32) = if let Some(gc) = glyph.color_opt {
                    let [gr, gg, gb, ga] = gc.as_rgba();
                    let eff_a = ((base_a * (f32::from(ga) / 255.0)).clamp(0.0, 1.0) * 255.0 + 0.5)
                        as u32;
                    (gr, gg, gb, eff_a.min(255))
                } else {
                    (base_r, base_g, base_b, u32::from(base_a_u8))
                };
                if op_u32 == 0 {
                    continue;
                }
                let cached = self.get_or_rasterize(font_system, phys.cache_key);
                match cached {
                    CachedGlyphPixels::Empty => {}
                    CachedGlyphPixels::Mask {
                        left,
                        top,
                        width,
                        height,
                        alpha,
                    } => {
                        let gx0 = (phys.x + *left) as isize;
                        let gy0 = (phys.y - *top + line_y_i) as isize;
                        let bx0 = gx0.max(clip_x0 as isize) as usize;
                        let by0 = gy0.max(clip_y0 as isize) as usize;
                        let bx1 = (gx0 + *width as isize).min(clip_x1 as isize).max(0) as usize;
                        let by1 = (gy0 + *height as isize).min(clip_y1 as isize).max(0) as usize;
                        if bx0 >= bx1 || by0 >= by1 {
                            continue;
                        }
                        let gw = *width as usize;
                        let sx0 = (bx0 as isize - gx0) as usize;
                        let copy_w = bx1 - bx0;
                        let r32 = u32::from(r);
                        let g32 = u32::from(g);
                        let b32 = u32::from(b);
                        let full_op = op_u32 == 255;
                        for dy in by0..by1 {
                            let sy = (dy as isize - gy0) as usize;
                            let mask_row = &alpha[sy * gw + sx0..sy * gw + sx0 + copy_w];
                            let d_off = dy * dst_stride + bx0 * 4;
                            let d_row = &mut dst_data[d_off..d_off + copy_w * 4];
                            for (d, &m) in d_row.chunks_exact_mut(4).zip(mask_row.iter()) {
                                if m == 0 {
                                    continue;
                                }
                                let ea = if full_op {
                                    u32::from(m)
                                } else {
                                    u32::from(fast_div255(u32::from(m) * op_u32))
                                };
                                if ea == 0 {
                                    continue;
                                }
                                if ea == 255 {
                                    d[0] = b;
                                    d[1] = g;
                                    d[2] = r;
                                    d[3] = 255;
                                } else {
                                    let inv_a = 255 - ea;
                                    d[0] = fast_div255(b32 * ea + u32::from(d[0]) * inv_a);
                                    d[1] = fast_div255(g32 * ea + u32::from(d[1]) * inv_a);
                                    d[2] = fast_div255(r32 * ea + u32::from(d[2]) * inv_a);
                                    d[3] = (ea + u32::from(fast_div255(u32::from(d[3]) * inv_a)))
                                        .min(255) as u8;
                                }
                            }
                        }
                    }
                    CachedGlyphPixels::ColorBgra {
                        left,
                        top,
                        width,
                        height,
                        bgra,
                    } => {
                        let gx0 = (phys.x + *left) as isize;
                        let gy0 = (phys.y - *top + line_y_i) as isize;
                        let bx0 = gx0.max(clip_x0 as isize) as usize;
                        let by0 = gy0.max(clip_y0 as isize) as usize;
                        let bx1 = (gx0 + *width as isize).min(clip_x1 as isize).max(0) as usize;
                        let by1 = (gy0 + *height as isize).min(clip_y1 as isize).max(0) as usize;
                        if bx0 >= bx1 || by0 >= by1 {
                            continue;
                        }
                        blit_premul_bgra_onto_premul_bgra(
                            dst_data,
                            dst_w,
                            bgra,
                            *width as usize,
                            gx0,
                            gy0,
                            bx0,
                            by0,
                            bx1,
                            by1,
                            false,
                            (op_u32 as f32) / 255.0,
                        );
                    }
                }
            }
        }
    }
}

/// Blends one solid color with coverage `cov` (`0..=255`) onto a single premul BGRA8 pixel.
#[cfg(feature = "tiny-skia")]
#[inline(always)]
fn blend_solid_px_premul_bgra(d: &mut [u8], r: u8, g: u8, b: u8, a: u8, cov_u8: u32) {
    let ea = if cov_u8 >= 255 {
        u32::from(a)
    } else {
        u32::from(fast_div255(u32::from(a) * cov_u8))
    };
    if ea == 0 {
        return;
    }
    if ea == 255 {
        d[0] = b;
        d[1] = g;
        d[2] = r;
        d[3] = 255;
    } else {
        let inv_a = 255 - ea;
        d[0] = fast_div255(u32::from(b) * ea + u32::from(d[0]) * inv_a);
        d[1] = fast_div255(u32::from(g) * ea + u32::from(d[1]) * inv_a);
        d[2] = fast_div255(u32::from(r) * ea + u32::from(d[2]) * inv_a);
        d[3] = (ea + u32::from(fast_div255(u32::from(d[3]) * inv_a))).min(255) as u8;
    }
}

/// Directly rasterizes a solid-color rounded/bordered quad (`Background::Color`, zero shadow)
/// onto premultiplied BGRA8 `dst` clipped to `[lx0..lx1, ly0..ly1]` using split-strip analytical
/// SDF for the 4 corner boxes and flat horizontal fills for interior/straight bands.
#[cfg(feature = "tiny-skia")]
#[allow(clippy::too_many_arguments)]
fn draw_solid_rounded_quad_premul_bgra(
    dst: &mut [u8],
    dst_w: usize,
    quad: &iced::advanced::renderer::Quad,
    bg_color: Color,
    scale: f32,
    lx0: usize,
    ly0: usize,
    lx1: usize,
    ly1: usize,
) {
    let bx = quad.bounds.x * scale;
    let by = quad.bounds.y * scale;
    let bw = quad.bounds.width * scale;
    let bh = quad.bounds.height * scale;
    if bw <= 0.0 || bh <= 0.0 {
        return;
    }
    let rx0 = bx.floor().max(lx0 as f32) as usize;
    let ry0 = by.floor().max(ly0 as f32) as usize;
    let rx1 = (bx + bw).ceil().min(lx1 as f32).max(0.0) as usize;
    let ry1 = (by + bh).ceil().min(ly1 as f32).max(0.0) as usize;
    if rx0 >= rx1 || ry0 >= ry1 {
        return;
    }

    let half_min = (quad.bounds.width * 0.5).min(quad.bounds.height * 0.5);
    let raw_r = <[f32; 4]>::from(quad.border.radius);
    let r_tl = raw_r[0].min(half_min) * scale;
    let r_tr = raw_r[1].min(half_min) * scale;
    let r_br = raw_r[2].min(half_min) * scale;
    let r_bl = raw_r[3].min(half_min) * scale;
    let r_phys = ResolvedCorners::from_px([r_tl, r_tr, r_br, r_bl]);
    let bw_phys = quad.border.width.min(half_min).max(0.0) * scale;
    let has_border = bw_phys > 0.0 && quad.border.color.a > 0.0;
    let has_bg = bg_color.a > 0.0;
    if !has_bg && !has_border {
        return;
    }

    let [bg_r, bg_g, bg_b, bg_a] = bg_color.into_rgba8();
    let [bd_r, bd_g, bd_b, bd_a] = quad.border.color.into_rgba8();

    let r_in = ResolvedCorners::from_px([
        (r_tl - bw_phys).max(0.0),
        (r_tr - bw_phys).max(0.0),
        (r_br - bw_phys).max(0.0),
        (r_bl - bw_phys).max(0.0),
    ]);
    let inner_w = (bw - 2.0 * bw_phys).max(0.0);
    let inner_h = (bh - 2.0 * bw_phys).max(0.0);

    let max_top = r_tl.max(r_tr).max(bw_phys) + 1.5;
    let max_bot = r_bl.max(r_br).max(bw_phys) + 1.5;
    let max_left = r_tl.max(r_bl).max(bw_phys) + 1.5;
    let max_right = r_tr.max(r_br).max(bw_phys) + 1.5;

    let mid_y0 = ((by + max_top).ceil().max(ry0 as f32) as usize).min(ry1);
    let mid_y1 = (((by + bh - max_bot).floor().max(mid_y0 as f32)) as usize).min(ry1);
    let mid_x0 = ((bx + max_left).ceil().max(rx0 as f32) as usize).min(rx1);
    let mid_x1 = (((bx + bw - max_right).floor().max(mid_x0 as f32)) as usize).min(rx1);

    let stride = dst_w * 4;

    let draw_sdf_span = |dst: &mut [u8], py: usize, sx0: usize, sx1: usize| {
        if sx0 >= sx1 {
            return;
        }
        let ly = (py as f32 + 0.5) - by;
        let row_off = py * stride;
        for px in sx0..sx1 {
            let lx = (px as f32 + 0.5) - bx;
            let d_out = rounded_rect_sdf(lx, ly, bw, bh, r_phys);
            let cov_out = (0.5 - d_out).clamp(0.0, 1.0);
            if cov_out <= 1e-4 {
                continue;
            }
            let d = &mut dst[row_off + px * 4..row_off + px * 4 + 4];
            if has_bg {
                let cov_u8 = (cov_out * 255.0 + 0.5) as u32;
                blend_solid_px_premul_bgra(d, bg_r, bg_g, bg_b, bg_a, cov_u8);
            }
            if has_border {
                let cov_in = if inner_w > 0.0 && inner_h > 0.0 {
                    let d_in = rounded_rect_sdf(
                        lx - bw_phys,
                        ly - bw_phys,
                        inner_w,
                        inner_h,
                        r_in,
                    );
                    (0.5 - d_in).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let bd_cov = (cov_out - cov_in).clamp(0.0, 1.0);
                if bd_cov > 1e-4 {
                    let cov_u8 = (bd_cov * 255.0 + 0.5) as u32;
                    blend_solid_px_premul_bgra(d, bd_r, bd_g, bd_b, bd_a, cov_u8);
                }
            }
        }
    };

    // Top band: SDF only in top-left & top-right corner boxes; flat horizontal spans in middle.
    for py in ry0..mid_y0 {
        draw_sdf_span(dst, py, rx0, mid_x0);
        if mid_x0 < mid_x1 {
            let ly = (py as f32 + 0.5) - by;
            let cov_out = (ly + 0.5).clamp(0.0, 1.0);
            if cov_out > 1e-4 {
                if has_bg {
                    let row_off = py * stride;
                    if cov_out >= 0.999 {
                        fill_solid_rect_premul_bgra(dst, dst_w, mid_x0, py, mid_x1, py + 1, bg_color);
                    } else {
                        let cov_u8 = (cov_out * 255.0 + 0.5) as u32;
                        for px in mid_x0..mid_x1 {
                            let d = &mut dst[row_off + px * 4..row_off + px * 4 + 4];
                            blend_solid_px_premul_bgra(d, bg_r, bg_g, bg_b, bg_a, cov_u8);
                        }
                    }
                }
                if has_border {
                    let cov_in = (ly - bw_phys + 0.5).clamp(0.0, 1.0);
                    let bd_cov = (cov_out - cov_in).clamp(0.0, 1.0);
                    if bd_cov > 1e-4 {
                        if bd_cov >= 0.999 {
                            fill_solid_rect_premul_bgra(
                                dst,
                                dst_w,
                                mid_x0,
                                py,
                                mid_x1,
                                py + 1,
                                quad.border.color,
                            );
                        } else {
                            let row_off = py * stride;
                            let cov_u8 = (bd_cov * 255.0 + 0.5) as u32;
                            for px in mid_x0..mid_x1 {
                                let d = &mut dst[row_off + px * 4..row_off + px * 4 + 4];
                                blend_solid_px_premul_bgra(d, bd_r, bd_g, bd_b, bd_a, cov_u8);
                            }
                        }
                    }
                }
            }
        }
        draw_sdf_span(dst, py, mid_x1, rx1);
    }

    // Middle band: flat horizontal fill for interior, SDF only for narrow left/right border strips.
    if mid_y0 < mid_y1 {
        if has_bg && mid_x0 < mid_x1 {
            fill_solid_rect_premul_bgra(dst, dst_w, mid_x0, mid_y0, mid_x1, mid_y1, bg_color);
        }
        for py in mid_y0..mid_y1 {
            draw_sdf_span(dst, py, rx0, mid_x0);
            draw_sdf_span(dst, py, mid_x1, rx1);
        }
    }

    // Bottom band: SDF only in bottom-left & bottom-right corner boxes; flat horizontal spans in middle.
    for py in mid_y1..ry1 {
        draw_sdf_span(dst, py, rx0, mid_x0);
        if mid_x0 < mid_x1 {
            let ly = (py as f32 + 0.5) - by;
            let cov_out = (bh - ly + 0.5).clamp(0.0, 1.0);
            if cov_out > 1e-4 {
                if has_bg {
                    let row_off = py * stride;
                    if cov_out >= 0.999 {
                        fill_solid_rect_premul_bgra(dst, dst_w, mid_x0, py, mid_x1, py + 1, bg_color);
                    } else {
                        let cov_u8 = (cov_out * 255.0 + 0.5) as u32;
                        for px in mid_x0..mid_x1 {
                            let d = &mut dst[row_off + px * 4..row_off + px * 4 + 4];
                            blend_solid_px_premul_bgra(d, bg_r, bg_g, bg_b, bg_a, cov_u8);
                        }
                    }
                }
                if has_border {
                    let cov_in = (bh - bw_phys - ly + 0.5).clamp(0.0, 1.0);
                    let bd_cov = (cov_out - cov_in).clamp(0.0, 1.0);
                    if bd_cov > 1e-4 {
                        if bd_cov >= 0.999 {
                            fill_solid_rect_premul_bgra(
                                dst,
                                dst_w,
                                mid_x0,
                                py,
                                mid_x1,
                                py + 1,
                                quad.border.color,
                            );
                        } else {
                            let row_off = py * stride;
                            let cov_u8 = (bd_cov * 255.0 + 0.5) as u32;
                            for px in mid_x0..mid_x1 {
                                let d = &mut dst[row_off + px * 4..row_off + px * 4 + 4];
                                blend_solid_px_premul_bgra(d, bd_r, bd_g, bd_b, bd_a, cov_u8);
                            }
                        }
                    }
                }
            }
        }
        draw_sdf_span(dst, py, mid_x1, rx1);
    }
}

/// Fills or SourceOver-blends a solid axis-aligned rectangle directly into premultiplied BGRA8.
#[cfg(feature = "tiny-skia")]
#[allow(clippy::too_many_arguments)]
fn fill_solid_rect_premul_bgra(
    dst: &mut [u8],
    dst_w: usize,
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
    color: Color,
) {
    if x0 >= x1 || y0 >= y1 || color.a <= 0.0 {
        return;
    }
    let [r, g, b, a] = color.into_rgba8();
    if a == 0 {
        return;
    }
    let stride = dst_w * 4;
    if a == 255 {
        let px = [b, g, r, 255u8];
        for y in y0..y1 {
            let row = &mut dst[y * stride + x0 * 4..y * stride + x1 * 4];
            for d in row.chunks_exact_mut(4) {
                d.copy_from_slice(&px);
            }
        }
    } else {
        let a32 = u32::from(a);
        let inv_a = 255 - a32;
        let sb = u32::from(b) * a32;
        let sg = u32::from(g) * a32;
        let sr = u32::from(r) * a32;
        for y in y0..y1 {
            let row = &mut dst[y * stride + x0 * 4..y * stride + x1 * 4];
            for d in row.chunks_exact_mut(4) {
                d[0] = fast_div255(sb + u32::from(d[0]) * inv_a);
                d[1] = fast_div255(sg + u32::from(d[1]) * inv_a);
                d[2] = fast_div255(sr + u32::from(d[2]) * inv_a);
                d[3] = (a32 + u32::from(fast_div255(u32::from(d[3]) * inv_a))).min(255) as u8;
            }
        }
    }
}

#[cfg(feature = "tiny-skia")]
#[inline(always)]
fn fast_div255(x: u32) -> u8 {
    let t = x + 128;
    ((t + (t >> 8)) >> 8) as u8
}

/// Blits straight RGBA8 `src` (`src_w x src_h`) onto premultiplied BGRA8 `dst` (`dst_w x dst_h`)
/// at physical offset `(img_x0, img_y0)` clipped strictly to `[bx0..bx1, by0..by1]` in one pass.
#[cfg(feature = "tiny-skia")]
#[allow(clippy::too_many_arguments)]
fn blit_straight_rgba_onto_premul_bgra(
    dst: &mut [u8],
    dst_w: usize,
    src: &[u8],
    src_w: usize,
    img_x0: isize,
    img_y0: isize,
    bx0: usize,
    by0: usize,
    bx1: usize,
    by1: usize,
    opacity: f32,
) {
    let full_opacity = opacity >= 0.999;
    let op_q = ((opacity.clamp(0.0, 1.0) * 256.0).round() as u32).min(256);
    if op_q == 0 {
        return;
    }
    let copy_w = bx1 - bx0;
    let sx0 = (bx0 as isize - img_x0) as usize;
    let src_stride = src_w * 4;
    let dst_stride = dst_w * 4;
    if full_opacity {
        for dy in by0..by1 {
            let sy = (dy as isize - img_y0) as usize;
            let s_off = sy * src_stride + sx0 * 4;
            let d_off = dy * dst_stride + bx0 * 4;
            let s_row = &src[s_off..s_off + copy_w * 4];
            let d_row = &mut dst[d_off..d_off + copy_w * 4];
            for (d, s) in d_row.chunks_exact_mut(4).zip(s_row.chunks_exact(4)) {
                let a = s[3];
                if a == 0 {
                    continue;
                }
                if a == 255 {
                    d[0] = s[2];
                    d[1] = s[1];
                    d[2] = s[0];
                    d[3] = 255;
                } else {
                    let a32 = u32::from(a);
                    let inv_a = 255 - a32;
                    d[0] = fast_div255(u32::from(s[2]) * a32 + u32::from(d[0]) * inv_a);
                    d[1] = fast_div255(u32::from(s[1]) * a32 + u32::from(d[1]) * inv_a);
                    d[2] = fast_div255(u32::from(s[0]) * a32 + u32::from(d[2]) * inv_a);
                    d[3] = (a32 + u32::from(fast_div255(u32::from(d[3]) * inv_a))).min(255) as u8;
                }
            }
        }
    } else {
        for dy in by0..by1 {
            let sy = (dy as isize - img_y0) as usize;
            let s_off = sy * src_stride + sx0 * 4;
            let d_off = dy * dst_stride + bx0 * 4;
            let s_row = &src[s_off..s_off + copy_w * 4];
            let d_row = &mut dst[d_off..d_off + copy_w * 4];
            for (d, s) in d_row.chunks_exact_mut(4).zip(s_row.chunks_exact(4)) {
                let sa = s[3];
                if sa == 0 {
                    continue;
                }
                let ea = ((u32::from(sa) * op_q + 128) >> 8).min(255);
                if ea == 0 {
                    continue;
                }
                let inv_a = 255 - ea;
                d[0] = fast_div255(u32::from(s[2]) * ea + u32::from(d[0]) * inv_a);
                d[1] = fast_div255(u32::from(s[1]) * ea + u32::from(d[1]) * inv_a);
                d[2] = fast_div255(u32::from(s[0]) * ea + u32::from(d[2]) * inv_a);
                d[3] = (ea + u32::from(fast_div255(u32::from(d[3]) * inv_a))).min(255) as u8;
            }
        }
    }
}

/// Blits premultiplied BGRA8 `src` (`src_w x src_h`) onto premultiplied BGRA8 `dst` (`dst_w x dst_h`)
/// at physical offset `(img_x0, img_y0)` clipped strictly to `[bx0..bx1, by0..by1]`.
#[cfg(feature = "tiny-skia")]
#[allow(clippy::too_many_arguments)]
fn blit_premul_bgra_onto_premul_bgra(
    dst: &mut [u8],
    dst_w: usize,
    src: &[u8],
    src_w: usize,
    img_x0: isize,
    img_y0: isize,
    bx0: usize,
    by0: usize,
    bx1: usize,
    by1: usize,
    all_opaque: bool,
    opacity: f32,
) {
    let full_opacity = opacity >= 0.999;
    let op_q = ((opacity.clamp(0.0, 1.0) * 256.0).round() as u32).min(256);
    if op_q == 0 {
        return;
    }
    let copy_w = bx1 - bx0;
    let sx0 = (bx0 as isize - img_x0) as usize;
    let src_stride = src_w * 4;
    let dst_stride = dst_w * 4;
    if full_opacity && all_opaque {
        let row_bytes = copy_w * 4;
        for dy in by0..by1 {
            let sy = (dy as isize - img_y0) as usize;
            let s_off = sy * src_stride + sx0 * 4;
            let d_off = dy * dst_stride + bx0 * 4;
            dst[d_off..d_off + row_bytes].copy_from_slice(&src[s_off..s_off + row_bytes]);
        }
        return;
    }
    if full_opacity {
        for dy in by0..by1 {
            let sy = (dy as isize - img_y0) as usize;
            let s_off = sy * src_stride + sx0 * 4;
            let d_off = dy * dst_stride + bx0 * 4;
            let s_row = &src[s_off..s_off + copy_w * 4];
            let d_row = &mut dst[d_off..d_off + copy_w * 4];
            for (d, s) in d_row.chunks_exact_mut(4).zip(s_row.chunks_exact(4)) {
                let sa = s[3];
                if sa == 0 {
                    continue;
                }
                if sa == 255 {
                    d.copy_from_slice(s);
                } else {
                    let inv_a = 255 - u32::from(sa);
                    d[0] = (u32::from(s[0]) + u32::from(fast_div255(u32::from(d[0]) * inv_a)))
                        .min(255) as u8;
                    d[1] = (u32::from(s[1]) + u32::from(fast_div255(u32::from(d[1]) * inv_a)))
                        .min(255) as u8;
                    d[2] = (u32::from(s[2]) + u32::from(fast_div255(u32::from(d[2]) * inv_a)))
                        .min(255) as u8;
                    d[3] = (u32::from(sa) + u32::from(fast_div255(u32::from(d[3]) * inv_a)))
                        .min(255) as u8;
                }
            }
        }
    } else {
        for dy in by0..by1 {
            let sy = (dy as isize - img_y0) as usize;
            let s_off = sy * src_stride + sx0 * 4;
            let d_off = dy * dst_stride + bx0 * 4;
            let s_row = &src[s_off..s_off + copy_w * 4];
            let d_row = &mut dst[d_off..d_off + copy_w * 4];
            for (d, s) in d_row.chunks_exact_mut(4).zip(s_row.chunks_exact(4)) {
                let sa = s[3];
                if sa == 0 {
                    continue;
                }
                let ea = ((u32::from(sa) * op_q + 128) >> 8).min(255);
                if ea == 0 {
                    continue;
                }
                let inv_a = 255 - ea;
                let sb = (u32::from(s[0]) * op_q + 128) >> 8;
                let sg = (u32::from(s[1]) * op_q + 128) >> 8;
                let sr = (u32::from(s[2]) * op_q + 128) >> 8;
                d[0] = (sb + u32::from(fast_div255(u32::from(d[0]) * inv_a))).min(255) as u8;
                d[1] = (sg + u32::from(fast_div255(u32::from(d[1]) * inv_a))).min(255) as u8;
                d[2] = (sr + u32::from(fast_div255(u32::from(d[2]) * inv_a))).min(255) as u8;
                d[3] = (ea + u32::from(fast_div255(u32::from(d[3]) * inv_a))).min(255) as u8;
            }
        }
    }
}

/// Decodes and prescales an `iced::widget::image::Handle` into cached premultiplied BGRA8 at
/// `(target_w, target_h)` so static photographs and scaled sprites blit in microseconds via memcpy.
#[cfg(feature = "tiny-skia")]
fn get_or_prescale_premul_bgra(
    handle: &widget_image::Handle,
    target_w: u32,
    target_h: u32,
    filter_linear: bool,
) -> Option<(std::rc::Rc<Vec<u8>>, bool)> {
    if target_w == 0 || target_h == 0 || target_w > 2048 || target_h > 2048 {
        return None;
    }
    let id = handle.id();
    let hit = FrameContext::with(|ctx| {
        let mut cache = ctx.backend.skia.premul_image_cache.borrow_mut();
        let pos = cache.iter().position(|e| {
            e.handle_id == id
                && e.target_w == target_w
                && e.target_h == target_h
                && e.filter_linear == filter_linear
        })?;
        let entry = cache.remove(pos);
        let res = (std::rc::Rc::clone(&entry.bgra), entry.all_opaque);
        cache.push(entry);
        Some(res)
    });
    if hit.is_some() {
        return hit;
    }

    let (src_w, src_h, src_bgra, src_opaque) = match handle {
        widget_image::Handle::Rgba {
            width,
            height,
            pixels,
            ..
        } => {
            let n = (*width as usize).checked_mul(*height as usize)?.checked_mul(4)?;
            if pixels.len() < n || *width == 0 || *height == 0 {
                return None;
            }
            let mut buf = vec![0u8; n];
            let mut opaque = true;
            for (d, s) in buf.chunks_exact_mut(4).zip(pixels[..n].chunks_exact(4)) {
                let a = s[3];
                if a == 255 {
                    d[0] = s[2];
                    d[1] = s[1];
                    d[2] = s[0];
                    d[3] = 255;
                } else {
                    opaque = false;
                    if a != 0 {
                        let a32 = u32::from(a);
                        d[0] = fast_div255(u32::from(s[2]) * a32);
                        d[1] = fast_div255(u32::from(s[1]) * a32);
                        d[2] = fast_div255(u32::from(s[0]) * a32);
                        d[3] = a;
                    }
                }
            }
            (*width, *height, buf, opaque)
        }
        widget_image::Handle::Bytes(_, _) | widget_image::Handle::Path(_, _) => {
            let img = iced_graphics::image::load(handle).ok()?;
            let w = img.width();
            let h = img.height();
            if w == 0 || h == 0 {
                return None;
            }
            let raw = img.as_raw();
            let n = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
            if raw.len() < n {
                return None;
            }
            let mut buf = vec![0u8; n];
            let mut opaque = true;
            for (d, s) in buf.chunks_exact_mut(4).zip(raw[..n].chunks_exact(4)) {
                let a = s[3];
                if a == 255 {
                    d[0] = s[2];
                    d[1] = s[1];
                    d[2] = s[0];
                    d[3] = 255;
                } else {
                    opaque = false;
                    if a != 0 {
                        let a32 = u32::from(a);
                        d[0] = fast_div255(u32::from(s[2]) * a32);
                        d[1] = fast_div255(u32::from(s[1]) * a32);
                        d[2] = fast_div255(u32::from(s[0]) * a32);
                        d[3] = a;
                    }
                }
            }
            (w, h, buf, opaque)
        }
    };

    let (final_bgra, final_opaque) = if src_w == target_w && src_h == target_h {
        (src_bgra, src_opaque)
    } else {
        let dst_len = (target_w as usize)
            .checked_mul(target_h as usize)?
            .checked_mul(4)?;
        let mut dst_buf = vec![0u8; dst_len];
        let src_pm = tiny_skia::PixmapRef::from_bytes(&src_bgra, src_w, src_h)?;
        let mut dst_pm = tiny_skia::PixmapMut::from_bytes(&mut dst_buf, target_w, target_h)?;
        let sx = (target_w as f32) / (src_w as f32);
        let sy = (target_h as f32) / (src_h as f32);
        dst_pm.draw_pixmap(
            0,
            0,
            src_pm,
            &tiny_skia::PixmapPaint {
                opacity: 1.0,
                blend_mode: tiny_skia::BlendMode::Source,
                quality: if filter_linear {
                    tiny_skia::FilterQuality::Bilinear
                } else {
                    tiny_skia::FilterQuality::Nearest
                },
            },
            tiny_skia::Transform::from_scale(sx, sy),
            None,
        );
        let all_op = if src_opaque {
            dst_buf.chunks_exact(4).all(|p| p[3] == 255)
        } else {
            false
        };
        (dst_buf, all_op)
    };

    let rc = std::rc::Rc::new(final_bgra);
    FrameContext::with(|ctx| {
        let mut cache = ctx.backend.skia.premul_image_cache.borrow_mut();
        if cache.len() >= 24 {
            cache.remove(0);
        }
        cache.push(CachedPremulImage {
            handle_id: id,
            target_w,
            target_h,
            filter_linear,
            all_opaque: final_opaque,
            bgra: std::rc::Rc::clone(&rc),
        });
    });
    Some((rc, final_opaque))
}

/// Fast hybrid `tiny-skia` rasterizer that replaces `tiny_skia::PixmapMut::draw_pixmap`'s slow
/// unclipped f32x8 `RasterPipeline` with a clipped 1-pass integer sprite blitter for axis-aligned
/// unrotated `Image::Raster` layers (photos, shadows, backdrop blurs, cached surfaces), while
/// delegating all vector quads, borders, text, and SVGs cleanly to `iced_tiny_skia::Renderer`
/// inside a tight damage-sized sub-pixmap.
#[cfg(feature = "tiny-skia")]
pub fn rasterize_skia_layers_fast(
    renderer: &mut iced_tiny_skia::Renderer,
    pixmap: &mut tiny_skia::PixmapMut<'_>,
    clip_mask: &mut tiny_skia::Mask,
    viewport: &iced_graphics::Viewport,
    damage: Rectangle,
    background_color: Color,
) {
    use iced::advanced::image::Renderer as ImageRenderer;
    use iced::advanced::svg::Renderer as SvgRenderer;
    use iced::advanced::text::Renderer as TextRenderer;
    use iced::advanced::Renderer as CoreRenderer;
    use iced_graphics::text::Text;

    let default_font = renderer.default_font();
    let default_size = renderer.default_size();
    let scale = viewport.scale_factor();
    let pw = pixmap.width();
    let ph = pixmap.height();
    let pw_u = pw as usize;

    let layers = renderer.layers();
    if !can_replay_skia_layers(layers) {
        renderer.draw(pixmap, clip_mask, viewport, &[damage], background_color);
        return;
    }

    let Some(dmg_rect) = PixelRect::from_extents_clamped(
        (damage.x * scale).floor(),
        (damage.y * scale).floor(),
        ((damage.x + damage.width) * scale).ceil(),
        ((damage.y + damage.height) * scale).ceil(),
        pw,
        ph,
    ) else {
        return;
    };
    let dx0 = dmg_rect.x0() as usize;
    let dy0 = dmg_rect.y0() as usize;
    let dx1 = dmg_rect.x1() as usize;
    let dy1 = dmg_rect.y1() as usize;
    let dw = dx1 - dx0;
    let dh = dy1 - dy0;
    if dw == 0 || dh == 0 {
        return;
    }

    // Check if there is any fast-blittable raster image, direct text, or partial damage.
    let is_partial = (dw * dh) < ((pw_u * ph as usize) * 3) / 4;
    let has_fast_work = is_partial
        || layers.iter().any(|l| {
            !l.text.is_empty()
                || l.images.iter().any(|img| {
                    matches!(
                        img,
                        iced_graphics::Image::Raster { image, bounds, .. }
                        if image.rotation == iced::Radians(0.0)
                            && image.border_radius == iced::border::Radius::default()
                            && bounds.width > 0.0
                            && bounds.height > 0.0
                    )
                })
        });
    if !has_fast_work {
        renderer.draw(pixmap, clip_mask, viewport, &[damage], background_color);
        return;
    }

    // Clear `dmg_rect` directly in `pixmap` with premultiplied BGRA `background_color`.
    let bg_pm = tiny_skia::Color::from_rgba(
        background_color.b,
        background_color.g,
        background_color.r,
        background_color.a,
    )
    .unwrap_or(tiny_skia::Color::TRANSPARENT)
    .premultiply()
    .to_color_u8();
    let bg_px = [bg_pm.red(), bg_pm.green(), bg_pm.blue(), bg_pm.alpha()];
    {
        let dst = pixmap.data_mut();
        let row_bytes = pw_u * 4;
        if bg_px == [0, 0, 0, 0] {
            for y in dy0..dy1 {
                dst[y * row_bytes + dx0 * 4..y * row_bytes + dx1 * 4].fill(0);
            }
        } else {
            for y in dy0..dy1 {
                for px in dst[y * row_bytes + dx0 * 4..y * row_bytes + dx1 * 4].chunks_exact_mut(4)
                {
                    px.copy_from_slice(&bg_px);
                }
            }
        }
    }

    // Deferred vector batch for rounded/bordered/gradient quads, SVGs, and complex images.
    // Stored as lightweight commands so we only rasterize into a TIGHT `(bw x bh)` scratch pixmap
    // using ONE persistent `aux_vector_renderer` (zero 960x640 mask clears, zero cache thrash!),
    // and only flush when a subsequent direct primitive actually overlaps `pending_bbox`.
    enum PendingCmd<'a> {
        Quad {
            clip: Rectangle,
            quad: iced::advanced::renderer::Quad,
            bg: iced::Background,
        },
        Image {
            clip: Rectangle,
            img: &'a iced_graphics::Image,
        },
        Editor {
            clip: Rectangle,
            editor: iced_graphics::text::Editor,
            position: iced::Point,
            color: Color,
            local_clip: Rectangle,
            tf: iced::Transformation,
        },
    }

    let mut pending_cmds: Vec<PendingCmd<'_>> = Vec::new();
    let mut pending_bbox: Option<(usize, usize, usize, usize)> = None;

    let expand_pending_bbox =
        |pending_bbox: &mut Option<(usize, usize, usize, usize)>, b: (usize, usize, usize, usize)| {
            if b.0 >= b.2 || b.1 >= b.3 {
                return;
            }
            *pending_bbox = Some(match *pending_bbox {
                Some((x0, y0, x1, y1)) => (x0.min(b.0), y0.min(b.1), x1.max(b.2), y1.max(b.3)),
                None => b,
            });
        };

    let flush_pending = |pending_cmds: &mut Vec<PendingCmd<'_>>,
                         pending_bbox: &mut Option<(usize, usize, usize, usize)>,
                         dst_data: &mut [u8]| {
        if pending_cmds.is_empty() {
            *pending_bbox = None;
            return;
        }
        let Some((px0, py0, px1, py1)) = pending_bbox.take() else {
            pending_cmds.clear();
            return;
        };
        let sub_w = (px1 - px0) as u32;
        let sub_h = (py1 - py0) as u32;
        if sub_w == 0 || sub_h == 0 {
            pending_cmds.clear();
            return;
        }
        let sub_x0_log = (px0 as f32) / scale;
        let sub_y0_log = (py0 as f32) / scale;
        let sub_log_w = (sub_w as f32) / scale;
        let sub_log_h = (sub_h as f32) / scale;
        let sub_stage = Rectangle::new(iced::Point::ORIGIN, iced::Size::new(sub_log_w, sub_log_h));
        let sub_shift = iced::Transformation::translate(-sub_x0_log, -sub_y0_log);

        FrameContext::with(|ctx| {
            let mut aux = ctx.backend.skia.aux_raster.borrow_mut();
            let Some(mut sub_mask) = aux.take_mask(sub_w, sub_h) else {
                pending_cmds.clear();
                return;
            };
            let pr = aux.vector_renderer_mut(default_font, default_size);
            pr.reset(sub_stage);
            for cmd in pending_cmds.drain(..) {
                let clip_shifted = match &cmd {
                    PendingCmd::Quad { clip, .. }
                    | PendingCmd::Image { clip, .. }
                    | PendingCmd::Editor { clip, .. } => {
                        if *clip == Rectangle::INFINITE {
                            None
                        } else {
                            let c = *clip * sub_shift;
                            let inter = c.intersection(&sub_stage).unwrap_or(sub_stage);
                            // Skip redundant `with_layer` when clip covers the whole tight `sub_stage`!
                            if inter.x <= 0.5
                                && inter.y <= 0.5
                                && (inter.x + inter.width) >= sub_log_w - 0.5
                                && (inter.y + inter.height) >= sub_log_h - 0.5
                            {
                                None
                            } else {
                                Some(inter)
                            }
                        }
                    }
                };
                let emit = |r: &mut iced_tiny_skia::Renderer| {
                    r.with_transformation(sub_shift, |r| match cmd {
                        PendingCmd::Quad { quad, bg, .. } => r.fill_quad(quad, bg),
                        PendingCmd::Image { img, .. } => match img {
                            iced_graphics::Image::Raster {
                                image,
                                bounds,
                                clip_bounds,
                            } => r.draw_image(image.clone(), *bounds, *clip_bounds),
                            iced_graphics::Image::Vector {
                                svg,
                                bounds,
                                clip_bounds,
                            } => r.draw_svg(svg.clone(), *bounds, *clip_bounds),
                        },
                        PendingCmd::Editor {
                            editor,
                            position,
                            color,
                            local_clip,
                            tf,
                            ..
                        } => {
                            r.with_transformation(tf, |r| {
                                r.fill_editor(&editor, position, color, local_clip);
                            });
                        }
                    });
                };
                if let Some(c) = clip_shifted {
                    pr.with_layer(c, emit);
                } else {
                    emit(pr);
                }
            }
            let sub_vp = iced_graphics::Viewport::with_physical_size(
                iced::Size::new(sub_w, sub_h),
                scale,
            );
            let AuxRasterScratch {
                ref mut pm_bytes,
                ref mut vector_renderer,
                ..
            } = *aux;
            let len = (sub_w as usize) * (sub_h as usize) * 4;
            if pm_bytes.len() < len {
                pm_bytes.resize(len, 0);
            }
            if let Some(pr) = vector_renderer.as_mut()
                && let Some(mut sub_pm) = tiny_skia::PixmapMut::from_bytes(&mut pm_bytes[..len], sub_w, sub_h)
            {
                pr.draw(&mut sub_pm, &mut sub_mask, &sub_vp, &[sub_stage], Color::TRANSPARENT);
                blit_premul_bgra_onto_premul_bgra(
                    dst_data,
                    pw_u,
                    sub_pm.as_ref().data(),
                    sub_w as usize,
                    px0 as isize,
                    py0 as isize,
                    px0,
                    py0,
                    px1,
                    py1,
                    false,
                    1.0,
                );
            }
            aux.recycle_mask(sub_mask);
        });
    };

    let flush_if_overlaps = |pending_cmds: &mut Vec<PendingCmd<'_>>,
                             pending_bbox: &mut Option<(usize, usize, usize, usize)>,
                             dst_data: &mut [u8],
                             rx0: usize,
                             ry0: usize,
                             rx1: usize,
                             ry1: usize| {
        if let Some((px0, py0, px1, py1)) = *pending_bbox
            && rx0 < px1
            && rx1 > px0
            && ry0 < py1
            && ry1 > py0
        {
            flush_pending(pending_cmds, pending_bbox, dst_data);
        }
    };

    let dst_data = pixmap.data_mut();
    for l in layers {
        if l.quads.is_empty() && l.images.is_empty() && l.text.is_empty() {
            continue;
        }
        let layer_clip_phys = if l.bounds == Rectangle::INFINITE {
            (dx0, dy0, dx1, dy1)
        } else {
            let Some(lr) = PixelRect::from_extents_clamped(
                (l.bounds.x * scale).floor(),
                (l.bounds.y * scale).floor(),
                ((l.bounds.x + l.bounds.width) * scale).ceil(),
                ((l.bounds.y + l.bounds.height) * scale).ceil(),
                pw,
                ph,
            )
            .and_then(|r| r.intersect(dmg_rect)) else {
                continue;
            };
            (
                lr.x0() as usize,
                lr.y0() as usize,
                lr.x1() as usize,
                lr.y1() as usize,
            )
        };
        let (lx0, ly0, lx1, ly1) = layer_clip_phys;
        if lx0 >= lx1 || ly0 >= ly1 {
            continue;
        }

        // 1. Quads: direct integer fill for plain solid rects & split-strip SDF for solid rounded/bordered
        //    quads (zero `tiny_skia::fill_path`, zero `sub_pm`); tight deferred batch for gradients/shadows.
        for &(quad, bg) in &l.quads {
            let pad = quad.shadow.blur_radius.ceil()
                + quad.shadow.offset.x.abs().max(quad.shadow.offset.y.abs())
                + 2.0;
            let qx0 = ((quad.bounds.x - pad) * scale).floor().max(lx0 as f32) as usize;
            let qy0 = ((quad.bounds.y - pad) * scale).floor().max(ly0 as f32) as usize;
            let qx1 = ((quad.bounds.x + quad.bounds.width + pad) * scale)
                .ceil()
                .min(lx1 as f32)
                .max(0.0) as usize;
            let qy1 = ((quad.bounds.y + quad.bounds.height + pad) * scale)
                .ceil()
                .min(ly1 as f32)
                .max(0.0) as usize;
            if qx0 >= qx1 || qy0 >= qy1 {
                continue;
            }
            if let iced::Background::Color(c) = bg
                && quad.shadow.color.a <= 0.0
            {
                if quad.border.width <= 0.0
                    && quad.border.radius == iced::border::Radius::default()
                {
                    let rx0 = (quad.bounds.x * scale).round().max(lx0 as f32) as usize;
                    let ry0 = (quad.bounds.y * scale).round().max(ly0 as f32) as usize;
                    let rx1 = ((quad.bounds.x + quad.bounds.width) * scale)
                        .round()
                        .min(lx1 as f32)
                        .max(0.0) as usize;
                    let ry1 = ((quad.bounds.y + quad.bounds.height) * scale)
                        .round()
                        .min(ly1 as f32)
                        .max(0.0) as usize;
                    if rx0 < rx1 && ry0 < ry1 {
                        flush_if_overlaps(
                            &mut pending_cmds,
                            &mut pending_bbox,
                            dst_data,
                            rx0,
                            ry0,
                            rx1,
                            ry1,
                        );
                        fill_solid_rect_premul_bgra(dst_data, pw_u, rx0, ry0, rx1, ry1, c);
                    }
                } else {
                    flush_if_overlaps(
                        &mut pending_cmds,
                        &mut pending_bbox,
                        dst_data,
                        qx0,
                        qy0,
                        qx1,
                        qy1,
                    );
                    draw_solid_rounded_quad_premul_bgra(
                        dst_data, pw_u, &quad, c, scale, lx0, ly0, lx1, ly1,
                    );
                }
            } else {
                expand_pending_bbox(&mut pending_bbox, (qx0, qy0, qx1, qy1));
                pending_cmds.push(PendingCmd::Quad {
                    clip: l.bounds,
                    quad,
                    bg,
                });
            }
        }

        // 2. Images: fast-blit axis-aligned unrotated `Image::Raster` directly into `dst_data`,
        //    delegating rotated / rounded / SVG images to tight `pending_cmds`.
        for img in &l.images {
            let mut handled_fast = false;
            if let iced_graphics::Image::Raster { image, bounds, .. } = img
                && image.rotation == iced::Radians(0.0)
                && image.border_radius == iced::border::Radius::default()
                && bounds.width > 0.0
                && bounds.height > 0.0
            {
                let target_w = (bounds.width * scale).round().max(1.0) as u32;
                let target_h = (bounds.height * scale).round().max(1.0) as u32;
                let img_x0 = (bounds.x * scale).round() as isize;
                let img_y0 = (bounds.y * scale).round() as isize;
                let bx0 = (img_x0.max(lx0 as isize)) as usize;
                let by0 = (img_y0.max(ly0 as isize)) as usize;
                let bx1 = ((img_x0 + target_w as isize).min(lx1 as isize)).max(0) as usize;
                let by1 = ((img_y0 + target_h as isize).min(ly1 as isize)).max(0) as usize;
                if bx0 >= bx1 || by0 >= by1 {
                    handled_fast = true;
                } else {
                    let is_1to1_rgba = matches!(
                        &image.handle,
                        widget_image::Handle::Rgba { width, height, pixels, .. }
                        if *width == target_w
                            && *height == target_h
                            && pixels.len() >= (*width as usize) * (*height as usize) * 4
                    );
                    if is_1to1_rgba {
                        if let widget_image::Handle::Rgba { width, pixels, .. } = &image.handle {
                            flush_if_overlaps(
                                &mut pending_cmds,
                                &mut pending_bbox,
                                dst_data,
                                bx0,
                                by0,
                                bx1,
                                by1,
                            );
                            blit_straight_rgba_onto_premul_bgra(
                                dst_data,
                                pw_u,
                                pixels,
                                *width as usize,
                                img_x0,
                                img_y0,
                                bx0,
                                by0,
                                bx1,
                                by1,
                                image.opacity,
                            );
                            handled_fast = true;
                        }
                    } else if let Some((bgra, all_opaque)) = get_or_prescale_premul_bgra(
                        &image.handle,
                        target_w,
                        target_h,
                        image.filter_method == adv_image::FilterMethod::Linear,
                    ) {
                        flush_if_overlaps(
                            &mut pending_cmds,
                            &mut pending_bbox,
                            dst_data,
                            bx0,
                            by0,
                            bx1,
                            by1,
                        );
                        blit_premul_bgra_onto_premul_bgra(
                            dst_data,
                            pw_u,
                            &bgra,
                            target_w as usize,
                            img_x0,
                            img_y0,
                            bx0,
                            by0,
                            bx1,
                            by1,
                            all_opaque,
                            image.opacity,
                        );
                        handled_fast = true;
                    }
                }
            }

            if !handled_fast {
                let ib = match img {
                    iced_graphics::Image::Raster { bounds, .. }
                    | iced_graphics::Image::Vector { bounds, .. } => *bounds,
                };
                let ix0 = (ib.x * scale - 2.0).floor().max(lx0 as f32) as usize;
                let iy0 = (ib.y * scale - 2.0).floor().max(ly0 as f32) as usize;
                let ix1 = ((ib.x + ib.width) * scale + 2.0)
                    .ceil()
                    .min(lx1 as f32)
                    .max(0.0) as usize;
                let iy1 = ((ib.y + ib.height) * scale + 2.0)
                    .ceil()
                    .min(ly1 as f32)
                    .max(0.0) as usize;
                if ix0 < ix1 && iy0 < iy1 {
                    expand_pending_bbox(&mut pending_bbox, (ix0, iy0, ix1, iy1));
                    pending_cmds.push(PendingCmd::Image {
                        clip: l.bounds,
                        img,
                    });
                }
            }
        }

        // 3. Text: blit `Paragraph` and `Raw` directly via persistent `FastGlyphCache` (zero
        //    per-glyph `tiny_skia::draw_pixmap` overhead, zero `sub_pm` intermediate!).
        if !l.text.is_empty() {
            let scale_tf = iced::Transformation::scale(scale);
            for item in &l.text {
                let item_tf = item.transformation();
                let item_clip_phys = if item.clip_bounds() == Rectangle::INFINITE {
                    (lx0, ly0, lx1, ly1)
                } else {
                    let cb = item.clip_bounds() * scale_tf;
                    let cx0 = cb.x.floor().max(lx0 as f32) as usize;
                    let cy0 = cb.y.floor().max(ly0 as f32) as usize;
                    let cx1 = (cb.x + cb.width).ceil().min(lx1 as f32).max(0.0) as usize;
                    let cy1 = (cb.y + cb.height).ceil().min(ly1 as f32).max(0.0) as usize;
                    if cx0 >= cx1 || cy0 >= cy1 {
                        continue;
                    }
                    (cx0, cy0, cx1, cy1)
                };
                for t in item.as_slice() {
                    match t {
                        Text::Paragraph {
                            paragraph,
                            position,
                            color,
                            clip_bounds,
                            transformation,
                        } => {
                            if let Some(p) = paragraph.upgrade() {
                                let full_tf = scale_tf * item_tf * *transformation;
                                let (cx0, cy0, cx1, cy1) = if clip_bounds.x.is_finite()
                                    && clip_bounds.y.is_finite()
                                    && clip_bounds.width.is_finite()
                                    && clip_bounds.height.is_finite()
                                {
                                    let cb = *clip_bounds * full_tf;
                                    let cx0 = cb.x.floor().max(item_clip_phys.0 as f32) as usize;
                                    let cy0 = cb.y.floor().max(item_clip_phys.1 as f32) as usize;
                                    let cx1 = (cb.x + cb.width)
                                        .ceil()
                                        .min(item_clip_phys.2 as f32)
                                        .max(0.0) as usize;
                                    let cy1 = (cb.y + cb.height)
                                        .ceil()
                                        .min(item_clip_phys.3 as f32)
                                        .max(0.0) as usize;
                                    (cx0, cy0, cx1, cy1)
                                } else {
                                    item_clip_phys
                                };
                                if cx0 >= cx1 || cy0 >= cy1 {
                                    continue;
                                }
                                use iced::advanced::text::Paragraph as _;
                                let pb = Rectangle::new(*position, p.min_bounds()) * full_tf;
                                let bx0 = (pb.x - 4.0).floor().max(cx0 as f32) as usize;
                                let by0 = (pb.y - 4.0).floor().max(cy0 as f32) as usize;
                                let bx1 = (pb.x + pb.width + 4.0)
                                    .ceil()
                                    .min(cx1 as f32)
                                    .max(0.0) as usize;
                                let by1 = (pb.y + pb.height + 4.0)
                                    .ceil()
                                    .min(cy1 as f32)
                                    .max(0.0) as usize;
                                if bx0 >= bx1 || by0 >= by1 {
                                    continue;
                                }
                                flush_if_overlaps(
                                    &mut pending_cmds,
                                    &mut pending_bbox,
                                    dst_data,
                                    bx0,
                                    by0,
                                    bx1,
                                    by1,
                                );
                                FrameContext::with(|ctx| {
                                    ctx.backend.skia.fast_glyph_cache.borrow_mut().draw_buffer(
                                        p.buffer(),
                                        *position,
                                        *color,
                                        full_tf,
                                        dst_data,
                                        pw_u,
                                        cx0,
                                        cy0,
                                        cx1,
                                        cy1,
                                    );
                                });
                            }
                        }
                        Text::Raw {
                            raw,
                            transformation,
                        } => {
                            if let Some(buf) = raw.buffer.upgrade() {
                                let full_tf = scale_tf * item_tf * *transformation;
                                let (cx0, cy0, cx1, cy1) = if raw.clip_bounds.x.is_finite()
                                    && raw.clip_bounds.y.is_finite()
                                    && raw.clip_bounds.width.is_finite()
                                    && raw.clip_bounds.height.is_finite()
                                {
                                    let cb = raw.clip_bounds * full_tf;
                                    let cx0 = cb.x.floor().max(item_clip_phys.0 as f32) as usize;
                                    let cy0 = cb.y.floor().max(item_clip_phys.1 as f32) as usize;
                                    let cx1 = (cb.x + cb.width)
                                        .ceil()
                                        .min(item_clip_phys.2 as f32)
                                        .max(0.0) as usize;
                                    let cy1 = (cb.y + cb.height)
                                        .ceil()
                                        .min(item_clip_phys.3 as f32)
                                        .max(0.0) as usize;
                                    (cx0, cy0, cx1, cy1)
                                } else {
                                    item_clip_phys
                                };
                                if cx0 >= cx1 || cy0 >= cy1 {
                                    continue;
                                }
                                flush_if_overlaps(
                                    &mut pending_cmds,
                                    &mut pending_bbox,
                                    dst_data,
                                    cx0,
                                    cy0,
                                    cx1,
                                    cy1,
                                );
                                FrameContext::with(|ctx| {
                                    ctx.pin_text_buffer(&buf);
                                    ctx.backend.skia.fast_glyph_cache.borrow_mut().draw_buffer(
                                        &buf,
                                        raw.position,
                                        raw.color,
                                        full_tf,
                                        dst_data,
                                        pw_u,
                                        cx0,
                                        cy0,
                                        cx1,
                                        cy1,
                                    );
                                });
                            }
                        }
                        Text::Editor {
                            editor,
                            position,
                            color,
                            clip_bounds,
                            transformation,
                        } => {
                            if let Some(e) = editor.upgrade() {
                                expand_pending_bbox(&mut pending_bbox, item_clip_phys);
                                pending_cmds.push(PendingCmd::Editor {
                                    clip: l.bounds,
                                    editor: e,
                                    position: *position,
                                    color: *color,
                                    local_clip: *clip_bounds,
                                    tf: item_tf * *transformation,
                                });
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    flush_pending(&mut pending_cmds, &mut pending_bbox, dst_data);
}

#[cfg(feature = "tiny-skia")]
fn can_replay_skia_layers(layers: &[iced_tiny_skia::Layer]) -> bool {
    use iced_graphics::text::Text;

    for l in layers {
        if !l.primitives.is_empty() {
            return false;
        }
        for item in &l.text {
            for t in item.as_slice() {
                match t {
                    Text::Paragraph { paragraph, .. } => {
                        if paragraph.upgrade().is_none() {
                            return false;
                        }
                    }
                    Text::Editor { editor, .. } => {
                        if editor.upgrade().is_none() {
                            return false;
                        }
                    }
                    Text::Raw { raw, .. } => {
                        if raw.buffer.upgrade().is_none() {
                            return false;
                        }
                    }
                    _ => return false,
                }
            }
        }
    }
    true
}

#[cfg(feature = "tiny-skia")]
fn replay_skia_layers(dst: &mut iced_tiny_skia::Renderer, layers: &[iced_tiny_skia::Layer]) {
    use iced::advanced::image::Renderer as ImageRenderer;
    use iced::advanced::svg::Renderer as SvgRenderer;
    use iced::advanced::text::Renderer as TextRenderer;
    use iced::advanced::Renderer as CoreRenderer;
    use iced_graphics::text::Text;

    for l in layers {
        if l.quads.is_empty() && l.images.is_empty() && l.text.is_empty() {
            continue;
        }
        let replay_inner = |r: &mut iced_tiny_skia::Renderer| {
            for &(quad, bg) in &l.quads {
                r.fill_quad(quad, bg);
            }
            for img in &l.images {
                match img {
                    iced_graphics::Image::Raster {
                        image,
                        bounds,
                        clip_bounds,
                    } => {
                        r.draw_image(image.clone(), *bounds, *clip_bounds);
                    }
                    iced_graphics::Image::Vector {
                        svg,
                        bounds,
                        clip_bounds,
                    } => {
                        r.draw_svg(svg.clone(), *bounds, *clip_bounds);
                    }
                }
            }
            for item in &l.text {
                let item_tf = item.transformation();
                let item_clip = item.clip_bounds();
                let replay_item = |r: &mut iced_tiny_skia::Renderer| {
                    for t in item.as_slice() {
                        match t {
                            Text::Paragraph {
                                paragraph,
                                position,
                                color,
                                clip_bounds,
                                transformation,
                            } => {
                                if let Some(p) = paragraph.upgrade() {
                                    let s = current_render_scale().clamp(1.0, 3.0);
                                    let snapped = iced::Point::new(
                                        (position.x * s).round() / s,
                                        (position.y * s).round() / s,
                                    );
                                    r.with_transformation(item_tf * *transformation, |r| {
                                        r.fill_paragraph(&p, snapped, *color, *clip_bounds);
                                    });
                                }
                            }
                            Text::Editor {
                                editor,
                                position,
                                color,
                                clip_bounds,
                                transformation,
                            } => {
                                if let Some(e) = editor.upgrade() {
                                    r.with_transformation(item_tf * *transformation, |r| {
                                        r.fill_editor(&e, *position, *color, *clip_bounds);
                                    });
                                }
                            }
                            Text::Raw {
                                raw,
                                transformation,
                            } => {
                                if let Some(buf) = raw.buffer.upgrade() {
                                    FrameContext::with(|fc| fc.pin_text_buffer(&buf));
                                    let mut raw_copy = raw.clone();
                                    raw_copy.buffer = std::sync::Arc::downgrade(&buf);
                                    r.with_transformation(item_tf * *transformation, |r| {
                                        iced_graphics::text::Renderer::fill_raw(r, raw_copy);
                                    });
                                }
                            }
                            _ => {}
                        }
                    }
                };
                if item_clip == Rectangle::INFINITE {
                    replay_item(r);
                } else {
                    r.with_layer(item_clip, replay_item);
                }
            }
        };
        if l.bounds == Rectangle::INFINITE {
            replay_inner(dst);
        } else {
            dst.with_layer(l.bounds, replay_inner);
        }
    }
}

#[cfg(feature = "tiny-skia")]
#[inline]
fn hash_bytes_u64(mut h: u64, bytes: &[u8]) -> u64 {
    let mut chunks = bytes.chunks_exact(8);
    for c in &mut chunks {
        h = (h.rotate_left(5) ^ u64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]))
            .wrapping_mul(0x517c_c1b7_2722_0a95);
    }
    let rem = chunks.remainder();
    if !rem.is_empty() {
        let mut tail = [0u8; 8];
        tail[..rem.len()].copy_from_slice(rem);
        h = (h.rotate_left(5) ^ u64::from_le_bytes(tail)).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
    h
}

/// Structural hash over an `iced_tiny_skia` layer stack including `Text::Paragraph`,
/// `Text::Raw` (by pinned `Arc<ct::Buffer>` pointer identity), and `Text::Cached`, used by both
/// the `tiny-skia` backdrop flush cache and transform/zoom warp LRU cache to skip redundant CPU
/// rasterization on warm frames.
#[cfg(feature = "tiny-skia")]
pub(crate) fn hash_skia_layers_with_text(layers: &[iced_tiny_skia::Layer]) -> Option<u64> {
    use iced_graphics::text::Text;
    use std::hash::{Hash, Hasher};

    #[inline]
    fn mix(h: u64, v: u64) -> u64 {
        (h.rotate_left(5) ^ v).wrapping_mul(0x517c_c1b7_2722_0a95)
    }
    #[inline]
    fn mix_rect(mut h: u64, r: Rectangle) -> u64 {
        h = mix(h, u64::from(r.x.to_bits()));
        h = mix(h, u64::from(r.y.to_bits()));
        h = mix(h, u64::from(r.width.to_bits()));
        mix(h, u64::from(r.height.to_bits()))
    }
    #[inline]
    fn mix_color(mut h: u64, c: Color) -> u64 {
        h = mix(h, u64::from(c.r.to_bits()));
        h = mix(h, u64::from(c.g.to_bits()));
        h = mix(h, u64::from(c.b.to_bits()));
        mix(h, u64::from(c.a.to_bits()))
    }
    #[inline]
    fn mix_tf(mut h: u64, tf: iced::Transformation) -> u64 {
        for &v in tf.as_ref() {
            h = mix(h, u64::from(v.to_bits()));
        }
        h
    }
    #[inline]
    fn mix_cosmic_buffer(mut h: u64, buf: &iced_graphics::text::cosmic_text::Buffer) -> u64 {
        let metrics = buf.metrics();
        let (bw, bh) = buf.size();
        h = mix(h, u64::from(metrics.font_size.to_bits()));
        h = mix(h, u64::from(metrics.line_height.to_bits()));
        h = mix(h, u64::from(bw.unwrap_or(-1.0).to_bits()));
        h = mix(h, u64::from(bh.unwrap_or(-1.0).to_bits()));
        let wrap_code = match buf.wrap() {
            iced_graphics::text::cosmic_text::Wrap::None => 0u64,
            iced_graphics::text::cosmic_text::Wrap::Glyph => 1,
            iced_graphics::text::cosmic_text::Wrap::Word => 2,
            iced_graphics::text::cosmic_text::Wrap::WordOrGlyph => 3,
        };
        h = mix(h, wrap_code);
        h = mix(h, buf.lines.len() as u64);
        for line in &buf.lines {
            h = hash_bytes_u64(h, line.text().as_bytes());
            h = mix(h, line.text().len() as u64);
            let align_code = match line.align() {
                None => 0u64,
                Some(iced_graphics::text::cosmic_text::Align::Left) => 1,
                Some(iced_graphics::text::cosmic_text::Align::Right) => 2,
                Some(iced_graphics::text::cosmic_text::Align::Center) => 3,
                Some(iced_graphics::text::cosmic_text::Align::Justified) => 4,
                Some(iced_graphics::text::cosmic_text::Align::End) => 5,
            };
            h = mix(h, align_code);
            let mut dh = std::collections::hash_map::DefaultHasher::new();
            line.attrs_list().defaults().hash(&mut dh);
            for (range, attrs) in line.attrs_list().spans_iter() {
                range.hash(&mut dh);
                attrs.hash(&mut dh);
            }
            h = mix(h, dh.finish());
        }
        for run in buf.layout_runs() {
            h = mix(h, u64::from(run.line_y.to_bits()));
            h = mix(h, run.glyphs.len() as u64);
            for glyph in run.glyphs {
                let phys = glyph.physical((0.0, 0.0), 1.0);
                let mut dh = std::collections::hash_map::DefaultHasher::new();
                phys.cache_key.hash(&mut dh);
                h = mix(h, dh.finish());
                h = mix(h, (phys.x as i64) as u64);
                h = mix(h, (phys.y as i64) as u64);
                let col_u64 = match glyph.color_opt {
                    Some(c) => (1u64 << 32) | u64::from(c.0),
                    None => 0,
                };
                h = mix(h, col_u64);
            }
        }
        h
    }

    let mut h = 0x517c_c1b7_2722_0a95u64;
    h = mix(h, layers.len() as u64);
    for layer in layers {
        if !layer.primitives.is_empty() {
            return None;
        }
        h = mix_rect(h, layer.bounds);
        h = mix(h, layer.quads.len() as u64);
        for (q, bg) in &layer.quads {
            h = mix_rect(h, q.bounds);
            h = mix_color(h, q.border.color);
            h = mix(h, u64::from(q.border.width.to_bits()));
            h = mix(h, u64::from(q.border.radius.top_left.to_bits()));
            h = mix(h, u64::from(q.border.radius.top_right.to_bits()));
            h = mix(h, u64::from(q.border.radius.bottom_right.to_bits()));
            h = mix(h, u64::from(q.border.radius.bottom_left.to_bits()));
            h = mix_color(h, q.shadow.color);
            h = mix(h, u64::from(q.shadow.offset.x.to_bits()));
            h = mix(h, u64::from(q.shadow.offset.y.to_bits()));
            h = mix(h, u64::from(q.shadow.blur_radius.to_bits()));
            h = mix(h, u64::from(q.snap));
            match bg {
                iced::Background::Color(c) => h = mix_color(h, *c),
                iced::Background::Gradient(_) => return None,
            }
        }
        h = mix(h, layer.images.len() as u64);
        for img in &layer.images {
            match img {
                iced_graphics::Image::Raster {
                    image,
                    bounds,
                    clip_bounds,
                } => {
                    h = mix_rect(h, *bounds);
                    h = mix_rect(h, *clip_bounds);
                    let mut dh = std::collections::hash_map::DefaultHasher::new();
                    image.handle.id().hash(&mut dh);
                    h = mix(h, dh.finish());
                    h = mix(h, u64::from(image.opacity.to_bits()));
                    h = mix(h, u64::from(image.rotation.0.to_bits()));
                    h = mix(h, u64::from(image.border_radius.top_left.to_bits()));
                    h = mix(h, u64::from(image.border_radius.top_right.to_bits()));
                    h = mix(h, u64::from(image.border_radius.bottom_right.to_bits()));
                    h = mix(h, u64::from(image.border_radius.bottom_left.to_bits()));
                    let fm = match image.filter_method {
                        adv_image::FilterMethod::Linear => 0u64,
                        adv_image::FilterMethod::Nearest => 1u64,
                    };
                    h = mix(h, fm | (u64::from(image.snap) << 1));
                }
                iced_graphics::Image::Vector {
                    svg,
                    bounds,
                    clip_bounds,
                } => {
                    h = mix_rect(h, *bounds);
                    h = mix_rect(h, *clip_bounds);
                    h = mix(h, svg.handle.id());
                    h = mix(h, u64::from(svg.opacity.to_bits()));
                    h = mix(h, u64::from(svg.rotation.0.to_bits()));
                    match svg.color {
                        Some(c) => {
                            h = mix(h, 1);
                            h = mix_color(h, c);
                        }
                        None => h = mix(h, 0),
                    }
                }
            }
        }
        h = mix(h, layer.text.len() as u64);
        for item in &layer.text {
            h = mix_rect(h, item.clip_bounds());
            h = mix_tf(h, item.transformation());
            for t in item.as_slice() {
                match t {
                    Text::Paragraph {
                        paragraph,
                        position,
                        color,
                        clip_bounds,
                        transformation,
                    } => {
                        let p = paragraph.upgrade()?;
                        h = mix(h, 0x5041_5241);
                        h = mix_cosmic_buffer(h, p.buffer());
                        h = mix(h, u64::from(position.x.to_bits()));
                        h = mix(h, u64::from(position.y.to_bits()));
                        h = mix_color(h, *color);
                        h = mix_rect(h, *clip_bounds);
                        h = mix_tf(h, *transformation);
                    }
                    Text::Raw {
                        raw,
                        transformation,
                    } => {
                        let buf = raw.buffer.upgrade()?;
                        h = mix(h, 0x5241_5701);
                        h = mix_cosmic_buffer(h, &buf);
                        h = mix(h, u64::from(raw.position.x.to_bits()));
                        h = mix(h, u64::from(raw.position.y.to_bits()));
                        h = mix_color(h, raw.color);
                        h = mix_rect(h, raw.clip_bounds);
                        h = mix_tf(h, *transformation);
                    }
                    Text::Cached {
                        content,
                        bounds,
                        color,
                        size,
                        line_height,
                        font,
                        align_x,
                        align_y,
                        shaping,
                        clip_bounds,
                    } => {
                        h = mix(h, 0x4341_4348);
                        h = hash_bytes_u64(h, content.as_bytes());
                        h = mix_rect(h, *bounds);
                        h = mix_color(h, *color);
                        h = mix(h, u64::from(size.0.to_bits()));
                        h = mix(h, u64::from(line_height.0.to_bits()));
                        let mut dh = std::collections::hash_map::DefaultHasher::new();
                        font.hash(&mut dh);
                        align_x.hash(&mut dh);
                        align_y.hash(&mut dh);
                        shaping.hash(&mut dh);
                        h = mix(h, dh.finish());
                        h = mix_rect(h, *clip_bounds);
                    }
                    Text::Editor { .. } => return None,
                }
            }
        }
    }
    Some(h)
}

/// Fast structural hash over an `iced_tiny_skia` layer stack (quads, images, and content-addressed
/// text paragraphs/raw buffers) used to skip redundant offscreen software rasterizations when
/// backdrop primitives are unchanged.
#[cfg(feature = "tiny-skia")]
pub(crate) fn hash_skia_layers(layers: &[iced_tiny_skia::Layer]) -> Option<u64> {
    hash_skia_layers_with_text(layers)
}

#[cfg(feature = "tiny-skia")]
#[inline]
fn layers_are_empty(layers: &[iced_tiny_skia::Layer]) -> bool {
    layers.is_empty()
        || layers.iter().all(|l| {
            l.quads.is_empty()
                && l.images.is_empty()
                && l.text.is_empty()
                && l.primitives.is_empty()
        })
}

/// Computes the tight physical pixel bounding box covering every primitive in `layers`.
#[cfg(feature = "tiny-skia")]
fn layers_tight_bounds(
    layers: &[iced_tiny_skia::Layer],
    scale: f32,
    full_w: u32,
    full_h: u32,
    clip_rect: Option<PixelRect>,
) -> Option<(usize, usize, usize, usize)> {
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let mut expand = |r: Rectangle| {
        if r.width > 0.0 && r.height > 0.0 {
            min_x = min_x.min(r.x);
            min_y = min_y.min(r.y);
            max_x = max_x.max(r.x + r.width);
            max_y = max_y.max(r.y + r.height);
        }
    };
    for l in layers {
        for (q, _) in &l.quads {
            let pad = q.shadow.blur_radius.ceil()
                + q.shadow.offset.x.abs().max(q.shadow.offset.y.abs())
                + 2.0;
            expand(Rectangle {
                x: q.bounds.x - pad,
                y: q.bounds.y - pad,
                width: q.bounds.width + pad * 2.0,
                height: q.bounds.height + pad * 2.0,
            });
        }
        for img in &l.images {
            match img {
                iced_graphics::Image::Raster { bounds: b, .. }
                | iced_graphics::Image::Vector { bounds: b, .. } => expand(*b),
            }
        }
        if !l.primitives.is_empty() {
            if l.bounds == Rectangle::INFINITE {
                return clip_rect
                    .map(|r| (r.x0() as usize, r.y0() as usize, r.x1() as usize, r.y1() as usize));
            }
            expand(l.bounds);
        }
        if !l.text.is_empty() {
            use iced_graphics::text::Text;
            for item in &l.text {
                let item_tf = item.transformation();
                let item_clip = item.clip_bounds();
                let clamp_item_clip = |r: Rectangle| -> Rectangle {
                    if item_clip != Rectangle::INFINITE {
                        r.intersection(&item_clip).unwrap_or(Rectangle::new(
                            r.position(),
                            iced::Size::ZERO,
                        ))
                    } else {
                        r
                    }
                };
                for t in item.as_slice() {
                    match t {
                        Text::Paragraph {
                            paragraph,
                            position,
                            clip_bounds,
                            transformation,
                            ..
                        } => {
                            let tf = item_tf * *transformation;
                            let clip_t = if *clip_bounds != Rectangle::INFINITE {
                                *clip_bounds * tf
                            } else {
                                Rectangle::INFINITE
                            };
                            if let Some(p) = paragraph.upgrade() {
                                use iced::advanced::text::Paragraph as _;
                                let pb = Rectangle::new(*position, p.min_bounds()) * tf;
                                let eff = if clip_t != Rectangle::INFINITE {
                                    pb.intersection(&clip_t).unwrap_or(pb)
                                } else {
                                    pb
                                };
                                let eff = clamp_item_clip(eff);
                                if eff.width > 0.0 && eff.height > 0.0 {
                                    expand(Rectangle {
                                        x: eff.x - 2.0,
                                        y: eff.y - 2.0,
                                        width: eff.width + 4.0,
                                        height: eff.height + 4.0,
                                    });
                                }
                            } else if clip_t != Rectangle::INFINITE {
                                expand(clamp_item_clip(clip_t));
                            } else if item_clip != Rectangle::INFINITE {
                                expand(item_clip);
                            } else if l.bounds != Rectangle::INFINITE {
                                expand(l.bounds);
                            } else {
                                return clip_rect.map(|r| {
                                    (r.x0() as usize, r.y0() as usize, r.x1() as usize, r.y1() as usize)
                                });
                            }
                        }
                        Text::Cached {
                            bounds,
                            clip_bounds,
                            ..
                        } => {
                            let local_eff = if *clip_bounds != Rectangle::INFINITE {
                                bounds.intersection(clip_bounds).unwrap_or(*bounds)
                            } else {
                                *bounds
                            };
                            let eff = clamp_item_clip(local_eff * item_tf);
                            if eff.width > 0.0 && eff.height > 0.0 {
                                expand(Rectangle {
                                    x: eff.x - 2.0,
                                    y: eff.y - 2.0,
                                    width: eff.width + 4.0,
                                    height: eff.height + 4.0,
                                });
                            }
                        }
                        Text::Raw {
                            raw,
                            transformation,
                        } => {
                            let tf = item_tf * *transformation;
                            let b = if raw.clip_bounds != Rectangle::INFINITE {
                                clamp_item_clip(raw.clip_bounds * tf)
                            } else {
                                item_clip
                            };
                            if b != Rectangle::INFINITE {
                                expand(b);
                            } else if l.bounds != Rectangle::INFINITE {
                                expand(l.bounds);
                            } else {
                                return clip_rect.map(|r| {
                                    (r.x0() as usize, r.y0() as usize, r.x1() as usize, r.y1() as usize)
                                });
                            }
                        }
                        Text::Editor {
                            clip_bounds,
                            transformation,
                            ..
                        } => {
                            let tf = item_tf * *transformation;
                            let b = if *clip_bounds != Rectangle::INFINITE {
                                clamp_item_clip(*clip_bounds * tf)
                            } else {
                                item_clip
                            };
                            if b != Rectangle::INFINITE {
                                expand(b);
                            } else if l.bounds != Rectangle::INFINITE {
                                expand(l.bounds);
                            } else {
                                return clip_rect.map(|r| {
                                    (r.x0() as usize, r.y0() as usize, r.x1() as usize, r.y1() as usize)
                                });
                            }
                        }
                    }
                }
            }
        }
    }
    if !min_x.is_finite() || !max_x.is_finite() || !min_y.is_finite() || !max_y.is_finite() {
        return None;
    }
    let rect = PixelRect::from_extents_clamped(
        min_x * scale - 2.0,
        min_y * scale - 2.0,
        max_x * scale + 2.0,
        max_y * scale + 2.0,
        full_w,
        full_h,
    )?;
    let clipped = match clip_rect {
        Some(rr) => rect.intersect(rr)?,
        None => rect,
    };
    Some((
        clipped.x0() as usize,
        clipped.y0() as usize,
        clipped.x1() as usize,
        clipped.y1() as usize,
    ))
}

/// Seals the currently recorded layers on the active `tiny-skia` backdrop group renderer into a
/// deferred foreground batch without software-rasterizing them. Subsequent siblings draw into a
/// fresh renderer ordered strictly after this batch, and rasterization only happens lazily if a
/// later `backdrop-filter` or `mix-blend-mode` reads the backdrop.
#[cfg(feature = "tiny-skia")]
pub(crate) fn barrier_active_backdrop<Renderer: 'static>(renderer: &mut Renderer) -> bool {
    let can_use = FrameContext::with(|ctx| {
        let cur_depth = ctx.backend.skia.offscreen_capture_depth.get();
        ctx.backend
            .skia
            .backdrop_stack
            .borrow()
            .last()
            .is_some_and(|top| cur_depth <= top.capture_depth)
    });
    if !can_use || downcast_skia_mut(renderer).is_none() {
        return false;
    }
    let (default_font, default_size, active_ops) = FrameContext::with(|ctx| {
        let stack = ctx.backend.skia.backdrop_stack.borrow();
        let top = stack.last().expect("active backdrop");
        (top.default_font, top.default_size, top.active_ops.clone())
    });

    let mut prior_skia = PooledRenderer::acquire(default_font, default_size);
    {
        let skia = downcast_skia_mut(renderer).expect("checked tiny-skia");
        std::mem::swap(skia, &mut *prior_skia);
        replay_skia_backdrop_ops(skia, &active_ops);
        unwind_skia_backdrop_ops(&mut prior_skia, &active_ops);
    }

    let layers = prior_skia.layers();
    if layers_are_empty(layers) {
        return true;
    }

    // If any layer contains un-replayable primitives or dead weak text refs, fall back to a real flush.
    if !can_replay_skia_layers(layers) {
        // Put `prior_skia` back and flush via the standard path.
        {
            let skia = downcast_skia_mut(renderer).expect("checked tiny-skia");
            unwind_skia_backdrop_ops(skia, &active_ops);
            replay_skia_backdrop_ops(&mut prior_skia, &active_ops);
            std::mem::swap(skia, &mut *prior_skia);
        }
        return flush_active_backdrop(renderer);
    }

    let batch = layers.to_vec();
    FrameContext::with(|ctx| {
        let mut stack = ctx.backend.skia.backdrop_stack.borrow_mut();
        let top = stack.last_mut().expect("active backdrop");
        for l in &batch {
            for item in &l.text {
                for t in item.as_slice() {
                    match t {
                        iced_graphics::text::Text::Paragraph { paragraph, .. } => {
                            if let Some(p) = paragraph.upgrade() {
                                top.deferred_fg_paragraphs.push(p);
                            }
                        }
                        iced_graphics::text::Text::Raw { raw, .. } => {
                            if let Some(buf) = raw.buffer.upgrade() {
                                ctx.pin_text_buffer(&buf);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        top.deferred_fg_batches.push(batch);
    });
    true
}

/// Flushes pending primitives in the active backdrop group renderer onto the top backdrop
/// (`wgpu`-first GPU snapshot, with `tiny-skia` software fallback).
/// Intersection-aware lazy backdrop flush: skips rasterizing pending foreground layers when the
/// backdrop already has base pixels AND no pending primitive overlaps `query_rect_log`. Preserves
/// `top.flush_key` so non-overlapping siblings (e.g. stacked badges/pills) hit the backdrop cache
/// in O(1) without touching `top.pixmap`.
#[cfg(feature = "tiny-skia")]
pub(crate) fn flush_active_backdrop_if_intersects<Renderer: 'static>(
    renderer: &mut Renderer,
    query_rect_log: Rectangle,
) -> bool {
    let skip = FrameContext::with(|ctx| {
        let cur_depth = ctx.backend.skia.offscreen_capture_depth.get();
        let stack = ctx.backend.skia.backdrop_stack.borrow();
        let Some(top) = stack.last() else {
            return false;
        };
        let has_active_tf = top
            .active_ops
            .iter()
            .any(|op| matches!(op, SkiaBackdropStackOp::Transform(_)));
        if cur_depth > top.capture_depth || top.is_empty || has_active_tf {
            return false;
        }
        let Some(skia) = downcast_skia_mut(renderer) else {
            return false;
        };
        let scale = top.scale;
        let full_w = top.full_w;
        let full_h = top.full_h;
        let Some(q_rect) = PixelRect::from_extents_clamped(
            query_rect_log.x * scale - 1.0,
            query_rect_log.y * scale - 1.0,
            (query_rect_log.x + query_rect_log.width) * scale + 1.0,
            (query_rect_log.y + query_rect_log.height) * scale + 1.0,
            full_w,
            full_h,
        ) else {
            return true;
        };
        let (qx0, qy0, qx1, qy1) = (
            q_rect.x0() as usize,
            q_rect.y0() as usize,
            q_rect.x1() as usize,
            q_rect.y1() as usize,
        );
        let overlaps = |b: Option<(usize, usize, usize, usize)>| {
            b.is_some_and(|(x0, y0, x1, y1)| x0 < qx1 && x1 > qx0 && y0 < qy1 && y1 > qy0)
        };
        for batch in &top.deferred_fg_batches {
            if overlaps(layers_tight_bounds(batch, scale, full_w, full_h, None)) {
                return false;
            }
        }
        if overlaps(layers_tight_bounds(skia.layers(), scale, full_w, full_h, None)) {
            return false;
        }
        true
    });
    if skip {
        return true;
    }
    flush_active_backdrop(renderer)
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
pub(crate) fn flush_active_backdrop<Renderer: 'static>(renderer: &mut Renderer) -> bool {
    #[cfg(feature = "wgpu")]
    if crate::gpu::has_active_gpu_backdrop() && crate::gpu::is_wgpu_renderer(renderer) {
        return crate::gpu::flush_active_gpu_backdrop(renderer);
    }
    #[cfg(feature = "tiny-skia")]
    {
        let perf_t0 = crate::perf_trace::start();
        let can_use_backdrop = FrameContext::with(|ctx| {
            let cur_depth = ctx.backend.skia.offscreen_capture_depth.get();
            ctx.backend
                .skia
                .backdrop_stack
                .borrow()
                .last()
                .is_some_and(|top| cur_depth <= top.capture_depth)
        });
        if !can_use_backdrop || downcast_skia_mut(renderer).is_none() {
            return false;
        }
    let (full_w, full_h, scale, default_font, default_size, active_ops, deferred_batches, _deferred_paras) =
        FrameContext::with(|ctx| {
            let mut stack = ctx.backend.skia.backdrop_stack.borrow_mut();
            let top = stack.last_mut().expect("active backdrop");
            (
                top.full_w,
                top.full_h,
                top.scale,
                top.default_font,
                top.default_size,
                top.active_ops.clone(),
                std::mem::take(&mut top.deferred_fg_batches),
                std::mem::take(&mut top.deferred_fg_paragraphs),
            )
        });

    let mut prior_skia = PooledRenderer::acquire(default_font, default_size);
    {
        let skia = downcast_skia_mut(renderer).expect("checked tiny-skia");
        std::mem::swap(skia, &mut *prior_skia);
        // Restore every open clip layer and transformation onto the freshly swapped-in group
        // renderer in exact push order so enclosing scopes keep balanced stack depth.
        replay_skia_backdrop_ops(skia, &active_ops);
        // Unwind open clip layers and transformations on `prior_skia` in reverse order so
        // every recorded layer flushes cleanly and pooled renderers never leak transforms.
        unwind_skia_backdrop_ops(&mut prior_skia, &active_ops);
    }

    // If deferred foreground batches were sealed prior to `prior_skia`, combine them in exact
    // back-to-front paint order into a single pooled renderer before rasterization.
    if !deferred_batches.is_empty() {
        use iced::advanced::Renderer as CoreRenderer;
        let full_stage = Rectangle {
            x: 0.0,
            y: 0.0,
            width: (full_w as f32) / scale,
            height: (full_h as f32) / scale,
        };
        let mut combined = PooledRenderer::acquire(default_font, default_size);
        for batch in &deferred_batches {
            if !layers_are_empty(batch) {
                combined.with_layer(full_stage, |r| {
                    replay_skia_layers(r, batch);
                });
            }
        }
        if !layers_are_empty(prior_skia.layers()) {
            combined.with_layer(full_stage, |r| {
                replay_skia_layers(r, prior_skia.layers());
            });
        }
        prior_skia = combined;
    }

    let layers = prior_skia.layers();
    if layers_are_empty(layers) {
        return true;
    }

    let scale_q = (scale * 64.0).round() as u32;
    let flush_key = hash_skia_layers(layers).map(|lh| {
        (lh.rotate_left(5)
            ^ ((u64::from(full_w) << 32) | u64::from(full_h))
            ^ u64::from(scale_q).rotate_left(13))
            .wrapping_mul(0x517c_c1b7_2722_0a95)
    });
    if let Some(key) = flush_key {
        let hit = FrameContext::with(|ctx| {
            let mut cache = ctx.backend.skia.flush_cache.borrow_mut();
            let pos = cache
                .iter()
                .position(|e| e.key == key && e.w == full_w && e.h == full_h && e.scale_q == scale_q)?;
            let entry = cache.remove(pos);
            {
                let mut stack = ctx.backend.skia.backdrop_stack.borrow_mut();
                let top = stack.last_mut().expect("active backdrop");
                let x0 = top.origin_x.max(0) as usize;
                let y0 = top.origin_y.max(0) as usize;
                let x1 = (x0 + top.width as usize).min(full_w as usize);
                let y1 = (y0 + top.height as usize).min(full_h as usize);
                if top.is_empty
                    && x0 == 0
                    && y0 == 0
                    && x1 == full_w as usize
                    && y1 == full_h as usize
                    && entry.bgra.len() == (full_w as usize) * (full_h as usize) * 4
                {
                    top.pixmap = None;
                    top.cached_bgra = Some(std::rc::Rc::clone(&entry.bgra));
                    top.flush_key = Some(key);
                } else if let Some(pm) = top.ensure_pixmap_mut() {
                    blend_pixmap_region(
                        pm,
                        &entry.bgra,
                        MixBlendMode::Normal,
                        x0,
                        y0,
                        x1,
                        y1,
                    );
                    top.flush_key = None;
                }
                top.is_empty = false;
            }
            cache.push(entry);
            Some(())
        });
        if hit.is_some() {
            crate::perf_trace::rec_flush(perf_t0, true);
            return true;
        }
    }

    let (top_is_empty, top_rect) = FrameContext::with(|ctx| {
        let stack = ctx.backend.skia.backdrop_stack.borrow();
        let top = stack.last().expect("active backdrop");
        let x0 = top.origin_x.max(0) as isize;
        let y0 = top.origin_y.max(0) as isize;
        let rr = PixelRect::from_signed_clamped(
            x0,
            y0,
            x0.saturating_add(top.width as isize),
            y0.saturating_add(top.height as isize),
            full_w,
            full_h,
        );
        (top.is_empty, rr)
    });
    let tight_bounds = layers_tight_bounds(layers, scale, full_w, full_h, top_rect);

    FrameContext::with(|ctx| {
        let mut sc = ctx.effects_scratch.borrow_mut();
        if let Some(mut clip_mask) = sc.take_clip_mask(full_w, full_h) {
            if let Some(byte_len) = (full_w as usize)
                .checked_mul(full_h as usize)
                .and_then(|n| n.checked_mul(4))
                && let Some(pm_slice) = sc.borrow_pixmap_bytes(full_w, full_h)
                    && let Some(mut prior_pm) =
                        tiny_skia::PixmapMut::from_bytes(pm_slice, full_w, full_h)
                    {
                        let vp = iced_graphics::Viewport::with_physical_size(
                            iced::Size::new(full_w, full_h),
                            scale,
                        );
                        // When rasterizing an incremental overlay onto an existing backdrop
                        // (`!top_is_empty`), restrict rasterization and blending to the tight
                        // dirty bounding box of the flushed layers!
                        let (damage, blend_rect) = if !top_is_empty
                            && let Some((dx0, dy0, dx1, dy1)) = tight_bounds
                        {
                            (
                                Rectangle {
                                    x: (dx0 as f32) / scale,
                                    y: (dy0 as f32) / scale,
                                    width: ((dx1 - dx0) as f32) / scale,
                                    height: ((dy1 - dy0) as f32) / scale,
                                },
                                Some((dx0, dy0, dx1, dy1)),
                            )
                        } else {
                            (
                                Rectangle {
                                    x: 0.0,
                                    y: 0.0,
                                    width: (full_w as f32) / scale,
                                    height: (full_h as f32) / scale,
                                },
                                None,
                            )
                        };
                        rasterize_skia_layers_fast(
                            &mut prior_skia,
                            &mut prior_pm,
                            &mut clip_mask,
                            &vp,
                            damage,
                            Color::TRANSPARENT,
                        );
                        let EffectsScratch {
                            ref pm_bytes,
                            ref mut backdrop_pool,
                            ..
                        } = *sc;
                        let slice = &pm_bytes[..byte_len];
                        // Only cache full-frame initial flushes (incremental partial-rect flushes
                        // would store incomplete transparent pixels outside `damage`).
                        let cacheable_key = if blend_rect.is_none() { flush_key } else { None };
                        let cached_rc = cacheable_key.map(|_| std::rc::Rc::new(slice.to_vec()));
                        {
                            let mut stack = ctx.backend.skia.backdrop_stack.borrow_mut();
                            let top = stack.last_mut().expect("active backdrop");
                            let x0 = top.origin_x.max(0) as usize;
                            let y0 = top.origin_y.max(0) as usize;
                            let x1 = (x0 + top.width as usize).min(full_w as usize);
                            let y1 = (y0 + top.height as usize).min(full_h as usize);
                            if top.is_empty
                                && x0 == 0
                                && y0 == 0
                                && x1 == full_w as usize
                                && y1 == full_h as usize
                            {
                                if let Some(ref rc) = cached_rc {
                                    top.pixmap = None;
                                    top.cached_bgra = Some(std::rc::Rc::clone(rc));
                                    top.flush_key = cacheable_key;
                                } else if let Some(pm) = top.ensure_pixmap_mut_from_pool(backdrop_pool) {
                                    pm.data_mut().copy_from_slice(slice);
                                    top.flush_key = None;
                                }
                            } else if let Some(pm) = top.ensure_pixmap_mut_from_pool(backdrop_pool) {
                                let (bx0, by0, bx1, by1) = blend_rect.unwrap_or((x0, y0, x1, y1));
                                blend_pixmap_region(
                                    pm,
                                    slice,
                                    MixBlendMode::Normal,
                                    bx0.max(x0),
                                    by0.max(y0),
                                    bx1.min(x1),
                                    by1.min(y1),
                                );
                                top.flush_key = None;
                            }
                            top.is_empty = false;
                        }
                        if let (Some(key), Some(bgra)) = (cacheable_key, cached_rc) {
                            let mut cache = ctx.backend.skia.flush_cache.borrow_mut();
                            if cache.len() >= 12 {
                                cache.remove(0);
                            }
                            cache.push(CachedFlush {
                                key,
                                w: full_w,
                                h: full_h,
                                scale_q,
                                bgra,
                            });
                        }
                    }
            sc.recycle_clip_mask(clip_mask);
        }
    });
    crate::perf_trace::rec_flush(perf_t0, false);
    true
    }
    #[cfg(not(feature = "tiny-skia"))]
    {
        let _ = renderer;
        false
    }
}

/// Returns the structural flush key of the active backdrop when it holds a single unmodified
/// cached flush, allowing O(1) backdrop-filter cache lookups without hashing hundreds of KB.
#[cfg(feature = "tiny-skia")]
pub(crate) fn active_backdrop_flush_key() -> Option<u64> {
    FrameContext::with(|ctx| {
        ctx.backend
            .skia
            .backdrop_stack
            .borrow()
            .last()
            .and_then(|top| top.flush_key)
    })
}

/// Provides read-only access to the active backdrop BGRA8 buffer `(data, full_w, full_h, origin_x, origin_y, width, height)`.
/// Attenuates the active backdrop pixmap inside `bounds` (with rounded-rect SDF coverage
/// `eff_radius`) by `1.0 - cov * opacity` before a blurred `backdrop-filter` image is composited,
/// matching Chromium Skia's backdrop-replacement semantics so blurred transparent rounded corners
/// do not bleed unblurred backdrop pixels back through `SrcOver`.
#[cfg(feature = "tiny-skia")]
pub(crate) fn clear_active_backdrop_rounded(
    bounds: Rectangle,
    eff_radius: ResolvedCorners,
    opacity: f32,
) {
    let op = opacity.clamp(0.0, 1.0);
    if op <= 1e-5 {
        return;
    }
    FrameContext::with(|ctx| {
        let cur_depth = ctx.backend.skia.offscreen_capture_depth.get();
        let mut stack = ctx.backend.skia.backdrop_stack.borrow_mut();
        let Some(top) = stack.last_mut() else {
            return;
        };
        if cur_depth > top.capture_depth {
            return;
        }
        let scale = top.scale;
        let eff_radius = eff_radius.scale(scale);
        let root_x0 = top.origin_x.max(0) as isize;
        let root_y0 = top.origin_y.max(0) as isize;
        let top_w = top.width as isize;
        let top_h = top.height as isize;
        let Some(pm) = top.ensure_pixmap_mut() else {
            return;
        };
        let pm_w = pm.width();
        let pm_h = pm.height();
        let Some(root_rect) = PixelRect::from_signed_clamped(
            root_x0,
            root_y0,
            root_x0.saturating_add(top_w),
            root_y0.saturating_add(top_h),
            pm_w,
            pm_h,
        ) else {
            return;
        };
        let Some(box_rect) = PixelRect::from_f32_rounded_clamped(
            bounds.x * scale,
            bounds.y * scale,
            bounds.width * scale,
            bounds.height * scale,
            pm_w,
            pm_h,
        )
        .and_then(|r| r.intersect(root_rect)) else {
            return;
        };
        let bx0 = box_rect.x0() as usize;
        let by0 = box_rect.y0() as usize;
        let out_w = box_rect.width() as usize;
        let out_h = box_rect.height() as usize;
        let snap_w = out_w as f32;
        let snap_h = out_h as f32;
        let has_radius = !eff_radius.is_zero();
        let eff_r_arr = eff_radius.to_array();
        let max_top = eff_r_arr[0].max(eff_r_arr[1]) + 2.0;
        let max_bot = eff_r_arr[2].max(eff_r_arr[3]) + 2.0;
        let max_left = eff_r_arr[0].max(eff_r_arr[3]) + 2.0;
        let max_right = eff_r_arr[1].max(eff_r_arr[2]) + 2.0;
        let stride = pm_w as usize;
        let data = pm.data_mut();
        for py in 0..out_h {
            let ly = py as f32 + 0.5;
            let in_corner_y = has_radius && (ly < max_top || ly > (snap_h - max_bot));
            let row = (by0 + py) * stride + bx0;
            for px in 0..out_w {
                let cov = if in_corner_y {
                    let lx = px as f32 + 0.5;
                    if lx < max_left || lx > (snap_w - max_right) {
                        let d = super::rounded_rect_sdf(lx, ly, snap_w, snap_h, eff_radius);
                        (0.5 - d).clamp(0.0, 1.0)
                    } else {
                        1.0
                    }
                } else {
                    1.0
                };
                let keep = (1.0 - cov * op).clamp(0.0, 1.0);
                let base = (row + px) * 4;
                if keep <= 1e-5 {
                    data[base] = 0;
                    data[base + 1] = 0;
                    data[base + 2] = 0;
                    data[base + 3] = 0;
                } else if keep < 0.9999 {
                    data[base] = (f32::from(data[base]) * keep).round() as u8;
                    data[base + 1] = (f32::from(data[base + 1]) * keep).round() as u8;
                    data[base + 2] = (f32::from(data[base + 2]) * keep).round() as u8;
                    data[base + 3] = (f32::from(data[base + 3]) * keep).round() as u8;
                }
            }
        }
        top.cached_bgra = None;
        top.flush_key = None;
    });
}

#[cfg(feature = "tiny-skia")]
pub(crate) fn with_active_backdrop<R>(
    f: impl FnOnce(&[u8], u32, u32, i32, i32, u32, u32, f32) -> R,
) -> Option<R> {
    FrameContext::with(|ctx| {
        let stack = ctx.backend.skia.backdrop_stack.borrow();
        let top = stack.last()?;
        if let Some(data) = top.data() {
            Some(f(
                data,
                top.full_w,
                top.full_h,
                top.origin_x,
                top.origin_y,
                top.width,
                top.height,
                top.scale,
            ))
        } else {
            let empty_len = (top.full_w as usize) * (top.full_h as usize) * 4;
            let zeros = vec![0u8; empty_len];
            Some(f(
                &zeros,
                top.full_w,
                top.full_h,
                top.origin_x,
                top.origin_y,
                top.width,
                top.height,
                top.scale,
            ))
        }
    })
}

/// Lazily rasterizes the live `iced_tiny_skia::Renderer`'s already-recorded base-scene layers
/// into a transient BGRA8 overlay backdrop cache (evicted automatically on `OverlayDrawGuard::drop`),
/// then invokes `f` with the exact same `(data, full_w, full_h, ox, oy, w, h, scale)` signature as
/// `with_active_backdrop` (UI SDK Gap 8 for `tiny-skia`).
#[cfg(feature = "tiny-skia")]
pub(crate) fn with_overlay_skia_backdrop<Renderer: 'static, R>(
    renderer: &mut Renderer,
    needed_bounds: Rectangle,
    overlay_bounds: Rectangle,
    f: impl FnOnce(&[u8], u32, u32, i32, i32, u32, u32, f32) -> R,
) -> Option<R> {
    let union = if overlay_bounds.width > 0.0 && overlay_bounds.height > 0.0 {
        needed_bounds.union(&overlay_bounds)
    } else {
        needed_bounds
    };
    let log_w = (union.x + union.width).ceil().max(1.0);
    let log_h = (union.y + union.height).ceil().max(1.0);
    let scale = OffscreenBuffer::effective_scale()
        .min(4096.0 / log_w)
        .min(4096.0 / log_h)
        .clamp(0.25, 3.0);
    let req_w = (log_w * scale).ceil().clamp(1.0, 4096.0) as u32;
    let req_h = (log_h * scale).ceil().clamp(1.0, 4096.0) as u32;

    let needs_capture = FrameContext::with(|ctx| {
        ctx.backend
            .skia
            .overlay_backdrop_cache
            .borrow()
            .as_ref()
            .is_none_or(|b| b.full_w < req_w || b.full_h < req_h || (b.scale - scale).abs() > 1e-3)
    });

    if needs_capture {
        let skia = downcast_skia_mut(renderer)?;
        let (mut pm, mut clip_mask) = FrameContext::with(|ctx| {
            let mut sc = ctx.effects_scratch.borrow_mut();
            let pm = sc.acquire_backdrop_pixmap(req_w, req_h)?;
            let Some(mask) = sc.take_clip_mask(req_w, req_h) else {
                sc.recycle_backdrop_pixmap(pm);
                return None;
            };
            Some((pm, mask))
        })?;
        let vp = iced_graphics::Viewport::with_physical_size(iced::Size::new(req_w, req_h), scale);
        let damage = Rectangle {
            x: 0.0,
            y: 0.0,
            width: (req_w as f32) / scale,
            height: (req_h as f32) / scale,
        };
        rasterize_skia_layers_fast(
            skia,
            &mut pm.as_mut(),
            &mut clip_mask,
            &vp,
            damage,
            Color::TRANSPARENT,
        );
        FrameContext::with(|ctx| {
            let prev = ctx
                .backend
                .skia
                .overlay_backdrop_cache
                .borrow_mut()
                .replace(OverlaySkiaBackdrop {
                    bgra: pm.take(),
                    full_w: req_w,
                    full_h: req_h,
                    scale,
                });
            let mut sc = ctx.effects_scratch.borrow_mut();
            sc.recycle_clip_mask(clip_mask);
            if let Some(old) = prev
                && sc.backdrop_pool.len() < 4 {
                    sc.backdrop_pool.push(old.bgra);
                }
        });
    }

    FrameContext::with(|ctx| {
        let guard = ctx.backend.skia.overlay_backdrop_cache.borrow();
        let snap = guard.as_ref()?;
        Some(f(
            &snap.bgra,
            snap.full_w,
            snap.full_h,
            0,
            0,
            snap.full_w,
            snap.full_h,
            snap.scale,
        ))
    })
}

/// Runs a `mix-blend-mode` / `backdrop-filter` capture group over `bounds` with optional
/// rounded-rect clip (`wgpu`-first GPU backdrop host, with `tiny-skia` fallback).
pub(crate) fn run_backdrop_group_clipped<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    clip_radii: Option<ResolvedCorners>,
    viewport: &Rectangle,
    draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    #[cfg(feature = "wgpu")]
    if crate::gpu::is_wgpu_renderer(renderer) {
        return crate::gpu::run_gpu_backdrop_group_clipped(
            renderer,
            bounds,
            clip_radii,
            viewport,
            draw_fn,
        );
    }

    #[cfg(feature = "tiny-skia")]
    {
        use iced::advanced::text::Renderer as TextRenderer;

        let cur_capture_depth =
            FrameContext::with(|ctx| ctx.backend.skia.offscreen_capture_depth.get());

        let (default_font, default_size) = {
            let Some(skia) = downcast_skia_mut(renderer) else {
                return false;
            };
            (skia.default_font(), skia.default_size())
        };

        let log_full_w = (bounds.x + bounds.width + 64.0)
            .ceil()
            .min((viewport.x + viewport.width).ceil())
            .max(1.0);
        let log_full_h = (bounds.y + bounds.height + 64.0)
            .ceil()
            .min((viewport.y + viewport.height).ceil())
            .max(1.0);
        let scale = OffscreenBuffer::effective_scale()
            .min(4096.0 / log_full_w)
            .min(4096.0 / log_full_h)
            .clamp(0.25, 3.0);
        let full_w = (log_full_w * scale).ceil().clamp(1.0, 4096.0) as u32;
        let full_h = (log_full_h * scale).ceil().clamp(1.0, 4096.0) as u32;

        let ox = (bounds.x * scale).round().max(0.0) as i32;
        let oy = (bounds.y * scale).round().max(0.0) as i32;
        let cw = (((bounds.x + bounds.width) * scale).round().min(full_w as f32) - (ox as f32))
            .max(1.0) as u32;
        let ch = (((bounds.y + bounds.height) * scale).round().min(full_h as f32) - (oy as f32))
            .max(1.0) as u32;

        struct SkiaBackdropGuard<'a, R: 'static> {
            renderer: &'a mut R,
            group_skia: Option<PooledRenderer>,
            finished: bool,
        }
        impl<R: 'static> Drop for SkiaBackdropGuard<'_, R> {
            fn drop(&mut self) {
                if self.finished {
                    return;
                }
                if let (Some(skia), Some(mut group)) =
                    (downcast_skia_mut(self.renderer), self.group_skia.take())
                {
                    std::mem::swap(skia, &mut *group);
                }
                let _ = FrameContext::try_with(|ctx| {
                    let _ = ctx.backend.skia.backdrop_stack.borrow_mut().pop();
                });
            }
        }
        impl<R: 'static> SkiaBackdropGuard<'_, R> {
            fn finish(mut self) -> (PooledRenderer, BackdropFrame) {
                self.finished = true;
                let mut group = self.group_skia.take().expect("pooled skia group renderer");
                {
                    let skia = downcast_skia_mut(self.renderer).expect("checked tiny-skia");
                    std::mem::swap(skia, &mut *group);
                }
                let frame = FrameContext::with(|ctx| {
                    ctx.backend
                        .skia
                        .backdrop_stack
                        .borrow_mut()
                        .pop()
                        .expect("balanced backdrop")
                });
                (group, frame)
            }
        }

        let mut group_skia = PooledRenderer::acquire(default_font, default_size);
        FrameContext::with(|ctx| {
            ctx.backend.skia.backdrop_stack.borrow_mut().push(BackdropFrame {
                pixmap: None,
                cached_bgra: None,
                full_w,
                full_h,
                origin_x: ox,
                origin_y: oy,
                width: cw,
                height: ch,
                scale,
                default_font,
                default_size,
                is_empty: true,
                flush_key: None,
                clip_bounds: bounds,
                clip_radii: clip_radii.unwrap_or(ResolvedCorners::ZERO),
                active_ops: Vec::new(),
                capture_depth: cur_capture_depth,
                deferred_fg_batches: Vec::new(),
                deferred_fg_paragraphs: Vec::new(),
            });
        });
        {
            let skia = downcast_skia_mut(renderer).expect("checked tiny-skia");
            std::mem::swap(skia, &mut *group_skia);
        }
        let guard = SkiaBackdropGuard {
            renderer,
            group_skia: Some(group_skia),
            finished: false,
        };

        draw_fn(guard.renderer, viewport);

        let (mut group_skia, mut frame) = guard.finish();

        let frame_x0 = frame.origin_x.max(0) as isize;
        let frame_y0 = frame.origin_y.max(0) as isize;
        let root_rect = PixelRect::from_signed_clamped(
            frame_x0,
            frame_y0,
            frame_x0.saturating_add(frame.width as isize),
            frame_y0.saturating_add(frame.height as isize),
            full_w,
            full_h,
        );
        let (x0, y0, out_w, out_h) = match root_rect {
            Some(r) => (r.x0() as usize, r.y0() as usize, r.width() as usize, r.height() as usize),
            None => (0, 0, 0, 0),
        };

        #[inline]
        fn crop_bgra_to_rgba(
            src: &[u8],
            stride: usize,
            rx0: usize,
            ry0: usize,
            rw: usize,
            rh: usize,
        ) -> Vec<u8> {
            let mut out = vec![0u8; rw * rh * 4];
            for row_i in 0..rh {
                let s_row = ((ry0 + row_i) * stride + rx0) * 4;
                let d_row = row_i * rw * 4;
                let src_slice = &src[s_row..s_row + rw * 4];
                let dst_slice = &mut out[d_row..d_row + rw * 4];
                for (dst, s) in dst_slice.chunks_exact_mut(4).zip(src_slice.chunks_exact(4)) {
                    let a = s[3];
                    if a == 255 {
                        dst[0] = s[2];
                        dst[1] = s[1];
                        dst[2] = s[0];
                        dst[3] = 255;
                    } else if a != 0 {
                        let scale = UNPREMUL_LUT[a as usize];
                        dst[0] = ((u32::from(s[2]) * scale + 128) >> 8).min(255) as u8;
                        dst[1] = ((u32::from(s[1]) * scale + 128) >> 8).min(255) as u8;
                        dst[2] = ((u32::from(s[0]) * scale + 128) >> 8).min(255) as u8;
                        dst[3] = a;
                    }
                }
            }
            out
        }

        // Compute tight damage rect across all deferred foreground batches + `group_skia` so we
        // don't rasterize/blend empty background margin around the card on every hover.
        let tail_bounds = {
            let mut min_x = usize::MAX;
            let mut min_y = usize::MAX;
            let mut max_x = 0usize;
            let mut max_y = 0usize;
            let mut merge = |b: Option<(usize, usize, usize, usize)>| {
                if let Some((bx0, by0, bx1, by1)) = b {
                    min_x = min_x.min(bx0);
                    min_y = min_y.min(by0);
                    max_x = max_x.max(bx1);
                    max_y = max_y.max(by1);
                }
            };
            for batch in &frame.deferred_fg_batches {
                merge(layers_tight_bounds(batch, scale, full_w, full_h, root_rect));
            }
            merge(layers_tight_bounds(
                group_skia.layers(),
                scale,
                full_w,
                full_h,
                root_rect,
            ));
            (min_x < max_x && min_y < max_y).then_some((min_x, min_y, max_x, max_y))
        };

        let active_clip_radii = clip_radii.filter(|r| !r.is_zero());
        let fg_clears_outer_corners = match (active_clip_radii, tail_bounds) {
            (None, _) | (Some(_), None) => true,
            (Some(radii), Some((tx0, ty0, tx1, ty1))) => {
                let r_arr = radii.scale(scale).to_array();
                let bx0 = bounds.x * scale;
                let by0 = bounds.y * scale;
                let bx1 = (bounds.x + bounds.width) * scale;
                let by1 = (bounds.y + bounds.height) * scale;
                let (fx0, fy0, fx1, fy1) = (tx0 as f32, ty0 as f32, tx1 as f32, ty1 as f32);
                let inside_rect =
                    fx0 >= bx0 - 0.5 && fy0 >= by0 - 0.5 && fx1 <= bx1 + 0.5 && fy1 <= by1 + 0.5;
                let clear_tl = fx0 >= bx0 + r_arr[0] || fy0 >= by0 + r_arr[0];
                let clear_tr = fx1 <= bx1 - r_arr[1] || fy0 >= by0 + r_arr[1];
                let clear_br = fx1 <= bx1 - r_arr[2] || fy1 <= by1 - r_arr[2];
                let clear_bl = fx0 >= bx0 + r_arr[3] || fy1 <= by1 - r_arr[3];
                inside_rect && clear_tl && clear_tr && clear_br && clear_bl
            }
        };
        let has_outer_clip = cur_capture_depth > 0 || !fg_clears_outer_corners;

        if !has_outer_clip {
            let perf_exit_t0 = crate::perf_trace::start();
            let mut perf_bg_hit = false;
            // Fast split path: emit the static backdrop (background + orbs + blurred glass) via a
            // content-addressed cached `Handle` (0 ms decode + 0 ms damage on hover!) and replay
            // deferred + tail foreground layers directly onto `renderer` (zero intermediate
            // software rasterization and exact per-widget dirty-rect damage!).
            let can_replay = frame
                .deferred_fg_batches
                .iter()
                .all(|b| can_replay_skia_layers(b))
                && can_replay_skia_layers(group_skia.layers());
            let (bg_handle_opt, fg_opt) = FrameContext::with(|ctx| {
                let mut sc = ctx.effects_scratch.borrow_mut();
                let stride = full_w as usize;

                let bg_handle = if out_w > 0 && out_h > 0 {
                    if let Some(src) = frame.data() {
                        let scale_q = (scale * 64.0).round() as u32;
                        let mut key = if let Some(fk) = frame.flush_key {
                            ((fk ^ ((out_w as u64) << 32) ^ (out_h as u64))
                                .rotate_left(7)
                                ^ ((x0 as u64) << 16)
                                ^ (y0 as u64)
                                ^ u64::from(scale_q).rotate_left(21))
                                .wrapping_mul(0x517c_c1b7_2722_0a95)
                        } else {
                            let mut k = 0x9e37_79b9_7f4a_7c15u64
                                ^ ((out_w as u64) << 32)
                                ^ (out_h as u64)
                                ^ u64::from(scale_q).rotate_left(21);
                            if x0 == 0 && out_w == stride {
                                let start = y0 * stride * 4;
                                let end = (y0 + out_h) * stride * 4;
                                k = hash_bytes_u64(k, &src[start..end]);
                            } else {
                                for row_i in 0..out_h {
                                    let s_row = ((y0 + row_i) * stride + x0) * 4;
                                    k = hash_bytes_u64(k, &src[s_row..s_row + out_w * 4]);
                                }
                            }
                            k
                        };
                        if let Some(radii) = active_clip_radii {
                            for rv in radii.to_array() {
                                key = (key.rotate_left(5) ^ u64::from(rv.to_bits()))
                                    .wrapping_mul(0x517c_c1b7_2722_0a95);
                            }
                            key = (key.rotate_left(5)
                                ^ u64::from(bounds.x.to_bits())
                                ^ u64::from(bounds.y.to_bits()).rotate_left(17)
                                ^ u64::from(bounds.width.to_bits()).rotate_left(33)
                                ^ u64::from(bounds.height.to_bits()).rotate_left(49))
                                .wrapping_mul(0x517c_c1b7_2722_0a95);
                        }
                        let cached = {
                            let mut cache = ctx.backend.skia.static_backdrop_cache.borrow_mut();
                            let pos = cache.iter().position(|e| {
                                e.key == key
                                    && e.w == out_w as u32
                                    && e.h == out_h as u32
                                    && e.scale_q == scale_q
                            });
                            pos.map(|pos| {
                                let entry = cache.remove(pos);
                                let h = entry.handle.clone();
                                cache.push(entry);
                                h
                            })
                        };
                        perf_bg_hit = cached.is_some();
                        let h = cached.unwrap_or_else(|| {
                            let mut rgba = crop_bgra_to_rgba(src, stride, x0, y0, out_w, out_h);
                            if let Some(radii) = active_clip_radii {
                                let r_phys = radii.scale(scale);
                                let r_arr = r_phys.to_array();
                                let max_top = r_arr[0].max(r_arr[1]) + 2.0;
                                let max_bot = r_arr[2].max(r_arr[3]) + 2.0;
                                let max_left = r_arr[0].max(r_arr[3]) + 2.0;
                                let max_right = r_arr[1].max(r_arr[2]) + 2.0;
                                let bx_phys = bounds.x * scale;
                                let by_phys = bounds.y * scale;
                                let bw_phys = bounds.width * scale;
                                let bh_phys = bounds.height * scale;
                                for py in 0..out_h {
                                    let ly = (y0 as f32 + py as f32 + 0.5) - by_phys;
                                    if ly >= max_top && ly <= (bh_phys - max_bot) {
                                        continue;
                                    }
                                    for px in 0..out_w {
                                        let lx = (x0 as f32 + px as f32 + 0.5) - bx_phys;
                                        if lx >= max_left && lx <= (bw_phys - max_right) {
                                            continue;
                                        }
                                        let d = rounded_rect_sdf(lx, ly, bw_phys, bh_phys, r_phys);
                                        let cov = (0.5 - d).clamp(0.0, 1.0);
                                        if cov < 0.999 {
                                            let idx = (py * out_w + px) * 4 + 3;
                                            let max_a = (cov * 255.0).round().clamp(0.0, 255.0) as u8;
                                            rgba[idx] = rgba[idx].min(max_a);
                                        }
                                    }
                                }
                            }
                            let h = widget_image::Handle::from_rgba(out_w as u32, out_h as u32, rgba);
                            let mut cache = ctx.backend.skia.static_backdrop_cache.borrow_mut();
                            if cache.len() >= 12 {
                                cache.remove(0);
                            }
                            cache.push(CachedBackdropImage {
                                key,
                                w: out_w as u32,
                                h: out_h as u32,
                                scale_q,
                                handle: h.clone(),
                            });
                            h
                        });
                        Some(h)
                    } else {
                        None
                    }
                } else {
                    None
                };

                let fg = if can_replay {
                    None
                } else {
                    tail_bounds.and_then(|(tx0, ty0, tx1, ty1)| {
                        use iced::advanced::Renderer as CoreRenderer;
                        let tw = tx1 - tx0;
                        let th = ty1 - ty0;
                        let mut clip_mask = sc.take_clip_mask(full_w, full_h)?;
                        let pm_slice = sc.borrow_pixmap_bytes(full_w, full_h)?;
                        let Some(mut tail_pm) =
                            tiny_skia::PixmapMut::from_bytes(pm_slice, full_w, full_h)
                        else {
                            sc.recycle_clip_mask(clip_mask);
                            return None;
                        };
                        let vp = iced_graphics::Viewport::with_physical_size(
                            iced::Size::new(full_w, full_h),
                            scale,
                        );
                        let damage = Rectangle {
                            x: (tx0 as f32) / scale,
                            y: (ty0 as f32) / scale,
                            width: (tw as f32) / scale,
                            height: (th as f32) / scale,
                        };
                        if !frame.deferred_fg_batches.is_empty() {
                            let full_stage = Rectangle {
                                x: 0.0,
                                y: 0.0,
                                width: (full_w as f32) / scale,
                                height: (full_h as f32) / scale,
                            };
                            let mut combined = PooledRenderer::acquire(default_font, default_size);
                            for batch in &frame.deferred_fg_batches {
                                if !layers_are_empty(batch) {
                                    combined.with_layer(full_stage, |r| {
                                        replay_skia_layers(r, batch);
                                    });
                                }
                            }
                            if !layers_are_empty(group_skia.layers()) {
                                combined.with_layer(full_stage, |r| {
                                    replay_skia_layers(r, group_skia.layers());
                                });
                            }
                            combined.draw(
                                &mut tail_pm,
                                &mut clip_mask,
                                &vp,
                                &[damage],
                                Color::TRANSPARENT,
                            );
                        } else {
                            group_skia.draw(
                                &mut tail_pm,
                                &mut clip_mask,
                                &vp,
                                &[damage],
                                Color::TRANSPARENT,
                            );
                        }
                        sc.recycle_clip_mask(clip_mask);
                        let rgba = crop_bgra_to_rgba(&sc.pm_bytes, stride, tx0, ty0, tw, th);
                        let handle = widget_image::Handle::from_rgba(tw as u32, th as u32, rgba);
                        Some((handle, tx0, ty0, tw, th))
                    })
                };

                if let Some(pm) = frame.pixmap.take() {
                    sc.recycle_backdrop_pixmap(pm);
                }
                (bg_handle, fg)
            });

            let inv_scale = 1.0 / scale;
            if let Some(handle) = bg_handle_opt {
                OffscreenBuffer::blit_handle(
                    renderer,
                    (x0 as f32) * inv_scale,
                    (y0 as f32) * inv_scale,
                    (out_w as f32) * inv_scale,
                    (out_h as f32) * inv_scale,
                    scale,
                    handle,
                );
            }
            if can_replay {
                use iced::advanced::Renderer as CoreRenderer;
                let skia = downcast_skia_mut(renderer).expect("checked tiny-skia");
                let stage_rect = Rectangle {
                    x: (x0 as f32) * inv_scale,
                    y: (y0 as f32) * inv_scale,
                    width: (out_w as f32) * inv_scale,
                    height: (out_h as f32) * inv_scale,
                };
                // Push a dedicated layer per batch so foreground quads NEVER merge into
                // `bg_handle`'s layer or an earlier glass card's layer.
                for batch in &frame.deferred_fg_batches {
                    if !layers_are_empty(batch) {
                        skia.with_layer(stage_rect, |r| {
                            replay_skia_layers(r, batch);
                        });
                    }
                }
                if !layers_are_empty(group_skia.layers()) {
                    skia.with_layer(stage_rect, |r| {
                        replay_skia_layers(r, group_skia.layers());
                    });
                }
            } else if let Some((handle, tx0, ty0, tw, th)) = fg_opt {
                OffscreenBuffer::blit_handle(
                    renderer,
                    (tx0 as f32) * inv_scale,
                    (ty0 as f32) * inv_scale,
                    (tw as f32) * inv_scale,
                    (th as f32) * inv_scale,
                    scale,
                    handle,
                );
            }
            crate::perf_trace::rec_bd_exit(perf_exit_t0, perf_bg_hit);
            return true;
        }

        let rgba_opt = FrameContext::with(|ctx| {
            let mut sc = ctx.effects_scratch.borrow_mut();

            if let Some((tx0, ty0, tx1, ty1)) = tail_bounds
                && let Some(mut clip_mask) = sc.take_clip_mask(full_w, full_h) {
                    if let Some(byte_len) = (full_w as usize)
                        .checked_mul(full_h as usize)
                        .and_then(|n| n.checked_mul(4))
                        && let Some(pm_slice) = sc.borrow_pixmap_bytes(full_w, full_h)
                            && let Some(mut tail_pm) =
                                tiny_skia::PixmapMut::from_bytes(pm_slice, full_w, full_h)
                            {
                                let vp = iced_graphics::Viewport::with_physical_size(
                                    iced::Size::new(full_w, full_h),
                                    scale,
                                );
                                let damage = Rectangle {
                                    x: (tx0 as f32) / scale,
                                    y: (ty0 as f32) / scale,
                                    width: ((tx1 - tx0) as f32) / scale,
                                    height: ((ty1 - ty0) as f32) / scale,
                                };
                                if !frame.deferred_fg_batches.is_empty() {
                                    use iced::advanced::Renderer as CoreRenderer;
                                    let full_stage = Rectangle {
                                        x: 0.0,
                                        y: 0.0,
                                        width: (full_w as f32) / scale,
                                        height: (full_h as f32) / scale,
                                    };
                                    let mut combined =
                                        PooledRenderer::acquire(default_font, default_size);
                                    for batch in &frame.deferred_fg_batches {
                                        if !layers_are_empty(batch) {
                                            combined.with_layer(full_stage, |r| {
                                                replay_skia_layers(r, batch);
                                            });
                                        }
                                    }
                                    if !layers_are_empty(group_skia.layers()) {
                                        combined.with_layer(full_stage, |r| {
                                            replay_skia_layers(r, group_skia.layers());
                                        });
                                    }
                                    combined.draw(
                                        &mut tail_pm,
                                        &mut clip_mask,
                                        &vp,
                                        &[damage],
                                        Color::TRANSPARENT,
                                    );
                                } else {
                                    group_skia.draw(
                                        &mut tail_pm,
                                        &mut clip_mask,
                                        &vp,
                                        &[damage],
                                        Color::TRANSPARENT,
                                    );
                                }
                                let EffectsScratch {
                                    ref pm_bytes,
                                    ref mut backdrop_pool,
                                    ..
                                } = *sc;
                                if let Some(pm) = frame.ensure_pixmap_mut_from_pool(backdrop_pool) {
                                    blend_pixmap_region(
                                        pm,
                                        &pm_bytes[..byte_len],
                                        MixBlendMode::Normal,
                                        tx0,
                                        ty0,
                                        tx1,
                                        ty1,
                                    );
                                }
                            }
                    sc.recycle_clip_mask(clip_mask);
                }

            let rgba = if out_w > 0 && out_h > 0 {
                let mut out = if let Some(src) = frame.data() {
                    crop_bgra_to_rgba(src, full_w as usize, x0, y0, out_w, out_h)
                } else {
                    vec![0u8; out_w * out_h * 4]
                };
                if let Some(radii) = clip_radii {
                    let r_phys = radii.scale(scale);
                    let r_arr = r_phys.to_array();
                    let max_top = r_arr[0].max(r_arr[1]) + 2.0;
                    let max_bot = r_arr[2].max(r_arr[3]) + 2.0;
                    let max_left = r_arr[0].max(r_arr[3]) + 2.0;
                    let max_right = r_arr[1].max(r_arr[2]) + 2.0;
                    let bx_phys = bounds.x * scale;
                    let by_phys = bounds.y * scale;
                    let bw_phys = bounds.width * scale;
                    let bh_phys = bounds.height * scale;
                    for py in 0..out_h {
                        let ly = (y0 as f32 + py as f32 + 0.5) - by_phys;
                        if ly >= max_top && ly <= (bh_phys - max_bot) {
                            continue;
                        }
                        for px in 0..out_w {
                            let lx = (x0 as f32 + px as f32 + 0.5) - bx_phys;
                            if lx >= max_left && lx <= (bw_phys - max_right) {
                                continue;
                            }
                            let d = rounded_rect_sdf(lx, ly, bw_phys, bh_phys, r_phys);
                            let cov = (0.5 - d).clamp(0.0, 1.0);
                            if cov < 0.999 {
                                let idx = (py * out_w + px) * 4 + 3;
                                let max_a = (cov * 255.0).round().clamp(0.0, 255.0) as u8;
                                out[idx] = out[idx].min(max_a);
                            }
                        }
                    }
                }
                Some(out)
            } else {
                None
            };

            if let Some(pm) = frame.pixmap {
                sc.recycle_backdrop_pixmap(pm);
            }
            rgba
        });

        if let Some(rgba) = rgba_opt {
            let inv_scale = 1.0 / scale;
            let handle = widget_image::Handle::from_rgba(out_w as u32, out_h as u32, rgba);
            OffscreenBuffer::blit_handle(
                renderer,
                (x0 as f32) * inv_scale,
                (y0 as f32) * inv_scale,
                (out_w as f32) * inv_scale,
                (out_h as f32) * inv_scale,
                scale,
                handle,
            );
        }
        true
    }
    #[cfg(not(feature = "tiny-skia"))]
    {
        let _ = (renderer, bounds, clip_radii, viewport, draw_fn);
        false
    }
}

/// Captures a child subtree inside `clip_bounds` and clips every pixel strictly against the
/// analytical rounded-rectangle SDF of `(inner_bounds, inner_radius)` so NO child (buttons,
/// top bars, borders, images, text, SVGs) can ever poke square corners outside `overflow-hidden`
/// + `rounded-*`.
///
/// Returns `true` when clipped via software `tiny-skia` offscreen capture; returns `false` on
/// non-`tiny-skia` (`wgpu`) renderers so callers fall back gracefully to `with_layer` +
/// `RoundedClipGuard`.
pub(crate) fn draw_subtree_rounded_clip<Renderer>(
    renderer: &mut Renderer,
    inner_bounds: Rectangle,
    inner_radius: ResolvedCorners,
    clip_bounds: Rectangle,
    flush_outer_backdrop: bool,
    draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    #[cfg(not(feature = "tiny-skia"))]
    let _ = flush_outer_backdrop;
    #[cfg(feature = "wgpu")]
    {
        if inner_radius.max_radius() <= 0.05 {
            return false;
        }
        if crate::gpu::is_wgpu_renderer(renderer) {
            // Clamp capture strictly to visible `clip_bounds` (matching `tiny-skia`) while
            // anchoring the rounded-rect SDF to `inner_bounds` so tall rounded scrollables never
            // allocate full offscreen height textures.
            let x0 = clip_bounds.x.floor();
            let y0 = clip_bounds.y.floor();
            let x1 = (clip_bounds.x + clip_bounds.width).ceil();
            let y1 = (clip_bounds.y + clip_bounds.height).ceil();
            let log_w = (x1 - x0).max(0.0);
            let log_h = (y1 - y0).max(0.0);
            if log_w < 1.0 || log_h < 1.0 {
                return true;
            }
            let scale = crate::gpu::GpuSubtreeCapture::effective_scale();
            let Some(cap) = crate::gpu::GpuSubtreeCapture::capture_with_scale(
                renderer,
                x0,
                y0,
                log_w,
                log_h,
                scale,
                clip_bounds,
                draw_fn,
            ) else {
                return false;
            };
            let dst_rect = Rectangle {
                x: x0,
                y: y0,
                width: log_w,
                height: log_h,
            };
            let sdf_box_rect = [
                inner_bounds.x - x0,
                inner_bounds.y - y0,
                inner_bounds.width,
                inner_bounds.height,
            ];
            renderer.with_layer(clip_bounds, |r| {
                crate::gpu::draw_gpu_blit_captured_clipped(
                    r,
                    dst_rect,
                    cap.pixels,
                    cap.phys_w,
                    cap.phys_h,
                    inner_radius,
                    sdf_box_rect,
                    1.0,
                    true,
                    cap.is_srgb,
                );
            });
            return true;
        }
    }

    #[cfg(feature = "tiny-skia")]
    {
        if inner_radius.max_radius() <= 0.05 {
            return false;
        }
        if downcast_skia_mut(renderer).is_none() {
            return false;
        }

        let x0 = clip_bounds.x.floor();
        let y0 = clip_bounds.y.floor();
        let x1 = (clip_bounds.x + clip_bounds.width).ceil();
        let y1 = (clip_bounds.y + clip_bounds.height).ceil();
        let log_w = (x1 - x0).max(0.0);
        let log_h = (y1 - y0).max(0.0);
        if log_w < 1.0 || log_h < 1.0 {
            return true;
        }

        let Some(mut buf) = OffscreenBuffer::capture_opts(
            renderer,
            x0,
            y0,
            log_w,
            log_h,
            clip_bounds,
            flush_outer_backdrop,
            draw_fn,
        ) else {
            return false;
        };

        let scale = buf.scale;
        let w_us = buf.phys_w as usize;
        let h_us = buf.phys_h as usize;
        let rel_x0 = (inner_bounds.x - x0) * scale;
        let rel_y0 = (inner_bounds.y - y0) * scale;
        let rel_w = inner_bounds.width * scale;
        let rel_h = inner_bounds.height * scale;
        let r_phys = inner_radius.scale(scale);
        let r_phys_arr = r_phys.to_array();
        let scale_q = (scale * 64.0).round() as u32;
        let cache_key = buf.layers_hash().map(|lh| {
            let mut k = (lh.rotate_left(9)
                ^ ((u64::from(buf.phys_w) << 32) | u64::from(buf.phys_h))
                ^ u64::from(scale_q).rotate_left(17))
            .wrapping_mul(0x517c_c1b7_2722_0a95);
            for v in [
                rel_x0,
                rel_y0,
                rel_w,
                rel_h,
                r_phys_arr[0],
                r_phys_arr[1],
                r_phys_arr[2],
                r_phys_arr[3],
            ] {
                k = (k.rotate_left(5) ^ u64::from(v.to_bits())).wrapping_mul(0x517c_c1b7_2722_0a95);
            }
            k
        });
        if let Some(hit) = cache_key.and_then(|key| {
            FrameContext::with(|ctx| {
                let mut cache = ctx.backend.skia.rounded_clip_cache.borrow_mut();
                let pos = cache.iter().position(|e| {
                    e.key == key && e.w == buf.phys_w && e.h == buf.phys_h && e.scale_q == scale_q
                })?;
                let entry = cache.remove(pos);
                let h = entry.handle.clone();
                cache.push(entry);
                Some(h)
            })
        }) {
            let inv_s = 1.0 / scale;
            OffscreenBuffer::blit_handle(
                renderer,
                buf.origin_x,
                buf.origin_y,
                (buf.phys_w as f32) * inv_s,
                (buf.phys_h as f32) * inv_s,
                scale,
                hit,
            );
            return true;
        }

        let rgba = buf.rasterize_into_scratch(|byte_len, sc| {
            let src = &sc.pm_bytes[..byte_len];
            let mut out = vec![0u8; byte_len];

            let max_top_r = r_phys_arr[0].max(r_phys_arr[1]) + 2.0;
            let max_bot_r = r_phys_arr[2].max(r_phys_arr[3]) + 2.0;
            let max_left_r = r_phys_arr[0].max(r_phys_arr[3]) + 2.0;
            let max_right_r = r_phys_arr[1].max(r_phys_arr[2]) + 2.0;

            for py in 0..h_us {
                let ly = (py as f32 + 0.5) - rel_y0;
                let near_y_edge = ly < max_top_r || ly > (rel_h - max_bot_r);
                let row_off = py * w_us * 4;
                let src_row = &src[row_off..row_off + w_us * 4];
                let dst_row = &mut out[row_off..row_off + w_us * 4];
                if !near_y_edge {
                    for (dst, s) in dst_row.chunks_exact_mut(4).zip(src_row.chunks_exact(4)) {
                        let a = s[3];
                        if a == 255 {
                            dst[0] = s[2];
                            dst[1] = s[1];
                            dst[2] = s[0];
                            dst[3] = 255;
                        } else if a != 0 {
                            let inv = UNPREMUL_LUT[a as usize];
                            dst[0] = ((u32::from(s[2]) * inv + 128) >> 8).min(255) as u8;
                            dst[1] = ((u32::from(s[1]) * inv + 128) >> 8).min(255) as u8;
                            dst[2] = ((u32::from(s[0]) * inv + 128) >> 8).min(255) as u8;
                            dst[3] = a;
                        }
                    }
                    continue;
                }
                for px in 0..w_us {
                    let base = px * 4;
                    let a = src_row[base + 3];
                    if a == 0 {
                        continue;
                    }
                    let lx = (px as f32 + 0.5) - rel_x0;
                    let cov = if lx < max_left_r || lx > (rel_w - max_right_r) {
                        let d = rounded_rect_sdf(lx, ly, rel_w, rel_h, r_phys);
                        (0.5 - d).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    if cov <= 1e-5 {
                        continue;
                    }
                    let (r, g, b) = if a == 255 {
                        (src_row[base + 2], src_row[base + 1], src_row[base])
                    } else {
                        let inv = UNPREMUL_LUT[a as usize];
                        (
                            ((u32::from(src_row[base + 2]) * inv + 128) >> 8).min(255) as u8,
                            ((u32::from(src_row[base + 1]) * inv + 128) >> 8).min(255) as u8,
                            ((u32::from(src_row[base]) * inv + 128) >> 8).min(255) as u8,
                        )
                    };
                    let out_a = if cov >= 0.999 {
                        a
                    } else {
                        (f32::from(a) * cov).round().clamp(0.0, 255.0) as u8
                    };
                    if out_a == 0 {
                        continue;
                    }
                    dst_row[base] = r;
                    dst_row[base + 1] = g;
                    dst_row[base + 2] = b;
                    dst_row[base + 3] = out_a;
                }
            }
            out
        });

        if let Some(rgba) = rgba {
            let h = widget_image::Handle::from_rgba(buf.phys_w, buf.phys_h, rgba);
            if let Some(key) = cache_key {
                FrameContext::with(|ctx| {
                    let mut cache = ctx.backend.skia.rounded_clip_cache.borrow_mut();
                    if cache.len() >= 16 {
                        cache.remove(0);
                    }
                    cache.push(CachedBackdropImage {
                        key,
                        w: buf.phys_w,
                        h: buf.phys_h,
                        scale_q,
                        handle: h.clone(),
                    });
                });
            }
            let inv_s = 1.0 / scale;
            OffscreenBuffer::blit_handle(
                renderer,
                buf.origin_x,
                buf.origin_y,
                (buf.phys_w as f32) * inv_s,
                (buf.phys_h as f32) * inv_s,
                scale,
                h,
            );
        }
        true
    }
    #[cfg(not(feature = "tiny-skia"))]
    {
        let _ = (renderer, inner_bounds, inner_radius, clip_bounds, draw_fn);
        false
    }
}

/// Flushes pending primitives into the active backdrop, renders the blended element into an
/// isolated offscreen surface, and blends it onto the active backdrop with exact CSS `mix-blend-mode`
/// (`wgpu`-first single-pass `MIX_BLEND_WGSL` across all 18 modes, with `tiny-skia` fallback).
pub(crate) fn draw_with_mix_blend<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    mode: MixBlendMode,
    viewport: &Rectangle,
    draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    #[cfg(feature = "wgpu")]
    if crate::gpu::has_active_gpu_backdrop() && crate::gpu::is_wgpu_renderer(renderer) {
        let _ = bounds;
        return crate::gpu::draw_gpu_with_mix_blend(renderer, mode, viewport, draw_fn);
    }

    #[cfg(feature = "tiny-skia")]
    {
        let can_use_backdrop = FrameContext::with(|ctx| {
            let cur_depth = ctx.backend.skia.offscreen_capture_depth.get();
            ctx.backend
                .skia
                .backdrop_stack
                .borrow()
                .last()
                .is_some_and(|top| cur_depth <= top.capture_depth)
        });
        if !can_use_backdrop || downcast_skia_mut(renderer).is_none() {
            return false;
        }

        let (
            full_w,
            full_h,
            scale,
            default_font,
            default_size,
            active_ops,
            deferred_batches,
            _deferred_paras,
        ) = FrameContext::with(|ctx| {
            let mut stack = ctx.backend.skia.backdrop_stack.borrow_mut();
            let top = stack.last_mut().expect("active backdrop");
            (
                top.full_w,
                top.full_h,
                top.scale,
                top.default_font,
                top.default_size,
                top.active_ops.clone(),
                std::mem::take(&mut top.deferred_fg_batches),
                std::mem::take(&mut top.deferred_fg_paragraphs),
            )
        });

        // 1. Swap out current group renderer (holds siblings behind us) and swap in a pooled one for us.
        let mut prior_skia = PooledRenderer::acquire(default_font, default_size);
        {
            let skia = downcast_skia_mut(renderer).expect("checked tiny-skia");
            std::mem::swap(skia, &mut *prior_skia);
            replay_skia_backdrop_ops(skia, &active_ops);
            unwind_skia_backdrop_ops(&mut prior_skia, &active_ops);
        }

        // Drain any deferred foreground batches sealed by prior `barrier_active_backdrop()` calls
        // ahead of `prior_skia` in exact back-to-front paint order so blended siblings composite
        // against prior backdrop-filter foregrounds and never invert Z-order.
        if !deferred_batches.is_empty() {
            use iced::advanced::Renderer as CoreRenderer;
            let full_stage = Rectangle {
                x: 0.0,
                y: 0.0,
                width: (full_w as f32) / scale,
                height: (full_h as f32) / scale,
            };
            let mut combined = PooledRenderer::acquire(default_font, default_size);
            for batch in &deferred_batches {
                if !layers_are_empty(batch) {
                    combined.with_layer(full_stage, |r| {
                        replay_skia_layers(r, batch);
                    });
                }
            }
            if !layers_are_empty(prior_skia.layers()) {
                combined.with_layer(full_stage, |r| {
                    replay_skia_layers(r, prior_skia.layers());
                });
            }
            prior_skia = combined;
        }

        // Flush `prior_skia` onto the backdrop pixmap using `SourceOver` via reused scratch.
        if !layers_are_empty(prior_skia.layers()) {
            FrameContext::with(|ctx| {
                let mut sc = ctx.effects_scratch.borrow_mut();
                if let Some(mut clip_mask) = sc.take_clip_mask(full_w, full_h) {
                    if let Some(byte_len) = (full_w as usize)
                        .checked_mul(full_h as usize)
                        .and_then(|n| n.checked_mul(4))
                        && let Some(pm_slice) = sc.borrow_pixmap_bytes(full_w, full_h)
                        && let Some(mut prior_pm) =
                            tiny_skia::PixmapMut::from_bytes(pm_slice, full_w, full_h)
                    {
                        let vp = iced_graphics::Viewport::with_physical_size(
                            iced::Size::new(full_w, full_h),
                            scale,
                        );
                        let damage = Rectangle {
                            x: 0.0,
                            y: 0.0,
                            width: (full_w as f32) / scale,
                            height: (full_h as f32) / scale,
                        };
                        prior_skia.draw(
                            &mut prior_pm,
                            &mut clip_mask,
                            &vp,
                            &[damage],
                            Color::TRANSPARENT,
                        );
                        {
                            let mut stack = ctx.backend.skia.backdrop_stack.borrow_mut();
                            let top = stack.last_mut().expect("active backdrop");
                            let x0 = top.origin_x.max(0) as usize;
                            let y0 = top.origin_y.max(0) as usize;
                            let x1 = (x0 + top.width as usize).min(full_w as usize);
                            let y1 = (y0 + top.height as usize).min(full_h as usize);
                            let EffectsScratch {
                                ref pm_bytes,
                                ref mut backdrop_pool,
                                ..
                            } = *sc;
                            if let Some(pm) = top.ensure_pixmap_mut_from_pool(backdrop_pool) {
                                blend_pixmap_region(
                                    pm,
                                    &pm_bytes[..byte_len],
                                    MixBlendMode::Normal,
                                    x0,
                                    y0,
                                    x1,
                                    y1,
                                );
                            }
                            top.is_empty = false;
                            top.flush_key = None;
                        }
                    }
                    sc.recycle_clip_mask(clip_mask);
                }
            });
        }
        drop(_deferred_paras);

        // 2. Render THIS blended element into the fresh `renderer` (which is now empty!).
        draw_fn(renderer, viewport);

        // 3. Swap out THIS element's renderer and swap in a pooled empty one for subsequent siblings.
        let mut elem_skia = PooledRenderer::acquire(default_font, default_size);
        {
            let skia = downcast_skia_mut(renderer).expect("checked tiny-skia");
            std::mem::swap(skia, &mut *elem_skia);
            replay_skia_backdrop_ops(skia, &active_ops);
            unwind_skia_backdrop_ops(&mut elem_skia, &active_ops);
        }

        // 4. Rasterize `elem_skia` and blend over `backdrop` using exact `mode` via reused scratch!
        FrameContext::with(|ctx| {
            let mut sc = ctx.effects_scratch.borrow_mut();
            if let Some(mut clip_mask) = sc.take_clip_mask(full_w, full_h) {
                if let Some(byte_len) = (full_w as usize)
                    .checked_mul(full_h as usize)
                    .and_then(|n| n.checked_mul(4))
                    && let Some(pm_slice) = sc.borrow_pixmap_bytes(full_w, full_h)
                        && let Some(mut elem_pm) =
                            tiny_skia::PixmapMut::from_bytes(pm_slice, full_w, full_h)
                        {
                            let vp = iced_graphics::Viewport::with_physical_size(
                                iced::Size::new(full_w, full_h),
                                scale,
                            );
                            let damage = Rectangle {
                                x: 0.0,
                                y: 0.0,
                                width: (full_w as f32) / scale,
                                height: (full_h as f32) / scale,
                            };
                            elem_skia.draw(
                                &mut elem_pm,
                                &mut clip_mask,
                                &vp,
                                &[damage],
                                Color::TRANSPARENT,
                            );
                            if let Some(blend_rect) = PixelRect::from_f32_clamped(
                                (bounds.x - 64.0) * scale,
                                (bounds.y - 64.0) * scale,
                                (bounds.width + 128.0) * scale,
                                (bounds.height + 128.0) * scale,
                                full_w,
                                full_h,
                            ) {
                                let mut stack = ctx.backend.skia.backdrop_stack.borrow_mut();
                                let top = stack.last_mut().expect("active backdrop");
                                let EffectsScratch {
                                    ref pm_bytes,
                                    ref mut backdrop_pool,
                                    ..
                                } = *sc;
                                if let Some(pm) = top.ensure_pixmap_mut_from_pool(backdrop_pool) {
                                    blend_pixmap_region(
                                        pm,
                                        &pm_bytes[..byte_len],
                                        mode,
                                        blend_rect.x0() as usize,
                                        blend_rect.y0() as usize,
                                        blend_rect.x1() as usize,
                                        blend_rect.y1() as usize,
                                    );
                                }
                                top.is_empty = false;
                                top.flush_key = None;
                            }
                        }
                sc.recycle_clip_mask(clip_mask);
            }
        });
        true
    }
    #[cfg(not(feature = "tiny-skia"))]
    {
        let _ = (renderer, bounds, mode, viewport, draw_fn);
        false
    }
}
