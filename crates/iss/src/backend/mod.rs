//! Single backend adapter module, sealed `CompositorBackend` boundary, and backend-specific
//! frame state (`wgpu` + `tiny-skia`).
//!
//! Architectural invariants enforced here:
//! - This module is the ONLY module in `crates/iss` permitted to perform `std::any::Any` /
//!   `TypeId` renderer or graphics paragraph downcasts.
//! - When neither `wgpu` nor `tiny-skia` is enabled, `execute_plan` falls back to
//!   `replay_minimal_core_fallback` so backend-less builds compile cleanly with zero warnings.
//! - `CompositorBackend` is sealed and has ZERO default method bodies; `replay_plan` matches
//!   every `PaintOp` variant exhaustively with zero wildcards.

#![deny(
    clippy::wildcard_enum_match_arm,
    unreachable_patterns,
    unused_variables,
    dead_code
)]

pub(crate) mod blur_math;
pub(crate) mod clip_mask;
#[cfg(feature = "tiny-skia")]
pub(crate) mod skia;
#[cfg(feature = "wgpu")]
pub(crate) mod wgpu;

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
use std::any::{Any, TypeId};
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
use std::cell::{Cell, RefCell};
use std::sync::Arc;

use iced::advanced::image as adv_image;
use iced::advanced::renderer;
use iced::border::Border;
use iced::widget::image as widget_image;
use iced::{Background, Color, Point, Rectangle, Shadow};
use iced_graphics::text::cosmic_text as ct;
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
use iss_core::values::{CompositorHint, FilterChain, ResolvedClipGeometry};
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
use iss_core::MixBlendMode;
use iss_core::ResolvedCorners;

use crate::decorators::corners_to_radius;
use crate::frame_context::FrameContext;
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
use crate::paint_plan::{LayerClipSpec, LayerRole};
use crate::paint_plan::{
    BackgroundPaintOp, BorderPaintOp, BoxShadowPaintOp, ChildSlot, PaintOp, PaintPlan, SvgPaintOp,
    TextPaintOp,
};

// ============================================================================
// 1. Encapsulated Per-Backend Frame State (owned by `FrameContext`)
// ============================================================================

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
    pub(crate) premul_rgba_cache: RefCell<Vec<(u64, std::sync::Arc<[u8]>)>>,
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
            premul_rgba_cache: RefCell::new(Vec::new()),
        }
    }
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
const MAX_OBJECT_FIT_CACHE_ENTRIES: usize = 64;

#[cfg(feature = "tiny-skia")]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct ObjectFitCacheKey {
    handle_hash: u64,
    out_w: u32,
    out_h: u32,
    scale_bits: u32,
    geom: [u32; 8],
    radii_bits: [u32; 4],
}

#[cfg(feature = "tiny-skia")]
pub(crate) struct CachedObjectFitEntry {
    key: ObjectFitCacheKey,
    handle: widget_image::Handle,
}

#[cfg(feature = "tiny-skia")]
pub(crate) struct SkiaFrameState {
    pub(crate) backdrop_stack: RefCell<Vec<crate::effects::compositor::BackdropFrame>>,
    pub(crate) overlay_backdrop_cache:
        RefCell<Option<crate::effects::compositor::OverlaySkiaBackdrop>>,
    pub(crate) offscreen_capture_depth: Cell<u32>,
    pub(crate) flush_cache: RefCell<Vec<crate::effects::compositor::CachedFlush>>,
    pub(crate) static_backdrop_cache: RefCell<Vec<crate::effects::compositor::CachedBackdropImage>>,
    pub(crate) opacity_handle_cache: RefCell<Vec<crate::effects::compositor::CachedBackdropImage>>,
    pub(crate) rounded_clip_cache: RefCell<Vec<crate::effects::compositor::CachedBackdropImage>>,
    pub(crate) premul_image_cache: RefCell<Vec<crate::effects::compositor::CachedPremulImage>>,
    pub(crate) aux_raster: RefCell<crate::effects::compositor::AuxRasterScratch>,
    pub(crate) fast_glyph_cache: RefCell<crate::effects::compositor::FastGlyphCache>,
    pub(crate) text_shadow_cache: RefCell<Vec<crate::effects::shadows::CachedTextShadowEntry>>,
    pub(crate) offscreen_renderer_pool: RefCell<Vec<iced_tiny_skia::Renderer>>,
    pub(crate) filters_scratch: RefCell<crate::filters::FiltersScratch>,
    pub(crate) svg_raster_cache: RefCell<Vec<crate::svg::CachedSvgEntry>>,
    pub(crate) svg_rgba_handle_cache: RefCell<Vec<(u64, widget_image::Handle)>>,
    pub(crate) warp_cache: RefCell<Vec<crate::transforms::CachedSkiaWarpEntry>>,
    pub(crate) object_fit_cache: RefCell<Vec<CachedObjectFitEntry>>,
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
            opacity_handle_cache: RefCell::new(Vec::new()),
            rounded_clip_cache: RefCell::new(Vec::new()),
            premul_image_cache: RefCell::new(Vec::new()),
            aux_raster: RefCell::new(crate::effects::compositor::AuxRasterScratch::default()),
            fast_glyph_cache: RefCell::new(crate::effects::compositor::FastGlyphCache::new()),
            text_shadow_cache: RefCell::new(Vec::new()),
            offscreen_renderer_pool: RefCell::new(Vec::new()),
            filters_scratch: RefCell::new(crate::filters::FiltersScratch::default()),
            svg_raster_cache: RefCell::new(Vec::new()),
            svg_rgba_handle_cache: RefCell::new(Vec::new()),
            warp_cache: RefCell::new(Vec::new()),
            object_fit_cache: RefCell::new(Vec::new()),
        }
    }
}

/// Encapsulated per-backend frame state owned by [`crate::frame_context::FrameContext`].
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
pub(crate) struct BackendFrameState {
    #[cfg(feature = "wgpu")]
    pub(crate) wgpu: WgpuFrameState,
    #[cfg(feature = "tiny-skia")]
    pub(crate) skia: SkiaFrameState,
}

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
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

