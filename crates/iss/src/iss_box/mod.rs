//! Unified single-box styled widget ([`IssBox`], aliased as [`IssNode`]).
//!
//! Collapses static styled boxes, dynamic selector/theme/container-query boxes, and `before:`/
//! `after:` pseudo-element hosts into **one** widget with **one** `resolve(env, state)` stage:
//! - Static styles take a zero-allocation `Borrowed(&IssBoxConfig)` fast path.
//! - Dynamic styles (`dark:`, `hover:`, `active:`, `focus:`, `disabled:`, `group-*`, `peer-*`,
//!   `@theme`, `@container`, `rtl:`, `before:`/`after:`, `*:*`, `**:*`) resolve live into the
//!   exact same [`IssBoxConfig`].
//! - `Scrollable` + `user_pad` wrapping is explicitly tracked via `has_wrapped_scrollable` so
//!   combining `overflow-y-auto` + `p-*` with `dark:`/`hover:`/`before:`/`group` never drops
//!   scrolling or padding.
//! - `IssItemMeta` (`absolute`, `relative`, `flex-1`, `z-*`, `order-*`, `float-*`, `break-*`)
//!   lives directly on [`IssBoxTreeState`] so parent containers (`IssStack`, `IssFlex`, `IssGrid`,
//!   `IssColumns`, `IssFloatFlow`) always read child metadata through one shared helper.

mod draw;
mod layout;
mod widget;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_BOX_NODE_ID: AtomicU64 = AtomicU64::new(1);

use iced::advanced::image as adv_image;
use iced::advanced::layout::Layout;
use iced::advanced::text as adv_text;
use iced::advanced::widget::operation::{Focusable, Outcome, Scrollable, TextInput};
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::{Id, Operation};
use iced::alignment;
use iced::font::Font;
use iced::widget::image as widget_image;
use iced::{mouse, window, Color, Element, Event, Length, Padding, Rectangle, Shadow, Size, Vector};

use iss_core::{
    AlignItems, AuthoredCorners, BorderStyle, BreakEdge, BreakInside, Clear, ColdBackground,
    ColdEffects, ColdFilters, ColdTransforms, Cursor, Float, ForcedColorAdjust, InlineStr,
    IssLength, IssOffset, IssStyle, NodeAttr, NodeStateFlags, OutlineStyle, OverscrollBehavior,
    PointerEvents, PseudoElement, Resize, ScrollSnapAlign, ScrollSnapStop, SelectorMarkers,
    ShadowPreset, StyleOp, TouchAction, UserSelect, Visibility, WillChange,
};

use crate::container_query::DynamicLayoutOverride;
use crate::flex_grid::FlexGridItemMeta;
use crate::pseudo::{is_pseudo_absolute, is_pseudo_block, resolve_generated_pseudo_style};
use crate::selector_box::{build_selector_box_cfg, style_may_be_hidden};
use crate::selector_ctx::{
    compute_resolve_env_key, resolve_cascaded_style, snapshot_current_selector_env_with_theme,
    style_has_focus_within, style_has_hover_or_active_dependency, subtree_node_attrs,
    subtree_node_states, IssNativeStyleHint, IssNodeState, IssSelectorTreeState,
};

/// Unified layout & paint metadata exposed to parent containers (`IssStack`, `IssFlex`, `IssGrid`,
/// `IssColumns`, `IssFloatFlow`, z-index passes, backdrop detection, and pointer-events).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct IssItemMeta {
    pub(crate) has_position: bool,
    pub(crate) is_relative: bool,
    pub(crate) z_index: i16,
    pub(crate) z_explicit: bool,
    pub(crate) isolated: bool,
    pub(crate) has_mix_blend: bool,
    pub(crate) has_backdrop_filter: bool,
    pub(crate) opaque_surface: bool,
    pub(crate) is_clipped: bool,
    pub(crate) has_pointer_events_auto: bool,
    pub(crate) float: Option<Float>,
    pub(crate) clear: Option<Clear>,
    pub(crate) break_before: Option<BreakEdge>,
    pub(crate) break_after: Option<BreakEdge>,
    pub(crate) break_inside: Option<BreakInside>,
    pub(crate) margin_bottom: f32,
    pub(crate) has_flex_grid: bool,
    pub(crate) flex_grid: FlexGridItemMeta,
    pub(crate) scroll_snap_align: Option<ScrollSnapAlign>,
    pub(crate) scroll_snap_stop: Option<ScrollSnapStop>,
    pub(crate) scroll_margin: [f32; 4],
    /// True when this box wraps a block-level auto-width column flex delegate (`col_tw` without
    /// explicit `w-*`/`w-fit`/`inline-flex`), so an enclosing definite-width block container
    /// expands it to fill available inline width while flex-row parents still shrink it.
    pub(crate) block_auto_width: bool,
    /// True when Tailwind `sr-only` is active (`position: absolute; width: 1px; height: 1px;`),
    /// so flex/grid parents take this child out of flow (zero gap / zero track space) while
    /// preserving a 1x1 layout node for keyboard/accessibility traversal.
    pub(crate) is_sr_only: bool,
}

impl IssItemMeta {
    /// Lightweight extraction of [`IssItemMeta`] directly from a [`iss_core::StyleRef`] without
    /// constructing and dropping a full [`IssBoxConfig`].
    pub(crate) fn from_style(style: &iss_core::StyleRef<'_>, block_auto_width_candidate: bool) -> Self {
        let is_scrollable = style.is_scrollable()
            || matches!(
                style.scroll_snap_type(),
                Some(
                    iss_core::ScrollSnapType::X
                        | iss_core::ScrollSnapType::Y
                        | iss_core::ScrollSnapType::Both
                )
            );
        let is_clipped = !is_scrollable && style.is_clipped();
        let (clip_x, clip_y) = if is_scrollable {
            (true, true)
        } else if is_clipped {
            let mut cx = matches!(
                style.overflow_x(),
                Some(iss_core::Overflow::Hidden | iss_core::Overflow::Clip)
            ) || style.truncate();
            let mut cy = matches!(
                style.overflow_y(),
                Some(iss_core::Overflow::Hidden | iss_core::Overflow::Clip)
            );
            if style.overflow_x() == Some(iss_core::Overflow::Hidden)
                && matches!(style.overflow_y(), None | Some(iss_core::Overflow::Visible))
            {
                cy = true;
            }
            if style.overflow_y() == Some(iss_core::Overflow::Hidden)
                && matches!(style.overflow_x(), None | Some(iss_core::Overflow::Visible))
            {
                cx = true;
            }
            (cx, cy)
        } else {
            (false, false)
        };
        let (pos_mode, has_position, is_relative) = match style.position() {
            Some(iss_core::Position::Absolute) => (PosMode::Absolute, true, false),
            Some(iss_core::Position::Fixed) => (PosMode::Fixed, true, false),
            Some(iss_core::Position::Sticky) => (PosMode::Sticky, true, false),
            Some(iss_core::Position::Relative)
                if style.pos_top().is_some()
                    || style.pos_right().is_some()
                    || style.pos_bottom().is_some()
                    || style.pos_left().is_some()
                    || style.z_index().is_some() =>
            {
                (PosMode::Relative, true, true)
            }
            _ => (PosMode::None, false, false),
        };
        let (z_index, z_explicit) = match style.z_index() {
            Some(iss_core::ZIndex::Value(v)) => (v, true),
            Some(iss_core::ZIndex::Auto) | None => {
                if matches!(pos_mode, PosMode::Sticky | PosMode::Fixed) {
                    (1, true)
                } else {
                    (0, false)
                }
            }
        };
        let has_flex_grid = style.has_flex_grid_item_meta();
        let flex_grid = if has_flex_grid {
            let baseline_hint = style.font_size().map(|sz| {
                let [pt, _, pb, _] = style.resolved_padding();
                let [bt, _, bb, _] = style.resolved_border_widths();
                let lh = crate::typography::shaper::resolve_line_height_px(
                    style.resolved_line_height(),
                    sz,
                );
                let content_offset = match (style.align_items(), style.effective_height()) {
                    (Some(AlignItems::Center), Some(IssLength::Px(h))) => {
                        ((h - bt - bb - pt - pb - lh) * 0.5).max(0.0)
                    }
                    (Some(AlignItems::End), Some(IssLength::Px(h))) => {
                        (h - bt - bb - pt - pb - lh).max(0.0)
                    }
                    _ => 0.0,
                };
                bt + pt + content_offset + crate::typography::shaper::blink_estimated_baseline_y(sz, lh)
            });
            let [pt, pr, pb, pl] = style.resolved_padding();
            let [bt, br, bb, bl] = style.effective_border_widths();
            FlexGridItemMeta {
                flex_basis: style.flex_basis(),
                flex_grow: style.flex_grow(),
                flex_shrink: style.flex_shrink(),
                order: style.order().unwrap_or(0),
                grid_col_start: style.grid_col_start(),
                grid_col_end: style.grid_col_end(),
                grid_row_start: style.grid_row_start(),
                grid_row_end: style.grid_row_end(),
                align_self: style.align_self(),
                justify_self: style.justify_self(),
                has_explicit_width: matches!(
                    style.effective_width(),
                    Some(l) if !matches!(l, IssLength::Auto)
                ),
                has_explicit_height: matches!(
                    style.effective_height(),
                    Some(l) if !matches!(l, IssLength::Auto)
                ),
                min_width: style.effective_min_width(),
                max_width: style.effective_max_width(),
                min_height: style.effective_min_height(),
                max_height: style.effective_max_height(),
                baseline_hint,
                vertical_align: style.vertical_align(),
                font_size: style.font_size().unwrap_or(16.0),
                min_box_x: pl + pr + bl + br,
                min_box_y: pt + pb + bt + bb,
            }
        } else {
            FlexGridItemMeta {
                has_explicit_width: matches!(
                    style.effective_width(),
                    Some(l) if !matches!(l, IssLength::Auto)
                ),
                has_explicit_height: matches!(
                    style.effective_height(),
                    Some(l) if !matches!(l, IssLength::Auto)
                ),
                ..FlexGridItemMeta::default()
            }
        };
        let has_mix_blend = style
            .cold_effects()
            .and_then(ColdEffects::mix_blend_mode)
            .is_some_and(|m| m != iss_core::MixBlendMode::Normal);
        let has_backdrop_filter = style
            .cold_filters()
            .is_some_and(ColdFilters::has_active_backdrop_filter)
            || style
                .backdrop_filter_arbitrary()
                .is_some_and(|s| !s.trim().is_empty() && !s.trim().eq_ignore_ascii_case("none"));
        let opacity = style.opacity().unwrap_or(1.0);
        let raw_bg = style.bg().map(crate::to_iced_color);
        let margin = style.resolved_margin();
        let sm = style.scroll_margin();
        let block_auto_width = block_auto_width_candidate
            && matches!(style.effective_width(), None | Some(IssLength::Auto))
            && style.display() != Some(iss_core::Display::InlineFlex);
        Self {
            has_position,
            is_relative,
            z_index,
            z_explicit,
            isolated: style.isolation() == Some(iss_core::Isolation::Isolate),
            has_mix_blend,
            has_backdrop_filter,
            opaque_surface: is_opaque_box_surface(
                raw_bg,
                style.cold_bg(),
                opacity,
                has_mix_blend,
                has_backdrop_filter,
            ),
            is_clipped: clip_x && clip_y,
            has_pointer_events_auto: style.pointer_events() == Some(PointerEvents::Auto),
            float: style.float(),
            clear: style.clear(),
            break_before: style.break_before(),
            break_after: style.break_after(),
            break_inside: style.break_inside(),
            margin_bottom: margin[2],
            has_flex_grid,
            flex_grid,
            scroll_snap_align: style.scroll_snap_align(),
            scroll_snap_stop: style.scroll_snap_stop(),
            scroll_margin: [
                sm[0].unwrap_or(0.0),
                sm[1].unwrap_or(0.0),
                sm[2].unwrap_or(0.0),
                sm[3].unwrap_or(0.0),
            ],
            block_auto_width,
            is_sr_only: style.is_sr_only(),
        }
    }
}

/// Compact bottom-up subtree summary bitmask propagated in `diff()` and `layout()` so
/// backdrop, mix-blend, and z-index checks run in O(1) instead of O(N * depth) per frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(transparent)]
pub(crate) struct SubtreeFlags(pub(crate) u8);

impl SubtreeFlags {
    pub(crate) const NONE: Self = Self(0);
    pub(crate) const HAS_BACKDROP_FILTER: u8 = 1 << 0;
    pub(crate) const HAS_MIX_BLEND: u8 = 1 << 1;
    pub(crate) const HAS_EXPLICIT_Z: u8 = 1 << 2;
    pub(crate) const POPULATED: u8 = 1 << 3;
    pub(crate) const HAS_SINGLE_PASS_HAZARD: u8 = 1 << 4;
    pub(crate) const HAS_CONDITIONAL_LAYOUT: u8 = 1 << 5;
    pub(crate) const HAS_IN_HOVER_DESC: u8 = 1 << 6;

    #[inline]
    pub(crate) const fn is_populated(self) -> bool {
        (self.0 & Self::POPULATED) != 0
    }

    #[inline]
    pub(crate) const fn has_backdrop_filter(self) -> bool {
        (self.0 & Self::HAS_BACKDROP_FILTER) != 0
    }

    #[inline]
    pub(crate) const fn has_mix_blend(self) -> bool {
        (self.0 & Self::HAS_MIX_BLEND) != 0
    }

    #[inline]
    pub(crate) const fn has_backdrop_or_blend(self) -> bool {
        (self.0 & (Self::HAS_BACKDROP_FILTER | Self::HAS_MIX_BLEND)) != 0
    }

    #[inline]
    pub(crate) const fn has_explicit_z(self) -> bool {
        (self.0 & Self::HAS_EXPLICIT_Z) != 0
    }

    #[cfg(feature = "wgpu")]
    #[inline]
    pub(crate) const fn has_single_pass_hazard(self) -> bool {
        (self.0 & Self::HAS_SINGLE_PASS_HAZARD) != 0
    }

    #[inline]
    pub(crate) const fn has_conditional_layout(self) -> bool {
        (self.0 & Self::HAS_CONDITIONAL_LAYOUT) != 0
    }

    #[inline]
    pub(crate) const fn has_in_hover_desc(self) -> bool {
        (self.0 & Self::HAS_IN_HOVER_DESC) != 0
    }

    #[inline]
    pub(crate) fn aggregate_children(children: &[Tree]) -> Self {
        let mut bits = Self::POPULATED;
        for c in children {
            bits |= read_subtree_flags(c).0 & !Self::POPULATED;
        }
        Self(bits)
    }
}

pub(crate) const COND_BACKDROP_FILTER: u8 = 1 << 0;
pub(crate) const COND_MIX_BLEND: u8 = 1 << 1;
pub(crate) const COND_EXPLICIT_Z: u8 = 1 << 2;
pub(crate) const COND_LAYOUT: u8 = 1 << 3;
pub(crate) const COND_IN_HOVER: u8 = 1 << 4;

/// Returns `true` if `op` can change box layout geometry, flow participation, or z-stacking.
#[inline]
pub(crate) fn style_op_affects_layout(op: StyleOp) -> bool {
    matches!(
        op,
        StyleOp::Pad { .. }
            | StyleOp::PadLogical { .. }
            | StyleOp::Margin { .. }
            | StyleOp::MarginLogical { .. }
            | StyleOp::MarginAuto(_)
            | StyleOp::MarginAutoLogical(_)
            | StyleOp::MarginXAuto
            | StyleOp::SpaceX(_)
            | StyleOp::SpaceY(_)
            | StyleOp::SpaceXReverse
            | StyleOp::SpaceYReverse
            | StyleOp::Gap { .. }
            | StyleOp::Width(_)
            | StyleOp::Height(_)
            | StyleOp::MinWidth(_)
            | StyleOp::MaxWidth(_)
            | StyleOp::MinHeight(_)
            | StyleOp::MaxHeight(_)
            | StyleOp::InlineSize(_)
            | StyleOp::MinInlineSize(_)
            | StyleOp::MaxInlineSize(_)
            | StyleOp::BlockSize(_)
            | StyleOp::MinBlockSize(_)
            | StyleOp::MaxBlockSize(_)
            | StyleOp::AspectRatio(_)
            | StyleOp::BoxSizing(_)
            | StyleOp::Display(_)
            | StyleOp::Visibility(_)
            | StyleOp::Float(_)
            | StyleOp::Clear(_)
            | StyleOp::FlexDirection(_)
            | StyleOp::FlexWrap(_)
            | StyleOp::FlexBasis(_)
            | StyleOp::FlexGrow(_)
            | StyleOp::FlexShrink(_)
            | StyleOp::Order(_)
            | StyleOp::GridColsNone
            | StyleOp::GridColsSubgrid
            | StyleOp::GridColsRepeat(_)
            | StyleOp::GridColsResetTracks
            | StyleOp::GridColsPushTrack(_)
            | StyleOp::GridRowsNone
            | StyleOp::GridRowsSubgrid
            | StyleOp::GridRowsRepeat(_)
            | StyleOp::GridRowsResetTracks
            | StyleOp::GridRowsPushTrack(_)
            | StyleOp::GridColStart(_)
            | StyleOp::GridColEnd(_)
            | StyleOp::GridRowStart(_)
            | StyleOp::GridRowEnd(_)
            | StyleOp::GridAutoFlow(_)
            | StyleOp::GridAutoColumns(_)
            | StyleOp::GridAutoRows(_)
            | StyleOp::JustifyContent(_)
            | StyleOp::JustifyItems(_)
            | StyleOp::JustifySelf(_)
            | StyleOp::AlignContent(_)
            | StyleOp::AlignItems(_)
            | StyleOp::AlignSelf(_)
            | StyleOp::Position(_)
            | StyleOp::PosTop(_)
            | StyleOp::PosRight(_)
            | StyleOp::PosBottom(_)
            | StyleOp::PosLeft(_)
            | StyleOp::InsetInlineStart(_)
            | StyleOp::InsetInlineEnd(_)
            | StyleOp::ZIndex(_)
            | StyleOp::BorderWidth { .. }
            | StyleOp::BorderWidthLogical { .. }
            | StyleOp::DivideX(_)
            | StyleOp::DivideY(_)
            | StyleOp::FontSize { .. }
            | StyleOp::LineHeight(_)
            | StyleOp::Zoom(_)
            | StyleOp::ZoomNormal
            | StyleOp::SrOnly(_)
    )
}

