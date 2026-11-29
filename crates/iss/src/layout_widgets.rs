//! Milestone 4 layout widgets for ISS:
//! - [`IssAspectRatio`] (`aspect-square`, `aspect-video`, `aspect-auto`, `aspect-<w>/<h>`, `aspect-[<value>]`)
//! - [`IssColumns`] (`columns-<N>`, `columns-3xs`..`columns-7xl`, `columns-auto`, `columns-[<value>]`)
//! - [`IssBreakMeta`] (`break-before-*`, `break-after-*`, `break-inside-*` child metadata for [`IssColumns`])
//! - [`IssBoxDecoration`] (`box-decoration-clone`, `box-decoration-slice` multi-line inline fragment painting)

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::border::Border;
use iced::{
    event, mouse, Background, Color, Element, Event, Length, Point, Rectangle, Shadow, Size, Vector,
};

use iss_core::{BoxDecorationBreak, BreakEdge, BreakInside, Columns, IssLength, TextAlign};

use crate::decorators::corners_to_radius;

/// Aspect-ratio layout constraint widget (`aspect-square`, `aspect-video`, `aspect-<w>/<h>`,
/// `aspect-[<value>]`).
///
/// Computes the dependent axis from the definite axis (`height = width / ratio` or
/// `width = height * ratio`) while respecting `min-w/max-w/min-h/max-h` and fractional widths.
pub struct IssAspectRatio<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    ratio: f32,
    width: Option<IssLength>,
    height: Option<IssLength>,
    min_width: Option<IssLength>,
    max_width: Option<IssLength>,
    min_height: Option<IssLength>,
    max_height: Option<IssLength>,
    content_extra: Size,
    flex_grow: bool,
    abs_stretch_x: bool,
    abs_stretch_y: bool,
}