// ============================================================================
// 2. Sealed `CompositorBackend` Trait & Exhaustive DisplayList Player
// ============================================================================

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
pub(crate) mod sealed {
    pub trait Sealed {}
}

/// Concrete `wgpu` renderer target passed into [`wgpu::WgpuBackend`], supporting both standalone
/// `iced_wgpu::Renderer` and dual-backend `iced::Renderer::Primary(wgpu)` with zero `Any` leaks.
#[cfg(feature = "wgpu")]
pub(crate) enum WgpuTarget<'a> {
    Direct(&'a mut iced_wgpu::Renderer),
    #[cfg(feature = "tiny-skia")]
    Fallback(&'a mut iced::Renderer),
}

#[cfg(feature = "wgpu")]
impl WgpuTarget<'_> {
    #[inline]
    pub(crate) fn as_wgpu_mut(&mut self) -> &mut iced_wgpu::Renderer {
        match self {
            Self::Direct(r) => r,
            #[cfg(feature = "tiny-skia")]
            Self::Fallback(r) => match r {
                iced::Renderer::Primary(w) => w,
                iced::Renderer::Secondary(_) => {
                    unreachable!("WgpuTarget::Fallback only wraps iced::Renderer::Primary")
                }
            },
        }
    }

    #[inline]
    pub(crate) fn invoke_slot(&mut self, slot: ChildSlot, drawer: &mut dyn SubtreeDrawer) {
        match self {
            Self::Direct(r) => drawer.draw_into_wgpu(slot, r),
            #[cfg(feature = "tiny-skia")]
            Self::Fallback(r) => drawer.draw_into_fallback(slot, r),
        }
    }
}

/// Concrete `tiny-skia` renderer target passed into [`skia::SkiaBackend`], supporting both
/// standalone `iced_tiny_skia::Renderer` (including `wasm32`) and `iced::Renderer::Secondary`.
#[cfg(feature = "tiny-skia")]
pub(crate) enum SkiaTarget<'a> {
    Direct(&'a mut iced_tiny_skia::Renderer),
    #[cfg(feature = "wgpu")]
    Fallback(&'a mut iced::Renderer),
}

#[cfg(feature = "tiny-skia")]
impl SkiaTarget<'_> {
    #[inline]
    pub(crate) fn as_skia_mut(&mut self) -> &mut iced_tiny_skia::Renderer {
        match self {
            Self::Direct(r) => r,
            #[cfg(feature = "wgpu")]
            Self::Fallback(r) => match r {
                iced::Renderer::Secondary(s) => s,
                iced::Renderer::Primary(_) => {
                    unreachable!("SkiaTarget::Fallback only wraps iced::Renderer::Secondary")
                }
            },
        }
    }

    #[inline]
    pub(crate) fn invoke_slot(&mut self, slot: ChildSlot, drawer: &mut dyn SubtreeDrawer) {
        match self {
            Self::Direct(r) => drawer.draw_into_skia(slot, r),
            #[cfg(feature = "wgpu")]
            Self::Fallback(r) => drawer.draw_into_fallback(slot, r),
        }
    }
}

/// Callback adapter invoking child/custom slot closures onto the active backend renderer without
/// exposing `Any` downcasts anywhere outside `backend/mod.rs`.
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
pub(crate) trait SubtreeDrawer {
    #[cfg(feature = "wgpu")]
    fn draw_into_wgpu(&mut self, slot: ChildSlot, target: &mut iced_wgpu::Renderer);
    #[cfg(feature = "tiny-skia")]
    fn draw_into_skia(&mut self, slot: ChildSlot, target: &mut iced_tiny_skia::Renderer);
    #[cfg(all(feature = "wgpu", feature = "tiny-skia"))]
    fn draw_into_fallback(&mut self, slot: ChildSlot, target: &mut iced::Renderer);
}

/// Sealed dual-backend execution contract with ZERO default method bodies.
///
/// Adding any new `PaintOp` variant or method triggers a hard compile error in BOTH
/// `WgpuBackend` and `SkiaBackend`.
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
pub(crate) trait CompositorBackend: sealed::Sealed {
    fn push_clip(&mut self, bounds: Rectangle, shape: &ResolvedClipGeometry, ctx: &FrameContext);
    fn pop_clip(&mut self, ctx: &FrameContext);

    #[allow(clippy::too_many_arguments)]
    fn push_layer(
        &mut self,
        border_box: Rectangle,
        ink_bounds: Rectangle,
        opacity: f32,
        blend: MixBlendMode,
        filters: &FilterChain,
        clip_path: Option<&LayerClipSpec>,
        isolate: bool,
        hint: CompositorHint,
        cache_key: Option<u64>,
        role: LayerRole,
        ctx: &FrameContext,
    );
    fn pop_layer(&mut self, ctx: &FrameContext);

    #[allow(clippy::too_many_arguments)]
    fn draw_backdrop(
        &mut self,
        bounds: Rectangle,
        eff_radius: ResolvedCorners,
        filters: &FilterChain,
        opacity: f32,
        flush_before_read: bool,
        parent_rounded_clip: Option<(Rectangle, ResolvedCorners)>,
        ctx: &FrameContext,
    );

    fn draw_background(
        &mut self,
        op: &BackgroundPaintOp,
        drawer: &mut dyn SubtreeDrawer,
        ctx: &FrameContext,
    );
    fn draw_box_shadow(
        &mut self,
        op: &BoxShadowPaintOp,
        drawer: &mut dyn SubtreeDrawer,
        ctx: &FrameContext,
    );
    fn draw_border(
        &mut self,
        op: &BorderPaintOp,
        drawer: &mut dyn SubtreeDrawer,
        ctx: &FrameContext,
    );
    fn draw_text(&mut self, op: &TextPaintOp, ctx: &FrameContext);
    fn draw_svg(&mut self, op: &SvgPaintOp, ctx: &FrameContext);
    fn draw_child(&mut self, slot: ChildSlot, drawer: &mut dyn SubtreeDrawer, ctx: &FrameContext);
}