/// Computes compact conditional feature bits for a dynamic [`IssStyle`] so parent containers
/// conservatively track conditional `backdrop-filter`, `mix-blend-*`, `z-*`, layout-affecting
/// variants, and `in-hover:`/`in-active:` dependencies.
pub(crate) fn compute_style_cond_flags(style: &IssStyle) -> u8 {
    let mut flags = 0u8;
    for d in style.decls() {
        if d.is_base() {
            continue;
        }
        if d.theme_idx != 0 || style_op_affects_layout(d.op) {
            flags |= COND_LAYOUT;
        }
        match d.op {
            StyleOp::MixBlendMode(m) if m != iss_core::MixBlendMode::Normal => {
                flags |= COND_MIX_BLEND;
            }
            StyleOp::ZIndex(iss_core::ZIndex::Value(v)) if v != 0 => {
                flags |= COND_EXPLICIT_Z;
            }
            StyleOp::BackdropBlur(_)
            | StyleOp::BackdropBrightness(_)
            | StyleOp::BackdropContrast(_)
            | StyleOp::BackdropGrayscale(_)
            | StyleOp::BackdropHueRotate(_)
            | StyleOp::BackdropInvert(_)
            | StyleOp::BackdropOpacity(_)
            | StyleOp::BackdropSaturate(_)
            | StyleOp::BackdropSepia(_) => {
                flags |= COND_BACKDROP_FILTER;
            }
            _ => {}
        }
    }
    if style.has_selector_chains()
        && style.chains().iter().any(|ch| {
            ch.iter().any(|atom| {
                matches!(
                    atom,
                    iss_core::SelectorAtom::InState(
                        iss_core::SimpleState::Hover | iss_core::SimpleState::Active
                    ) | iss_core::SelectorAtom::NotIn(
                        iss_core::SimpleState::Hover | iss_core::SimpleState::Active
                    ) | iss_core::SelectorAtom::InArbitrary(_)
                )
            })
        })
    {
        flags |= COND_IN_HOVER;
    }
    flags
}

/// Reads bottom-up [`SubtreeFlags`] from any known ISS box/container `Tree` node in O(1),
/// recursing across unknown wrapper containers only until a known node or leaf is reached.
pub(crate) fn read_subtree_flags(tree: &Tree) -> SubtreeFlags {
    let inner = unwrap_transparent_scopes(tree);
    if let Some(st) = downcast_box_tree_state(inner) {
        if st.subtree_flags.is_populated() {
            return st.subtree_flags;
        }
        let mut bits = 0u8;
        if st.meta.has_backdrop_filter || (st.cond_flags & COND_BACKDROP_FILTER) != 0 {
            bits |= SubtreeFlags::HAS_BACKDROP_FILTER;
        }
        if st.meta.has_mix_blend || (st.cond_flags & COND_MIX_BLEND) != 0 {
            bits |= SubtreeFlags::HAS_MIX_BLEND;
        }
        if (st.meta.has_position && st.meta.z_explicit && st.meta.z_index != 0)
            || (st.cond_flags & COND_EXPLICIT_Z) != 0
        {
            bits |= SubtreeFlags::HAS_EXPLICIT_Z;
        }
        if (st.cond_flags & COND_LAYOUT) != 0 {
            bits |= SubtreeFlags::HAS_CONDITIONAL_LAYOUT;
        }
        if (st.cond_flags & COND_IN_HOVER) != 0 {
            bits |= SubtreeFlags::HAS_IN_HOVER_DESC;
        }
        if st
            .selector
            .as_deref()
            .is_some_and(|s| s.has_single_pass_hazard)
        {
            bits |= SubtreeFlags::HAS_SINGLE_PASS_HAZARD;
        }
        if let Some(c) = inner.children.first() {
            bits |= read_subtree_flags(c).0 & !SubtreeFlags::POPULATED;
        }
        return SubtreeFlags(bits);
    }
    if let Some(f) = crate::flex_grid::IssFlex::<'static, (), (), ()>::read_subtree_flags(inner) {
        if f.is_populated() {
            return f;
        }
    }
    if let Some(f) = crate::decorators::read_stack_subtree_flags(inner) {
        if f.is_populated() {
            return f;
        }
    }
    if let Some(f) = crate::snap_scroll::read_snap_scroll_subtree_flags(inner) {
        if f.is_populated() {
            return f;
        }
    }
    if inner.children.is_empty() {
        return SubtreeFlags::NONE;
    }
    let mut bits = 0u8;
    for child in &inner.children {
        bits |= read_subtree_flags(child).0 & !SubtreeFlags::POPULATED;
    }
    SubtreeFlags(bits)
}

/// Returns `true` if any conditional declaration on `style` can set `mix-blend-*`, `isolate`,
/// non-zero `z-index`, or any `backdrop-*` filter.
pub(crate) fn style_has_conditional_single_pass_hazard(style: &IssStyle) -> bool {
    style.decls().iter().any(|d| {
        if d.is_base() {
            return false;
        }
        match d.op {
            StyleOp::MixBlendMode(m) => m != iss_core::MixBlendMode::Normal,
            StyleOp::Isolation(iss_core::Isolation::Isolate) => true,
            StyleOp::ZIndex(iss_core::ZIndex::Value(v)) => v != 0,
            StyleOp::BackdropBlur(_)
            | StyleOp::BackdropBrightness(_)
            | StyleOp::BackdropContrast(_)
            | StyleOp::BackdropGrayscale(_)
            | StyleOp::BackdropHueRotate(_)
            | StyleOp::BackdropInvert(_)
            | StyleOp::BackdropOpacity(_)
            | StyleOp::BackdropSaturate(_)
            | StyleOp::BackdropSepia(_) => true,
            _ => false,
        }
    })
}

/// Marker `Tree` tag for static `sr-only` text nodes so parent flex/grid containers detect
/// out-of-flow screen-reader-only children in O(1) without needing `Renderer::Paragraph`.
pub(crate) struct IssSrOnlyTag;

/// Marker `Tree` tag for dynamic [`IssBox`] nodes (storing [`IssBoxTreeState`]) so `*:*` parent
/// containers can distinguish dynamic boxes from static boxes at view-build time in O(1).
pub(crate) struct IssDynamicBoxTag;

/// Active in-flight CSS transition (`transition-*`, `duration-*`, `ease-*`, `delay-*`).
#[derive(Debug, Clone)]
pub(crate) struct ActiveTransition {
    pub(crate) from_style: IssStyle,
    /// Clock anchor set on the first `Event::Window(window::Event::RedrawRequested(now))`
    /// after the transition starts so idle periods before an interaction never snap elapsed time.
    pub(crate) started_at: Option<iced::time::Instant>,
    pub(crate) total_ms: f32,
}

/// Out-of-line CSS transition tracking state stored ONLY on [`IssBox`] nodes whose style
/// configures `transition-*` / `duration-*` (zero allocation and zero overhead otherwise).
#[derive(Debug, Clone)]
pub(crate) struct TransitionState {
    pub(crate) target_style: IssStyle,
    pub(crate) active: Option<ActiveTransition>,
    pub(crate) last_now: Option<iced::time::Instant>,
    /// Base environment key (excluding transition/animation frame epochs) for `target_style`.
    pub(crate) last_env_key: u64,
    /// Monotonic frame epoch bumped whenever active interpolation advances or settles.
    pub(crate) frame_epoch: u64,
}

/// Out-of-line automatic keyframe animation clock stored ONLY on [`IssBox`] nodes whose style
/// configures a live Tailwind keyframe animation (`animate-spin`, `animate-ping`, `animate-pulse`,
/// or `animate-bounce`). Zero allocation and zero overhead for non-animated boxes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AnimationClock {
    pub(crate) preset: iss_core::AnimationPreset,
    /// Anchor timestamp captured on the first `Event::Window(window::Event::RedrawRequested(now))`.
    pub(crate) started_at: Option<iced::time::Instant>,
    /// Most recent `RedrawRequested(now)` timestamp observed by `Widget::update`.
    pub(crate) last_now: Option<iced::time::Instant>,
    /// Monotonic frame epoch bumped whenever elapsed animation time advances.
    pub(crate) frame_epoch: u64,
}

impl AnimationClock {
    #[inline]
    pub(crate) fn elapsed_secs(&self) -> f32 {
        match (self.started_at, self.last_now) {
            (Some(start), Some(now)) => now.saturating_duration_since(start).as_secs_f32(),
            _ => 0.0,
        }
    }
}

/// Out-of-line interactive `resize` drag state stored ONLY on [`IssBox`] nodes whose style
/// configures `resize`, `resize-x`, or `resize-y` (zero allocation otherwise).
#[derive(Debug, Clone, Copy)]
pub(crate) struct ResizeDragState {
    pub(crate) size: Option<Size>,
    pub(crate) dragging: bool,
    pub(crate) grab_origin: iced::Point,
    pub(crate) start_size: Size,
}

/// Cached resolved dynamic box payload reused across `update` -> `mouse_interaction` ->
/// `layout` -> `draw` -> `overlay` with zero `evaluate()` calls and zero heap allocations on hit.
pub(crate) struct CachedResolvedBox {
    pub(crate) env_key: u64,
    pub(crate) theme_guard: crate::theme_scope::ThemeCacheGuard,
    pub(crate) has_pseudos_computed: bool,
    pub(crate) cfg: IssBoxConfig,
    pub(crate) visual_hash: u64,
    pub(crate) is_hidden: bool,
    pub(crate) is_query_container: bool,
    pub(crate) container_name: Option<InlineStr<24>>,
    pub(crate) layout_override: Option<DynamicLayoutOverride>,
    pub(crate) inflow_pseudos: Option<InflowPseudos>,
    pub(crate) abs_pseudos: Option<AbsPseudos>,
    pub(crate) self_states: NodeStateFlags,
    pub(crate) desc_states: NodeStateFlags,
    pub(crate) desc_attrs: Vec<NodeAttr>,
    pub(crate) desc_entries: Vec<iss_core::InheritedDecl>,
    pub(crate) direct_entries: Vec<iss_core::InheritedDecl>,
    pub(crate) suppress_native_child: bool,
    pub(crate) active_animation: Option<iss_core::AnimationPreset>,
}

impl std::fmt::Debug for CachedResolvedBox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CachedResolvedBox")
            .field("env_key", &self.env_key)
            .field("is_hidden", &self.is_hidden)
            .finish()
    }
}

/// Unified `Tree::state` stored by every [`IssBox`] (both static and dynamic).
#[derive(Debug, Clone)]
pub(crate) struct IssBoxTreeState {
    pub(crate) meta: IssItemMeta,
    pub(crate) subtree_flags: SubtreeFlags,
    pub(crate) cond_flags: u8,
    pub(crate) last_rtl: bool,
    #[cfg_attr(not(feature = "wgpu"), allow(dead_code))]
    pub(crate) node_id: u64,
    pub(crate) diff_epoch: u64,
    #[cfg_attr(not(feature = "wgpu"), allow(dead_code))]
    pub(crate) visual_hash: u64,
    pub(crate) live_hover: bool,
    pub(crate) live_pressed: bool,
    pub(crate) live_focused: bool,
    pub(crate) live_focus_visible: bool,
    pub(crate) live_focus_within: bool,
    pub(crate) selector: Option<Box<IssSelectorTreeState>>,
    pub(crate) transition: Option<Box<TransitionState>>,
    pub(crate) animation: Option<Box<AnimationClock>>,
    pub(crate) resize_state: Option<Box<ResizeDragState>>,
    pub(crate) touch_state: Option<Box<crate::interactivity::TouchTrackState>>,
    pub(crate) resolve_cache: RefCell<Option<Rc<CachedResolvedBox>>>,
}

impl IssBoxTreeState {
    #[inline]
    pub(crate) fn new_static(meta: IssItemMeta) -> Self {
        Self {
            meta,
            subtree_flags: SubtreeFlags::NONE,
            cond_flags: 0,
            last_rtl: false,
            node_id: NEXT_BOX_NODE_ID.fetch_add(1, Ordering::Relaxed),
            diff_epoch: 0,
            visual_hash: 0,
            live_hover: false,
            live_pressed: false,
            live_focused: false,
            live_focus_visible: false,
            live_focus_within: false,
            selector: None,
            transition: None,
            animation: None,
            resize_state: None,
            touch_state: None,
            resolve_cache: RefCell::new(None),
        }
    }

    #[inline]
    pub(crate) fn new_dynamic(
        meta: IssItemMeta,
        selector: IssSelectorTreeState,
        cond_flags: u8,
    ) -> Self {
        Self {
            meta,
            subtree_flags: SubtreeFlags::NONE,
            cond_flags,
            last_rtl: false,
            node_id: NEXT_BOX_NODE_ID.fetch_add(1, Ordering::Relaxed),
            diff_epoch: 0,
            visual_hash: 0,
            live_hover: false,
            live_pressed: false,
            live_focused: false,
            live_focus_visible: false,
            live_focus_within: false,
            selector: Some(Box::new(selector)),
            transition: None,
            animation: None,
            resize_state: None,
            touch_state: None,
            resolve_cache: RefCell::new(None),
        }
    }

    /// Aggregates bottom-up [`SubtreeFlags`] from `self.meta`, `self.cond_flags`, `self.selector`, and `children[0]`.
    #[inline]
    pub(crate) fn compute_subtree_flags(&self, children: &[Tree]) -> SubtreeFlags {
        let mut bits = SubtreeFlags::POPULATED;
        if self.meta.has_backdrop_filter || (self.cond_flags & COND_BACKDROP_FILTER) != 0 {
            bits |= SubtreeFlags::HAS_BACKDROP_FILTER;
        }
        if self.meta.has_mix_blend || (self.cond_flags & COND_MIX_BLEND) != 0 {
            bits |= SubtreeFlags::HAS_MIX_BLEND;
        }
        if (self.meta.has_position && self.meta.z_explicit && self.meta.z_index != 0)
            || (self.cond_flags & COND_EXPLICIT_Z) != 0
        {
            bits |= SubtreeFlags::HAS_EXPLICIT_Z;
        }
        if (self.cond_flags & COND_LAYOUT) != 0 {
            bits |= SubtreeFlags::HAS_CONDITIONAL_LAYOUT;
        }
        if (self.cond_flags & COND_IN_HOVER) != 0 {
            bits |= SubtreeFlags::HAS_IN_HOVER_DESC;
        }
        if self
            .selector
            .as_deref()
            .is_some_and(|s| s.has_single_pass_hazard)
        {
            bits |= SubtreeFlags::HAS_SINGLE_PASS_HAZARD;
        }
        if let Some(c) = children.first() {
            bits |= read_subtree_flags(c).0 & !SubtreeFlags::POPULATED;
        }
        SubtreeFlags(bits)
    }

    /// Fast-path clock advance for an active transition when `env_key == tr.last_env_key`
    /// (skips cloning `effective` and skips `styles_semantically_equal`).
    pub(crate) fn advance_active_transition(
        &mut self,
        redraw_now: Option<iced::time::Instant>,
    ) -> bool {
        let Some(tr) = self.transition.as_deref_mut() else {
            return false;
        };
        let Some(now) = redraw_now else {
            return tr.active.is_some();
        };
        tr.last_now = Some(now);
        if let Some(ref mut act) = tr.active {
            let started = *act.started_at.get_or_insert(now);
            let elapsed_ms = now.saturating_duration_since(started).as_secs_f32() * 1000.0;
            tr.frame_epoch = tr.frame_epoch.wrapping_add(1);
            if elapsed_ms < act.total_ms {
                return true;
            }
            tr.active = None;
        }
        false
    }

    /// Reconciles live CSS transition state against the newly resolved target `IssStyle` and
    /// optional `RedrawRequested(now)` timestamp.
    ///
    /// Returns `true` when another frame must be requested (`RedrawRequest::NextFrame`);
    /// returns `false` once settled so idle widgets consume `0%` CPU.
    pub(crate) fn reconcile_transition(
        &mut self,
        next_target: IssStyle,
        env_key: u64,
        redraw_now: Option<iced::time::Instant>,
    ) -> bool {
        let tr = match self.transition.as_deref_mut() {
            Some(tr) => tr,
            None => {
                self.transition = Some(Box::new(TransitionState {
                    target_style: next_target,
                    active: None,
                    last_now: redraw_now,
                    last_env_key: env_key,
                    frame_epoch: 0,
                }));
                return false;
            }
        };

        let mut need_redraw = false;

        if tr.last_env_key != env_key {
            tr.last_env_key = env_key;
            if tr.target_style != next_target {
                let from_style = if let Some(ref act) = tr.active {
                    let cur_elapsed = match (act.started_at, redraw_now.or(tr.last_now)) {
                        (Some(s), Some(n)) => n.saturating_duration_since(s).as_secs_f32() * 1000.0,
                        _ => 0.0,
                    };
                    crate::animations::interpolate_styles(
                        &act.from_style,
                        &tr.target_style,
                        cur_elapsed,
                    )
                } else {
                    tr.target_style.clone()
                };
                let total_ms = crate::animations::transition_total_ms(
                    &from_style.as_style_ref(),
                    &next_target.as_style_ref(),
                );
                tr.target_style = next_target;
                tr.frame_epoch = tr.frame_epoch.wrapping_add(1);
                if total_ms > 0.0 {
                    tr.active = Some(ActiveTransition {
                        from_style,
                        started_at: redraw_now,
                        total_ms,
                    });
                    need_redraw = true;
                } else {
                    tr.active = None;
                }
            }
        }

        if let Some(now) = redraw_now {
            tr.last_now = Some(now);
            if let Some(ref mut act) = tr.active {
                let started = *act.started_at.get_or_insert(now);
                let elapsed_ms = now.saturating_duration_since(started).as_secs_f32() * 1000.0;
                tr.frame_epoch = tr.frame_epoch.wrapping_add(1);
                if elapsed_ms < act.total_ms {
                    need_redraw = true;
                } else {
                    tr.active = None;
                }
            }
        }

        need_redraw
    }

