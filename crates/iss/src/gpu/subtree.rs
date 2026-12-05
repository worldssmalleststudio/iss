//! Shared offscreen GPU subtree capture helper ([`GpuSubtreeCapture`]) for Milestones G3-G5.
//!
//! Captures any arbitrary Iced widget subtree (quads, gradients, borders, shadows, text, images,
//! SVGs, and nested `IssGpuPrimitive`s) using a pooled headless `iced_wgpu::Renderer` (zero
//! `tiny-skia` dependency, `#![forbid(unsafe_code)]`) into crisp HiDPI premultiplied RGBA8 pixels
//! ready for upload into the main [`super::IssGpuPipeline`]'s 64px-bucketed [`super::GpuTexturePool`].

use std::cell::{Cell, RefCell};
use std::sync::Arc;

use iced::advanced::renderer::Renderer as _;
use iced::advanced::text::Renderer as _;
use iced::{Color, Font, Pixels, Point, Rectangle, Size, Transformation, Vector};
use iced_graphics::{Shell, Viewport};
use iced_wgpu::wgpu;

use iss_core::MixBlendMode;

use super::pool::MAX_TEXTURE_DIM;
use super::{downcast_wgpu_mut, draw_gpu_blit_captured, draw_gpu_mix_blend};

const MAX_POOLED_SUB_RENDERERS: usize = 4;
const MAX_CACHED_SUBTREES: usize = 64;
const MAX_CACHE_BYTES: usize = 24 * 1024 * 1024;

struct SubtreeCaptureCache {
    entries: Vec<(u64, CapturedSubtree)>,
    total_bytes: usize,
}

impl SubtreeCaptureCache {
    const fn new() -> Self {
        Self {
            entries: Vec::new(),
            total_bytes: 0,
        }
    }

    fn get(&mut self, key: u64) -> Option<CapturedSubtree> {
        let pos = self.entries.iter().position(|(k, _)| *k == key)?;
        let entry = self.entries.remove(pos);
        let out = entry.1.clone();
        self.entries.push(entry);
        Some(out)
    }

    fn insert(&mut self, key: u64, val: CapturedSubtree) {
        let sz = val.rgba.len();
        if sz > MAX_CACHE_BYTES / 2 {
            return;
        }
        if let Some(pos) = self.entries.iter().position(|(k, _)| *k == key) {
            let old = self.entries.remove(pos);
            self.total_bytes = self.total_bytes.saturating_sub(old.1.rgba.len());
        }
        while !self.entries.is_empty()
            && (self.entries.len() >= MAX_CACHED_SUBTREES
                || self.total_bytes.saturating_add(sz) > MAX_CACHE_BYTES)
        {
            let evicted = self.entries.remove(0);
            self.total_bytes = self.total_bytes.saturating_sub(evicted.1.rgba.len());
        }
        self.total_bytes = self.total_bytes.saturating_add(sz);
        self.entries.push((key, val));
    }
}

/// Scoped RAII hint supplying a content-addressed cache key to the immediately following
/// [`GpuSubtreeCapture::capture_with_scale`] or [`run_gpu_backdrop_group_clipped`] call.
pub struct CaptureCacheKeyGuard {
    prev: Option<u64>,
}

impl CaptureCacheKeyGuard {
    #[inline]
    pub fn enter(key: Option<u64>) -> Self {
        let prev = PENDING_CAPTURE_CACHE_KEY.with(|c| c.replace(key));
        Self { prev }
    }
}

impl Drop for CaptureCacheKeyGuard {
    #[inline]
    fn drop(&mut self) {
        PENDING_CAPTURE_CACHE_KEY.with(|c| c.set(self.prev));
    }
}

#[inline]
fn take_pending_cache_key() -> Option<u64> {
    PENDING_CAPTURE_CACHE_KEY.with(Cell::take)
}

#[inline]
fn mix_cache_key(mut h: u64, v: u64) -> u64 {
    h ^= v;
    h.wrapping_mul(0x0000_0100_0000_01b3)
}

/// Captured HiDPI offscreen GPU subtree bitmap (premultiplied RGBA8).
#[derive(Debug, Clone)]
pub struct CapturedSubtree {
    pub rgba: Arc<[u8]>,
    pub phys_w: u32,
    pub phys_h: u32,
    pub scale: f32,
    pub is_srgb: bool,
}

