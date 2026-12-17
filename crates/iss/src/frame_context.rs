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
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
use crate::backend::BackendFrameState;
use crate::backgrounds::BgRasterCache;
use crate::borders::patterned::CachedBorderEntry;
use crate::container_query::{ContainerQueryFrame, DynamicLayoutOverride};
use crate::decorators::RoundedClipRect;
use crate::effects::shadows::{EffectsScratch, ShadowCache};
use crate::interactivity::CapturedVerticalRail;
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

/// Scoped multi-column text fragmentation context passed from [`crate::IssColumns`] into
/// [`crate::IssText`] so a multi-line paragraph flows naturally across columns instead of
/// behaving as an indivisible monolith.
#[derive(Debug, Clone, Copy)]
pub(crate) struct MultiColTextCtx {
    pub(crate) col_count: usize,
    pub(crate) col_w: f32,
    pub(crate) col_gap: f32,
    pub(crate) max_col_h: Option<f32>,
    pub(crate) balance: bool,
}

/// Scoped RAII guard for [`FrameContext::multicol_text_ctx`].
pub(crate) struct MultiColTextGuard {
    prev_ctx: Option<MultiColTextCtx>,
    prev_used: usize,
}

impl MultiColTextGuard {
    #[inline]
    pub(crate) fn enter(ctx: MultiColTextCtx) -> Self {
        FrameContext::with(|fc| {
            let prev_ctx = fc.multicol_text_ctx.replace(Some(ctx));
            let prev_used = fc.multicol_text_used_cols.replace(0);
            Self {
                prev_ctx,
                prev_used,
            }
        })
    }

    #[inline]
    pub(crate) fn used_cols(&self) -> usize {
        FrameContext::with(|fc| fc.multicol_text_used_cols.get())
    }
}

impl Drop for MultiColTextGuard {
    fn drop(&mut self) {
        let _ = FrameContext::try_with(|fc| {
            fc.multicol_text_ctx.set(self.prev_ctx);
            fc.multicol_text_used_cols.set(self.prev_used);
        });
    }
}

/// Scoped RAII guard probing the first-line text baseline offset inside a grid/flex child.
pub(crate) struct FirstBaselineProbeGuard {
    prev_active: bool,
    prev_local_y: Option<f32>,
}

impl FirstBaselineProbeGuard {
    #[inline]
    pub(crate) fn enter() -> Self {
        FrameContext::with(|fc| {
            let prev_active = fc.first_baseline_probe_active.replace(true);
            let prev_local_y = fc.first_baseline_local_y.replace(None);
            Self {
                prev_active,
                prev_local_y,
            }
        })
    }

    #[inline]
    pub(crate) fn take_local_baseline(&self) -> Option<f32> {
        FrameContext::with(|fc| fc.first_baseline_local_y.get())
    }
}

impl Drop for FirstBaselineProbeGuard {
    fn drop(&mut self) {
        let _ = FrameContext::try_with(|fc| {
            fc.first_baseline_probe_active.set(self.prev_active);
            fc.first_baseline_local_y.set(self.prev_local_y);
        });
    }
}

/// Single active floated box exclusion band in local coordinate space of the enclosing
/// `IssFloatFlow` or non-BFC descendant block.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FloatExclusion {
    pub(crate) is_right: bool,
    /// Margin-box exclusion rectangle in current local coordinates.
    pub(crate) rect: Rectangle,
    /// Border-box rectangle (inside float margins) for `shape-outside: circle(...)` geometry.
    pub(crate) border_rect: Rectangle,
    pub(crate) shape: iss_core::ShapeOutside,
}

/// Scoped list of active float exclusions propagated into line-by-line text shaping and
/// shifted across non-BFC descendant block borders/padding.
#[derive(Debug, Clone, Default)]
pub(crate) struct FloatExclusionList {
    pub(crate) entries: Vec<FloatExclusion>,
}

impl FloatExclusionList {
    #[inline]
    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Shifts all active float exclusions into a child box starting at `(dx, dy)`.
    pub(crate) fn shifted(&self, dx: f32, dy: f32) -> Self {
        let mut out = Vec::with_capacity(self.entries.len());
        for &e in &self.entries {
            let rect = Rectangle {
                x: e.rect.x - dx,
                y: e.rect.y - dy,
                width: e.rect.width,
                height: e.rect.height,
            };
            if rect.y + rect.height <= 1e-4 {
                continue;
            }
            let border_rect = Rectangle {
                x: e.border_rect.x - dx,
                y: e.border_rect.y - dy,
                width: e.border_rect.width,
                height: e.border_rect.height,
            };
            out.push(FloatExclusion {
                is_right: e.is_right,
                rect,
                border_rect,
                shape: e.shape,
            });
        }
        Self { entries: out }
    }

    /// Computes available horizontal `(lx, rx)` line-box bounds for vertical span `[y0..y1]`.
    pub(crate) fn band_edges(&self, y0: f32, y1: f32, avail_w: f32) -> (f32, f32) {
        let mut lx: f32 = 0.0;
        let mut rx: f32 = avail_w;
        for e in &self.entries {
            if e.rect.y < y1 && e.rect.y + e.rect.height > y0 + 1e-4 {
                if let Some(frac) = e.shape.circle_fraction() {
                    let cx = e.border_rect.x + e.border_rect.width * 0.5;
                    let cy = e.border_rect.y + e.border_rect.height * 0.5;
                    let r = e.border_rect.width.min(e.border_rect.height) * frac;
                    let dy = if cy < y0 {
                        y0 - cy
                    } else if cy > y1 {
                        cy - y1
                    } else {
                        0.0
                    };
                    if dy < r {
                        let dx = (r * r - dy * dy).sqrt();
                        if e.is_right {
                            let ml = (e.border_rect.x - e.rect.x).max(0.0);
                            rx = rx.min((cx - dx - ml).max(e.rect.x));
                        } else {
                            let mr = ((e.rect.x + e.rect.width)
                                - (e.border_rect.x + e.border_rect.width))
                                .max(0.0);
                            lx = lx.max((cx + dx + mr).min(e.rect.x + e.rect.width));
                        }
                    }
                } else if e.is_right {
                    rx = rx.min(e.rect.x);
                } else {
                    lx = lx.max(e.rect.x + e.rect.width);
                }
            }
        }
        let safe_w = if avail_w.is_finite() {
            avail_w.max(0.0)
        } else {
            0.0
        };
        let lx = if lx.is_finite() {
            lx.clamp(0.0, safe_w)
        } else {
            0.0
        };
        let rx = if rx.is_finite() {
            rx.clamp(lx, safe_w)
        } else {
            safe_w
        };
        (lx, rx)
    }

