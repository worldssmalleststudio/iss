//! CSS Multi-column Layout container widget ([`IssColumns`]) supporting `columns-<N>`,
//! `columns-[<width>]`, `[columns:<count>_<width>]`, `column-fill: balance | auto`,
//! `column-span: all` segmentation, `column-rule` vertical dividers, `break-before/after/inside`,
//! and intra-block multi-column text fragmentation.

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::{mouse, Color, Element, Event, Length, Point, Rectangle, Size, Vector};

use iss_core::values::ResolvedColumnRule;
use iss_core::{BorderStyle, BreakEdge, BreakInside, ColumnFill, ColumnSpan, Columns};

use crate::borders::draw_divider_rect;
use crate::decorators::{has_active_rounded_clip, ChildClampRadiusGuard};
use crate::frame_context::{MultiColTextCtx, MultiColTextGuard};
use crate::iss_box::read_iss_item_meta;
use crate::to_iced_color;

/// Internal per-child metadata read from child `Tree`s for [`IssColumns`].
#[derive(Debug, Clone, Copy)]
struct BreakMetaState {
    break_before: Option<BreakEdge>,
    break_after: Option<BreakEdge>,
    break_inside: Option<BreakInside>,
    column_span: ColumnSpan,
    margin_bottom: f32,
}

impl BreakMetaState {
    #[inline]
    fn avoids_break_inside(&self) -> bool {
        matches!(
            self.break_inside,
            Some(BreakInside::Avoid | BreakInside::AvoidColumn | BreakInside::AvoidPage)
        )
    }
}

/// Recorded vertical rule geometry for one multi-column segment (interrupted by `column-span: all`).
#[derive(Debug, Clone, Copy)]
struct SegmentRule {
    y: f32,
    height: f32,
    cols_used: usize,
    col_w: f32,
}

/// Persistent widget tree state for [`IssColumns`] storing laid-out segment rule spans for `draw()`.
#[derive(Debug, Default)]
struct IssColumnsState {
    rules: Vec<SegmentRule>,
}

/// CSS Multi-column Layout container widget (`columns-<N>`, `columns-3xs`..`columns-7xl`,
/// `columns-auto`, `columns-[<value>]`, `[columns:2_40px]`) honoring `gap-*` / `gap-x-*` /
/// `[column-gap:*]` (default `16px`), `[column-fill:balance|auto]`, `[column-rule:...]`,
/// `[column-span:all]`, `mb-*` vertical margins, intra-block text fragmentation, and
/// `break-before-*` / `break-after-*` / `break-inside-*` directives.
pub struct IssColumns<'a, Message, Theme, Renderer> {
    children: Vec<Element<'a, Message, Theme, Renderer>>,
    columns: Columns,
    col_gap: f32,
    column_fill: ColumnFill,
    column_rule: Option<ResolvedColumnRule>,
    width: Length,
    height: Length,
}

impl<'a, Message, Theme, Renderer> IssColumns<'a, Message, Theme, Renderer> {
    pub fn new(
        children: Vec<Element<'a, Message, Theme, Renderer>>,
        columns: Columns,
        col_gap: f32,
        width: Length,
        height: Length,
    ) -> Self {
        Self {
            children,
            columns,
            col_gap: col_gap.max(0.0),
            column_fill: ColumnFill::Balance,
            column_rule: None,
            width,
            height,
        }
    }

    pub fn with_column_fill(mut self, fill: ColumnFill) -> Self {
        self.column_fill = fill;
        self
    }

    pub fn with_column_rule(mut self, rule: Option<ResolvedColumnRule>) -> Self {
        self.column_rule = rule;
        self
    }