impl<'a, Message, Theme, Renderer> IssAspectRatio<'a, Message, Theme, Renderer> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        content: impl Into<Element<'a, Message, Theme, Renderer>>,
        ratio: f32,
        width: Option<IssLength>,
        height: Option<IssLength>,
        min_width: Option<IssLength>,
        max_width: Option<IssLength>,
        min_height: Option<IssLength>,
        max_height: Option<IssLength>,
        content_extra: Size,
        flex_grow: bool,
        abs_stretch_x: bool,
        abs_stretch_y: bool,
    ) -> Self {
        Self {
            content: content.into(),
            ratio: if ratio.is_finite() && ratio > 0.0 {
                ratio
            } else {
                1.0
            },
            width,
            height,
            min_width,
            max_width,
            min_height,
            max_height,
            content_extra,
            flex_grow,
            abs_stretch_x,
            abs_stretch_y,
        }
    }

    fn resolve_axis(len: Option<IssLength>, parent_max: f32, extra: f32) -> Option<f32> {
        match len? {
            IssLength::Px(px) => Some(px + extra),
            IssLength::Full if parent_max.is_finite() => Some(parent_max + extra),
            IssLength::Fraction(n, d) if parent_max.is_finite() && d > 0 => {
                Some(parent_max * (f32::from(n) / f32::from(d)) + extra)
            }
            IssLength::Percent(p) if parent_max.is_finite() => {
                Some(parent_max * (p / 100.0) + extra)
            }
            _ => None,
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssAspectRatio<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.content.as_widget().diff(tree);
    }

    fn size(&self) -> Size<Length> {
        let mut s = self.content.as_widget().size();
        if matches!(self.width, Some(IssLength::Fraction(_, _))) && !self.flex_grow {
            s.width = Length::Shrink;
        }
        if matches!(self.height, Some(IssLength::Fraction(_, _))) && !self.flex_grow {
            s.height = Length::Shrink;
        }
        s
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let parent_max = limits.max();
        let mut min_w = limits.min().width;
        let mut max_w = parent_max.width;
        let mut min_h = limits.min().height;
        let mut max_h = parent_max.height;

        if let Some(mw) = Self::resolve_axis(self.min_width, parent_max.width, self.content_extra.width) {
            min_w = min_w.max(mw).min(max_w);
        }
        if let Some(mw) = Self::resolve_axis(self.max_width, parent_max.width, self.content_extra.width) {
            max_w = max_w.min(mw);
            min_w = min_w.min(max_w);
        }
        if let Some(mh) = Self::resolve_axis(self.min_height, parent_max.height, self.content_extra.height) {
            min_h = min_h.max(mh).min(max_h);
        }
        if let Some(mh) = Self::resolve_axis(self.max_height, parent_max.height, self.content_extra.height) {
            max_h = max_h.min(mh);
            min_h = min_h.min(max_h);
        }

        let tight_w = max_w.is_finite() && (max_w - min_w).abs() < 1e-3 && max_w > 0.0;
        let tight_h = max_h.is_finite() && (max_h - min_h).abs() < 1e-3 && max_h > 0.0;

        let definite_w = Self::resolve_axis(self.width, parent_max.width, self.content_extra.width).or_else(|| {
            if (self.flex_grow && self.height.is_none() || self.abs_stretch_x || tight_w)
                && max_w.is_finite()
            {
                Some(max_w)
            } else {
                None
            }
        });

        let definite_h = Self::resolve_axis(self.height, parent_max.height, self.content_extra.height).or_else(|| {
            if (self.flex_grow && self.width.is_some() || self.abs_stretch_y || tight_h)
                && max_h.is_finite()
            {
                Some(max_h)
            } else {
                None
            }
        });

        let child_limits = match (definite_w, definite_h) {
            (Some(w), Some(h)) => {
                let rw = w.clamp(min_w, max_w);
                let rh = h.clamp(min_h, max_h);
                layout::Limits::new(Size::new(rw, rh), Size::new(rw, rh))
            }
            (Some(w), None) => {
                let rw = w.clamp(min_w, max_w);
                let rh = (rw / self.ratio).clamp(min_h, max_h);
                layout::Limits::new(Size::new(rw, rh), Size::new(rw, rh))
            }
            (None, Some(h)) => {
                let rh = h.clamp(min_h, max_h);
                let rw = (rh * self.ratio).clamp(min_w, max_w);
                layout::Limits::new(Size::new(rw, rh), Size::new(rw, rh))
            }
            (None, None) => {
                let probe_limits =
                    layout::Limits::new(Size::new(min_w, min_h), Size::new(max_w, max_h));
                let probe = self.content.as_widget().layout(tree, renderer, &probe_limits);
                let psize = probe.size();
                if psize.width > 0.0 {
                    let rw = psize.width.clamp(min_w, max_w);
                    let rh = (rw / self.ratio).max(psize.height).clamp(min_h, max_h);
                    layout::Limits::new(Size::new(rw, rh), Size::new(rw, rh))
                } else if psize.height > 0.0 {
                    let rh = psize.height.clamp(min_h, max_h);
                    let rw = (rh * self.ratio).clamp(min_w, max_w);
                    layout::Limits::new(Size::new(rw, rh), Size::new(rw, rh))
                } else {
                    probe_limits
                }
            }
        };

        self.content
            .as_widget()
            .layout(tree, renderer, &child_limits)
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget()
            .operate(tree, layout, renderer, operation);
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
        self.content.as_widget_mut().on_event(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
        )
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
        self.content
            .as_widget()
            .draw(tree, renderer, theme, style, layout, cursor, viewport);
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content
            .as_widget()
            .mouse_interaction(tree, layout, cursor, viewport, renderer)
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content
            .as_widget_mut()
            .overlay(tree, layout, renderer, translation)
    }
}

impl<'a, Message, Theme, Renderer> From<IssAspectRatio<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(ar: IssAspectRatio<'a, Message, Theme, Renderer>) -> Self {
        Element::new(ar)
    }
}