    /// Reconciles live Tailwind keyframe animation playback (`animate-spin`, `animate-ping`,
    /// `animate-pulse`, `animate-bounce`) against the newly resolved `active_preset` and optional
    /// `RedrawRequested(now)` timestamp.
    ///
    /// Returns `true` when another frame must be requested (`RedrawRequest::NextFrame`);
    /// returns `false` when `active_preset` is `None` (e.g. `animate-none`,
    /// `motion-reduce:animate-none`, or inactive hover variant) so idle widgets consume `0%` CPU.
    pub(crate) fn reconcile_animation(
        &mut self,
        active_preset: Option<iss_core::AnimationPreset>,
        redraw_now: Option<iced::time::Instant>,
    ) -> bool {
        let Some(preset) = active_preset else {
            self.animation = None;
            return false;
        };

        match self.animation.as_deref_mut() {
            Some(clock) if clock.preset == preset => {
                if let Some(now) = redraw_now {
                    clock.started_at.get_or_insert(now);
                    if clock.last_now != Some(now) {
                        clock.last_now = Some(now);
                        clock.frame_epoch = clock.frame_epoch.wrapping_add(1);
                    }
                }
            }
            _ => {
                self.animation = Some(Box::new(AnimationClock {
                    preset,
                    started_at: redraw_now,
                    last_now: redraw_now,
                    frame_epoch: 1,
                }));
            }
        }
        true
    }

    /// Effective self states for passes without a live cursor (`layout`, `operate`, `overlay`,
    /// peer/ancestor snapshots).
    #[inline]
    pub(crate) fn effective_self_states(&self) -> NodeStateFlags {
        let mut s = match &self.selector {
            Some(sel) => {
                let mut base = sel.forced_states;
                if sel.is_empty {
                    base = base.union(NodeStateFlags::EMPTY);
                }
                base
            }
            None => NodeStateFlags::NONE,
        };
        if self.live_hover {
            s = s.union(NodeStateFlags::HOVER);
        }
        if self.live_pressed {
            s = s.union(NodeStateFlags::ACTIVE);
        }
        if self.live_focused {
            s = s.union(NodeStateFlags::FOCUS);
        }
        if self.live_focus_visible {
            s = s.union(NodeStateFlags::FOCUS_VISIBLE);
        }
        if self.live_focus_within {
            s = s.union(NodeStateFlags::FOCUS_WITHIN);
        }
        s
    }

    /// Effective self states for live cursor passes (`draw`, `mouse_interaction`).
    ///
    /// Uses `cursor_over` directly instead of OR'ing stale `self.live_hover` so hover visuals
    /// never stick after mouse-out or window exit.
    #[inline]
    pub(crate) fn effective_self_states_for_draw(&self, cursor_over: bool) -> NodeStateFlags {
        let mut s = match &self.selector {
            Some(sel) => {
                let mut base = sel.forced_states;
                if sel.is_empty {
                    base = base.union(NodeStateFlags::EMPTY);
                }
                base
            }
            None => NodeStateFlags::NONE,
        };
        if cursor_over {
            s = s.union(NodeStateFlags::HOVER);
        }
        if self.live_pressed {
            s = s.union(NodeStateFlags::ACTIVE);
        }
        if self.live_focused {
            s = s.union(NodeStateFlags::FOCUS);
        }
        if self.live_focus_visible {
            s = s.union(NodeStateFlags::FOCUS_VISIBLE);
        }
        if self.live_focus_within {
            s = s.union(NodeStateFlags::FOCUS_WITHIN);
        }
        s
    }

    #[inline]
    pub(crate) fn attrs_slice(&self) -> &[NodeAttr] {
        self.selector
            .as_deref()
            .map_or(&[], IssSelectorTreeState::attrs_slice)
    }

    #[inline]
    pub(crate) fn markers(&self) -> SelectorMarkers {
        self.selector
            .as_deref()
            .map_or(SelectorMarkers::EMPTY, |s| s.markers)
    }
}

/// Unwraps transparent zero-visual scope wrappers (`IssThemeScope`, `IssDirScope`,
/// `IssThemeProvider`) to reach the underlying child tree node.
#[inline]
pub(crate) fn unwrap_transparent_scopes(mut tree: &Tree) -> &Tree {
    let scope_tag = tree::Tag::of::<crate::theme_scope::IssTransparentScopeTag>();
    while tree.tag == scope_tag {
        if let Some(inner) = tree.children.first() {
            tree = inner;
        } else {
            break;
        }
    }
    tree
}

/// Returns the [`IssBoxTreeState`] of an [`IssBox`] node (static or dynamic), if applicable.
#[inline]
pub(crate) fn downcast_box_tree_state(tree: &Tree) -> Option<&IssBoxTreeState> {
    if tree.tag == tree::Tag::of::<IssBoxTreeState>()
        || tree.tag == tree::Tag::of::<IssDynamicBoxTag>()
    {
        Some(tree.state.downcast_ref::<IssBoxTreeState>())
    } else {
        None
    }
}

/// Shared helper reading [`IssItemMeta`] from any child tree while transparently unwrapping
/// scope wrappers (`dark_scope`, `light_scope`, `theme_provider`, `dir_rtl`, `dir_ltr`).
#[inline]
pub(crate) fn read_iss_item_meta(tree: &Tree) -> Option<IssItemMeta> {
    let inner = unwrap_transparent_scopes(tree);
    downcast_box_tree_state(inner).map(|st| st.meta)
}

/// Returns `true` when `tree` (unwrapping transparent scopes) represents an active `sr-only`
/// element (`position: absolute; width: 1px; height: 1px;`), which flex/grid parents lay out
/// out-of-flow with zero gap and zero track contribution while keeping it traversable.
#[inline]
pub(crate) fn is_sr_only_tree(tree: &Tree) -> bool {
    let inner = unwrap_transparent_scopes(tree);
    if inner.tag == tree::Tag::of::<IssSrOnlyTag>() {
        return true;
    }
    downcast_box_tree_state(inner).is_some_and(|st| st.meta.is_sr_only)
}