    fn resolve_col_count(&self, inner_w: f32) -> usize {
        const MAX_COLUMNS: usize = 256;
        let width_derived = |target_w: f32| -> usize {
            if !inner_w.is_finite() || !target_w.is_finite() || target_w <= 0.0 {
                1
            } else {
                let denom = (target_w.max(1.0) + self.col_gap).max(1.0);
                (((inner_w + self.col_gap) / denom).floor() as usize).clamp(1, MAX_COLUMNS)
            }
        };
        match self.columns {
            Columns::Auto => 1,
            Columns::Count(n) => usize::from(n).clamp(1, MAX_COLUMNS),
            Columns::Width(target_w) => width_derived(target_w),
            Columns::CountAndWidth(n, target_w) => {
                usize::from(n).min(width_derived(target_w)).clamp(1, MAX_COLUMNS)
            }
        }
    }
}

#[derive(Debug)]
struct ColGroup {
    indices: Vec<usize>,
    forced_break_before: bool,
    total_height: f32,
    trailing_mb: f32,
}

fn is_forced_column_break(edge: Option<BreakEdge>) -> bool {
    matches!(edge, Some(BreakEdge::Column | BreakEdge::All))
}

fn is_avoid_break(edge: Option<BreakEdge>) -> bool {
    matches!(edge, Some(BreakEdge::Avoid))
}

fn pack_groups_into_columns(groups: &[ColGroup], max_h: f32) -> Vec<Vec<usize>> {
    let mut cols: Vec<Vec<usize>> = Vec::new();
    let mut cur_y: f32 = 0.0;

    for (gi, g) in groups.iter().enumerate() {
        if cols.is_empty() {
            cols.push(vec![gi]);
            cur_y = g.total_height;
            continue;
        }
        if g.forced_break_before {
            cols.push(vec![gi]);
            cur_y = g.total_height;
            continue;
        }
        let projected_vis = (cur_y + g.total_height - g.trailing_mb).max(0.0);
        if projected_vis > max_h + 0.05 {
            cols.push(vec![gi]);
            cur_y = g.total_height;
        } else {
            cols.last_mut().unwrap().push(gi);
            cur_y += g.total_height;
        }
    }
    cols
}

