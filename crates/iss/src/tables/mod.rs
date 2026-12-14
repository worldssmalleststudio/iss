//! Section 10 CSS Table layout and border-collapse rendering ([`IssTable`]).

mod widget;

use iced::advanced::image as adv_image;
use iced::widget::{container, image as widget_image, scrollable};
use iced::{Color, Element, Rectangle};

use iss_core::{
    AuthoredCorners, BorderCollapse, BorderStyle, CaptionSide, IssLength, StyleRef, TableLayout,
    TextAlign, VerticalAlign, DEFAULT_BORDER_COLOR,
};

use crate::{to_iced_color, IntoIss};

#[derive(Clone, Copy)]
pub(super) struct CellStyleCfg {
    pub(super) width: Option<IssLength>,
    pub(super) height: Option<IssLength>,
    pub(super) pad: [f32; 4],
    pub(super) border_widths: [f32; 4],
    pub(super) border_colors: [Color; 4],
    pub(super) border_style: BorderStyle,
    pub(super) border_radius: AuthoredCorners,
    pub(super) bg: Option<Color>,
    pub(super) text_color: Option<Color>,
    pub(super) text_align: Option<TextAlign>,
    pub(super) vertical_align: VerticalAlign,
    pub(super) is_header: bool,
}

impl CellStyleCfg {
    fn from_style(style: &StyleRef<'_>, is_header: bool) -> Self {
        let pad = style.resolved_padding();
        let border_style = style.border_style().unwrap_or(BorderStyle::Solid);
        let border_widths = if matches!(border_style, BorderStyle::None | BorderStyle::Hidden) {
            [0.0; 4]
        } else {
            style.resolved_border_widths()
        };
        let current_bc = style.text_color().unwrap_or(DEFAULT_BORDER_COLOR);
        let fallback_bc = style.border_color().unwrap_or(current_bc);
        let side_cols = style.border_side_colors();
        let side_kws = style.border_side_color_keywords();
        let border_colors = if border_widths.iter().any(|&w| w > 0.0) {
            let side = |i: usize| {
                to_iced_color(if let Some(c) = side_cols[i] {
                    c
                } else if side_kws[i].is_some() {
                    current_bc
                } else {
                    fallback_bc
                })
            };
            [side(0), side(1), side(2), side(3)]
        } else {
            [Color::TRANSPARENT; 4]
        };
        Self {
            width: style.effective_width(),
            height: style.effective_height(),
            pad,
            border_widths,
            border_colors,
            border_style,
            border_radius: style.authored_border_radius(),
            bg: style
                .bg()
                .or_else(|| style.bg_color_keyword().and_then(|_| style.text_color()))
                .map(to_iced_color),
            text_color: style.text_color().map(to_iced_color),
            text_align: style.text_align(),
            vertical_align: style.vertical_align().unwrap_or(VerticalAlign::Middle),
            is_header,
        }
    }
}

#[inline]
fn style_needs_live_table_eval(style: &StyleRef<'_>) -> bool {
    style.has_selector_features()
        || style.has_unresolved_dark()
        || style.has_theme_tokens()
        || style.has_state_variants()
        || style.has_conditional_decls()
        || style.features().contains(iss_core::FeatureFlags::HAS_LOGICAL_PROPS)
}