/// Internal tree state tag carrying column-break and trailing margin metadata for [`IssColumns`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct BreakMetaState {
    pub(crate) break_before: Option<BreakEdge>,
    pub(crate) break_after: Option<BreakEdge>,
    pub(crate) break_inside: Option<BreakInside>,
    pub(crate) margin_bottom: f32,
}

impl BreakMetaState {
    /// Returns whether this child requests staying indivisible inside a single column.
    #[inline]
    pub(crate) fn avoids_break_inside(&self) -> bool {
        matches!(
            self.break_inside,
            Some(BreakInside::Avoid | BreakInside::AvoidColumn | BreakInside::AvoidPage)
        )
    }
}

/// Zero-overhead metadata wrapper attaching `break-before-*`, `break-after-*`, `break-inside-*`,
/// and `mb-*` info onto any child [`Element`] inside [`IssColumns`].
pub(crate) struct IssBreakMeta<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    meta: BreakMetaState,
}

impl<'a, Message, Theme, Renderer> IssBreakMeta<'a, Message, Theme, Renderer> {
    pub(crate) fn new(
        content: Element<'a, Message, Theme, Renderer>,
        break_before: Option<BreakEdge>,
        break_after: Option<BreakEdge>,
        break_inside: Option<BreakInside>,
        margin_bottom: f32,
    ) -> Self {
        Self {
            content,
            meta: BreakMetaState {
                break_before,
                break_after,
                break_inside,
                margin_bottom,
            },
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssBreakMeta<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<BreakMetaState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(self.meta)
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        *tree.state.downcast_mut::<BreakMetaState>() = self.meta;
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let child_node = self
            .content
            .as_widget()
            .layout(&mut tree.children[0], renderer, limits);
        let size = child_node.size();
        layout::Node::with_children(size, vec![child_node])
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content.as_widget().operate(
            &mut tree.children[0],
            layout.children().next().unwrap(),
            renderer,
            operation,
        );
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
        self.content.as_widget_mut().on_event(
            &mut tree.children[0],
            event,
            layout.children().next().unwrap(),
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        )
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
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout.children().next().unwrap(),
            cursor,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout.children().next().unwrap(),
            cursor,
            viewport,
            renderer,
        )
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout.children().next().unwrap(),
            renderer,
            translation,
        )
    }
}

