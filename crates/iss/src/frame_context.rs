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
use iss_core::token::TokenTable;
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

/// Active CSS intrinsic-sizing layout probe mode propagated across Iced's single-pass `Widget::layout`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum LayoutProbeMode {
    #[default]
    Normal,
    /// CSS `min-content` width probe: text wraps at longest unbreakable word, containers sum/max
    /// children's min-content widths without filling available space.
    MinContentWidth,
    /// CSS Flexbox Level 1 Section 4.5 automatic minimum main size probe on the direct flex item
    /// (measures content size ignoring the item's own specified main-axis length).
    FlexContentMinMain { is_row: bool },
}

/// Scoped RAII guard for [`FrameContext::layout_probe_mode`].
pub(crate) struct LayoutProbeGuard {
    prev: LayoutProbeMode,
}

impl LayoutProbeGuard {
    #[inline]
    pub(crate) fn enter(mode: LayoutProbeMode) -> Self {
        let prev = FrameContext::with(|ctx| ctx.layout_probe_mode.replace(mode));
        Self { prev }
    }
}

impl Drop for LayoutProbeGuard {
    fn drop(&mut self) {
        let _ = FrameContext::try_with(|ctx| {
            ctx.layout_probe_mode.set(self.prev);
        });
    }
}

/// Scoped RAII guard passing a flex scroll container's definite cross-axis height once to its
/// direct child flex column (`overflow-y-scroll` + `flex-shrink: 1` parity).
pub(crate) struct ScrollFlexCrossGuard {
    prev: Option<f32>,
}

impl ScrollFlexCrossGuard {
    #[inline]
    pub(crate) fn enter(height: Option<f32>) -> Self {
        let prev = FrameContext::with(|ctx| ctx.scroll_flex_cross_h.replace(height));
        Self { prev }
    }
}

impl Drop for ScrollFlexCrossGuard {
    fn drop(&mut self) {
        let _ = FrameContext::try_with(|ctx| {
            ctx.scroll_flex_cross_h.set(self.prev);
        });
    }
}

/// Host `IssBox` insets passed once to an immediate `IssFlex` / `IssGrid` layout delegate so
/// out-of-flow `position: absolute` children position against the host's padding box and
/// `grid-cols-subgrid` / `grid-rows-subgrid` adjusts its start/end tracks by host border+padding.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct DelegateInsets {
    pub(crate) user_pad: iced::Padding,
    pub(crate) border_pad: iced::Padding,
    pub(crate) host_is_abs_cb: bool,
}

/// Scoped RAII guard passing [`DelegateInsets`] to a direct layout delegate child.
pub(crate) struct DelegateInsetsGuard {
    prev: Option<DelegateInsets>,
}

impl DelegateInsetsGuard {
    #[inline]
    pub(crate) fn enter(insets: DelegateInsets) -> Self {
        let prev = FrameContext::with(|ctx| ctx.delegate_insets.replace(Some(insets)));
        Self { prev }
    }
}

impl Drop for DelegateInsetsGuard {
    fn drop(&mut self) {
        let _ = FrameContext::try_with(|ctx| {
            ctx.delegate_insets.set(self.prev);
        });
    }
}

/// Scoped RAII guard indicating whether the widget currently being laid out is a direct in-flow
/// flex item of [`crate::IssFlex`] (so `IssBox` delegates `margin: auto` distribution to CSS
/// Flexbox Section 8.1 instead of claiming `Length::Fill`).
pub(crate) struct FlexItemLayoutGuard {
    prev: bool,
}

impl FlexItemLayoutGuard {
    #[inline]
    pub(crate) fn enter(active: bool) -> Self {
        let prev = FrameContext::with(|ctx| ctx.in_flex_item_layout.replace(active));
        Self { prev }
    }
}

impl Drop for FlexItemLayoutGuard {
    fn drop(&mut self) {
        let _ = FrameContext::try_with(|ctx| {
            ctx.in_flex_item_layout.set(self.prev);
        });
    }
}

/// Inherited parent grid tracks for CSS Grid Level 2 `subgrid` along one axis.
#[derive(Debug, Clone)]
pub(crate) struct SubgridAxisCtx {
    pub(crate) tracks: Vec<f32>,
    pub(crate) gap: f32,
}

/// Scoped RAII guard pushing inherited column/row tracks onto `FrameContext` for a subgrid child.
pub(crate) struct SubgridColsGuard;

impl SubgridColsGuard {
    #[inline]
    pub(crate) fn enter(ctx: SubgridAxisCtx) -> Self {
        FrameContext::with(|fc| fc.subgrid_cols_stack.borrow_mut().push(ctx));
        Self
    }
}

impl Drop for SubgridColsGuard {
    fn drop(&mut self) {
        let _ = FrameContext::try_with(|fc| {
            fc.subgrid_cols_stack.borrow_mut().pop();
        });
    }
}

