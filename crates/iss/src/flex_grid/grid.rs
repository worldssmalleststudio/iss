//! 2D CSS Grid layout widget ([`IssGrid`]) with auto-placement, spanning, and dense flow.

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::{mouse, Element, Event, Length, Point, Rectangle, Size, Vector};

use iss_core::{
    AlignContent, AlignItems, GridAutoFlow, GridLine, GridTemplate, GridTrack, GridTrackBound,
    JustifyContent, JustifyItems,
};

use crate::decorators::{has_active_rounded_clip, ChildClampRadiusGuard};
use super::flex::FlexPaintOrderState;
use super::{
    align_content_to_distribution, compute_distribution, effective_align_items,
    effective_justify_items, justify_to_distribution, read_child_meta, FlexGridItemMeta,
};

/// 2D CSS Grid layout widget supporting template track definitions (`grid-cols-*`,
/// `grid-rows-*`, custom tracks, `minmax`), explicit & spanning item placement (`col-*`, `row-*`),
/// occupancy-matrix auto-placement with `grid-flow-row/col/dense`, `auto-cols-*`/`auto-rows-*`,
/// stable `order-*`, `gap-x/y`, and full 2D `justify-*`/`content-*`/`items-*`/`self-*`/`place-*`.
pub struct IssGrid<'a, Message, Theme, Renderer> {
    children: Vec<Element<'a, Message, Theme, Renderer>>,
    template_cols: Option<GridTemplate>,
    template_rows: Option<GridTemplate>,
    auto_flow: GridAutoFlow,
    auto_cols: GridTrack,
    auto_rows: GridTrack,
    gap_x: f32,
    gap_y: f32,
    justify_content: JustifyContent,
    align_content: AlignContent,
    justify_items: JustifyItems,
    align_items: AlignItems,
    width: Length,
    height: Length,
    #[cfg(feature = "wgpu")]
    surface_visual_hash: u64,
}