impl<'a, Message, Theme, Renderer> From<IssBreakMeta<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(meta: IssBreakMeta<'a, Message, Theme, Renderer>) -> Self {
        Element::new(meta)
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
        match self.columns {
            Columns::Auto => 1,
            Columns::Count(n) => usize::from(n.max(1)),
            Columns::Width(target_w) => {
                if !inner_w.is_finite() || target_w <= 0.0 {
                    1
                } else {
                    (((inner_w + self.col_gap) / (target_w + self.col_gap)).floor() as usize).max(1)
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
        &self,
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

        let break_tag = tree::Tag::of::<BreakMetaState>();
        let mut nodes: Vec<layout::Node> = Vec::with_capacity(self.children.len());
        let mut metas: Vec<BreakMetaState> = Vec::with_capacity(self.children.len());

        for (i, child) in self.children.iter().enumerate() {
            let meta = if child.as_widget().tag() == break_tag {
                *tree.children[i].state.downcast_ref::<BreakMetaState>()
            } else {
                BreakMetaState {
                    break_before: None,
                    break_after: None,
                    break_inside: None,
                    margin_bottom: 0.0,
                }
            };
            let node = child
                .as_widget()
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

        let (assigned_cols, balanced_min_h) = if budget_cols <= min_cols {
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
        for (c_idx, col_groups) in assigned_cols.iter().enumerate() {
            let col_x = (c_idx as f32) * (col_w + self.col_gap);
            let mut y: f32 = 0.0;
            let mut last_mb: f32 = 0.0;
            for &gi in col_groups {
                for &child_idx in &groups[gi].indices {
                    let _keep_intact = metas[child_idx].avoids_break_inside();
                    let node = node_slots[child_idx].take().unwrap();
                    let h = node.size().height;
                    placed[child_idx] = Some(node.move_to(Point::new(col_x, y)));
                    y += h;
                    last_mb = metas[child_idx].margin_bottom;
                }
            }
            // CSS Fragmentation Level 3: trailing margin-bottom is truncated at unforced
            // inter-column breaks, but preserved on the final column of the container.
            let col_h = if c_idx + 1 == num_cols {
                y
            } else {
                (y - last_mb).max(0.0)
            };
            max_col_h = max_col_h.max(col_h);
        }

        let final_nodes: Vec<layout::Node> = placed.into_iter().map(Option::unwrap).collect();
        let resolved = limits.resolve(self.width, self.height, Size::new(inner_w, max_col_h));
        layout::Node::with_children(resolved, final_nodes)
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        for ((child, child_tree), child_layout) in self
            .children
            .iter()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            child
                .as_widget()
                .operate(child_tree, child_layout, renderer, operation);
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
        for ((child, child_tree), child_layout) in self
            .children
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            let status = child.as_widget_mut().on_event(
                child_tree,
                event.clone(),
                child_layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
            if status == event::Status::Captured {
                return status;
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
        for ((child, child_tree), child_layout) in self
            .children
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
        {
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
        layout: Layout<'_>,
        renderer: &Renderer,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        overlay::from_children(&mut self.children, tree, layout, renderer, translation)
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

/// Multi-line inline box decoration widget implementing CSS `box-decoration-break: clone | slice`
/// (`box-decoration-clone` / `box-decoration-slice`).
///
/// Renders each wrapped/explicit line fragment with per-fragment padding, background, border,
/// and corner radii matching CSS inline fragment box decoration rules.
pub struct IssBoxDecoration<'a, Message, Theme, Renderer> {
    lines: Vec<Element<'a, Message, Theme, Renderer>>,
    mode: BoxDecorationBreak,
    padding: [f32; 4],       // [top, right, bottom, left]
    border_widths: [f32; 4], // [top, right, bottom, left]
    border_color: Color,
    border_radius: [f32; 4], // [tl, tr, br, bl]
    background: Option<Color>,
    shadow: Shadow,
    line_height: f32,
    content_height: f32,
    text_align: TextAlign,
    width: Length,
}

impl<'a, Message, Theme, Renderer> IssBoxDecoration<'a, Message, Theme, Renderer> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        lines: Vec<Element<'a, Message, Theme, Renderer>>,
        mode: BoxDecorationBreak,
        padding: [f32; 4],
        border_widths: [f32; 4],
        border_color: Color,
        border_radius: [f32; 4],
        background: Option<Color>,
        shadow: Shadow,
        line_height: f32,
        content_height: f32,
        text_align: TextAlign,
        width: Length,
    ) -> Self {
        Self {
            lines,
            mode,
            padding,
            border_widths,
            border_color,
            border_radius,
            background,
            shadow,
            line_height: line_height.max(1.0),
            content_height: content_height.max(1.0),
            text_align,
            width,
        }
    }

    /// Computes `(pad_left, pad_right, bw_left, bw_right, corner_radii)` for fragment `idx` of `total`.
    fn fragment_edges(&self, idx: usize, total: usize) -> (f32, f32, f32, f32, [f32; 4]) {
        let [_pt, pr, _pb, pl] = self.padding;
        let [_bt, br, _bb, bl] = self.border_widths;
        let [tl, tr, br_r, bl_r] = self.border_radius;

        if self.mode == BoxDecorationBreak::Clone || total <= 1 {
            return (pl, pr, bl, br, [tl, tr, br_r, bl_r]);
        }

        let is_first = idx == 0;
        let is_last = idx + 1 == total;
        let eff_pl = if is_first { pl } else { 0.0 };
        let eff_pr = if is_last { pr } else { 0.0 };
        let eff_bl = if is_first { bl } else { 0.0 };
        let eff_br = if is_last { br } else { 0.0 };
        let eff_rad = [
            if is_first { tl } else { 0.0 },
            if is_last { tr } else { 0.0 },
            if is_last { br_r } else { 0.0 },
            if is_first { bl_r } else { 0.0 },
        ];
        (eff_pl, eff_pr, eff_bl, eff_br, eff_rad)
    }

    fn draw_fragment_box(
        &self,
        renderer: &mut Renderer,
        bounds: Rectangle,
        bw: [f32; 4],
        radius: [f32; 4],
        viewport: &Rectangle,
    ) where
        Renderer: iced::advanced::Renderer,
    {
        if bounds.width <= 0.0 || bounds.height <= 0.0 {
            return;
        }
        let [bt, br, bb, bl] = bw;
        let uniform = (bt - br).abs() < 1e-4 && (br - bb).abs() < 1e-4 && (bb - bl).abs() < 1e-4;
        let has_shadow = self.shadow.color.a > 0.0;

        if uniform {
            if self.background.is_some() || (bt > 0.0 && self.border_color.a > 0.0) || has_shadow {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds,
                        border: Border {
                            color: if bt > 0.0 {
                                self.border_color
                            } else {
                                Color::TRANSPARENT
                            },
                            width: bt,
                            radius: corners_to_radius(radius),
                        },
                        shadow: self.shadow,
                    },
                    self.background
                        .map(Background::Color)
                        .unwrap_or(Background::Color(Color::TRANSPARENT)),
                );
            }
            return;
        }

        // Non-uniform borders (e.g. `box-decoration-slice` with `border`):
        // 1. Paint background + shadow in the base layer so it always sits behind text.
        if self.background.is_some() || has_shadow {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: corners_to_radius(radius),
                    },
                    shadow: self.shadow,
                },
                self.background
                    .map(Background::Color)
                    .unwrap_or(Background::Color(Color::TRANSPARENT)),
            );
        }

        if self.border_color.a <= 0.0 {
            return;
        }

        // 2. Paint transparent-interior border clipped to `bounds`, expanding absent sides
        // outward so present sides and rounded corner arcs draw as one unbroken border path
        // without ever dimming the interior text.
        let max_bw = bt.max(br).max(bb).max(bl);
        let all_present_equal = [bt, br, bb, bl]
            .iter()
            .filter(|&&w| w > 0.0)
            .all(|&w| (w - max_bw).abs() < 1e-4);

        if all_present_equal && max_bw > 0.0 {
            let pad_l = if bl <= 0.0 { max_bw } else { 0.0 };
            let pad_r = if br <= 0.0 { max_bw } else { 0.0 };
            let pad_t = if bt <= 0.0 { max_bw } else { 0.0 };
            let pad_b = if bb <= 0.0 { max_bw } else { 0.0 };
            let expanded = Rectangle {
                x: bounds.x - pad_l,
                y: bounds.y - pad_t,
                width: bounds.width + pad_l + pad_r,
                height: bounds.height + pad_t + pad_b,
            };
            if let Some(clip) = bounds.intersection(viewport) {
                renderer.with_layer(clip, |renderer| {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: expanded,
                            border: Border {
                                color: self.border_color,
                                width: max_bw,
                                radius: corners_to_radius(radius),
                            },
                            shadow: Shadow::default(),
                        },
                        Background::Color(Color::TRANSPARENT),
                    );
                });
            }
            return;
        }

