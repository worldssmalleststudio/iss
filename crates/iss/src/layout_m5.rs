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
    mouse, Element, Event, Length, Point, Rectangle, Size, Vector,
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
        &mut self,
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
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        match self.visibility {
            Visibility::Collapse => layout::Node::new(Size::ZERO),
            Visibility::Visible | Visibility::Hidden => {
                self.content.as_widget_mut().layout(tree, renderer, limits)
            }
        }
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        if self.visibility == Visibility::Visible {
            operation.traverse(&mut |operation| {
                self.content
                    .as_widget_mut()
                    .operate(tree, layout, renderer, operation);
            });
        }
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
        if self.visibility == Visibility::Visible {
            self.content.as_widget_mut().update(
                tree, event, layout, cursor, renderer, clipboard, shell, viewport,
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
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        if self.visibility == Visibility::Visible {
            self.content
                .as_widget_mut()
                .overlay(tree, layout, renderer, viewport, translation)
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
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content.as_widget_mut().layout(tree, renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.traverse(&mut |operation| {
            self.content
                .as_widget_mut()
                .operate(tree, layout, renderer, operation);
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
        let wheel_delta = match event {
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => Some(*delta),
            _ => None,
        };
        self.content.as_widget_mut().update(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
        if shell.is_event_captured() {
            return;
        }
        if let Some(delta) = wheel_delta
            && cursor.is_over(layout.bounds()) {
                let (dx, dy) = match delta {
                    mouse::ScrollDelta::Lines { x, y } | mouse::ScrollDelta::Pixels { x, y } => {
                        (x, y)
                    }
                };
                if (dx.abs() > 0.0 && Self::blocks_chaining(self.overscroll_x))
                    || (dy.abs() > 0.0 && Self::blocks_chaining(self.overscroll_y))
                {
                    shell.capture_event();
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
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content
            .as_widget_mut()
            .overlay(tree, layout, renderer, viewport, translation)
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

use crate::decorators::{has_active_rounded_clip, ChildClampRadiusGuard};
use crate::iss_box::read_iss_item_meta;

/// Tree metadata state attaching `float-*`, `clear-*`, BFC, margin, and `shape-outside` info
/// for [`IssFloatFlow`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct FloatMetaState {
    pub(crate) float: Option<Float>,
    pub(crate) clear: Option<Clear>,
    pub(crate) establishes_bfc: bool,
    pub(crate) is_inline_level: bool,
    pub(crate) has_explicit_width: bool,
    pub(crate) margin_top: f32,
    pub(crate) margin_right: f32,
    pub(crate) margin_bottom: f32,
    pub(crate) margin_left: f32,
    pub(crate) shape_outside: iss_core::ShapeOutside,
}

impl Default for FloatMetaState {
    fn default() -> Self {
        Self {
            float: None,
            clear: None,
            establishes_bfc: false,
            is_inline_level: false,
            has_explicit_width: false,
            margin_top: 0.0,
            margin_right: 0.0,
            margin_bottom: 0.0,
            margin_left: 0.0,
            shape_outside: iss_core::ShapeOutside::None,
        }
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
    let from_meta = |m: crate::iss_box::IssItemMeta| FloatMetaState {
        float: m.float,
        clear: m.clear,
        establishes_bfc: m.establishes_bfc,
        is_inline_level: m.is_inline_level,
        has_explicit_width: m.flex_grid.has_explicit_width,
        margin_top: m.margin_top,
        margin_right: m.margin_right,
        margin_bottom: m.margin_bottom,
        margin_left: m.margin_left,
        shape_outside: m.shape_outside,
    };
    if let Some(m) = read_iss_item_meta(tree) {
        return from_meta(m);
    }
    if tree.children.len() == 1
        && let Some(m) = read_iss_item_meta(&tree.children[0])
    {
        return from_meta(m);
    }
    FloatMetaState::default()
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
    is_rtl: bool,
    cur_y: f32,
    left_floats: &[Rectangle],
    right_floats: &[Rectangle],
) -> f32 {
    let mut y = cur_y;
    let resolved = match clear {
        Some(Clear::Start) => Some(if is_rtl { Clear::Right } else { Clear::Left }),
        Some(Clear::End) => Some(if is_rtl { Clear::Left } else { Clear::Right }),
        other => other,
    };
    match resolved {
        Some(Clear::Left) => {
            for r in left_floats {
                y = y.max(r.y + r.height);
            }
        }
        Some(Clear::Right) => {
            for r in right_floats {
                y = y.max(r.y + r.height);
            }
        }
        Some(Clear::Both) => {
            for r in left_floats.iter().chain(right_floats.iter()) {
                y = y.max(r.y + r.height);
            }
        }
        Some(Clear::None | Clear::Start | Clear::End) | None => {}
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
        &mut self,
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
        let mut float_exclusions: Vec<crate::frame_context::FloatExclusion> = Vec::new();
        let mut nodes: Vec<layout::Node> = Vec::with_capacity(self.children.len());
        let mut cursor_y: f32 = 0.0;
        let mut float_top_floor: f32 = 0.0;

        let is_rtl = crate::selector_ctx::is_current_direction_rtl();
        for (i, child) in self.children.iter_mut().enumerate() {
            let meta = find_float_meta(&tree.children[i]);
            let cleared_y = apply_clear_y(meta.clear, is_rtl, cursor_y, &left_floats, &right_floats);
            let effective_float = match meta.float {
                Some(Float::Start) => Some(if is_rtl { Float::Right } else { Float::Left }),
                Some(Float::End) => Some(if is_rtl { Float::Left } else { Float::Right }),
                other => other,
            };

            match effective_float {
                Some(Float::Left) => {
                    let loose = layout::Limits::new(Size::ZERO, Size::new(container_w, f32::INFINITY));
                    let node = child
                        .as_widget_mut()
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
                    let rect = Rectangle {
                        x: placed_x,
                        y,
                        width: sz.width,
                        height: sz.height,
                    };
                    let border_rect = Rectangle {
                        x: placed_x + meta.margin_left,
                        y: y + meta.margin_top,
                        width: (sz.width - meta.margin_left - meta.margin_right).max(0.0),
                        height: (sz.height - meta.margin_top - meta.margin_bottom).max(0.0),
                    };
                    left_floats.push(rect);
                    float_exclusions.push(crate::frame_context::FloatExclusion {
                        is_right: false,
                        rect,
                        border_rect,
                        shape: meta.shape_outside,
                    });
                    nodes.push(node.move_to(Point::new(placed_x.round(), y.round())));
                }
                Some(Float::Right) => {
                    let loose = layout::Limits::new(Size::ZERO, Size::new(container_w, f32::INFINITY));
                    let node = child
                        .as_widget_mut()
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
                    let rect = Rectangle {
                        x: placed_x,
                        y,
                        width: sz.width,
                        height: sz.height,
                    };
                    let border_rect = Rectangle {
                        x: placed_x + meta.margin_left,
                        y: y + meta.margin_top,
                        width: (sz.width - meta.margin_left - meta.margin_right).max(0.0),
                        height: (sz.height - meta.margin_top - meta.margin_bottom).max(0.0),
                    };
                    right_floats.push(rect);
                    float_exclusions.push(crate::frame_context::FloatExclusion {
                        is_right: true,
                        rect,
                        border_rect,
                        shape: meta.shape_outside,
                    });
                    nodes.push(node.move_to(Point::new(placed_x.round(), y.round())));
                }
                Some(Float::None | Float::Start | Float::End) | None => {
                    let hint = child.as_widget().size();
                    // CSS 2.2 Section 9.5.2 clearance margin absorption: when clearance moves an
                    // element below preceding floats (`cleared_y > cursor_y`), its border top sits
                    // at `max(cleared_y, cursor_y + mt)`, absorbing `mt` into the clearance gap.
                    let eff_y = if cleared_y > cursor_y + 1e-4 {
                        (cleared_y - meta.margin_top).max(cursor_y)
                    } else {
                        cleared_y
                    };
                    let fill_block_auto = !meta.is_inline_level
                        && !meta.has_explicit_width
                        && !matches!(hint.width, Length::Fixed(_));

                    if !meta.establishes_bfc {
                        // Non-BFC normal-flow block or inline text: stretches full container width
                        // behind active floats while forwarding scoped `FloatExclusionList` to
                        // inner line-by-line text shaping!
                        let shifted = crate::frame_context::FloatExclusionList {
                            entries: float_exclusions.clone(),
                        }
                        .shifted(0.0, eff_y);
                        let _ex_guard = if shifted.is_empty() {
                            crate::frame_context::FloatExclusionGuard::none()
                        } else {
                            crate::frame_context::FloatExclusionGuard::push(shifted)
                        };
                        let min_w = if hint.width.is_fill() || fill_block_auto {
                            container_w
                        } else {
                            0.0
                        };
                        let child_limits = layout::Limits::new(
                            Size::new(min_w, 0.0),
                            Size::new(container_w, f32::INFINITY),
                        );
                        let node = child.as_widget_mut().layout(
                            &mut tree.children[i],
                            renderer,
                            &child_limits,
                        );
                        let ch = node.size().height;
                        nodes.push(node.move_to(Point::new(0.0, eff_y.round())));
                        cursor_y = eff_y + ch;
                        float_top_floor = float_top_floor.max(cursor_y);
                    } else {
                        // BFC block (`overflow-hidden`, `flow-root`, `flex`, `grid`, `table`):
                        // avoids floats horizontally inside `[lx..rx]` and drops below if needed.
                        // Query active floats at the border-box top (`y + meta.margin_top`) so
                        // CSS 2.2 §9.5.2 clearance margin absorption does not falsely collide with
                        // a cleared float inside the absorbed top margin region!
                        let mut y = eff_y;
                        let (placed_x, final_node) = loop {
                            let border_y = y + meta.margin_top;
                            let (lx, rx, has_any) = active_band_edges(
                                &left_floats,
                                &right_floats,
                                container_w,
                                border_y,
                                1.0,
                            );
                            let avail_w = (rx - lx).max(0.0);
                            let min_w = if hint.width.is_fill() || fill_block_auto {
                                avail_w
                            } else {
                                0.0
                            };
                            let child_limits = layout::Limits::new(
                                Size::new(min_w, 0.0),
                                Size::new(avail_w, f32::INFINITY),
                            );
                            let node = child.as_widget_mut().layout(
                                &mut tree.children[i],
                                renderer,
                                &child_limits,
                            );
                            let sz = node.size();
                            if !has_any || sz.width <= avail_w + 0.5 {
                                break (lx, node);
                            }
                            if let Some(ny) =
                                next_float_bottom_after(&left_floats, &right_floats, border_y)
                            {
                                y = (ny - meta.margin_top).max(y);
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
        }

        let mut total_h = cursor_y;
        for r in left_floats.iter().chain(right_floats.iter()) {
            total_h = total_h.max(r.y + r.height);
        }

        let resolved = limits.resolve(self.width, self.height, Size::new(container_w, total_h));
        layout::Node::with_children(resolved, nodes)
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
        let child_layouts: Vec<Layout<'_>> = layout.children().collect();
        // CSS 2.2 Appendix E painting order: paint normal-flow non-floated children first (step 4),
        // then floated boxes in their own layer on top (step 5) so non-BFC block backgrounds extend
        // cleanly behind floats without bleeding over float surfaces.
        let draw_pass = |r: &mut Renderer, draw_floats: bool| {
            for ((child, child_tree), &child_layout) in self
                .children
                .iter()
                .zip(&tree.children)
                .zip(&child_layouts)
            {
                let meta = find_float_meta(child_tree);
                let is_float = matches!(
                    meta.float,
                    Some(Float::Left | Float::Right | Float::Start | Float::End)
                );
                if is_float != draw_floats {
                    continue;
                }
                let _r = if clip_active {
                    Some(ChildClampRadiusGuard::set_for_bounds(child_layout.bounds()))
                } else {
                    None
                };
                child.as_widget().draw(
                    child_tree,
                    r,
                    theme,
                    style,
                    child_layout,
                    cursor,
                    viewport,
                );
            }
        };
        draw_pass(renderer, false);
        renderer.with_layer(*viewport, |r| {
            draw_pass(r, true);
        });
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
    border_radius: iss_core::AuthoredCorners,
    box_insets: [f32; 4],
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
            border_radius: iss_core::AuthoredCorners::ZERO,
            box_insets: [0.0; 4],
        }
    }

    /// Attaches authored per-corner radii clipped identically on both `wgpu` and `tiny-skia`.
    #[inline]
    pub fn with_border_radius(mut self, border_radius: iss_core::AuthoredCorners) -> Self {
        self.border_radius = border_radius;
        self
    }

    /// Attaches `[top, right, bottom, left]` border + padding insets so `border_radius` curves
    /// match the CSS padding/content box (`outer_radius.inset_edges(border + padding)`).
    #[inline]
    pub fn with_box_insets(mut self, box_insets: [f32; 4]) -> Self {
        self.box_insets = box_insets;
        self
    }

    /// Computes effective resolved per-corner radii for `bounds` by resolving authored radii
    /// against the outer box size, insetting by `border + padding`, combining with any enclosing
    /// `RoundedClipGuard` ancestor, and applying W3C 5.5 proportional overlap clamping.
    #[inline]
    pub fn effective_border_radius(&self, bounds: Rectangle) -> iss_core::ResolvedCorners {
        let [it, ir, ib, il] = self.box_insets;
        let outer_w = bounds.width + il + ir;
        let outer_h = bounds.height + it + ib;
        let own = self
            .border_radius
            .resolve(outer_w, outer_h)
            .inset_edges(it, ir, ib, il);
        let combined = crate::decorators::clamp_radii_to_clip_stack(bounds, own);
        combined.clamp_for_size(bounds.width, bounds.height)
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
        let (ox, oy) = pos.resolve(bw, bh, draw_w, draw_h);
        let draw_x = bounds.x + ox;
        let draw_y = bounds.y + oy;
        Rectangle {
            x: draw_x,
            y: draw_y,
            width: draw_w,
            height: draw_h,
        }
    }
}

struct IssImageTreeTag;

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer> for IssImage
where
    Renderer: iced_image::Renderer<Handle = iced_image::Handle> + 'static,
{
    fn tag(&self) -> iced::advanced::widget::tree::Tag {
        iced::advanced::widget::tree::Tag::of::<IssImageTreeTag>()
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let natural = renderer.measure_image(&self.handle).unwrap_or(Size::new(0, 0));
        let nat_w = natural.width as f32;
        let nat_h = natural.height as f32;
        let intrinsic = Size::new(nat_w, nat_h);
        if nat_w > 0.0 && nat_h > 0.0 {
            let nat_ratio = nat_w / nat_h;
            let min = limits.min();
            let max = limits.max();
            let tight_w = max.width.is_finite() && (max.width - min.width).abs() < 1e-3 && max.width > 0.0;
            let tight_h = max.height.is_finite() && (max.height - min.height).abs() < 1e-3 && max.height > 0.0;
            let def_w = matches!(self.width, Length::Fixed(_))
                || (!matches!(self.width, Length::Shrink) && max.width.is_finite())
                || tight_w;
            let def_h = matches!(self.height, Length::Fixed(_))
                || (!matches!(self.height, Length::Shrink) && max.height.is_finite())
                || tight_h;
            if def_w && !def_h {
                let rw = limits.resolve(self.width, Length::Shrink, intrinsic).width;
                let rh = (rw / nat_ratio).clamp(min.height, max.height);
                return layout::Node::new(Size::new(rw, rh));
            }
            if def_h && !def_w {
                let rh = limits.resolve(Length::Shrink, self.height, intrinsic).height;
                let rw = (rh * nat_ratio).clamp(min.width, max.width);
                return layout::Node::new(Size::new(rw, rh));
            }
            if !def_w && !def_h {
                let clamped_w = nat_w.clamp(min.width, max.width);
                let clamped_h = nat_h.clamp(min.height, max.height);
                if (clamped_w - nat_w).abs() > 0.5 && (clamped_h - nat_h).abs() <= 0.5 {
                    let rh = (clamped_w / nat_ratio).clamp(min.height, max.height);
                    return layout::Node::new(Size::new(clamped_w, rh));
                }
                if (clamped_h - nat_h).abs() > 0.5 && (clamped_w - nat_w).abs() <= 0.5 {
                    let rw = (clamped_h * nat_ratio).clamp(min.width, max.width);
                    return layout::Node::new(Size::new(rw, clamped_h));
                }
            }
        }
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
        let Some(natural) = renderer.measure_image(&self.handle) else {
            return;
        };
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
        let eff_r = self.effective_border_radius(bounds);
        let eff_opacity =
            (self.opacity * crate::effects::current_inherited_fallback_opacity()).clamp(0.0, 1.0);
        let mut img = iced_image::Image::new(self.handle.clone())
            .opacity(eff_opacity)
            .filter_method(iced_image::FilterMethod::Linear);
        img.border_radius = crate::decorators::corners_to_radius(eff_r);

        if let Some(clip) = bounds.intersection(viewport) {
            crate::backend::draw_object_fit_image(renderer, img, draw_rect, clip, bounds, eff_r);
        }
    }
}

impl<'a, Message, Theme, Renderer> From<IssImage> for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced_image::Renderer<Handle = iced_image::Handle> + 'static,
{
    fn from(image: IssImage) -> Self {
        Element::new(image)
    }
}
