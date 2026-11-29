//! Layout constraint wrapper widget for fractional widths/heights (`w-1/2`, `w-2/3`, etc.)
//! and `min-w-*` / `min-h-*` constraints that `iced::widget::Container` does not natively express.

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::{event, mouse, Element, Event, Length, Rectangle, Size, Vector};

use iss_core::IssLength;

/// Wraps an inner `Element` to resolve fractional sizing and min/max constraints against parent limits.
pub(crate) struct IssSized<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    width: Option<IssLength>,
    height: Option<IssLength>,
    min_width: Option<IssLength>,
    max_width: Option<IssLength>,
    min_height: Option<IssLength>,
    max_height: Option<IssLength>,
    content_extra: Size,
    flex_grow: bool,
}

impl<'a, Message, Theme, Renderer> IssSized<'a, Message, Theme, Renderer> {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        content: Element<'a, Message, Theme, Renderer>,
        width: Option<IssLength>,
        height: Option<IssLength>,
        min_width: Option<IssLength>,
        max_width: Option<IssLength>,
        min_height: Option<IssLength>,
        max_height: Option<IssLength>,
        content_extra: Size,
        flex_grow: bool,
    ) -> Self {
        Self {
            content,
            width,
            height,
            min_width,
            max_width,
            min_height,
            max_height,
            content_extra,
            flex_grow,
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
    for IssSized<'a, Message, Theme, Renderer>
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

        if let Some(w) = Self::resolve_axis(self.width, parent_max.width, self.content_extra.width) {
            min_w = w.clamp(min_w, max_w);
            max_w = min_w;
        }
        if let Some(h) = Self::resolve_axis(self.height, parent_max.height, self.content_extra.height) {
            min_h = h.clamp(min_h, max_h);
            max_h = min_h;
        }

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

        let child_limits = layout::Limits::new(Size::new(min_w, min_h), Size::new(max_w, max_h));
        self.content.as_widget().layout(tree, renderer, &child_limits)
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

impl<'a, Message, Theme, Renderer> From<IssSized<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(sized: IssSized<'a, Message, Theme, Renderer>) -> Self {
        Element::new(sized)
    }
}
