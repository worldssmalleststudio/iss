//! Milestone 5 layout widgets for ISS:
//! - [`IssHidden`] (`display: none` / `hidden`)
//! - [`IssVisibility`] (`visible`, `invisible`, `collapse`)
//! - [`IssScrollable`] (`overscroll-behavior` wheel-event scroll-chaining guard)
//! - [`IssFloatMeta`] + [`IssFloatFlow`] (`float-*`, `clear-*` CSS float formatting context)
//! - [`IssImage`] (`object-fit`, `object-position` replaced-media image rendering)

use iced::advanced::image as iced_image;
use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::{
    event, mouse, Element, Event, Length, Point, Rectangle, Size, Vector,
};

use iss_core::{Clear, Float, ObjectFit, ObjectPosition, OverscrollBehavior, Visibility};

/// Marker tag for [`IssHidden`] so layout containers (`row_tw`, `col_tw`, `grid_tw`,
/// `columns_tw`, `flow_tw`, `stack_tw`) can omit `display: none` children from gaps and dividers.
#[derive(Debug, Clone, Copy)]
pub(crate) struct HiddenTag;

/// Returns whether `element` represents a `display: none` (`hidden`) widget.
#[inline]
pub(crate) fn is_hidden_element<Message, Theme, Renderer>(
    element: &Element<'_, Message, Theme, Renderer>,
) -> bool
where
    Renderer: iced::advanced::Renderer,
{
    element.as_widget().tag() == tree::Tag::of::<HiddenTag>()
}

/// Zero-size non-drawn widget matching CSS `display: none` (`hidden`).
pub struct IssHidden;

impl IssHidden {
    pub const fn new() -> Self {
        Self
    }
}

impl Default for IssHidden {
    fn default() -> Self {
        Self::new()
    }
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer> for IssHidden
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<HiddenTag>()
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(0.0), Length::Fixed(0.0))
    }

    fn layout(
        &self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        _limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(Size::ZERO)
    }

    fn draw(
        &self,
        _tree: &Tree,
        _renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
    }
}

impl<'a, Message, Theme, Renderer> From<IssHidden> for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(hidden: IssHidden) -> Self {
        Element::new(hidden)
    }
}

/// CSS `visibility` wrapper (`visible`, `invisible`, `collapse`).
///
/// - `Visibility::Visible`: normal layout, paint, and events.
/// - `Visibility::Hidden` (`invisible`): runs full `layout()` to preserve exact box dimensions
///   in flex/grid/stack/flow while skipping `draw()` and pointer interactions.
/// - `Visibility::Collapse` (`collapse`): collapses laid-out size to zero and skips paint/events.
pub struct IssVisibility<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    visibility: Visibility,
}