enum ColumnSegment {
    MultiCol(std::ops::Range<usize>),
    Spanner(usize),
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssColumns<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<IssColumnsState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(IssColumnsState::default())
    }

    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.children);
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
        let inner_w = if limits.max().width.is_finite() {
            limits.max().width
        } else {
            limits.min().width
        };

        let in_throwaway_probe =
            crate::frame_context::FrameContext::with(|fc| fc.throwaway_probe_depth.get() > 0);
        let mut probe_rules_scratch = Vec::new();
        let rules_out = if in_throwaway_probe {
            &mut probe_rules_scratch
        } else {
            let r = &mut tree.state.downcast_mut::<IssColumnsState>().rules;
            r.clear();
            r
        };

        if self.children.is_empty() {
            let size = limits.resolve(self.width, self.height, Size::new(inner_w, 0.0));
            return layout::Node::new(size);
        }

        let is_multicol = !matches!(self.columns, Columns::Auto);
        // A max-content probe (unbounded max width, no minimum) has no inline size to divide into
        // columns: measure the content in a single unconstrained column instead of collapsing
        // every column to `0px`.
        let max_content_probe = !limits.max().width.is_finite() && limits.min().width <= 0.0;
        let col_count = if max_content_probe {
            1
        } else {
            self.resolve_col_count(inner_w)
        };
        let total_gap = (col_count.saturating_sub(1) as f32) * self.col_gap;
        let col_w = if max_content_probe {
            f32::INFINITY
        } else {
            ((inner_w - total_gap) / (col_count as f32)).max(0.0)
        };

        // Resolve definite height budget from either `Length::Fixed` or `Length::Fill` under a
        // finite parent container height (fixing the dead `Length::Fixed` branch in `columns_tw`).
        let definite_avail_h = match self.height {
            Length::Fixed(h) if h.is_finite() => Some(h.max(1.0)),
            Length::Fill if limits.max().height.is_finite() => Some(limits.max().height.max(1.0)),
            _ => None,
        };

        let n = self.children.len();
        let mut metas: Vec<BreakMetaState> = Vec::with_capacity(n);
        for i in 0..n {
            let meta = if let Some(m) = read_iss_item_meta(&tree.children[i]) {
                BreakMetaState {
                    break_before: m.break_before,
                    break_after: m.break_after,
                    break_inside: m.break_inside,
                    column_span: m.column_span,
                    margin_bottom: m.margin_bottom,
                }
            } else {
                BreakMetaState {
                    break_before: None,
                    break_after: None,
                    break_inside: None,
                    column_span: ColumnSpan::None,
                    margin_bottom: 0.0,
                }
            };
            metas.push(meta);
        }

        // Partition children into multi-column segments separated by `column-span: all` spanners.
        let mut segments: Vec<ColumnSegment> = Vec::new();
        let mut seg_start = 0usize;
        for (i, meta) in metas.iter().enumerate() {
            if is_multicol && meta.column_span == ColumnSpan::All {
                if seg_start < i {
                    segments.push(ColumnSegment::MultiCol(seg_start..i));
                }
                segments.push(ColumnSegment::Spanner(i));
                seg_start = i + 1;
            }
        }
        if seg_start < n {
            segments.push(ColumnSegment::MultiCol(seg_start..n));
        }

        let mut placed: Vec<Option<layout::Node>> = (0..n).map(|_| None).collect();
        let mut cursor_y: f32 = 0.0;
        let seg_count = segments.len();

        for (seg_idx, segment) in segments.into_iter().enumerate() {
            let has_following_spanner = seg_idx + 1 < seg_count;
            match segment {
                ColumnSegment::Spanner(idx) => {
                    let span_limits = if max_content_probe {
                        layout::Limits::new(Size::ZERO, Size::new(f32::INFINITY, f32::INFINITY))
                    } else {
                        layout::Limits::new(Size::new(inner_w, 0.0), Size::new(inner_w, f32::INFINITY))
                    };
                    let node = self.children[idx].as_widget_mut().layout(
                        &mut tree.children[idx],
                        renderer,
                        &span_limits,
                    );
                    let h = node.size().height;
                    placed[idx] = Some(node.move_to(Point::new(0.0, cursor_y)));
                    cursor_y += h;
                }
                ColumnSegment::MultiCol(range) => {
                    let seg_len = range.len();
                    let child_limits =
                        layout::Limits::new(Size::ZERO, Size::new(col_w, f32::INFINITY));
                    let rem_avail_h = definite_avail_h.map(|h| (h - cursor_y).max(1.0));
                    let use_auto_fill =
                        self.column_fill == ColumnFill::Auto && rem_avail_h.is_some();

                    // Check for intra-block multi-column text fragmentation (e.g. a prose paragraph
                    // flowing directly across columns when `col_count > 1`).
                    if is_multicol && col_count > 1 && seg_len == 1 {
                        let idx = range.start;
                        if !metas[idx].avoids_break_inside() {
                            let guard = MultiColTextGuard::enter(MultiColTextCtx {
                                col_count,
                                col_w,
                                col_gap: self.col_gap,
                                max_col_h: rem_avail_h,
                                balance: !use_auto_fill,
                            });
                            let node = self.children[idx].as_widget_mut().layout(
                                &mut tree.children[idx],
                                renderer,
                                &child_limits,
                            );
                            let used_cols = guard.used_cols();
                            drop(guard);
                            if used_cols > 1 {
                                let seg_h = node.size().height;
                                placed[idx] = Some(node.move_to(Point::new(0.0, cursor_y)));
                                rules_out.push(SegmentRule {
                                    y: cursor_y,
                                    height: seg_h,
                                    cols_used: used_cols,
                                    col_w,
                                });
                                cursor_y += seg_h;
                                continue;
                            }
                            // Did not fragment (e.g. single-line text or atomic box); place in col 0.
                            let seg_h = node.size().height;
                            placed[idx] = Some(node.move_to(Point::new(0.0, cursor_y)));
                            cursor_y += seg_h;
                            continue;
                        }
                    }

                    let mut seg_nodes: Vec<(usize, layout::Node)> = Vec::with_capacity(seg_len);
                    for idx in range.clone() {
                        let node = self.children[idx].as_widget_mut().layout(
                            &mut tree.children[idx],
                            renderer,
                            &child_limits,
                        );
                        seg_nodes.push((idx, node));
                    }

                    // Guard forced breaks: single-column containers (`columns: auto` or `col_count == 1`)
                    // must never invent phantom off-canvas columns on `break-before/after-column`.
                    let allow_forced_breaks = is_multicol && col_count > 1;

                    let mut groups: Vec<ColGroup> = Vec::new();
                    for local_i in 0..seg_len {
                        let (child_idx, ref node) = seg_nodes[local_i];
                        let h = node.size().height;
                        let mb = metas[child_idx].margin_bottom;
                        let forced_before = allow_forced_breaks
                            && local_i > 0
                            && (is_forced_column_break(metas[seg_nodes[local_i - 1].0].break_after)
                                || is_forced_column_break(metas[child_idx].break_before));
                        let avoid_between = local_i > 0
                            && !forced_before
                            && (is_avoid_break(metas[seg_nodes[local_i - 1].0].break_after)
                                || is_avoid_break(metas[child_idx].break_before));

                        if avoid_between
                            && let Some(last) = groups.last_mut()
                        {
                            last.indices.push(local_i);
                            last.total_height += h;
                            last.trailing_mb = mb;
                            continue;
                        }
                        groups.push(ColGroup {
                            indices: vec![local_i],
                            forced_break_before: forced_before,
                            total_height: h,
                            trailing_mb: mb,
                        });
                    }

                    let min_cols = 1 + groups.iter().filter(|g| g.forced_break_before).count();
                    let budget_cols = col_count.max(min_cols);

                    let mut lo: f32 = 0.0;
                    let mut hi: f32 = 0.0;
                    for g in &groups {
                        let vis = (g.total_height - g.trailing_mb).max(0.0);
                        lo = lo.max(vis);
                        hi += g.total_height;
                    }

                    let (assigned_cols, balanced_min_h) = if use_auto_fill {
                        let cap_h = rem_avail_h.unwrap().max(1.0);
                        (pack_groups_into_columns(&groups, cap_h), cap_h)
                    } else if budget_cols <= min_cols {
                        (pack_groups_into_columns(&groups, hi + 1.0), 0.0)
                    } else {
                        let initial_balanced = (hi / (budget_cols as f32)).ceil();
                        let mut low = lo.max(initial_balanced);
                        let mut high = hi.max(low);
                        if pack_groups_into_columns(&groups, low).len() <= budget_cols {
                            high = low;
                        } else {
                            for _ in 0..40 {
                                let mid = (low + high) * 0.5;
                                if pack_groups_into_columns(&groups, mid).len() <= budget_cols {
                                    high = mid;
                                } else {
                                    low = mid;
                                }
                            }
                        }
                        (pack_groups_into_columns(&groups, high), high.ceil())
                    };

                    let mut node_slots: Vec<Option<(usize, layout::Node)>> =
                        seg_nodes.into_iter().map(Some).collect();
                    let num_cols = assigned_cols.len();
                    let mut col_y: Vec<f32> = vec![0.0; num_cols.max(budget_cols)];
                    let mut col_last_mb: Vec<f32> = vec![0.0; num_cols.max(budget_cols)];
                    let mut max_used_col: usize = 0;

                    for (c_idx, col_groups) in assigned_cols.iter().enumerate() {
                        let mut cur_col = c_idx;
                        for &gi in col_groups {
                            for &local_i in &groups[gi].indices {
                                let (child_idx, node) = node_slots[local_i].take().unwrap();
                                let keep_intact = metas[child_idx].avoids_break_inside();
                                let h = node.size().height;
                                let mb = metas[child_idx].margin_bottom;
                                let vis_h = (h - mb).max(0.0);
                                if is_multicol
                                    && col_count > 1
                                    && keep_intact
                                    && col_y[cur_col] > 0.0
                                    && balanced_min_h > 0.0
                                    && col_y[cur_col] + vis_h > balanced_min_h + 0.05
                                {
                                    cur_col += 1;
                                    if cur_col >= col_y.len() {
                                        col_y.push(0.0);
                                        col_last_mb.push(0.0);
                                    }
                                }
                                let col_x = (cur_col as f32) * (col_w + self.col_gap);
                                placed[child_idx] = Some(
                                    node.move_to(Point::new(col_x, cursor_y + col_y[cur_col])),
                                );
                                col_y[cur_col] += h;
                                col_last_mb[cur_col] = mb;
                                max_used_col = max_used_col.max(cur_col);
                            }
                        }
                    }

                    let used_cols = max_used_col + 1;
                    let mut seg_h: f32 = if use_auto_fill { 0.0 } else { balanced_min_h };
                    for c_idx in 0..used_cols {
                        let col_h = if has_following_spanner || c_idx + 1 == used_cols {
                            col_y[c_idx]
                        } else {
                            (col_y[c_idx] - col_last_mb[c_idx]).max(0.0)
                        };
                        seg_h = seg_h.max(col_h);
                    }
                    if used_cols > 1 && seg_h > 0.0 {
                        rules_out.push(SegmentRule {
                            y: cursor_y,
                            height: seg_h,
                            cols_used: used_cols,
                            col_w,
                        });
                    }
                    cursor_y += seg_h;
                }
            }
        }

        let final_nodes: Vec<layout::Node> = placed.into_iter().map(Option::unwrap).collect();
        let intrinsic_w = if max_content_probe {
            final_nodes
                .iter()
                .map(|n| n.bounds().x + n.size().width)
                .fold(0.0_f32, f32::max)
        } else {
            inner_w
        };
        let resolved = limits.resolve(self.width, self.height, Size::new(intrinsic_w, cursor_y));
        layout::Node::with_children(resolved, final_nodes)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.traverse(&mut |operation| {
            for ((child, child_tree), child_layout) in self
                .children
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
            {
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
        for ((child, child_tree), child_layout) in self
            .children
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            child.as_widget_mut().update(
                child_tree,
                event,
                child_layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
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
        if let Some(rule) = self.column_rule
            && rule.width_px > 0.0
            && !matches!(rule.style, BorderStyle::None | BorderStyle::Hidden)
        {
            let bounds = layout.bounds();
            let rule_color = to_iced_color(rule.color);
            let st = tree.state.downcast_ref::<IssColumnsState>();
            for seg in &st.rules {
                if seg.cols_used <= 1 || seg.height <= 0.0 {
                    continue;
                }
                for c in 0..seg.cols_used.saturating_sub(1) {
                    let gutter_center = bounds.x
                        + ((c as f32) + 1.0) * seg.col_w
                        + ((c as f32) + 0.5) * self.col_gap;
                    let rule_rect = Rectangle {
                        x: (gutter_center - rule.width_px * 0.5).round(),
                        y: (bounds.y + seg.y).round(),
                        width: rule.width_px,
                        height: seg.height.round(),
                    };
                    draw_divider_rect(
                        renderer,
                        rule_rect,
                        rule.width_px,
                        false,
                        Some(rule_color),
                        Color::BLACK,
                        1.0,
                        rule.style,
                    );
                }
            }
        }

        let clip_active = has_active_rounded_clip();
        for ((child, child_tree), child_layout) in self
            .children
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
        {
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
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        for ((child, child_tree), child_layout) in self
            .children
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
        {
            let interaction = child.as_widget().mouse_interaction(
                child_tree,
                child_layout,
                cursor,
                viewport,
                renderer,
            );
            if interaction != mouse::Interaction::None {
                return interaction;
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
        overlay::from_children(&mut self.children, tree, layout, renderer, viewport, translation)
    }
}

impl<'a, Message, Theme, Renderer> From<IssColumns<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(cols: IssColumns<'a, Message, Theme, Renderer>) -> Self {
        Element::new(cols)
    }
}