    /// Lightweight deterministic signature over active exclusions for text layout cache keys.
    pub(crate) fn signature(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for e in &self.entries {
            let vals = [
                u32::from(e.is_right),
                e.rect.x.to_bits(),
                e.rect.y.to_bits(),
                e.rect.width.to_bits(),
                e.rect.height.to_bits(),
                e.border_rect.x.to_bits(),
                e.border_rect.y.to_bits(),
                match e.shape {
                    iss_core::ShapeOutside::None => 0,
                    iss_core::ShapeOutside::Circle(bp) => 10_000 + u32::from(bp),
                    iss_core::ShapeOutside::Ellipse => 2,
                    iss_core::ShapeOutside::MarginBox => 3,
                },
            ];
            for v in vals {
                h ^= u64::from(v);
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
        }
        h
    }
}

/// Scoped RAII guard pushing a [`FloatExclusionList`] onto [`FrameContext::float_exclusions`].
pub(crate) struct FloatExclusionGuard {
    pushed: bool,
}

impl FloatExclusionGuard {
    #[inline]
    pub(crate) fn push(list: FloatExclusionList) -> Self {
        FrameContext::with(|ctx| {
            ctx.float_exclusions.borrow_mut().push(list);
        });
        Self { pushed: true }
    }

    #[inline]
    pub(crate) fn none() -> Self {
        Self { pushed: false }
    }
}

impl Drop for FloatExclusionGuard {
    fn drop(&mut self) {
        if self.pushed {
            let _ = FrameContext::try_with(|ctx| {
                ctx.float_exclusions.borrow_mut().pop();
            });
        }
    }
}

/// RAII marker for a throwaway layout probe that does not change the probe mode (for example a
/// `max-content` width measurement): widgets observing `throwaway_probe_depth > 0` skip writing
/// draw-time state so the probe cannot corrupt the final layout.
pub(crate) struct ThrowawayProbeGuard;

impl ThrowawayProbeGuard {
    #[inline]
    pub(crate) fn enter() -> Self {
        FrameContext::with(|ctx| {
            ctx.throwaway_probe_depth
                .set(ctx.throwaway_probe_depth.get().saturating_add(1));
        });
        Self
    }
}

impl Drop for ThrowawayProbeGuard {
    fn drop(&mut self) {
        let _ = FrameContext::try_with(|ctx| {
            ctx.throwaway_probe_depth
                .set(ctx.throwaway_probe_depth.get().saturating_sub(1));
        });
    }
}

/// Scoped RAII guard for [`FrameContext::layout_probe_mode`].
pub(crate) struct LayoutProbeGuard {
    prev: LayoutProbeMode,
    entered_probe: bool,
}

impl LayoutProbeGuard {
    #[inline]
    pub(crate) fn enter(mode: LayoutProbeMode) -> Self {
        let entered_probe = mode != LayoutProbeMode::Normal;
        let prev = FrameContext::with(|ctx| {
            if entered_probe {
                ctx.throwaway_probe_depth
                    .set(ctx.throwaway_probe_depth.get().saturating_add(1));
            }
            ctx.layout_probe_mode.replace(mode)
        });
        Self {
            prev,
            entered_probe,
        }
    }
}

impl Drop for LayoutProbeGuard {
    fn drop(&mut self) {
        let _ = FrameContext::try_with(|ctx| {
            ctx.layout_probe_mode.set(self.prev);
            if self.entered_probe {
                ctx.throwaway_probe_depth
                    .set(ctx.throwaway_probe_depth.get().saturating_sub(1));
            }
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
    prev_stretch_axis: u8,
}

impl FlexItemLayoutGuard {
    #[inline]
    pub(crate) fn enter(active: bool) -> Self {
        Self::enter_with_stretch(active, 0)
    }

    /// Enters flex-item layout tracking with an optional `items-stretch` cross axis hint
    /// (`0` = none, `1` = width stretched by `items-stretch`, `2` = height stretched by `items-stretch`).
    #[inline]
    pub(crate) fn enter_with_stretch(active: bool, stretch_axis: u8) -> Self {
        FrameContext::with(|ctx| {
            let prev = ctx.in_flex_item_layout.replace(active);
            let prev_stretch_axis = ctx.flex_cross_stretch_axis.replace(stretch_axis);
            Self {
                prev,
                prev_stretch_axis,
            }
        })
    }
}

impl Drop for FlexItemLayoutGuard {
    fn drop(&mut self) {
        let _ = FrameContext::try_with(|ctx| {
            ctx.in_flex_item_layout.set(self.prev);
            ctx.flex_cross_stretch_axis.set(self.prev_stretch_axis);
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
    pub(crate) writing_mode: Option<iss_core::WritingMode>,
    pub(crate) text_orientation: Option<iss_core::TextOrientation>,
}

impl InheritedTypoFrame {
    /// Extracts any inherited/propagated typography properties directly from an already-resolved
    /// [`iss_core::ComputedStyle`] (ZERO extra `compute_default()` calls).
    pub(crate) fn from_computed(
        style: &iss_core::StyleRef<'_>,
        computed: &iss_core::ComputedStyle,
    ) -> Option<Self> {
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
        let has_wm = mask.contains(iss_core::schema::PropId::WritingMode);
        let has_to = mask.contains(iss_core::schema::PropId::TextOrientation);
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
            || has_tt
            || has_wm
            || has_to)
        {
            return None;
        }
        let reset = computed.text.reset.as_deref();
        let text_shadows = if has_ts {
            Some(reset.map_or(iss_core::values::BoxShadowList::EMPTY, |r| {
                r.text_shadows.clone()
            }))
        } else {
            None
        };
        Some(Self {
            text_shadows,
            decoration_line: has_dec_line.then(|| reset.map_or(iss_core::TextDecorationLine::NONE, |r| r.decoration_line)),
            decoration_color: has_dec_col.then(|| style.decoration_color()).flatten(),
            decoration_style: has_dec_st.then(|| reset.map(|r| r.decoration_style)).flatten(),
            decoration_thickness: has_dec_th.then(|| reset.map(|r| r.decoration_thickness)).flatten(),
            underline_offset: has_uo.then(|| reset.map(|r| r.underline_offset)).flatten(),
            decoration_skip_ink: has_skip.then(|| reset.map(|r| r.decoration_skip_ink)).flatten(),
            line_clamp: has_lc.then(|| reset.map(|r| r.line_clamp)).flatten(),
            letter_spacing: has_ls.then(|| style.letter_spacing()).flatten(),
            word_spacing: has_ws.then(|| style.word_spacing()).flatten(),
            text_transform: has_tt.then_some(computed.text.env.text_transform),
            writing_mode: has_wm.then_some(computed.text.env.writing_mode),
            text_orientation: has_to.then_some(computed.text.env.text_orientation),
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
            writing_mode: self.writing_mode.or(parent.writing_mode),
            text_orientation: self.text_orientation.or(parent.text_orientation),
        }
    }
}

/// Inherited list typography scope propagated from [`crate::typography::IssList`] (`<ul>`/`<ol>`)
/// down to descendant [`crate::IssText`] list items so bare `<li>` items inherit font, size,
/// line-height, and text color cleanly while still allowing per-item overrides.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ListScope {
    pub(crate) font_override: crate::typography::FontOverride,
    pub(crate) font_size: Option<f32>,
    pub(crate) line_height: Option<iss_core::LineHeight>,
    pub(crate) text_color: Option<iced::Color>,
}

impl ListScope {
    #[inline]
    pub(crate) fn is_empty(&self) -> bool {
        self.font_size.is_none()
            && self.line_height.is_none()
            && self.text_color.is_none()
            && self.font_override.family.is_none()
            && self.font_override.weight.is_none()
            && self.font_override.stretch.is_none()
            && self.font_override.style.is_none()
    }

    pub(crate) fn merge_with_parent(&self, parent: &Self) -> Self {
        Self {
            font_override: crate::typography::FontOverride {
                family: self.font_override.family.or(parent.font_override.family),
                weight: self.font_override.weight.or(parent.font_override.weight),
                stretch: self.font_override.stretch.or(parent.font_override.stretch),
                style: self.font_override.style.or(parent.font_override.style),
            },
            font_size: self.font_size.or(parent.font_size),
            line_height: self.line_height.or(parent.line_height),
            text_color: self.text_color.or(parent.text_color),
        }
    }
}

/// Scoped RAII guard pushing a [`ListScope`] onto [`FrameContext`].
pub(crate) struct ListScopeGuard {
    pushed: bool,
}

impl ListScopeGuard {
    #[inline]
    pub(crate) fn push(scope: ListScope) -> Self {
        if scope.is_empty() {
            return Self { pushed: false };
        }
        FrameContext::with(|fc| {
            let mut stack = fc.list_scope_stack.borrow_mut();
            let merged = match stack.last() {
                Some(parent) => scope.merge_with_parent(parent),
                None => scope,
            };
            stack.push(merged);
        });
        Self { pushed: true }
    }
}

impl Drop for ListScopeGuard {
    #[inline]
    fn drop(&mut self) {
        if self.pushed {
            let _ = FrameContext::try_with(|fc| {
                fc.list_scope_stack.borrow_mut().pop();
            });
        }
    }
}

#[inline]
pub(crate) fn current_list_scope() -> Option<ListScope> {
    FrameContext::with(|fc| fc.list_scope_stack.borrow().last().copied())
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

/// Inherited form-control properties (`accent-color` and `color-scheme`) authored on an ancestor
/// container and propagated down the widget tree to descendant checkboxes, radios, and sliders.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct InheritedControlFrame {
    /// `Some(Some(c))` sets a concrete accent color, `Some(None)` resets via `accent-auto`,
    /// and `None` preserves the ancestor's inherited accent color.
    pub(crate) accent: Option<Option<iss_core::IssColor>>,
    /// `Some(cs)` overrides `color-scheme`, `None` preserves the ancestor's scheme.
    pub(crate) color_scheme: Option<iss_core::ColorScheme>,
}

/// Active resolved inherited form-control context on [`FrameContext::control_ctx_stack`].
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct InheritedControlCtx {
    pub(crate) accent: Option<iss_core::IssColor>,
    pub(crate) color_scheme: Option<iss_core::ColorScheme>,
}

/// Scoped RAII guard pushing an [`InheritedControlFrame`] onto [`FrameContext`].
pub(crate) struct ControlCtxGuard {
    pushed: bool,
}

impl ControlCtxGuard {
    #[inline]
    pub(crate) fn push(frame: Option<InheritedControlFrame>) -> Self {
        let Some(frame) = frame else {
            return Self { pushed: false };
        };
        FrameContext::with(|fc| {
            let mut stack = fc.control_ctx_stack.borrow_mut();
            let prev = stack.last().copied().unwrap_or_default();
            let merged = InheritedControlCtx {
                accent: match frame.accent {
                    Some(opt) => opt,
                    None => prev.accent,
                },
                color_scheme: frame.color_scheme.or(prev.color_scheme),
            };
            stack.push(merged);
            fc.control_ctx_depth.set(fc.control_ctx_depth.get() + 1);
        });
        Self { pushed: true }
    }
}

impl Drop for ControlCtxGuard {
    #[inline]
    fn drop(&mut self) {
        if self.pushed {
            let _ = FrameContext::try_with(|fc| {
                fc.control_ctx_stack.borrow_mut().pop();
                fc.control_ctx_depth
                    .set(fc.control_ctx_depth.get().saturating_sub(1));
            });
        }
    }
}

/// Returns the active inherited ancestor `accent-color` in O(1) (single branch when empty).
#[inline]
pub(crate) fn current_inherited_accent_color() -> Option<iss_core::IssColor> {
    FrameContext::with(|fc| {
        if fc.control_ctx_depth.get() == 0 {
            return None;
        }
        fc.control_ctx_stack.borrow().last().and_then(|c| c.accent)
    })
}

/// Returns the active inherited ancestor `color-scheme` in O(1) (single branch when empty).
#[inline]
pub(crate) fn current_inherited_color_scheme() -> Option<iss_core::ColorScheme> {
    FrameContext::with(|fc| {
        if fc.control_ctx_depth.get() == 0 {
            return None;
        }
        fc.control_ctx_stack
            .borrow()
            .last()
            .and_then(|c| c.color_scheme)
    })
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

/// Scoped RAII guard setting the live viewport dimensions when no explicit `with_media_prefs`
/// viewport override is active (e.g. root `IssBox::layout` / `draw` / `update`).
pub(crate) struct LiveViewportGuard {
    prev: Option<(f32, f32)>,
    active: bool,
}

impl LiveViewportGuard {
    #[inline]
    pub(crate) fn enter_if_unset(width: f32, height: f32) -> Self {
        if !(width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0) {
            return Self {
                prev: None,
                active: false,
            };
        }
        FrameContext::with(|fc| {
            if fc.live_viewport.get().is_some() || fc.has_media_override.get() {
                return Self {
                    prev: None,
                    active: false,
                };
            }
            let prev = fc.live_viewport.replace(Some((width, height)));
            Self { prev, active: true }
        })
    }
}

impl Drop for LiveViewportGuard {
    #[inline]
    fn drop(&mut self) {
        if self.active {
            let _ = FrameContext::try_with(|fc| {
                fc.live_viewport.set(self.prev);
            });
        }
    }
}

/// Scoped RAII guard propagating an ancestor's live `Arc<iss_core::TextEnv>` (`font-size`,
/// `line-height`, `color`, `direction`) down the widget tree so child `em`, `lh`, and
/// `currentColor` expressions resolve against real inherited typography.
pub(crate) struct TextEnvGuard {
    pushed: bool,
}

impl TextEnvGuard {
    #[inline]
    pub(crate) fn push(env: Arc<iss_core::TextEnv>) -> Self {
        FrameContext::with(|fc| {
            fc.text_env_stack.borrow_mut().push(env);
            fc.text_env_depth.set(fc.text_env_depth.get() + 1);
        });
        Self { pushed: true }
    }

    #[inline]
    pub(crate) const fn none() -> Self {
        Self { pushed: false }
    }
}

impl Drop for TextEnvGuard {
    #[inline]
    fn drop(&mut self) {
        if self.pushed {
            let _ = FrameContext::try_with(|fc| {
                fc.text_env_stack.borrow_mut().pop();
                fc.text_env_depth
                    .set(fc.text_env_depth.get().saturating_sub(1));
            });
        }
    }
}

/// Returns the inherited `font-size` (px) of the innermost ancestor that propagated its live
/// text environment through [`TextEnvGuard`], or the Tailwind Preflight root size (`16px`).
#[inline]
pub(crate) fn current_inherited_font_size_px() -> f32 {
    FrameContext::with(|fc| {
        fc.text_env_stack
            .borrow()
            .last()
            .map_or(iss_core::values::TextEnv::TAILWIND_PREFLIGHT.font_size_px, |env| env.font_size_px)
    })
}

/// Returns the active live `(InheritedEnv, EvalEnv)` from [`FrameContext`] for single-pass
/// `StyleSpec::compute(&inherited, &eval_env)`.
pub(crate) fn current_live_compute_env(
    sel_ctx: Option<&iss_core::SelectorEvalContext>,
) -> (iss_core::InheritedEnv, iss_core::EvalEnv) {
    let (live_vp_w, live_vp_h) = FrameContext::with(|fc| {
        if fc.has_media_override.get() {
            fc.selector_tls
                .borrow()
                .media_override
                .map_or((1280.0, 720.0), |vp| {
                    (
                        if vp.width > 0.0 { vp.width } else { 1280.0 },
                        if vp.height > 0.0 { vp.height } else { 720.0 },
                    )
                })
        } else {
            fc.live_viewport.get().unwrap_or((1280.0, 720.0))
        }
    });
    let cq_dims = crate::container_query::current_nearest_container_dims();
    let mut env = match sel_ctx {
        Some(sc) => {
            let mut e = iss_core::EvalEnv::from_selector_ctx(sc);
            if sc.viewport_width.is_none() {
                e.viewport_w_px = live_vp_w;
            }
            if sc.viewport_height.is_none() {
                e.viewport_h_px = live_vp_h;
            }
            if let Some((cw, ch_opt)) = cq_dims {
                if sc.container_width.is_none() {
                    e.container_w_px = cw;
                }
                e.container_h_px = ch_opt.unwrap_or(e.viewport_h_px);
                e.container_vertical = crate::container_query::current_nearest_container_vertical();
            } else if sc.container_width.is_none() {
                e.container_w_px = e.viewport_w_px;
                e.container_h_px = e.viewport_h_px;
            }
            e
        }
        None => {
            let (cq_w, cq_h) = match cq_dims {
                Some((cw, ch_opt)) => (cw, ch_opt.unwrap_or(live_vp_h)),
                None => (live_vp_w, live_vp_h),
            };
            let (dark, reduced_motion, contrast_more, contrast_less, forced_colors) =
                FrameContext::with(|fc| {
                    let dark = crate::selector_ctx::current_effective_dark();
                    if !fc.has_media_override.get() {
                        (dark, false, false, false, false)
                    } else {
                        fc.selector_tls
                            .borrow()
                            .media_override
                            .map_or((dark, false, false, false, false), |vp| {
                                (
                                    dark,
                                    vp.reduced_motion,
                                    vp.contrast == iss_core::IssContrast::More,
                                    vp.contrast == iss_core::IssContrast::Less,
                                    vp.forced_colors,
                                )
                            })
                    }
                });
            iss_core::EvalEnv {
                viewport_w_px: live_vp_w,
                viewport_h_px: live_vp_h,
                container_w_px: cq_w,
                container_h_px: cq_h,
                container_vertical: crate::container_query::current_nearest_container_vertical(),
                root_font_size_px: 16.0,
                dark,
                reduced_motion,
                contrast_more,
                contrast_less,
                forced_colors,
                states: iss_core::NodeStateFlags::NONE,
            }
        }
    };
    let tokens =
        crate::theme_scope::current_active_token_table_for_viewport(env.viewport_w_px, env.viewport_h_px);
    let mut inherited = iss_core::InheritedEnv::root(tokens);
    let active_text = FrameContext::with(|fc| {
        if fc.text_env_depth.get() > 0 {
            fc.text_env_stack.borrow().last().cloned()
        } else {
            None
        }
    });
    if let Some(te) = active_text {
        inherited.text = te;
    } else if crate::selector_ctx::is_current_direction_rtl() {
        let mut t = (*inherited.text).clone();
        t.direction = iss_core::IssDirection::Rtl;
        inherited.text = Arc::new(t);
    }
    if sel_ctx.is_none() && crate::selector_ctx::is_current_direction_rtl() {
        env.states = env.states.union(iss_core::NodeStateFlags::RTL);
    }
    if FrameContext::with(|fc| fc.control_ctx_depth.get() > 0) {
        let ctrl = FrameContext::with(|fc| fc.control_ctx_stack.borrow().last().copied())
            .unwrap_or_default();
        if let Some(a) = ctrl.accent {
            inherited.accent_color = Some(a);
        }
        if let Some(cs) = ctrl.color_scheme {
            inherited.color_scheme = cs;
        }
    }
    (inherited, env)
}

/// Executes ONE live `StyleSpec::compute` pass against active viewport, `@container`, inherited
/// `TextEnv`, dark/media flags, and `Arc<TokenTable>`.
#[inline]
pub(crate) fn compute_style_live(
    style: &iss_core::StyleRef<'_>,
    sel_ctx: Option<&iss_core::SelectorEvalContext>,
) -> iss_core::ComputedStyle {
    let (inherited, env) = current_live_compute_env(sel_ctx);
    match sel_ctx {
        Some(sc) => style.as_spec().compute_with_ctx(&inherited, &env, sc),
        None => style.as_spec().compute(&inherited, &env),
    }
}

/// Returns a hash fingerprint of live viewport + inherited font/line-height dimensions for
/// `resolve_cache` keying when a style depends on live `vw`/`vh`/`em`/`lh` units.
#[inline]
pub(crate) fn current_live_unit_fingerprint() -> u64 {
    FrameContext::with(|fc| {
        let mut h: u64 = 0;
        if let Some((w, h_px)) = fc.live_viewport.get() {
            h ^= (u64::from(w.to_bits()) << 32) | u64::from(h_px.to_bits());
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        if fc.text_env_depth.get() > 0
            && let Some(te) = fc.text_env_stack.borrow().last() {
                h ^= u64::from(te.font_size_px.to_bits());
                h = h.wrapping_mul(0x0000_0100_0000_01b3);
                h ^= u64::from(te.line_height.to_abs_px(te.font_size_px).to_bits());
                h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        if fc.cq_depth.get() > 0 {
            let stack = fc.cq_stack.borrow();
            if let Some(last) = stack.last() {
                h ^= u64::from(last.width.to_bits());
                h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
            if let Some(ch) = stack.iter().rev().find_map(|f| f.height) {
                h ^= u64::from(ch.to_bits()) ^ 0x517c_c1b7_2722_0a95;
                h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        h
    })
}

/// Reusable scratch buffers for [`crate::IssFlex::layout`] pooled on [`FrameContext`] so
/// repeated flex layouts avoid per-frame temporary `Vec` allocations while remaining recursion-safe.
#[derive(Default)]
pub(crate) struct FlexLayoutScratch {
    pub(crate) pre_extra: Vec<f32>,
    pub(crate) post_extra: Vec<f32>,
    pub(crate) pre_div: Vec<f32>,
    pub(crate) post_div: Vec<f32>,
    pub(crate) base_main: Vec<f32>,
    pub(crate) hypo_main: Vec<f32>,
    pub(crate) item_min_main: Vec<f32>,
    pub(crate) item_max_main: Vec<f32>,
    pub(crate) final_main: Vec<f32>,
    pub(crate) shrunk_below_probe: Vec<bool>,
    pub(crate) frozen: Vec<bool>,
    pub(crate) target: Vec<f32>,
    pub(crate) clamped: Vec<f32>,
    pub(crate) item_cross: Vec<f32>,
    pub(crate) item_baseline: Vec<f32>,
}

/// RAII handle borrowing a pooled [`FlexLayoutScratch`] and recycling it on drop.
pub(crate) struct FlexScratchGuard {
    scratch: Option<FlexLayoutScratch>,
}

impl FlexScratchGuard {
    #[inline]
    pub(crate) fn acquire() -> Self {
        let scratch = FrameContext::with(|fc| {
            fc.flex_scratch_pool
                .borrow_mut()
                .pop()
                .unwrap_or_default()
        });
        Self {
            scratch: Some(scratch),
        }
    }
}

impl core::ops::Deref for FlexScratchGuard {
    type Target = FlexLayoutScratch;

    #[inline]
    fn deref(&self) -> &Self::Target {
        self.scratch.as_ref().expect("scratch present until drop")
    }
}

impl core::ops::DerefMut for FlexScratchGuard {
    #[inline]
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.scratch.as_mut().expect("scratch present until drop")
    }
}

impl Drop for FlexScratchGuard {
    fn drop(&mut self) {
        if let Some(scratch) = self.scratch.take() {
            let _ = FrameContext::try_with(|fc| {
                let mut pool = fc.flex_scratch_pool.borrow_mut();
                if pool.len() < 16 {
                    pool.push(scratch);
                }
            });
        }
    }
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
    pub(crate) throwaway_probe_depth: Cell<u32>,
    pub(crate) float_exclusions: RefCell<Vec<FloatExclusionList>>,
    pub(crate) multicol_text_ctx: Cell<Option<MultiColTextCtx>>,
    pub(crate) multicol_text_used_cols: Cell<usize>,
    pub(crate) first_baseline_probe_active: Cell<bool>,
    pub(crate) first_baseline_local_y: Cell<Option<f32>>,
    pub(crate) scroll_flex_cross_h: Cell<Option<f32>>,
    pub(crate) delegate_insets: Cell<Option<DelegateInsets>>,
    pub(crate) in_flex_item_layout: Cell<bool>,
    pub(crate) flex_cross_stretch_axis: Cell<u8>,
    pub(crate) subgrid_cols_stack: RefCell<Vec<SubgridAxisCtx>>,
    pub(crate) subgrid_rows_stack: RefCell<Vec<SubgridAxisCtx>>,
    /// Number of times a `grid-rows-subgrid` grid consumed an inherited row-track context; lets
    /// parents detect that a measured child depends on tracks that are not final yet.
    pub(crate) subgrid_rows_reads: Cell<u32>,
    pub(crate) draw_has_abs_cb: Cell<bool>,
    pub(crate) draw_in_static_clip: Cell<bool>,
    pub(crate) draw_abs_escape_cb: Cell<Option<Rectangle>>,

    // 2. Render scale, fallback opacity, and overlay draw scopes
    pub(crate) explicit_render_scale: Cell<Option<f32>>,
    pub(crate) observed_window_scale: Cell<Option<f32>>,
    pub(crate) observed_viewport_scale: Cell<Option<f32>>,
    pub(crate) inherited_fallback_opacity: Cell<f32>,
    pub(crate) force_fallback_opacity: Cell<bool>,
    pub(crate) overlay_draw_depth: Cell<u32>,
    pub(crate) overlay_draw_bounds: Cell<Rectangle>,
    pub(crate) overlay_viewport_size: Cell<Option<iced::Size>>,
    pub(crate) overlay_confirmed_device_epoch: Cell<u64>,

    // 3. Container query, selector, theme, scroll, transform, and interactivity scopes
    pub(crate) live_viewport: Cell<Option<(f32, f32)>>,
    pub(crate) cq_depth: Cell<u32>,
    pub(crate) cq_stack: RefCell<Vec<ContainerQueryFrame>>,
    pub(crate) pending_layout_override: RefCell<Option<DynamicLayoutOverride>>,
    pub(crate) pe_suppressed: Cell<bool>,
    pub(crate) pe_saved_cursor: Cell<mouse::Cursor>,
    pub(crate) will_change_pin_key: Cell<Option<u64>>,
    pub(crate) intercept_vertical_rail_stack: RefCell<Vec<Option<CapturedVerticalRail>>>,
    pub(crate) focus_report_slot: Cell<u8>,
    pub(crate) in_focus_probe: Cell<bool>,
    pub(crate) last_input_was_keyboard: Cell<bool>,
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
    pub(crate) text_env_depth: Cell<u32>,
    pub(crate) text_env_stack: RefCell<Vec<Arc<iss_core::TextEnv>>>,
    pub(crate) control_ctx_depth: Cell<u32>,
    pub(crate) control_ctx_stack: RefCell<Vec<InheritedControlCtx>>,
    pub(crate) list_inside_first_line_indent: Cell<f32>,
    pub(crate) list_scope_stack: RefCell<Vec<ListScope>>,
    pub(crate) text_env_lh_stack: RefCell<Vec<ResolvedLineHeight>>,
    pub(crate) inherited_typo_depth: Cell<u32>,
    pub(crate) inherited_typo_stack: RefCell<Vec<InheritedTypoFrame>>,
    pub(crate) bg_clip_text_stack: RefCell<Vec<crate::backgrounds::BgClipTextCtx>>,
    pub(crate) raw_text_cache: RefCell<Vec<(RawTextCacheKey, RawTextBuffer)>>,
    pub(crate) frame_pinned_buffers: RefCell<Vec<Arc<ct::Buffer>>>,
    pub(crate) prev_frame_pinned_buffers: RefCell<Vec<Arc<ct::Buffer>>>,
    pub(crate) last_text_frame_redraw: Cell<Option<iced::time::Instant>>,
    pub(crate) gpu_trim_seen: Cell<bool>,
    pub(crate) measure_width_cache: RefCell<HashMap<u64, MeasureWidthEntry>>,
    pub(crate) measure_width_tick: Cell<u64>,
    pub(crate) field_content_width_cache: RefCell<Vec<(FieldWidthCacheKey, f32)>>,
    pub(crate) flex_scratch_pool: RefCell<Vec<FlexLayoutScratch>>,
    pub(crate) skip_ink_swash_cache: RefCell<ct::SwashCache>,

    // 5. Backend-agnostic raster caches and CPU scratch buffers
    pub(crate) bg_raster_cache: RefCell<BgRasterCache>,
    pub(crate) rotated_text_cache: RefCell<HashMap<u64, iced::widget::image::Handle>>,
    pub(crate) border_raster_cache: RefCell<Vec<CachedBorderEntry>>,
    pub(crate) shadow_cache: RefCell<ShadowCache>,
    pub(crate) effects_scratch: RefCell<EffectsScratch>,
    #[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
    pub(crate) parsed_svg_handle_cache: RefCell<Vec<(u64, crate::svg::ParsedSvgHandleEntry)>>,
    #[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
    pub(crate) svg_raster_scratch: RefCell<crate::svg::SvgRasterScratch>,

    // 6. Pooled DisplayList plans & backend-specific frame state
    pub(crate) plan_pool: RefCell<Vec<crate::paint_plan::PaintPlan>>,
    #[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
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
            throwaway_probe_depth: Cell::new(0),
            float_exclusions: RefCell::new(Vec::new()),
            multicol_text_ctx: Cell::new(None),
            multicol_text_used_cols: Cell::new(0),
            first_baseline_probe_active: Cell::new(false),
            first_baseline_local_y: Cell::new(None),
            scroll_flex_cross_h: Cell::new(None),
            delegate_insets: Cell::new(None),
            in_flex_item_layout: Cell::new(false),
            flex_cross_stretch_axis: Cell::new(0),
            subgrid_cols_stack: RefCell::new(Vec::new()),
            subgrid_rows_stack: RefCell::new(Vec::new()),
            subgrid_rows_reads: Cell::new(0),
            draw_has_abs_cb: Cell::new(false),
            draw_in_static_clip: Cell::new(false),
            draw_abs_escape_cb: Cell::new(None),
            explicit_render_scale: Cell::new(None),
            observed_window_scale: Cell::new(None),
            observed_viewport_scale: Cell::new(None),
            inherited_fallback_opacity: Cell::new(1.0),
            force_fallback_opacity: Cell::new(false),
            overlay_draw_depth: Cell::new(0),
            overlay_draw_bounds: Cell::new(Rectangle {
                x: 0.0,
                y: 0.0,
                width: 0.0,
                height: 0.0,
            }),
            overlay_viewport_size: Cell::new(None),
            overlay_confirmed_device_epoch: Cell::new(0),
            live_viewport: Cell::new(None),
            cq_depth: Cell::new(0),
            cq_stack: RefCell::new(Vec::new()),
            pending_layout_override: RefCell::new(None),
            pe_suppressed: Cell::new(false),
            pe_saved_cursor: Cell::new(mouse::Cursor::Unavailable),
            will_change_pin_key: Cell::new(None),
            intercept_vertical_rail_stack: RefCell::new(Vec::new()),
            focus_report_slot: Cell::new(0),
            in_focus_probe: Cell::new(false),
            last_input_was_keyboard: Cell::new(true),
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
            text_env_depth: Cell::new(0),
            text_env_stack: RefCell::new(Vec::new()),
            control_ctx_depth: Cell::new(0),
            control_ctx_stack: RefCell::new(Vec::new()),
            list_inside_first_line_indent: Cell::new(0.0),
            list_scope_stack: RefCell::new(Vec::new()),
            text_env_lh_stack: RefCell::new(Vec::new()),
            inherited_typo_depth: Cell::new(0),
            inherited_typo_stack: RefCell::new(Vec::new()),
            bg_clip_text_stack: RefCell::new(Vec::new()),
            raw_text_cache: RefCell::new(Vec::new()),
            frame_pinned_buffers: RefCell::new(Vec::new()),
            prev_frame_pinned_buffers: RefCell::new(Vec::new()),
            last_text_frame_redraw: Cell::new(None),
            gpu_trim_seen: Cell::new(false),
            measure_width_cache: RefCell::new(HashMap::new()),
            measure_width_tick: Cell::new(0),
            field_content_width_cache: RefCell::new(Vec::new()),
            flex_scratch_pool: RefCell::new(Vec::new()),
            skip_ink_swash_cache: RefCell::new(ct::SwashCache::new()),
            bg_raster_cache: RefCell::new(BgRasterCache::new()),
            rotated_text_cache: RefCell::new(HashMap::new()),
            border_raster_cache: RefCell::new(Vec::new()),
            shadow_cache: RefCell::new(ShadowCache::new()),
            effects_scratch: RefCell::new(EffectsScratch::default()),
            #[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
            parsed_svg_handle_cache: RefCell::new(Vec::new()),
            #[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
            svg_raster_scratch: RefCell::new(crate::svg::SvgRasterScratch::default()),
            plan_pool: RefCell::new(Vec::new()),
            #[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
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

    /// Rotates `frame_pinned_buffers -> prev_frame_pinned_buffers` at frame completion and
    /// trims deferred SVG raster cache evictions.
    pub(crate) fn end_frame(&self) {
        let mut cur = self.frame_pinned_buffers.borrow_mut();
        let mut prev = self.prev_frame_pinned_buffers.borrow_mut();
        std::mem::swap(&mut *prev, &mut *cur);
        cur.clear();
        #[cfg(feature = "wgpu")]
        self.backend
            .wgpu
            .svg_wgpu_image_cache
            .borrow_mut()
            .end_frame();
    }

    /// Marks that `IssGpuPipeline::trim()` owns end-of-frame text pin rotation on this thread
    /// and rotates pins immediately.
    #[cfg(feature = "wgpu")]
    pub(crate) fn end_gpu_text_frame(&self) {
        self.gpu_trim_seen.set(true);
        self.end_frame();
    }

    /// Rotates L1 text pins once per distinct `RedrawRequested(now)` timestamp on CPU/tiny-skia
    /// runs where `IssGpuPipeline::trim()` does not run.
    #[inline]
    pub(crate) fn maybe_rotate_text_frame_on_redraw(&self, now: iced::time::Instant) {
        if !self.gpu_trim_seen.get() && self.last_text_frame_redraw.get() != Some(now) {
            self.last_text_frame_redraw.set(Some(now));
            self.end_frame();
        }
    }

    #[cfg(all(test, any(feature = "wgpu", feature = "tiny-skia")))]
    pub(crate) fn text_pin_counts(&self) -> (usize, usize) {
        (
            self.frame_pinned_buffers.borrow().len(),
            self.prev_frame_pinned_buffers.borrow().len(),
        )
    }

    /// Returns the effective HiDPI render scale: explicit `with_render_scale`/`scale_scope`
    /// override first, then observed `window::Event::Rescaled`, then observed renderer
    /// `viewport.scale_factor()`, falling back to `1.0`.
    #[inline]
    pub(crate) fn effective_render_scale(&self) -> f32 {
        self.explicit_render_scale
            .get()
            .or_else(|| self.observed_window_scale.get())
            .or_else(|| self.observed_viewport_scale.get())
            .unwrap_or(1.0)
    }

    /// Records the window HiDPI scale factor from `Event::Window(window::Event::Rescaled(sf))`.
    /// Returns `true` when the clamped scale changed.
    #[inline]
    pub(crate) fn observe_window_scale(&self, scale: f32) -> bool {
        if !scale.is_finite() || scale < 0.5 {
            return false;
        }
        let clamped = scale.clamp(0.5, 4.0);
        let prev = self.observed_window_scale.replace(Some(clamped));
        prev.is_none_or(|p| (p - clamped).abs() > 1e-4)
    }

    /// Records the renderer viewport HiDPI scale factor observed during GPU `prepare()`.
    /// Returns `true` when the clamped scale changed.
    #[cfg(any(test, feature = "wgpu"))]
    #[inline]
    pub(crate) fn observe_viewport_scale(&self, scale: f32) -> bool {
        if !scale.is_finite() || scale < 0.5 {
            return false;
        }
        let clamped = scale.clamp(0.5, 4.0);
        let prev = self.observed_viewport_scale.replace(Some(clamped));
        prev.is_none_or(|p| (p - clamped).abs() > 1e-4)
    }

    /// Clears renderer-observed viewport scale and GPU trim ownership when an `IssGpuPipeline` is
    /// dropped so subsequent renderers (including `tiny-skia`) on the same thread start cleanly
    /// at their own scale factor and re-enable redraw-driven text pin rotation.
    #[cfg(feature = "wgpu")]
    #[inline]
    pub(crate) fn clear_viewport_scale(&self) {
        self.observed_viewport_scale.set(None);
        self.gpu_trim_seen.set(false);
    }

    /// Updates keyboard-vs-pointer focus modality for W3C `:focus-visible` semantics and
    /// automatically propagates HiDPI scale changes from `window::Event::Rescaled`.
    #[inline]
    pub(crate) fn record_input_modality(&self, event: &iced::Event) -> bool {
        match event {
            iced::Event::Mouse(iced::mouse::Event::ButtonPressed(_))
            | iced::Event::Touch(iced::touch::Event::FingerPressed { .. }) => {
                self.last_input_was_keyboard.set(false);
                false
            }
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { .. }) => {
                self.last_input_was_keyboard.set(true);
                false
            }
            iced::Event::Window(iced::window::Event::Rescaled(sf)) => {
                self.observe_window_scale(*sf)
            }
            _ => false,
        }
    }

    /// Returns `true` when focus was triggered via keyboard navigation (or programmatic focus
    /// before any pointer press), and `false` after a mouse click or touch tap.
    #[inline]
    pub(crate) fn is_keyboard_focus_modality(&self) -> bool {
        self.last_input_was_keyboard.get()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidpi_scale_propagates_automatically_with_explicit_override_precedence() {
        FrameContext::with(|fc| {
            let prev_explicit = fc.explicit_render_scale.replace(None);
            let prev_window = fc.observed_window_scale.replace(None);
            let prev_viewport = fc.observed_viewport_scale.replace(None);

            // Default starts at 1.0.
            assert!((fc.effective_render_scale() - 1.0).abs() < 1e-5);

            // Renderer viewport observation propagates automatically (e.g. wgpu prepare()).
            assert!(fc.observe_viewport_scale(2.0));
            assert!(!fc.observe_viewport_scale(2.0));
            assert!((crate::effects::current_render_scale() - 2.0).abs() < 1e-5);

            // Window Rescaled event propagates automatically and overrides viewport scale.
            let rescaled = iced::Event::Window(iced::window::Event::Rescaled(1.5));
            assert!(fc.record_input_modality(&rescaled));
            assert!(!fc.record_input_modality(&rescaled));
            assert!((crate::effects::current_render_scale() - 1.5).abs() < 1e-5);

            // Explicit with_render_scale override wins temporarily and restores cleanly.
            let inside = crate::effects::with_render_scale(3.0, crate::effects::current_render_scale);
            assert!((inside - 3.0).abs() < 1e-5);
            assert!((crate::effects::current_render_scale() - 1.5).abs() < 1e-5);

            // Restore thread-local state cleanly.
            fc.explicit_render_scale.set(prev_explicit);
            fc.observed_window_scale.set(prev_window);
            fc.observed_viewport_scale.set(prev_viewport);
        });
    }

    #[test]
    fn p0_9_float_exclusion_band_edges_handles_non_positive_and_non_finite_avail_w() {
        let mut fl = FloatExclusionList::default();
        fl.entries.push(FloatExclusion {
            rect: iced::Rectangle {
                x: 0.0,
                y: 0.0,
                width: 40.0,
                height: 40.0,
            },
            border_rect: iced::Rectangle {
                x: 0.0,
                y: 0.0,
                width: 40.0,
                height: 40.0,
            },
            is_right: false,
            shape: iss_core::ShapeOutside::None,
        });
        assert_eq!(fl.band_edges(0.0, 20.0, -15.0), (0.0, 0.0));
        assert_eq!(fl.band_edges(0.0, 20.0, f32::NAN), (0.0, 0.0));
        assert_eq!(fl.band_edges(0.0, 20.0, f32::NEG_INFINITY), (0.0, 0.0));
        assert_eq!(fl.band_edges(0.0, 20.0, f32::INFINITY), (0.0, 0.0));
        assert_eq!(fl.band_edges(0.0, 20.0, 100.0), (40.0, 100.0));
    }
}
