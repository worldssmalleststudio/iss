//! Modular Section 10 Tables engine for ISS (`#140..#143`):
//! - `border-collapse` / `border-separate` (1x shared collapsed borders with zero double-thick seams)
//! - `border-spacing-*` / `border-spacing-x-*` / `border-spacing-y-*`
//! - `table-auto` (content-measured column distribution) / `table-fixed` (explicit + equal column distribution)
//! - `caption-top` / `caption-bottom` placement matching Chromium HTML `<table>` layout
//! - Zero `unsafe` code; works identically across `tiny-skia` and `wgpu` renderers.

use iced::advanced::image as adv_image;
use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::border::Border;
use iced::widget::{container, image as widget_image, scrollable};
use iced::{
    event, mouse, Background, Color, Element, Event, Length, Padding, Point, Rectangle, Shadow,
    Size, Vector,
};

use iss_core::{
    BorderCollapse, BorderStyle, CaptionSide, IssLength, StyleRef, TableLayout, TextAlign,
    VerticalAlign, DEFAULT_BORDER_COLOR,
};

use crate::decorators::corners_to_radius;
use crate::{to_iced_color, IntoIss};

/// Resolved styling metadata for a single table cell (`<th>` / `<td>`).
#[derive(Clone, Copy)]
struct CellStyleCfg {
    width: Option<IssLength>,
    height: Option<IssLength>,
    pad: [f32; 4],
    border_widths: [f32; 4],
    border_colors: [Color; 4],
    border_style: BorderStyle,
    border_radius: [f32; 4],
    bg: Option<Color>,
    text_color: Option<Color>,
    text_align: Option<TextAlign>,
    vertical_align: VerticalAlign,
    is_header: bool,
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
        let fallback_bc = style.border_color().unwrap_or(DEFAULT_BORDER_COLOR);
        let side_cols = style.border_side_colors();
        let border_colors = if border_widths.iter().any(|&w| w > 0.0) {
            [
                to_iced_color(side_cols[0].unwrap_or(fallback_bc)),
                to_iced_color(side_cols[1].unwrap_or(fallback_bc)),
                to_iced_color(side_cols[2].unwrap_or(fallback_bc)),
                to_iced_color(side_cols[3].unwrap_or(fallback_bc)),
            ]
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
            border_radius: style.resolved_border_radius(),
            bg: style.bg().map(to_iced_color),
            text_color: style.text_color().map(to_iced_color),
            text_align: style.text_align(),
            vertical_align: style.vertical_align().unwrap_or(VerticalAlign::Middle),
            is_header,
        }
    }
}

/// A single styled table cell (`<th>` / `<td>`) constructed via [`table_cell_tw`].
pub struct IssTableCell<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    cfg: CellStyleCfg,
}

impl<'a, Message, Theme, Renderer> IssTableCell<'a, Message, Theme, Renderer> {
    pub fn new<'s>(
        content: impl Into<Element<'a, Message, Theme, Renderer>>,
        classes: impl IntoIss<'s>,
        is_header: bool,
    ) -> Self {
        let style = classes.into_iss();
        let cfg = CellStyleCfg::from_style(&style, is_header);
        Self {
            content: content.into(),
            cfg,
        }
    }
}

/// A single styled table row (`<tr>`) constructed via [`table_row_tw`].
pub struct IssTableRow<'a, Message, Theme, Renderer> {
    cells: Vec<IssTableCell<'a, Message, Theme, Renderer>>,
    bg: Option<Color>,
    text_color: Option<Color>,
    border_widths: [f32; 4],
    border_colors: [Color; 4],
    border_style: BorderStyle,
}

impl<'a, Message, Theme, Renderer> IssTableRow<'a, Message, Theme, Renderer> {
    pub fn new<'s>(
        cells: impl IntoIterator<Item = IssTableCell<'a, Message, Theme, Renderer>>,
        classes: impl IntoIss<'s>,
    ) -> Self {
        let style = classes.into_iss();
        let border_style = style.border_style().unwrap_or(BorderStyle::Solid);
        let border_widths = if matches!(border_style, BorderStyle::None | BorderStyle::Hidden) {
            [0.0; 4]
        } else {
            style.resolved_border_widths()
        };
        let fallback_bc = style.border_color().unwrap_or(DEFAULT_BORDER_COLOR);
        let side_cols = style.border_side_colors();
        let border_colors = if border_widths.iter().any(|&w| w > 0.0) {
            [
                to_iced_color(side_cols[0].unwrap_or(fallback_bc)),
                to_iced_color(side_cols[1].unwrap_or(fallback_bc)),
                to_iced_color(side_cols[2].unwrap_or(fallback_bc)),
                to_iced_color(side_cols[3].unwrap_or(fallback_bc)),
            ]
        } else {
            [Color::TRANSPARENT; 4]
        };
        Self {
            cells: cells.into_iter().collect(),
            bg: style.bg().map(to_iced_color),
            text_color: style.text_color().map(to_iced_color),
            border_widths,
            border_colors,
            border_style,
        }
    }
}

