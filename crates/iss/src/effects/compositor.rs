//! Offscreen opacity, CSS mask, backdrop-group, and `mix-blend-mode` compositing.

#[cfg(feature = "tiny-skia")]
use std::any::Any;
use std::cell::Cell;
#[cfg(feature = "tiny-skia")]
use std::cell::RefCell;

thread_local! {
    static RENDER_SCALE: Cell<f32> = const { Cell::new(1.0) };
    /// Inherited fallback opacity multiplier propagated to descendant widgets when an ancestor
    /// opacity layer cannot use software offscreen compositing (e.g. `wgpu` backend).
    static INHERITED_FALLBACK_OPACITY: Cell<f32> = const { Cell::new(1.0) };
    /// Test-only hook allowing pixel tests on `tiny-skia` to exercise the exact `wgpu` fallback
    /// opacity propagation path deterministically.
    static FORCE_FALLBACK_OPACITY: Cell<bool> = const { Cell::new(false) };
    /// Nesting depth of active `ScopedOverlay::draw` passes (Gap 8: enables cross-overlay
    /// frosted-glass `backdrop-blur-*` on both `wgpu` and `tiny-skia`).
    static OVERLAY_DRAW_DEPTH: Cell<u32> = const { Cell::new(0) };
    static OVERLAY_DRAW_BOUNDS: Cell<Rectangle> = const {
        Cell::new(Rectangle {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        })
    };
    static OVERLAY_CONFIRMED_DEVICE_EPOCH: Cell<u64> = const { Cell::new(0) };
}

/// Returns the confirmed `wgpu::Device` epoch of the enclosing `IssBackdropHost` (`0` if unconfirmed).
#[cfg(feature = "wgpu")]
#[inline]
pub(crate) fn current_overlay_confirmed_device_epoch() -> u64 {
    OVERLAY_CONFIRMED_DEVICE_EPOCH.with(Cell::get)
}

/// Returns `true` when executing inside a `ScopedOverlay::draw` pass (Gap 8).
#[inline]
pub(crate) fn is_in_overlay_draw() -> bool {
    OVERLAY_DRAW_DEPTH.with(|d| d.get() > 0)
}

/// Returns the bounding box of the currently drawing `ScopedOverlay`.
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
#[inline]
pub(crate) fn current_overlay_draw_bounds() -> Rectangle {
    OVERLAY_DRAW_BOUNDS.with(Cell::get)
}

/// RAII guard entered around `ScopedOverlay::draw` so cross-overlay `backdrop-blur-*` can
/// lazily snapshot the already-recorded base-scene layers on both `wgpu` and `tiny-skia` and
/// evict transient snapshots immediately when overlay drawing ends (zero stale-frame leaks).
pub(crate) struct OverlayDrawGuard {
    prev_bounds: Rectangle,
    prev_device_epoch: u64,
}

impl OverlayDrawGuard {
    #[inline]
    pub(crate) fn enter_with_device_epoch(bounds: Rectangle, device_epoch: u64) -> Self {
        let prev_bounds = OVERLAY_DRAW_BOUNDS.with(|b| {
            let prev = b.get();
            if OVERLAY_DRAW_DEPTH.with(|d| d.get()) == 0 {
                b.set(bounds);
            } else {
                b.set(prev.union(&bounds));
            }
            prev
        });
        let prev_device_epoch = OVERLAY_CONFIRMED_DEVICE_EPOCH.with(|e| {
            let prev = e.get();
            if device_epoch != 0 {
                e.set(device_epoch);
            }
            prev
        });
        OVERLAY_DRAW_DEPTH.with(|d| d.set(d.get().saturating_add(1)));
        Self {
            prev_bounds,
            prev_device_epoch,
        }
    }
}

impl Drop for OverlayDrawGuard {
    #[inline]
    fn drop(&mut self) {
        OVERLAY_DRAW_BOUNDS.with(|b| b.set(self.prev_bounds));
        OVERLAY_CONFIRMED_DEVICE_EPOCH.with(|e| e.set(self.prev_device_epoch));
        let remaining = OVERLAY_DRAW_DEPTH.with(|d| {
            let next = d.get().saturating_sub(1);
            d.set(next);
            next
        });
        if remaining == 0 {
            // Note: on `wgpu`, `OVERLAY_GPU_BACKDROP_CACHE` is keyed by `base_scene_sig` and
            // cleared deterministically when `IssBackdropHost::overlay()` returns `None` (modal
            // closed), so warm modal frames reuse the captured base backdrop with 0 re-renders!
            #[cfg(feature = "tiny-skia")]
            if let Some(old) = OVERLAY_SKIA_BACKDROP_CACHE.with(|c| c.borrow_mut().take()) {
                EFFECTS_SCRATCH.with(|sc| {
                    let mut sc = sc.borrow_mut();
                    if sc.backdrop_pool.len() < 4 {
                        sc.backdrop_pool.push(old.bgra);
                    }
                });
            }
        }
    }
}

/// RAII guard setting the active physical pixel scale factor (`0.5..=4.0`, default `1.0`)
/// on the current thread and restoring the previous value on drop.
pub(crate) struct RenderScaleGuard {
    prev: f32,
}

impl RenderScaleGuard {
    #[inline]
    pub(crate) fn enter(scale: f32) -> Self {
        let clamped = if scale.is_finite() && scale >= 0.5 {
            scale.clamp(0.5, 4.0)
        } else {
            1.0
        };
        let prev = RENDER_SCALE.with(|c| {
            let p = c.get();
            c.set(clamped);
            p
        });
        Self { prev }
    }
}

