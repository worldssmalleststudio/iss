//! Single unified per-thread frame and tree-traversal context for `crates/iss`.
//!
//! Consolidates all legacy `thread_local!` stacks, caches, and scratch pools into ONE
//! `thread_local!` root (`FRAME_CTX`). Every field uses independent interior mutability
//! (`Cell` / `RefCell`) so recursive Iced 0.14 `Widget::{layout, update, mouse_interaction, draw}`
//! traversals can access disjoint domains without re-entrancy borrow conflicts.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;

use iced::{mouse, Rectangle};
use iced_graphics::text::cosmic_text as ct;
use iss_core::values::ResolvedLineHeight;
use iss_core::{IssTheme, ResolvedCorners};

use crate::backend::clip_mask::ActiveClipEntry;
use crate::backend::BackendFrameState;
use crate::backgrounds::BgRasterCache;
use crate::borders::patterned::CachedBorderEntry;
use crate::container_query::{ContainerQueryFrame, DynamicLayoutOverride};
use crate::decorators::RoundedClipRect;
use crate::effects::shadows::{EffectsScratch, ShadowCache};
use crate::interactivity::CapturedVerticalRail;
use crate::pseudo::types::PseudoSolidCache;
use crate::selector_ctx::SelectorTls;
use crate::snap_scroll::ScrollContext;
use crate::transforms::matrix::PerspectiveCtx;
use crate::typography::shaper::{RawTextBuffer, RawTextCacheKey};
use crate::typography::wrap::MeasureWidthEntry;
use crate::widgets::text_and_controls::FieldWidthCacheKey;

/// Diagnostic error reported when a local image or SVG asset fails to load or decode at runtime.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetError {
    pub source: String,
    pub message: String,
}

type AssetErrorHook = Box<dyn Fn(&AssetError)>;

thread_local! {
    /// The single `thread_local!` state root in `crates/iss`.
    static FRAME_CTX: FrameContext = FrameContext::new();
}

/// Consolidated per-thread traversal, compositor, text, and scratch state for `crates/iss`.
pub(crate) struct FrameContext {
    // 1. Geometric clip, z-pass, and rounded-clip scopes
    pub(crate) active_clip_stack: RefCell<Vec<ActiveClipEntry>>,
    pub(crate) active_z_pass: Cell<Option<i16>>,
    pub(crate) rounded_clip_stack: RefCell<Vec<RoundedClipRect>>,
    pub(crate) rounded_surface_stack: RefCell<Vec<RoundedClipRect>>,
    pub(crate) child_clamp_radius: Cell<Option<ResolvedCorners>>,
    pub(crate) layout_cb_stack: RefCell<Vec<iced::Size>>,
    pub(crate) draw_has_abs_cb: Cell<bool>,
    pub(crate) draw_in_static_clip: Cell<bool>,
    pub(crate) draw_abs_escape_cb: Cell<Option<Rectangle>>,

    // 2. Render scale, fallback opacity, and overlay draw scopes
    pub(crate) render_scale: Cell<f32>,
    pub(crate) inherited_fallback_opacity: Cell<f32>,
    pub(crate) force_fallback_opacity: Cell<bool>,
    pub(crate) overlay_draw_depth: Cell<u32>,
    pub(crate) overlay_draw_bounds: Cell<Rectangle>,
    pub(crate) overlay_confirmed_device_epoch: Cell<u64>,