        if bt > 0.0 {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        x: bounds.x,
                        y: bounds.y,
                        width: bounds.width,
                        height: bt,
                    },
                    border: Border::default(),
                    shadow: Shadow::default(),
                },
                Background::Color(self.border_color),
            );
        }
        if bb > 0.0 {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        x: bounds.x,
                        y: bounds.y + bounds.height - bb,
                        width: bounds.width,
                        height: bb,
                    },
                    border: Border::default(),
                    shadow: Shadow::default(),
                },
                Background::Color(self.border_color),
            );
        }
        if bl > 0.0 {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        x: bounds.x,
                        y: bounds.y + bt,
                        width: bl,
                        height: (bounds.height - bt - bb).max(0.0),
                    },
                    border: Border::default(),
                    shadow: Shadow::default(),
                },
                Background::Color(self.border_color),
            );
        }
        if br > 0.0 {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        x: bounds.x + bounds.width - br,
                        y: bounds.y + bt,
                        width: br,
                        height: (bounds.height - bt - bb).max(0.0),
                    },
                    border: Border::default(),
                    shadow: Shadow::default(),
                },
                Background::Color(self.border_color),
            );
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssBoxDecoration<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn children(&self) -> Vec<Tree> {
        self.lines.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.lines);
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, Length::Shrink)
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let total = self.lines.len();
        if total == 0 {
            let size = limits.resolve(self.width, Length::Shrink, Size::ZERO);
            return layout::Node::new(size);
        }

        let loose = layout::Limits::new(Size::ZERO, Size::new(limits.max().width, self.line_height));
        let mut raw_nodes: Vec<layout::Node> = Vec::with_capacity(total);
        let mut frag_widths: Vec<f32> = Vec::with_capacity(total);
        let mut max_w: f32 = 0.0;

        for (i, line) in self.lines.iter().enumerate() {
            let node = line
                .as_widget()
                .layout(&mut tree.children[i], renderer, &loose);
            let (pl, pr, bl, br, _) = self.fragment_edges(i, total);
            let fw = bl + pl + node.size().width + pr + br;
            max_w = max_w.max(fw);
            frag_widths.push(fw);
            raw_nodes.push(node);
        }

        let total_h = (total as f32) * self.line_height;
        let resolved = limits.resolve(self.width, Length::Shrink, Size::new(max_w, total_h));

        let mut positioned: Vec<layout::Node> = Vec::with_capacity(total);
        for (i, node) in raw_nodes.into_iter().enumerate() {
            let (pl, _pr, bl, _br, _) = self.fragment_edges(i, total);
            let fw = frag_widths[i];
            let box_x = match self.text_align {
                TextAlign::Left => 0.0,
                TextAlign::Center => ((resolved.width - fw) * 0.5).round().max(0.0),
                TextAlign::Right => (resolved.width - fw).round().max(0.0),
            };
            let y = (i as f32) * self.line_height;
            positioned.push(node.move_to(Point::new(box_x + bl + pl, y)));
        }

        layout::Node::with_children(resolved, positioned)
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        for ((child, child_tree), child_layout) in self
            .lines
            .iter()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            child
                .as_widget()
                .operate(child_tree, child_layout, renderer, operation);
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
        for ((child, child_tree), child_layout) in self
            .lines
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            let status = child.as_widget_mut().on_event(
                child_tree,
                event.clone(),
                child_layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
            if status == event::Status::Captured {
                return status;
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
        let total = self.lines.len();
        let [pt, _pr, pb, _pl] = self.padding;
        let [bt, _br, bb, _bl] = self.border_widths;
        let deco_h = self.content_height + pt + pb + bt + bb;
        let content_offset_y = ((self.line_height - self.content_height) * 0.5).floor();
        let deco_offset_y = content_offset_y - pt - bt;

        for (i, ((child, child_tree), child_layout)) in self
            .lines
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .enumerate()
        {
            let (pl, pr, bl, br, rad) = self.fragment_edges(i, total);
            let tb = child_layout.bounds();
            let frag_bounds = Rectangle {
                x: (tb.x - bl - pl).round(),
                y: (tb.y + deco_offset_y).round(),
                width: (bl + pl + tb.width + pr + br).round(),
                height: deco_h.round(),
            };
            self.draw_fragment_box(renderer, frag_bounds, [bt, br, bb, bl], rad, viewport);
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
            .lines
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
        layout: Layout<'_>,
        renderer: &Renderer,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        overlay::from_children(&mut self.lines, tree, layout, renderer, translation)
    }
}

impl<'a, Message, Theme, Renderer> From<IssBoxDecoration<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(deco: IssBoxDecoration<'a, Message, Theme, Renderer>) -> Self {
        Element::new(deco)
    }
}