struct SubtreeRendererPool {
    /// `None` = not yet initialized; `Some(None)` = no GPU adapter available on host.
    engine: Option<Option<iced_wgpu::Engine>>,
    renderers: Vec<(Font, Pixels, iced_wgpu::Renderer)>,
}

impl SubtreeRendererPool {
    const fn new() -> Self {
        Self {
            engine: None,
            renderers: Vec::new(),
        }
    }

    fn ensure_engine(&mut self) -> Option<&iced_wgpu::Engine> {
        if self.engine.is_none() {
            self.engine = Some(init_headless_wgpu_engine());
        }
        self.engine.as_ref().and_then(Option::as_ref)
    }

    fn acquire(&mut self, font: Font, size: Pixels) -> Option<iced_wgpu::Renderer> {
        if let Some(pos) = self
            .renderers
            .iter()
            .position(|(f, s, _)| *f == font && (s.0 - size.0).abs() < 1e-3)
        {
            return Some(self.renderers.swap_remove(pos).2);
        }
        let engine = self.ensure_engine()?.clone();
        Some(iced_wgpu::Renderer::new(engine, font, size))
    }

    fn release(&mut self, font: Font, size: Pixels, mut renderer: iced_wgpu::Renderer) {
        renderer.reset(Rectangle::with_size(Size::ZERO));
        if self.renderers.len() < MAX_POOLED_SUB_RENDERERS {
            self.renderers.push((font, size, renderer));
        }
    }
}

thread_local! {
    static SUBTREE_POOL: RefCell<SubtreeRendererPool> = const { RefCell::new(SubtreeRendererPool::new()) };
    static SUBTREE_CAPTURE_CACHE: RefCell<SubtreeCaptureCache> = const { RefCell::new(SubtreeCaptureCache::new()) };
    static PENDING_CAPTURE_CACHE_KEY: Cell<Option<u64>> = const { Cell::new(None) };
    static GPU_BACKDROP_STACK: RefCell<Vec<GpuBackdropFrame>> = const { RefCell::new(Vec::new()) };
    static OVERLAY_GPU_BACKDROP_CACHE: RefCell<Option<GpuBackdropSnapshot>> = const { RefCell::new(None) };
}

/// Active GPU backdrop capture frame for `mix-blend-mode` (G4) and `backdrop-filter` (G5).
#[derive(Clone)]
pub struct GpuBackdropSnapshot {
    pub rgba: Arc<[u8]>,
    pub origin_x: f32,
    pub origin_y: f32,
    pub log_w: f32,
    pub log_h: f32,
    pub phys_w: u32,
    pub phys_h: u32,
    pub scale: f32,
    pub is_srgb: bool,
}

struct GpuBackdropFrame {
    origin_x: f32,
    origin_y: f32,
    log_w: f32,
    log_h: f32,
    phys_w: u32,
    phys_h: u32,
    scale: f32,
    is_srgb: bool,
    default_font: Font,
    default_size: Pixels,
    flushed: Option<Arc<[u8]>>,
}

fn init_headless_wgpu_engine() -> Option<iced_wgpu::Engine> {
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY),
        flags: wgpu::InstanceFlags::empty(),
        ..Default::default()
    });
    let adapter = iced::futures::executor::block_on(instance.request_adapter(
        &wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: None,
            force_fallback_adapter: false,
        },
    ))
    .ok()
    .or_else(|| {
        iced::futures::executor::block_on(instance.request_adapter(
            &wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                compatible_surface: None,
                force_fallback_adapter: true,
            },
        ))
        .ok()
    })?;

    let (device, queue) = iced::futures::executor::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: Some("iss::gpu offscreen subtree device"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits {
                max_bind_groups: 2,
                ..wgpu::Limits::default()
            },
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            trace: wgpu::Trace::Off,
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
        },
    ))
    .ok()?;

    let format = if iced_graphics::color::GAMMA_CORRECTION {
        wgpu::TextureFormat::Rgba8UnormSrgb
    } else {
        wgpu::TextureFormat::Rgba8Unorm
    };

    Some(iced_wgpu::Engine::new(
        &adapter,
        device,
        queue,
        format,
        None,
        Shell::headless(),
    ))
}

/// Shared offscreen GPU subtree capture entrypoint for Milestones G3-G5.
pub struct GpuSubtreeCapture;