/// Exhaustive DisplayList replay shared identically by `WgpuBackend` and `SkiaBackend`.
/// Zero wildcard arms allowed (`#![deny(clippy::wildcard_enum_match_arm)]`).
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
pub(crate) fn replay_plan<B: CompositorBackend>(
    backend: &mut B,
    plan: &PaintPlan,
    drawer: &mut dyn SubtreeDrawer,
    ctx: &FrameContext,
) {
    for op in &plan.ops {
        match op {
            PaintOp::PushClip { bounds, shape } => backend.push_clip(*bounds, shape, ctx),
            PaintOp::PopClip => backend.pop_clip(ctx),
            PaintOp::PushLayer {
                border_box,
                ink_bounds,
                opacity,
                blend,
                filters,
                clip_path,
                isolate,
                hint,
                cache_key,
                role,
            } => backend.push_layer(
                *border_box,
                *ink_bounds,
                *opacity,
                *blend,
                filters,
                clip_path.as_ref(),
                *isolate,
                *hint,
                *cache_key,
                *role,
                ctx,
            ),
            PaintOp::PopLayer => backend.pop_layer(ctx),
            PaintOp::DrawBackdrop {
                bounds,
                eff_radius,
                filters,
                opacity,
                flush_before_read,
                parent_rounded_clip,
            } => backend.draw_backdrop(
                *bounds,
                *eff_radius,
                filters,
                *opacity,
                *flush_before_read,
                *parent_rounded_clip,
                ctx,
            ),
            PaintOp::DrawBackground(bg) => backend.draw_background(bg, drawer, ctx),
            PaintOp::DrawBoxShadow(sh) => backend.draw_box_shadow(sh, drawer, ctx),
            PaintOp::DrawBorder(b) => backend.draw_border(b, drawer, ctx),
            PaintOp::DrawText(t) => backend.draw_text(t, ctx),
            PaintOp::DrawSvg(s) => backend.draw_svg(s, ctx),
            PaintOp::DrawChild(slot) => backend.draw_child(*slot, drawer, ctx),
        }
    }
}

// ============================================================================
// 3. Shared Core Primitive Helpers (used identically by WgpuBackend & SkiaBackend)
// ============================================================================

pub(crate) fn paint_outer_ring_quad<R: iced::advanced::Renderer>(
    renderer: &mut R,
    bounds: Rectangle,
    width: f32,
    color: Color,
    outer_radius: ResolvedCorners,
    opaque_solid_fill: bool,
    uniform_solid_border: Option<(f32, Color)>,
) {
    let expanded = bounds.expand(width);
    if opaque_solid_fill {
        renderer.fill_quad(
            renderer::Quad {
                bounds: expanded,
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: corners_to_radius(outer_radius),
                },
                shadow: Shadow::default(),
                snap: false,
            },
            Background::Color(color),
        );
    } else {
        let stroke_w = match uniform_solid_border.filter(|&(bw, bc)| bw >= 0.75 && bc.a >= 0.999) {
            Some((bw, _)) => width + (bw * 0.5).min(0.75),
            None => width,
        };
        renderer.fill_quad(
            renderer::Quad {
                bounds: expanded,
                border: Border {
                    color,
                    width: stroke_w,
                    radius: corners_to_radius(outer_radius),
                },
                shadow: Shadow::default(),
                snap: false,
            },
            Background::Color(Color::TRANSPARENT),
        );
    }
}

pub(crate) fn paint_divider_quad<R: iced::advanced::Renderer>(
    renderer: &mut R,
    from: Point,
    to: Point,
    width: f32,
    color: Color,
    style: iss_core::BorderStyle,
) {
    if width <= 0.0 || color.a <= 0.0 {
        return;
    }
    let min_x = from.x.min(to.x);
    let min_y = from.y.min(to.y);
    let dx = (to.x - from.x).abs();
    let dy = (to.y - from.y).abs();
    let horizontal = dx >= dy;
    let bounds = if horizontal {
        Rectangle {
            x: min_x,
            y: min_y,
            width: dx,
            height: width,
        }
    } else {
        Rectangle {
            x: min_x,
            y: min_y,
            width,
            height: dy,
        }
    };
    crate::borders::draw_divider_rect(
        renderer,
        bounds,
        width,
        horizontal,
        Some(color),
        color,
        1.0,
        style,
    );
}

// ============================================================================
// 4. THE SINGLE `Any` / `TypeId` Downcast Adapter Boundary in `crates/iss`
// ============================================================================

/// The single resolved backend handle in `crates/iss`.
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
pub(crate) enum BackendHandle<'a> {
    #[cfg(feature = "wgpu")]
    Wgpu(WgpuTarget<'a>),
    #[cfg(feature = "tiny-skia")]
    Skia(SkiaTarget<'a>),
}

/// Returns `true` when `R` is a concrete Iced renderer (`wgpu`, `tiny-skia`, or dual fallback)
/// that supports `fill_raw` through [`draw_raw_text`].
#[inline]
pub(crate) fn renderer_supports_raw_text<R: 'static>() -> bool {
    #[cfg(feature = "wgpu")]
    if TypeId::of::<R>() == TypeId::of::<iced_wgpu::Renderer>() {
        return true;
    }
    #[cfg(feature = "tiny-skia")]
    if TypeId::of::<R>() == TypeId::of::<iced_tiny_skia::Renderer>() {
        return true;
    }
    #[cfg(all(feature = "wgpu", feature = "tiny-skia"))]
    if TypeId::of::<R>() == TypeId::of::<iced::Renderer>() {
        return true;
    }
    false
}

