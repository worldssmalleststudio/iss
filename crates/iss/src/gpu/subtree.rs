//! Shared offscreen GPU subtree capture helper ([`GpuSubtreeCapture`]) for Milestones G3-G5.
//!
//! Captures any arbitrary Iced widget subtree (quads, gradients, borders, shadows, text, images,
//! SVGs, and nested `IssGpuPrimitive`s) using a pooled headless `iced_wgpu::Renderer` (zero
//! `tiny-skia` dependency, `#![forbid(unsafe_code)]`) into crisp HiDPI premultiplied RGBA8 pixels
//! ready for upload into the main [`super::IssGpuPipeline`]'s 64px-bucketed [`super::GpuTexturePool`].

use std::cell::RefCell;
use std::sync::Arc;

use iced::advanced::renderer::Renderer as _;
use iced::advanced::text::Renderer as _;
use iced::{Color, Font, Pixels, Point, Rectangle, Size, Vector};
use iced_graphics::{Shell, Viewport};
use iced_wgpu::wgpu;

use super::downcast_wgpu_mut;
use super::pool::MAX_TEXTURE_DIM;

const MAX_POOLED_SUB_RENDERERS: usize = 4;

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

        Some(CapturedSubtree {
            rgba: Arc::from(rgba),
            phys_w,
            phys_h,
            scale: eff_scale,
            is_srgb: iced_graphics::color::GAMMA_CORRECTION,
        })
    }
}
