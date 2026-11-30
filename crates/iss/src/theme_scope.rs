//! Zero-`unsafe` scoped dark/light theme subtree propagation ([`IssThemeScope`],
//! [`dark_scope`], [`light_scope`], [`theme_scope`], [`with_theme_scope`]).
//!
//! Enables Tailwind CSS v4 class-based (`.dark`) and data-attribute (`data-theme="dark"`)
//! scoped dark mode where light roots can embed dark panels and dark panels can embed light
//! islands cleanly during layout, draw, and event dispatch without re-resolving the whole tree.

use std::cell::Cell;

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::{event, mouse, Element, Event, Length, Rectangle, Size, Vector};

thread_local! {
    /// Active scoped theme override on the current thread:
    /// `0 = unset`, `1 = light`, `2 = dark`.
    static CURRENT_THEME_SCOPE: Cell<u8> = const { Cell::new(0) };
}

/// Returns the nearest enclosing scoped dark/light theme override (`Some(true)` = dark,
/// `Some(false)` = light, `None` = inherit viewport/system).
#[inline]
pub(crate) fn current_theme_scope() -> Option<bool> {
    match CURRENT_THEME_SCOPE.with(Cell::get) {
        1 => Some(false),
        2 => Some(true),
        _ => None,
    }
}

/// RAII guard pushing a scoped dark/light theme override onto the current thread.
pub(crate) struct ThemeScopeGuard {
    prev: u8,
    active: bool,
}

impl ThemeScopeGuard {
    #[inline]
    pub(crate) fn enter(is_dark: bool) -> Self {
        let next = if is_dark { 2 } else { 1 };
        let prev = CURRENT_THEME_SCOPE.with(|c| {
            let p = c.get();
            c.set(next);
            p
        });
        crate::selector_ctx::inc_selector_depth();
        Self { prev, active: true }
    }

    #[inline]
    pub(crate) fn none() -> Self {
        Self {
            prev: 0,
            active: false,
        }
    }
}

impl Drop for ThemeScopeGuard {
    #[inline]
    fn drop(&mut self) {
        if self.active {
            CURRENT_THEME_SCOPE.with(|c| c.set(self.prev));
            crate::selector_ctx::dec_selector_depth();
        }
    }
}

/// Runs a closure with a scoped dark/light theme active on the current thread.
pub fn with_theme_scope<R>(is_dark: bool, f: impl FnOnce() -> R) -> R {
    let _g = ThemeScopeGuard::enter(is_dark);
    f()
}

/// Marker tag placed on transparent scope wrappers ([`IssThemeScope`] and [`IssDirScope`])
/// so parent flex/grid layouts unwrap through them to read inner child `IssItemMeta` (`flex-1`,
/// `order-*`, `col-span-*`, `self-*`) just like CSS `display: contents`.
pub(crate) struct IssTransparentScopeTag;

/// Zero-visual scoped theme wrapper widget (`.dark` / `data-theme="dark"` or light island)
/// that propagates dark/light theme state to all descendant widgets during layout, draw,
/// and event dispatch.
pub struct IssThemeScope<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    is_dark: bool,
}

impl<'a, Message, Theme, Renderer> IssThemeScope<'a, Message, Theme, Renderer> {
    pub fn new(
        content: impl Into<Element<'a, Message, Theme, Renderer>>,
        is_dark: bool,
    ) -> Self {
        Self {
            content: content.into(),
            is_dark,
        }
    }

    #[inline]
    pub fn is_dark(&self) -> bool {
        self.is_dark
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssThemeScope<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<IssTransparentScopeTag>()
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let _g = ThemeScopeGuard::enter(self.is_dark);
        self.content
            .as_widget()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let _g = ThemeScopeGuard::enter(self.is_dark);
        self.content
            .as_widget()
            .operate(&mut tree.children[0], layout, renderer, operation);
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
        let _g = ThemeScopeGuard::enter(self.is_dark);
        self.content.as_widget_mut().on_event(
            &mut tree.children[0],
            event,
            layout,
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
        let _g = ThemeScopeGuard::enter(self.is_dark);
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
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
        let _g = ThemeScopeGuard::enter(self.is_dark);
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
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
        self.content
            .as_widget_mut()
            .overlay(&mut tree.children[0], layout, renderer, translation)
    }
}

impl<'a, Message, Theme, Renderer> From<IssThemeScope<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(scope: IssThemeScope<'a, Message, Theme, Renderer>) -> Self {
        Element::new(scope)
    }
}

/// Wraps a subtree in a scoped dark theme (`.dark` / `data-theme="dark"`).
///
/// Descendant widgets with unresolved `dark:*` variants automatically activate their dark
/// overrides inside this subtree, even inside an otherwise light application root.
pub fn dark_scope<'a, Message, Theme, Renderer>(
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    IssThemeScope::new(content, true).into()
}

/// Wraps a subtree in a scoped light theme (e.g. a light island nested inside a [`dark_scope`]).
pub fn light_scope<'a, Message, Theme, Renderer>(
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    IssThemeScope::new(content, false).into()
}

/// Wraps a subtree in a conditional dark (`is_dark == true`) or light (`is_dark == false`) scope.
pub fn theme_scope<'a, Message, Theme, Renderer>(
    is_dark: bool,
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    IssThemeScope::new(content, is_dark).into()
}

/// Zero-visual scoped direction wrapper widget (`dir="rtl"` / `dir="ltr"`) that propagates
/// [`iss_core::IssDirection`] to all descendant widgets during layout, draw, and event dispatch.
pub struct IssDirScope<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    direction: iss_core::IssDirection,
}

impl<'a, Message, Theme, Renderer> IssDirScope<'a, Message, Theme, Renderer> {
    pub fn new(
        content: impl Into<Element<'a, Message, Theme, Renderer>>,
        direction: iss_core::IssDirection,
    ) -> Self {
        Self {
            content: content.into(),
            direction,
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssDirScope<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<IssTransparentScopeTag>()
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let _g = crate::selector_ctx::DirectionGuard::enter(self.direction);
        self.content
            .as_widget()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let _g = crate::selector_ctx::DirectionGuard::enter(self.direction);
        self.content
            .as_widget()
            .operate(&mut tree.children[0], layout, renderer, operation);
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
        let _g = crate::selector_ctx::DirectionGuard::enter(self.direction);
        self.content.as_widget_mut().on_event(
            &mut tree.children[0],
            event,
            layout,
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
        let _g = crate::selector_ctx::DirectionGuard::enter(self.direction);
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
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
        let _g = crate::selector_ctx::DirectionGuard::enter(self.direction);
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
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
        self.content
            .as_widget_mut()
            .overlay(&mut tree.children[0], layout, renderer, translation)
    }
}

impl<'a, Message, Theme, Renderer> From<IssDirScope<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(scope: IssDirScope<'a, Message, Theme, Renderer>) -> Self {
        Element::new(scope)
    }
}

/// Wraps a subtree in a right-to-left (`dir="rtl"`) writing direction scope.
pub fn dir_rtl<'a, Message, Theme, Renderer>(
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    IssDirScope::new(content, iss_core::IssDirection::Rtl).into()
}

/// Wraps a subtree in a left-to-right (`dir="ltr"`) writing direction scope.
pub fn dir_ltr<'a, Message, Theme, Renderer>(
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    IssDirScope::new(content, iss_core::IssDirection::Ltr).into()
}