#[inline]
fn iced_color_to_iss(c: Color) -> iss_core::IssColor {
    iss_core::IssColor::rgba(
        (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.b.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.a.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

impl CellStyleCfg {
    pub(super) fn to_base_style(self) -> iss_core::IssStyle {
        use iss_core::schema::PropValue;
        use iss_core::values::{ColorExpr, LengthExpr, SizeExpr};
        use iss_core::Rule;

        let size_from_iss = |len: IssLength| -> SizeExpr<iss_core::storage::OwnedStorage> {
            match len {
                IssLength::Px(px) => SizeExpr::Length(LengthExpr::Px(px)),
                IssLength::Percent(p) => SizeExpr::Length(LengthExpr::Percent(p)),
                IssLength::Full => SizeExpr::Length(LengthExpr::Percent(100.0)),
                IssLength::Auto => SizeExpr::Auto,
                IssLength::MinContent => SizeExpr::MinContent,
                IssLength::MaxContent => SizeExpr::MaxContent,
                IssLength::FitContent => SizeExpr::FitContent,
                IssLength::Ch(c) => SizeExpr::Ch(c),
                IssLength::Fraction(n, d) => SizeExpr::Length(LengthExpr::Percent(
                    f32::from(n) / f32::from(d.max(1)) * 100.0,
                )),
                IssLength::CalcLinear(pct_q, px_q) => SizeExpr::Length(LengthExpr::Linear {
                    pct: f32::from(pct_q) * 0.01,
                    px: f32::from(px_q) * 0.125,
                }),
                _ => SizeExpr::Auto,
            }
        };

        let mut rules = Vec::new();
        let pad_props = [
            PropValue::PaddingTop,
            PropValue::PaddingRight,
            PropValue::PaddingBottom,
            PropValue::PaddingLeft,
        ];
        for (i, &p) in self.pad.iter().enumerate() {
            if p > 0.0 {
                rules.push(Rule::base(pad_props[i](LengthExpr::Px(p))));
            }
        }
        if let Some(bg) = self.bg {
            rules.push(Rule::base(PropValue::BackgroundColor(ColorExpr::Solid(
                iced_color_to_iss(bg),
            ))));
        }
        if let Some(tc) = self.text_color {
            rules.push(Rule::base(PropValue::Color(ColorExpr::Solid(
                iced_color_to_iss(tc),
            ))));
        }
        let bw_props = [
            PropValue::BorderTopWidth,
            PropValue::BorderRightWidth,
            PropValue::BorderBottomWidth,
            PropValue::BorderLeftWidth,
        ];
        for (i, &bw) in self.border_widths.iter().enumerate() {
            if bw > 0.0 {
                rules.push(Rule::base(bw_props[i](LengthExpr::Px(bw))));
            }
        }
        let bc_props = [
            PropValue::BorderTopColor,
            PropValue::BorderRightColor,
            PropValue::BorderBottomColor,
            PropValue::BorderLeftColor,
        ];
        for (i, &bc) in self.border_colors.iter().enumerate() {
            if bc.a > 0.0 {
                rules.push(Rule::base(bc_props[i](ColorExpr::Solid(
                    iced_color_to_iss(bc),
                ))));
            }
        }
        if self.border_style != BorderStyle::Solid {
            rules.push(Rule::base(PropValue::BorderStyle(self.border_style)));
        }
        let rad_props = [
            PropValue::BorderTopLeftRadius,
            PropValue::BorderTopRightRadius,
            PropValue::BorderBottomRightRadius,
            PropValue::BorderBottomLeftRadius,
        ];
        for (i, r) in self.border_radius.as_authored_raw().into_iter().enumerate() {
            if r != 0.0 {
                let cr = if r < 0.0 {
                    iss_core::values::CornerRadiusExpr::uniform(LengthExpr::Percent(-r))
                } else {
                    iss_core::values::CornerRadiusExpr::px(r)
                };
                rules.push(Rule::base(rad_props[i](cr)));
            }
        }
        if let Some(ta) = self.text_align {
            rules.push(Rule::base(PropValue::TextAlign(ta)));
        }
        rules.push(Rule::base(PropValue::VerticalAlign(self.vertical_align)));
        if let Some(w) = self.width {
            rules.push(Rule::base(PropValue::Width(size_from_iss(w))));
        }
        if let Some(h) = self.height {
            rules.push(Rule::base(PropValue::Height(size_from_iss(h))));
        }
        iss_core::IssStyle::from_rules(rules)
    }
}

/// A single styled table cell (`<th>` / `<td>`) constructed via [`table_cell_tw`].
pub struct IssTableCell<'a, Message, Theme, Renderer> {
    pub(super) content: Element<'a, Message, Theme, Renderer>,
    pub(super) cfg: CellStyleCfg,
    pub(super) base_cfg: CellStyleCfg,
    pub(super) selector_style: Option<Box<iss_core::IssStyle>>,
}

impl<'a, Message, Theme, Renderer> IssTableCell<'a, Message, Theme, Renderer> {
    pub fn new<'s>(
        content: impl Into<Element<'a, Message, Theme, Renderer>>,
        classes: impl IntoIss<'s>,
        is_header: bool,
    ) -> Self {
        let style = classes.into_iss();
        let cfg = CellStyleCfg::from_style(&style, is_header);
        let selector_style = if style_needs_live_table_eval(&style) {
            Some(Box::new(style.into_owned()))
        } else {
            None
        };
        Self {
            content: content.into(),
            base_cfg: cfg,
            cfg,
            selector_style,
        }
    }
}

/// A single styled table row (`<tr>`) constructed via [`table_row_tw`].
pub struct IssTableRow<'a, Message, Theme, Renderer> {
    pub(super) cells: Vec<IssTableCell<'a, Message, Theme, Renderer>>,
    pub(super) bg: Option<Color>,
    pub(super) text_color: Option<Color>,
    pub(super) border_widths: [f32; 4],
    pub(super) border_colors: [Color; 4],
    pub(super) border_style: BorderStyle,
    pub(super) selector_style: Option<Box<iss_core::IssStyle>>,
}

impl<'a, Message, Theme, Renderer> IssTableRow<'a, Message, Theme, Renderer> {
    fn apply_row_style(&mut self, style: &StyleRef<'_>) {
        let border_style = style.border_style().unwrap_or(BorderStyle::Solid);
        let border_widths = if matches!(border_style, BorderStyle::None | BorderStyle::Hidden) {
            [0.0; 4]
        } else {
            style.resolved_border_widths()
        };
        let current_bc = style.text_color().unwrap_or(DEFAULT_BORDER_COLOR);
        let fallback_bc = style.border_color().unwrap_or(current_bc);
        let side_cols = style.border_side_colors();
        let side_kws = style.border_side_color_keywords();
        let border_colors = if border_widths.iter().any(|&w| w > 0.0) {
            let side = |i: usize| {
                to_iced_color(if let Some(c) = side_cols[i] {
                    c
                } else if side_kws[i].is_some() {
                    current_bc
                } else {
                    fallback_bc
                })
            };
            [side(0), side(1), side(2), side(3)]
        } else {
            [Color::TRANSPARENT; 4]
        };
        self.bg = style
            .bg()
            .or_else(|| style.bg_color_keyword().and_then(|_| style.text_color()))
            .map(to_iced_color);
        self.text_color = style.text_color().map(to_iced_color);
        self.border_widths = border_widths;
        self.border_colors = border_colors;
        self.border_style = border_style;
    }