/// Returns `true` if `tree` (unwrapping transparent theme/dir scopes) represents a block-level
/// auto-width column container (`col_tw` / `flex_col_tw` without explicit `w-*`, `w-fit`, or
/// `inline-flex`) that fills a definite-width enclosing block container per CSS block layout
/// while shrinking cleanly inside `row_tw` siblings.
#[inline]
pub(crate) fn is_block_auto_width_child(tree: &Tree) -> bool {
    let inner = unwrap_transparent_scopes(tree);
    if inner.tag == tree::Tag::of::<crate::flex_grid::IssBlockFlexTag>() {
        return true;
    }
    if let Some(st) = downcast_box_tree_state(inner) {
        return st.meta.block_auto_width;
    }
    false
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PosMode {
    None,
    Relative,
    Absolute,
    Sticky,
    Fixed,
}

/// Out-of-line storage for rare string fields on [`IssBoxConfig`].
///
/// Bundling these into a single `Option<Box<IssBoxExtras>>` keeps `IssBoxConfig`
/// compact and reduces `Drop` glue to a single null check on the common path.
pub(crate) struct IssBoxExtras {
    pub(crate) transform_arbitrary: Option<String>,
    pub(crate) bg_arbitrary_image: Option<String>,
    pub(crate) cursor_custom: Option<String>,
    pub(crate) custom_vars_theme: Option<std::sync::Arc<iss_core::IssTheme>>,
    pub(crate) custom_mask_specs:
        Option<std::sync::Arc<[iss_core::values::PaintImageSpec<iss_core::storage::OwnedStorage>]>>,
    pub(crate) clip_path: Option<iss_core::values::ClipShape>,
}

impl IssBoxExtras {
    #[inline]
    pub(crate) fn pack(
        transform_arbitrary: Option<String>,
        bg_arbitrary_image: Option<String>,
        cursor_custom: Option<String>,
        custom_vars_theme: Option<std::sync::Arc<iss_core::IssTheme>>,
        custom_mask_specs: Option<
            std::sync::Arc<[iss_core::values::PaintImageSpec<iss_core::storage::OwnedStorage>]>,
        >,
        clip_path: Option<iss_core::values::ClipShape>,
    ) -> Option<Box<Self>> {
        let clip_path = clip_path.filter(|c| !c.is_none());
        if transform_arbitrary.is_none()
            && bg_arbitrary_image.is_none()
            && cursor_custom.is_none()
            && custom_vars_theme.is_none()
            && custom_mask_specs.is_none()
            && clip_path.is_none()
        {
            None
        } else {
            Some(Box::new(Self {
                transform_arbitrary,
                bg_arbitrary_image,
                cursor_custom,
                custom_vars_theme,
                custom_mask_specs,
                clip_path,
            }))
        }
    }
}

/// Complete configuration for one unified [`IssBox`] widget.
pub(crate) struct IssBoxConfig {
    // Surface box
    pub(crate) width: Length,
    pub(crate) height: Length,
    pub(crate) max_width: f32,
    pub(crate) max_height: f32,
    pub(crate) border_pad: Padding,
    pub(crate) user_pad: Padding,
    pub(crate) align_x: Option<alignment::Horizontal>,
    pub(crate) align_y: Option<alignment::Vertical>,
    pub(crate) content_is_layout_delegate: bool,
    pub(crate) is_explicit_row_flex: bool,
    pub(crate) background: Option<Color>,
    pub(crate) bg_is_current: bool,
    pub(crate) cold_bg: Option<ColdBackground>,
    pub(crate) cold_effects: Option<ColdEffects>,
    pub(crate) cold_filters: Option<ColdFilters>,
    pub(crate) filter_chain: iss_core::values::FilterChain,
    pub(crate) backdrop_filter_chain: iss_core::values::FilterChain,
    pub(crate) cold_transforms: Option<ColdTransforms>,
    pub(crate) shadow_preset: Option<ShadowPreset>,
    pub(crate) opacity: f32,
    pub(crate) border_widths: [f32; 4],
    pub(crate) border_colors: [Option<Color>; 4],
    pub(crate) border_style: BorderStyle,
    pub(crate) border_radius: AuthoredCorners,
    pub(crate) shadow: Shadow,
    pub(crate) text_color: Option<Color>,
    pub(crate) line_height: Option<iss_core::LineHeight>,

    // Outline (`outline-*` / `outline-offset-*`), `None` color means `currentColor`
    pub(crate) outline: Option<(f32, OutlineStyle, Option<Color>, f32)>,

    // Clipping / Overflow / Scroll
    pub(crate) is_scrollable: bool,
    pub(crate) is_clipped: bool,
    pub(crate) clip_x: bool,
    pub(crate) clip_y: bool,
    pub(crate) clip_rounded: bool,
    pub(crate) allow_overflow_x: bool,
    pub(crate) allow_overflow_y: bool,
    pub(crate) overscroll_x: Option<OverscrollBehavior>,
    pub(crate) overscroll_y: Option<OverscrollBehavior>,

    // Sizing / Aspect ratio constraints
    pub(crate) aspect_ratio: Option<f32>,
    pub(crate) needs_sized: bool,
    pub(crate) style_width: Option<IssLength>,
    pub(crate) style_height: Option<IssLength>,
    pub(crate) min_width: Option<IssLength>,
    pub(crate) max_width_len: Option<IssLength>,
    pub(crate) min_height: Option<IssLength>,
    pub(crate) max_height_len: Option<IssLength>,
    pub(crate) content_extra: Size,
    pub(crate) flex_grow: bool,
    pub(crate) is_flex_1: bool,
    pub(crate) abs_stretch_x: bool,
    pub(crate) abs_stretch_y: bool,

    // Ring, Inset Ring & Visibility (`None` color means `currentColor`)
    pub(crate) ring_width: f32,
    pub(crate) ring_color: Option<Color>,
    pub(crate) ring_inset: bool,
    pub(crate) inset_ring_width: f32,
    pub(crate) inset_ring_color: Option<Color>,
    pub(crate) visibility: Visibility,
    /// Tailwind `sr-only`: 1x1 clipped focusable/accessible box (`clip-path: inset(50%)`).
    pub(crate) sr_only: bool,
    /// CSS `display: contents`: pass-through child without painting box chrome or insets.
    pub(crate) is_contents: bool,

    // Outer Margin
    pub(crate) margin: [f32; 4],
    pub(crate) has_margin: bool,
    pub(crate) margin_auto_mask: u8,

    // Positioning
    pub(crate) pos_mode: PosMode,
    pub(crate) pos_top: Option<IssOffset>,
    pub(crate) pos_right: Option<IssOffset>,
    pub(crate) pos_bottom: Option<IssOffset>,
    pub(crate) pos_left: Option<IssOffset>,

    // Section 13 & 14: Interactivity (#165 cursor, #167 pointer-events, #168 resize,
    // #178 touch-action, #179 user-select, #180 will-change, #184 forced-color-adjust)
    pub(crate) cursor: Option<Cursor>,
    pub(crate) pointer_events: Option<PointerEvents>,
    pub(crate) resize: Option<Resize>,
    pub(crate) touch_action: TouchAction,
    pub(crate) user_select: Option<UserSelect>,
    pub(crate) will_change: Option<WillChange>,
    pub(crate) forced_color_adjust: Option<ForcedColorAdjust>,
    pub(crate) extras: Option<Box<IssBoxExtras>>,

    // Unified child metadata for parent containers
    pub(crate) meta: IssItemMeta,
}

impl IssBoxConfig {
    #[inline]
    pub(super) fn transform_arbitrary(&self) -> Option<&str> {
        self.extras
            .as_deref()
            .and_then(|e| e.transform_arbitrary.as_deref())
    }

    #[inline]
    pub(super) fn bg_arbitrary_image(&self) -> Option<&str> {
        self.extras
            .as_deref()
            .and_then(|e| e.bg_arbitrary_image.as_deref())
    }

    #[inline]
    pub(super) fn custom_vars_theme(&self) -> Option<std::sync::Arc<iss_core::IssTheme>> {
        self.extras
            .as_deref()
            .and_then(|e| e.custom_vars_theme.as_ref().map(std::sync::Arc::clone))
    }

    #[inline]
    pub(super) fn custom_mask_specs(
        &self,
    ) -> Option<&[iss_core::values::PaintImageSpec<iss_core::storage::OwnedStorage>]> {
        self.extras
            .as_deref()
            .and_then(|e| e.custom_mask_specs.as_deref())
    }

    #[inline]
    pub(super) fn has_active_mask(&self) -> bool {
        self.cold_effects
            .as_ref()
            .is_some_and(ColdEffects::has_active_mask)
            || self.custom_mask_specs().is_some_and(|s| !s.is_empty())
    }

    #[inline]
    pub(super) fn clip_path(&self) -> Option<&iss_core::values::ClipShape> {
        self.extras
            .as_deref()
            .and_then(|e| e.clip_path.as_ref())
            .filter(|c| !c.is_none())
    }

    #[cfg(feature = "wgpu")]
    #[inline]
    pub(super) fn has_active_clip_path(&self) -> bool {
        self.clip_path().is_some()
    }

    /// Computes dynamic offscreen capture padding around `bounds` for transformed subtrees so
    /// outer shadows (`shadow-2xl`), outer rings (`ring-8`), outlines (`outline-*` +
    /// `outline-offset-*`), and outer filter bleeds (`blur-*` / `drop-shadow-*`) never clip at
    /// the capture edge on either `wgpu` or `tiny-skia`.
    ///
    /// Stays at `4.0` logical px when none of those outer effects are present (zero extra
    /// texture memory on normal transforms) and clamps safely to `128.0` logical px.
    pub(super) fn transform_capture_pad(&self) -> f32 {
        let mut pad = 4.0f32;
        if let Some(sp) = self.shadow_preset {
            match sp {
                ShadowPreset::None => {}
                ShadowPreset::Custom => {
                    if let Some(e) = self.cold_effects.as_ref() {
                        let cs = e.outer_shadow_custom;
                        let ext = cs.blur() * 1.5
                            + cs.spread().max(0.0)
                            + cs.dx().abs().max(cs.dy().abs())
                            + 4.0;
                        pad = pad.max(ext);
                    }
                }
                p => {
                    for &(dx, dy, blur, spread, _) in p.layers() {
                        let ext = blur * 1.5
                            + spread.max(0.0)
                            + dx.abs().max(dy.abs())
                            + 4.0;
                        pad = pad.max(ext);
                    }
                }
            }
        }
        if self.shadow.blur_radius > 0.0 || self.shadow.color.a > 0.0 {
            let ext = self.shadow.blur_radius * 1.5
                + self.shadow.offset.x.abs().max(self.shadow.offset.y.abs())
                + 4.0;
            pad = pad.max(ext);
        }
        if self.ring_width > 0.0 && !self.ring_inset {
            pad = pad.max(self.ring_width + 4.0);
        }
        if let Some((ow, ost, _, oo)) = self.outline {
            if ow > 0.0 && ost != OutlineStyle::None {
                pad = pad.max(ow + oo.max(0.0) + 4.0);
            }
        }
        if let Some(f) = self.cold_filters.as_ref() {
            if let Some(b) = f.blur() {
                pad = pad.max((b * 3.0).ceil() + 4.0);
            }
            if let Some(p) = f.drop_shadow() {
                match p {
                    iss_core::DropShadowPreset::None => {}
                    iss_core::DropShadowPreset::Custom => {
                        let cs = f.drop_shadow_custom;
                        pad = pad.max(
                            (cs.blur() * 3.0).ceil()
                                + cs.dx().abs().max(cs.dy().abs()).ceil()
                                + 4.0,
                        );
                    }
                    preset => {
                        if let Some((dx, dy, blur, _)) = preset.layer() {
                            pad = pad.max(
                                (blur * 3.0).ceil()
                                    + dx.abs().max(dy.abs()).ceil()
                                    + 4.0,
                            );
                        }
                    }
                }
            }
        }
        pad.ceil().clamp(4.0, 128.0)
    }

    /// Computes a zero-allocation deterministic FNV-1a visual fingerprint of this box's
    /// rendered appearance for GPU offscreen subtree caching.
    pub(crate) fn visual_hash(
        &self,
        include_transform: bool,
        include_opacity: bool,
        include_filters: bool,
    ) -> u64 {
        use std::fmt::Write as _;

        struct Fnv(u64);
        impl Fnv {
            #[inline]
            fn u64(&mut self, v: u64) {
                self.0 ^= v;
                self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
            }
            #[inline]
            fn f32(&mut self, v: f32) {
                self.u64(u64::from(v.to_bits()));
            }
            #[inline]
            fn color(&mut self, c: Color) {
                self.f32(c.r);
                self.f32(c.g);
                self.f32(c.b);
                self.f32(c.a);
            }
        }
        impl std::fmt::Write for Fnv {
            fn write_str(&mut self, s: &str) -> std::fmt::Result {
                for &b in s.as_bytes() {
                    self.0 ^= u64::from(b);
                    self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
                }
                Ok(())
            }
        }

        let mut h = Fnv(0xcbf2_9ce4_8422_2325);
        if let Some(bg) = self.background {
            h.u64(1);
            h.color(bg);
        } else if self.bg_is_current {
            h.u64(2);
        } else {
            h.u64(0);
        }
        if include_opacity {
            h.f32(self.opacity);
        }
        for w in self.border_widths {
            h.f32(w);
        }
        for c in self.border_colors {
            match c {
                Some(col) => {
                    h.u64(1);
                    h.color(col);
                }
                None => h.u64(0),
            }
        }
        h.u64(self.border_style as u64);
        for r in self.border_radius.as_authored_raw() {
            h.f32(r);
        }
        h.color(self.shadow.color);
        h.f32(self.shadow.offset.x);
        h.f32(self.shadow.offset.y);
        h.f32(self.shadow.blur_radius);
        if let Some(sp) = self.shadow_preset {
            h.u64(sp as u64 + 1);
        }
        if let Some(tc) = self.text_color {
            h.u64(1);
            h.color(tc);
        }
        if let Some((ow, os, oc, oo)) = self.outline {
            h.u64(1);
            h.f32(ow);
            h.u64(os as u64);
            match oc {
                Some(col) => {
                    h.u64(1);
                    h.color(col);
                }
                None => h.u64(0),
            }
            h.f32(oo);
        }
        h.f32(self.ring_width);
        match self.ring_color {
            Some(rc) => {
                h.u64(1);
                h.color(rc);
            }
            None => h.u64(0),
        }
        h.u64(u64::from(self.ring_inset));
        h.u64(u64::from(self.sr_only) | (u64::from(self.is_contents) << 1));
        h.f32(self.inset_ring_width);
        if let Some(irc) = self.inset_ring_color {
            h.color(irc);
        }
        h.u64(self.visibility as u64);
        h.u64(
            u64::from(self.is_clipped)
                | (u64::from(self.clip_x) << 1)
                | (u64::from(self.clip_y) << 2)
                | (u64::from(self.clip_rounded) << 3)
                | (u64::from(self.meta.isolated) << 4),
        );
        if let Some(fca) = self.forced_color_adjust {
            h.u64(fca as u64 + 1);
        }
        if let Some(ref bg) = self.cold_bg {
            h.u64(crate::backgrounds::hash_cold_bg(bg));
        }
        let mix_shadow = |h: &mut Fnv, s: &iss_core::CompactShadow| {
            h.u64(
                u64::from(s.dx_q as u16)
                    | (u64::from(s.dy_q as u16) << 16)
                    | (u64::from(s.blur_q as u16) << 32)
                    | (u64::from(s.spread_q as u16) << 48),
            );
            h.u64(
                u64::from(s.color.r)
                    | (u64::from(s.color.g) << 8)
                    | (u64::from(s.color.b) << 16)
                    | (u64::from(s.color.a) << 24),
            );
        };
        let mix_iss_color = |h: &mut Fnv, c: iss_core::IssColor| {
            h.u64(
                u64::from(c.r)
                    | (u64::from(c.g) << 8)
                    | (u64::from(c.b) << 16)
                    | (u64::from(c.a) << 24),
            );
        };
        if let Some(ref eff) = self.cold_effects {
            h.u64(u64::from(eff.packed_meta[0]) | (u64::from(eff.packed_meta[1]) << 32));
            mix_shadow(&mut h, &eff.outer_shadow_custom);
            mix_shadow(&mut h, &eff.inset_shadow_custom);
            mix_shadow(&mut h, &eff.text_shadow_custom);
            for &[a, b] in &eff.mask_stop_pos {
                h.u64(u64::from(a as u16) | (u64::from(b as u16) << 16));
            }
            h.u64(
                u64::from(eff.inset_ring_width_q)
                    | (u64::from(eff.shadow_flags) << 16)
                    | (u64::from(eff.shadow_alpha_q) << 32)
                    | (u64::from(eff.inset_shadow_alpha_q) << 48),
            );
            h.u64(
                u64::from(eff.text_shadow_alpha_q)
                    | (u64::from(eff.mask_flags) << 16)
                    | (u64::from(eff.mask_stop_units) << 32)
                    | (u64::from(eff.mask_stop_color_set) << 48),
            );
            h.u64(
                u64::from(eff.mask_linear_angle_q as u16)
                    | (u64::from(eff.mask_conic_angle_q as u16) << 16)
                    | (u64::from(eff.mask_pos_x_q as u16) << 32)
                    | (u64::from(eff.mask_pos_y_q as u16) << 48),
            );
            h.u64(
                u64::from(eff.mask_size_x_q as u16)
                    | (u64::from(eff.mask_size_y_q as u16) << 16)
                    | (u64::from(eff.mask_radial_at_x_q as u16) << 32)
                    | (u64::from(eff.mask_radial_at_y_q as u16) << 48),
            );
            mix_iss_color(&mut h, eff.shadow_color_raw);
            mix_iss_color(&mut h, eff.inset_shadow_color_raw);
            mix_iss_color(&mut h, eff.inset_ring_color_raw);
            mix_iss_color(&mut h, eff.text_shadow_color_raw);
            mix_iss_color(&mut h, eff.mask_from_color);
            mix_iss_color(&mut h, eff.mask_to_color);
        }
        if include_filters {
            if let Some(ref flt) = self.cold_filters {
                h.u64(u64::from(flt.filter_flags) | (u64::from(flt.backdrop_flags) << 32));
                mix_shadow(&mut h, &flt.drop_shadow_custom);
                mix_iss_color(&mut h, flt.drop_shadow_color_raw);
                h.u64(
                    u64::from(flt.drop_shadow_alpha_q)
                        | (u64::from(flt.blur_q) << 16)
                        | (u64::from(flt.brightness_q) << 32)
                        | (u64::from(flt.contrast_q) << 48),
                );
                h.u64(
                    u64::from(flt.grayscale_q)
                        | (u64::from(flt.hue_rotate_q as u16) << 16)
                        | (u64::from(flt.invert_q) << 32)
                        | (u64::from(flt.saturate_q) << 48),
                );
                h.u64(
                    u64::from(flt.sepia_q)
                        | (u64::from(flt.backdrop_blur_q) << 16)
                        | (u64::from(flt.backdrop_brightness_q) << 32)
                        | (u64::from(flt.backdrop_contrast_q) << 48),
                );
                h.u64(
                    u64::from(flt.backdrop_grayscale_q)
                        | (u64::from(flt.backdrop_hue_rotate_q as u16) << 16)
                        | (u64::from(flt.backdrop_invert_q) << 32)
                        | (u64::from(flt.backdrop_opacity_q) << 48),
                );
                h.u64(u64::from(flt.backdrop_saturate_q) | (u64::from(flt.backdrop_sepia_q) << 16));
            }
        } else if let Some(ref flt) = self.cold_filters {
            // Even when outer element filters are excluded, preserve backdrop-filter hash!
            h.u64(u64::from(flt.backdrop_flags));
        }
        if include_transform {
            if let Some(ref tr) = self.cold_transforms {
                h.u64(u64::from(tr.flags) | (u64::from(tr.flags2) << 32));
                h.f32(tr.translate_x);
                h.f32(tr.translate_y);
                h.f32(tr.translate_z);
                h.f32(tr.origin_x);
                h.f32(tr.origin_y);
                h.f32(tr.persp_origin_x);
                h.f32(tr.persp_origin_y);
                h.u64(
                    u64::from(tr.rotate_q as u16)
                        | (u64::from(tr.rotate_x_q as u16) << 16)
                        | (u64::from(tr.rotate_y_q as u16) << 32)
                        | (u64::from(tr.rotate_z_q as u16) << 48),
                );
                h.u64(
                    u64::from(tr.scale_x_q as u16)
                        | (u64::from(tr.scale_y_q as u16) << 16)
                        | (u64::from(tr.scale_z_q as u16) << 32)
                        | (u64::from(tr.skew_x_q as u16) << 48),
                );
                h.u64(
                    u64::from(tr.skew_y_q as u16)
                        | (u64::from(tr.origin_z_q as u16) << 16)
                        | (u64::from(tr.perspective_q) << 32)
                        | (u64::from(tr.zoom_q) << 48),
                );
            }
            if let Some(raw) = self.transform_arbitrary() {
                let _ = h.write_str(raw);
            }
        }
        if let Some(cp) = self.clip_path() {
            let dbg_s = format!("{cp:?}");
            h.u64(0xC11F_5AFE);
            let _ = h.write_str(&dbg_s);
        }
        if let Some(img) = self.bg_arbitrary_image() {
            let _ = h.write_str(img);
        }
        h.0
    }

    /// Returns the interactive drag grip rect for `resize`, `resize-x`, or `resize-y`,
    /// or `None` when `resize` is unset or `resize-none`.
    #[inline]
    pub(crate) fn resize_grip_rect(bounds: Rectangle, mode: Resize) -> Option<Rectangle> {
        let grip = 12.0_f32;
        match mode {
            Resize::None => None,
            Resize::Both => {
                let w = grip.min(bounds.width);
                let h = grip.min(bounds.height);
                Some(Rectangle {
                    x: bounds.x + bounds.width - w,
                    y: bounds.y + bounds.height - h,
                    width: w,
                    height: h,
                })
            }
            Resize::Horizontal => {
                let w = grip.min(bounds.width);
                Some(Rectangle {
                    x: bounds.x + bounds.width - w,
                    y: bounds.y,
                    width: w,
                    height: bounds.height,
                })
            }
            Resize::Vertical => {
                let h = grip.min(bounds.height);
                Some(Rectangle {
                    x: bounds.x,
                    y: bounds.y + bounds.height - h,
                    width: bounds.width,
                    height: h,
                })
            }
        }
    }

    /// Returns the mouse interaction cursor for an active `resize` mode.
    #[inline]
    pub(crate) fn resize_interaction(mode: Resize) -> mouse::Interaction {
        match mode {
            Resize::Both => mouse::Interaction::ResizingDiagonallyDown,
            Resize::Horizontal => mouse::Interaction::ResizingHorizontally,
            Resize::Vertical => mouse::Interaction::ResizingVertically,
            Resize::None => mouse::Interaction::None,
        }
    }

    /// Computes live visual/hit-test translation for `position: sticky` (clamped inside the
    /// active scroll container bounds) and `position: fixed` (anchored to the viewport across
    /// scroll offsets). Returns `None` when zero shift is active.
    #[inline]
    pub(crate) fn active_sticky_or_fixed_shift(&self, surface_bounds: Rectangle) -> Option<Vector> {
        match self.pos_mode {
            PosMode::Sticky => {
                let sc = crate::snap_scroll::current_scroll_context()?;
                let mut dx = 0.0_f32;
                let mut dy = 0.0_f32;
                if let Some(top_px) = self.pos_top.and_then(|o| o.resolve(sc.viewport.height)) {
                    let min_y = sc.viewport.y + sc.scroll_offset.y + top_px;
                    let max_y = (sc.content_bounds.y + sc.content_bounds.height
                        - surface_bounds.height)
                        .max(surface_bounds.y);
                    let clamped_y = surface_bounds.y.max(min_y).min(max_y);
                    dy = clamped_y - surface_bounds.y;
                } else if let Some(bot_px) =
                    self.pos_bottom.and_then(|o| o.resolve(sc.viewport.height))
                {
                    let max_y = sc.viewport.y + sc.viewport.height + sc.scroll_offset.y
                        - bot_px
                        - surface_bounds.height;
                    let min_y = sc.content_bounds.y.min(surface_bounds.y);
                    let clamped_y = surface_bounds.y.min(max_y).max(min_y);
                    dy = clamped_y - surface_bounds.y;
                }
                if let Some(left_px) = self.pos_left.and_then(|o| o.resolve(sc.viewport.width)) {
                    let min_x = sc.viewport.x + sc.scroll_offset.x + left_px;
                    let max_x = (sc.content_bounds.x + sc.content_bounds.width
                        - surface_bounds.width)
                        .max(surface_bounds.x);
                    let clamped_x = surface_bounds.x.max(min_x).min(max_x);
                    dx = clamped_x - surface_bounds.x;
                } else if let Some(right_px) =
                    self.pos_right.and_then(|o| o.resolve(sc.viewport.width))
                {
                    let max_x = sc.viewport.x + sc.viewport.width + sc.scroll_offset.x
                        - right_px
                        - surface_bounds.width;
                    let min_x = sc.content_bounds.x.min(surface_bounds.x);
                    let clamped_x = surface_bounds.x.min(max_x).max(min_x);
                    dx = clamped_x - surface_bounds.x;
                }
                if dx.abs() > 0.01 || dy.abs() > 0.01 {
                    Some(Vector::new(dx, dy))
                } else {
                    None
                }
            }
            PosMode::Fixed => {
                let sc = crate::snap_scroll::current_scroll_context()?;
                if sc.scroll_offset.x.abs() > 0.01 || sc.scroll_offset.y.abs() > 0.01 {
                    Some(sc.scroll_offset)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    #[inline]
    pub(crate) fn cursor_custom(&self) -> Option<&str> {
        self.extras
            .as_deref()
            .and_then(|e| e.cursor_custom.as_deref())
    }

    #[inline]
    pub(crate) fn active_zoom(&self) -> Option<f32> {
        let z = self
            .cold_transforms
            .as_ref()
            .and_then(ColdTransforms::zoom)?;
        if (z - 1.0).abs() > 1e-4 {
            Some(z)
        } else {
            None
        }
    }

    /// Returns `Some(Vector::new(dx, dy))` when this box has an active pure 2D translation.
    #[inline]
    pub(crate) fn pure_2d_translation(&self, bounds: Rectangle) -> Option<Vector> {
        let tr = self.cold_transforms.as_ref()?;
        let eff_bounds = match self.active_zoom() {
            Some(z) => Rectangle {
                x: bounds.x,
                y: bounds.y,
                width: (bounds.width * z).round(),
                height: (bounds.height * z).round(),
            },
            None => bounds,
        };
        crate::transforms::pure_2d_translation(tr, self.transform_arbitrary(), eff_bounds)
    }

    /// Inverse-maps `(cursor, viewport)` through this box's active 2D/3D transform
    /// (`translate`, `rotate`, `scale`, `skew`, `perspective`, `backface-hidden`) and CSS `zoom`.
    #[inline]
    pub(crate) fn inverse_map_cursor_and_viewport(
        &self,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        bounds: Rectangle,
    ) -> (mouse::Cursor, Rectangle) {
        crate::transforms::inverse_map_cursor_and_viewport(
            cursor,
            viewport,
            self.cold_transforms.as_ref(),
            self.transform_arbitrary(),
            self.active_zoom(),
            bounds,
        )
    }

    /// Pushes this box's child perspective context (if any) for nested 3D hit-testing.
    #[inline]
    pub(crate) fn push_child_perspective(
        &self,
        bounds: Rectangle,
    ) -> Option<crate::transforms::PerspectiveGuard> {
        let eff_bounds = match self.active_zoom() {
            Some(z) => Rectangle {
                x: bounds.x,
                y: bounds.y,
                width: (bounds.width * z).round(),
                height: (bounds.height * z).round(),
            },
            None => bounds,
        };
        crate::transforms::child_perspective_update(self.cold_transforms.as_ref(), eff_bounds)
            .map(crate::transforms::PerspectiveGuard::push)
    }
}

/// Dynamic resolution parameters stored out-of-line for selector/theme/pseudo [`IssBox`] nodes.
pub(crate) struct DynamicBoxState {
    pub(crate) base_style: Box<IssStyle>,
    pub(crate) align_x_override: Option<alignment::Horizontal>,
    pub(crate) align_y_override: Option<alignment::Vertical>,
    pub(crate) skip_user_padding: bool,
    pub(crate) forced_state: IssNodeState,
    pub(crate) content_is_layout_delegate: bool,
    pub(crate) content_is_block_auto_width: bool,
    pub(crate) resolve_alignment_from_effective: bool,
    pub(crate) is_empty: bool,
    pub(crate) is_direct_child_host: bool,
    pub(crate) has_pseudo: bool,
    pub(crate) has_transition: bool,
    pub(crate) has_animation: bool,
    pub(crate) needs_desc_states: bool,
    pub(crate) needs_desc_attrs: bool,
    pub(crate) has_has_selector: bool,
    pub(crate) has_hover_effect: bool,
    pub(crate) has_focus_variant: bool,
    pub(crate) has_single_pass_hazard: bool,
    pub(crate) cond_flags: u8,
}

impl DynamicBoxState {
    #[inline]
    pub(super) fn base_inverse_map_cursor_and_viewport(
        &self,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        bounds: Rectangle,
    ) -> (mouse::Cursor, Rectangle) {
        let sref = self.base_style.as_style_ref();
        let tr = sref.cold_transforms();
        let zoom = tr.and_then(ColdTransforms::zoom);
        crate::transforms::inverse_map_cursor_and_viewport(
            cursor,
            viewport,
            tr,
            sref.transform_arbitrary(),
            zoom,
            bounds,
        )
    }

    #[inline]
    pub(super) fn direct_child_hint_and_scopes(
        &self,
        mut child_tree: &Tree,
    ) -> (Option<IssNativeStyleHint>, Option<bool>, Option<bool>) {
        if !self.is_direct_child_host {
            return (None, None, None);
        }
        let scope_tag = tree::Tag::of::<crate::theme_scope::IssTransparentScopeTag>();
        let mut theme_dark: Option<bool> = None;
        let mut dir_rtl: Option<bool> = None;
        while child_tree.tag == scope_tag {
            let st = child_tree
                .state
                .downcast_ref::<crate::theme_scope::IssTransparentScopeState>();
            if let Some(d) = st.theme_dark {
                theme_dark = Some(d);
            }
            if let Some(r) = st.dir_rtl {
                dir_rtl = Some(r);
            }
            if let Some(next) = child_tree.children.first() {
                child_tree = next;
            } else {
                break;
            }
        }
        let hint = if child_tree.tag == tree::Tag::of::<IssNativeStyleHint>() {
            Some(*child_tree.state.downcast_ref::<IssNativeStyleHint>())
        } else {
            None
        };
        (hint, theme_dark, dir_rtl)
    }

    pub(super) fn initial_meta(&self) -> IssItemMeta {
        IssItemMeta::from_style(
            &self.base_style.as_style_ref(),
            self.content_is_block_auto_width,
        )
    }
}

/// Zero-cost borrowed static vs ref-counted cached dynamic resolved box payload.
pub(super) enum ResolvedBoxData<'c> {
    Static(&'c IssBoxConfig),
    Cached(Rc<CachedResolvedBox>),
}

/// Optional in-flow `::before` / `::after` layout parameters extracted in the unified resolve pass.
pub(crate) struct InflowPseudos {
    pub(super) before: Option<IssStyle>,
    pub(super) after: Option<IssStyle>,
    pub(super) vertical: bool,
    pub(super) rtl: bool,
    pub(super) gap: f32,
    pub(super) align_items: AlignItems,
}

impl InflowPseudos {
    #[inline]
    pub(super) fn is_empty(&self) -> bool {
        self.before.is_none() && self.after.is_none()
    }
}

/// Optional absolute `::before` / `::after` styles extracted in the unified resolve pass.
pub(crate) struct AbsPseudos {
    pub(super) before: Option<IssStyle>,
    pub(super) after: Option<IssStyle>,
    pub(super) rtl: bool,
}

impl AbsPseudos {
    #[inline]
    pub(super) fn is_empty(&self) -> bool {
        self.before.is_none() && self.after.is_none()
    }
}

/// Single resolved pass snapshot produced by [`IssBox::resolve`].
pub(super) struct ResolvedBox<'c> {
    pub(super) data: ResolvedBoxData<'c>,
    pub(super) base_env_key: u64,
    /// Un-interpolated resolved target `IssStyle` (populated ONLY when `want_transition_target`
    /// is true and `tr.last_env_key != base_env_key`).
    pub(super) transition_target: Option<Box<IssStyle>>,
}

impl<'c> ResolvedBox<'c> {
    #[inline]
    pub(super) fn cfg(&self) -> &IssBoxConfig {
        match &self.data {
            ResolvedBoxData::Static(c) => c,
            ResolvedBoxData::Cached(c) => &c.cfg,
        }
    }

    #[inline]
    pub(super) fn cached_visual_hash(&self) -> Option<u64> {
        match &self.data {
            ResolvedBoxData::Static(_) => None,
            ResolvedBoxData::Cached(c) => Some(c.visual_hash),
        }
    }

    #[inline]
    pub(super) fn is_hidden(&self) -> bool {
        match &self.data {
            ResolvedBoxData::Static(_) => false,
            ResolvedBoxData::Cached(c) => c.is_hidden,
        }
    }

    #[inline]
    pub(super) fn is_query_container(&self) -> bool {
        match &self.data {
            ResolvedBoxData::Static(_) => false,
            ResolvedBoxData::Cached(c) => c.is_query_container,
        }
    }

    #[inline]
    pub(super) fn container_name(&self) -> Option<InlineStr<24>> {
        match &self.data {
            ResolvedBoxData::Static(_) => None,
            ResolvedBoxData::Cached(c) => c.container_name,
        }
    }

    #[inline]
    pub(super) fn inflow_pseudos(&self) -> Option<&InflowPseudos> {
        match &self.data {
            ResolvedBoxData::Static(_) => None,
            ResolvedBoxData::Cached(c) => c.inflow_pseudos.as_ref(),
        }
    }

    #[inline]
    pub(super) fn abs_pseudos(&self) -> Option<&AbsPseudos> {
        match &self.data {
            ResolvedBoxData::Static(_) => None,
            ResolvedBoxData::Cached(c) => c.abs_pseudos.as_ref(),
        }
    }

    #[inline]
    pub(super) fn self_states(&self) -> NodeStateFlags {
        match &self.data {
            ResolvedBoxData::Static(_) => NodeStateFlags::NONE,
            ResolvedBoxData::Cached(c) => c.self_states,
        }
    }

    #[inline]
    pub(super) fn desc_states(&self) -> NodeStateFlags {
        match &self.data {
            ResolvedBoxData::Static(_) => NodeStateFlags::NONE,
            ResolvedBoxData::Cached(c) => c.desc_states,
        }
    }

    #[inline]
    pub(super) fn desc_attrs(&self) -> &[NodeAttr] {
        match &self.data {
            ResolvedBoxData::Static(_) => &[],
            ResolvedBoxData::Cached(c) => &c.desc_attrs,
        }
    }

    #[inline]
    pub(super) fn desc_entries(&self) -> &[iss_core::InheritedDecl] {
        match &self.data {
            ResolvedBoxData::Static(_) => &[],
            ResolvedBoxData::Cached(c) => &c.desc_entries,
        }
    }

    #[inline]
    pub(super) fn direct_entries(&self) -> &[iss_core::InheritedDecl] {
        match &self.data {
            ResolvedBoxData::Static(_) => &[],
            ResolvedBoxData::Cached(c) => &c.direct_entries,
        }
    }

    #[inline]
    pub(super) fn suppress_native_child(&self) -> bool {
        match &self.data {
            ResolvedBoxData::Static(_) => false,
            ResolvedBoxData::Cached(c) => c.suppress_native_child,
        }
    }

    #[inline]
    pub(super) fn active_animation(&self) -> Option<iss_core::AnimationPreset> {
        match &self.data {
            ResolvedBoxData::Static(_) => None,
            ResolvedBoxData::Cached(c) => c.active_animation,
        }
    }

    #[inline]
    pub(super) fn into_cached(self) -> Option<Rc<CachedResolvedBox>> {
        match self.data {
            ResolvedBoxData::Static(_) => None,
            ResolvedBoxData::Cached(c) => Some(c),
        }
    }
}

#[inline]
pub(crate) fn inverse_translate_cursor(cursor: mouse::Cursor, shift: Vector) -> mouse::Cursor {
    match cursor {
        mouse::Cursor::Available(p) => mouse::Cursor::Available(p - shift),
        mouse::Cursor::Levitating(p) => mouse::Cursor::Levitating(p - shift),
        mouse::Cursor::Unavailable => mouse::Cursor::Unavailable,
    }
}

#[inline]
pub(crate) fn shift_viewport(viewport: &Rectangle, shift: Vector) -> Rectangle {
    Rectangle {
        x: viewport.x - shift.x,
        y: viewport.y - shift.y,
        width: viewport.width,
        height: viewport.height,
    }
}

#[inline]
fn scale_color_alpha(mut c: Color, opacity: f32) -> Color {
    if opacity < 0.999 {
        c.a = (c.a * opacity).clamp(0.0, 1.0);
    }
    c
}

/// Reconstructs a lossless base [`IssStyle`] from a static [`IssBoxConfig`] so static boxes
/// inside `**:*` / `*:*` ancestors cascade cleanly in Tailwind CSS v4 order.
#[cold]
#[inline(never)]
fn static_cfg_to_cascade_base_style(cfg: &IssBoxConfig) -> IssStyle {
    #[inline]
    fn to_iss_color(c: Color) -> iss_core::IssColor {
        iss_core::IssColor::rgba(
            (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
            (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
            (c.b.clamp(0.0, 1.0) * 255.0).round() as u8,
            (c.a.clamp(0.0, 1.0) * 255.0).round() as u8,
        )
    }

    let mut s = IssStyle::EMPTY;
    if cfg.user_pad.top > 0.0 {
        s.push_base_op(StyleOp::Pad { mask: 1, px: cfg.user_pad.top });
    }
    if cfg.user_pad.right > 0.0 {
        s.push_base_op(StyleOp::Pad { mask: 2, px: cfg.user_pad.right });
    }
    if cfg.user_pad.bottom > 0.0 {
        s.push_base_op(StyleOp::Pad { mask: 4, px: cfg.user_pad.bottom });
    }
    if cfg.user_pad.left > 0.0 {
        s.push_base_op(StyleOp::Pad { mask: 8, px: cfg.user_pad.left });
    }
    if cfg.has_margin {
        for (i, &m) in cfg.margin.iter().enumerate() {
            if m != 0.0 {
                s.push_base_op(StyleOp::Margin { mask: 1 << i, px: m });
            }
        }
    }
    if cfg.margin_auto_mask != 0 {
        s.push_base_op(StyleOp::MarginAuto(cfg.margin_auto_mask));
    }
    if let Some(w) = cfg.style_width {
        s.push_base_op(StyleOp::Width(w));
    }
    if let Some(h) = cfg.style_height {
        s.push_base_op(StyleOp::Height(h));
    }
    if let Some(mw) = cfg.min_width {
        s.push_base_op(StyleOp::MinWidth(mw));
    }
    if let Some(mw) = cfg.max_width_len {
        s.push_base_op(StyleOp::MaxWidth(mw));
    } else if cfg.max_width.is_finite() {
        s.push_base_op(StyleOp::MaxWidth(IssLength::Px(cfg.max_width)));
    }
    if let Some(mh) = cfg.min_height {
        s.push_base_op(StyleOp::MinHeight(mh));
    }
    if let Some(mh) = cfg.max_height_len {
        s.push_base_op(StyleOp::MaxHeight(mh));
    } else if cfg.max_height.is_finite() {
        s.push_base_op(StyleOp::MaxHeight(IssLength::Px(cfg.max_height)));
    }
    if let Some(bg) = cfg.background {
        s.push_base_op(StyleOp::Bg(to_iss_color(bg)));
    } else if cfg.bg_is_current {
        s.push_base_op(StyleOp::BgColorKeyword(iss_core::BgColorKeyword::Current));
    }
    if let Some(tc) = cfg.text_color {
        s.push_base_op(StyleOp::TextColor(to_iss_color(tc)));
    }
    if (cfg.opacity - 1.0).abs() > 1e-4 {
        s.push_base_op(StyleOp::Opacity(cfg.opacity));
    }
    if let Some(sp) = cfg.shadow_preset {
        s.push_base_op(StyleOp::Shadow(sp));
    }
    for (i, &bw) in cfg.border_widths.iter().enumerate() {
        if bw > 0.0 {
            s.push_base_op(StyleOp::BorderWidth { mask: 1 << i, px: bw });
        }
    }
    for (i, opt_c) in cfg.border_colors.iter().enumerate() {
        if let Some(c) = opt_c {
            s.push_base_op(StyleOp::BorderSideColor {
                mask: 1 << i,
                color: to_iss_color(*c),
            });
        }
    }
    if cfg.border_style != BorderStyle::Solid {
        s.push_base_op(StyleOp::BorderStyle(cfg.border_style));
    }
    for (i, r) in cfg.border_radius.as_authored_raw().into_iter().enumerate() {
        if r != 0.0 {
            s.push_base_op(StyleOp::BorderRadius { mask: 1 << i, px: r });
        }
    }
    if cfg.ring_width > 0.0 {
        s.push_base_op(StyleOp::RingWidth(cfg.ring_width));
    }
    if let Some(rc) = cfg.ring_color {
        s.push_base_op(StyleOp::RingColor(to_iss_color(rc)));
    }
    if cfg.ring_inset {
        s.push_base_op(StyleOp::RingInset);
    }
    if cfg.inset_ring_width > 0.0 {
        s.push_base_op(StyleOp::InsetRingWidth(cfg.inset_ring_width));
    }
    if let Some((ow, ost, oc, oo)) = cfg.outline {
        if ow > 0.0 {
            s.push_base_op(StyleOp::OutlineWidth(ow));
        }
        s.push_base_op(StyleOp::OutlineStyle(ost));
        if let Some(c) = oc {
            s.push_base_op(StyleOp::OutlineColor(iss_core::OutlineColor::Color(
                to_iss_color(c),
            )));
        }
        if oo != 0.0 {
            s.push_base_op(StyleOp::OutlineOffset(oo));
        }
    }
    if cfg.visibility != Visibility::Visible {
        s.push_base_op(StyleOp::Visibility(cfg.visibility));
    }
    if cfg.sr_only {
        s.push_base_op(StyleOp::SrOnly(true));
    }
    if let Some(cur) = cfg.cursor {
        s.push_base_op(StyleOp::Cursor(cur));
    }
    if let Some(pe) = cfg.pointer_events {
        s.push_base_op(StyleOp::PointerEvents(pe));
    }
    if let Some(us) = cfg.user_select {
        s.push_base_op(StyleOp::UserSelect(us));
    }
    if let Some(rz) = cfg.resize {
        s.push_base_op(StyleOp::Resize(rz));
    }
    if !cfg.touch_action.is_empty() {
        s.push_base_op(StyleOp::TouchAction(cfg.touch_action));
    }
    if cfg.clip_x {
        s.push_base_op(StyleOp::OverflowX(iss_core::Overflow::Hidden));
    }
    if cfg.clip_y {
        s.push_base_op(StyleOp::OverflowY(iss_core::Overflow::Hidden));
    }
    match cfg.pos_mode {
        PosMode::None => {}
        PosMode::Relative => s.push_base_op(StyleOp::Position(iss_core::Position::Relative)),
        PosMode::Absolute => s.push_base_op(StyleOp::Position(iss_core::Position::Absolute)),
        PosMode::Sticky => s.push_base_op(StyleOp::Position(iss_core::Position::Sticky)),
        PosMode::Fixed => s.push_base_op(StyleOp::Position(iss_core::Position::Fixed)),
    }
    if let Some(t) = cfg.pos_top {
        s.push_base_op(StyleOp::PosTop(t));
    }
    if let Some(r) = cfg.pos_right {
        s.push_base_op(StyleOp::PosRight(r));
    }
    if let Some(b) = cfg.pos_bottom {
        s.push_base_op(StyleOp::PosBottom(b));
    }
    if let Some(l) = cfg.pos_left {
        s.push_base_op(StyleOp::PosLeft(l));
    }
    if cfg.meta.z_explicit {
        s.push_base_op(StyleOp::ZIndex(iss_core::ZIndex::Value(cfg.meta.z_index)));
    }
    if cfg.meta.isolated {
        s.push_base_op(StyleOp::Isolation(iss_core::Isolation::Isolate));
    }
    if let Some(fl) = cfg.meta.float {
        s.push_base_op(StyleOp::Float(fl));
    }
    if let Some(cl) = cfg.meta.clear {
        s.push_base_op(StyleOp::Clear(cl));
    }
    if cfg.meta.has_flex_grid {
        let fg = cfg.meta.flex_grid;
        if let Some(fb) = fg.flex_basis {
            s.push_base_op(StyleOp::FlexBasis(fb));
        }
        if let Some(g) = fg.flex_grow {
            s.push_base_op(StyleOp::FlexGrow(g));
        }
        if let Some(sh) = fg.flex_shrink {
            s.push_base_op(StyleOp::FlexShrink(sh));
        }
        if fg.order != 0 {
            s.push_base_op(StyleOp::Order(fg.order));
        }
        if let Some(a) = fg.align_self {
            s.push_base_op(StyleOp::AlignSelf(a));
        }
        if let Some(j) = fg.justify_self {
            s.push_base_op(StyleOp::JustifySelf(j));
        }
        if let Some(c) = fg.grid_col_start {
            s.push_base_op(StyleOp::GridColStart(c));
        }
        if let Some(c) = fg.grid_col_end {
            s.push_base_op(StyleOp::GridColEnd(c));
        }
        if let Some(r) = fg.grid_row_start {
            s.push_base_op(StyleOp::GridRowStart(r));
        }
        if let Some(r) = fg.grid_row_end {
            s.push_base_op(StyleOp::GridRowEnd(r));
        }
    }
    s
}

/// Returns `true` if any descendant within `tree` uses `backdrop-filter` or `mix-blend-mode`
/// WITHOUT being enclosed inside an `overflow-hidden` (`is_clipped`) container.
fn subtree_has_unclipped_backdrop(tree: &Tree) -> bool {
    if !read_subtree_flags(tree).has_backdrop_or_blend() {
        return false;
    }
    for child in &tree.children {
        if !read_subtree_flags(child).has_backdrop_or_blend() {
            continue;
        }
        if let Some(st) = downcast_box_tree_state(child) {
            let meta = st.meta;
            if meta.has_backdrop_filter
                || meta.has_mix_blend
                || (st.cond_flags & (COND_BACKDROP_FILTER | COND_MIX_BLEND)) != 0
            {
                return true;
            }
            if meta.is_clipped {
                continue;
            }
        }
        if subtree_has_unclipped_backdrop(child) {
            return true;
        }
    }
    false
}

/// Returns `true` if an `IssBox` has a 100% opaque surface (solid or all-opaque gradient,
/// full opacity, normal blend, no backdrop-filter, non-text background clip).
#[inline]
pub(crate) fn is_opaque_box_surface(
    raw_bg: Option<Color>,
    cold_bg: Option<&ColdBackground>,
    opacity: f32,
    has_mix_blend: bool,
    has_backdrop_filter: bool,
) -> bool {
    if opacity < 0.999 || has_mix_blend || has_backdrop_filter {
        return false;
    }
    if cold_bg.is_some_and(|b| b.clip == Some(iss_core::BgClip::Text)) {
        return false;
    }
    if raw_bg.is_some_and(|c| c.a >= 0.999) {
        return true;
    }
    if let Some(bg) = cold_bg {
        if matches!(
            bg.image_kind,
            Some(
                iss_core::BgImageKind::LinearDir
                    | iss_core::BgImageKind::LinearAngle
                    | iss_core::BgImageKind::Radial
                    | iss_core::BgImageKind::Conic
            )
        ) {
            let has_from = (bg.color_mask & 1) != 0;
            let has_via = (bg.color_mask & 2) != 0 && (bg.color_mask & 8) == 0;
            let has_to = (bg.color_mask & 4) != 0;
            if has_from && has_to {
                let from_ok = bg.from_color_raw.a == 255;
                let via_ok = !has_via || bg.via_color_raw.a == 255;
                let to_ok = bg.to_color_raw.a == 255;
                if from_ok && via_ok && to_ok {
                    return true;
                }
            }
        }
    }
    false
}

/// Returns `true` if any descendant within the current isolation / opaque backdrop boundary
/// uses `mix-blend-mode != normal` or an active `backdrop-filter`.
pub(crate) fn subtree_needs_backdrop(tree: &Tree) -> bool {
    if !read_subtree_flags(tree).has_backdrop_or_blend() {
        return false;
    }
    if let Some(st) = downcast_box_tree_state(tree) {
        let meta = st.meta;
        if meta.has_backdrop_filter || (st.cond_flags & COND_BACKDROP_FILTER) != 0 {
            return true;
        }
        if meta.has_mix_blend || (st.cond_flags & COND_MIX_BLEND) != 0 {
            return true;
        }
        // An opaque box that either clips its own children (`overflow-hidden`) or only contains
        // backdrop/blend descendants inside clipped subtrees completely occludes everything behind
        // it, so it owns its own tight backdrop group instead of forcing an ancestor (e.g. a
        // full-window root container) to rasterize the entire window offscreen.
        if meta.opaque_surface && (meta.is_clipped || !subtree_has_unclipped_backdrop(tree)) {
            return false;
        }
        // Per CSS Filter Effects 2 & Compositing 1, `isolation: isolate` isolates `mix-blend-mode`
        // descendants, NOT `backdrop-filter` descendants (which still sample the enclosing backdrop).
        if meta.isolated {
            return subtree_needs_backdrop_filter(tree);
        }
    }
    for child in &tree.children {
        if subtree_needs_backdrop(child) {
            return true;
        }
    }
    false
}

pub(crate) fn subtree_needs_backdrop_filter(tree: &Tree) -> bool {
    if !read_subtree_flags(tree).has_backdrop_filter() {
        return false;
    }
    for child in &tree.children {
        if !read_subtree_flags(child).has_backdrop_filter() {
            continue;
        }
        if let Some(st) = downcast_box_tree_state(child) {
            if st.meta.has_backdrop_filter || (st.cond_flags & COND_BACKDROP_FILTER) != 0 {
                return true;
            }
            if st.meta.opaque_surface
                && (st.meta.is_clipped || !subtree_has_unclipped_backdrop(child))
            {
                continue;
            }
        }
        if subtree_needs_backdrop_filter(child) {
            return true;
        }
    }
    false
}

pub(crate) fn subtree_needs_mix_blend(tree: &Tree) -> bool {
    if !read_subtree_flags(tree).has_mix_blend() {
        return false;
    }
    if let Some(st) = downcast_box_tree_state(tree) {
        let meta = st.meta;
        if meta.has_mix_blend || (st.cond_flags & COND_MIX_BLEND) != 0 {
            return true;
        }
        if meta.isolated {
            return false;
        }
        if meta.opaque_surface && (meta.is_clipped || !subtree_has_unclipped_backdrop(tree)) {
            return false;
        }
    }
    for child in &tree.children {
        if subtree_needs_mix_blend(child) {
            return true;
        }
    }
    false
}

/// Static vs dynamic mode for [`IssBox`].
///
/// `Static(IssBoxConfig)` is kept unboxed intentionally so static boxes stay single-allocation
/// inside `iced::Element::new(...)`.
#[allow(clippy::large_enum_variant)]
pub(crate) enum IssBoxMode {
    Static(IssBoxConfig),
    /// Pre-evaluated `(ltr, rtl)` static configs selected via a single `Cell::get()` branch
    /// on `CURRENT_DIR_RTL` during layout/draw (0-alloc per frame in LTR and live `dir_rtl`).
    StaticLogical(Box<(IssBoxConfig, IssBoxConfig)>),
    Dynamic(Box<DynamicBoxState>),
}

impl IssBoxMode {
    #[inline]
    pub(super) fn static_cfg(&self) -> Option<&IssBoxConfig> {
        match self {
            Self::Static(c) => Some(c),
            Self::StaticLogical(pair) => {
                Some(if crate::selector_ctx::is_current_direction_rtl() {
                    &pair.1
                } else {
                    &pair.0
                })
            }
            Self::Dynamic(_) => None,
        }
    }
}

/// Unified ISS styled box widget (combining static boxes, selector/theme/container-query boxes,
/// scrollable containers, and `before:`/`after:` pseudo-element hosts into one widget).
pub struct IssBox<'a, Message, Theme, Renderer> {
    pub(super) content: Element<'a, Message, Theme, Renderer>,
    pub(super) mode: IssBoxMode,
    /// Explicitly records whether `self.content` was wrapped in `Scrollable(Container(inner).padding(u_pad))`.
    pub(super) has_wrapped_scrollable: bool,
}

/// Semantic alias for the unified [`IssBox`] node.
pub type IssNode<'a, Message, Theme, Renderer> = IssBox<'a, Message, Theme, Renderer>;

impl<'a, Message, Theme, Renderer> IssBox<'a, Message, Theme, Renderer> {
    /// Constructs a static [`IssBox`] (zero-overhead fast path).
    pub(crate) fn new(content: Element<'a, Message, Theme, Renderer>, cfg: IssBoxConfig) -> Self {
        Self {
            content,
            mode: IssBoxMode::Static(cfg),
            has_wrapped_scrollable: false,
        }
    }

    /// Constructs a static [`IssBox`] with explicit `has_wrapped_scrollable` tracking.
    pub(crate) fn new_static(
        content: Element<'a, Message, Theme, Renderer>,
        mut cfg: IssBoxConfig,
        has_wrapped_scrollable: bool,
    ) -> Self
    where
        Renderer: iced::advanced::Renderer,
    {
        if cfg.content_is_layout_delegate
            && !has_wrapped_scrollable
            && content.as_widget().tag() == tree::Tag::of::<crate::flex_grid::IssBlockFlexTag>()
        {
            cfg.meta.block_auto_width = true;
        }
        Self {
            content,
            mode: IssBoxMode::Static(cfg),
            has_wrapped_scrollable,
        }
    }

    /// Constructs a static RTL-aware [`IssBox`] holding pre-evaluated `(ltr, rtl)` configs
    /// so `dir_rtl(...)` flips logical padding, margins, borders, radii, and insets live at
    /// layout/draw time with zero per-frame allocations.
    pub(crate) fn new_static_logical(
        content: Element<'a, Message, Theme, Renderer>,
        mut ltr_cfg: IssBoxConfig,
        mut rtl_cfg: IssBoxConfig,
        has_wrapped_scrollable: bool,
    ) -> Self
    where
        Renderer: iced::advanced::Renderer,
    {
        if ltr_cfg.content_is_layout_delegate
            && !has_wrapped_scrollable
            && content.as_widget().tag() == tree::Tag::of::<crate::flex_grid::IssBlockFlexTag>()
        {
            ltr_cfg.meta.block_auto_width = true;
            rtl_cfg.meta.block_auto_width = true;
        }
        Self {
            content,
            mode: IssBoxMode::StaticLogical(Box::new((ltr_cfg, rtl_cfg))),
            has_wrapped_scrollable,
        }
    }

    /// Constructs a dynamic [`IssBox`] evaluating selectors, themes, container queries,
    /// interactive states, and optional `before:`/`after:` pseudo-elements in one unified pass.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new_dynamic(
        content: Element<'a, Message, Theme, Renderer>,
        base_style: IssStyle,
        align_x_override: Option<alignment::Horizontal>,
        align_y_override: Option<alignment::Vertical>,
        skip_user_padding: bool,
        forced_state: IssNodeState,
        content_is_layout_delegate: bool,
        is_empty: bool,
        has_pseudo: bool,
        has_wrapped_scrollable: bool,
    ) -> Self
    where
        Renderer: iced::advanced::Renderer,
    {
        let sref = base_style.as_style_ref();
        let has_transition = crate::widgets::style_has_transition(&sref);
        let has_animation = crate::widgets::style_has_active_animation(&sref);
        let markers = sref.selector_markers();
        let has_sel = sref.has_selector_features();
        let is_group_or_peer = markers.has_any_group() || markers.has_any_peer();
        let has_has_selector = base_style.has_has_selector();
        let needs_desc_states =
            has_has_selector || style_has_focus_within(&base_style) || markers.has_any_group();
        let needs_desc_attrs = base_style.has_has_attr_selector();
        let has_hover_effect = style_has_hover_or_active_dependency(&base_style);
        let vku = base_style.variant_key_union();
        let has_focus_variant = has_sel
            || is_group_or_peer
            || (vku & (iss_core::VariantKey::FOCUS.0 | iss_core::VariantKey::FOCUS_VISIBLE.0)) != 0;
        let has_single_pass_hazard = style_has_conditional_single_pass_hazard(&base_style);
        let cond_flags = compute_style_cond_flags(&base_style);
        let content_is_block_auto_width = content_is_layout_delegate
            && !has_wrapped_scrollable
            && content.as_widget().tag() == tree::Tag::of::<crate::flex_grid::IssBlockFlexTag>();
        let resolve_alignment_from_effective = !content_is_layout_delegate
            && sref.divide_x().is_none()
            && sref.divide_y().is_none()
            && (align_x_override, align_y_override)
                == crate::widgets::resolve_box_alignment(&sref, false);
        Self {
            content,
            mode: IssBoxMode::Dynamic(Box::new(DynamicBoxState {
                base_style: Box::new(base_style),
                align_x_override,
                align_y_override,
                skip_user_padding,
                forced_state,
                content_is_layout_delegate,
                content_is_block_auto_width,
                resolve_alignment_from_effective,
                is_empty,
                is_direct_child_host: false,
                has_pseudo,
                has_transition,
                has_animation,
                needs_desc_states,
                needs_desc_attrs,
                has_has_selector,
                has_hover_effect,
                has_focus_variant,
                has_single_pass_hazard,
                cond_flags,
            })),
            has_wrapped_scrollable,
        }
    }

    /// Wraps a plain direct child inside a `*:*` parent so it receives inherited direct-child ops.
    pub(crate) fn direct_child_host(content: Element<'a, Message, Theme, Renderer>) -> Self {
        Self {
            content,
            mode: IssBoxMode::Dynamic(Box::new(DynamicBoxState {
                base_style: Box::new(IssStyle::EMPTY),
                align_x_override: None,
                align_y_override: None,
                skip_user_padding: false,
                forced_state: IssNodeState::NONE,
                content_is_layout_delegate: false,
                content_is_block_auto_width: false,
                resolve_alignment_from_effective: true,
                is_empty: false,
                is_direct_child_host: true,
                has_pseudo: false,
                has_transition: false,
                has_animation: false,
                needs_desc_states: false,
                needs_desc_attrs: false,
                has_has_selector: false,
                has_hover_effect: false,
                has_focus_variant: true,
                has_single_pass_hazard: false,
                cond_flags: 0,
            })),
            has_wrapped_scrollable: false,
        }
    }

    #[inline]
    pub(super) fn is_dynamic(&self) -> bool {
        matches!(self.mode, IssBoxMode::Dynamic(_))
    }

    #[inline]
    pub(super) fn has_pseudo(&self) -> bool {
        matches!(self.mode, IssBoxMode::Dynamic(ref d) if d.has_pseudo)
    }

    #[inline]
    pub(super) fn has_transition(&self) -> bool {
        matches!(self.mode, IssBoxMode::Dynamic(ref d) if d.has_transition)
    }

    #[inline]
    pub(super) fn has_animation(&self) -> bool {
        matches!(self.mode, IssBoxMode::Dynamic(ref d) if d.has_animation)
    }

    #[inline]
    pub(super) fn has_hover_effect(&self) -> bool {
        matches!(self.mode, IssBoxMode::Dynamic(ref d) if d.has_hover_effect)
    }

    #[inline]
    pub(super) fn has_focus_variant(&self) -> bool {
        matches!(self.mode, IssBoxMode::Dynamic(ref d) if d.has_focus_variant)
    }

    #[inline]
    pub(super) fn has_conditional_layout(&self) -> bool {
        matches!(self.mode, IssBoxMode::Dynamic(ref d) if (d.cond_flags & COND_LAYOUT) != 0)
    }

    #[inline]
    pub(super) fn is_peer(&self) -> bool {
        matches!(self.mode, IssBoxMode::Dynamic(ref d) if d.base_style.selector_markers().has_any_peer())
    }

    /// Computes the current dynamic base environment key (excluding transition/animation frame
    /// epochs) without running style evaluation, enabling idle `transition-*` / `animate-*`
    /// short-circuits in `update()`.
    pub(super) fn compute_base_env_key(&self, tree: &Tree) -> u64
    where
        Renderer: iced::advanced::text::Renderer<Font = iced::font::Font> + 'static,
    {
        let IssBoxMode::Dynamic(dyn_state) = &self.mode else {
            return 0;
        };
        let child_tree = &tree.children[0];
        let inherited_active = crate::selector_ctx::has_active_inherited_ops();
        let desc_states = if dyn_state.needs_desc_states || inherited_active {
            subtree_node_states(child_tree)
        } else {
            NodeStateFlags::NONE
        };
        let desc_attrs = if dyn_state.needs_desc_attrs || inherited_active {
            subtree_node_attrs(child_tree)
        } else {
            Vec::new()
        };
        let (child_hint, child_scope_dark, child_scope_rtl) =
            dyn_state.direct_child_hint_and_scopes(child_tree);
        let box_st = tree.state.downcast_ref::<IssBoxTreeState>();
        let mut self_states = box_st.effective_self_states();
        if child_tree.tag
            == tree::Tag::of::<iced::widget::text_input::State<Renderer::Paragraph>>()
            && child_tree
                .state
                .downcast_ref::<iced::widget::text_input::State<Renderer::Paragraph>>()
                .is_focused()
        {
            self_states = self_states
                .union(NodeStateFlags::FOCUS)
                .union(NodeStateFlags::FOCUS_VISIBLE);
        }
        let eff_theme_raw = match child_scope_dark {
            Some(true) => 2,
            Some(false) => 1,
            None => dyn_state.forced_state.theme_scope_raw(),
        };
        compute_resolve_env_key(
            box_st.diff_epoch,
            self_states,
            dyn_state.forced_state.attrs(),
            desc_states,
            &desc_attrs,
            dyn_state.is_empty,
            eff_theme_raw,
            child_scope_rtl,
            child_hint,
        )
    }

    /// Single unified resolution pass for static and dynamic boxes with env-keyed memoization.
    ///
    /// - When `cursor_hover_override` is `Some(is_over)` (during `draw` / `mouse_interaction`),
    ///   uses live `is_over` directly without OR'ing stale `tree.live_hover`.
    /// - When `cursor_hover_override` is `None` (during `layout` / `operate` / `update` / `overlay`),
    ///   reads `st.effective_self_states()`.
    pub(super) fn resolve(
        &self,
        tree: &Tree,
        cursor_hover_override: Option<bool>,
        want_pseudos: bool,
        want_transition_target: bool,
    ) -> ResolvedBox<'_>
    where
        Renderer: iced::advanced::text::Renderer<Font = iced::font::Font> + 'static,
    {
        match &self.mode {
            IssBoxMode::Static(_) | IssBoxMode::StaticLogical(_) => {
                let static_cfg = self.mode.static_cfg().expect("static cfg");
                if !crate::selector_ctx::has_active_inherited_ops() {
                    return ResolvedBox {
                        data: ResolvedBoxData::Static(static_cfg),
                        base_env_key: 0,
                        transition_target: None,
                    };
                }
                let child_tree = &tree.children[0];
                let desc_states = subtree_node_states(child_tree);
                let desc_attrs = subtree_node_attrs(child_tree);
                let box_st = tree.state.downcast_ref::<IssBoxTreeState>();
                let self_states = match cursor_hover_override {
                    Some(over) => box_st.effective_self_states_for_draw(over),
                    None => box_st.effective_self_states(),
                };
                let base_env_key = compute_resolve_env_key(
                    box_st.diff_epoch,
                    self_states,
                    &[],
                    desc_states,
                    &desc_attrs,
                    false,
                    0,
                    None,
                    None,
                );
                if let Some(cached) = box_st.resolve_cache.borrow().as_ref() {
                    if cached.env_key == base_env_key
                        && (!want_pseudos || cached.has_pseudos_computed)
                        && cached.theme_guard.is_valid()
                    {
                        return ResolvedBox {
                            data: ResolvedBoxData::Cached(Rc::clone(cached)),
                            base_env_key,
                            transition_target: None,
                        };
                    }
                }
                let (ctx, desc_ops, direct_ops) = snapshot_current_selector_env_with_theme(
                    self_states,
                    &[],
                    desc_states,
                    &desc_attrs,
                    false,
                    0,
                );
                let base_style = static_cfg_to_cascade_base_style(static_cfg);
                let effective = resolve_cascaded_style(&base_style, &ctx, &desc_ops, &direct_ops);
                let mut desc_entries = Vec::new();
                let mut direct_entries = Vec::new();
                if !desc_ops.is_empty() {
                    iss_core::forward_nested_inherited(&desc_ops, &ctx, false, &mut desc_entries);
                    iss_core::forward_nested_inherited(&desc_ops, &ctx, true, &mut direct_entries);
                }
                if !direct_ops.is_empty() {
                    iss_core::forward_nested_inherited(&direct_ops, &ctx, false, &mut desc_entries);
                    iss_core::forward_nested_inherited(&direct_ops, &ctx, true, &mut direct_entries);
                }
                let is_hidden = effective.is_hidden();
                let rtl = ctx.direction.is_rtl();
                let eff_has_pseudo = effective.as_style_ref().has_before_or_after();
                let (inflow_pseudos, abs_pseudos) = if want_pseudos && eff_has_pseudo && !is_hidden
                {
                    let eff_sref = effective.as_style_ref();
                    let before_opt = resolve_generated_pseudo_style(
                        &eff_sref,
                        &effective,
                        PseudoElement::Before,
                        &ctx,
                    );
                    let after_opt = resolve_generated_pseudo_style(
                        &eff_sref,
                        &effective,
                        PseudoElement::After,
                        &ctx,
                    );
                    let (before_inflow, before_abs) = match before_opt {
                        Some(ps) if is_pseudo_absolute(&ps) => (None, Some(ps)),
                        Some(ps) => (Some(ps), None),
                        None => (None, None),
                    };
                    let (after_inflow, after_abs) = match after_opt {
                        Some(ps) if is_pseudo_absolute(&ps) => (None, Some(ps)),
                        Some(ps) => (Some(ps), None),
                        None => (None, None),
                    };
                    let inflow = if before_inflow.is_some() || after_inflow.is_some() {
                        let vertical = before_inflow.as_ref().is_some_and(is_pseudo_block)
                            || after_inflow.as_ref().is_some_and(is_pseudo_block);
                        let gap = if vertical {
                            eff_sref.gap_y().unwrap_or(0.0)
                        } else {
                            eff_sref.gap_x().unwrap_or(0.0)
                        };
                        let align_items = eff_sref.align_items().unwrap_or(AlignItems::Center);
                        Some(InflowPseudos {
                            before: before_inflow,
                            after: after_inflow,
                            vertical,
                            rtl,
                            gap,
                            align_items,
                        })
                    } else {
                        None
                    };
                    let abs = if before_abs.is_some() || after_abs.is_some() {
                        Some(AbsPseudos {
                            before: before_abs,
                            after: after_abs,
                            rtl,
                        })
                    } else {
                        None
                    };
                    (inflow, abs)
                } else {
                    (None, None)
                };
                let has_inflow_pseudos = inflow_pseudos.as_ref().is_some_and(|p| !p.is_empty());
                let mut cfg = build_selector_box_cfg(
                    &effective,
                    static_cfg.align_x,
                    static_cfg.align_y,
                    false,
                    rtl,
                    static_cfg.content_is_layout_delegate && !has_inflow_pseudos,
                );
                // Preserve any exotic static cold visuals (gradients, masks, filters, transforms)
                // not overridden by the inherited cascade.
                if cfg.cold_bg.is_none() && static_cfg.cold_bg.is_some() && cfg.background == static_cfg.background {
                    cfg.cold_bg = static_cfg.cold_bg;
                }
                if cfg.cold_effects.is_none() && static_cfg.cold_effects.is_some() {
                    cfg.cold_effects = static_cfg.cold_effects;
                }
                if cfg.cold_filters.is_none() && static_cfg.cold_filters.is_some() {
                    cfg.cold_filters = static_cfg.cold_filters;
                }
                if cfg.cold_transforms.is_none() && static_cfg.cold_transforms.is_some() {
                    cfg.cold_transforms = static_cfg.cold_transforms;
                }
                if cfg.aspect_ratio.is_none() {
                    cfg.aspect_ratio = static_cfg.aspect_ratio;
                }
                let visual_hash = cfg.visual_hash(true, true, true);
                let cached = Rc::new(CachedResolvedBox {
                    env_key: base_env_key,
                    theme_guard: crate::theme_scope::ThemeCacheGuard::capture(),
                    has_pseudos_computed: want_pseudos,
                    cfg,
                    visual_hash,
                    is_hidden,
                    is_query_container: effective.is_query_container(),
                    container_name: effective
                        .container_name()
                        .filter(|s| !s.is_empty())
                        .map(InlineStr::<24>::from_str),
                    layout_override: if static_cfg.content_is_layout_delegate {
                        Some(DynamicLayoutOverride::from_style(&effective))
                    } else {
                        None
                    },
                    inflow_pseudos,
                    abs_pseudos,
                    self_states,
                    desc_states,
                    desc_attrs,
                    desc_entries,
                    direct_entries,
                    suppress_native_child: false,
                    active_animation: None,
                });
                *box_st.resolve_cache.borrow_mut() = Some(Rc::clone(&cached));
                ResolvedBox {
                    data: ResolvedBoxData::Cached(cached),
                    base_env_key,
                    transition_target: None,
                }
            }
            IssBoxMode::Dynamic(dyn_state) => {
                let child_tree = &tree.children[0];
                let inherited_active = crate::selector_ctx::has_active_inherited_ops();
                let desc_states = if dyn_state.needs_desc_states || inherited_active {
                    subtree_node_states(child_tree)
                } else {
                    NodeStateFlags::NONE
                };
                let desc_attrs = if dyn_state.needs_desc_attrs || inherited_active {
                    subtree_node_attrs(child_tree)
                } else {
                    Vec::new()
                };
                let (child_hint, child_scope_dark, child_scope_rtl) =
                    dyn_state.direct_child_hint_and_scopes(child_tree);
                let child_is_static_iss_box = dyn_state.is_direct_child_host
                    && downcast_box_tree_state(unwrap_transparent_scopes(child_tree)).is_some();
                let box_st = tree.state.downcast_ref::<IssBoxTreeState>();
                let mut self_states = match cursor_hover_override {
                    Some(over) => box_st.effective_self_states_for_draw(over),
                    None => box_st.effective_self_states(),
                };
                // Propagate live native `TextInput` focus state into the wrapping `IssBox` so
                // `focus:ring-*`, `focus:outline-*`, and `dark:focus:ring-*` render around the
                // input bounds without mutating its inner border width.
                if child_tree.tag
                    == tree::Tag::of::<iced::widget::text_input::State<Renderer::Paragraph>>()
                    && child_tree
                        .state
                        .downcast_ref::<iced::widget::text_input::State<Renderer::Paragraph>>()
                        .is_focused()
                {
                    self_states = self_states
                        .union(NodeStateFlags::FOCUS)
                        .union(NodeStateFlags::FOCUS_VISIBLE);
                }
                let eff_theme_raw = match child_scope_dark {
                    Some(true) => 2,
                    Some(false) => 1,
                    None => dyn_state.forced_state.theme_scope_raw(),
                };
                let base_env_key = compute_resolve_env_key(
                    box_st.diff_epoch,
                    self_states,
                    dyn_state.forced_state.attrs(),
                    desc_states,
                    &desc_attrs,
                    dyn_state.is_empty,
                    eff_theme_raw,
                    child_scope_rtl,
                    child_hint,
                );
                let mut full_env_key = base_env_key;
                if let Some(tr) = box_st.transition.as_deref() {
                    full_env_key ^=
                        tr.frame_epoch.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ u64::from(tr.active.is_some());
                    full_env_key = full_env_key.wrapping_mul(0x0000_0100_0000_01b3);
                }
                if let Some(anim) = box_st.animation.as_deref() {
                    full_env_key ^=
                        anim.frame_epoch.wrapping_mul(0xBF58_476D_1CE4_E5B9) ^ (anim.preset as u64);
                    full_env_key = full_env_key.wrapping_mul(0x0000_0100_0000_01b3);
                }
                let needs_transition_target = want_transition_target
                    && dyn_state.has_transition
                    && box_st
                        .transition
                        .as_deref()
                        .is_none_or(|tr| tr.last_env_key != base_env_key);
                let need_pseudos_now = want_pseudos && (dyn_state.has_pseudo || inherited_active);

                if !needs_transition_target {
                    if let Some(cached) = box_st.resolve_cache.borrow().as_ref() {
                        if cached.env_key == full_env_key
                            && (!need_pseudos_now || cached.has_pseudos_computed)
                            && cached.theme_guard.is_valid()
                        {
                            return ResolvedBox {
                                data: ResolvedBoxData::Cached(Rc::clone(cached)),
                                base_env_key,
                                transition_target: None,
                            };
                        }
                    }
                }

                let (mut ctx, desc_ops, direct_ops) = snapshot_current_selector_env_with_theme(
                    self_states,
                    dyn_state.forced_state.attrs(),
                    desc_states,
                    &desc_attrs,
                    dyn_state.is_empty,
                    eff_theme_raw,
                );
                if let Some(rtl) = child_scope_rtl {
                    ctx.direction = if rtl {
                        iss_core::IssDirection::Rtl
                    } else {
                        iss_core::IssDirection::Ltr
                    };
                }
                // When a `direct_child_host` wraps a static `IssBox`, forward `direct_ops`
                // directly down to the inner static `IssBox` so it cascades `*:*` against its own
                // full style (e.g. `p-2 bg-white shadow-lg` + `*:bg-red-500`) without painting
                // duplicate outer chrome behind the child.
                if child_is_static_iss_box {
                    let rtl = ctx.direction.is_rtl();
                    let cfg = build_selector_box_cfg(
                        &IssStyle::EMPTY,
                        None,
                        None,
                        false,
                        rtl,
                        false,
                    );
                    let visual_hash = cfg.visual_hash(true, true, true);
                    let cached = Rc::new(CachedResolvedBox {
                        env_key: full_env_key,
                        theme_guard: crate::theme_scope::ThemeCacheGuard::capture(),
                        has_pseudos_computed: true,
                        cfg,
                        visual_hash,
                        is_hidden: false,
                        is_query_container: false,
                        container_name: None,
                        layout_override: None,
                        inflow_pseudos: None,
                        abs_pseudos: None,
                        self_states: NodeStateFlags::NONE,
                        desc_states: NodeStateFlags::NONE,
                        desc_attrs: Vec::new(),
                        desc_entries: Vec::new(),
                        direct_entries: direct_ops,
                        suppress_native_child: false,
                        active_animation: None,
                    });
                    *box_st.resolve_cache.borrow_mut() = Some(Rc::clone(&cached));
                    return ResolvedBox {
                        data: ResolvedBoxData::Cached(cached),
                        base_env_key,
                        transition_target: None,
                    };
                }
                let themed_base;
                let pseudo_src = if dyn_state.has_pseudo && dyn_state.base_style.has_theme_tokens()
                {
                    themed_base = crate::theme_scope::resolve_with_active_theme(&dyn_state.base_style);
                    &themed_base
                } else {
                    dyn_state.base_style.as_ref()
                };
                let hint_base;
                let resolve_base = if let Some(hint) = child_hint {
                    hint_base = hint.to_child_base_style();
                    &hint_base
                } else {
                    pseudo_src
                };
                let mut effective =
                    resolve_cascaded_style(resolve_base, &ctx, &desc_ops, &direct_ops);
                if let Some(hint) = child_hint {
                    hint.clear_child_padded_sides(&mut effective);
                }
                let base_sref = dyn_state.base_style.as_style_ref();
                let mut desc_entries = if dyn_state.base_style.has_descendant_combinator() {
                    base_sref.descendant_entries_for_ctx(&ctx)
                } else {
                    Vec::new()
                };
                let mut direct_entries = if dyn_state.base_style.has_direct_child_combinator() {
                    base_sref.direct_child_entries_for_ctx(&ctx)
                } else {
                    Vec::new()
                };
                if !desc_ops.is_empty() {
                    iss_core::forward_nested_inherited(&desc_ops, &ctx, false, &mut desc_entries);
                    iss_core::forward_nested_inherited(&desc_ops, &ctx, true, &mut direct_entries);
                }
                if !direct_ops.is_empty() {
                    iss_core::forward_nested_inherited(&direct_ops, &ctx, false, &mut desc_entries);
                    iss_core::forward_nested_inherited(&direct_ops, &ctx, true, &mut direct_entries);
                }
                // Propagate matching `**:text-<color>` (including `dark:**:text-*`, `md:**:text-*`,
                // `hover:**:text-*`, `**:text-(--var)`) down to native Iced `Text` children via
                // `renderer::Style`.
                if effective.hot.text_color_opt().is_none() && !desc_entries.is_empty() {
                    let has_text_desc = desc_entries
                        .iter()
                        .any(|e| e.theme_var.is_some() || matches!(e.op, StyleOp::TextColor(_)));
                    if has_text_desc {
                        let resolved = crate::selector_ctx::resolve_cascaded_style(
                            &iss_core::IssStyle::EMPTY,
                            &ctx,
                            &desc_entries,
                            &[],
                        );
                        if let Some(c) = resolved.hot.text_color_opt() {
                            effective.apply_op(StyleOp::TextColor(c));
                        }
                    }
                }
                // Live CSS `transition-*` interpolation (zero overhead when `has_transition == false`
                // and zero `effective.clone()` when target env did not change).
                let transition_target = if dyn_state.has_transition {
                    let target_snapshot = if needs_transition_target {
                        Some(Box::new(effective.clone()))
                    } else {
                        None
                    };
                    if let Some(tr) = box_st.transition.as_deref() {
                        if let Some(ref act) = tr.active {
                            let elapsed_ms = match (act.started_at, tr.last_now) {
                                (Some(start), Some(now)) => {
                                    now.saturating_duration_since(start).as_secs_f32() * 1000.0
                                }
                                _ => 0.0,
                            };
                            if elapsed_ms < act.total_ms {
                                effective = crate::animations::interpolate_styles(
                                    &act.from_style,
                                    &effective,
                                    elapsed_ms,
                                );
                            }
                        }
                    }
                    target_snapshot
                } else {
                    None
                };

                // Live Tailwind keyframe animations (`animate-spin`, `animate-ping`,
                // `animate-pulse`, `animate-bounce`) advancing on `RedrawRequested(now)` while
                // honoring `motion-reduce:animate-none` and `animate-none` with zero idle CPU.
                let active_animation = if dyn_state.has_animation {
                    let preset = effective
                        .get_animation()
                        .filter(|&p| crate::widgets::is_live_animation_preset(p));
                    if let Some(p) = preset {
                        let elapsed_secs = box_st
                            .animation
                            .as_deref()
                            .filter(|c| c.preset == p)
                            .map_or(0.0, AnimationClock::elapsed_secs);
                        crate::animations::apply_animation_time_in_place(
                            &mut effective,
                            elapsed_secs,
                        );
                    }
                    preset
                } else {
                    None
                };

                let is_hidden = effective.is_hidden();
                let rtl = ctx.direction.is_rtl();
                let eff_has_pseudo = effective.as_style_ref().has_before_or_after();

                let (inflow_pseudos, abs_pseudos) =
                    if want_pseudos && (dyn_state.has_pseudo || eff_has_pseudo) && !is_hidden {
                        let sref = if eff_has_pseudo {
                            effective.as_style_ref()
                        } else {
                            pseudo_src.as_style_ref()
                        };
                        let before_opt = resolve_generated_pseudo_style(
                            &sref,
                            &effective,
                            PseudoElement::Before,
                            &ctx,
                        );
                        let after_opt = resolve_generated_pseudo_style(
                            &sref,
                            &effective,
                            PseudoElement::After,
                            &ctx,
                        );
                        let (before_inflow, before_abs) = match before_opt {
                            Some(ps) if is_pseudo_absolute(&ps) => (None, Some(ps)),
                            Some(ps) => (Some(ps), None),
                            None => (None, None),
                        };
                        let (after_inflow, after_abs) = match after_opt {
                            Some(ps) if is_pseudo_absolute(&ps) => (None, Some(ps)),
                            Some(ps) => (Some(ps), None),
                            None => (None, None),
                        };
                        let inflow = if before_inflow.is_some() || after_inflow.is_some() {
                            let vertical = before_inflow.as_ref().is_some_and(is_pseudo_block)
                                || after_inflow.as_ref().is_some_and(is_pseudo_block);
                            let eff_ref = effective.as_style_ref();
                            let gap = if vertical {
                                eff_ref.gap_y().unwrap_or(0.0)
                            } else {
                                eff_ref.gap_x().unwrap_or(0.0)
                            };
                            let align_items = eff_ref.align_items().unwrap_or(AlignItems::Center);
                            Some(InflowPseudos {
                                before: before_inflow,
                                after: after_inflow,
                                vertical,
                                rtl,
                                gap,
                                align_items,
                            })
                        } else {
                            None
                        };
                        let abs = if before_abs.is_some() || after_abs.is_some() {
                            Some(AbsPseudos {
                                before: before_abs,
                                after: after_abs,
                                rtl,
                            })
                        } else {
                            None
                        };
                        (inflow, abs)
                    } else {
                        (None, None)
                    };

                let has_inflow_pseudos = inflow_pseudos.as_ref().is_some_and(|p| !p.is_empty());
                let (eff_ax, eff_ay) = if dyn_state.resolve_alignment_from_effective {
                    crate::widgets::resolve_box_alignment(&effective.as_style_ref(), false)
                } else {
                    (dyn_state.align_x_override, dyn_state.align_y_override)
                };
                let mut cfg = build_selector_box_cfg(
                    &effective,
                    eff_ax,
                    eff_ay,
                    dyn_state.skip_user_padding,
                    rtl,
                    dyn_state.content_is_layout_delegate && !has_inflow_pseudos,
                );
                if dyn_state.content_is_block_auto_width && !has_inflow_pseudos {
                    let eff_ref = effective.as_style_ref();
                    cfg.meta.block_auto_width =
                        matches!(eff_ref.effective_width(), None | Some(IssLength::Auto))
                            && eff_ref.display() != Some(iss_core::Display::InlineFlex);
                }
                let visual_hash = cfg.visual_hash(true, true, true);
                let is_query_container = effective.is_query_container();
                let container_name = effective
                    .container_name()
                    .filter(|s| !s.is_empty())
                    .map(InlineStr::<24>::from_str);
                let layout_override = if dyn_state.content_is_layout_delegate {
                    Some(DynamicLayoutOverride::from_style(&effective))
                } else {
                    None
                };

                let cached = Rc::new(CachedResolvedBox {
                    env_key: full_env_key,
                    theme_guard: crate::theme_scope::ThemeCacheGuard::capture(),
                    has_pseudos_computed: !(dyn_state.has_pseudo || inherited_active)
                        || want_pseudos,
                    cfg,
                    visual_hash,
                    is_hidden,
                    is_query_container,
                    container_name,
                    layout_override,
                    inflow_pseudos,
                    abs_pseudos,
                    self_states,
                    desc_states,
                    desc_attrs,
                    desc_entries,
                    direct_entries,
                    suppress_native_child: child_hint.is_some(),
                    active_animation,
                });
                *box_st.resolve_cache.borrow_mut() = Some(Rc::clone(&cached));

                ResolvedBox {
                    data: ResolvedBoxData::Cached(cached),
                    base_env_key,
                    transition_target,
                }
            }
        }
    }

    pub(super) fn make_initial_tree_state(&self) -> IssBoxTreeState {
        match &self.mode {
            IssBoxMode::Static(cfg) => {
                let mut st = IssBoxTreeState::new_static(cfg.meta);
                st.visual_hash = cfg.visual_hash(true, true, true);
                st
            }
            IssBoxMode::StaticLogical(pair) => {
                let rtl = crate::selector_ctx::is_current_direction_rtl();
                let cfg = if rtl { &pair.1 } else { &pair.0 };
                let mut st = IssBoxTreeState::new_static(cfg.meta);
                st.visual_hash = cfg.visual_hash(true, true, true);
                st.last_rtl = rtl;
                st
            }
            IssBoxMode::Dynamic(dyn_state) => {
                let attrs = if dyn_state.forced_state.attrs().is_empty() {
                    None
                } else {
                    Some(dyn_state.forced_state.attrs().into())
                };
                let sel = IssSelectorTreeState::new(
                    *dyn_state.base_style.selector_markers(),
                    dyn_state.forced_state.flags(),
                    attrs,
                    dyn_state.is_empty,
                    style_may_be_hidden(&dyn_state.base_style),
                )
                .with_hints(dyn_state.has_hover_effect, dyn_state.has_single_pass_hazard);
                IssBoxTreeState::new_dynamic(
                    dyn_state.initial_meta(),
                    sel,
                    dyn_state.cond_flags,
                )
            }
        }
    }
}

impl<'a, Message, Theme, Renderer> From<IssBox<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: adv_text::Renderer<Font = Font>
        + adv_image::Renderer<Handle = widget_image::Handle>
        + 'static,
{
    fn from(b: IssBox<'a, Message, Theme, Renderer>) -> Self {
        Element::new(b)
    }
}

// ============================================================================
// Zero-`unsafe` Generic Focus Reporting & Iced `Operation::focusable` Probing
// ============================================================================

const FOCUS_BIT_HAS_DIRECT: u8 = 1 << 0;
const FOCUS_BIT_DIRECT_FOCUSED: u8 = 1 << 1;
const FOCUS_BIT_DIRECT_VISIBLE: u8 = 1 << 2;
const FOCUS_BIT_DESCENDANT_FOCUSED: u8 = 1 << 3;
const FOCUS_BIT_HAS_DESCENDANT_REPORT: u8 = 1 << 4;

/// Reports live focus state from a custom focusable widget during `Widget::update` or
/// `Widget::operate` so an enclosing [`IssBox`] or [`crate::IssSurface`] activates `focus:*`,
/// `focus-visible:*`, and ancestor `focus-within:*` automatically.
///
/// Widgets that implement standard Iced [`Operation::focusable`] are also detected automatically
/// without needing to call this hook; calling `report_focused` overrides or supplements probing
/// with zero heap allocation.
#[inline]
pub fn report_focused(focused: bool) {
    report_focus_visible(focused, focused);
}

/// Like [`report_focused`], allowing custom widgets to distinguish pointer focus
/// (`focused = true, focus_visible = false`) from keyboard/focus-visible focus
/// (`focused = true, focus_visible = true`).
#[inline]
pub fn report_focus_visible(focused: bool, focus_visible: bool) {
    crate::frame_context::FrameContext::with(|ctx| {
        let slot = &ctx.focus_report_slot;
        let mut bits =
            slot.get() & (FOCUS_BIT_DESCENDANT_FOCUSED | FOCUS_BIT_HAS_DESCENDANT_REPORT);
        bits |= FOCUS_BIT_HAS_DIRECT;
        if focused {
            bits |= FOCUS_BIT_DIRECT_FOCUSED;
            if focus_visible {
                bits |= FOCUS_BIT_DIRECT_VISIBLE;
            }
        }
        slot.set(bits);
    });
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct FocusReport {
    pub(crate) has_direct: bool,
    pub(crate) direct_focused: bool,
    pub(crate) direct_focus_visible: bool,
    pub(crate) has_descendant_report: bool,
    pub(crate) descendant_focused: bool,
}

/// Zero-allocation RAII focus report collector pushed around child `update` / `operate` calls.
pub(crate) struct FocusReportGuard {
    prev: u8,
    finished: bool,
}

impl FocusReportGuard {
    #[inline]
    pub(crate) fn enter() -> Self {
        let prev = crate::frame_context::FrameContext::with(|ctx| ctx.focus_report_slot.replace(0));
        Self {
            prev,
            finished: false,
        }
    }

    #[inline]
    pub(crate) fn finish(mut self) -> FocusReport {
        self.finished = true;
        let cur = crate::frame_context::FrameContext::with(|ctx| {
            let s = &ctx.focus_report_slot;
            let c = s.get();
            let mut next_parent = self.prev;
            if (c & (FOCUS_BIT_HAS_DIRECT | FOCUS_BIT_HAS_DESCENDANT_REPORT)) != 0 {
                next_parent |= FOCUS_BIT_HAS_DESCENDANT_REPORT;
            }
            if (c & (FOCUS_BIT_DIRECT_FOCUSED | FOCUS_BIT_DESCENDANT_FOCUSED)) != 0 {
                next_parent |= FOCUS_BIT_DESCENDANT_FOCUSED;
            }
            s.set(next_parent);
            c
        });
        FocusReport {
            has_direct: (cur & FOCUS_BIT_HAS_DIRECT) != 0,
            direct_focused: (cur & FOCUS_BIT_DIRECT_FOCUSED) != 0,
            direct_focus_visible: (cur & FOCUS_BIT_DIRECT_VISIBLE) != 0,
            has_descendant_report: (cur & FOCUS_BIT_HAS_DESCENDANT_REPORT) != 0,
            descendant_focused: (cur & FOCUS_BIT_DESCENDANT_FOCUSED) != 0,
        }
    }

    /// Marks the currently active parent focus-report slot as having a focused descendant.
    #[inline]
    pub(crate) fn propagate_descendant_focused() {
        crate::frame_context::FrameContext::with(|ctx| {
            let s = &ctx.focus_report_slot;
            s.set(s.get() | FOCUS_BIT_DESCENDANT_FOCUSED | FOCUS_BIT_HAS_DESCENDANT_REPORT);
        });
    }
}

impl Drop for FocusReportGuard {
    #[inline]
    fn drop(&mut self) {
        if !self.finished {
            crate::frame_context::FrameContext::with(|ctx| ctx.focus_report_slot.set(self.prev));
        }
    }
}

#[inline]
pub(crate) fn in_focus_probe() -> bool {
    crate::frame_context::FrameContext::with(|ctx| ctx.in_focus_probe.get())
}

#[inline]
pub(crate) fn is_focus_relevant_event(event: &Event) -> bool {
    matches!(
        event,
        Event::Mouse(mouse::Event::ButtonPressed(_) | mouse::Event::ButtonReleased(_))
            | Event::Keyboard(_)
            | Event::Touch(_)
            | Event::Window(window::Event::Focused | window::Event::Unfocused)
    )
}

struct FocusProbe {
    depth: u32,
    saw_focusable: bool,
    direct_focused: bool,
    descendant_focused: bool,
}

impl Operation for FocusProbe {
    fn container(&mut self, _id: Option<&Id>, _bounds: Rectangle) {}

    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        self.depth += 1;
        operate(self);
        self.depth -= 1;
    }

    fn focusable(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        self.saw_focusable = true;
        if state.is_focused() {
            if self.depth == 0 {
                self.direct_focused = true;
            } else {
                self.descendant_focused = true;
            }
        }
    }
}

/// Probes a child widget subtree using standard Iced [`Operation::focusable`] without recursion.
///
/// Returns `Some((direct_focused, descendant_focused))` when at least one `Focusable` widget
/// exists in the subtree, or `None` when none exist.
pub(crate) fn probe_child_focus<Message, Theme, Renderer>(
    content: &mut Element<'_, Message, Theme, Renderer>,
    child_tree: &mut Tree,
    content_layout: Layout<'_>,
    renderer: &Renderer,
) -> Option<(bool, bool)>
where
    Renderer: iced::advanced::Renderer,
{
    if in_focus_probe() {
        return None;
    }
    struct ProbeGuard(bool);
    impl Drop for ProbeGuard {
        #[inline]
        fn drop(&mut self) {
            crate::frame_context::FrameContext::with(|ctx| ctx.in_focus_probe.set(self.0));
        }
    }
    let prev = crate::frame_context::FrameContext::with(|ctx| ctx.in_focus_probe.replace(true));
    let _g = ProbeGuard(prev);
    let mut probe = FocusProbe {
        depth: 0,
        saw_focusable: false,
        direct_focused: false,
        descendant_focused: false,
    };
    content
        .as_widget_mut()
        .operate(child_tree, content_layout, renderer, &mut probe);
    probe
        .saw_focusable
        .then_some((probe.direct_focused, probe.descendant_focused))
}

/// Single-pass `Operation` proxy that forwards every `Operation` method 1-to-1 to `inner`
/// (preserving early-stopping, `operation::scope`, `scroll_to`, `text_input`, `custom`, etc.)
/// while sniffing `Focusable::is_focused()` AFTER `inner.focusable(...)` runs, eliminating any
/// second traversal pass during `Widget::operate`.
struct FocusSniffOperation<'a> {
    inner: &'a mut dyn Operation,
    depth: u32,
    saw_focusable: bool,
    direct_focused: bool,
    descendant_focused: bool,
}

impl Operation for FocusSniffOperation<'_> {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        let next_depth = self.depth + 1;
        let saw_focusable = &mut self.saw_focusable;
        let direct_focused = &mut self.direct_focused;
        let descendant_focused = &mut self.descendant_focused;
        self.inner.traverse(&mut |next_inner| {
            let mut nested = FocusSniffOperation {
                inner: next_inner,
                depth: next_depth,
                saw_focusable: false,
                direct_focused: false,
                descendant_focused: false,
            };
            operate(&mut nested);
            *saw_focusable |= nested.saw_focusable;
            *direct_focused |= nested.direct_focused;
            *descendant_focused |= nested.descendant_focused;
        });
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        self.inner.container(id, bounds);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content_bounds: Rectangle,
        translation: Vector,
        state: &mut dyn Scrollable,
    ) {
        self.inner
            .scrollable(id, bounds, content_bounds, translation, state);
    }

    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, state: &mut dyn Focusable) {
        self.inner.focusable(id, bounds, state);
        self.saw_focusable = true;
        if state.is_focused() {
            if self.depth == 0 {
                self.direct_focused = true;
            } else {
                self.descendant_focused = true;
            }
        }
    }

    fn text_input(&mut self, id: Option<&Id>, bounds: Rectangle, state: &mut dyn TextInput) {
        self.inner.text_input(id, bounds, state);
    }

    fn text(&mut self, id: Option<&Id>, bounds: Rectangle, text: &str) {
        self.inner.text(id, bounds, text);
    }

    fn custom(&mut self, id: Option<&Id>, bounds: Rectangle, state: &mut dyn std::any::Any) {
        self.inner.custom(id, bounds, state);
    }

    fn finish(&self) -> Outcome<()> {
        self.inner.finish()
    }
}