/// Resolved collapsed border segment per CSS 2.1 Section 17.6.2.1 conflict resolution.
#[derive(Debug, Clone, Copy, PartialEq)]
struct CollapsedBorder {
    width: f32,
    color: Color,
    style: BorderStyle,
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
    content: Element<'a, Message, Theme, Renderer>,
    caption_side: Option<CaptionSide>,
    pad: [f32; 4],
    margin: [f32; 4],
    bg: Option<Color>,
    text_color: Option<Color>,
    text_align: TextAlign,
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
            bg: style.bg().map(to_iced_color),
            text_color: style.text_color().map(to_iced_color),
            text_align: style.text_align().unwrap_or(TextAlign::Center),
        }
    }
}

/// Cached per-layout solved table geometry & reusable scratch buffers stored inside the widget `Tree` state
/// so `draw()` performs zero heap allocations and repeated `layout()` passes reuse existing capacities.
#[derive(Debug, Clone, Default)]
struct TableLayoutState {
    num_cols: usize,
    num_rows: usize,
    /// Table grid border-box origin relative to `IssTable` bounds.
    grid_x: f32,
    grid_y: f32,
    grid_w: f32,
    grid_h: f32,
    /// Solved column interior widths (in collapse mode: cell box between vertical borders;
    /// in separate mode: full cell border-box width).
    col_widths: Vec<f32>,
    /// Solved row heights.
    row_heights: Vec<f32>,
    /// Grid-relative column x offsets (`len = num_cols`), cached for zero-alloc `draw()`.
    col_x: Vec<f32>,
    /// Grid-relative row y offsets (`len = num_rows`), cached for zero-alloc `draw()`.
    row_y: Vec<f32>,
    /// Vertical collapsed borders (`len = num_cols + 1`, collapse mode only).
    v_borders: Vec<CollapsedBorder>,
    /// Horizontal collapsed borders (`len = num_rows + 1`, collapse mode only).
    h_borders: Vec<CollapsedBorder>,
    /// Caption box rect relative to `IssTable` bounds (if caption present).
    caption_rect: Option<Rectangle>,
    /// Reusable layout scratch buffers (zero realloc after warmup).
    scratch_explicit: Vec<Option<f32>>,
    scratch_max_w: Vec<f32>,
    scratch_min_w: Vec<f32>,
}