impl GpuSubtreeCapture {
    /// Effective physical HiDPI capture scale factor (`current_render_scale().clamp(1.0, 3.0)`).
    #[inline]
    pub fn effective_scale() -> f32 {
        let s = crate::effects::current_render_scale();
        if s.is_finite() {
            s.clamp(1.0, 3.0)
        } else {
            1.0
        }
    }

    /// Captures `draw_fn` rendered into logical box `(origin_x, origin_y, logical_w, logical_h)`
    /// at physical scale `scale` using a pooled headless `iced_wgpu::Renderer`.
    ///
    /// Returns `None` if `renderer` is not a live `iced_wgpu::Renderer` (or no GPU adapter exists).
    #[allow(clippy::too_many_arguments)]
    pub fn capture_with_scale<Renderer>(
        renderer: &mut Renderer,
        origin_x: f32,
        origin_y: f32,
        logical_w: f32,
        logical_h: f32,
        scale: f32,
        child_viewport: Rectangle,
        draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
    ) -> Option<CapturedSubtree>
    where
        Renderer: iced::advanced::Renderer + 'static,
    {
        let pending_key = take_pending_cache_key();
        if !origin_x.is_finite()
            || !origin_y.is_finite()
            || !logical_w.is_finite()
            || !logical_h.is_finite()
            || logical_w <= 0.0
            || logical_h <= 0.0
        {
            return None;
        }
        let log_w = logical_w.max(1.0);
        let log_h = logical_h.max(1.0);
        let max_dim = MAX_TEXTURE_DIM as f32;
        let eff_scale = if scale.is_finite() {
            scale
                .min(max_dim / log_w)
                .min(max_dim / log_h)
                .clamp(0.05, 4.0)
        } else {
            1.0
        };
        let phys_w = (log_w * eff_scale).ceil().clamp(1.0, max_dim) as u32;
        let phys_h = (log_h * eff_scale).ceil().clamp(1.0, max_dim) as u32;

        let (default_font, default_size) = {
            let wgpu_r = downcast_wgpu_mut(renderer)?;
            (wgpu_r.default_font(), wgpu_r.default_size())
        };
        let is_srgb = iced_graphics::color::GAMMA_CORRECTION;
        let full_cache_key = pending_key.map(|k| {
            let mut h = mix_cache_key(k, 0x5355_4254_5245_4501);
            h = mix_cache_key(h, u64::from(phys_w));
            h = mix_cache_key(h, u64::from(phys_h));
            h = mix_cache_key(h, u64::from(eff_scale.to_bits()));
            h = mix_cache_key(h, u64::from(is_srgb));
            h
        });
        if let Some(ck) = full_cache_key {
            if let Some(hit) = SUBTREE_CAPTURE_CACHE.with(|c| c.borrow_mut().get(ck)) {
                return Some(hit);
            }
        }

        let mut sub = SUBTREE_POOL.with(|pool| pool.borrow_mut().acquire(default_font, default_size))?;
        sub.reset(Rectangle::new(Point::ORIGIN, Size::new(log_w, log_h)));

        // Swap the live `iced_wgpu::Renderer` with the pooled offscreen `sub` renderer inside an
        // RAII guard so even an unwinding panic restores the caller's main renderer cleanly.
        struct SwapBack<'a, R: 'static> {
            renderer: &'a mut R,
            saved: Option<iced_wgpu::Renderer>,
        }
        impl<R: 'static> Drop for SwapBack<'_, R> {
            fn drop(&mut self) {
                if let (Some(wgpu_r), Some(mut orig)) =
                    (downcast_wgpu_mut(self.renderer), self.saved.take())
                {
                    std::mem::swap(wgpu_r, &mut orig);
                    // Put the captured `sub` back into `self.saved`? Drop only runs on unwind
                    // because normal flow uses `finish()`.
                }
            }
        }
        impl<R: 'static> SwapBack<'_, R> {
            fn finish(mut self) -> iced_wgpu::Renderer {
                let mut orig = self.saved.take().expect("saved main wgpu renderer");
                let wgpu_r = downcast_wgpu_mut(self.renderer).expect("checked wgpu renderer");
                std::mem::swap(wgpu_r, &mut orig);
                orig
            }
        }

        let main_saved = {
            let wgpu_r = downcast_wgpu_mut(renderer).expect("checked wgpu renderer");
            std::mem::replace(wgpu_r, sub)
        };
        let guard = SwapBack {
            renderer,
            saved: Some(main_saved),
        };
        guard
            .renderer
            .with_translation(Vector::new(-origin_x, -origin_y), |r| {
                draw_fn(r, &child_viewport);
            });
        let mut captured_renderer = guard.finish();

        let vp = Viewport::with_physical_size(Size::new(phys_w, phys_h), eff_scale);
        let rgba = captured_renderer.screenshot(&vp, Color::TRANSPARENT);

        SUBTREE_POOL.with(|pool| {
            pool.borrow_mut()
                .release(default_font, default_size, captured_renderer);
        });

        let captured = CapturedSubtree {
            rgba: Arc::from(rgba),
            phys_w,
            phys_h,
            scale: eff_scale,
            is_srgb,
        };
        if let Some(ck) = full_cache_key {
            SUBTREE_CAPTURE_CACHE.with(|c| c.borrow_mut().insert(ck, captured.clone()));
        }
        Some(captured)
    }
}

