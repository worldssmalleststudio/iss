//! Low-level zero-overhead Iced widget wrappers for CSS-exact clipping (`overflow-hidden`)
//! and zero-layout-shift outer rings (`ring`, `ring-1`, `ring-2`, `ring-<color>`).

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::border::{Border, Radius};
use iced::{event, mouse, Background, Color, Element, Event, Length, Rectangle, Shadow, Size, Vector};

/// Clips its child cleanly to its own bounds using `renderer.with_layer(...)` while allowing
/// fixed/shrink children to lay out at their natural CSS size before clipping (matching CSS `overflow: hidden`).
pub(crate) struct IssClip<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    clip_x: bool,
    clip_y: bool,
}

impl<'a, Message, Theme, Renderer> IssClip<'a, Message, Theme, Renderer> {
    pub(crate) fn new(
        content: Element<'a, Message, Theme, Renderer>,
        clip_x: bool,
        clip_y: bool,
    ) -> Self {
        Self {
            content,
            clip_x,
            clip_y,
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssClip<'a, Message, Theme, Renderer>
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
        let child_hint = self.content.as_widget().size();
        let max = limits.max();
        let min = limits.min();

        let child_max_w = if self.clip_x && !child_hint.width.is_fill() {
            f32::INFINITY
        } else {
            max.width
        };
        let child_max_h = if self.clip_y && !child_hint.height.is_fill() {
            f32::INFINITY
        } else {
            max.height
        };
        let child_min_w = if self.clip_x && !child_hint.width.is_fill() {
            0.0
        } else {
            min.width
        };
        let child_min_h = if self.clip_y && !child_hint.height.is_fill() {
            0.0
        } else {
            min.height
        };

        let child_limits = layout::Limits::new(
            Size::new(child_min_w, child_min_h),
            Size::new(child_max_w, child_max_h),
        );
        let child_node = self
            .content
            .as_widget()
            .layout(tree, renderer, &child_limits);

        let w = child_node.size().width.clamp(min.width, max.width);
        let h = child_node.size().height.clamp(min.height, max.height);

        layout::Node::with_children(Size::new(w, h), vec![child_node])
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content.as_widget().operate(
            tree,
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
        let clip_bounds = layout
            .bounds()
            .intersection(viewport)
            .unwrap_or_else(|| Rectangle::with_size(Size::ZERO));
        self.content.as_widget_mut().on_event(
            tree,
            event,
            layout.children().next().unwrap(),
            cursor,
            renderer,
            clipboard,
            shell,
            &clip_bounds,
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
        if let Some(clip_bounds) = layout.bounds().intersection(viewport) {
            renderer.with_layer(clip_bounds, |renderer| {
                self.content.as_widget().draw(
                    tree,
                    renderer,
                    theme,
                    style,
                    layout.children().next().unwrap(),
                    cursor,
                    &clip_bounds,
                );
            });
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
        let clip_bounds = layout
            .bounds()
            .intersection(viewport)
            .unwrap_or_else(|| Rectangle::with_size(Size::ZERO));
        self.content.as_widget().mouse_interaction(
            tree,
            layout.children().next().unwrap(),
            cursor,
            &clip_bounds,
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
            tree,
            layout.children().next().unwrap(),
            renderer,
            translation,
        )
    }
}

impl<'a, Message, Theme, Renderer> From<IssClip<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(clip: IssClip<'a, Message, Theme, Renderer>) -> Self {
        Element::new(clip)
    }
}

/// Draws a Tailwind CSS v4 outer ring (`box-shadow: 0 0 0 <w>px <color>`) strictly outside
/// the child's border box with concentric corner radius and **zero layout shift**.
pub(crate) struct IssRing<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    ring_width: f32,
    ring_color: Color,
    inner_radius: f32,
}

impl<'a, Message, Theme, Renderer> IssRing<'a, Message, Theme, Renderer> {
    pub(crate) fn new(
        content: Element<'a, Message, Theme, Renderer>,
        ring_width: f32,
        ring_color: Color,
        inner_radius: f32,
    ) -> Self {
        Self {
            content,
            ring_width,
            ring_color,
            inner_radius,
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssRing<'a, Message, Theme, Renderer>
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

        if self.ring_width > 0.0 && self.ring_color.a > 0.0 {
            let bounds = layout.bounds();
            let expanded = bounds.expand(self.ring_width);
            let max_r = (bounds.width.min(bounds.height) * 0.5).max(0.0);
            let effective_inner_r = self.inner_radius.min(max_r);
            let outer_r = if effective_inner_r > 0.0 {
                effective_inner_r + self.ring_width
            } else {
                0.0
            };

            renderer.fill_quad(
                renderer::Quad {
                    bounds: expanded,
                    border: Border {
                        color: self.ring_color,
                        width: self.ring_width,
                        radius: Radius::new(outer_r),
                    },
                    shadow: Shadow::default(),
                },
                Background::Color(Color::TRANSPARENT),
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

impl<'a, Message, Theme, Renderer> From<IssRing<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(ring: IssRing<'a, Message, Theme, Renderer>) -> Self {
        Element::new(ring)
    }
}

/// Aligns its child inside available space while snapping the computed offset to integer
/// device pixels (`.round()`), preventing half-pixel subpixel blur on 1px borders/dividers
/// inside centered odd-height containers (matching Chromium's integer layout rounding).
pub(crate) struct IssAlignSnap<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    align_x: Option<iced::alignment::Horizontal>,
    align_y: Option<iced::alignment::Vertical>,
}

impl<'a, Message, Theme, Renderer> IssAlignSnap<'a, Message, Theme, Renderer> {
    pub(crate) fn new(
        content: Element<'a, Message, Theme, Renderer>,
        align_x: Option<iced::alignment::Horizontal>,
        align_y: Option<iced::alignment::Vertical>,
    ) -> Self {
        Self {
            content,
            align_x,
            align_y,
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssAlignSnap<'a, Message, Theme, Renderer>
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
        if self.align_x.is_some() {
            s.width = Length::Fill;
        }
        if self.align_y.is_some() {
            s.height = Length::Fill;
        }
        s
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let loose = limits.loose();
        let mut child_node = self.content.as_widget().layout(tree, renderer, &loose);
        let child_size = child_node.size();

        let width = if self.align_x.is_some() && limits.max().width.is_finite() {
            limits.max().width.max(child_size.width)
        } else {
            child_size.width.clamp(limits.min().width, limits.max().width)
        };
        let height = if self.align_y.is_some() && limits.max().height.is_finite() {
            limits.max().height.max(child_size.height)
        } else {
            child_size
                .height
                .clamp(limits.min().height, limits.max().height)
        };

        let dx = match self.align_x {
            Some(iced::alignment::Horizontal::Center) => ((width - child_size.width) * 0.5).round(),
            Some(iced::alignment::Horizontal::Right) => (width - child_size.width).round(),
            _ => 0.0,
        };
        let dy = match self.align_y {
            Some(iced::alignment::Vertical::Center) => ((height - child_size.height) * 0.5).round(),
            Some(iced::alignment::Vertical::Bottom) => (height - child_size.height).round(),
            _ => 0.0,
        };

        child_node = child_node.move_to(iced::Point::new(dx.max(0.0), dy.max(0.0)));
        layout::Node::with_children(Size::new(width, height), vec![child_node])
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content.as_widget().operate(
            tree,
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
            tree,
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
            tree,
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
            tree,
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
            tree,
            layout.children().next().unwrap(),
            renderer,
            translation,
        )
    }
}

impl<'a, Message, Theme, Renderer> From<IssAlignSnap<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(snap: IssAlignSnap<'a, Message, Theme, Renderer>) -> Self {
        Element::new(snap)
    }
}