    // 3. Container query, selector, theme, scroll, transform, and interactivity scopes
    pub(crate) cq_depth: Cell<u32>,
    pub(crate) cq_stack: RefCell<Vec<ContainerQueryFrame>>,
    pub(crate) pending_layout_override: Cell<Option<DynamicLayoutOverride>>,
    pub(crate) pe_suppressed: Cell<bool>,
    pub(crate) pe_saved_cursor: Cell<mouse::Cursor>,
    pub(crate) will_change_pin_key: Cell<Option<u64>>,
    pub(crate) intercept_vertical_rail_stack: RefCell<Vec<Option<CapturedVerticalRail>>>,
    pub(crate) focus_report_slot: Cell<u8>,
    pub(crate) in_focus_probe: Cell<bool>,
    pub(crate) selector_active_depth: Cell<u32>,
    pub(crate) current_dir_rtl: Cell<bool>,
    pub(crate) has_media_override: Cell<bool>,
    pub(crate) descendant_hover_observers: Cell<u32>,
    pub(crate) selector_tls: RefCell<SelectorTls>,
    pub(crate) suppress_native_child_surface: Cell<bool>,
    pub(crate) forced_color_adjust_opt_out: Cell<bool>,
    pub(crate) scroll_ctx_stack: RefCell<Vec<ScrollContext>>,
    pub(crate) child_cursor_explicit: Cell<bool>,
    pub(crate) current_theme_scope: Cell<u8>,
    pub(crate) theme_token_depth: Cell<u32>,
    pub(crate) theme_token_stack: RefCell<Vec<Arc<IssTheme>>>,
    pub(crate) perspective_stack: RefCell<Vec<Option<PerspectiveCtx>>>,
    pub(crate) scene_3d_stack: RefCell<Vec<crate::transforms::Scene3DFrame>>,

    // 4. Typography environment, shaping cache, and L1 Weak<ct::Buffer> pin pools
    pub(crate) list_inside_first_line_indent: Cell<f32>,
    pub(crate) text_env_lh_stack: RefCell<Vec<ResolvedLineHeight>>,
    pub(crate) bg_clip_text_stack: RefCell<Vec<crate::backgrounds::BgClipTextCtx>>,
    pub(crate) raw_text_cache: RefCell<Vec<(RawTextCacheKey, RawTextBuffer)>>,
    pub(crate) frame_pinned_buffers: RefCell<Vec<Arc<ct::Buffer>>>,
    pub(crate) prev_frame_pinned_buffers: RefCell<Vec<Arc<ct::Buffer>>>,
    pub(crate) measure_width_cache: RefCell<HashMap<u64, MeasureWidthEntry>>,
    pub(crate) field_content_width_cache: RefCell<Vec<(FieldWidthCacheKey, f32)>>,

    // 5. Backend-agnostic raster caches and CPU scratch buffers
    pub(crate) bg_raster_cache: RefCell<BgRasterCache>,
    pub(crate) border_raster_cache: RefCell<Vec<CachedBorderEntry>>,
    pub(crate) shadow_cache: RefCell<ShadowCache>,
    pub(crate) effects_scratch: RefCell<EffectsScratch>,
    pub(crate) pseudo_solid_cache: RefCell<PseudoSolidCache>,

    // 6. Pooled DisplayList plans & backend-specific frame state
    pub(crate) plan_pool: RefCell<Vec<crate::paint_plan::PaintPlan>>,
    pub(crate) backend: BackendFrameState,

    // 7. Asset error diagnostic hook
    pub(crate) asset_error_hook: RefCell<Option<AssetErrorHook>>,
}