/// Returns `true` when a GPU backdrop capture group is active on the current thread.
#[inline]
pub fn has_active_gpu_backdrop() -> bool {
    GPU_BACKDROP_STACK.with(|s| !s.borrow().is_empty())
}

/// Flushes the currently accumulated GPU backdrop group into a cached RGBA8 snapshot
/// (used by G4 `mix-blend-mode` + `backdrop-filter` and G5 GPU `backdrop-blur-*`).
pub fn flush_active_gpu_backdrop<Renderer: 'static>(renderer: &mut Renderer) -> bool {
    let Some(wgpu_r) = downcast_wgpu_mut(renderer) else {
        return false;
    };
    let meta = GPU_BACKDROP_STACK.with(|s| {
        s.borrow()
            .last()
            .map(|f| (f.origin_x, f.origin_y, f.phys_w, f.phys_h, f.scale))
    });
    let Some((ox, oy, phys_w, phys_h, scale)) = meta else {
        return false;
    };
    wgpu_r.end_transformation();
    let vp = Viewport::with_physical_size(Size::new(phys_w, phys_h), scale);
    let rgba: Arc<[u8]> = Arc::from(wgpu_r.screenshot(&vp, Color::TRANSPARENT));
    wgpu_r.start_transformation(Transformation::translate(-ox, -oy));
    GPU_BACKDROP_STACK.with(|s| {
        if let Some(top) = s.borrow_mut().last_mut() {
            top.flushed = Some(rgba);
        }
    });
    true
}

/// Returns the latest flushed GPU backdrop snapshot if a GPU backdrop group is active.
pub fn current_gpu_backdrop_snapshot() -> Option<GpuBackdropSnapshot> {
    GPU_BACKDROP_STACK.with(|s| {
        let stack = s.borrow();
        let top = stack.last()?;
        let rgba = top.flushed.clone()?;
        Some(GpuBackdropSnapshot {
            rgba,
            origin_x: top.origin_x,
            origin_y: top.origin_y,
            log_w: top.log_w,
            log_h: top.log_h,
            phys_w: top.phys_w,
            phys_h: top.phys_h,
            scale: top.scale,
            is_srgb: top.is_srgb,
        })
    })
}

/// Clears the transient per-overlay-draw GPU backdrop snapshot (called automatically on
/// `OverlayDrawGuard::drop` so zero GPU/CPU backdrop bytes linger between frames).
#[inline]
pub fn clear_overlay_gpu_backdrop_cache() {
    OVERLAY_GPU_BACKDROP_CACHE.with(|c| {
        *c.borrow_mut() = None;
    });
}