/// THE SINGLE renderer `Any` downcast boundary in `crates/iss`.
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
#[inline]
pub(crate) fn resolve_backend<R: 'static>(renderer: &mut R) -> Option<BackendHandle<'_>> {
    #[cfg(feature = "wgpu")]
    if TypeId::of::<R>() == TypeId::of::<iced_wgpu::Renderer>() {
        return (renderer as &mut dyn Any)
            .downcast_mut::<iced_wgpu::Renderer>()
            .map(|r| BackendHandle::Wgpu(WgpuTarget::Direct(r)));
    }
    #[cfg(feature = "tiny-skia")]
    if TypeId::of::<R>() == TypeId::of::<iced_tiny_skia::Renderer>() {
        return (renderer as &mut dyn Any)
            .downcast_mut::<iced_tiny_skia::Renderer>()
            .map(|r| BackendHandle::Skia(SkiaTarget::Direct(r)));
    }
    #[cfg(all(feature = "wgpu", feature = "tiny-skia"))]
    if TypeId::of::<R>() == TypeId::of::<iced::Renderer>() {
        let fb = (renderer as &mut dyn Any).downcast_mut::<iced::Renderer>()?;
        return match fb {
            iced::Renderer::Primary(_) => Some(BackendHandle::Wgpu(WgpuTarget::Fallback(fb))),
            iced::Renderer::Secondary(_) => Some(BackendHandle::Skia(SkiaTarget::Fallback(fb))),
        };
    }
    #[cfg(all(feature = "wgpu", not(feature = "tiny-skia")))]
    if TypeId::of::<R>() == TypeId::of::<iced::Renderer>()
        && TypeId::of::<iced::Renderer>() != TypeId::of::<iced_wgpu::Renderer>()
    {
        warn_feature_mismatch_once("wgpu");
    }
    #[cfg(all(feature = "tiny-skia", not(feature = "wgpu")))]
    if TypeId::of::<R>() == TypeId::of::<iced::Renderer>()
        && TypeId::of::<iced::Renderer>() != TypeId::of::<iced_tiny_skia::Renderer>()
    {
        warn_feature_mismatch_once("tiny-skia");
    }
    None
}

#[cfg(any(
    all(feature = "wgpu", not(feature = "tiny-skia")),
    all(feature = "tiny-skia", not(feature = "wgpu"))
))]
fn warn_feature_mismatch_once(enabled_only: &str) {
    static WARNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        let msg = format!(
            "iss backend feature mismatch: `iced` has both `wgpu` and `tiny-skia` enabled (so \
             `iced::Renderer` is the fallback enum), while `iss` was compiled with `{enabled_only}` \
             only (`default-features = false`). Keep `iss` default features enabled, or configure \
             `iced` with `features = [\"{enabled_only}\"]` so both crates agree on the renderer type."
        );
        eprintln!("[iss] WARNING: {msg}");
        debug_assert!(false, "{msg}");
    }
}

/// Returns `true` when `renderer` resolves to the active `wgpu` backend.
#[cfg(feature = "wgpu")]
#[inline]
pub(crate) fn is_wgpu_renderer<R: 'static>(renderer: &mut R) -> bool {
    matches!(resolve_backend(renderer), Some(BackendHandle::Wgpu(_)))
}

/// Returns `true` when `renderer` resolves to the active `tiny-skia` backend.
#[cfg(feature = "tiny-skia")]
#[inline]
pub(crate) fn is_skia_renderer<R: 'static>(renderer: &mut R) -> bool {
    matches!(resolve_backend(renderer), Some(BackendHandle::Skia(_)))
}

/// Downcasts a generic Iced `&mut R` to `&mut iced_wgpu::Renderer` via [`resolve_backend`].
#[cfg(feature = "wgpu")]
#[inline]
pub(crate) fn downcast_wgpu_mut<R: 'static>(renderer: &mut R) -> Option<&mut iced_wgpu::Renderer> {
    match resolve_backend(renderer) {
        Some(BackendHandle::Wgpu(target)) => Some(match target {
            WgpuTarget::Direct(r) => r,
            #[cfg(feature = "tiny-skia")]
            WgpuTarget::Fallback(r) => match r {
                iced::Renderer::Primary(w) => w,
                iced::Renderer::Secondary(_) => unreachable!(),
            },
        }),
        #[cfg(feature = "tiny-skia")]
        Some(BackendHandle::Skia(_)) => None,
        None => None,
    }
}

/// Downcasts a generic Iced `&mut R` to `&mut iced_tiny_skia::Renderer` via [`resolve_backend`].
#[cfg(feature = "tiny-skia")]
#[inline]
pub(crate) fn downcast_skia_mut<R: 'static>(
    renderer: &mut R,
) -> Option<&mut iced_tiny_skia::Renderer> {
    match resolve_backend(renderer) {
        Some(BackendHandle::Skia(target)) => Some(match target {
            SkiaTarget::Direct(r) => r,
            #[cfg(feature = "wgpu")]
            SkiaTarget::Fallback(r) => match r {
                iced::Renderer::Secondary(s) => s,
                iced::Renderer::Primary(_) => unreachable!(),
            },
        }),
        #[cfg(feature = "wgpu")]
        Some(BackendHandle::Wgpu(_)) => None,
        None => None,
    }
}

/// Downcasts a generic Iced paragraph `&P` to `&iced_graphics::text::Paragraph`.
#[cfg(feature = "tiny-skia")]
#[inline]
pub(crate) fn downcast_graphics_paragraph<P: 'static>(
    para: &P,
) -> Option<&iced_graphics::text::Paragraph> {
    (para as &dyn Any).downcast_ref::<iced_graphics::text::Paragraph>()
}

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
struct GenericSubtreeDrawer<'a, R, F> {
    draw_fn: &'a mut F,
    _marker: core::marker::PhantomData<fn(&mut R)>,
}

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
impl<R, F> SubtreeDrawer for GenericSubtreeDrawer<'_, R, F>
where
    R: 'static,
    F: FnMut(ChildSlot, &mut R),
{
    #[cfg(feature = "wgpu")]
    fn draw_into_wgpu(&mut self, slot: ChildSlot, target: &mut iced_wgpu::Renderer) {
        if let Some(r) = (target as &mut dyn Any).downcast_mut::<R>() {
            (self.draw_fn)(slot, r);
        }
    }

    #[cfg(feature = "tiny-skia")]
    fn draw_into_skia(&mut self, slot: ChildSlot, target: &mut iced_tiny_skia::Renderer) {
        if let Some(r) = (target as &mut dyn Any).downcast_mut::<R>() {
            (self.draw_fn)(slot, r);
        }
    }

    #[cfg(all(feature = "wgpu", feature = "tiny-skia"))]
    fn draw_into_fallback(&mut self, slot: ChildSlot, target: &mut iced::Renderer) {
        if let Some(r) = (target as &mut dyn Any).downcast_mut::<R>() {
            (self.draw_fn)(slot, r);
        }
    }
}