impl Drop for RenderScaleGuard {
    #[inline]
    fn drop(&mut self) {
        RENDER_SCALE.with(|c| c.set(self.prev));
    }
}

/// Runs `f` with the active physical pixel scale factor (`1.0` default, e.g. `2.0` on HiDPI/Retina)
/// so offscreen compositing, shadows, transforms, filters, and SVG rasterization match the parent
/// surface's crisp physical pixel density.
pub fn with_render_scale<R>(scale: f32, f: impl FnOnce() -> R) -> R {
    let _guard = RenderScaleGuard::enter(scale);
    f()
}

/// Returns the active HiDPI physical pixel scale factor set by [`crate::scale_scope`] or
/// [`with_render_scale`] (default `1.0`).
#[inline]
pub fn current_render_scale() -> f32 {
    RENDER_SCALE.with(Cell::get)
}

/// Returns the active inherited fallback opacity multiplier (`1.0` whenever offscreen compositing
/// handled ancestor opacity, or `< 1.0` on `wgpu` / non-offscreen backends).
#[inline]
pub(crate) fn current_inherited_fallback_opacity() -> f32 {
    INHERITED_FALLBACK_OPACITY.with(Cell::get)
}

/// RAII guard multiplying [`INHERITED_FALLBACK_OPACITY`] for descendant widgets when an ancestor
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
        let prev = INHERITED_FALLBACK_OPACITY.with(|c| {
            let p = c.get();
            c.set((p * f).clamp(0.0, 1.0));
            p
        });
        Self { prev, active: true }
    }
}

impl Drop for FallbackOpacityGuard {
    #[inline]
    fn drop(&mut self) {
        if self.active {
            INHERITED_FALLBACK_OPACITY.with(|c| c.set(self.prev));
        }
    }
}

#[inline]
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
pub(crate) fn is_fallback_opacity_forced() -> bool {
    FORCE_FALLBACK_OPACITY.with(Cell::get)
}

/// Internal test helper forcing pure-opacity layers onto the `wgpu` fallback propagation path so
/// pixel tests can verify identical 50%-opacity behavior on both `tiny-skia` and `wgpu`.
#[doc(hidden)]
pub fn with_fallback_opacity_mode<R>(f: impl FnOnce() -> R) -> R {
    struct Reset(bool);
    impl Drop for Reset {
        fn drop(&mut self) {
            FORCE_FALLBACK_OPACITY.with(|c| c.set(self.0));
        }
    }
    let prev = FORCE_FALLBACK_OPACITY.with(|c| {
        let p = c.get();
        c.set(true);
        p
    });
    let _g = Reset(prev);
    f()
}

use iced::advanced::image as adv_image;
use iced::widget::image as widget_image;
#[cfg(feature = "tiny-skia")]
use iced::Color;
use iced::{Padding, Rectangle};

use iss_core::{ColdEffects, MixBlendMode, ResolvedCorners};

#[cfg(feature = "tiny-skia")]
use super::blend::blend_rgba;
#[cfg(feature = "tiny-skia")]
use super::masks::eval_mask_field;
#[cfg(feature = "tiny-skia")]
use super::pixel_rect::PixelRect;
#[cfg(feature = "tiny-skia")]
use super::shadows::{rounded_rect_sdf, EffectsScratch, PooledRenderer, EFFECTS_SCRATCH};

// ============================================================================
// 5. Safe Offscreen Subtree Compositor (Opacity, Mask, Mix-Blend-Mode)
// ============================================================================

#[cfg(feature = "tiny-skia")]
struct BackdropFrame {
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
            if let Some(bgra) = self.cached_bgra.take() {
                if pm.data().len() == bgra.len() {
                    pm.data_mut().copy_from_slice(&bgra);
                }
            }
            self.pixmap = Some(pm);
        }
        self.pixmap.as_mut()
    }

    fn ensure_pixmap_mut(&mut self) -> Option<&mut tiny_skia::Pixmap> {
        if self.pixmap.is_none() {
            let mut pm = EFFECTS_SCRATCH
                .with(|sc| sc.borrow_mut().acquire_backdrop_pixmap(self.full_w, self.full_h))?;
            if let Some(bgra) = self.cached_bgra.take() {
                if pm.data().len() == bgra.len() {
                    pm.data_mut().copy_from_slice(&bgra);
                }
            }
            self.pixmap = Some(pm);
        }
        self.pixmap.as_mut()
    }
}

#[cfg(feature = "tiny-skia")]
struct OverlaySkiaBackdrop {
    bgra: Vec<u8>,
    full_w: u32,
    full_h: u32,
    scale: f32,
}

#[cfg(feature = "tiny-skia")]
thread_local! {
    static BACKDROP_STACK: RefCell<Vec<BackdropFrame>> = const { RefCell::new(Vec::new()) };
    static OVERLAY_SKIA_BACKDROP_CACHE: RefCell<Option<OverlaySkiaBackdrop>> = const { RefCell::new(None) };
    /// Nesting depth of `OffscreenBuffer::capture_with_scale`. While `> 0`, the active
    /// `renderer` is a swapped offscreen capture buffer with a translation transform, NOT
    /// the enclosing backdrop group renderer, so `flush_active_backdrop` must not swap it.
    static OFFSCREEN_CAPTURE_DEPTH: Cell<u32> = const { Cell::new(0) };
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
        BACKDROP_STACK.with(|s| !s.borrow().is_empty())
    }
    #[cfg(not(feature = "tiny-skia"))]
    {
        false
    }
}