impl<'a, Message, Theme, Renderer> IssVisibility<'a, Message, Theme, Renderer> {
    pub fn new(
        content: impl Into<Element<'a, Message, Theme, Renderer>>,
        visibility: Visibility,
    ) -> Self {
        Self {
            content: content.into(),
            visibility,
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssVisibility<'a, Message, Theme, Renderer>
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
        match self.visibility {
            Visibility::Collapse => Size::new(Length::Fixed(0.0), Length::Fixed(0.0)),
            Visibility::Visible | Visibility::Hidden => self.content.as_widget().size(),
        }
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        match self.visibility {
            Visibility::Collapse => layout::Node::new(Size::ZERO),
            Visibility::Visible | Visibility::Hidden => {
                self.content.as_widget().layout(tree, renderer, limits)
            }
        }
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        if self.visibility == Visibility::Visible {
            self.content
                .as_widget()
                .operate(tree, layout, renderer, operation);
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
        if self.visibility == Visibility::Visible {
            self.content.as_widget_mut().on_event(
                tree, event, layout, cursor, renderer, clipboard, shell, viewport,
            )
        } else {
            event::Status::Ignored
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
        if self.visibility == Visibility::Visible {
            self.content
                .as_widget()
                .draw(tree, renderer, theme, style, layout, cursor, viewport);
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
        if self.visibility == Visibility::Visible {
            self.content
                .as_widget()
                .mouse_interaction(tree, layout, cursor, viewport, renderer)
        } else {
            mouse::Interaction::None
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        if self.visibility == Visibility::Visible {
            self.content
                .as_widget_mut()
                .overlay(tree, layout, renderer, translation)
        } else {
            None
        }
    }
}

impl<'a, Message, Theme, Renderer> From<IssVisibility<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(vis: IssVisibility<'a, Message, Theme, Renderer>) -> Self {
        Element::new(vis)
    }
}

/// Scrollable wrapper enforcing CSS `overscroll-behavior` (`contain` / `none`) wheel-event
/// scroll-chaining guards so boundary scrolls do not leak to outer scroll containers.
pub struct IssScrollable<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    overscroll_x: Option<OverscrollBehavior>,
    overscroll_y: Option<OverscrollBehavior>,
}

impl<'a, Message, Theme, Renderer> IssScrollable<'a, Message, Theme, Renderer> {
    pub fn new(
        content: impl Into<Element<'a, Message, Theme, Renderer>>,
        overscroll_x: Option<OverscrollBehavior>,
        overscroll_y: Option<OverscrollBehavior>,
    ) -> Self {
        Self {
            content: content.into(),
            overscroll_x,
            overscroll_y,
        }
    }

    #[inline]
    fn blocks_chaining(behavior: Option<OverscrollBehavior>) -> bool {
        matches!(
            behavior,
            Some(OverscrollBehavior::Contain | OverscrollBehavior::None)
        )
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssScrollable<'a, Message, Theme, Renderer>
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
        self.content.as_widget().size()
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content.as_widget().layout(tree, renderer, limits)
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
        let wheel_delta = match &event {
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => Some(*delta),
            _ => None,
        };
        let status = self.content.as_widget_mut().on_event(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
        if status == event::Status::Captured {
            return status;
        }
        if let Some(delta) = wheel_delta {
            if cursor.is_over(layout.bounds()) {
                let (dx, dy) = match delta {
                    mouse::ScrollDelta::Lines { x, y } | mouse::ScrollDelta::Pixels { x, y } => {
                        (x, y)
                    }
                };
                if (dx.abs() > 0.0 && Self::blocks_chaining(self.overscroll_x))
                    || (dy.abs() > 0.0 && Self::blocks_chaining(self.overscroll_y))
                {
                    return event::Status::Captured;
                }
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

impl<'a, Message, Theme, Renderer> From<IssScrollable<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(sc: IssScrollable<'a, Message, Theme, Renderer>) -> Self {
        Element::new(sc)
    }
}

/// Tree metadata state attaching `float-*` and `clear-*` info for [`IssFloatFlow`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct FloatMetaState {
    pub(crate) float: Option<Float>,
    pub(crate) clear: Option<Clear>,
}

/// Metadata wrapper propagating `float-*` / `clear-*` onto a child inside [`IssFloatFlow`].
pub(crate) struct IssFloatMeta<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    meta: FloatMetaState,
}

impl<'a, Message, Theme, Renderer> IssFloatMeta<'a, Message, Theme, Renderer> {
    pub(crate) fn new(
        content: Element<'a, Message, Theme, Renderer>,
        float: Option<Float>,
        clear: Option<Clear>,
    ) -> Self {
        Self {
            content,
            meta: FloatMetaState { float, clear },
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssFloatMeta<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<FloatMetaState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(self.meta)
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        *tree.state.downcast_mut::<FloatMetaState>() = self.meta;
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

impl<'a, Message, Theme, Renderer> From<IssFloatMeta<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(meta: IssFloatMeta<'a, Message, Theme, Renderer>) -> Self {
        Element::new(meta)
    }
}

/// CSS Float/Clear Block Formatting Context container (`flow_tw`).
///
/// Places `float-left`/`float-start` children flush against the left available edge,
/// `float-right`/`float-end` children flush against the right available edge, non-cleared
/// block children in the remaining horizontal space between active floats (wrapping below
/// if wider than remaining width), and `clear-left`/`clear-right`/`clear-both` blocks
/// strictly below active floats on the cleared side(s).
pub struct IssFloatFlow<'a, Message, Theme, Renderer> {
    children: Vec<Element<'a, Message, Theme, Renderer>>,
    width: Length,
    height: Length,
}

impl<'a, Message, Theme, Renderer> IssFloatFlow<'a, Message, Theme, Renderer> {
    pub fn new(
        children: Vec<Element<'a, Message, Theme, Renderer>>,
        width: Length,
        height: Length,
    ) -> Self {
        Self {
            children,
            width,
            height,
        }
    }
}

fn find_float_meta(tree: &Tree) -> FloatMetaState {
    let float_tag = tree::Tag::of::<FloatMetaState>();
    if tree.tag == float_tag {
        return *tree.state.downcast_ref::<FloatMetaState>();
    }
    if tree.children.len() == 1 && tree.children[0].tag == float_tag {
        return *tree.children[0].state.downcast_ref::<FloatMetaState>();
    }
    FloatMetaState {
        float: None,
        clear: None,
    }
}

fn active_band_edges(
    left_floats: &[Rectangle],
    right_floats: &[Rectangle],
    container_w: f32,
    y: f32,
    h: f32,
) -> (f32, f32, bool) {
    let y_end = y + h.max(0.001);
    let mut lx: f32 = 0.0;
    let mut rx: f32 = container_w;
    let mut has_any = false;
    for r in left_floats {
        if r.y < y_end && r.y + r.height > y + 1e-4 {
            lx = lx.max(r.x + r.width);
            has_any = true;
        }
    }
    for r in right_floats {
        if r.y < y_end && r.y + r.height > y + 1e-4 {
            rx = rx.min(r.x);
            has_any = true;
        }
    }
    (lx, rx, has_any)
}

fn next_float_bottom_after(left_floats: &[Rectangle], right_floats: &[Rectangle], y: f32) -> Option<f32> {
    let mut next: Option<f32> = None;
    for r in left_floats.iter().chain(right_floats.iter()) {
        let bottom = r.y + r.height;
        if bottom > y + 1e-4 {
            next = Some(match next {
                Some(cur) => cur.min(bottom),
                None => bottom,
            });
        }
    }
    next
}

fn apply_clear_y(
    clear: Option<Clear>,
    cur_y: f32,
    left_floats: &[Rectangle],
    right_floats: &[Rectangle],
) -> f32 {
    let mut y = cur_y;
    match clear {
        Some(Clear::Left | Clear::Start) => {
            for r in left_floats {
                y = y.max(r.y + r.height);
            }
        }
        Some(Clear::Right | Clear::End) => {
            for r in right_floats {
                y = y.max(r.y + r.height);
            }
        }
        Some(Clear::Both) => {
            for r in left_floats.iter().chain(right_floats.iter()) {
                y = y.max(r.y + r.height);
            }
        }
        Some(Clear::None) | None => {}
    }
    y
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssFloatFlow<'a, Message, Theme, Renderer>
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
        let container_w = if limits.max().width.is_finite() {
            limits.max().width
        } else {
            limits.min().width
        };

        let mut left_floats: Vec<Rectangle> = Vec::new();
        let mut right_floats: Vec<Rectangle> = Vec::new();
        let mut nodes: Vec<layout::Node> = Vec::with_capacity(self.children.len());
        let mut cursor_y: f32 = 0.0;
        let mut float_top_floor: f32 = 0.0;

        for (i, child) in self.children.iter().enumerate() {
            let meta = find_float_meta(&tree.children[i]);
            let cleared_y = apply_clear_y(meta.clear, cursor_y, &left_floats, &right_floats);

            match meta.float {
                Some(Float::Left | Float::Start) => {
                    let loose = layout::Limits::new(Size::ZERO, Size::new(container_w, f32::INFINITY));
                    let node = child
                        .as_widget()
                        .layout(&mut tree.children[i], renderer, &loose);
                    let sz = node.size();
                    let mut y = cleared_y.max(float_top_floor);
                    let placed_x = loop {
                        let (lx, rx, has_any) =
                            active_band_edges(&left_floats, &right_floats, container_w, y, sz.height);
                        if !has_any || lx + sz.width <= rx + 0.5 {
                            break lx;
                        }
                        if let Some(ny) = next_float_bottom_after(&left_floats, &right_floats, y) {
                            y = ny;
                        } else {
                            break lx;
                        }
                    };
                    float_top_floor = float_top_floor.max(y);
                    left_floats.push(Rectangle {
                        x: placed_x,
                        y,
                        width: sz.width,
                        height: sz.height,
                    });
                    nodes.push(node.move_to(Point::new(placed_x.round(), y.round())));
                }
                Some(Float::Right | Float::End) => {
                    let loose = layout::Limits::new(Size::ZERO, Size::new(container_w, f32::INFINITY));
                    let node = child
                        .as_widget()
                        .layout(&mut tree.children[i], renderer, &loose);
                    let sz = node.size();
                    let mut y = cleared_y.max(float_top_floor);
                    let placed_x = loop {
                        let (lx, rx, has_any) =
                            active_band_edges(&left_floats, &right_floats, container_w, y, sz.height);
                        if !has_any || lx + sz.width <= rx + 0.5 {
                            break (rx - sz.width).max(0.0);
                        }
                        if let Some(ny) = next_float_bottom_after(&left_floats, &right_floats, y) {
                            y = ny;
                        } else {
                            break (rx - sz.width).max(0.0);
                        }
                    };
                    float_top_floor = float_top_floor.max(y);
                    right_floats.push(Rectangle {
                        x: placed_x,
                        y,
                        width: sz.width,
                        height: sz.height,
                    });
                    nodes.push(node.move_to(Point::new(placed_x.round(), y.round())));
                }
                Some(Float::None) | None => {
                    let hint = child.as_widget().size();
                    let mut y = cleared_y;
                    let (placed_x, final_node) = loop {
                        let (lx, rx, has_any) =
                            active_band_edges(&left_floats, &right_floats, container_w, y, 1.0);
                        let avail_w = (rx - lx).max(0.0);
                        let min_w = if hint.width.is_fill() { avail_w } else { 0.0 };
                        let child_limits = layout::Limits::new(
                            Size::new(min_w, 0.0),
                            Size::new(avail_w, f32::INFINITY),
                        );
                        let node = child.as_widget().layout(
                            &mut tree.children[i],
                            renderer,
                            &child_limits,
                        );
                        let sz = node.size();
                        if !has_any || sz.width <= avail_w + 0.5 {
                            break (lx, node);
                        }
                        if let Some(ny) = next_float_bottom_after(&left_floats, &right_floats, y) {
                            y = ny;
                        } else {
                            break (lx, node);
                        }
                    };
                    let ch = final_node.size().height;
                    nodes.push(final_node.move_to(Point::new(placed_x.round(), y.round())));
                    cursor_y = y + ch;
                    float_top_floor = float_top_floor.max(cursor_y);
                }
            }
        }

        let mut total_h = cursor_y;
        for r in left_floats.iter().chain(right_floats.iter()) {
            total_h = total_h.max(r.y + r.height);
        }

        let resolved = limits.resolve(self.width, self.height, Size::new(container_w, total_h));
        layout::Node::with_children(resolved, nodes)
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

impl<'a, Message, Theme, Renderer> From<IssFloatFlow<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(flow: IssFloatFlow<'a, Message, Theme, Renderer>) -> Self {
        Element::new(flow)
    }
}

/// Replaced-media raster image widget implementing exact CSS `object-fit` (`contain`, `cover`,
/// `fill`, `none`, `scale-down`) and `object-position` (`top-left`..`bottom-right`) math
/// clipped cleanly to its content bounds.
pub struct IssImage {
    handle: iced_image::Handle,
    object_fit: ObjectFit,
    object_position: ObjectPosition,
    opacity: f32,
    width: Length,
    height: Length,
}

impl IssImage {
    pub fn new(
        handle: iced_image::Handle,
        object_fit: ObjectFit,
        object_position: ObjectPosition,
        opacity: f32,
        width: Length,
        height: Length,
    ) -> Self {
        Self {
            handle,
            object_fit,
            object_position,
            opacity: opacity.clamp(0.0, 1.0),
            width,
            height,
        }
    }

    /// Computes exact CSS `object-fit` + `object-position` drawing rectangle inside `bounds`.
    pub fn compute_draw_rect(
        bounds: Rectangle,
        img_w: f32,
        img_h: f32,
        fit: ObjectFit,
        pos: ObjectPosition,
    ) -> Rectangle {
        if img_w <= 0.0 || img_h <= 0.0 || bounds.width <= 0.0 || bounds.height <= 0.0 {
            return Rectangle::with_size(Size::ZERO);
        }
        let bw = bounds.width;
        let bh = bounds.height;
        let (draw_w, draw_h) = match fit {
            ObjectFit::Fill => (bw, bh),
            ObjectFit::Contain => {
                let scale = (bw / img_w).min(bh / img_h);
                (img_w * scale, img_h * scale)
            }
            ObjectFit::Cover => {
                let scale = (bw / img_w).max(bh / img_h);
                (img_w * scale, img_h * scale)
            }
            ObjectFit::None => (img_w, img_h),
            ObjectFit::ScaleDown => {
                let scale = (bw / img_w).min(bh / img_h).min(1.0);
                (img_w * scale, img_h * scale)
            }
        };
        let (ax, ay) = pos.alignment();
        let draw_x = bounds.x + (bw - draw_w) * ax;
        let draw_y = bounds.y + (bh - draw_h) * ay;
        Rectangle {
            x: draw_x,
            y: draw_y,
            width: draw_w,
            height: draw_h,
        }
    }
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer> for IssImage
where
    Renderer: iced_image::Renderer<Handle = iced_image::Handle>,
{
    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(
        &self,
        _tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let natural = renderer.measure_image(&self.handle);
        let intrinsic = Size::new(natural.width as f32, natural.height as f32);
        let resolved = limits.resolve(self.width, self.height, intrinsic);
        layout::Node::new(resolved)
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        if bounds.width <= 0.0 || bounds.height <= 0.0 {
            return;
        }
        let natural = renderer.measure_image(&self.handle);
        if natural.width == 0 || natural.height == 0 {
            return;
        }
        let draw_rect = Self::compute_draw_rect(
            bounds,
            natural.width as f32,
            natural.height as f32,
            self.object_fit,
            self.object_position,
        );
        if draw_rect.width <= 0.0 || draw_rect.height <= 0.0 {
            return;
        }
        let img = iced_image::Image::new(self.handle.clone())
            .opacity(self.opacity)
            .filter_method(iced_image::FilterMethod::Linear);

        if let Some(clip) = bounds.intersection(viewport) {
            renderer.with_layer(clip, |renderer| {
                renderer.draw_image(img, draw_rect);
            });
        }
    }
}

impl<'a, Message, Theme, Renderer> From<IssImage> for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced_image::Renderer<Handle = iced_image::Handle> + 'a,
{
    fn from(image: IssImage) -> Self {
        Element::new(image)
    }
}