    pub fn new<'s>(
        cells: impl IntoIterator<Item = IssTableCell<'a, Message, Theme, Renderer>>,
        classes: impl IntoIss<'s>,
    ) -> Self {
        let style = classes.into_iss();
        let selector_style = if style_needs_live_table_eval(&style)
            || style.has_direct_child_combinator()
            || style.has_descendant_combinator()
        {
            Some(Box::new(style.clone().into_owned()))
        } else {
            None
        };
        let mut row = Self {
            cells: cells.into_iter().collect(),
            bg: None,
            text_color: None,
            border_widths: [0.0; 4],
            border_colors: [Color::TRANSPARENT; 4],
            border_style: BorderStyle::Solid,
            selector_style,
        };
        row.apply_row_style(&style);
        row
    }
}

/// Resolved collapsed border segment per CSS 2.1 Section 17.6.2.1 conflict resolution.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct CollapsedBorder {
    pub(super) width: f32,
    pub(super) color: Color,
    pub(super) style: BorderStyle,
}

impl Default for CollapsedBorder {
    fn default() -> Self {
        Self::NONE
    }
}

impl CollapsedBorder {
    const NONE: Self = Self {
        width: 0.0,
        color: Color::TRANSPARENT,
        style: BorderStyle::None,
    };

    const HIDDEN: Self = Self {
        width: 0.0,
        color: Color::TRANSPARENT,
        style: BorderStyle::Hidden,
    };

    #[inline]
    const fn style_rank(s: BorderStyle) -> u8 {
        match s {
            BorderStyle::Double => 4,
            BorderStyle::Solid => 3,
            BorderStyle::Dashed => 2,
            BorderStyle::Dotted => 1,
            BorderStyle::None | BorderStyle::Hidden => 0,
        }
    }

    /// Resolves two competing borders on a shared collapsed seam per CSS 2.1 Section 17.6.2.1:
    /// 1. `hidden` suppresses the seam unconditionally.
    /// 2. `none` has lowest priority.
    /// 3. Wider border wins.
    /// 4. On equal width: `double > solid > dashed > dotted`.
    /// 5. On equal width and style: `a` (earlier / higher-origin element: cell > row > table) wins.
    #[inline]
    fn resolve(a: Self, b: Self) -> Self {
        if a.style == BorderStyle::Hidden || b.style == BorderStyle::Hidden {
            return Self::HIDDEN;
        }
        let a_active = a.style != BorderStyle::None && a.width > 0.0;
        let b_active = b.style != BorderStyle::None && b.width > 0.0;
        match (a_active, b_active) {
            (false, false) => Self::NONE,
            (true, false) => a,
            (false, true) => b,
            (true, true) => {
                if b.width > a.width + 1e-4 {
                    b
                } else if a.width > b.width + 1e-4 {
                    a
                } else if Self::style_rank(b.style) > Self::style_rank(a.style) {
                    b
                } else {
                    a
                }
            }
        }
    }

    #[inline]
    fn from_edge(width: f32, color: Color, style: BorderStyle) -> Self {
        if style == BorderStyle::Hidden {
            Self::HIDDEN
        } else if style == BorderStyle::None || width <= 0.0 {
            Self::NONE
        } else {
            Self { width, color, style }
        }
    }
}

/// A styled table caption (`<caption>`) constructed via [`table_caption_tw`].
pub struct IssTableCaption<'a, Message, Theme, Renderer> {
    pub(super) content: Element<'a, Message, Theme, Renderer>,
    pub(super) caption_side: Option<CaptionSide>,
    pub(super) pad: [f32; 4],
    pub(super) margin: [f32; 4],
    pub(super) bg: Option<Color>,
    pub(super) text_color: Option<Color>,
    pub(super) text_align: TextAlign,
}

impl<'a, Message, Theme, Renderer> IssTableCaption<'a, Message, Theme, Renderer> {
    pub fn new<'s>(
        content: impl Into<Element<'a, Message, Theme, Renderer>>,
        classes: impl IntoIss<'s>,
    ) -> Self {
        let style = classes.into_iss();
        Self {
            content: content.into(),
            caption_side: style.caption_side(),
            pad: style.resolved_padding(),
            margin: style.resolved_margin(),
            bg: style
                .bg()
                .or_else(|| style.bg_color_keyword().and_then(|_| style.text_color()))
                .map(to_iced_color),
            text_color: style.text_color().map(to_iced_color),
            text_align: style.text_align().unwrap_or(TextAlign::Center),
        }
    }
}