/// Real Iced HTML-parity table widget (`<table>`) supporting `table-auto`, `table-fixed`,
/// `border-collapse`, `border-separate`, `border-spacing-x/y`, and `caption-top`/`caption-bottom`.
pub struct IssTable<'a, Message, Theme, Renderer> {
    caption: Option<IssTableCaption<'a, Message, Theme, Renderer>>,
    rows: Vec<IssTableRow<'a, Message, Theme, Renderer>>,
    width: Option<IssLength>,
    height: Option<IssLength>,
    bg: Option<Color>,
    text_color: Option<Color>,
    border_widths: [f32; 4],
    border_colors: [Color; 4],
    border_style: BorderStyle,
    border_radius: [f32; 4],
    border_collapse: BorderCollapse,
    spacing_x: f32,
    spacing_y: f32,
    table_layout: TableLayout,
    caption_side: CaptionSide,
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
        let fallback_bc = style.border_color().unwrap_or(DEFAULT_BORDER_COLOR);
        let side_cols = style.border_side_colors();
        let border_colors = if border_widths.iter().any(|&w| w > 0.0) {
            [
                to_iced_color(side_cols[0].unwrap_or(fallback_bc)),
                to_iced_color(side_cols[1].unwrap_or(fallback_bc)),
                to_iced_color(side_cols[2].unwrap_or(fallback_bc)),
                to_iced_color(side_cols[3].unwrap_or(fallback_bc)),
            ]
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
        Self {
            caption: None,
            rows: rows.into_iter().collect(),
            width: style.effective_width(),
            height: style.effective_height(),
            bg: style.bg().map(to_iced_color),
            text_color: style.text_color().map(to_iced_color),
            border_widths,
            border_colors,
            border_style,
            border_radius: style.resolved_border_radius(),
            border_collapse,
            spacing_x,
            spacing_y,
            table_layout: style.table_layout().unwrap_or(TableLayout::Auto),
            caption_side: style.caption_side().unwrap_or(CaptionSide::Top),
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
        if n == 0 {
            return;
        }
        let target_i = target.round().max(0.0) as i32;
        let mut sum_i = 0i32;
        let mut fracs = [0.0f32; 64];
        let mut used = [false; 64];
        let cap = n.min(64);
        for c in 0..n {
            let fl = col_widths[c].floor().max(0.0);
            if c < cap {
                fracs[c] = col_widths[c] - fl;
            }
            col_widths[c] = fl;
            sum_i += fl as i32;
        }
        let rem = (target_i - sum_i).max(0) as usize;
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
            IssLength::Ch(c) => Some(c * 8.0),
            _ => None,
        }
    }

    #[inline]
    fn child_offset(&self) -> usize {
        usize::from(self.caption.is_some())
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssTable<'a, Message, Theme, Renderer>
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<TableLayoutState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(TableLayoutState::default())
    }

    fn children(&self) -> Vec<Tree> {
        let mut kids = Vec::new();
        if let Some(cap) = &self.caption {
            kids.push(Tree::new(&cap.content));
        }
        for row in &self.rows {
            for cell in &row.cells {
                kids.push(Tree::new(&cell.content));
            }
        }
        kids
    }

    fn diff(&self, tree: &mut Tree) {
        let mut elems: Vec<&Element<'a, Message, Theme, Renderer>> = Vec::new();
        if let Some(cap) = &self.caption {
            elems.push(&cap.content);
        }
        for row in &self.rows {
            for cell in &row.cells {
                elems.push(&cell.content);
            }
        }
        tree.diff_children(&elems);
    }

    fn size(&self) -> Size<Length> {
        let w = match self.width {
            Some(IssLength::Full | IssLength::Screen | IssLength::Svw | IssLength::Lvw | IssLength::Dvw) => {
                Length::Fill
            }
            Some(IssLength::Px(px)) => Length::Fixed(px),
            _ => Length::Shrink,
        };
        let h = match self.height {
            Some(IssLength::Full | IssLength::Screen | IssLength::Svh | IssLength::Lvh | IssLength::Dvh) => {
                Length::Fill
            }
            Some(IssLength::Px(px)) => Length::Fixed(px),
            _ => Length::Shrink,
        };
        Size::new(w, h)
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let num_rows = self.rows.len();
        let num_cols = self.num_cols();
        let max_size = limits.max();
        let definite_table_w = Self::resolve_explicit_len(self.width, max_size.width);
        let collapse = self.border_collapse == BorderCollapse::Collapse;

        // Reuse TableLayoutState scratch Vecs in-place (zero Vec heap allocs after first layout).
        let mut st = std::mem::take(tree.state.downcast_mut::<TableLayoutState>());

        if collapse {
            self.resolve_collapsed_borders_into(
                num_rows,
                num_cols,
                &mut st.v_borders,
                &mut st.h_borders,
            );
        } else {
            st.v_borders.clear();
            st.h_borders.clear();
        }

        let horiz_chrome: f32 = if collapse {
            st.v_borders.iter().map(|b| b.width).sum()
        } else {
            self.border_widths[3]
                + self.border_widths[1]
                + self.spacing_x * ((num_cols + 1) as f32)
        };
        let vert_chrome: f32 = if collapse {
            st.h_borders.iter().map(|b| b.width).sum()
        } else {
            self.border_widths[0]
                + self.border_widths[2]
                + self.spacing_y * ((num_rows + 1) as f32)
        };

        let target_table_w = definite_table_w.unwrap_or(max_size.width);
        let avail_cols_w = (target_table_w - horiz_chrome).max(0.0);

        st.col_widths.clear();
        st.col_widths.resize(num_cols, 0.0);
        let base_idx = self.child_offset();

        if num_cols > 0 {
            if self.table_layout == TableLayout::Fixed && target_table_w.is_finite() {
                // `table-fixed`: explicit widths from first row, remaining space split equally.
                st.scratch_explicit.clear();
                st.scratch_explicit.resize(num_cols, None);
                if let Some(first_row) = self.rows.first() {
                    for (c, cell) in first_row.cells.iter().enumerate() {
                        if let Some(ew) = Self::resolve_explicit_len(cell.cfg.width, avail_cols_w) {
                            let cw = if collapse {
                                (ew - (st.v_borders[c].width + st.v_borders[c + 1].width) * 0.5)
                                    .max(0.0)
                            } else {
                                ew
                            };
                            st.scratch_explicit[c] = Some(cw);
                        }
                    }
                }
                let mut used = 0.0f32;
                let mut auto_count = 0usize;
                for ew in &st.scratch_explicit {
                    if let Some(w) = ew {
                        used += *w;
                    } else {
                        auto_count += 1;
                    }
                }
                let rem = (avail_cols_w - used).max(0.0);
                let each = if auto_count > 0 {
                    rem / (auto_count as f32)
                } else {
                    0.0
                };
                for c in 0..num_cols {
                    st.col_widths[c] = st.scratch_explicit[c].unwrap_or(each);
                }
                // Snap columns cleanly to integer pixels via cumulative rounding matching Blink.
                let mut prev_end = 0.0f32;
                let mut running = 0.0f32;
                for (c, w) in st.col_widths.iter_mut().enumerate() {
                    running += *w;
                    let end = if c + 1 == num_cols {
                        avail_cols_w.round()
                    } else {
                        running.round()
                    };
                    *w = (end - prev_end).max(0.0);
                    prev_end = end;
                }
            } else {
                // `table-auto`: measure natural max-content & min-content width of every column.
                st.scratch_max_w.clear();
                st.scratch_max_w.resize(num_cols, 0.0);
                st.scratch_min_w.clear();
                st.scratch_min_w.resize(num_cols, 0.0);
                st.scratch_explicit.clear();
                st.scratch_explicit.resize(num_cols, None);
                let mut idx = base_idx;
                for row in &self.rows {
                    for (c, cell) in row.cells.iter().enumerate() {
                        let cell_pad_x = cell.cfg.pad[3] + cell.cfg.pad[1];
                        let cell_bw_x = if collapse {
                            0.0
                        } else {
                            cell.cfg.border_widths[3] + cell.cfg.border_widths[1]
                        };
                        let probe_max = layout::Limits::new(Size::ZERO, Size::new(10000.0, 10000.0));
                        let n_max = cell.content.as_widget().layout(
                            &mut tree.children[idx],
                            renderer,
                            &probe_max,
                        );
                        let nat = n_max.size().width.ceil() + cell_pad_x + cell_bw_x;
                        if nat > st.scratch_max_w[c] {
                            st.scratch_max_w[c] = nat;
                        }
                        let probe_min = layout::Limits::new(Size::ZERO, Size::new(1.0, 10000.0));
                        let n_min = cell.content.as_widget().layout(
                            &mut tree.children[idx],
                            renderer,
                            &probe_min,
                        );
                        let mn = n_min.size().width.ceil() + cell_pad_x + cell_bw_x;
                        if mn > st.scratch_min_w[c] {
                            st.scratch_min_w[c] = mn;
                        }
                        if st.scratch_explicit[c].is_none() {
                            if let Some(ew) =
                                Self::resolve_explicit_len(cell.cfg.width, avail_cols_w)
                            {
                                st.scratch_explicit[c] = Some(ew);
                            }
                        }
                        idx += 1;
                    }
                }
                for c in 0..num_cols {
                    if let Some(ew) = st.scratch_explicit[c] {
                        st.scratch_max_w[c] = st.scratch_max_w[c].max(ew);
                        st.scratch_min_w[c] = st.scratch_min_w[c].min(st.scratch_max_w[c]);
                    }
                }

                let sum_max: f32 = st.scratch_max_w.iter().sum();
                let sum_min: f32 = st.scratch_min_w.iter().sum();

                if definite_table_w.is_some() && avail_cols_w.is_finite() {
                    if sum_max <= avail_cols_w && sum_max > 0.0 {
                        // Distribute extra space proportionally to natural column max-content width
                        // (matching Blink AutoTableLayout).
                        let extra = avail_cols_w - sum_max;
                        for c in 0..num_cols {
                            st.col_widths[c] =
                                st.scratch_max_w[c] + extra * (st.scratch_max_w[c] / sum_max);
                        }
                    } else if sum_max > avail_cols_w {
                        if sum_min < avail_cols_w && sum_max > sum_min {
                            let ratio = (avail_cols_w - sum_min) / (sum_max - sum_min);
                            for c in 0..num_cols {
                                st.col_widths[c] = st.scratch_min_w[c]
                                    + (st.scratch_max_w[c] - st.scratch_min_w[c]) * ratio;
                            }
                        } else if sum_max > 0.0 {
                            let scale = avail_cols_w / sum_max;
                            for c in 0..num_cols {
                                st.col_widths[c] = st.scratch_max_w[c] * scale;
                            }
                        }
                    } else {
                        let each = avail_cols_w / (num_cols as f32);
                        st.col_widths.fill(each);
                    }
                    Self::snap_auto_columns_largest_remainder(&mut st.col_widths, avail_cols_w);
                } else {
                    for c in 0..num_cols {
                        st.col_widths[c] = st.scratch_max_w[c].ceil();
                    }
                }
            }
        }

        let grid_w = if let Some(dw) = definite_table_w {
            dw.round()
        } else {
            (st.col_widths.iter().sum::<f32>() + horiz_chrome).round()
        };

        // Lay out caption (if present) at `grid_w`.
        let mut caption_node: Option<layout::Node> = None;
        let mut caption_outer_h = 0.0f32;
        let mut caption_box_h = 0.0f32;
        if let Some(cap) = &self.caption {
            let cap_inner_w = (grid_w - cap.pad[3] - cap.pad[1] - cap.margin[3] - cap.margin[1]).max(0.0);
            let cap_limits = layout::Limits::new(Size::ZERO, Size::new(cap_inner_w, max_size.height));
            let cn = cap
                .content
                .as_widget()
                .layout(&mut tree.children[0], renderer, &cap_limits);
            caption_box_h = (cn.size().height + cap.pad[0] + cap.pad[2]).ceil();
            caption_outer_h = caption_box_h + cap.margin[0] + cap.margin[2];
            caption_node = Some(cn);
        }

        // Measure all cells at their resolved column widths to compute row heights.
        st.row_heights.clear();
        st.row_heights.resize(num_rows, 0.0);
        let mut cell_nodes: Vec<layout::Node> = Vec::with_capacity(tree.children.len());
        let mut idx = base_idx;
        for (r_idx, row) in self.rows.iter().enumerate() {
            let mut rh = 0.0f32;
            for (c_idx, cell) in row.cells.iter().enumerate() {
                let cw = st.col_widths[c_idx];
                let cell_bw_x = if collapse {
                    0.0
                } else {
                    cell.cfg.border_widths[3] + cell.cfg.border_widths[1]
                };
                let cell_bw_y = if collapse {
                    0.0
                } else {
                    cell.cfg.border_widths[0] + cell.cfg.border_widths[2]
                };
                let content_w = (cw - cell_bw_x - cell.cfg.pad[3] - cell.cfg.pad[1]).max(0.0);
                let cell_limits =
                    layout::Limits::new(Size::ZERO, Size::new(content_w, max_size.height));
                let node = cell
                    .content
                    .as_widget()
                    .layout(&mut tree.children[idx], renderer, &cell_limits);
                let mut ch = (node.size().height + cell.cfg.pad[0] + cell.cfg.pad[2] + cell_bw_y).ceil();
                if let Some(eh) = Self::resolve_explicit_len(cell.cfg.height, max_size.height) {
                    ch = ch.max(eh);
                }
                if ch > rh {
                    rh = ch;
                }
                cell_nodes.push(node);
                idx += 1;
            }
            st.row_heights[r_idx] = rh;
        }

        let grid_h = (st.row_heights.iter().sum::<f32>() + vert_chrome).round();
        let cap_side = self.effective_caption_side();
        let (caption_rect, grid_y) = if let Some(cap) = &self.caption {
            match cap_side {
                CaptionSide::Top => (
                    Some(Rectangle {
                        x: cap.margin[3],
                        y: cap.margin[0],
                        width: (grid_w - cap.margin[3] - cap.margin[1]).max(0.0),
                        height: caption_box_h,
                    }),
                    caption_outer_h,
                ),
                CaptionSide::Bottom => (
                    Some(Rectangle {
                        x: cap.margin[3],
                        y: grid_h + cap.margin[0],
                        width: (grid_w - cap.margin[3] - cap.margin[1]).max(0.0),
                        height: caption_box_h,
                    }),
                    0.0,
                ),
            }
        } else {
            (None, 0.0)
        };

        let total_h = grid_h + caption_outer_h;

        // Position all child layout nodes in final coordinates.
        let mut positioned: Vec<layout::Node> = Vec::with_capacity(tree.children.len());
        if let (Some(cap), Some(cn), Some(crect)) = (&self.caption, caption_node, caption_rect) {
            let inner_w = (crect.width - cap.pad[3] - cap.pad[1]).max(0.0);
            let cx = match cap.text_align {
                TextAlign::Center => crect.x + cap.pad[3] + ((inner_w - cn.size().width) * 0.5).max(0.0),
                TextAlign::Right | TextAlign::End => {
                    crect.x + crect.width - cap.pad[1] - cn.size().width
                }
                _ => crect.x + cap.pad[3],
            };
            let cy = crect.y + cap.pad[0];
            positioned.push(cn.move_to(Point::new(cx.round(), cy.round())));
        }

        // Precompute & cache grid-relative column/row origins in `TableLayoutState` (zero-alloc `draw()`).
        st.col_x.clear();
        st.col_x.resize(num_cols, 0.0);
        let mut cx_acc = if collapse {
            0.0
        } else {
            self.border_widths[3] + self.spacing_x
        };
        for c in 0..num_cols {
            if collapse {
                cx_acc += st.v_borders[c].width;
                st.col_x[c] = cx_acc;
                cx_acc += st.col_widths[c];
            } else {
                st.col_x[c] = cx_acc;
                cx_acc += st.col_widths[c] + self.spacing_x;
            }
        }

        st.row_y.clear();
        st.row_y.resize(num_rows, 0.0);
        let mut ry_acc = if collapse {
            0.0
        } else {
            self.border_widths[0] + self.spacing_y
        };
        for r in 0..num_rows {
            if collapse {
                ry_acc += st.h_borders[r].width;
                st.row_y[r] = ry_acc;
                ry_acc += st.row_heights[r];
            } else {
                st.row_y[r] = ry_acc;
                ry_acc += st.row_heights[r] + self.spacing_y;
            }
        }

        let mut node_iter = cell_nodes.into_iter();
        for (r_idx, row) in self.rows.iter().enumerate() {
            let rh = st.row_heights[r_idx];
            for (c_idx, cell) in row.cells.iter().enumerate() {
                let cw = st.col_widths[c_idx];
                let node = node_iter.next().expect("cell node count matches");
                let bl = if collapse { 0.0 } else { cell.cfg.border_widths[3] };
                let br = if collapse { 0.0 } else { cell.cfg.border_widths[1] };
                let bt = if collapse { 0.0 } else { cell.cfg.border_widths[0] };
                let bb = if collapse { 0.0 } else { cell.cfg.border_widths[2] };

                let inner_w = (cw - bl - br - cell.cfg.pad[3] - cell.cfg.pad[1]).max(0.0);
                let inner_h = (rh - bt - bb - cell.cfg.pad[0] - cell.cfg.pad[2]).max(0.0);
                let ns = node.size();

                let align = cell.cfg.text_align.unwrap_or(if cell.cfg.is_header {
                    TextAlign::Center
                } else {
                    TextAlign::Left
                });
                let ox = match align {
                    TextAlign::Center => ((inner_w - ns.width) * 0.5).max(0.0),
                    TextAlign::Right | TextAlign::End => (inner_w - ns.width).max(0.0),
                    _ => 0.0,
                };
                let oy = match cell.cfg.vertical_align {
                    VerticalAlign::Top | VerticalAlign::TextTop => 0.0,
                    VerticalAlign::Bottom | VerticalAlign::TextBottom => (inner_h - ns.height).max(0.0),
                    _ => ((inner_h - ns.height) * 0.5).max(0.0),
                };

                let px = st.col_x[c_idx] + bl + cell.cfg.pad[3] + ox;
                let py = grid_y + st.row_y[r_idx] + bt + cell.cfg.pad[0] + oy;
                positioned.push(node.move_to(Point::new(px.round(), py.round())));
            }
        }

        st.num_cols = num_cols;
        st.num_rows = num_rows;
        st.grid_x = 0.0;
        st.grid_y = grid_y;
        st.grid_w = grid_w;
        st.grid_h = grid_h;
        st.caption_rect = caption_rect;
        *tree.state.downcast_mut::<TableLayoutState>() = st;

        layout::Node::with_children(Size::new(grid_w, total_h), positioned)
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let mut layouts = layout.children();
        let mut idx = 0;
        if let Some(cap) = &self.caption {
            if let Some(cl) = layouts.next() {
                cap.content
                    .as_widget()
                    .operate(&mut tree.children[idx], cl, renderer, operation);
            }
            idx += 1;
        }
        for row in &self.rows {
            for cell in &row.cells {
                if let Some(cl) = layouts.next() {
                    cell.content
                        .as_widget()
                        .operate(&mut tree.children[idx], cl, renderer, operation);
                }
                idx += 1;
            }
        }
    }

    fn on_event(
        &mut self,
        tree: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) -> event::Status {
        let mut layouts = layout.children();
        let mut idx = 0;
        if let Some(cap) = &mut self.caption {
            if let Some(cl) = layouts.next() {
                let st = cap.content.as_widget_mut().on_event(
                    &mut tree.children[idx],
                    event.clone(),
                    cl,
                    cursor,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
                if st == event::Status::Captured {
                    return st;
                }
            }
            idx += 1;
        }
        for row in &mut self.rows {
            for cell in &mut row.cells {
                if let Some(cl) = layouts.next() {
                    let st = cell.content.as_widget_mut().on_event(
                        &mut tree.children[idx],
                        event.clone(),
                        cl,
                        cursor,
                        renderer,
                        clipboard,
                        shell,
                        viewport,
                    );
                    if st == event::Status::Captured {
                        return st;
                    }
                }
                idx += 1;
            }
        }
        event::Status::Ignored
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let st = tree.state.downcast_ref::<TableLayoutState>();
        let table_text_color = self.text_color.unwrap_or(style.text_color);
        let collapse = self.border_collapse == BorderCollapse::Collapse;

        let grid_bounds = Rectangle {
            x: bounds.x + st.grid_x,
            y: bounds.y + st.grid_y,
            width: st.grid_w,
            height: st.grid_h,
        };

        // 1. Table background & (in separate mode) outer table border.
        if let Some(bg) = self.bg {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: grid_bounds,
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: corners_to_radius(self.border_radius),
                    },
                    shadow: Shadow::default(),
                },
                Background::Color(bg),
            );
        }
        if !collapse && self.border_widths.iter().any(|&w| w > 0.0) {
            crate::borders::draw_borders(
                renderer,
                grid_bounds,
                self.border_widths,
                self.border_colors,
                self.border_radius,
                self.border_style,
                viewport,
            );
        }

        let mut layouts = layout.children();
        let mut child_idx = 0;

        // 2. Caption background + content.
        if let Some(cap) = &self.caption {
            if let Some(crect) = st.caption_rect {
                let abs_rect = Rectangle {
                    x: bounds.x + crect.x,
                    y: bounds.y + crect.y,
                    width: crect.width,
                    height: crect.height,
                };
                if let Some(cbg) = cap.bg {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: abs_rect,
                            border: Border::default(),
                            shadow: Shadow::default(),
                        },
                        Background::Color(cbg),
                    );
                }
            }
            if let Some(cl) = layouts.next() {
                let cstyle = renderer::Style {
                    text_color: cap.text_color.unwrap_or(table_text_color),
                };
                cap.content.as_widget().draw(
                    &tree.children[child_idx],
                    renderer,
                    theme,
                    &cstyle,
                    cl,
                    cursor,
                    viewport,
                );
            }
            child_idx += 1;
        }

        // 3. Cells (background, separate border, and content) using cached zero-alloc coordinates.
        for (r_idx, row) in self.rows.iter().enumerate() {
            let row_tc = row.text_color.unwrap_or(table_text_color);
            let ry = grid_bounds.y + st.row_y[r_idx];
            let rh = st.row_heights[r_idx];
            for (c_idx, cell) in row.cells.iter().enumerate() {
                let cell_rect = Rectangle {
                    x: grid_bounds.x + st.col_x[c_idx],
                    y: ry,
                    width: st.col_widths[c_idx],
                    height: rh,
                };
                let cell_bg = cell.cfg.bg.or(row.bg);
                if let Some(bg) = cell_bg {
                    let rad = if collapse {
                        [0.0; 4]
                    } else {
                        cell.cfg.border_radius
                    };
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: cell_rect,
                            border: Border {
                                color: Color::TRANSPARENT,
                                width: 0.0,
                                radius: corners_to_radius(rad),
                            },
                            shadow: Shadow::default(),
                        },
                        Background::Color(bg),
                    );
                }

                if let Some(cl) = layouts.next() {
                    let cstyle = renderer::Style {
                        text_color: cell.cfg.text_color.unwrap_or(row_tc),
                    };
                    cell.content.as_widget().draw(
                        &tree.children[child_idx],
                        renderer,
                        theme,
                        &cstyle,
                        cl,
                        cursor,
                        viewport,
                    );
                }
                child_idx += 1;

                if !collapse && cell.cfg.border_widths.iter().any(|&w| w > 0.0) {
                    crate::borders::draw_borders(
                        renderer,
                        cell_rect,
                        cell.cfg.border_widths,
                        cell.cfg.border_colors,
                        cell.cfg.border_radius,
                        cell.cfg.border_style,
                        viewport,
                    );
                }
            }
        }

        // 4. In `border-collapse` mode, paint shared 1x grid border lines cleanly (zero double seams)
        // honoring resolved CSS 2.1 Section 17.6.2.1 styles (`double > solid > dashed > dotted`, `hidden` omitted).
        if collapse && st.num_cols > 0 && st.num_rows > 0 {
            let paint_collapsed_line =
                |r: &mut Renderer, rect: Rectangle, horizontal: bool, b: CollapsedBorder| {
                    if b.width <= 0.0 || b.color.a <= 0.0 || matches!(b.style, BorderStyle::None | BorderStyle::Hidden) {
                        return;
                    }
                    match b.style {
                        BorderStyle::Solid => {
                            r.fill_quad(
                                renderer::Quad {
                                    bounds: rect,
                                    border: Border::default(),
                                    shadow: Shadow::default(),
                                },
                                Background::Color(b.color),
                            );
                        }
                        BorderStyle::Double if b.width >= 3.0 => {
                            let line_t = (b.width / 3.0).floor().max(1.0);
                            let (r1, r2) = if horizontal {
                                (
                                    Rectangle { height: line_t, ..rect },
                                    Rectangle { y: rect.y + b.width - line_t, height: line_t, ..rect },
                                )
                            } else {
                                (
                                    Rectangle { width: line_t, ..rect },
                                    Rectangle { x: rect.x + b.width - line_t, width: line_t, ..rect },
                                )
                            };
                            for seg in [r1, r2] {
                                r.fill_quad(
                                    renderer::Quad {
                                        bounds: seg,
                                        border: Border::default(),
                                        shadow: Shadow::default(),
                                    },
                                    Background::Color(b.color),
                                );
                            }
                        }
                        BorderStyle::Dashed | BorderStyle::Dotted => {
                            let (dash, gap) = if b.style == BorderStyle::Dotted {
                                (b.width.max(1.0), b.width.max(1.0))
                            } else {
                                ((b.width * 3.0).max(3.0), (b.width * 2.0).max(2.0))
                            };
                            let step = dash + gap;
                            let len = if horizontal { rect.width } else { rect.height };
                            let mut pos = 0.0f32;
                            while pos < len {
                                let seg_len = dash.min(len - pos);
                                let seg = if horizontal {
                                    Rectangle { x: rect.x + pos, width: seg_len, ..rect }
                                } else {
                                    Rectangle { y: rect.y + pos, height: seg_len, ..rect }
                                };
                                r.fill_quad(
                                    renderer::Quad {
                                        bounds: seg,
                                        border: Border::default(),
                                        shadow: Shadow::default(),
                                    },
                                    Background::Color(b.color),
                                );
                                pos += step;
                            }
                        }
                        _ => {
                            r.fill_quad(
                                renderer::Quad {
                                    bounds: rect,
                                    border: Border::default(),
                                    shadow: Shadow::default(),
                                },
                                Background::Color(b.color),
                            );
                        }
                    }
                };

            // Horizontal grid lines (`0..=num_rows`)
            let mut hy = grid_bounds.y;
            for r in 0..=st.num_rows {
                let b = st.h_borders[r];
                paint_collapsed_line(
                    renderer,
                    Rectangle {
                        x: grid_bounds.x,
                        y: hy,
                        width: grid_bounds.width,
                        height: b.width,
                    },
                    true,
                    b,
                );
                hy += b.width;
                if r < st.num_rows {
                    hy += st.row_heights[r];
                }
            }

            // Vertical grid lines (`0..=num_cols`)
            let mut vx = grid_bounds.x;
            for c in 0..=st.num_cols {
                let b = st.v_borders[c];
                paint_collapsed_line(
                    renderer,
                    Rectangle {
                        x: vx,
                        y: grid_bounds.y,
                        width: b.width,
                        height: grid_bounds.height,
                    },
                    false,
                    b,
                );
                vx += b.width;
                if c < st.num_cols {
                    vx += st.col_widths[c];
                }
            }
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let mut layouts = layout.children();
        let mut idx = 0;
        if let Some(cap) = &self.caption {
            if let Some(cl) = layouts.next() {
                let i = cap.content.as_widget().mouse_interaction(
                    &tree.children[idx],
                    cl,
                    cursor,
                    viewport,
                    renderer,
                );
                if i != mouse::Interaction::None {
                    return i;
                }
            }
            idx += 1;
        }
        for row in &self.rows {
            for cell in &row.cells {
                if let Some(cl) = layouts.next() {
                    let i = cell.content.as_widget().mouse_interaction(
                        &tree.children[idx],
                        cl,
                        cursor,
                        viewport,
                        renderer,
                    );
                    if i != mouse::Interaction::None {
                        return i;
                    }
                }
                idx += 1;
            }
        }
        mouse::Interaction::None
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let mut layouts = layout.children();
        let mut child_trees = tree.children.iter_mut();
        let mut overlays: Vec<overlay::Element<'b, Message, Theme, Renderer>> = Vec::new();
        if let Some(cap) = &mut self.caption {
            if let (Some(ct), Some(cl)) = (child_trees.next(), layouts.next()) {
                if let Some(ov) = cap.content.as_widget_mut().overlay(ct, cl, renderer, translation)
                {
                    overlays.push(ov);
                }
            }
        }
        for row in &mut self.rows {
            for cell in &mut row.cells {
                if let (Some(ct), Some(cl)) = (child_trees.next(), layouts.next()) {
                    if let Some(ov) =
                        cell.content
                            .as_widget_mut()
                            .overlay(ct, cl, renderer, translation)
                    {
                        overlays.push(ov);
                    }
                }
            }
        }
        if overlays.is_empty() {
            None
        } else {
            Some(overlay::Group::with_children(overlays).overlay())
        }
    }
}