/// Scoped RAII guard pushing inherited row tracks onto `FrameContext` for a subgrid child.
pub(crate) struct SubgridRowsGuard;

impl SubgridRowsGuard {
    #[inline]
    pub(crate) fn enter(ctx: SubgridAxisCtx) -> Self {
        FrameContext::with(|fc| fc.subgrid_rows_stack.borrow_mut().push(ctx));
        Self
    }
}

impl Drop for SubgridRowsGuard {
    fn drop(&mut self) {
        let _ = FrameContext::try_with(|fc| {
            fc.subgrid_rows_stack.borrow_mut().pop();
        });
    }
}

/// Inherited or container-propagated CSS typography context pushed by an enclosing [`crate::IssBox`]
/// during `layout()` and `draw()` (`text-shadow`, `text-decoration-*`, `line-clamp`,
/// `letter-spacing`, `word-spacing`, `text-transform`).
#[derive(Debug, Clone, Default)]
pub(crate) struct InheritedTypoFrame {
    pub(crate) text_shadows: Option<iss_core::values::BoxShadowList>,
    pub(crate) decoration_line: Option<iss_core::TextDecorationLine>,
    pub(crate) decoration_color: Option<iss_core::DecorationColor>,
    pub(crate) decoration_style: Option<iss_core::TextDecorationStyle>,
    pub(crate) decoration_thickness: Option<iss_core::TextDecorationThickness>,
    pub(crate) underline_offset: Option<iss_core::TextUnderlineOffset>,
    pub(crate) decoration_skip_ink: Option<iss_core::TextDecorationSkipInk>,
    pub(crate) line_clamp: Option<iss_core::LineClamp>,
    pub(crate) letter_spacing: Option<iss_core::LetterSpacing>,
    pub(crate) word_spacing: Option<iss_core::LetterSpacing>,
    pub(crate) text_transform: Option<iss_core::TextTransform>,
}

impl InheritedTypoFrame {
    /// Extracts any inherited/propagated typography properties authored on `style`, returning
    /// `None` when none are set (zero allocation on the 98% common container path).
    pub(crate) fn from_style(style: &iss_core::StyleRef<'_>) -> Option<Self> {
        let mask = style.prop_mask();
        let has_ts = mask.contains(iss_core::schema::PropId::TextShadow);
        let has_dec_line = mask.contains(iss_core::schema::PropId::TextDecorationLine);
        let has_dec_col = mask.contains(iss_core::schema::PropId::TextDecorationColor);
        let has_dec_st = mask.contains(iss_core::schema::PropId::TextDecorationStyle);
        let has_dec_th = mask.contains(iss_core::schema::PropId::TextDecorationThickness);
        let has_uo = mask.contains(iss_core::schema::PropId::TextUnderlineOffset);
        let has_skip = mask.contains(iss_core::schema::PropId::TextDecorationSkipInk);
        let has_lc = mask.contains(iss_core::schema::PropId::LineClamp);
        let has_ls = mask.contains(iss_core::schema::PropId::LetterSpacing);
        let has_ws = mask.contains(iss_core::schema::PropId::WordSpacing);
        let has_tt = mask.contains(iss_core::schema::PropId::TextTransform);
        if !(has_ts
            || has_dec_line
            || has_dec_col
            || has_dec_st
            || has_dec_th
            || has_uo
            || has_skip
            || has_lc
            || has_ls
            || has_ws
            || has_tt)
        {
            return None;
        }
        let text_shadows = if has_ts {
            let computed = style.compute_default();
            Some(
                computed
                    .text
                    .reset
                    .as_ref()
                    .map_or(iss_core::values::BoxShadowList::EMPTY, |r| {
                        r.text_shadows.clone()
                    }),
            )
        } else {
            None
        };
        Some(Self {
            text_shadows,
            decoration_line: has_dec_line.then(|| style.decoration_line()),
            decoration_color: has_dec_col.then(|| style.decoration_color()).flatten(),
            decoration_style: has_dec_st.then(|| style.decoration_style()).flatten(),
            decoration_thickness: has_dec_th.then(|| style.decoration_thickness()).flatten(),
            underline_offset: has_uo.then(|| style.underline_offset()).flatten(),
            decoration_skip_ink: has_skip.then(|| style.decoration_skip_ink()).flatten(),
            line_clamp: has_lc.then(|| style.line_clamp()).flatten(),
            letter_spacing: has_ls.then(|| style.letter_spacing()).flatten(),
            word_spacing: has_ws.then(|| style.word_spacing()).flatten(),
            text_transform: has_tt.then(|| style.text_transform()).flatten(),
        })
    }