/// Cached per-layout solved table geometry & reusable scratch buffers stored inside the widget `Tree` state
/// so `draw()` performs zero heap allocations and repeated `layout()` passes reuse existing capacities.
#[derive(Debug, Clone, Default)]
pub(super) struct TableLayoutState {
    pub(super) num_cols: usize,
    pub(super) num_rows: usize,
    /// Table grid border-box origin relative to `IssTable` bounds.
    pub(super) grid_x: f32,
    pub(super) grid_y: f32,
    pub(super) grid_w: f32,
    pub(super) grid_h: f32,
    /// Solved column interior widths (in collapse mode: cell box between vertical borders;
    /// in separate mode: full cell border-box width).
    pub(super) col_widths: Vec<f32>,
    /// Solved row heights.
    pub(super) row_heights: Vec<f32>,
    /// Grid-relative column x offsets (`len = num_cols`), cached for zero-alloc `draw()`.
    pub(super) col_x: Vec<f32>,
    /// Grid-relative row y offsets (`len = num_rows`), cached for zero-alloc `draw()`.
    pub(super) row_y: Vec<f32>,
    /// Vertical collapsed borders (`len = num_cols + 1`, collapse mode only).
    pub(super) v_borders: Vec<CollapsedBorder>,
    /// Horizontal collapsed borders (`len = num_rows + 1`, collapse mode only).
    pub(super) h_borders: Vec<CollapsedBorder>,
    /// Caption box rect relative to `IssTable` bounds (if caption present).
    pub(super) caption_rect: Option<Rectangle>,
    /// Whether the most recent layout ran under RTL direction.
    pub(super) is_rtl: bool,
    /// Last hovered `(row_idx, cell_idx)` for live `hover:` table redraws.
    pub(super) hovered_row: Option<usize>,
    pub(super) hovered_cell: Option<(usize, usize)>,
    /// Reusable layout scratch buffers (zero realloc after warmup).
    pub(super) scratch_explicit: Vec<Option<f32>>,
    pub(super) scratch_max_w: Vec<f32>,
    pub(super) scratch_min_w: Vec<f32>,
}

/// Real Iced HTML-parity table widget (`<table>`) supporting `table-auto`, `table-fixed`,
/// `border-collapse`, `border-separate`, `border-spacing-x/y`, and `caption-top`/`caption-bottom`.
pub struct IssTable<'a, Message, Theme, Renderer> {
    pub(super) caption: Option<IssTableCaption<'a, Message, Theme, Renderer>>,
    pub(super) rows: Vec<IssTableRow<'a, Message, Theme, Renderer>>,
    pub(super) width: Option<IssLength>,
    pub(super) height: Option<IssLength>,
    pub(super) bg: Option<Color>,
    pub(super) text_color: Option<Color>,
    pub(super) border_widths: [f32; 4],
    pub(super) border_colors: [Color; 4],
    pub(super) border_style: BorderStyle,
    pub(super) border_radius: AuthoredCorners,
    pub(super) border_collapse: BorderCollapse,
    pub(super) spacing_x: f32,
    pub(super) spacing_y: f32,
    pub(super) table_layout: TableLayout,
    pub(super) caption_side: CaptionSide,
    pub(super) table_style: Option<Box<iss_core::IssStyle>>,
}