impl FrameContext {
    fn new() -> Self {
        Self {
            active_clip_stack: RefCell::new(Vec::new()),
            active_z_pass: Cell::new(None),
            rounded_clip_stack: RefCell::new(Vec::new()),
            rounded_surface_stack: RefCell::new(Vec::new()),
            child_clamp_radius: Cell::new(None),
            layout_cb_stack: RefCell::new(Vec::new()),
            draw_has_abs_cb: Cell::new(false),
            draw_in_static_clip: Cell::new(false),
            draw_abs_escape_cb: Cell::new(None),
            render_scale: Cell::new(1.0),
            inherited_fallback_opacity: Cell::new(1.0),
            force_fallback_opacity: Cell::new(false),
            overlay_draw_depth: Cell::new(0),
            overlay_draw_bounds: Cell::new(Rectangle {
                x: 0.0,
                y: 0.0,
                width: 0.0,
                height: 0.0,
            }),
            overlay_confirmed_device_epoch: Cell::new(0),
            cq_depth: Cell::new(0),
            cq_stack: RefCell::new(Vec::new()),
            pending_layout_override: Cell::new(None),
            pe_suppressed: Cell::new(false),
            pe_saved_cursor: Cell::new(mouse::Cursor::Unavailable),
            will_change_pin_key: Cell::new(None),
            intercept_vertical_rail_stack: RefCell::new(Vec::new()),
            focus_report_slot: Cell::new(0),
            in_focus_probe: Cell::new(false),
            selector_active_depth: Cell::new(0),
            current_dir_rtl: Cell::new(false),
            has_media_override: Cell::new(false),
            descendant_hover_observers: Cell::new(0),
            selector_tls: RefCell::new(SelectorTls::default()),
            suppress_native_child_surface: Cell::new(false),
            forced_color_adjust_opt_out: Cell::new(false),
            scroll_ctx_stack: RefCell::new(Vec::new()),
            child_cursor_explicit: Cell::new(false),
            current_theme_scope: Cell::new(0),
            theme_token_depth: Cell::new(0),
            theme_token_stack: RefCell::new(Vec::new()),
            perspective_stack: RefCell::new(Vec::new()),
            scene_3d_stack: RefCell::new(Vec::new()),
            list_inside_first_line_indent: Cell::new(0.0),
            text_env_lh_stack: RefCell::new(Vec::new()),
            bg_clip_text_stack: RefCell::new(Vec::new()),
            raw_text_cache: RefCell::new(Vec::new()),
            frame_pinned_buffers: RefCell::new(Vec::new()),
            prev_frame_pinned_buffers: RefCell::new(Vec::new()),
            measure_width_cache: RefCell::new(HashMap::new()),
            field_content_width_cache: RefCell::new(Vec::new()),
            bg_raster_cache: RefCell::new(BgRasterCache::new()),
            border_raster_cache: RefCell::new(Vec::new()),
            shadow_cache: RefCell::new(ShadowCache::new()),
            effects_scratch: RefCell::new(EffectsScratch::default()),
            pseudo_solid_cache: RefCell::new(PseudoSolidCache::new()),
            plan_pool: RefCell::new(Vec::new()),
            backend: BackendFrameState::new(),
            asset_error_hook: RefCell::new(None),
        }
    }

    /// Runs `f` with a shared reference to the current thread's [`FrameContext`].
    #[inline]
    pub(crate) fn with<R>(f: impl FnOnce(&Self) -> R) -> R {
        FRAME_CTX.with(f)
    }

    /// Runs `f` with a shared reference if TLS is still live (safe in `Drop` during thread exit).
    #[inline]
    pub(crate) fn try_with<R>(f: impl FnOnce(&Self) -> R) -> Result<R, std::thread::AccessError> {
        FRAME_CTX.try_with(f)
    }

    /// Acquires a cleared [`crate::paint_plan::PaintPlan`] from the per-thread pool.
    #[inline]
    pub(crate) fn take_paint_plan(&self) -> crate::paint_plan::PaintPlan {
        let mut plan = self
            .plan_pool
            .borrow_mut()
            .pop()
            .unwrap_or_default();
        plan.clear();
        plan
    }

    /// Returns a [`crate::paint_plan::PaintPlan`] to the per-thread pool (retaining heap capacity).
    #[inline]
    pub(crate) fn recycle_paint_plan(&self, mut plan: crate::paint_plan::PaintPlan) {
        plan.clear();
        let mut pool = self.plan_pool.borrow_mut();
        if pool.len() < 16 {
            pool.push(plan);
        }
    }

    /// Pins a shaped `cosmic_text::Buffer` for the remainder of the current frame (L1 safety).
    #[inline]
    pub(crate) fn pin_text_buffer(&self, buf: &Arc<ct::Buffer>) {
        const MAX_UNROTATED_PINS: usize = 16_384;
        let mut pins = self.frame_pinned_buffers.borrow_mut();
        if pins.len() >= MAX_UNROTATED_PINS {
            let drain = pins.len() / 2;
            pins.drain(..drain);
        }
        pins.push(Arc::clone(buf));
    }

    /// Rotates `frame_pinned_buffers -> prev_frame_pinned_buffers` at frame completion.
    pub(crate) fn end_frame(&self) {
        let mut cur = self.frame_pinned_buffers.borrow_mut();
        let mut prev = self.prev_frame_pinned_buffers.borrow_mut();
        std::mem::swap(&mut *prev, &mut *cur);
        cur.clear();
    }

    /// Reports a runtime asset error to the configured hook (or stderr in debug builds).
    pub fn report_asset_error(&self, err: AssetError) {
        if let Some(hook) = self.asset_error_hook.borrow().as_ref() {
            hook(&err);
        } else {
            eprintln!("[iss] asset error ({}): {}", err.source, err.message);
        }
    }
}
