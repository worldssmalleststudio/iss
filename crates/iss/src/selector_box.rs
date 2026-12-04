//! Shared selector/box configuration helpers and [`IssNativeContainer`] surface-hint wrapper.
//!
//! Dynamic selector evaluation (`group-*`, `peer-*`, `dark:*`, `@theme`, `@container`, `rtl:*`,
//! `before:`/`after:`, `*:*`, `**:*`) now lives directly inside unified [`crate::IssBox`];
//! [`IssSelectorBox`] is preserved as a zero-cost type alias for 100% public API compatibility.

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::alignment;
use iced::widget::container;
use iced::{mouse, Event, Length, Rectangle, Size, Vector};

use iss_core::{IssStyle, StyleOp, Visibility};

use crate::iss_box::IssBoxConfig;
use crate::selector_ctx::IssNativeStyleHint;
use crate::widgets::build_iss_box_config_and_inner;

/// Backwards-compatible type alias for unified [`crate::IssBox`].
pub type IssSelectorBox<'a, Message, Theme, Renderer> =
    crate::iss_box::IssBox<'a, Message, Theme, Renderer>;

#[inline]
pub(crate) fn style_may_be_hidden(style: &IssStyle) -> bool {
    let sref = style.as_style_ref();
    sref.is_hidden()
        || sref.is_sr_only()
        || sref.variants().iter().any(|e| {
            matches!(
                e.op,
                StyleOp::Display(iss_core::Display::None) | StyleOp::SrOnly(true)
            )
        })
        || sref.extended_variants().iter().any(|e| {
            matches!(
                e.op,
                StyleOp::Display(iss_core::Display::None) | StyleOp::SrOnly(true)
            )
        })
}

/// Shared [`IssBoxConfig`] builder for dynamic [`crate::IssBox`] resolution.
///
/// Interactive states (including `hover:*` and `dark:hover:*`) are already resolved onto
/// `effective` by `resolve_cascaded_style`, so `hover_state` is passed as `None` to avoid
/// double-applying or clobbering dark-mode hover overrides.
pub(crate) fn build_selector_box_cfg(
    effective: &IssStyle,
    align_x_override: Option<alignment::Horizontal>,
    align_y_override: Option<alignment::Vertical>,
    skip_user_padding: bool,
    rtl: bool,
    content_is_layout_delegate: bool,
) -> IssBoxConfig {
    let sref = effective.as_style_ref();
    let eff_align_x = align_x_override.or(if rtl && !content_is_layout_delegate {
        Some(alignment::Horizontal::Right)
    } else {
        None
    });
    build_iss_box_config_and_inner(
        &sref,
        eff_align_x,
        align_y_override,
        skip_user_padding,
        None,
        content_is_layout_delegate,
    )
}

/// Shared `Widget::size` calculation for dynamic [`crate::IssBox`] nodes.
pub(crate) fn selector_widget_size(
    style: &IssStyle,
    auto_size_hint: Option<Size<Length>>,
) -> Size<Length> {
    let sref = style.as_style_ref();
    if sref.visibility() == Some(Visibility::Collapse) {
        return Size::new(Length::Fixed(0.0), Length::Fixed(0.0));
    }
    if matches!(
        sref.position(),
        Some(iss_core::Position::Absolute | iss_core::Position::Fixed)
    ) {
        return Size::new(Length::Fill, Length::Fill);
    }
    let inner = if let Some(hint) = auto_size_hint.filter(|_| {
        sref.effective_width().is_none()
            && sref.effective_height().is_none()
            && !sref.is_flex_grow()
            && sref.display() != Some(iss_core::Display::Block)
    }) {
        hint
    } else {
        let (w, h, _) = crate::widgets::resolve_box_lengths_pub(&sref);
        Size::new(w, h)
    };
    let auto_mask = sref.margin_auto_mask();
    let auto_h = (auto_mask & 0b1010) != 0;
    let auto_v = (auto_mask & 0b0101) != 0;
    if auto_h || auto_v {
        Size::new(
            if auto_h || inner.width.is_fill() {
                Length::Fill
            } else {
                Length::Shrink
            },
            if auto_v || inner.height.is_fill() {
                Length::Fill
            } else {
                Length::Shrink
            },
        )
    } else if sref.has_margin() {
        let is_flex_1 = sref.is_flex_grow()
            && sref.flex_basis() == Some(iss_core::IssLength::Percent(0.0));
        Size::new(
            if inner.width.is_fill() || is_flex_1 {
                Length::Fill
            } else {
                Length::Shrink
            },
            if inner.height.is_fill() {
                Length::Fill
            } else {
                Length::Shrink
            },
        )
    } else {
        inner
    }
}