    pub(crate) fn merge_with_parent(&self, parent: &Self) -> Self {
        Self {
            text_shadows: self
                .text_shadows
                .clone()
                .or_else(|| parent.text_shadows.clone()),
            decoration_line: self.decoration_line.or(parent.decoration_line),
            decoration_color: self.decoration_color.or(parent.decoration_color),
            decoration_style: self.decoration_style.or(parent.decoration_style),
            decoration_thickness: self.decoration_thickness.or(parent.decoration_thickness),
            underline_offset: self.underline_offset.or(parent.underline_offset),
            decoration_skip_ink: self.decoration_skip_ink.or(parent.decoration_skip_ink),
            line_clamp: self.line_clamp.or(parent.line_clamp),
            letter_spacing: self.letter_spacing.or(parent.letter_spacing),
            word_spacing: self.word_spacing.or(parent.word_spacing),
            text_transform: self.text_transform.or(parent.text_transform),
        }
    }
}

/// Scoped RAII guard pushing an [`InheritedTypoFrame`] onto [`FrameContext`].
pub(crate) struct InheritedTypoGuard {
    pushed: bool,
}

impl InheritedTypoGuard {
    #[inline]
    pub(crate) fn push(frame: Option<&InheritedTypoFrame>) -> Self {
        let Some(frame) = frame else {
            return Self { pushed: false };
        };
        FrameContext::with(|fc| {
            let mut stack = fc.inherited_typo_stack.borrow_mut();
            let merged = match stack.last() {
                Some(parent) => frame.merge_with_parent(parent),
                None => frame.clone(),
            };
            stack.push(merged);
            fc.inherited_typo_depth
                .set(fc.inherited_typo_depth.get() + 1);
        });
        Self { pushed: true }
    }
}

impl Drop for InheritedTypoGuard {
    fn drop(&mut self) {
        if self.pushed {
            let _ = FrameContext::try_with(|fc| {
                fc.inherited_typo_stack.borrow_mut().pop();
                fc.inherited_typo_depth
                    .set(fc.inherited_typo_depth.get().saturating_sub(1));
            });
        }
    }
}

#[inline]
pub(crate) fn has_active_inherited_typo() -> bool {
    FrameContext::with(|fc| fc.inherited_typo_depth.get() > 0)
}

#[inline]
pub(crate) fn current_inherited_typo() -> Option<InheritedTypoFrame> {
    if !has_active_inherited_typo() {
        return None;
    }
    FrameContext::with(|fc| fc.inherited_typo_stack.borrow().last().cloned())
}

/// Single entry on [`FrameContext::theme_token_stack`] carrying the layer's [`TokenTable`],
/// the pre-merged cumulative `Arc<TokenTable>` for O(1) `StyleSpec::compute()` access, and
/// an optional source [`IssTheme`] for custom breakpoints and viewport-relative raw tokens.
#[derive(Debug, Clone)]
pub(crate) struct ThemeTokenEntry {
    pub(crate) tokens: Arc<TokenTable>,
    pub(crate) merged: Arc<TokenTable>,
    pub(crate) legacy_theme: Option<Arc<IssTheme>>,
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
    pub(crate) layout_probe_mode: Cell<LayoutProbeMode>,
    pub(crate) scroll_flex_cross_h: Cell<Option<f32>>,
    pub(crate) delegate_insets: Cell<Option<DelegateInsets>>,
    pub(crate) in_flex_item_layout: Cell<bool>,
    pub(crate) subgrid_cols_stack: RefCell<Vec<SubgridAxisCtx>>,
    pub(crate) subgrid_rows_stack: RefCell<Vec<SubgridAxisCtx>>,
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
    pub(crate) pending_layout_override: RefCell<Option<DynamicLayoutOverride>>,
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
    pub(crate) theme_token_stack: RefCell<Vec<ThemeTokenEntry>>,
    pub(crate) perspective_stack: RefCell<Vec<Option<PerspectiveCtx>>>,
    pub(crate) scene_3d_stack: RefCell<Vec<crate::transforms::Scene3DFrame>>,

    // 4. Typography environment, shaping cache, and L1 Weak<ct::Buffer> pin pools
    pub(crate) list_inside_first_line_indent: Cell<f32>,
    pub(crate) text_env_lh_stack: RefCell<Vec<ResolvedLineHeight>>,
    pub(crate) inherited_typo_depth: Cell<u32>,
    pub(crate) inherited_typo_stack: RefCell<Vec<InheritedTypoFrame>>,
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
            layout_probe_mode: Cell::new(LayoutProbeMode::Normal),
            scroll_flex_cross_h: Cell::new(None),
            delegate_insets: Cell::new(None),
            in_flex_item_layout: Cell::new(false),
            subgrid_cols_stack: RefCell::new(Vec::new()),
            subgrid_rows_stack: RefCell::new(Vec::new()),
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
            pending_layout_override: RefCell::new(None),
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
            inherited_typo_depth: Cell::new(0),
            inherited_typo_stack: RefCell::new(Vec::new()),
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