/// Runs `operation.container(None, surface_bounds)` + `operation.traverse(...)` on `content` in
/// a SINGLE pass while updating `IssBoxTreeState` focus flags for dynamic boxes.
#[allow(clippy::too_many_arguments)]
pub(crate) fn operate_box_content<Message, Theme, Renderer>(
    tree: &mut Tree,
    content: &mut Element<'_, Message, Theme, Renderer>,
    surface_bounds: Rectangle,
    content_layout: Layout<'_>,
    renderer: &Renderer,
    operation: &mut dyn Operation,
    is_dynamic: bool,
    is_layout_delegate: bool,
) where
    Renderer: iced::advanced::Renderer,
{
    operation.container(None, surface_bounds);
    if !is_dynamic || in_focus_probe() {
        operation.traverse(&mut |op| {
            content
                .as_widget_mut()
                .operate(&mut tree.children[0], content_layout, renderer, op);
        });
        return;
    }

    let mut saw_focusable = false;
    let mut direct_focused = false;
    let mut descendant_focused = false;
    let focus_guard = FocusReportGuard::enter();
    operation.traverse(&mut |op| {
        let mut sniff = FocusSniffOperation {
            inner: op,
            depth: 0,
            saw_focusable: false,
            direct_focused: false,
            descendant_focused: false,
        };
        content
            .as_widget_mut()
            .operate(&mut tree.children[0], content_layout, renderer, &mut sniff);
        saw_focusable |= sniff.saw_focusable;
        direct_focused |= sniff.direct_focused;
        descendant_focused |= sniff.descendant_focused;
    });
    let report = focus_guard.finish();

    if report.has_direct {
        let st = tree.state.downcast_mut::<IssBoxTreeState>();
        st.live_focused = report.direct_focused && !is_layout_delegate;
        st.live_focus_visible = report.direct_focus_visible && !is_layout_delegate;
        st.live_focus_within =
            report.descendant_focused || (report.direct_focused && is_layout_delegate);
    } else if saw_focusable {
        let st = tree.state.downcast_mut::<IssBoxTreeState>();
        st.live_focused = direct_focused && !is_layout_delegate;
        st.live_focus_visible = st.live_focused;
        st.live_focus_within =
            descendant_focused || (direct_focused && is_layout_delegate) || report.descendant_focused;
    } else if report.has_descendant_report {
        let st = tree.state.downcast_mut::<IssBoxTreeState>();
        st.live_focus_within = report.descendant_focused;
    }

    let st = tree.state.downcast_ref::<IssBoxTreeState>();
    if st.live_focused || st.live_focus_within {
        FocusReportGuard::propagate_descendant_focused();
    }
}