/// Lazily snapshots the live `iced_wgpu::Renderer`'s already-recorded base-scene layers for
/// cross-overlay `backdrop-blur-*` (UI SDK Gap 8), caching the snapshot for the duration of
/// the active `ScopedOverlay::draw` pass so multiple glass cards in one overlay share 1 capture.
pub fn capture_or_reuse_overlay_gpu_backdrop<Renderer: 'static>(
    renderer: &mut Renderer,
    needed_bounds: Rectangle,
    overlay_bounds: Rectangle,
) -> Option<GpuBackdropSnapshot> {
    let union = needed_bounds.union(&overlay_bounds);
    let req_w = (union.x + union.width + 64.0).ceil().max(1.0);
    let req_h = (union.y + union.height + 64.0).ceil().max(1.0);
    if !req_w.is_finite() || !req_h.is_finite() {
        return None;
    }
    if let Some(existing) = OVERLAY_GPU_BACKDROP_CACHE.with(|c| {
        let guard = c.borrow();
        guard.as_ref().and_then(|snap| {
            if snap.log_w + 0.5 >= req_w && snap.log_h + 0.5 >= req_h {
                Some(snap.clone())
            } else {
                None
            }
        })
    }) {
        return Some(existing);
    }

    let wgpu_r = downcast_wgpu_mut(renderer)?;
    let max_dim = MAX_TEXTURE_DIM as f32;
    let eff_scale = GpuSubtreeCapture::effective_scale()
        .min(max_dim / req_w)
        .min(max_dim / req_h)
        .clamp(0.05, 4.0);
    let phys_w = (req_w * eff_scale).ceil().clamp(1.0, max_dim) as u32;
    let phys_h = (req_h * eff_scale).ceil().clamp(1.0, max_dim) as u32;
    let vp = Viewport::with_physical_size(Size::new(phys_w, phys_h), eff_scale);
    let rgba: Arc<[u8]> = Arc::from(wgpu_r.screenshot(&vp, Color::TRANSPARENT));
    let snap = GpuBackdropSnapshot {
        rgba,
        origin_x: 0.0,
        origin_y: 0.0,
        log_w: req_w,
        log_h: req_h,
        phys_w,
        phys_h,
        scale: eff_scale,
        is_srgb: iced_graphics::color::GAMMA_CORRECTION,
    };
    OVERLAY_GPU_BACKDROP_CACHE.with(|c| {
        *c.borrow_mut() = Some(snap.clone());
    });
    Some(snap)
}