/// Thin single-allocation wrapper around Iced's native [`container::Container`] that exposes a
/// `Copy` [`IssNativeStyleHint`] in `Tree::state` so an enclosing Tailwind v4 `*:*` container
/// can merge child overrides (e.g. `bg-sky-600`) onto the outer padded pill with zero overhead.
pub(crate) struct IssNativeContainer<'a, Message, Theme, Renderer>
where
    Theme: container::Catalog,
    Renderer: iced::advanced::Renderer,
{
    inner: container::Container<'a, Message, Theme, Renderer>,
    hint: IssNativeStyleHint,
}

impl<'a, Message, Theme, Renderer> IssNativeContainer<'a, Message, Theme, Renderer>
where
    Theme: container::Catalog,
    Renderer: iced::advanced::Renderer,
{
    #[inline]
    pub(crate) fn new(
        inner: container::Container<'a, Message, Theme, Renderer>,
        hint: IssNativeStyleHint,
    ) -> Self {
        Self { inner, hint }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssNativeContainer<'a, Message, Theme, Renderer>
where
    Theme: container::Catalog,
    Renderer: iced::advanced::Renderer,
{
    #[inline]
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<IssNativeStyleHint>()
    }

    #[inline]
    fn state(&self) -> tree::State {
        tree::State::new(self.hint)
    }

    #[inline]
    fn children(&self) -> Vec<Tree> {
        vec![Tree {
            tag: <container::Container<'a, Message, Theme, Renderer> as Widget<
                Message,
                Theme,
                Renderer,
            >>::tag(&self.inner),
            state: <container::Container<'a, Message, Theme, Renderer> as Widget<
                Message,
                Theme,
                Renderer,
            >>::state(&self.inner),
            children: <container::Container<'a, Message, Theme, Renderer> as Widget<
                Message,
                Theme,
                Renderer,
            >>::children(&self.inner),
        }]
    }

    #[inline]
    fn diff(&self, tree: &mut Tree) {
        *tree.state.downcast_mut::<IssNativeStyleHint>() = self.hint;
        let inner_tag = <container::Container<'a, Message, Theme, Renderer> as Widget<
            Message,
            Theme,
            Renderer,
        >>::tag(&self.inner);
        if tree.children.len() == 1 && tree.children[0].tag == inner_tag {
            <container::Container<'a, Message, Theme, Renderer> as Widget<
                Message,
                Theme,
                Renderer,
            >>::diff(&self.inner, &mut tree.children[0]);
        } else {
            tree.children = self.children();
        }
    }

    #[inline]
    fn size(&self) -> Size<Length> {
        <container::Container<'a, Message, Theme, Renderer> as Widget<
            Message,
            Theme,
            Renderer,
        >>::size(&self.inner)
    }

    #[inline]
    fn size_hint(&self) -> Size<Length> {
        <container::Container<'a, Message, Theme, Renderer> as Widget<
            Message,
            Theme,
            Renderer,
        >>::size_hint(&self.inner)
    }

    #[inline]
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        <container::Container<'a, Message, Theme, Renderer> as Widget<
            Message,
            Theme,
            Renderer,
        >>::layout(&mut self.inner, &mut tree.children[0], renderer, limits)
    }

    #[inline]
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        <container::Container<'a, Message, Theme, Renderer> as Widget<
            Message,
            Theme,
            Renderer,
        >>::operate(&mut self.inner, &mut tree.children[0], layout, renderer, operation);
    }

    #[inline]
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
        <container::Container<'a, Message, Theme, Renderer> as Widget<
            Message,
            Theme,
            Renderer,
        >>::update(
            &mut self.inner,
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    #[inline]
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
        <container::Container<'a, Message, Theme, Renderer> as Widget<
            Message,
            Theme,
            Renderer,
        >>::draw(
            &self.inner,
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    #[inline]
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        <container::Container<'a, Message, Theme, Renderer> as Widget<
            Message,
            Theme,
            Renderer,
        >>::mouse_interaction(
            &self.inner,
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    #[inline]
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        <container::Container<'a, Message, Theme, Renderer> as Widget<
            Message,
            Theme,
            Renderer,
        >>::overlay(
            &mut self.inner,
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message, Theme, Renderer> From<IssNativeContainer<'a, Message, Theme, Renderer>>
    for iced::Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    #[inline]
    fn from(c: IssNativeContainer<'a, Message, Theme, Renderer>) -> Self {
        iced::Element::new(c)
    }
}