/// Synchronizes `live_focused`, `live_focus_visible`, and `live_focus_within` on `IssBoxTreeState`
/// from an explicit [`FocusReport`] and/or a [`probe_child_focus`] pass.
///
/// Returns `true` if any focus flag changed.
pub(crate) fn sync_box_focus_state<Message, Theme, Renderer>(
    tree: &mut Tree,
    content: &mut Element<'_, Message, Theme, Renderer>,
    content_layout: Layout<'_>,
    renderer: &Renderer,
    report: FocusReport,
    allow_probe: bool,
    is_layout_delegate: bool,
) -> bool
where
    Renderer: iced::advanced::Renderer,
{
    let (prev_f, prev_fv, prev_fw) = {
        let st = tree.state.downcast_ref::<IssBoxTreeState>();
        (st.live_focused, st.live_focus_visible, st.live_focus_within)
    };

    if report.has_direct {
        let st = tree.state.downcast_mut::<IssBoxTreeState>();
        st.live_focused = report.direct_focused && !is_layout_delegate;
        st.live_focus_visible = report.direct_focus_visible && !is_layout_delegate;
        st.live_focus_within =
            report.descendant_focused || (report.direct_focused && is_layout_delegate);
    } else if allow_probe {
        if let Some((direct, desc)) =
            probe_child_focus(content, &mut tree.children[0], content_layout, renderer)
        {
            let st = tree.state.downcast_mut::<IssBoxTreeState>();
            st.live_focused = direct && !is_layout_delegate;
            st.live_focus_visible = st.live_focused;
            st.live_focus_within =
                desc || (direct && is_layout_delegate) || report.descendant_focused;
        } else if report.has_descendant_report {
            let st = tree.state.downcast_mut::<IssBoxTreeState>();
            st.live_focus_within = report.descendant_focused;
        }
    } else if report.has_descendant_report {
        let st = tree.state.downcast_mut::<IssBoxTreeState>();
        st.live_focus_within = report.descendant_focused;
    }

    let st = tree.state.downcast_ref::<IssBoxTreeState>();
    if st.live_focused || st.live_focus_within {
        FocusReportGuard::propagate_descendant_focused();
    }
    st.live_focused != prev_f
        || st.live_focus_visible != prev_fv
        || st.live_focus_within != prev_fw
}