/// Runs a GPU backdrop capture group over `bounds` (with optional SDF rounded-rect clip) for
/// `mix-blend-mode` (G4), `isolation: isolate`, and `backdrop-filter` (G5).
pub fn run_gpu_backdrop_group_clipped<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    clip_radii: Option<[f32; 4]>,
    viewport: &Rectangle,
    draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
) -> bool
where
    Renderer: iced::advanced::Renderer + 'static,
{
    let pending_key = take_pending_cache_key();
    let (default_font, default_size) = {
        let Some(wgpu_r) = downcast_wgpu_mut(renderer) else {
            return false;
        };
        (wgpu_r.default_font(), wgpu_r.default_size())
    };
    if !bounds.x.is_finite()
        || !bounds.y.is_finite()
        || !bounds.width.is_finite()
        || !bounds.height.is_finite()
        || !viewport.x.is_finite()
        || !viewport.y.is_finite()
        || !viewport.width.is_finite()
        || !viewport.height.is_finite()
    {
        return true;
    }

    let ox = bounds.x.floor().max(viewport.x.floor());
    let oy = bounds.y.floor().max(viewport.y.floor());
    let x1 = (bounds.x + bounds.width)
        .ceil()
        .min((viewport.x + viewport.width).ceil());
    let y1 = (bounds.y + bounds.height)
        .ceil()
        .min((viewport.y + viewport.height).ceil());
    let log_w = (x1 - ox).max(0.0);
    let log_h = (y1 - oy).max(0.0);
    if log_w < 1.0 || log_h < 1.0 {
        return true;
    }

    let max_dim = MAX_TEXTURE_DIM as f32;
    let eff_scale = GpuSubtreeCapture::effective_scale()
        .min(max_dim / log_w)
        .min(max_dim / log_h)
        .clamp(0.05, 4.0);
    let phys_w = (log_w * eff_scale).ceil().clamp(1.0, max_dim) as u32;
    let phys_h = (log_h * eff_scale).ceil().clamp(1.0, max_dim) as u32;
    let is_srgb = iced_graphics::color::GAMMA_CORRECTION;
    let dst_rect = Rectangle {
        x: ox,
        y: oy,
        width: log_w,
        height: log_h,
    };
    let full_cache_key = if !has_active_gpu_backdrop() {
        pending_key.map(|k| {
            let mut h = mix_cache_key(k, 0x4241_434B_4452_4F50);
            h = mix_cache_key(h, u64::from(phys_w));
            h = mix_cache_key(h, u64::from(phys_h));
            h = mix_cache_key(h, u64::from(eff_scale.to_bits()));
            h = mix_cache_key(h, u64::from(is_srgb));
            h = mix_cache_key(h, u64::from((bounds.x - ox).to_bits()));
            h = mix_cache_key(h, u64::from((bounds.y - oy).to_bits()));
            h
        })
    } else {
        None
    };
    if let Some(ck) = full_cache_key {
        if let Some(hit) = SUBTREE_CAPTURE_CACHE.with(|c| c.borrow_mut().get(ck)) {
            draw_gpu_blit_captured(
                renderer,
                dst_rect,
                hit.rgba,
                phys_w,
                phys_h,
                clip_radii.unwrap_or([0.0; 4]),
                1.0,
                true,
                is_srgb,
            );
            return true;
        }
    }

    let Some(mut group_r) =
        SUBTREE_POOL.with(|pool| pool.borrow_mut().acquire(default_font, default_size))
    else {
        return false;
    };
    group_r.reset(Rectangle::new(Point::ORIGIN, Size::new(log_w, log_h)));
    group_r.start_transformation(Transformation::translate(-ox, -oy));

    struct BackdropGuard<'a, R: 'static> {
        renderer: &'a mut R,
        saved: Option<iced_wgpu::Renderer>,
    }
    impl<R: 'static> Drop for BackdropGuard<'_, R> {
        fn drop(&mut self) {
            GPU_BACKDROP_STACK.with(|s| {
                let _ = s.borrow_mut().pop();
            });
            if let (Some(wgpu_r), Some(mut orig)) =
                (downcast_wgpu_mut(self.renderer), self.saved.take())
            {
                std::mem::swap(wgpu_r, &mut orig);
            }
        }
    }
    impl<R: 'static> BackdropGuard<'_, R> {
        fn finish(mut self) -> iced_wgpu::Renderer {
            let mut orig = self.saved.take().expect("saved main wgpu renderer");
            let wgpu_r = downcast_wgpu_mut(self.renderer).expect("checked wgpu renderer");
            std::mem::swap(wgpu_r, &mut orig);
            orig
        }
    }

    GPU_BACKDROP_STACK.with(|s| {
        s.borrow_mut().push(GpuBackdropFrame {
            origin_x: ox,
            origin_y: oy,
            log_w,
            log_h,
            phys_w,
            phys_h,
            scale: eff_scale,
            is_srgb,
            default_font,
            default_size,
            flushed: None,
        });
    });

    let main_saved = {
        let wgpu_r = downcast_wgpu_mut(renderer).expect("checked wgpu renderer");
        std::mem::replace(wgpu_r, group_r)
    };
    let guard = BackdropGuard {
        renderer,
        saved: Some(main_saved),
    };

    draw_fn(guard.renderer, viewport);

    let mut final_r = guard.finish();
    final_r.end_transformation();
    let vp = Viewport::with_physical_size(Size::new(phys_w, phys_h), eff_scale);
    let final_rgba: Arc<[u8]> = Arc::from(final_r.screenshot(&vp, Color::TRANSPARENT));
    SUBTREE_POOL.with(|pool| {
        pool.borrow_mut()
            .release(default_font, default_size, final_r);
    });
    if let Some(ck) = full_cache_key {
        SUBTREE_CAPTURE_CACHE.with(|c| {
            c.borrow_mut().insert(
                ck,
                CapturedSubtree {
                    rgba: final_rgba.clone(),
                    phys_w,
                    phys_h,
                    scale: eff_scale,
                    is_srgb,
                },
            );
        });
    }

    draw_gpu_blit_captured(
        renderer,
        dst_rect,
        final_rgba,
        phys_w,
        phys_h,
        clip_radii.unwrap_or([0.0; 4]),
        1.0,
        true,
        is_srgb,
    );
    true
}

