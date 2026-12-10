//! Aspect-ratio layout constraint widget ([`IssAspectRatio`]).

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::{mouse, Element, Event, Length, Rectangle, Size, Vector};

use iss_core::IssLength;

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
            IssLength::CalcLinear(p, x) if parent_max.is_finite() => {
                Some(IssLength::eval_calc_linear(p, x, parent_max) + extra)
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
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let parent_max = limits.max();
        let mut min_w = limits.min().width;
        let mut max_w = parent_max.width;
        let mut min_h = limits.min().height;
        let mut max_h = parent_max.height;

        if let Some(mw) =
            Self::resolve_axis(self.max_width, parent_max.width, self.content_extra.width)
        {
            max_w = max_w.min(mw.max(0.0));
            min_w = min_w.min(max_w);
        }
        if let Some(mw) =
            Self::resolve_axis(self.min_width, parent_max.width, self.content_extra.width)
        {
            // CSS Sizing Level 3: `min-width` wins over `max-width` within parent bounds.
            min_w = min_w.max(mw.max(0.0)).min(parent_max.width);
            max_w = max_w.max(min_w);
        }
        if let Some(mh) =
            Self::resolve_axis(self.max_height, parent_max.height, self.content_extra.height)
        {
            max_h = max_h.min(mh.max(0.0));
            min_h = min_h.min(max_h);
        }
        if let Some(mh) =
            Self::resolve_axis(self.min_height, parent_max.height, self.content_extra.height)
        {
            // CSS Sizing Level 3: `min-height` wins over `max-height` within parent bounds.
            min_h = min_h.max(mh.max(0.0)).min(parent_max.height);
            max_h = max_h.max(min_h);
        }

        let tight_w = max_w.is_finite() && (max_w - min_w).abs() < 1e-3 && max_w > 0.0;
        let tight_h = max_h.is_finite() && (max_h - min_h).abs() < 1e-3 && max_h > 0.0;

        let definite_w =
            Self::resolve_axis(self.width, parent_max.width, self.content_extra.width).or_else(
                || {
                    if (self.flex_grow && self.height.is_none() || self.abs_stretch_x || tight_w)
                        && max_w.is_finite()
                    {
                        Some(max_w)
                    } else {
                        None
                    }
                },
            );

        let definite_h =
            Self::resolve_axis(self.height, parent_max.height, self.content_extra.height).or_else(
                || {
                    if (self.flex_grow && self.width.is_some() || self.abs_stretch_y || tight_h)
                        && max_h.is_finite()
                    {
                        Some(max_h)
                    } else {
                        None
                    }
                },
            );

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
                let probe = self.content.as_widget_mut().layout(tree, renderer, &probe_limits);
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
            .as_widget_mut()
            .layout(tree, renderer, &child_limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(tree, layout, renderer, operation);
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
        self.content.as_widget_mut().update(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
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