/// Executes a recorded [`PaintPlan`] through the single sealed [`CompositorBackend`] boundary.
pub(crate) fn execute_plan<R, F>(
    renderer: &mut R,
    plan: &PaintPlan,
    ctx: &FrameContext,
    mut draw_slot: F,
) where
    R: iced::advanced::Renderer
        + adv_image::Renderer<Handle = widget_image::Handle>
        + 'static,
    F: FnMut(ChildSlot, &mut R),
{
    #[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
    {
        let mut drawer = GenericSubtreeDrawer {
            draw_fn: &mut draw_slot,
            _marker: core::marker::PhantomData,
        };
        match resolve_backend(renderer) {
            #[cfg(feature = "wgpu")]
            Some(BackendHandle::Wgpu(target)) => {
                let mut backend = wgpu::WgpuBackend::new(target);
                replay_plan(&mut backend, plan, &mut drawer, ctx);
            }
            #[cfg(feature = "tiny-skia")]
            Some(BackendHandle::Skia(target)) => {
                let mut backend = skia::SkiaBackend::new(target);
                replay_plan(&mut backend, plan, &mut drawer, ctx);
            }
            None => {
                replay_minimal_core_fallback(renderer, plan, &mut draw_slot);
            }
        }
    }
    #[cfg(not(any(feature = "wgpu", feature = "tiny-skia")))]
    {
        let _ = ctx;
        replay_minimal_core_fallback(renderer, plan, &mut draw_slot);
    }
}

/// Dispatches a shaped `cosmic_text::Buffer` through a pooled [`PaintPlan`] onto the active
/// [`CompositorBackend`] (`WgpuBackend` / `SkiaBackend`, L1 pinned inside `ctx`), returning
/// `false` only for unknown mock renderers that do not support `fill_raw`.
pub(crate) fn draw_raw_text<R: 'static>(
    renderer: &mut R,
    buffer: &Arc<ct::Buffer>,
    position: Point,
    color: Color,
    clip_bounds: Rectangle,
    ctx: &FrameContext,
) -> bool {
    let mut builder = crate::paint_plan::PaintPlanBuilder::from_plan(ctx.take_paint_plan());
    builder.draw_text(TextPaintOp::RawBuffer {
        buffer: Arc::clone(buffer),
        position,
        color,
        clip_bounds,
    });
    let plan = builder.finish();
    #[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
    let drew = {
        struct NoopDrawer;
        impl SubtreeDrawer for NoopDrawer {
            #[cfg(feature = "wgpu")]
            fn draw_into_wgpu(&mut self, _slot: ChildSlot, _target: &mut iced_wgpu::Renderer) {}
            #[cfg(feature = "tiny-skia")]
            fn draw_into_skia(&mut self, _slot: ChildSlot, _target: &mut iced_tiny_skia::Renderer) {
            }
            #[cfg(all(feature = "wgpu", feature = "tiny-skia"))]
            fn draw_into_fallback(&mut self, _slot: ChildSlot, _target: &mut iced::Renderer) {}
        }
        let mut drawer = NoopDrawer;
        match resolve_backend(renderer) {
            #[cfg(feature = "wgpu")]
            Some(BackendHandle::Wgpu(target)) => {
                let mut backend = wgpu::WgpuBackend::new(target);
                replay_plan(&mut backend, &plan, &mut drawer, ctx);
                true
            }
            #[cfg(feature = "tiny-skia")]
            Some(BackendHandle::Skia(target)) => {
                let mut backend = skia::SkiaBackend::new(target);
                replay_plan(&mut backend, &plan, &mut drawer, ctx);
                true
            }
            None => false,
        }
    };
    #[cfg(not(any(feature = "wgpu", feature = "tiny-skia")))]
    let drew = {
        let _ = renderer;
        ctx.pin_text_buffer(buffer);
        false
    };
    ctx.recycle_paint_plan(plan);
    drew
}

/// Dispatches a rasterized image handle through a pooled [`PaintPlan`] onto the active
/// [`CompositorBackend`] (`WgpuBackend` / `SkiaBackend`), returning `false` only for unknown
/// mock renderers that do not support raster images.
pub(crate) fn draw_raster_image<R: 'static>(
    renderer: &mut R,
    handle: widget_image::Handle,
    bounds: Rectangle,
    clip_bounds: Rectangle,
    opacity: f32,
    linear_filter: bool,
    ctx: &FrameContext,
) -> bool {
    let mut builder = crate::paint_plan::PaintPlanBuilder::from_plan(ctx.take_paint_plan());
    builder.draw_svg(SvgPaintOp::RasterImage {
        handle,
        bounds,
        clip_bounds,
        opacity,
        linear_filter,
    });
    let plan = builder.finish();
    #[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
    let drew = {
        struct NoopDrawer;
        impl SubtreeDrawer for NoopDrawer {
            #[cfg(feature = "wgpu")]
            fn draw_into_wgpu(&mut self, _slot: ChildSlot, _target: &mut iced_wgpu::Renderer) {}
            #[cfg(feature = "tiny-skia")]
            fn draw_into_skia(&mut self, _slot: ChildSlot, _target: &mut iced_tiny_skia::Renderer) {
            }
            #[cfg(all(feature = "wgpu", feature = "tiny-skia"))]
            fn draw_into_fallback(&mut self, _slot: ChildSlot, _target: &mut iced::Renderer) {}
        }
        let mut drawer = NoopDrawer;
        match resolve_backend(renderer) {
            #[cfg(feature = "wgpu")]
            Some(BackendHandle::Wgpu(target)) => {
                let mut backend = wgpu::WgpuBackend::new(target);
                replay_plan(&mut backend, &plan, &mut drawer, ctx);
                true
            }
            #[cfg(feature = "tiny-skia")]
            Some(BackendHandle::Skia(target)) => {
                let mut backend = skia::SkiaBackend::new(target);
                replay_plan(&mut backend, &plan, &mut drawer, ctx);
                true
            }
            None => false,
        }
    };
    #[cfg(not(any(feature = "wgpu", feature = "tiny-skia")))]
    let drew = {
        let _ = renderer;
        false
    };
    ctx.recycle_paint_plan(plan);
    drew
}

