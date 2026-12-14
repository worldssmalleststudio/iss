//! Shared dual-backend rendering math, compositor utilities, and backend-specific frame state
//! (`wgpu` + `tiny-skia`).

#[cfg(not(any(feature = "wgpu", feature = "tiny-skia")))]
compile_error!("iss requires at least one rendering backend feature: `wgpu` or `tiny-skia`.");

pub(crate) mod blur_math;
pub(crate) mod clip_mask;

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
use std::cell::{Cell, RefCell};

#[cfg(feature = "wgpu")]
pub(crate) struct WgpuFrameState {
    pub(crate) clip_mask_cache: RefCell<Vec<clip_mask::CachedClipMaskEntry>>,
    pub(crate) mask_cache: RefCell<Vec<crate::effects::masks::CachedGpuMaskEntry>>,
    pub(crate) in_fallback_capture: Cell<bool>,
    pub(crate) active_gpu_scope: RefCell<crate::gpu::subtree::ActiveGpuScope>,
    pub(crate) offscreen_capture_depth: Cell<u32>,
    pub(crate) in_frame0_handshake: Cell<bool>,
    pub(crate) pending_capture_cache_key: Cell<Option<u64>>,
    pub(crate) pending_backdrop_pre_glass_hint: Cell<Option<(Option<u64>, bool)>>,
    pub(crate) gpu_backdrop_stack: RefCell<Vec<crate::gpu::subtree::GpuBackdropFrame>>,
    pub(crate) current_overlay_base_sig: Cell<u64>,
    pub(crate) svg_wgpu_image_cache: RefCell<crate::svg::SvgWgpuImageCache>,
    #[cfg(test)]
    pub(crate) svg_wgpu_handle_cache: RefCell<Vec<crate::svg::CachedSvgWgpuEntry>>,
    pub(crate) svg_wgpu_cache_hits: Cell<u64>,
    pub(crate) svg_wgpu_cache_misses: Cell<u64>,
}

#[cfg(feature = "wgpu")]
impl WgpuFrameState {
    fn new() -> Self {
        Self {
            clip_mask_cache: RefCell::new(Vec::new()),
            mask_cache: RefCell::new(Vec::new()),
            in_fallback_capture: Cell::new(false),
            active_gpu_scope: RefCell::new(crate::gpu::subtree::ActiveGpuScope::default()),
            offscreen_capture_depth: Cell::new(0),
            in_frame0_handshake: Cell::new(false),
            pending_capture_cache_key: Cell::new(None),
            pending_backdrop_pre_glass_hint: Cell::new(None),
            gpu_backdrop_stack: RefCell::new(Vec::new()),
            current_overlay_base_sig: Cell::new(0),
            svg_wgpu_image_cache: RefCell::new(crate::svg::SvgWgpuImageCache::new()),
            #[cfg(test)]
            svg_wgpu_handle_cache: RefCell::new(Vec::new()),
            svg_wgpu_cache_hits: Cell::new(0),
            svg_wgpu_cache_misses: Cell::new(0),
        }
    }
}

#[cfg(feature = "tiny-skia")]
pub(crate) struct SkiaFrameState {
    pub(crate) backdrop_stack: RefCell<Vec<crate::effects::compositor::BackdropFrame>>,
    pub(crate) overlay_backdrop_cache:
        RefCell<Option<crate::effects::compositor::OverlaySkiaBackdrop>>,
    pub(crate) offscreen_capture_depth: Cell<u32>,
    pub(crate) flush_cache: RefCell<Vec<crate::effects::compositor::CachedFlush>>,
    pub(crate) static_backdrop_cache: RefCell<Vec<crate::effects::compositor::CachedBackdropImage>>,
    pub(crate) text_shadow_cache: RefCell<Vec<crate::effects::shadows::CachedTextShadowEntry>>,
    pub(crate) offscreen_renderer_pool: RefCell<Vec<iced_tiny_skia::Renderer>>,
    pub(crate) filters_scratch: RefCell<crate::filters::FiltersScratch>,
    pub(crate) svg_raster_cache: RefCell<Vec<crate::svg::CachedSvgEntry>>,
}

#[cfg(feature = "tiny-skia")]
impl SkiaFrameState {
    fn new() -> Self {
        Self {
            backdrop_stack: RefCell::new(Vec::new()),
            overlay_backdrop_cache: RefCell::new(None),
            offscreen_capture_depth: Cell::new(0),
            flush_cache: RefCell::new(Vec::new()),
            static_backdrop_cache: RefCell::new(Vec::new()),
            text_shadow_cache: RefCell::new(Vec::new()),
            offscreen_renderer_pool: RefCell::new(Vec::new()),
            filters_scratch: RefCell::new(crate::filters::FiltersScratch::default()),
            svg_raster_cache: RefCell::new(Vec::new()),
        }
    }
}

/// Encapsulated per-backend frame state owned by [`crate::frame_context::FrameContext`].
pub(crate) struct BackendFrameState {
    #[cfg(feature = "wgpu")]
    pub(crate) wgpu: WgpuFrameState,
    #[cfg(feature = "tiny-skia")]
    pub(crate) skia: SkiaFrameState,
}

impl BackendFrameState {
    pub(crate) fn new() -> Self {
        Self {
            #[cfg(feature = "wgpu")]
            wgpu: WgpuFrameState::new(),
            #[cfg(feature = "tiny-skia")]
            skia: SkiaFrameState::new(),
        }
    }
}