impl<'a, Message, Theme, Renderer> IssTable<'a, Message, Theme, Renderer> {
    pub fn new<'s>(
        rows: impl IntoIterator<Item = IssTableRow<'a, Message, Theme, Renderer>>,
        classes: impl IntoIss<'s>,
    ) -> Self {
        let style = classes.into_iss();
        let border_style = style.border_style().unwrap_or(BorderStyle::Solid);
        let border_widths = if matches!(border_style, BorderStyle::None | BorderStyle::Hidden) {
            [0.0; 4]
        } else {
            style.resolved_border_widths()
        };
        let current_bc = style.text_color().unwrap_or(DEFAULT_BORDER_COLOR);
        let fallback_bc = style.border_color().unwrap_or(current_bc);
        let side_cols = style.border_side_colors();
        let side_kws = style.border_side_color_keywords();
        let border_colors = if border_widths.iter().any(|&w| w > 0.0) {
            let side = |i: usize| {
                to_iced_color(if let Some(c) = side_cols[i] {
                    c
                } else if side_kws[i].is_some() {
                    current_bc
                } else {
                    fallback_bc
                })
            };
            [side(0), side(1), side(2), side(3)]
        } else {
            [Color::TRANSPARENT; 4]
        };
        let border_collapse = style.border_collapse().unwrap_or(BorderCollapse::Separate);
        let spacing_x = if border_collapse == BorderCollapse::Collapse {
            0.0
        } else {
            style.border_spacing_x().unwrap_or(0.0)
        };
        let spacing_y = if border_collapse == BorderCollapse::Collapse {
            0.0
        } else {
            style.border_spacing_y().unwrap_or(0.0)
        };
        let mut rows_vec: Vec<IssTableRow<'a, Message, Theme, Renderer>> =
            rows.into_iter().collect();
        let row_count = rows_vec.len();
        let table_desc_ops = style.descendant_entries();
        let table_style = if style_needs_live_table_eval(&style)
            || style.has_descendant_combinator()
            || style.has_direct_child_combinator()
        {
            Some(Box::new(style.clone().into_owned()))
        } else {
            None
        };
        for (r_idx, row) in rows_vec.iter_mut().enumerate() {
            let row_direct_ops = row
                .selector_style
                .as_ref()
                .map(|rs| rs.as_style_ref().direct_child_entries())
                .unwrap_or_default();
            if let Some(ref rs) = row.selector_style {
                let rctx = iss_core::SelectorEvalContext::new()
                    .with_child_pos(iss_core::ChildPosition::new(r_idx, row_count));
                let resolved = crate::selector_ctx::resolve_cascaded_style(
                    rs,
                    &rctx,
                    &table_desc_ops,
                    &[],
                );
                row.apply_row_style(&resolved.as_style_ref());
            }
            let cell_count = row.cells.len();
            for (c_idx, cell) in row.cells.iter_mut().enumerate() {
                if cell.selector_style.is_some()
                    || !row_direct_ops.is_empty()
                    || !table_desc_ops.is_empty()
                {
                    let cctx = iss_core::SelectorEvalContext::new()
                        .with_child_pos(iss_core::ChildPosition::new(c_idx, cell_count));
                    let base = cell
                        .selector_style
                        .as_deref()
                        .cloned()
                        .unwrap_or_else(|| cell.base_cfg.to_base_style());
                    let resolved = crate::selector_ctx::resolve_cascaded_style(
                        &base,
                        &cctx,
                        &table_desc_ops,
                        &row_direct_ops,
                    );
                    cell.cfg = CellStyleCfg::from_style(&resolved.as_style_ref(), cell.base_cfg.is_header);
                }
            }
        }
        Self {
            caption: None,
            rows: rows_vec,
            width: style.effective_width(),
            height: style.effective_height(),
            bg: style
                .bg()
                .or_else(|| style.bg_color_keyword().and_then(|_| style.text_color()))
                .map(to_iced_color),
            text_color: style.text_color().map(to_iced_color),
            border_widths,
            border_colors,
            border_style,
            border_radius: style.authored_border_radius(),
            border_collapse,
            spacing_x,
            spacing_y,
            table_layout: style.table_layout().unwrap_or(TableLayout::Auto),
            caption_side: style.caption_side().unwrap_or(CaptionSide::Top),
            table_style,
        }
    }

    pub(super) fn has_live_styles(&self) -> bool {
        self.table_style.is_some()
            || crate::selector_ctx::has_active_inherited_ops()
            || self.rows.iter().any(|r| {
                r.selector_style.is_some() || r.cells.iter().any(|c| c.selector_style.is_some())
            })
    }

    pub(super) fn has_hover_styles(&self) -> bool {
        self.rows.iter().any(|r| {
            r.selector_style
                .as_deref()
                .is_some_and(crate::selector_ctx::style_has_hover_or_active_dependency)
                || r.cells.iter().any(|c| {
                    c.selector_style
                        .as_deref()
                        .is_some_and(crate::selector_ctx::style_has_hover_or_active_dependency)
                })
        })
    }

    /// Re-evaluates dynamic table, row, and cell styles against the live ambient scope
    /// (`dark_scope`, `dir_rtl`, `@theme`, `@container`, viewport width, `*:*`, `**:*`).
    pub(super) fn resolve_live_styles(&mut self) {
        if !self.has_live_styles() {
            return;
        }
        let (base_ctx, outer_desc_ops, outer_direct_ops) =
            crate::selector_ctx::snapshot_current_selector_env_with_theme(
                iss_core::NodeStateFlags::NONE,
                &[],
                iss_core::NodeStateFlags::NONE,
                &[],
                false,
                0,
            );
        let mut combined_desc_ops = outer_desc_ops;
        if let Some(ref ts) = self.table_style {
            let resolved_table = crate::selector_ctx::resolve_cascaded_style(
                ts,
                &base_ctx,
                &combined_desc_ops,
                &outer_direct_ops,
            );
            let sref = resolved_table.as_style_ref();
            self.bg = sref
                .bg()
                .or_else(|| sref.bg_color_keyword().and_then(|_| sref.text_color()))
                .map(to_iced_color);
            self.text_color = sref.text_color().map(to_iced_color);
            let border_style = sref.border_style().unwrap_or(BorderStyle::Solid);
            let border_widths = if matches!(border_style, BorderStyle::None | BorderStyle::Hidden) {
                [0.0; 4]
            } else {
                sref.resolved_border_widths()
            };
            let current_bc = sref.text_color().unwrap_or(DEFAULT_BORDER_COLOR);
            let fallback_bc = sref.border_color().unwrap_or(current_bc);
            let side_cols = sref.border_side_colors();
            let side_kws = sref.border_side_color_keywords();
            self.border_widths = border_widths;
            self.border_style = border_style;
            self.border_colors = if border_widths.iter().any(|&w| w > 0.0) {
                let side = |i: usize| {
                    to_iced_color(if let Some(c) = side_cols[i] {
                        c
                    } else if side_kws[i].is_some() {
                        current_bc
                    } else {
                        fallback_bc
                    })
                };
                [side(0), side(1), side(2), side(3)]
            } else {
                [Color::TRANSPARENT; 4]
            };
            let ts_ref = ts.as_style_ref();
            if ts_ref.has_descendant_combinator() {
                combined_desc_ops.extend(ts_ref.descendant_entries_for_ctx(&base_ctx));
            }
        }
        let row_count = self.rows.len();
        for (r_idx, row) in self.rows.iter_mut().enumerate() {
            let mut rctx = base_ctx.clone();
            rctx.child_pos = Some(iss_core::ChildPosition::new(r_idx, row_count));
            let row_direct_ops = row
                .selector_style
                .as_ref()
                .map(|rs| rs.as_style_ref().direct_child_entries_for_ctx(&rctx))
                .unwrap_or_default();
            if let Some(ref rs) = row.selector_style {
                let resolved = crate::selector_ctx::resolve_cascaded_style(
                    rs,
                    &rctx,
                    &combined_desc_ops,
                    &[],
                );
                row.apply_row_style(&resolved.as_style_ref());
            }
            let cell_count = row.cells.len();
            for (c_idx, cell) in row.cells.iter_mut().enumerate() {
                if cell.selector_style.is_some()
                    || !row_direct_ops.is_empty()
                    || !combined_desc_ops.is_empty()
                {
                    let mut cctx = base_ctx.clone();
                    cctx.child_pos = Some(iss_core::ChildPosition::new(c_idx, cell_count));
                    let base = cell
                        .selector_style
                        .as_deref()
                        .cloned()
                        .unwrap_or_else(|| cell.base_cfg.to_base_style());
                    let resolved = crate::selector_ctx::resolve_cascaded_style(
                        &base,
                        &cctx,
                        &combined_desc_ops,
                        &row_direct_ops,
                    );
                    cell.cfg = CellStyleCfg::from_style(
                        &resolved.as_style_ref(),
                        cell.base_cfg.is_header,
                    );
                }
            }
        }
    }

    pub fn with_caption(
        mut self,
        caption: IssTableCaption<'a, Message, Theme, Renderer>,
    ) -> Self {
        self.caption = Some(caption);
        self
    }

    #[inline]
    fn effective_caption_side(&self) -> CaptionSide {
        self.caption
            .as_ref()
            .and_then(|c| c.caption_side)
            .unwrap_or(self.caption_side)
    }

    fn num_cols(&self) -> usize {
        self.rows.iter().map(|r| r.cells.len()).max().unwrap_or(0)
    }

    fn resolve_collapsed_borders_into(
        &self,
        num_rows: usize,
        num_cols: usize,
        v_borders: &mut Vec<CollapsedBorder>,
        h_borders: &mut Vec<CollapsedBorder>,
    ) {
        v_borders.clear();
        v_borders.resize(num_cols + 1, CollapsedBorder::NONE);
        h_borders.clear();
        h_borders.resize(num_rows + 1, CollapsedBorder::NONE);

        // 1. Cells have highest origin precedence in CSS 2.1 Section 17.6.2.1
        for (r_idx, row) in self.rows.iter().enumerate() {
            for (c_idx, cell) in row.cells.iter().enumerate() {
                let st = cell.cfg.border_style;
                let [bt, br, bb, bl] = cell.cfg.border_widths;
                let [ct, cr, cb, cl] = cell.cfg.border_colors;
                let el = CollapsedBorder::from_edge(bl, cl, st);
                let er = CollapsedBorder::from_edge(br, cr, st);
                let et = CollapsedBorder::from_edge(bt, ct, st);
                let eb = CollapsedBorder::from_edge(bb, cb, st);
                if el != CollapsedBorder::NONE {
                    v_borders[c_idx] = CollapsedBorder::resolve(v_borders[c_idx], el);
                }
                if er != CollapsedBorder::NONE {
                    v_borders[c_idx + 1] = CollapsedBorder::resolve(v_borders[c_idx + 1], er);
                }
                if et != CollapsedBorder::NONE {
                    h_borders[r_idx] = CollapsedBorder::resolve(h_borders[r_idx], et);
                }
                if eb != CollapsedBorder::NONE {
                    h_borders[r_idx + 1] = CollapsedBorder::resolve(h_borders[r_idx + 1], eb);
                }
            }
        }

        // 2. Rows have second origin precedence
        for (r_idx, row) in self.rows.iter().enumerate() {
            let st = row.border_style;
            let et = CollapsedBorder::from_edge(row.border_widths[0], row.border_colors[0], st);
            let eb = CollapsedBorder::from_edge(row.border_widths[2], row.border_colors[2], st);
            if et != CollapsedBorder::NONE {
                h_borders[r_idx] = CollapsedBorder::resolve(h_borders[r_idx], et);
            }
            if eb != CollapsedBorder::NONE {
                h_borders[r_idx + 1] = CollapsedBorder::resolve(h_borders[r_idx + 1], eb);
            }
            if num_cols > 0 {
                let el = CollapsedBorder::from_edge(row.border_widths[3], row.border_colors[3], st);
                let er = CollapsedBorder::from_edge(row.border_widths[1], row.border_colors[1], st);
                if el != CollapsedBorder::NONE {
                    v_borders[0] = CollapsedBorder::resolve(v_borders[0], el);
                }
                if er != CollapsedBorder::NONE {
                    v_borders[num_cols] = CollapsedBorder::resolve(v_borders[num_cols], er);
                }
            }
        }

        // 3. Outer table borders participate on edges 0 and N (lowest origin precedence)
        let st = self.border_style;
        if num_cols > 0 {
            let el = CollapsedBorder::from_edge(self.border_widths[3], self.border_colors[3], st);
            let er = CollapsedBorder::from_edge(self.border_widths[1], self.border_colors[1], st);
            if el != CollapsedBorder::NONE {
                v_borders[0] = CollapsedBorder::resolve(v_borders[0], el);
            }
            if er != CollapsedBorder::NONE {
                v_borders[num_cols] = CollapsedBorder::resolve(v_borders[num_cols], er);
            }
        }
        if num_rows > 0 {
            let et = CollapsedBorder::from_edge(self.border_widths[0], self.border_colors[0], st);
            let eb = CollapsedBorder::from_edge(self.border_widths[2], self.border_colors[2], st);
            if et != CollapsedBorder::NONE {
                h_borders[0] = CollapsedBorder::resolve(h_borders[0], et);
            }
            if eb != CollapsedBorder::NONE {
                h_borders[num_rows] = CollapsedBorder::resolve(h_borders[num_rows], eb);
            }
        }
    }

    /// Snaps floating-point `table-auto` column widths to integer pixels summing to `target.round()`
    /// via largest-remainder rounding (matching Blink `AutoTableLayout` pixel distribution).
    fn snap_auto_columns_largest_remainder(col_widths: &mut [f32], target: f32) {
        let n = col_widths.len();
        if n == 0 || !target.is_finite() {
            return;
        }
        let target_i = target.round().max(0.0) as i64;
        let mut sum_i = 0i64;
        let mut fracs = [0.0f32; 64];
        let mut used = [false; 64];
        let cap = n.min(64);
        for c in 0..n {
            let w = if col_widths[c].is_finite() {
                col_widths[c]
            } else {
                0.0
            };
            let fl = w.floor().max(0.0);
            if c < cap {
                fracs[c] = w - fl;
            }
            col_widths[c] = fl;
            sum_i = sum_i.saturating_add(fl as i64);
        }
        let rem = target_i.saturating_sub(sum_i).clamp(0, cap as i64) as usize;
        for _ in 0..rem.min(cap) {
            let mut best_c = None;
            let mut best_f = -1.0f32;
            for c in 0..cap {
                if !used[c] && fracs[c] > best_f {
                    best_f = fracs[c];
                    best_c = Some(c);
                }
            }
            if let Some(c) = best_c {
                col_widths[c] += 1.0;
                used[c] = true;
            } else {
                break;
            }
        }
    }

    #[inline]
    fn resolve_explicit_len(len: Option<IssLength>, ref_px: f32) -> Option<f32> {
        match len? {
            IssLength::Px(px) => Some(px),
            IssLength::Full if ref_px.is_finite() => Some(ref_px),
            IssLength::Fraction(n, d) if ref_px.is_finite() && d > 0 => {
                Some(ref_px * (f32::from(n) / f32::from(d)))
            }
            IssLength::Percent(p) if ref_px.is_finite() => Some(ref_px * (p / 100.0)),
            IssLength::CalcLinear(p, x) if ref_px.is_finite() => {
                Some(IssLength::eval_calc_linear(p, x, ref_px))
            }
            IssLength::Ch(c) => Some(c * 8.0),
            _ => None,
        }
    }

    #[inline]
    fn child_offset(&self) -> usize {
        usize::from(self.caption.is_some())
    }
}