/// Draws an `object-fit` raster image inside `clip`, preserving exact subpixel positioning and
/// analytical rounded-rect clipping against `(bounds, eff_r)` identically on both `wgpu` and
/// `tiny-skia` (`iced_tiny_skia` silently ignores `Image::border_radius`, and `iced_wgpu` applies
/// `Image::border_radius` to `draw_rect` rather than the element's content `bounds`).
pub(crate) fn draw_object_fit_image<R>(
    renderer: &mut R,
    img: adv_image::Image,
    draw_rect: Rectangle,
    clip: Rectangle,
    bounds: Rectangle,
    eff_r: iss_core::ResolvedCorners,
) where
    R: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    let has_round_clip = !eff_r.is_zero();

    #[cfg(feature = "tiny-skia")]
    if downcast_skia_mut(renderer).is_some() {
        match &img.handle {
            widget_image::Handle::Rgba {
                id: _,
                width: src_w,
                height: src_h,
                pixels,
            } if *src_w > 0
                && *src_h > 0
                && pixels.len() >= (*src_w as usize) * (*src_h as usize) * 4
                && (has_round_clip
                    || (draw_rect.width - *src_w as f32).abs() > 0.5
                    || (draw_rect.height - *src_h as f32).abs() > 0.5) =>
            {
                use std::hash::{Hash as _, Hasher as _};
                let s = crate::effects::current_render_scale().clamp(1.0, 3.0);
                let out_w = (clip.width * s).round().clamp(1.0, 4096.0) as u32;
                let out_h = (clip.height * s).round().clamp(1.0, 4096.0) as u32;
                let mut dh = std::collections::hash_map::DefaultHasher::new();
                img.handle.id().hash(&mut dh);
                let cache_key = ObjectFitCacheKey {
                    handle_hash: dh.finish(),
                    out_w,
                    out_h,
                    scale_bits: s.to_bits(),
                    geom: [
                        crate::effects::f32_q(clip.x - draw_rect.x),
                        crate::effects::f32_q(clip.y - draw_rect.y),
                        crate::effects::f32_q(draw_rect.width),
                        crate::effects::f32_q(draw_rect.height),
                        crate::effects::f32_q(clip.x - bounds.x),
                        crate::effects::f32_q(clip.y - bounds.y),
                        crate::effects::f32_q(bounds.width),
                        crate::effects::f32_q(bounds.height),
                    ],
                    radii_bits: eff_r.to_array().map(f32::to_bits),
                };
                let cached_handle = FrameContext::with(|ctx| {
                    let mut cache = ctx.backend.skia.object_fit_cache.borrow_mut();
                    let pos = cache.iter().position(|e| e.key == cache_key)?;
                    let last = cache.len() - 1;
                    if pos != last {
                        cache[pos..].rotate_left(1);
                    }
                    Some(cache[last].handle.clone())
                });
                let resampled = if let Some(hit) = cached_handle {
                    hit
                } else {
                    let sw = *src_w as f32;
                    let sh = *src_h as f32;
                    let inv_dw = sw / draw_rect.width.max(1e-4);
                    let inv_dh = sh / draw_rect.height.max(1e-4);
                    let inv_s = 1.0 / s;
                    let mut out = vec![0u8; (out_w as usize) * (out_h as usize) * 4];
                    for py in 0..out_h {
                        let ly = clip.y + (py as f32 + 0.5) * inv_s;
                        let v = (ly - draw_rect.y) * inv_dh - 0.5;
                        if v < -0.5 || v >= sh - 0.5 {
                            continue;
                        }
                        let y0 = (v.floor() as i32).clamp(0, *src_h as i32 - 1) as u32;
                        let y1 = (y0 + 1).min(*src_h - 1);
                        let fy = (v - v.floor()).clamp(0.0, 1.0);
                        let row = (py as usize) * (out_w as usize) * 4;
                        for px in 0..out_w {
                            let lx = clip.x + (px as f32 + 0.5) * inv_s;
                            let u = (lx - draw_rect.x) * inv_dw - 0.5;
                            if u < -0.5 || u >= sw - 0.5 {
                                continue;
                            }
                            let cov = if has_round_clip {
                                let d = crate::effects::rounded_rect_sdf(
                                    lx - bounds.x,
                                    ly - bounds.y,
                                    bounds.width,
                                    bounds.height,
                                    eff_r,
                                );
                                (0.5 - d * s).clamp(0.0, 1.0)
                            } else {
                                1.0
                            };
                            if cov <= 0.0 {
                                continue;
                            }
                            let x0 = (u.floor() as i32).clamp(0, *src_w as i32 - 1) as u32;
                            let x1 = (x0 + 1).min(*src_w - 1);
                            let fx = (u - u.floor()).clamp(0.0, 1.0);
                            let i00 = ((y0 * *src_w + x0) * 4) as usize;
                            let i10 = ((y0 * *src_w + x1) * 4) as usize;
                            let i01 = ((y1 * *src_w + x0) * 4) as usize;
                            let i11 = ((y1 * *src_w + x1) * 4) as usize;
                            let w00 = (1.0 - fx) * (1.0 - fy);
                            let w10 = fx * (1.0 - fy);
                            let w01 = (1.0 - fx) * fy;
                            let w11 = fx * fy;
                            let a00 = f32::from(pixels[i00 + 3]);
                            let a10 = f32::from(pixels[i10 + 3]);
                            let a01 = f32::from(pixels[i01 + 3]);
                            let a11 = f32::from(pixels[i11 + 3]);
                            let a_interp = a00 * w00 + a10 * w10 + a01 * w01 + a11 * w11;
                            let out_a = (a_interp * cov).round().clamp(0.0, 255.0) as u8;
                            if out_a == 0 || a_interp <= 1e-4 {
                                continue;
                            }
                            let inv_a = 1.0 / a_interp;
                            let dst = row + (px as usize) * 4;
                            for ch in 0..3 {
                                let pm_val = (f32::from(pixels[i00 + ch]) * a00) * w00
                                    + (f32::from(pixels[i10 + ch]) * a10) * w10
                                    + (f32::from(pixels[i01 + ch]) * a01) * w01
                                    + (f32::from(pixels[i11 + ch]) * a11) * w11;
                                out[dst + ch] = (pm_val * inv_a).round().clamp(0.0, 255.0) as u8;
                            }
                            out[dst + 3] = out_a;
                        }
                    }
                    let h = widget_image::Handle::from_rgba(out_w, out_h, out);
                    FrameContext::with(|ctx| {
                        let mut cache = ctx.backend.skia.object_fit_cache.borrow_mut();
                        if cache.len() >= MAX_OBJECT_FIT_CACHE_ENTRIES {
                            cache.remove(0);
                        }
                        cache.push(CachedObjectFitEntry {
                            key: cache_key,
                            handle: h.clone(),
                        });
                    });
                    h
                };
                let exact_img = adv_image::Image::new(resampled)
                    .opacity(img.opacity)
                    .filter_method(if s > 1.05 {
                        adv_image::FilterMethod::Linear
                    } else {
                        adv_image::FilterMethod::Nearest
                    });
                renderer.with_layer(clip, |r| {
                    r.draw_image(exact_img, clip, clip);
                });
                return;
            }
            widget_image::Handle::Rgba { .. }
            | widget_image::Handle::Path(_, _)
            | widget_image::Handle::Bytes(_, _) => {
                if has_round_clip
                    && crate::effects::draw_subtree_rounded_clip(
                        renderer,
                        bounds,
                        eff_r,
                        clip,
                        false,
                        |r2, vp| {
                            let mut unrounded = img.clone();
                            unrounded.border_radius = iced::border::Radius::default();
                            r2.with_layer(*vp, |r3| {
                                r3.draw_image(unrounded, draw_rect, *vp);
                            });
                        },
                    )
                {
                    return;
                }
            }
        }
    }

    #[cfg(feature = "wgpu")]
    if is_wgpu_renderer(renderer)
        && img.rotation == iced::Radians(0.0)
        && let widget_image::Handle::Rgba {
            id: _,
            width: src_w,
            height: src_h,
            pixels,
        } = &img.handle
        && *src_w > 0
        && *src_h > 0
        && pixels.len() >= (*src_w as usize) * (*src_h as usize) * 4
    {
        let Some(vis) = draw_rect.intersection(&clip) else {
            return;
        };
        if vis.width <= 0.0 || vis.height <= 0.0 {
            return;
        }
        use std::hash::{Hash as _, Hasher as _};
        let mut dh = std::collections::hash_map::DefaultHasher::new();
        img.handle.id().hash(&mut dh);
        let handle_hash = dh.finish();

        let premul_arc = FrameContext::with(|ctx| {
            let mut cache = ctx.backend.wgpu.premul_rgba_cache.borrow_mut();
            if let Some(pos) = cache.iter().position(|(k, _)| *k == handle_hash) {
                let last = cache.len() - 1;
                if pos != last {
                    cache[pos..].rotate_left(1);
                }
                return cache[last].1.clone();
            }
            let byte_len = (*src_w as usize) * (*src_h as usize) * 4;
            let src_bytes = &pixels[..byte_len];
            let mut pm = Vec::with_capacity(byte_len);
            for px in src_bytes.chunks_exact(4) {
                let a = px[3];
                if a == 255 {
                    pm.extend_from_slice(px);
                } else if a == 0 {
                    pm.extend_from_slice(&[0, 0, 0, 0]);
                } else {
                    let af = f32::from(a) / 255.0;
                    let conv = |c: u8| -> u8 {
                        let s = f32::from(c) / 255.0;
                        let lin = if s <= 0.04045 {
                            s / 12.92
                        } else {
                            ((s + 0.055) / 1.055).powf(2.4)
                        };
                        let pm_lin = (lin * af).clamp(0.0, 1.0);
                        let pm_srgb = if pm_lin <= 0.003_130_8 {
                            pm_lin * 12.92
                        } else {
                            1.055 * pm_lin.powf(1.0 / 2.4) - 0.055
                        };
                        (pm_srgb * 255.0).round().clamp(0.0, 255.0) as u8
                    };
                    pm.extend_from_slice(&[conv(px[0]), conv(px[1]), conv(px[2]), a]);
                }
            }
            let arc: std::sync::Arc<[u8]> = pm.into();
            if cache.len() >= MAX_OBJECT_FIT_CACHE_ENTRIES {
                cache.remove(0);
            }
            cache.push((handle_hash, arc.clone()));
            arc
        });

        let dw = draw_rect.width.max(1e-4);
        let dh_f = draw_rect.height.max(1e-4);
        let u0 = ((vis.x - draw_rect.x) / dw).clamp(0.0, 1.0);
        let v0 = ((vis.y - draw_rect.y) / dh_f).clamp(0.0, 1.0);
        let u1 = ((vis.x + vis.width - draw_rect.x) / dw).clamp(0.0, 1.0);
        let v1 = ((vis.y + vis.height - draw_rect.y) / dh_f).clamp(0.0, 1.0);
        let nearest = matches!(img.filter_method, adv_image::FilterMethod::Nearest);
        let pin = handle_hash ^ 0x4F42_4A46_4954_504D;
        let prim = crate::gpu::IssGpuPrimitive::blit_rgba(
            crate::gpu::GpuPixelSource::cpu_rgba(premul_arc),
            *src_w,
            *src_h,
            eff_r,
            img.opacity,
            true,
            nearest,
        )
        .with_uv_crop(Some([u0, v0, u1, v1]))
        .with_sdf_box_rect(has_round_clip.then_some([
            bounds.x - vis.x,
            bounds.y - vis.y,
            bounds.width,
            bounds.height,
        ]))
        .with_pin_key(Some(pin));
        renderer.with_layer(clip, |r| {
            let _ = crate::gpu::draw_gpu_primitive(r, vis, prim);
        });
        return;
    }

    #[cfg(feature = "wgpu")]
    if has_round_clip
        && is_wgpu_renderer(renderer)
        && ((draw_rect.x - bounds.x).abs() > 0.5
            || (draw_rect.y - bounds.y).abs() > 0.5
            || (draw_rect.width - bounds.width).abs() > 0.5
            || (draw_rect.height - bounds.height).abs() > 0.5)
        && crate::effects::draw_subtree_rounded_clip(
            renderer,
            bounds,
            eff_r,
            clip,
            false,
            |r2, vp| {
                let mut unrounded = img.clone();
                unrounded.border_radius = iced::border::Radius::default();
                r2.with_layer(*vp, |r3| {
                    r3.draw_image(unrounded, draw_rect, *vp);
                });
            },
        )
    {
        return;
    }

    renderer.with_layer(clip, |r| {
        r.draw_image(img, draw_rect, clip);
    });
}