impl<'a, Message, Theme, Renderer> From<IssTable<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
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
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    let style = classes.into_iss();
    if style.is_hidden() || style.is_sr_only() {
        return crate::layout_m5::IssHidden::new().into();
    }
    let table: Element<'a, Message, Theme, Renderer> = IssTable::new(rows, &style).into();
    let has_outer_box = style.has_margin()
        || style.margin_auto_mask() != 0
        || style.opacity().is_some_and(|o| o < 0.999)
        || style.cold_transforms().is_some_and(|tr| tr.needs_container_transforms());
    if has_outer_box {
        // Wrap table with outer margin/transform/opacity container while keeping table inner props cleanly on `IssTable`.
        let mut outer = iss_core::IssStyle::EMPTY;
        outer.hot.margin = style.hot().margin;
        outer.hot.flags.set_margin_auto_mask(style.margin_auto_mask());
        outer.hot.opacity = style.hot().opacity;
        if let Some(tr) = style.cold_transforms() {
            if tr.needs_container_transforms() {
                *outer.cold.make_mut_transforms() = *tr;
            }
        }
        outer.recompute_features();
        crate::box_tw(table, outer)
    } else {
        let _ = Padding::ZERO;
        table
    }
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
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    let style = classes.into_iss();
    if style.is_hidden() || style.is_sr_only() {
        return crate::layout_m5::IssHidden::new().into();
    }
    IssTable::new(rows, &style).with_caption(caption).into()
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