impl<'a, Message, Theme, Renderer> From<IssTable<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::text::Renderer<Font = iced::font::Font>
        + adv_image::Renderer<Handle = widget_image::Handle>
        + 'static,
{
    fn from(t: IssTable<'a, Message, Theme, Renderer>) -> Self {
        Element::new(t)
    }
}

/// Builds a Tailwind/typed-styled table cell (`<td>`).
pub fn table_cell_tw<'a, 's, Message, Theme, Renderer>(
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
) -> IssTableCell<'a, Message, Theme, Renderer> {
    IssTableCell::new(content, classes, false)
}

/// Builds a Tailwind/typed-styled table header cell (`<th>`).
pub fn table_header_cell_tw<'a, 's, Message, Theme, Renderer>(
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
) -> IssTableCell<'a, Message, Theme, Renderer> {
    IssTableCell::new(content, classes, true)
}

/// Builds a Tailwind/typed-styled table row (`<tr>`).
pub fn table_row_tw<'a, 's, Message, Theme, Renderer>(
    cells: impl IntoIterator<Item = IssTableCell<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
) -> IssTableRow<'a, Message, Theme, Renderer> {
    IssTableRow::new(cells, classes)
}

/// Builds a Tailwind/typed-styled table caption (`<caption>`).
pub fn table_caption_tw<'a, 's, Message, Theme, Renderer>(
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
) -> IssTableCaption<'a, Message, Theme, Renderer> {
    IssTableCaption::new(content, classes)
}