impl<'a, Message, Theme, Renderer> IssGrid<'a, Message, Theme, Renderer> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        children: Vec<Element<'a, Message, Theme, Renderer>>,
        template_cols: Option<GridTemplate>,
        template_rows: Option<GridTemplate>,
        auto_flow: GridAutoFlow,
        auto_cols: GridTrack,
        auto_rows: GridTrack,
        gap_x: f32,
        gap_y: f32,
        justify_content: JustifyContent,
        align_content: AlignContent,
        justify_items: JustifyItems,
        align_items: AlignItems,
        width: Length,
        height: Length,
    ) -> Self {
        Self {
            children,
            template_cols,
            template_rows,
            auto_flow,
            auto_cols,
            auto_rows,
            gap_x: gap_x.max(0.0),
            gap_y: gap_y.max(0.0),
            justify_content,
            align_content,
            justify_items,
            align_items,
            width,
            height,
            #[cfg(feature = "wgpu")]
            surface_visual_hash: 0,
        }
    }

    /// Records a compact 64-bit visual hash of a wrapping styled native `Container` surface
    /// (`grid_tw`) so GPU subtree caching differentiates styled grid delegates.
    #[inline]
    pub(crate) fn with_surface_visual_hash(self, hash: u64) -> Self {
        #[cfg(feature = "wgpu")]
        {
            let mut this = self;
            this.surface_visual_hash = hash;
            this
        }
        #[cfg(not(feature = "wgpu"))]
        {
            let _ = hash;
            self
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum AxisPlacement {
    Definite { start: usize, span: usize },
    Auto { span: usize },
}

const MAX_GRID_LINE: usize = 512;
const MAX_GRID_SPAN: usize = 512;

fn resolve_grid_line_index(line: i16, explicit_tracks: usize) -> usize {
    let idx = if line >= 1 {
        (line - 1) as usize
    } else if line <= -1 {
        let base = explicit_tracks.max(1) as isize + 1 + (line as isize);
        base.max(0) as usize
    } else {
        0
    };
    idx.min(MAX_GRID_LINE)
}

fn parse_axis_placement(
    start: Option<GridLine>,
    end: Option<GridLine>,
    explicit_tracks: usize,
) -> AxisPlacement {
    match (start, end) {
        (Some(GridLine::Line(s)), Some(GridLine::Line(e))) => {
            let s0 = resolve_grid_line_index(s, explicit_tracks);
            let e0 = resolve_grid_line_index(e, explicit_tracks);
            let st = s0.min(e0).min(MAX_GRID_LINE);
            let sp = s0.abs_diff(e0).clamp(1, MAX_GRID_SPAN);
            AxisPlacement::Definite {
                start: st,
                span: sp,
            }
        }
        (Some(GridLine::Line(s)), Some(GridLine::Span(sp))) => AxisPlacement::Definite {
            start: resolve_grid_line_index(s, explicit_tracks),
            span: usize::from(sp).clamp(1, MAX_GRID_SPAN),
        },
        (Some(GridLine::Line(s)), Some(GridLine::Auto) | None) => AxisPlacement::Definite {
            start: resolve_grid_line_index(s, explicit_tracks),
            span: 1,
        },
        (Some(GridLine::Span(sp)), Some(GridLine::Line(e))) => {
            let e0 = resolve_grid_line_index(e, explicit_tracks);
            let span = usize::from(sp).clamp(1, MAX_GRID_SPAN);
            AxisPlacement::Definite {
                start: e0.saturating_sub(span),
                span,
            }
        }
        (Some(GridLine::Auto) | None, Some(GridLine::Line(e))) => {
            let e0 = resolve_grid_line_index(e, explicit_tracks);
            AxisPlacement::Definite {
                start: e0.saturating_sub(1),
                span: 1,
            }
        }
        (Some(GridLine::Span(sp)), _) => AxisPlacement::Auto {
            span: usize::from(sp).clamp(1, MAX_GRID_SPAN),
        },
        (_, Some(GridLine::Span(sp))) => AxisPlacement::Auto {
            span: usize::from(sp).clamp(1, MAX_GRID_SPAN),
        },
        _ => AxisPlacement::Auto { span: 1 },
    }
}

struct OccupancyGrid {
    cells: Vec<Vec<bool>>,
    rows: usize,
    cols: usize,
}

impl OccupancyGrid {
    fn new(rows: usize, cols: usize) -> Self {
        let r = rows.max(1);
        let c = cols.max(1);
        Self {
            cells: vec![vec![false; c]; r],
            rows: r,
            cols: c,
        }
    }

    fn ensure_size(&mut self, rows: usize, cols: usize) {
        if cols > self.cols {
            for row in &mut self.cells {
                row.resize(cols, false);
            }
            self.cols = cols;
        }
        if rows > self.rows {
            self.cells.resize_with(rows, || vec![false; self.cols]);
            self.rows = rows;
        }
    }

    fn is_free(&self, r0: usize, c0: usize, rspan: usize, cspan: usize) -> bool {
        for r in r0..(r0 + rspan) {
            if r >= self.rows {
                continue;
            }
            for c in c0..(c0 + cspan) {
                if c < self.cols && self.cells[r][c] {
                    return false;
                }
            }
        }
        true
    }

    fn occupy(&mut self, r0: usize, c0: usize, rspan: usize, cspan: usize) {
        self.ensure_size(r0 + rspan, c0 + cspan);
        for r in r0..(r0 + rspan) {
            for c in c0..(c0 + cspan) {
                self.cells[r][c] = true;
            }
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct PlacedCell {
    row: usize,
    col: usize,
    rspan: usize,
    cspan: usize,
}

fn resolve_grid_tracks(
    track_defs: &[GridTrack],
    intrinsic_single: &[f32],
    avail_axis: f32,
    definite_axis: bool,
    gap: f32,
    stretch_auto: bool,
) -> Vec<f32> {
    let count = track_defs.len();
    if count == 0 {
        return Vec::new();
    }
    let total_gaps = gap * ((count - 1) as f32);
    let free_budget = if avail_axis.is_finite() {
        (avail_axis - total_gaps).max(0.0)
    } else {
        f32::INFINITY
    };

    let mut sizes = vec![0.0_f32; count];
    let mut min_sizes = vec![0.0_f32; count];
    let mut fr_weights = vec![0.0_f32; count];
    let mut is_auto = vec![false; count];

    let resolve_bound = |b: GridTrackBound, intrinsic: f32| -> f32 {
        match b {
            GridTrackBound::Px(px) => px.max(0.0),
            GridTrackBound::Percent(p) if avail_axis.is_finite() => {
                (avail_axis * (p / 100.0)).max(0.0)
            }
            GridTrackBound::Auto
            | GridTrackBound::MinContent
            | GridTrackBound::MaxContent
            | GridTrackBound::Percent(_) => intrinsic.max(0.0),
            GridTrackBound::Fr(_) => 0.0,
        }
    };

    for i in 0..count {
        let intr = intrinsic_single[i];
        match track_defs[i] {
            GridTrack::Px(px) => {
                sizes[i] = px.max(0.0);
                min_sizes[i] = sizes[i];
            }
            GridTrack::Percent(p) => {
                sizes[i] = if avail_axis.is_finite() {
                    (avail_axis * (p / 100.0)).max(0.0)
                } else {
                    intr
                };
                min_sizes[i] = sizes[i];
            }
            GridTrack::MinContent | GridTrack::MaxContent => {
                sizes[i] = intr;
                min_sizes[i] = intr;
            }
            GridTrack::Auto => {
                sizes[i] = intr;
                min_sizes[i] = intr;
                is_auto[i] = true;
            }
            GridTrack::Fr(f) => {
                min_sizes[i] = intr;
                sizes[i] = intr;
                fr_weights[i] = f.max(0.0);
            }
            GridTrack::MinMax(min_b, max_b) => {
                let mn = resolve_bound(min_b, intr);
                min_sizes[i] = mn;
                match max_b {
                    GridTrackBound::Fr(f) => {
                        sizes[i] = mn;
                        fr_weights[i] = f.max(0.0);
                    }
                    other => {
                        let mx = resolve_bound(other, intr).max(mn);
                        sizes[i] = mx;
                    }
                }
            }
        }
    }

    let total_fr: f32 = fr_weights.iter().sum();
    if total_fr > 0.0 {
        if definite_axis && free_budget.is_finite() {
            // Iterative CSS Grid flexible track distribution honoring `minmax(min, Nfr)` floors.
            let mut frozen: Vec<bool> = fr_weights.iter().map(|&f| f <= 0.0).collect();
            for _ in 0..count {
                let frozen_sum: f32 = (0..count)
                    .filter(|&i| frozen[i])
                    .map(|i| sizes[i])
                    .sum();
                let rem_fr: f32 = (0..count)
                    .filter(|&i| !frozen[i])
                    .map(|i| fr_weights[i])
                    .sum();
                if rem_fr <= 0.0 {
                    break;
                }
                let rem_space = (free_budget - frozen_sum).max(0.0);
                let fr_unit = rem_space / rem_fr.max(1.0);
                let mut any_clamped = false;
                for i in 0..count {
                    if !frozen[i] {
                        let candidate = fr_unit * fr_weights[i];
                        if candidate < min_sizes[i] - 1e-4 {
                            sizes[i] = min_sizes[i];
                            frozen[i] = true;
                            any_clamped = true;
                        }
                    }
                }
                if !any_clamped {
                    for i in 0..count {
                        if !frozen[i] {
                            sizes[i] = (fr_unit * fr_weights[i]).max(min_sizes[i]);
                            frozen[i] = true;
                        }
                    }
                    break;
                }
            }
        } else {
            // Indefinite container size: CSS Grid flex fraction = max(intrinsic / fr).
            let fr_unit = (0..count)
                .filter(|&i| fr_weights[i] > 0.0)
                .map(|i| intrinsic_single[i].max(min_sizes[i]) / fr_weights[i])
                .fold(0.0_f32, f32::max);
            for i in 0..count {
                if fr_weights[i] > 0.0 {
                    sizes[i] = (fr_unit * fr_weights[i]).max(min_sizes[i]);
                }
            }
        }
    } else if definite_axis && free_budget.is_finite() && stretch_auto {
        let auto_count = is_auto.iter().filter(|&&a| a).count();
        if auto_count > 0 {
            let used: f32 = sizes.iter().sum();
            let rem = (free_budget - used).max(0.0);
            if rem > 0.0 {
                let add = rem / (auto_count as f32);
                for i in 0..count {
                    if is_auto[i] {
                        sizes[i] += add;
                    }
                }
            }
        }
    }

    sizes
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssGrid<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<FlexPaintOrderState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(FlexPaintOrderState {
            #[cfg(feature = "wgpu")]
            surface_visual_hash: self.surface_visual_hash,
            ..FlexPaintOrderState::default()
        })
    }

    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.children);
        let flags = crate::iss_box::SubtreeFlags::aggregate_children(&tree.children);
        let st = tree.state.downcast_mut::<FlexPaintOrderState>();
        st.subtree_flags = flags;
        #[cfg(feature = "wgpu")]
        {
            st.surface_visual_hash = self.surface_visual_hash;
        }
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let dyn_ov = crate::container_query::take_pending_layout_override();
        let eff_template_cols = dyn_ov
            .and_then(|o| o.grid_template_columns)
            .or(self.template_cols);
        let eff_template_rows = dyn_ov
            .and_then(|o| o.grid_template_rows)
            .or(self.template_rows);
        let eff_auto_flow = dyn_ov.and_then(|o| o.grid_auto_flow).unwrap_or(self.auto_flow);
        let eff_auto_cols = dyn_ov
            .and_then(|o| o.grid_auto_columns)
            .unwrap_or(self.auto_cols);
        let eff_auto_rows = dyn_ov
            .and_then(|o| o.grid_auto_rows)
            .unwrap_or(self.auto_rows);
        let eff_gap_x = dyn_ov.and_then(|o| o.gap_x).unwrap_or(self.gap_x).max(0.0);
        let eff_gap_y = dyn_ov.and_then(|o| o.gap_y).unwrap_or(self.gap_y).max(0.0);
        let eff_justify_content = dyn_ov
            .and_then(|o| o.justify_content)
            .unwrap_or(self.justify_content);
        let eff_align_content = dyn_ov
            .and_then(|o| o.align_content)
            .unwrap_or(self.align_content);
        let eff_justify_items = dyn_ov
            .and_then(|o| o.justify_items)
            .unwrap_or(self.justify_items);
        let eff_align_items = dyn_ov
            .and_then(|o| o.align_items)
            .unwrap_or(self.align_items);

        let n = self.children.len();
        let direct_ops = crate::selector_ctx::take_pending_direct_ops();
        let peer_snaps = crate::selector_ctx::collect_preceding_peers_flat(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(crate::selector_ctx::is_selector_tree);

        let max_w = limits.max().width;
        let min_w = limits.min().width;
        let max_h = limits.max().height;
        let min_h = limits.min().height;

        let tight_w = max_w.is_finite() && (max_w - min_w).abs() < 1e-3 && max_w > 0.0;
        let tight_h = max_h.is_finite() && (max_h - min_h).abs() < 1e-3 && max_h > 0.0;
        let definite_w = max_w.is_finite() && (!matches!(self.width, Length::Shrink) || tight_w);
        let definite_h = max_h.is_finite() && (!matches!(self.height, Length::Shrink) || tight_h);

        if n == 0 {
            let st = tree.state.downcast_mut::<FlexPaintOrderState>();
            st.ordered_indices.clear();
            st.sr_only_indices.clear();
            st.is_identity_order = true;
            st.subtree_flags =
                crate::iss_box::SubtreeFlags(crate::iss_box::SubtreeFlags::POPULATED);
            let resolved = limits.resolve(self.width, self.height, Size::ZERO);
            return layout::Node::new(resolved);
        }

        // 1. Read child metadata and compute stable visual order (`order-*`),
        // skipping any children that resolve to `hidden` under live container/selector queries
        // and treating `sr-only` children (`position: absolute; 1x1`) as out-of-flow.
        let mut hidden_mask = vec![false; n];
        if need_sel {
            let probe_limits = layout::Limits::new(Size::ZERO, limits.max());
            for (i, slot) in hidden_mask.iter_mut().enumerate() {
                if crate::selector_ctx::is_selector_tree_may_hide(&tree.children[i]) {
                    let peers = peer_snaps.as_ref().map_or(&[][..], |v| v.for_child(i));
                    let _sel_guard = crate::selector_ctx::ChildSelectorGuard::enter(
                        iss_core::ChildPosition::new(i, n),
                        &direct_ops,
                        peers,
                    );
                    let _ = self.children[i].as_widget_mut().layout(
                        &mut tree.children[i],
                        renderer,
                        &probe_limits,
                    );
                    if crate::selector_ctx::is_selector_tree_hidden(&tree.children[i]) {
                        *slot = true;
                    }
                }
            }
        }
        let sr_only_mask: Vec<bool> = (0..n)
            .map(|i| !hidden_mask[i] && crate::iss_box::is_sr_only_tree(&tree.children[i]))
            .collect();
        let metas: Vec<FlexGridItemMeta> = self
            .children
            .iter()
            .enumerate()
            .map(|(i, c)| read_child_meta(c, &tree.children[i]))
            .collect();

        let mut ordered: Vec<usize> = (0..n)
            .filter(|&i| !hidden_mask[i] && !sr_only_mask[i])
            .collect();
        ordered.sort_by_key(|&i| metas[i].order);
        let is_identity_order =
            ordered.len() == n && ordered.iter().enumerate().all(|(i, &idx)| i == idx);
        {
            let st = tree.state.downcast_mut::<FlexPaintOrderState>();
            st.is_identity_order = is_identity_order;
            st.sr_only_indices.clear();
            for (i, &is_sr) in sr_only_mask.iter().enumerate() {
                if is_sr {
                    st.sr_only_indices.push(i);
                }
            }
            if is_identity_order {
                st.ordered_indices.clear();
            } else {
                st.ordered_indices = ordered.clone();
            }
        }

        if ordered.is_empty() {
            let sr_limits = layout::Limits::new(Size::ZERO, Size::new(1.0, 1.0));
            let final_nodes = (0..n)
                .map(|i| {
                    if sr_only_mask[i] {
                        self.children[i].as_widget_mut().layout(
                            &mut tree.children[i],
                            renderer,
                            &sr_limits,
                        )
                    } else {
                        layout::Node::new(Size::ZERO)
                    }
                })
                .collect();
            let flags = crate::iss_box::SubtreeFlags::aggregate_children(&tree.children);
            tree.state
                .downcast_mut::<FlexPaintOrderState>()
                .subtree_flags = flags;
            let resolved = limits.resolve(self.width, self.height, Size::ZERO);
            return layout::Node::with_children(resolved, final_nodes);
        }

        // 2. Explicit grid counts & W3C CSS Grid auto-placement algorithm with occupancy matrix.
        let explicit_cols = eff_template_cols.map_or(0, GridTemplate::track_count);
        let explicit_rows = eff_template_rows.map_or(0, GridTemplate::track_count);

        let col_specs: Vec<AxisPlacement> = (0..n)
            .map(|i| {
                parse_axis_placement(
                    metas[i].grid_col_start,
                    metas[i].grid_col_end,
                    explicit_cols,
                )
            })
            .collect();
        let row_specs: Vec<AxisPlacement> = (0..n)
            .map(|i| {
                parse_axis_placement(
                    metas[i].grid_row_start,
                    metas[i].grid_row_end,
                    explicit_rows,
                )
            })
            .collect();

        let is_col_flow = matches!(eff_auto_flow, GridAutoFlow::Col | GridAutoFlow::ColDense);
        let is_dense = matches!(
            eff_auto_flow,
            GridAutoFlow::Dense | GridAutoFlow::RowDense | GridAutoFlow::ColDense
        );

        let mut occ = OccupancyGrid::new(explicit_rows.max(1), explicit_cols.max(1));
        let mut cells = vec![PlacedCell::default(); n];
        let mut is_placed = vec![false; n];

        // Step 8.5.1: Place items with BOTH definite row and definite col.
        for &i in &ordered {
            if let (
                AxisPlacement::Definite {
                    start: r0,
                    span: rspan,
                },
                AxisPlacement::Definite {
                    start: c0,
                    span: cspan,
                },
            ) = (row_specs[i], col_specs[i])
            {
                occ.occupy(r0, c0, rspan, cspan);
                cells[i] = PlacedCell {
                    row: r0,
                    col: c0,
                    rspan,
                    cspan,
                };
                is_placed[i] = true;
            }
        }

        // Step 8.5.2: Place items locked to primary axis (row in row-flow, col in col-flow).
        if !is_col_flow {
            let mut row_cursors: Vec<usize> = Vec::new();
            for &i in &ordered {
                if is_placed[i] {
                    continue;
                }
                if let (
                    AxisPlacement::Definite {
                        start: r0,
                        span: rspan,
                    },
                    AxisPlacement::Auto { span: cspan },
                ) = (row_specs[i], col_specs[i])
                {
                    if row_cursors.len() <= r0 {
                        row_cursors.resize(r0 + 1, 0);
                    }
                    let mut c = if is_dense { 0 } else { row_cursors[r0] };
                    while !occ.is_free(r0, c, rspan, cspan) {
                        c += 1;
                    }
                    occ.occupy(r0, c, rspan, cspan);
                    cells[i] = PlacedCell {
                        row: r0,
                        col: c,
                        rspan,
                        cspan,
                    };
                    is_placed[i] = true;
                    if !is_dense {
                        row_cursors[r0] = c + cspan;
                    }
                }
            }
        } else {
            let mut col_cursors: Vec<usize> = Vec::new();
            for &i in &ordered {
                if is_placed[i] {
                    continue;
                }
                if let (
                    AxisPlacement::Auto { span: rspan },
                    AxisPlacement::Definite {
                        start: c0,
                        span: cspan,
                    },
                ) = (row_specs[i], col_specs[i])
                {
                    if col_cursors.len() <= c0 {
                        col_cursors.resize(c0 + 1, 0);
                    }
                    let mut r = if is_dense { 0 } else { col_cursors[c0] };
                    while !occ.is_free(r, c0, rspan, cspan) {
                        r += 1;
                    }
                    occ.occupy(r, c0, rspan, cspan);
                    cells[i] = PlacedCell {
                        row: r,
                        col: c0,
                        rspan,
                        cspan,
                    };
                    is_placed[i] = true;
                    if !is_dense {
                        col_cursors[c0] = r + rspan;
                    }
                }
            }
        }

        // Step 8.5.3: Determine minor-axis track budget before auto-placement.
        if !is_col_flow {
            let max_cspan = ordered
                .iter()
                .map(|&i| match col_specs[i] {
                    AxisPlacement::Definite { start, span } => start + span,
                    AxisPlacement::Auto { span } => span,
                })
                .max()
                .unwrap_or(1);
            let grid_cols_limit = occ.cols.max(explicit_cols).max(max_cspan).max(1);
            occ.ensure_size(occ.rows, grid_cols_limit);

            // Step 8.5.4 (row-flow)
            let mut cur_r: usize = 0;
            let mut cur_c: usize = 0;
            for &i in &ordered {
                if is_placed[i] {
                    continue;
                }
                match (row_specs[i], col_specs[i]) {
                    (
                        AxisPlacement::Auto { span: rspan },
                        AxisPlacement::Definite {
                            start: c0,
                            span: cspan,
                        },
                    ) => {
                        let mut r = if is_dense {
                            0
                        } else if c0 < cur_c {
                            cur_r + 1
                        } else {
                            cur_r
                        };
                        while !occ.is_free(r, c0, rspan, cspan) {
                            r += 1;
                        }
                        occ.occupy(r, c0, rspan, cspan);
                        cells[i] = PlacedCell {
                            row: r,
                            col: c0,
                            rspan,
                            cspan,
                        };
                        is_placed[i] = true;
                        if !is_dense {
                            cur_r = r;
                            cur_c = c0 + cspan;
                            if cur_c >= grid_cols_limit {
                                cur_r += 1;
                                cur_c = 0;
                            }
                        }
                    }
                    (AxisPlacement::Auto { span: rspan }, AxisPlacement::Auto { span: cspan }) => {
                        let (mut r, mut c) = if is_dense { (0, 0) } else { (cur_r, cur_c) };
                        loop {
                            if c + cspan > grid_cols_limit {
                                r += 1;
                                c = 0;
                            }
                            if occ.is_free(r, c, rspan, cspan) {
                                occ.occupy(r, c, rspan, cspan);
                                cells[i] = PlacedCell {
                                    row: r,
                                    col: c,
                                    rspan,
                                    cspan,
                                };
                                is_placed[i] = true;
                                if !is_dense {
                                    cur_r = r;
                                    cur_c = c + cspan;
                                    if cur_c >= grid_cols_limit {
                                        cur_r += 1;
                                        cur_c = 0;
                                    }
                                }
                                break;
                            }
                            c += 1;
                        }
                    }
                    _ => {}
                }
            }
        } else {
            let max_rspan = ordered
                .iter()
                .map(|&i| match row_specs[i] {
                    AxisPlacement::Definite { start, span } => start + span,
                    AxisPlacement::Auto { span } => span,
                })
                .max()
                .unwrap_or(1);
            let grid_rows_limit = occ.rows.max(explicit_rows).max(max_rspan).max(1);
            occ.ensure_size(grid_rows_limit, occ.cols);

            // Step 8.5.4 (column-flow)
            let mut cur_r: usize = 0;
            let mut cur_c: usize = 0;
            for &i in &ordered {
                if is_placed[i] {
                    continue;
                }
                match (row_specs[i], col_specs[i]) {
                    (
                        AxisPlacement::Definite {
                            start: r0,
                            span: rspan,
                        },
                        AxisPlacement::Auto { span: cspan },
                    ) => {
                        let mut c = if is_dense {
                            0
                        } else if r0 < cur_r {
                            cur_c + 1
                        } else {
                            cur_c
                        };
                        while !occ.is_free(r0, c, rspan, cspan) {
                            c += 1;
                        }
                        occ.occupy(r0, c, rspan, cspan);
                        cells[i] = PlacedCell {
                            row: r0,
                            col: c,
                            rspan,
                            cspan,
                        };
                        is_placed[i] = true;
                        if !is_dense {
                            cur_c = c;
                            cur_r = r0 + rspan;
                            if cur_r >= grid_rows_limit {
                                cur_c += 1;
                                cur_r = 0;
                            }
                        }
                    }
                    (AxisPlacement::Auto { span: rspan }, AxisPlacement::Auto { span: cspan }) => {
                        let (mut r, mut c) = if is_dense { (0, 0) } else { (cur_r, cur_c) };
                        loop {
                            if r + rspan > grid_rows_limit {
                                c += 1;
                                r = 0;
                            }
                            if occ.is_free(r, c, rspan, cspan) {
                                occ.occupy(r, c, rspan, cspan);
                                cells[i] = PlacedCell {
                                    row: r,
                                    col: c,
                                    rspan,
                                    cspan,
                                };
                                is_placed[i] = true;
                                if !is_dense {
                                    cur_c = c;
                                    cur_r = r + rspan;
                                    if cur_r >= grid_rows_limit {
                                        cur_c += 1;
                                        cur_r = 0;
                                    }
                                }
                                break;
                            }
                            r += 1;
                        }
                    }
                    _ => {}
                }
            }
        }

        let total_cols = occ.cols.max(explicit_cols).max(1);
        let total_rows = occ.rows.max(explicit_rows).max(1);

        // 3. Build track definitions for every column and row.
        let col_defs: Vec<GridTrack> = (0..total_cols)
            .map(|c| {
                eff_template_cols
                    .and_then(|tpl| tpl.track_at(c))
                    .unwrap_or(eff_auto_cols)
            })
            .collect();
        let row_defs: Vec<GridTrack> = (0..total_rows)
            .map(|r| {
                eff_template_rows
                    .and_then(|tpl| tpl.track_at(r))
                    .unwrap_or(eff_auto_rows)
            })
            .collect();

        // 4. Resolve column track widths.
        let is_rtl = crate::selector_ctx::is_current_direction_rtl()
            || dyn_ov.is_some_and(|o| o.resolved_rtl);
        let needs_col_intrinsic = col_defs.iter().any(|t| {
            matches!(
                t,
                GridTrack::Auto
                    | GridTrack::MinContent
                    | GridTrack::MaxContent
                    | GridTrack::Fr(_)
                    | GridTrack::MinMax(
                        GridTrackBound::Auto
                            | GridTrackBound::MinContent
                            | GridTrackBound::MaxContent,
                        _
                    )
                    | GridTrack::MinMax(
                        _,
                        GridTrackBound::Auto
                            | GridTrackBound::MinContent
                            | GridTrackBound::MaxContent
                    )
            )
        });
        let mut col_intrinsics = vec![0.0_f32; total_cols];
        if needs_col_intrinsic {
            let probe_limits = layout::Limits::new(Size::ZERO, Size::new(f32::INFINITY, f32::INFINITY));
            for &i in &ordered {
                let cell = cells[i];
                let _sel_guard = need_sel.then(|| {
                    let peers = peer_snaps.as_ref().map_or(&[][..], |v| v.for_child(i));
                    crate::selector_ctx::ChildSelectorGuard::enter(
                        iss_core::ChildPosition::new(i, n),
                        &direct_ops,
                        peers,
                    )
                });
                let node = self.children[i].as_widget_mut().layout(
                    &mut tree.children[i],
                    renderer,
                    &probe_limits,
                );
                let w = node.size().width;
                if !w.is_finite() {
                    continue;
                }
                if cell.cspan == 1 {
                    col_intrinsics[cell.col] = col_intrinsics[cell.col].max(w);
                } else {
                    let per = (w - eff_gap_x * ((cell.cspan - 1) as f32)).max(0.0)
                        / (cell.cspan as f32);
                    for c in cell.col..(cell.col + cell.cspan) {
                        if matches!(
                            col_defs[c],
                            GridTrack::Auto | GridTrack::MinContent | GridTrack::MaxContent
                        ) {
                            col_intrinsics[c] = col_intrinsics[c].max(per);
                        }
                    }
                }
            }
        }

        let stretch_auto_cols =
            matches!(eff_justify_content, JustifyContent::Normal | JustifyContent::Stretch);
        let col_widths = resolve_grid_tracks(
            &col_defs,
            &col_intrinsics,
            max_w,
            definite_w,
            eff_gap_x,
            stretch_auto_cols,
        );

        let total_cols_w: f32 =
            col_widths.iter().sum::<f32>() + eff_gap_x * (total_cols.saturating_sub(1) as f32);
        let container_w = if definite_w {
            max_w
        } else {
            total_cols_w.clamp(min_w, max_w)
        };

        let free_w = (container_w - total_cols_w).max(0.0);
        let (lead_x, extra_gap_x) =
            compute_distribution(free_w, total_cols, justify_to_distribution(eff_justify_content));
        let mut col_x = vec![0.0_f32; total_cols];
        if is_rtl {
            let mut cur_right = container_w - lead_x;
            for c in 0..total_cols {
                cur_right -= col_widths[c];
                col_x[c] = cur_right;
                cur_right -= eff_gap_x + extra_gap_x;
            }
        } else {
            let mut cur = lead_x;
            for c in 0..total_cols {
                col_x[c] = cur;
                cur += col_widths[c] + eff_gap_x + extra_gap_x;
            }
        }

        // 5. Measure each item's natural height at its resolved cell width for row track sizing,
        // caching nodes so items that already match their final row height skip Pass 3 re-layout.
        let mut row_intrinsics = vec![0.0_f32; total_rows];
        let mut multi_row_reqs: Vec<(usize, usize, f32)> = Vec::new();
        let mut row_nodes: Vec<Option<layout::Node>> = (0..n).map(|_| None).collect();

        for &i in &ordered {
            let cell = cells[i];
            let (raw_x0, raw_x1) = if is_rtl {
                (
                    col_x[cell.col + cell.cspan - 1],
                    col_x[cell.col] + col_widths[cell.col],
                )
            } else {
                (
                    col_x[cell.col],
                    col_x[cell.col + cell.cspan - 1] + col_widths[cell.col + cell.cspan - 1],
                )
            };
            let area_w = (raw_x1.round() - raw_x0.round()).max(0.0);
            let jx = effective_justify_items(eff_justify_items, metas[i].justify_self);
            let stretch_x = matches!(jx, JustifyItems::Stretch | JustifyItems::Normal)
                && !metas[i].has_explicit_width
                && !matches!(self.children[i].as_widget().size().width, Length::Fixed(_));
            let probe_limits = layout::Limits::new(
                Size::new(if stretch_x { area_w } else { 0.0 }, 0.0),
                Size::new(area_w, f32::INFINITY),
            );
            let _sel_guard = need_sel.then(|| {
                let peers = peer_snaps.as_ref().map_or(&[][..], |v| v.for_child(i));
                crate::selector_ctx::ChildSelectorGuard::enter(
                    iss_core::ChildPosition::new(i, n),
                    &direct_ops,
                    peers,
                )
            });
            let node = self.children[i].as_widget_mut().layout(
                &mut tree.children[i],
                renderer,
                &probe_limits,
            );
            let h = node.size().height;
            row_nodes[i] = Some(node);
            if !h.is_finite() {
                continue;
            }
            if cell.rspan == 1 {
                row_intrinsics[cell.row] = row_intrinsics[cell.row].max(h);
            } else {
                multi_row_reqs.push((cell.row, cell.rspan, h));
            }
        }

        // Distribute spanning items' extra height across spanned intrinsic rows.
        for (r0, rspan, req_h) in multi_row_reqs {
            let gaps = eff_gap_y * ((rspan - 1) as f32);
            let cur_sum: f32 = (r0..(r0 + rspan)).map(|r| row_intrinsics[r]).sum::<f32>() + gaps;
            if req_h > cur_sum {
                let excess = req_h - cur_sum;
                let auto_rows_in_span: Vec<usize> = (r0..(r0 + rspan))
                    .filter(|&r| {
                        matches!(
                            row_defs[r],
                            GridTrack::Auto | GridTrack::MinContent | GridTrack::MaxContent
                        )
                    })
                    .collect();
                if !auto_rows_in_span.is_empty() {
                    let add = excess / (auto_rows_in_span.len() as f32);
                    for r in auto_rows_in_span {
                        row_intrinsics[r] += add;
                    }
                }
            }
        }

        let stretch_auto_rows =
            matches!(eff_align_content, AlignContent::Normal | AlignContent::Stretch);
        let row_heights = resolve_grid_tracks(
            &row_defs,
            &row_intrinsics,
            max_h,
            definite_h,
            eff_gap_y,
            stretch_auto_rows,
        );

        let total_rows_h: f32 =
            row_heights.iter().sum::<f32>() + eff_gap_y * (total_rows.saturating_sub(1) as f32);
        let container_h = if definite_h {
            max_h
        } else {
            total_rows_h.clamp(min_h, max_h)
        };

        let free_h = (container_h - total_rows_h).max(0.0);
        let (lead_y, extra_gap_y) = compute_distribution(
            free_h,
            total_rows,
            align_content_to_distribution(eff_align_content),
        );
        let mut row_y = vec![0.0_f32; total_rows];
        {
            let mut cur = lead_y;
            for r in 0..total_rows {
                row_y[r] = cur;
                cur += row_heights[r] + eff_gap_y + extra_gap_y;
            }
        }

        // 6. Final layout and 2D alignment (`justify-items`/`justify-self` & `align-items`/`align-self`).
        let mut placed: Vec<Option<layout::Node>> = (0..n).map(|_| None).collect();

        for &i in &ordered {
            let cell = cells[i];
            let m = metas[i];
            let (raw_x0, raw_x1) = if is_rtl {
                (
                    col_x[cell.col + cell.cspan - 1],
                    col_x[cell.col] + col_widths[cell.col],
                )
            } else {
                (
                    col_x[cell.col],
                    col_x[cell.col + cell.cspan - 1] + col_widths[cell.col + cell.cspan - 1],
                )
            };
            let area_x = raw_x0.round();
            let area_w = (raw_x1.round() - area_x).max(0.0);

            let raw_y0 = row_y[cell.row];
            let raw_y1 = row_y[cell.row + cell.rspan - 1] + row_heights[cell.row + cell.rspan - 1];
            let area_y = raw_y0.round();
            let area_h = (raw_y1.round() - area_y).max(0.0);

            let jx = effective_justify_items(eff_justify_items, m.justify_self);
            let ay = effective_align_items(eff_align_items, m.align_self);

            let child_size = self.children[i].as_widget().size();
            let stretch_x = matches!(jx, JustifyItems::Stretch | JustifyItems::Normal)
                && !m.has_explicit_width
                && !matches!(child_size.width, Length::Fixed(_));
            let stretch_y = matches!(ay, AlignItems::Stretch)
                && !m.has_explicit_height
                && !matches!(child_size.height, Length::Fixed(_));

            let has_relative_height = (m.has_explicit_height
                && !matches!(child_size.height, Length::Fixed(_)))
                || matches!(
                    m.min_height,
                    Some(
                        iss_core::IssLength::Percent(_)
                            | iss_core::IssLength::Fraction(_, _)
                            | iss_core::IssLength::CalcLinear(_, _)
                            | iss_core::IssLength::Full
                    )
                )
                || matches!(
                    m.max_height,
                    Some(
                        iss_core::IssLength::Percent(_)
                            | iss_core::IssLength::Fraction(_, _)
                            | iss_core::IssLength::CalcLinear(_, _)
                            | iss_core::IssLength::Full
                    )
                );
            let can_reuse_row_node = !child_size.height.is_fill()
                && !has_relative_height
                && row_nodes[i].as_ref().is_some_and(|rn| {
                    let rh = rn.size().height;
                    if stretch_y {
                        (rh - area_h).abs() < 1e-3
                    } else {
                        rh <= area_h + 1e-3
                    }
                });
            let node = if can_reuse_row_node {
                row_nodes[i].take().expect("checked")
            } else {
                let item_limits = layout::Limits::new(
                    Size::new(
                        if stretch_x { area_w } else { 0.0 },
                        if stretch_y { area_h } else { 0.0 },
                    ),
                    Size::new(area_w, area_h),
                );
                let _sel_guard = need_sel.then(|| {
                    let peers = peer_snaps.as_ref().map_or(&[][..], |v| v.for_child(i));
                    crate::selector_ctx::ChildSelectorGuard::enter(
                        iss_core::ChildPosition::new(i, n),
                        &direct_ops,
                        peers,
                    )
                });
                self.children[i].as_widget_mut().layout(
                    &mut tree.children[i],
                    renderer,
                    &item_limits,
                )
            };
            let sz = node.size();

            let raw_w = raw_x1 - raw_x0;
            let raw_h = raw_y1 - raw_y0;
            let pos_x = match jx {
                JustifyItems::Start | JustifyItems::Normal | JustifyItems::Stretch => {
                    if is_rtl {
                        (raw_x1 - sz.width).max(raw_x0).round()
                    } else {
                        area_x
                    }
                }
                JustifyItems::Center => (raw_x0 + ((raw_w - sz.width) * 0.5).max(0.0)).round(),
                JustifyItems::End => {
                    if is_rtl {
                        area_x
                    } else {
                        (raw_x1 - sz.width).max(raw_x0).round()
                    }
                }
            };
            let pos_y = match ay {
                AlignItems::Start | AlignItems::Stretch | AlignItems::Baseline => area_y,
                AlignItems::Center => (raw_y0 + ((raw_h - sz.height) * 0.5).max(0.0)).round(),
                AlignItems::End => (raw_y1 - sz.height).max(raw_y0).round(),
            };

            placed[i] = Some(node.move_to(Point::new(pos_x, pos_y)));
        }

        let sr_limits = layout::Limits::new(Size::ZERO, Size::new(1.0, 1.0));
        let final_nodes: Vec<layout::Node> = placed
            .into_iter()
            .enumerate()
            .map(|(i, opt)| {
                opt.unwrap_or_else(|| {
                    if sr_only_mask[i] {
                        self.children[i].as_widget_mut().layout(
                            &mut tree.children[i],
                            renderer,
                            &sr_limits,
                        )
                    } else {
                        layout::Node::new(Size::ZERO)
                    }
                })
            })
            .collect();
        let flags = crate::iss_box::SubtreeFlags::aggregate_children(&tree.children);
        tree.state
            .downcast_mut::<FlexPaintOrderState>()
            .subtree_flags = flags;
        let resolved = limits.resolve(self.width, self.height, Size::new(container_w, container_h));
        layout::Node::with_children(resolved, final_nodes)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let n = self.children.len();
        let direct_ops = crate::selector_ctx::take_pending_direct_ops();
        let peer_snaps = crate::selector_ctx::collect_preceding_peers_flat(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(crate::selector_ctx::is_selector_tree);
        operation.traverse(&mut |operation| {
            for (idx, ((child, child_tree), child_layout)) in self
                .children
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
                .enumerate()
            {
                let _sel_guard = need_sel.then(|| {
                    let peers = peer_snaps.as_ref().map_or(&[][..], |v| v.for_child(idx));
                    crate::selector_ctx::ChildSelectorGuard::enter(
                        iss_core::ChildPosition::new(idx, n),
                        &direct_ops,
                        peers,
                    )
                });
                child
                    .as_widget_mut()
                    .operate(child_tree, child_layout, renderer, operation);
            }
        });
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let n = self.children.len();
        let direct_ops = crate::selector_ctx::take_pending_direct_ops();
        let peer_snaps = crate::selector_ctx::collect_preceding_peers_flat(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(crate::selector_ctx::is_selector_tree);
        let is_identity = tree
            .state
            .downcast_ref::<FlexPaintOrderState>()
            .is_identity_order;
        let layout_len = layout.children().len();
        if is_identity {
            let count = n.min(tree.children.len()).min(layout_len);
            for idx in (0..count).rev() {
                let _sel_guard = need_sel.then(|| {
                    let peers = peer_snaps.as_ref().map_or(&[][..], |v| v.for_child(idx));
                    crate::selector_ctx::ChildSelectorGuard::enter(
                        iss_core::ChildPosition::new(idx, n),
                        &direct_ops,
                        peers,
                    )
                });
                self.children[idx].as_widget_mut().update(
                    &mut tree.children[idx],
                    event,
                    layout.child(idx),
                    cursor,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
            }
            return;
        }
        let (order, sr_only) = {
            let st = tree.state.downcast_ref::<FlexPaintOrderState>();
            (st.ordered_indices.clone(), st.sr_only_indices.clone())
        };
        for &idx in order.iter().rev() {
            if idx < n && idx < tree.children.len() && idx < layout_len {
                let _sel_guard = need_sel.then(|| {
                    let peers = peer_snaps.as_ref().map_or(&[][..], |v| v.for_child(idx));
                    crate::selector_ctx::ChildSelectorGuard::enter(
                        iss_core::ChildPosition::new(idx, n),
                        &direct_ops,
                        peers,
                    )
                });
                self.children[idx].as_widget_mut().update(
                    &mut tree.children[idx],
                    event,
                    layout.child(idx),
                    cursor,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
            }
        }
        // Keep `sr-only` children reachable in `update()` for keyboard/focus events (e.g. `sr-only focus:not-sr-only`).
        for &idx in sr_only.iter().rev() {
            if idx < n && idx < tree.children.len() && idx < layout_len {
                let _sel_guard = need_sel.then(|| {
                    let peers = peer_snaps.as_ref().map_or(&[][..], |v| v.for_child(idx));
                    crate::selector_ctx::ChildSelectorGuard::enter(
                        iss_core::ChildPosition::new(idx, n),
                        &direct_ops,
                        peers,
                    )
                });
                self.children[idx].as_widget_mut().update(
                    &mut tree.children[idx],
                    event,
                    layout.child(idx),
                    cursor,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
            }
        }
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
        let st = tree.state.downcast_ref::<FlexPaintOrderState>();
        let clip_active = has_active_rounded_clip();
        let n = self.children.len();
        let direct_ops = crate::selector_ctx::take_pending_direct_ops();
        let peer_snaps = crate::selector_ctx::collect_preceding_peers_flat(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(crate::selector_ctx::is_selector_tree);
        if st.is_identity_order {
            for (idx, ((child, child_tree), child_layout)) in self
                .children
                .iter()
                .zip(&tree.children)
                .zip(layout.children())
                .enumerate()
            {
                let _sel_guard = need_sel.then(|| {
                    let peers = peer_snaps.as_ref().map_or(&[][..], |v| v.for_child(idx));
                    crate::selector_ctx::ChildSelectorGuard::enter(
                        iss_core::ChildPosition::new(idx, n),
                        &direct_ops,
                        peers,
                    )
                });
                let _r = if clip_active {
                    Some(ChildClampRadiusGuard::set_for_bounds(child_layout.bounds()))
                } else {
                    None
                };
                child.as_widget().draw(
                    child_tree,
                    renderer,
                    theme,
                    style,
                    child_layout,
                    cursor,
                    viewport,
                );
            }
        } else {
            let layout_len = layout.children().len();
            for &idx in &st.ordered_indices {
                if idx < self.children.len() && idx < layout_len {
                    let child_layout = layout.child(idx);
                    let _sel_guard = need_sel.then(|| {
                        let peers = peer_snaps.as_ref().map_or(&[][..], |v| v.for_child(idx));
                        crate::selector_ctx::ChildSelectorGuard::enter(
                            iss_core::ChildPosition::new(idx, n),
                            &direct_ops,
                            peers,
                        )
                    });
                    let _r = if clip_active {
                        Some(ChildClampRadiusGuard::set_for_bounds(child_layout.bounds()))
                    } else {
                        None
                    };
                    self.children[idx].as_widget().draw(
                        &tree.children[idx],
                        renderer,
                        theme,
                        style,
                        child_layout,
                        cursor,
                        viewport,
                    );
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
        let st = tree.state.downcast_ref::<FlexPaintOrderState>();
        let n = self.children.len();
        let direct_ops = crate::selector_ctx::take_pending_direct_ops();
        let peer_snaps = crate::selector_ctx::collect_preceding_peers_flat(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(crate::selector_ctx::is_selector_tree);
        let layout_len = layout.children().len();
        if st.is_identity_order {
            let count = n.min(tree.children.len()).min(layout_len);
            for idx in (0..count).rev() {
                let _sel_guard = need_sel.then(|| {
                    let peers = peer_snaps.as_ref().map_or(&[][..], |v| v.for_child(idx));
                    crate::selector_ctx::ChildSelectorGuard::enter(
                        iss_core::ChildPosition::new(idx, n),
                        &direct_ops,
                        peers,
                    )
                });
                let inter = self.children[idx].as_widget().mouse_interaction(
                    &tree.children[idx],
                    layout.child(idx),
                    cursor,
                    viewport,
                    renderer,
                );
                if inter != mouse::Interaction::None {
                    return inter;
                }
            }
            return mouse::Interaction::None;
        }
        for &idx in st.ordered_indices.iter().rev() {
            if idx < n && idx < tree.children.len() && idx < layout_len {
                let _sel_guard = need_sel.then(|| {
                    let peers = peer_snaps.as_ref().map_or(&[][..], |v| v.for_child(idx));
                    crate::selector_ctx::ChildSelectorGuard::enter(
                        iss_core::ChildPosition::new(idx, n),
                        &direct_ops,
                        peers,
                    )
                });
                let inter = self.children[idx].as_widget().mouse_interaction(
                    &tree.children[idx],
                    layout.child(idx),
                    cursor,
                    viewport,
                    renderer,
                );
                if inter != mouse::Interaction::None {
                    return inter;
                }
            }
        }
        mouse::Interaction::None
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let n = self.children.len();
        let direct_ops = crate::selector_ctx::take_pending_direct_ops();
        let peer_snaps = crate::selector_ctx::collect_preceding_peers_flat(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(crate::selector_ctx::is_selector_tree);
        if !need_sel {
            return overlay::from_children(
                &mut self.children,
                tree,
                layout,
                renderer,
                viewport,
                translation,
            );
        }
        let overlays: Vec<overlay::Element<'b, Message, Theme, Renderer>> = self
            .children
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
            .enumerate()
            .filter_map(|(idx, ((child, child_tree), child_layout))| {
                let _sel_guard = crate::selector_ctx::ChildSelectorGuard::enter(
                    iss_core::ChildPosition::new(idx, n),
                    &direct_ops,
                    peer_snaps.as_ref().map_or(&[][..], |v| v.for_child(idx)),
                );
                child.as_widget_mut().overlay(
                    child_tree,
                    child_layout,
                    renderer,
                    viewport,
                    translation,
                )
            })
            .collect();
        if overlays.is_empty() {
            None
        } else {
            Some(overlay::Group::with_children(overlays).overlay())
        }
    }
}

impl<'a, Message, Theme, Renderer> From<IssGrid<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(grid: IssGrid<'a, Message, Theme, Renderer>) -> Self {
        Element::new(grid)
    }
}