/// Captures the active GPU backdrop and the blended child subtree, then composites them via
/// single-pass `MIX_BLEND_WGSL` across all 18 W3C `mix-blend-mode`s directly on the GPU.
pub fn draw_gpu_with_mix_blend<Renderer>(
    renderer: &mut Renderer,
    mode: MixBlendMode,
    viewport: &Rectangle,
    draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
) -> bool
where
    Renderer: iced::advanced::Renderer + 'static,
{
    if downcast_wgpu_mut(renderer).is_none() {
        return false;
    }
    let meta = GPU_BACKDROP_STACK.with(|s| {
        s.borrow().last().map(|f| {
            (
                f.origin_x,
                f.origin_y,
                f.log_w,
                f.log_h,
                f.phys_w,
                f.phys_h,
                f.scale,
                f.is_srgb,
                f.default_font,
                f.default_size,
            )
        })
    });
    let Some((ox, oy, log_w, log_h, phys_w, phys_h, scale, is_srgb, default_font, default_size)) =
        meta
    else {
        return false;
    };

    let Some(mut elem_r) =
        SUBTREE_POOL.with(|pool| pool.borrow_mut().acquire(default_font, default_size))
    else {
        return false;
    };
    elem_r.reset(Rectangle::new(Point::ORIGIN, Size::new(log_w, log_h)));
    elem_r.start_transformation(Transformation::translate(-ox, -oy));

    // 1. Swap out current group renderer (holds prior siblings) and install fresh `elem_r`
    //    inside an RAII guard so even an unwinding panic restores `prior_r` cleanly.
    struct BlendSwapGuard<'a, R: 'static> {
        renderer: &'a mut R,
        saved: Option<iced_wgpu::Renderer>,
        ox: f32,
        oy: f32,
    }
    impl<R: 'static> Drop for BlendSwapGuard<'_, R> {
        fn drop(&mut self) {
            if let (Some(wgpu_r), Some(mut orig)) =
                (downcast_wgpu_mut(self.renderer), self.saved.take())
            {
                orig.start_transformation(Transformation::translate(-self.ox, -self.oy));
                std::mem::swap(wgpu_r, &mut orig);
            }
        }
    }
    impl<R: 'static> BlendSwapGuard<'_, R> {
        fn finish(mut self) -> iced_wgpu::Renderer {
            let mut orig = self.saved.take().expect("saved prior wgpu renderer");
            let wgpu_r = downcast_wgpu_mut(self.renderer).expect("checked wgpu renderer");
            std::mem::swap(wgpu_r, &mut orig);
            orig
        }
    }

    let mut prior_r = {
        let wgpu_r = downcast_wgpu_mut(renderer).expect("checked wgpu renderer");
        std::mem::replace(wgpu_r, elem_r)
    };
    prior_r.end_transformation();
    let vp = Viewport::with_physical_size(Size::new(phys_w, phys_h), scale);
    let dst_rgba: Arc<[u8]> = Arc::from(prior_r.screenshot(&vp, Color::TRANSPARENT));
    prior_r.reset(Rectangle::new(Point::ORIGIN, Size::new(log_w, log_h)));

    let guard = BlendSwapGuard {
        renderer,
        saved: Some(prior_r),
        ox,
        oy,
    };

    // 2. Render blended child into `guard.renderer` (`elem_r`).
    draw_fn(guard.renderer, viewport);

    // 3. Restore clean `prior_r` as `next_r`, extract `elem_r`, and snapshot blended child.
    let mut captured_elem = guard.finish();
    captured_elem.end_transformation();
    let src_rgba: Arc<[u8]> = Arc::from(captured_elem.screenshot(&vp, Color::TRANSPARENT));
    SUBTREE_POOL.with(|pool| {
        pool.borrow_mut()
            .release(default_font, default_size, captured_elem);
    });

    // 4. Composite `MIX_BLEND_WGSL` (`BlendState::REPLACE`) over the group rect into `next_r`,
    //    then restore `translate(-ox, -oy)` so subsequent siblings paint on top cleanly.
    let local_rect = Rectangle::new(Point::ORIGIN, Size::new(log_w, log_h));
    draw_gpu_mix_blend(
        renderer,
        local_rect,
        src_rgba,
        dst_rgba,
        phys_w,
        phys_h,
        is_srgb,
        is_srgb,
        mode as u8,
    );
    if let Some(wgpu_r) = downcast_wgpu_mut(renderer) {
        wgpu_r.start_transformation(Transformation::translate(-ox, -oy));
    }
    GPU_BACKDROP_STACK.with(|s| {
        if let Some(top) = s.borrow_mut().last_mut() {
            top.flushed = None;
        }
    });
    true
}