/// Minimal fallback player for unknown custom/mock `iced::advanced::Renderer` implementations
/// (e.g. unit-test mock renderers that are neither `iced_wgpu` nor `iced_tiny_skia`).
fn replay_minimal_core_fallback<R, F>(
    renderer: &mut R,
    plan: &PaintPlan,
    draw_slot: &mut F,
) where
    R: iced::advanced::Renderer + adv_image::Renderer<Handle = widget_image::Handle>,
    F: FnMut(ChildSlot, &mut R),
{
    for op in &plan.ops {
        match op {
            PaintOp::PushClip { bounds, shape } => {
                let _ = shape;
                renderer.start_layer(*bounds);
            }
            PaintOp::PopClip => {
                renderer.end_layer();
            }
            PaintOp::PushLayer {
                border_box,
                ink_bounds,
                opacity,
                blend,
                filters,
                clip_path,
                isolate,
                hint,
                cache_key,
                role,
            } => {
                let _ = (
                    border_box, opacity, blend, filters, clip_path, isolate, hint, cache_key, role,
                );
                renderer.start_layer(*ink_bounds);
            }
            PaintOp::PopLayer => {
                renderer.end_layer();
            }
            PaintOp::DrawBackdrop {
                bounds,
                eff_radius,
                filters,
                opacity,
                flush_before_read,
                parent_rounded_clip,
            } => {
                let _ = (
                    bounds,
                    eff_radius,
                    filters,
                    opacity,
                    flush_before_read,
                    parent_rounded_clip,
                );
            }
            PaintOp::DrawBackground(bg) => match bg {
                BackgroundPaintOp::Solid {
                    bounds,
                    color,
                    radius,
                    shadow,
                    snap,
                } => {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: *bounds,
                            border: Border {
                                color: Color::TRANSPARENT,
                                width: 0.0,
                                radius: corners_to_radius(*radius),
                            },
                            shadow: *shadow,
                            snap: *snap,
                        },
                        Background::Color(*color),
                    );
                }
                BackgroundPaintOp::OuterRing {
                    bounds,
                    width,
                    color,
                    outer_radius,
                    opaque_solid_fill,
                    uniform_solid_border,
                } => {
                    paint_outer_ring_quad(
                        renderer,
                        *bounds,
                        *width,
                        *color,
                        *outer_radius,
                        *opaque_solid_fill,
                        *uniform_solid_border,
                    );
                }
                BackgroundPaintOp::InsetRing {
                    bounds,
                    width,
                    color,
                    radius,
                } => {
                    crate::effects::draw_inset_ring(renderer, *bounds, *radius, *width, *color);
                }
                BackgroundPaintOp::CustomSlot(slot) => draw_slot(*slot, renderer),
            },
            PaintOp::DrawBoxShadow(sh) => match sh {
                BoxShadowPaintOp::OuterSlot(slot) | BoxShadowPaintOp::InsetSlot(slot) => {
                    draw_slot(*slot, renderer);
                }
            },
            PaintOp::DrawBorder(border) => match border {
                BorderPaintOp::UniformSolid {
                    bounds,
                    width,
                    color,
                    radius,
                } => {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: *bounds,
                            border: Border {
                                color: *color,
                                width: *width,
                                radius: corners_to_radius(*radius),
                            },
                            shadow: Shadow::default(),
                            snap: true,
                        },
                        Background::Color(Color::TRANSPARENT),
                    );
                }
                BorderPaintOp::StyledSlot(slot) => draw_slot(*slot, renderer),
                BorderPaintOp::Divider {
                    from,
                    to,
                    width,
                    color,
                    style,
                } => {
                    paint_divider_quad(renderer, *from, *to, *width, *color, *style);
                }
            },
            PaintOp::DrawText(TextPaintOp::RawBuffer {
                buffer,
                position,
                color,
                clip_bounds,
            }) => {
                let _ = (buffer, position, color, clip_bounds);
            }
            PaintOp::DrawSvg(SvgPaintOp::RasterImage {
                handle,
                bounds,
                clip_bounds,
                opacity,
                linear_filter,
            }) => {
                renderer.draw_image(
                    adv_image::Image {
                        handle: handle.clone(),
                        filter_method: if *linear_filter {
                            adv_image::FilterMethod::Linear
                        } else {
                            adv_image::FilterMethod::Nearest
                        },
                        rotation: iced::Radians(0.0),
                        opacity: *opacity,
                        snap: true,
                        border_radius: iced::border::Radius::default(),
                    },
                    *bounds,
                    *clip_bounds,
                );
            }
            PaintOp::DrawSvg(SvgPaintOp::RasterRgba {
                cache_key: _,
                rgba,
                width_px,
                height_px,
                bounds,
                clip_bounds,
                opacity,
                linear_filter,
            }) => {
                renderer.draw_image(
                    adv_image::Image {
                        handle: widget_image::Handle::from_rgba(
                            *width_px,
                            *height_px,
                            rgba.to_vec(),
                        ),
                        filter_method: if *linear_filter {
                            adv_image::FilterMethod::Linear
                        } else {
                            adv_image::FilterMethod::Nearest
                        },
                        rotation: iced::Radians(0.0),
                        opacity: *opacity,
                        snap: true,
                        border_radius: iced::border::Radius::default(),
                    },
                    *bounds,
                    *clip_bounds,
                );
            }
            PaintOp::DrawChild(slot) => draw_slot(*slot, renderer),
        }
    }
}