/// Downcasts a generic Iced `&mut Renderer` to `&mut iced_tiny_skia::Renderer` using 100% safe `Any`.
#[cfg(feature = "tiny-skia")]
pub(crate) fn downcast_skia_mut<Renderer: 'static>(
    renderer: &mut Renderer,
) -> Option<&mut iced_tiny_skia::Renderer> {
    if std::any::TypeId::of::<Renderer>() == std::any::TypeId::of::<iced_tiny_skia::Renderer>() {
        return (renderer as &mut dyn Any).downcast_mut::<iced_tiny_skia::Renderer>();
    }
    #[cfg(feature = "wgpu")]
    if std::any::TypeId::of::<Renderer>() == std::any::TypeId::of::<iced::Renderer>() {
        if let Some(iced::Renderer::Secondary(skia)) =
            (renderer as &mut dyn Any).downcast_mut::<iced::Renderer>()
        {
            return Some(skia);
        }
    }
    #[cfg(not(feature = "wgpu"))]
    if std::any::TypeId::of::<Renderer>() == std::any::TypeId::of::<iced::Renderer>()
        && std::any::TypeId::of::<iced::Renderer>()
            != std::any::TypeId::of::<iced_tiny_skia::Renderer>()
    {
        static WARNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if !WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
            const MSG: &str = "iss backend feature mismatch: `iced` has both `wgpu` and \
                `tiny-skia` enabled (so `iced::Renderer` is the fallback enum), while `iss` \
                was compiled with `tiny-skia` only (`default-features = false`). Keep `iss` \
                default features enabled, or set `iced = { version = \"0.14\", \
                default-features = false, features = [\"tiny-skia\"] }` so both crates agree \
                on the renderer type.";
            eprintln!("[iss] WARNING: {MSG}");
            debug_assert!(false, "{MSG}");
        }
    }
    None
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
        BACKDROP_STACK.with(|s| {
            if let Some(top) = s.borrow().last() {
                top.scale
            } else {
                current_render_scale().clamp(1.0, 3.0)
            }
        })
    }

    /// Selects `FilterMethod::Linear` whenever `scale > 1.05` or destination bounds are not
    /// pixel-aligned, and `FilterMethod::Nearest` only for pixel-aligned `@1x` blits.
    #[inline]
    pub(crate) fn filter_method(scale: f32, aligned: bool) -> adv_image::FilterMethod {
        if scale > 1.05 || !aligned {
            adv_image::FilterMethod::Linear
        } else {
            adv_image::FilterMethod::Nearest
        }
    }

    /// Captures a child draw closure into a pooled `iced_tiny_skia::Renderer` targeting a physical
    /// pixel grid of `(log_w * scale).ceil() x (log_h * scale).ceil()` anchored at `(x0, y0)`.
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
        use iced::advanced::text::Renderer as TextRenderer;

        let (default_font, default_size) = {
            let skia = downcast_skia_mut(renderer)?;
            (skia.default_font(), skia.default_size())
        };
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
                let _ = OFFSCREEN_CAPTURE_DEPTH.try_with(|d| d.set(d.get().saturating_sub(1)));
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
                OFFSCREEN_CAPTURE_DEPTH.with(|d| d.set(d.get().saturating_sub(1)));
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
        OFFSCREEN_CAPTURE_DEPTH.with(|d| d.set(d.get().saturating_add(1)));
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

    /// Captures a child draw closure at [`Self::effective_scale()`].
    pub(crate) fn capture<Renderer>(
        renderer: &mut Renderer,
        x0: f32,
        y0: f32,
        log_w: f32,
        log_h: f32,
        capture_vp: Rectangle,
        draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
    ) -> Option<Self>
    where
        Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
    {
        Self::capture_with_scale(
            renderer,
            x0,
            y0,
            log_w,
            log_h,
            Self::effective_scale(),
            capture_vp,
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
    /// with `(byte_len, &mut EffectsScratch)` so callers inside `effects` can read `sc.pm_bytes`
    /// alongside mutable scratch fields (`mask_field`, etc.) with zero extra allocations.
    pub(super) fn rasterize_into_scratch<R>(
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
        EFFECTS_SCRATCH.with(|sc_cell| {
            let mut sc = sc_cell.borrow_mut();
            let mut clip_mask = sc.take_clip_mask(phys_w, phys_h)?;
            let byte_len = (phys_w as usize).checked_mul(phys_h as usize)?.checked_mul(4)?;
            let pm_slice = sc.borrow_pixmap_bytes(phys_w, phys_h)?;
            let mut pixmap = tiny_skia::PixmapMut::from_bytes(pm_slice, phys_w, phys_h)?;
            let vp = iced_graphics::Viewport::with_physical_size(
                iced::Size::new(phys_w, phys_h),
                scale,
            );
            self.offscreen.draw(
                &mut pixmap,
                &mut clip_mask,
                &vp,
                &[local_vp],
                Color::TRANSPARENT,
            );
            sc.recycle_clip_mask(clip_mask);
            Some(f(byte_len, &mut sc))
        })
    }

    /// Blits a pre-built image handle into logical `(x0, y0, draw_w, draw_h)` with HiDPI-aware
    /// filtering (`Linear` when `scale > 1.05` or unaligned, `Nearest` when `@1x` aligned).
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
        let aligned = (x0 - x0.round()).abs() < 1e-4
            && (y0 - y0.round()).abs() < 1e-4
            && (draw_w - draw_w.round()).abs() < 1e-4
            && (draw_h - draw_h.round()).abs() < 1e-4;
        let filter = Self::filter_method(scale, aligned);
        let draw_rect = Rectangle {
            x: x0,
            y: y0,
            width: draw_w,
            height: draw_h,
        };
        renderer.draw_image(
            adv_image::Image::new(handle)
                .filter_method(filter)
                .snap(scale <= 1.05 && aligned),
            draw_rect,
            draw_rect,
        );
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

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
#[inline]
fn effects_outer_pad(effects: Option<&ColdEffects>, extra_outer_pad: f32) -> f32 {
    let base = crate::filters::decorations_outer_bleed_pad(
        None,
        iced::Shadow::default(),
        0.0,
        false,
        None,
        effects,
    );
    base.max(extra_outer_pad.max(0.0)).clamp(0.0, 220.0)
}

/// Renders an entire widget subtree into an offscreen HiDPI surface, applies group `opacity`
/// and/or CSS `mask-*`, and draws the composited RGBA layer back onto `renderer` (`wgpu`-first
/// single-pass GPU blit / `MASK_COMPOSITE_WGSL`, with `tiny-skia` software fallback).
///
/// Returns `true` if compositing succeeded; `false` only on non-`wgpu`/non-`tiny-skia` minimal
/// renderers (or when `with_fallback_opacity_mode` is forced for testing).
#[allow(dead_code, clippy::too_many_arguments)]
pub(crate) fn draw_subtree_with_opacity_and_mask<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    border_widths: [f32; 4],
    border_radius: ResolvedCorners,
    user_pad: Padding,
    opacity: f32,
    effects: Option<&ColdEffects>,
    viewport: &Rectangle,
    draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    draw_subtree_with_opacity_and_mask_with_pad(
        renderer,
        bounds,
        border_widths,
        border_radius,
        user_pad,
        opacity,
        effects,
        None,
        None,
        viewport,
        0.0,
        draw_fn,
    )
}

/// Like [`draw_subtree_with_opacity_and_mask`], with an explicit `extra_outer_pad` (computed via
/// `crate::filters::decorations_outer_bleed_pad` or `crate::filters::style_outer_bleed_pad`) so
/// outer `shadow-*` presets, `ring-*`, and `outline-*` + `outline-offset-*` are never clipped,
/// plus optional first-class AA `clip-path` geometry (`clip_geom`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_subtree_with_opacity_and_mask_with_pad<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    border_widths: [f32; 4],
    border_radius: ResolvedCorners,
    user_pad: Padding,
    opacity: f32,
    effects: Option<&ColdEffects>,
    custom_mask_specs: Option<&[iss_core::values::PaintImageSpec<iss_core::storage::OwnedStorage>]>,
    clip_geom: Option<(Rectangle, &iss_core::values::ResolvedClipGeometry)>,
    viewport: &Rectangle,
    extra_outer_pad: f32,
    draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    #[cfg(feature = "wgpu")]
    {
        let has_mask = effects.is_some_and(ColdEffects::has_active_mask)
            || custom_mask_specs.is_some_and(|s| !s.is_empty());
        let active_clip = clip_geom.filter(|(_, g)| !g.is_none());
        let has_clip = active_clip.is_some();
        if !has_mask && !has_clip && is_fallback_opacity_forced() {
            return false;
        }
        if crate::gpu::is_wgpu_renderer(renderer) {
            let pad = effects_outer_pad(effects, extra_outer_pad);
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
            let css_mask_r8 = if has_mask {
                Some(super::masks::cached_gpu_mask_r8(
                    effects,
                    custom_mask_specs,
                    bounds,
                    border_widths,
                    border_radius,
                    user_pad,
                    x0,
                    y0,
                    cap.phys_w,
                    cap.phys_h,
                    cap.scale,
                ))
            } else {
                None
            };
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
        let has_mask = effects.is_some_and(ColdEffects::has_active_mask)
            || custom_mask_specs.is_some_and(|s| !s.is_empty());
        let active_clip = clip_geom.filter(|(_, g)| !g.is_none());
        let has_clip = active_clip.is_some();
        if !has_mask && !has_clip && is_fallback_opacity_forced() {
            return false;
        }
        if downcast_skia_mut(renderer).is_none() {
            return false;
        }

        // Expand capture rect only when outer shadows, text-shadows, rings, or outlines exist
        // around `bounds`, clamped to the active viewport (`0.0` floor for plain opacity/mask).
        let pad = effects_outer_pad(effects, extra_outer_pad);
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
        let Some(mut buf) =
            OffscreenBuffer::capture(renderer, x0, y0, log_w, log_h, capture_vp, draw_fn)
        else {
            return false;
        };

        let phys_w = buf.phys_w as usize;
        let phys_h = buf.phys_h as usize;
        let scale = buf.scale;
        let rgba = buf.rasterize_into_scratch(|byte_len, sc| {
            let EffectsScratch {
                ref pm_bytes,
                ref mut mask_field,
                ..
            } = *sc;
            let mask_slice = if has_mask || has_clip {
                if has_mask {
                    eval_mask_field(
                        effects,
                        custom_mask_specs,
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
            effects,
            viewport,
            extra_outer_pad,
            draw_fn,
        );
        false
    }
}

#[cfg(feature = "tiny-skia")]
struct CachedFlush {
    key: u64,
    w: u32,
    h: u32,
    bgra: std::rc::Rc<Vec<u8>>,
}

#[cfg(feature = "tiny-skia")]
struct CachedBackdropImage {
    key: u64,
    w: u32,
    h: u32,
    handle: widget_image::Handle,
}

#[cfg(feature = "tiny-skia")]
thread_local! {
    static FLUSH_CACHE: RefCell<Vec<CachedFlush>> = const { RefCell::new(Vec::new()) };
    static STATIC_BACKDROP_CACHE: RefCell<Vec<CachedBackdropImage>> = const { RefCell::new(Vec::new()) };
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

/// Fast structural hash over an `iced_tiny_skia` layer stack (quads, image handles, text/primitive
/// counts) used to skip redundant offscreen software rasterizations when primitives are unchanged.
#[cfg(feature = "tiny-skia")]
pub(crate) fn hash_skia_layers(layers: &[iced_tiny_skia::Layer]) -> Option<u64> {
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

    let mut h = 0x9e37_79b9_7f4a_7c15u64;
    h = mix(h, layers.len() as u64);
    for layer in layers {
        // Bail out if custom primitives or live text exist (only cache pure quad + cached image scenes).
        if !layer.primitives.is_empty() || !layer.text.is_empty() {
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
            h = mix(h, u64::from(q.shadow.blur_radius.to_bits()));
            match bg {
                iced::Background::Color(c) => h = mix_color(h, *c),
                iced::Background::Gradient(_) => return None,
            }
        }
        h = mix(h, layer.images.len() as u64);
        for img in &layer.images {
            match img {
                iced_graphics::Image::Raster { image, bounds, .. } => {
                    h = mix_rect(h, *bounds);
                    let mut dh = std::collections::hash_map::DefaultHasher::new();
                    image.handle.id().hash(&mut dh);
                    h = mix(h, dh.finish());
                }
                iced_graphics::Image::Vector { svg, bounds, .. } => {
                    h = mix_rect(h, *bounds);
                    h = mix(h, svg.handle.id());
                    if let Some(c) = svg.color {
                        h = mix_color(h, c);
                    }
                }
            }
        }
    }
    Some(h)
}

/// Composites a straight-alpha RGBA image directly onto the top active backdrop pixmap at `(bx0, by0)`
/// using integer Porter-Duff source-over, avoiding a redundant full-canvas `flush_active_backdrop`.
#[cfg(feature = "tiny-skia")]
#[allow(dead_code)]
pub(crate) fn blend_rgba_straight_onto_active_backdrop(
    bx0: usize,
    by0: usize,
    img_w: usize,
    img_h: usize,
    rgba: &[u8],
) -> bool {
    BACKDROP_STACK.with(|s| {
        let mut stack = s.borrow_mut();
        let Some(top) = stack.last_mut() else {
            return false;
        };
        top.is_empty = false;
        top.flush_key = None;
        let Some(pm) = top.ensure_pixmap_mut() else {
            return false;
        };
        let dst_w = pm.width() as usize;
        let dst_h = pm.height() as usize;
        let dst_data = pm.data_mut();
        let max_y = img_h.min(dst_h.saturating_sub(by0));
        let max_x = img_w.min(dst_w.saturating_sub(bx0));
        for py in 0..max_y {
            let srow = py * img_w;
            let drow = (by0 + py) * dst_w + bx0;
            for px in 0..max_x {
                let si = (srow + px) * 4;
                let sa = rgba[si + 3] as u32;
                if sa == 0 {
                    continue;
                }
                let di = (drow + px) * 4;
                let sr = rgba[si] as u32;
                let sg = rgba[si + 1] as u32;
                let sb = rgba[si + 2] as u32;
                if sa == 255 {
                    dst_data[di] = sb as u8;
                    dst_data[di + 1] = sg as u8;
                    dst_data[di + 2] = sr as u8;
                    dst_data[di + 3] = 255;
                    continue;
                }
                let psr = (sr * sa + 127) / 255;
                let psg = (sg * sa + 127) / 255;
                let psb = (sb * sa + 127) / 255;
                if dst_data[di + 3] == 0 {
                    dst_data[di] = psb as u8;
                    dst_data[di + 1] = psg as u8;
                    dst_data[di + 2] = psr as u8;
                    dst_data[di + 3] = sa as u8;
                    continue;
                }
                let inv_sa = 255 - sa;
                dst_data[di] = (psb + (dst_data[di] as u32 * inv_sa + 127) / 255).min(255) as u8;
                dst_data[di + 1] = (psg + (dst_data[di + 1] as u32 * inv_sa + 127) / 255).min(255) as u8;
                dst_data[di + 2] = (psr + (dst_data[di + 2] as u32 * inv_sa + 127) / 255).min(255) as u8;
                dst_data[di + 3] = (sa + (dst_data[di + 3] as u32 * inv_sa + 127) / 255).min(255) as u8;
            }
        }
        true
    })
}

/// Flushes pending primitives in the active backdrop group renderer onto the top backdrop
/// (`wgpu`-first GPU snapshot, with `tiny-skia` software fallback).
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
pub(crate) fn flush_active_backdrop<Renderer: 'static>(renderer: &mut Renderer) -> bool {
    #[cfg(feature = "wgpu")]
    if crate::gpu::has_active_gpu_backdrop() && crate::gpu::is_wgpu_renderer(renderer) {
        return crate::gpu::flush_active_gpu_backdrop(renderer);
    }
    #[cfg(feature = "tiny-skia")]
    {
        if !has_active_backdrop()
            || OFFSCREEN_CAPTURE_DEPTH.with(Cell::get) > 0
            || downcast_skia_mut(renderer).is_none()
        {
            return false;
        }
    let (full_w, full_h, scale, default_font, default_size) = BACKDROP_STACK.with(|s| {
        let stack = s.borrow();
        let top = stack.last().expect("active backdrop");
        (
            top.full_w,
            top.full_h,
            top.scale,
            top.default_font,
            top.default_size,
        )
    });

    let mut prior_skia = PooledRenderer::acquire(default_font, default_size);
    {
        let skia = downcast_skia_mut(renderer).expect("checked tiny-skia");
        std::mem::swap(skia, &mut *prior_skia);
    }

    let layers = prior_skia.layers();
    if layers.is_empty()
        || layers
            .iter()
            .all(|l| l.quads.is_empty() && l.images.is_empty() && l.text.is_empty() && l.primitives.is_empty())
    {
        return true;
    }

    let flush_key = hash_skia_layers(layers).map(|lh| {
        (lh.rotate_left(5)
            ^ ((u64::from(full_w) << 32) | u64::from(full_h))
            ^ u64::from(scale.to_bits()).rotate_left(13))
            .wrapping_mul(0x517c_c1b7_2722_0a95)
    });
    if let Some(key) = flush_key {
        let hit = FLUSH_CACHE.with(|fc| {
            let mut cache = fc.borrow_mut();
            let pos = cache.iter().position(|e| e.key == key && e.w == full_w && e.h == full_h)?;
            let entry = cache.remove(pos);
            BACKDROP_STACK.with(|s| {
                let mut stack = s.borrow_mut();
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
            });
            cache.push(entry);
            Some(())
        });
        if hit.is_some() {
            return true;
        }
    }

    EFFECTS_SCRATCH.with(|sc_cell| {
        let mut sc = sc_cell.borrow_mut();
        if let Some(mut clip_mask) = sc.take_clip_mask(full_w, full_h) {
            if let Some(byte_len) = (full_w as usize)
                .checked_mul(full_h as usize)
                .and_then(|n| n.checked_mul(4))
            {
                if let Some(pm_slice) = sc.borrow_pixmap_bytes(full_w, full_h) {
                    if let Some(mut prior_pm) =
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
                        let EffectsScratch {
                            ref pm_bytes,
                            ref mut backdrop_pool,
                            ..
                        } = *sc;
                        let slice = &pm_bytes[..byte_len];
                        let cached_rc = flush_key.map(|_| std::rc::Rc::new(slice.to_vec()));
                        BACKDROP_STACK.with(|s| {
                            let mut stack = s.borrow_mut();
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
                                    top.flush_key = flush_key;
                                } else if let Some(pm) = top.ensure_pixmap_mut_from_pool(backdrop_pool) {
                                    pm.data_mut().copy_from_slice(slice);
                                    top.flush_key = None;
                                }
                            } else if let Some(pm) = top.ensure_pixmap_mut_from_pool(backdrop_pool) {
                                blend_pixmap_region(
                                    pm,
                                    slice,
                                    MixBlendMode::Normal,
                                    x0,
                                    y0,
                                    x1,
                                    y1,
                                );
                                top.flush_key = None;
                            }
                            top.is_empty = false;
                        });
                        if let (Some(key), Some(bgra)) = (flush_key, cached_rc) {
                            FLUSH_CACHE.with(|fc| {
                                let mut cache = fc.borrow_mut();
                                if cache.len() >= 12 {
                                    cache.remove(0);
                                }
                                cache.push(CachedFlush {
                                    key,
                                    w: full_w,
                                    h: full_h,
                                    bgra,
                                });
                            });
                        }
                    }
                }
            }
            sc.recycle_clip_mask(clip_mask);
        }
    });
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
    BACKDROP_STACK.with(|s| s.borrow().last().and_then(|top| top.flush_key))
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
    BACKDROP_STACK.with(|s| {
        let mut stack = s.borrow_mut();
        let Some(top) = stack.last_mut() else {
            return;
        };
        let scale = top.scale;
        let eff_radius = eff_radius.scale(scale);
        let Some(ref mut pm) = top.pixmap else {
            return;
        };
        let pm_w = pm.width();
        let pm_h = pm.height();
        let root_x0 = top.origin_x.max(0) as isize;
        let root_y0 = top.origin_y.max(0) as isize;
        let Some(root_rect) = PixelRect::from_signed_clamped(
            root_x0,
            root_y0,
            root_x0.saturating_add(top.width as isize),
            root_y0.saturating_add(top.height as isize),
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
    BACKDROP_STACK.with(|s| {
        let stack = s.borrow();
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

    let needs_capture = OVERLAY_SKIA_BACKDROP_CACHE.with(|c| {
        c.borrow()
            .as_ref()
            .is_none_or(|b| b.full_w < req_w || b.full_h < req_h || (b.scale - scale).abs() > 1e-3)
    });

    if needs_capture {
        let skia = downcast_skia_mut(renderer)?;
        let (mut pm, mut clip_mask) = EFFECTS_SCRATCH.with(|sc_cell| {
            let mut sc = sc_cell.borrow_mut();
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
        skia.draw(&mut pm.as_mut(), &mut clip_mask, &vp, &[damage], Color::TRANSPARENT);
        let prev = OVERLAY_SKIA_BACKDROP_CACHE.with(|c| {
            c.borrow_mut().replace(OverlaySkiaBackdrop {
                bgra: pm.take(),
                full_w: req_w,
                full_h: req_h,
                scale,
            })
        });
        EFFECTS_SCRATCH.with(|sc_cell| {
            let mut sc = sc_cell.borrow_mut();
            sc.recycle_clip_mask(clip_mask);
            if let Some(old) = prev {
                if sc.backdrop_pool.len() < 4 {
                    sc.backdrop_pool.push(old.bgra);
                }
            }
        });
    }

    OVERLAY_SKIA_BACKDROP_CACHE.with(|c| {
        let guard = c.borrow();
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
                let _ = BACKDROP_STACK.try_with(|s| {
                    let _ = s.borrow_mut().pop();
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
                let frame = BACKDROP_STACK
                    .with(|s| s.borrow_mut().pop().expect("balanced backdrop"));
                (group, frame)
            }
        }

        let mut group_skia = PooledRenderer::acquire(default_font, default_size);
        BACKDROP_STACK.with(|s| {
            s.borrow_mut().push(BackdropFrame {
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

        let has_outer_clip = clip_radii.is_some_and(|r| !r.is_zero());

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

        // Compute tight damage rect of `group_skia` (e.g. only the foreground card) so we
        // don't rasterize/blend empty background margin around the card on every hover.
        let tail_bounds = {
            let mut min_x = f32::INFINITY;
            let mut min_y = f32::INFINITY;
            let mut max_x = f32::NEG_INFINITY;
            let mut max_y = f32::NEG_INFINITY;
            for l in group_skia.layers() {
                let mut expand = |r: Rectangle| {
                    min_x = min_x.min(r.x);
                    min_y = min_y.min(r.y);
                    max_x = max_x.max(r.x + r.width);
                    max_y = max_y.max(r.y + r.height);
                };
                for (q, _) in &l.quads {
                    let pad = q.shadow.blur_radius.ceil()
                        + q.shadow.offset.x.abs().max(q.shadow.offset.y.abs());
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
                if !l.text.is_empty() || !l.primitives.is_empty() {
                    expand(l.bounds);
                }
            }
            if let Some(rr) = root_rect {
                PixelRect::from_extents_clamped(
                    min_x * scale,
                    min_y * scale,
                    max_x * scale,
                    max_y * scale,
                    full_w,
                    full_h,
                )
                .and_then(|r| r.intersect(rr))
                .map(|r| (r.x0() as usize, r.y0() as usize, r.x1() as usize, r.y1() as usize))
            } else {
                None
            }
        };

        if !has_outer_clip {
            // Fast split path: emit the static backdrop (background + orbs + blurred glass) via a
            // content-addressed cached `Handle` (0 ms decode + 0 ms damage on hover!) and replay
            // foreground layers directly onto `renderer` (zero intermediate software rasterization
            // and exact per-widget dirty-rect damage!).
            let can_replay = can_replay_skia_layers(group_skia.layers());
            let (bg_handle_opt, fg_opt) = EFFECTS_SCRATCH.with(|sc_cell| {
                let mut sc = sc_cell.borrow_mut();
                let stride = full_w as usize;

                let bg_handle = if out_w > 0 && out_h > 0 {
                    if let Some(src) = frame.data() {
                        let key = if let Some(fk) = frame.flush_key {
                            ((fk ^ ((out_w as u64) << 32) ^ (out_h as u64))
                                .rotate_left(7)
                                ^ ((x0 as u64) << 16)
                                ^ (y0 as u64))
                                .wrapping_mul(0x517c_c1b7_2722_0a95)
                        } else {
                            let mut k = 0x9e37_79b9_7f4a_7c15u64 ^ ((out_w as u64) << 32) ^ (out_h as u64);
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
                        let cached = STATIC_BACKDROP_CACHE.with(|c| {
                            let mut cache = c.borrow_mut();
                            let pos = cache.iter().position(|e| {
                                e.key == key && e.w == out_w as u32 && e.h == out_h as u32
                            })?;
                            let entry = cache.remove(pos);
                            let h = entry.handle.clone();
                            cache.push(entry);
                            Some(h)
                        });
                        let h = cached.unwrap_or_else(|| {
                            let rgba = crop_bgra_to_rgba(src, stride, x0, y0, out_w, out_h);
                            let h = widget_image::Handle::from_rgba(out_w as u32, out_h as u32, rgba);
                            STATIC_BACKDROP_CACHE.with(|c| {
                                let mut cache = c.borrow_mut();
                                if cache.len() >= 12 {
                                    cache.remove(0);
                                }
                                cache.push(CachedBackdropImage {
                                    key,
                                    w: out_w as u32,
                                    h: out_h as u32,
                                    handle: h.clone(),
                                });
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
                        group_skia.draw(
                            &mut tail_pm,
                            &mut clip_mask,
                            &vp,
                            &[damage],
                            Color::TRANSPARENT,
                        );
                        sc.recycle_clip_mask(clip_mask);
                        let rgba = crop_bgra_to_rgba(&sc.pm_bytes, stride, tx0, ty0, tw, th);
                        let handle = widget_image::Handle::from_rgba(tw as u32, th as u32, rgba);
                        Some((handle, tx0, ty0, tw, th))
                    })
                };

                if let Some(pm) = frame.pixmap {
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
                // Push a dedicated layer so foreground quads NEVER merge into `bg_handle`'s
                // layer (within a single tiny-skia layer, quads draw before images).
                skia.with_layer(stage_rect, |r| {
                    replay_skia_layers(r, group_skia.layers());
                });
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
            return true;
        }

        let rgba_opt = EFFECTS_SCRATCH.with(|sc_cell| {
            let mut sc = sc_cell.borrow_mut();

            if let Some((tx0, ty0, tx1, ty1)) = tail_bounds {
                if let Some(mut clip_mask) = sc.take_clip_mask(full_w, full_h) {
                    if let Some(byte_len) = (full_w as usize)
                        .checked_mul(full_h as usize)
                        .and_then(|n| n.checked_mul(4))
                    {
                        if let Some(pm_slice) = sc.borrow_pixmap_bytes(full_w, full_h) {
                            if let Some(mut tail_pm) =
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
                                group_skia.draw(
                                    &mut tail_pm,
                                    &mut clip_mask,
                                    &vp,
                                    &[damage],
                                    Color::TRANSPARENT,
                                );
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
                        }
                    }
                    sc.recycle_clip_mask(clip_mask);
                }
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
    draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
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

        let Some(mut buf) =
            OffscreenBuffer::capture(renderer, x0, y0, log_w, log_h, clip_bounds, draw_fn)
        else {
            return false;
        };

        let scale = buf.scale;
        let w_us = buf.phys_w as usize;
        let h_us = buf.phys_h as usize;
        let rgba = buf.rasterize_into_scratch(|byte_len, sc| {
            let src = &sc.pm_bytes[..byte_len];
            let mut out = vec![0u8; byte_len];

            let rel_x0 = (inner_bounds.x - x0) * scale;
            let rel_y0 = (inner_bounds.y - y0) * scale;
            let rel_w = inner_bounds.width * scale;
            let rel_h = inner_bounds.height * scale;
            let r_phys = inner_radius.scale(scale);
            let r_phys_arr = r_phys.to_array();
            let max_top_r = r_phys_arr[0].max(r_phys_arr[1]) + 2.0;
            let max_bot_r = r_phys_arr[2].max(r_phys_arr[3]) + 2.0;
            let max_left_r = r_phys_arr[0].max(r_phys_arr[3]) + 2.0;
            let max_right_r = r_phys_arr[1].max(r_phys_arr[2]) + 2.0;

            for py in 0..h_us {
                let ly = (py as f32 + 0.5) - rel_y0;
                let near_y_edge = ly < max_top_r || ly > (rel_h - max_bot_r);
                let row = py * w_us;
                for px in 0..w_us {
                    let base = (row + px) * 4;
                    let a = src[base + 3];
                    if a == 0 {
                        continue;
                    }
                    let cov = if near_y_edge {
                        let lx = (px as f32 + 0.5) - rel_x0;
                        if lx < max_left_r || lx > (rel_w - max_right_r) {
                            let d = rounded_rect_sdf(lx, ly, rel_w, rel_h, r_phys);
                            (0.5 - d).clamp(0.0, 1.0)
                        } else {
                            1.0
                        }
                    } else {
                        1.0
                    };
                    if cov <= 1e-5 {
                        continue;
                    }
                    let (r, g, b) = if a == 255 {
                        (src[base + 2], src[base + 1], src[base])
                    } else {
                        let inv = UNPREMUL_LUT[a as usize];
                        (
                            ((u32::from(src[base + 2]) * inv + 128) >> 8).min(255) as u8,
                            ((u32::from(src[base + 1]) * inv + 128) >> 8).min(255) as u8,
                            ((u32::from(src[base]) * inv + 128) >> 8).min(255) as u8,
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
                    out[base] = r;
                    out[base + 1] = g;
                    out[base + 2] = b;
                    out[base + 3] = out_a;
                }
            }
            out
        });

        if let Some(rgba) = rgba {
            buf.blit_self_rgba(renderer, rgba);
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
        if !has_active_backdrop()
            || OFFSCREEN_CAPTURE_DEPTH.with(Cell::get) > 0
            || downcast_skia_mut(renderer).is_none()
        {
            return false;
        }

        let (full_w, full_h, scale, default_font, default_size) = BACKDROP_STACK.with(|s| {
            let stack = s.borrow();
            let top = stack.last().expect("active backdrop");
            (
                top.full_w,
                top.full_h,
                top.scale,
                top.default_font,
                top.default_size,
            )
        });

        // 1. Swap out current group renderer (holds siblings behind us) and swap in a pooled one for us.
        let mut prior_skia = PooledRenderer::acquire(default_font, default_size);
        {
            let skia = downcast_skia_mut(renderer).expect("checked tiny-skia");
            std::mem::swap(skia, &mut *prior_skia);
        }

        // Flush `prior_skia` onto the backdrop pixmap using `SourceOver` via reused scratch.
        EFFECTS_SCRATCH.with(|sc_cell| {
            let mut sc = sc_cell.borrow_mut();
            if let Some(mut clip_mask) = sc.take_clip_mask(full_w, full_h) {
                if let Some(byte_len) = (full_w as usize)
                    .checked_mul(full_h as usize)
                    .and_then(|n| n.checked_mul(4))
                {
                    if let Some(pm_slice) = sc.borrow_pixmap_bytes(full_w, full_h) {
                        if let Some(mut prior_pm) =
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
                            BACKDROP_STACK.with(|s| {
                                let mut stack = s.borrow_mut();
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
                            });
                        }
                    }
                }
                sc.recycle_clip_mask(clip_mask);
            }
        });

        // 2. Render THIS blended element into the fresh `renderer` (which is now empty!).
        draw_fn(renderer, viewport);

        // 3. Swap out THIS element's renderer and swap in a pooled empty one for subsequent siblings.
        let mut elem_skia = PooledRenderer::acquire(default_font, default_size);
        {
            let skia = downcast_skia_mut(renderer).expect("checked tiny-skia");
            std::mem::swap(skia, &mut *elem_skia);
        }

        // 4. Rasterize `elem_skia` and blend over `backdrop` using exact `mode` via reused scratch!
        EFFECTS_SCRATCH.with(|sc_cell| {
            let mut sc = sc_cell.borrow_mut();
            if let Some(mut clip_mask) = sc.take_clip_mask(full_w, full_h) {
                if let Some(byte_len) = (full_w as usize)
                    .checked_mul(full_h as usize)
                    .and_then(|n| n.checked_mul(4))
                {
                    if let Some(pm_slice) = sc.borrow_pixmap_bytes(full_w, full_h) {
                        if let Some(mut elem_pm) =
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
                                BACKDROP_STACK.with(|s| {
                                    let mut stack = s.borrow_mut();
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
                                });
                            }
                        }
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