fn wrap_table_outer<'a, Message, Theme, Renderer>(
    table: Element<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = iced::font::Font>
        + adv_image::Renderer<Handle = widget_image::Handle>
        + 'static,
{
    let has_outer_box = style.has_margin()
        || style.margin_auto_mask() != 0
        || style.is_sr_only()
        || style.opacity().is_some_and(|o| o < 0.999)
        || style.features().contains(iss_core::FeatureFlags::HAS_TRANSFORMS);
    if has_outer_box {
        use iss_core::schema::{PropBitSet, PropId};
        let mut keep = PropBitSet::EMPTY;
        keep.insert(PropId::MarginTop);
        keep.insert(PropId::MarginRight);
        keep.insert(PropId::MarginBottom);
        keep.insert(PropId::MarginLeft);
        keep.insert(PropId::Opacity);
        keep.insert(PropId::SrOnly);
        keep.insert(PropId::Transform);
        keep.insert(PropId::TransformOrigin);
        keep.insert(PropId::Perspective);
        keep.insert(PropId::PerspectiveOrigin);
        keep.insert(PropId::TransformStyle);
        keep.insert(PropId::BackfaceVisibility);
        let outer = style.keep_props(keep);
        crate::box_tw(table, outer)
    } else {
        table
    }
}

/// Builds a Tailwind/typed-styled HTML-parity table (`<table>`) without a caption.
pub fn table_tw<'a, 's, Message, Theme, Renderer>(
    rows: impl IntoIterator<Item = IssTableRow<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = iced::font::Font>
        + adv_image::Renderer<Handle = widget_image::Handle>
        + 'static,
{
    let style = classes.into_iss();
    if style.is_hidden() {
        return crate::layout_m5::IssHidden::new().into();
    }
    let table: Element<'a, Message, Theme, Renderer> = IssTable::new(rows, &style).into();
    wrap_table_outer(table, &style)
}

/// Builds a Tailwind/typed-styled HTML-parity table (`<table>`) with a `<caption>`.
pub fn table_with_caption_tw<'a, 's, Message, Theme, Renderer>(
    caption: IssTableCaption<'a, Message, Theme, Renderer>,
    rows: impl IntoIterator<Item = IssTableRow<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = iced::font::Font>
        + adv_image::Renderer<Handle = widget_image::Handle>
        + 'static,
{
    let style = classes.into_iss();
    if style.is_hidden() {
        return crate::layout_m5::IssHidden::new().into();
    }
    let table: Element<'a, Message, Theme, Renderer> =
        IssTable::new(rows, &style).with_caption(caption).into();
    wrap_table_outer(table, &style)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn css_2_1_border_collapse_conflict_resolution_precedence() {
        let red = Color::from_rgb(1.0, 0.0, 0.0);
        let blue = Color::from_rgb(0.0, 0.0, 1.0);

        let solid_1 = CollapsedBorder::from_edge(1.0, red, BorderStyle::Solid);
        let solid_4 = CollapsedBorder::from_edge(4.0, blue, BorderStyle::Solid);
        let double_2 = CollapsedBorder::from_edge(2.0, red, BorderStyle::Double);
        let solid_2 = CollapsedBorder::from_edge(2.0, blue, BorderStyle::Solid);
        let dashed_2 = CollapsedBorder::from_edge(2.0, red, BorderStyle::Dashed);
        let dotted_2 = CollapsedBorder::from_edge(2.0, blue, BorderStyle::Dotted);
        let hidden = CollapsedBorder::from_edge(0.0, Color::TRANSPARENT, BorderStyle::Hidden);
        let none = CollapsedBorder::from_edge(0.0, Color::TRANSPARENT, BorderStyle::None);

        // Rule 1: `hidden` suppresses even a thicker 4px solid border
        assert_eq!(CollapsedBorder::resolve(solid_4, hidden), CollapsedBorder::HIDDEN);
        assert_eq!(CollapsedBorder::resolve(hidden, solid_4), CollapsedBorder::HIDDEN);

        // Rule 2: `none` loses to any active border
        assert_eq!(CollapsedBorder::resolve(none, solid_1), solid_1);
        assert_eq!(CollapsedBorder::resolve(solid_1, none), solid_1);

        // Rule 3: Wider border wins regardless of style
        assert_eq!(CollapsedBorder::resolve(double_2, solid_4), solid_4);
        assert_eq!(CollapsedBorder::resolve(solid_4, double_2), solid_4);

        // Rule 4: Equal width tie-break `double > solid > dashed > dotted`
        assert_eq!(CollapsedBorder::resolve(solid_2, double_2), double_2);
        assert_eq!(CollapsedBorder::resolve(dashed_2, solid_2), solid_2);
        assert_eq!(CollapsedBorder::resolve(dotted_2, dashed_2), dashed_2);

        // Rule 5: Equal width & style preserves higher-origin first argument (cell > row > table)
        let cell_2 = CollapsedBorder::from_edge(2.0, red, BorderStyle::Solid);
        let row_2 = CollapsedBorder::from_edge(2.0, blue, BorderStyle::Solid);
        assert_eq!(CollapsedBorder::resolve(cell_2, row_2), cell_2);
    }

    #[test]
    fn table_auto_largest_remainder_column_snapping_matches_blink() {
        let mut cols = [36.29f32, 119.24f32, 41.47f32];
        IssTable::<(), (), ()>::snap_auto_columns_largest_remainder(&mut cols, 197.0);
        assert_eq!(cols, [36.0, 119.0, 42.0]);
    }
}
