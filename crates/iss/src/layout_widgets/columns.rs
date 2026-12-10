//! CSS Multi-column Layout container widget ([`IssColumns`]) with break-before/after/inside metadata.

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::Tree;
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::{mouse, Element, Event, Length, Point, Rectangle, Size, Vector};

use iss_core::{BreakEdge, BreakInside, Columns};

use crate::decorators::{has_active_rounded_clip, ChildClampRadiusGuard};
use crate::iss_box::read_iss_item_meta;

/// Internal tree state carrying column-break and trailing margin metadata for [`IssColumns`].
#[derive(Debug, Clone, Copy)]
struct BreakMetaState {
    break_before: Option<BreakEdge>,
    break_after: Option<BreakEdge>,
    break_inside: Option<BreakInside>,
    margin_bottom: f32,
}

impl BreakMetaState {
    /// Returns whether this child requests staying indivisible inside a single column.
    #[inline]
    fn avoids_break_inside(&self) -> bool {
        matches!(
            self.break_inside,
            Some(BreakInside::Avoid | BreakInside::AvoidColumn | BreakInside::AvoidPage)
        )
    }
}

/// CSS Multi-column Layout container widget (`columns-<N>`, `columns-3xs`..`columns-7xl`,
/// `columns-auto`, `columns-[<value>]`) honoring `gap-*` / `gap-x-*` (default `16px`),
/// `mb-*` vertical margins, and `break-before-*` / `break-after-*` / `break-inside-*` directives.
pub struct IssColumns<'a, Message, Theme, Renderer> {
    children: Vec<Element<'a, Message, Theme, Renderer>>,
    columns: Columns,
    col_gap: f32,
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
            width,
            height,
        }
    }

    fn resolve_col_count(&self, inner_w: f32) -> usize {
        const MAX_COLUMNS: usize = 256;
        match self.columns {
            Columns::Auto => 1,
            Columns::Count(n) => usize::from(n).clamp(1, MAX_COLUMNS),
            Columns::Width(target_w) => {
                if !inner_w.is_finite() || !target_w.is_finite() || target_w <= 0.0 {
                    1
                } else {
                    let denom = (target_w.max(1.0) + self.col_gap).max(1.0);
                    (((inner_w + self.col_gap) / denom).floor() as usize).clamp(1, MAX_COLUMNS)
                }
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

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssColumns<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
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

        if self.children.is_empty() {
            let size = limits.resolve(self.width, self.height, Size::new(inner_w, 0.0));
            return layout::Node::new(size);
        }

        let col_count = self.resolve_col_count(inner_w);
        let total_gap = (col_count.saturating_sub(1) as f32) * self.col_gap;
        let col_w = ((inner_w - total_gap) / (col_count as f32)).max(0.0);
        let child_limits = layout::Limits::new(Size::ZERO, Size::new(col_w, f32::INFINITY));

        let mut nodes: Vec<layout::Node> = Vec::with_capacity(self.children.len());
        let mut metas: Vec<BreakMetaState> = Vec::with_capacity(self.children.len());

        for (i, child) in self.children.iter_mut().enumerate() {
            let meta = if let Some(m) = read_iss_item_meta(&tree.children[i]) {
                BreakMetaState {
                    break_before: m.break_before,
                    break_after: m.break_after,
                    break_inside: m.break_inside,
                    margin_bottom: m.margin_bottom,
                }
            } else {
                BreakMetaState {
                    break_before: None,
                    break_after: None,
                    break_inside: None,
                    margin_bottom: 0.0,
                }
            };
            let node = child
                .as_widget_mut()
                .layout(&mut tree.children[i], renderer, &child_limits);
            nodes.push(node);
            metas.push(meta);
        }

        // Build atomic keep-together groups honoring forced breaks (`break-before/after-column|all`)
        // and avoid-breaks (`break-before/after-avoid`).
        let mut groups: Vec<ColGroup> = Vec::new();
        for i in 0..nodes.len() {
            let h = nodes[i].size().height;
            let mb = metas[i].margin_bottom;
            let forced_before = i > 0
                && (is_forced_column_break(metas[i - 1].break_after)
                    || is_forced_column_break(metas[i].break_before));
            let avoid_between = i > 0
                && !forced_before
                && (is_avoid_break(metas[i - 1].break_after)
                    || is_avoid_break(metas[i].break_before));

            if avoid_between {
                if let Some(last) = groups.last_mut() {
                    last.indices.push(i);
                    last.total_height += h;
                    last.trailing_mb = mb;
                    continue;
                }
            }
            groups.push(ColGroup {
                indices: vec![i],
                forced_break_before: forced_before,
                total_height: h,
                trailing_mb: mb,
            });
        }

        let min_cols = 1 + groups.iter().filter(|g| g.forced_break_before).count();
        let budget_cols = col_count.max(min_cols);

        // Find minimum balanced column height matching CSS `column-fill: balance`.
        let mut lo: f32 = 0.0;
        let mut hi: f32 = 0.0;
        for g in &groups {
            let vis = (g.total_height - g.trailing_mb).max(0.0);
            lo = lo.max(vis);
            hi += g.total_height;
        }

        let (assigned_cols, balanced_min_h) = if let Length::Fixed(fixed_h) = self.height {
            let cap_h = fixed_h.max(1.0);
            (pack_groups_into_columns(&groups, cap_h), cap_h)
        } else if budget_cols <= min_cols {
            (pack_groups_into_columns(&groups, hi + 1.0), 0.0)
        } else {
            // Match CSS Multi-column Layout / Blink `CalculateBalancedColumnBlockSize`:
            // start from `ceil(total_content_height / col_count)` and expand upward if needed.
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

        let mut max_col_h: f32 = balanced_min_h;
        let mut placed: Vec<Option<layout::Node>> = (0..nodes.len()).map(|_| None).collect();
        let mut node_slots: Vec<Option<layout::Node>> = nodes.into_iter().map(Some).collect();

        let num_cols = assigned_cols.len();
        let mut col_y: Vec<f32> = vec![0.0; num_cols.max(budget_cols)];
        let mut col_last_mb: Vec<f32> = vec![0.0; num_cols.max(budget_cols)];
        let mut max_used_col: usize = 0;

        for (c_idx, col_groups) in assigned_cols.iter().enumerate() {
            let mut cur_col = c_idx;
            for &gi in col_groups {
                for &child_idx in &groups[gi].indices {
                    let keep_intact = metas[child_idx].avoids_break_inside();
                    let node = node_slots[child_idx].take().unwrap();
                    let h = node.size().height;
                    let mb = metas[child_idx].margin_bottom;
                    let vis_h = (h - mb).max(0.0);
                    // Honor `break-inside-avoid` / `break-inside-avoid-column`: if this child
                    // would overflow the current column's target height and at least one prior
                    // item is already placed in this column, advance it intact to the next column.
                    if keep_intact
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
                    placed[child_idx] = Some(node.move_to(Point::new(col_x, col_y[cur_col])));
                    col_y[cur_col] += h;
                    col_last_mb[cur_col] = mb;
                    max_used_col = max_used_col.max(cur_col);
                }
            }
        }

        let used_cols = max_used_col + 1;
        for c_idx in 0..used_cols {
            // CSS Fragmentation Level 3: trailing margin-bottom is truncated at unforced
            // inter-column breaks, but preserved on the final column of the container.
            let col_h = if c_idx + 1 == used_cols {
                col_y[c_idx]
            } else {
                (col_y[c_idx] - col_last_mb[c_idx]).max(0.0)
            };
            max_col_h = max_col_h.max(col_h);
        }

        let final_nodes: Vec<layout::Node> = placed.into_iter().map(Option::unwrap).collect();
        let resolved = limits.resolve(self.width, self.height, Size::new(inner_w, max_col_h));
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
