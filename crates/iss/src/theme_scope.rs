//! Zero-`unsafe` scoped dark/light theme subtree propagation ([`IssThemeScope`],
//! [`dark_scope`], [`light_scope`], [`theme_scope`], [`with_theme_scope`]) and live
//! Tailwind CSS v4 `@theme` design-token provider ([`IssThemeProvider`], [`theme_provider`],
//! [`with_iss_theme`]).
//!
//! Enables Tailwind CSS v4 class-based (`.dark`), data-attribute (`data-theme="dark"`),
//! and nested CSS custom property (`@theme` / `var(--*)` / `(--*)`) inheritance during
//! layout, draw, and event dispatch without recompiling or re-parsing styles.

use std::cell::{Cell, RefCell};
use std::sync::Arc;

use iss_core::{IssStyle, IssTheme};

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::{mouse, Element, Event, Length, Rectangle, Size, Vector};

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
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let _g = ThemeScopeGuard::enter(self.is_dark);
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let _g = ThemeScopeGuard::enter(self.is_dark);
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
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
        let _g = ThemeScopeGuard::enter(self.is_dark);
        self.content.as_widget_mut().update(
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
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content
            .as_widget_mut()
            .overlay(&mut tree.children[0], layout, renderer, viewport, translation)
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
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let _g = crate::selector_ctx::DirectionGuard::enter(self.direction);
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let _g = crate::selector_ctx::DirectionGuard::enter(self.direction);
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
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
        let _g = crate::selector_ctx::DirectionGuard::enter(self.direction);
        self.content.as_widget_mut().update(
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
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content
            .as_widget_mut()
            .overlay(&mut tree.children[0], layout, renderer, viewport, translation)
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

thread_local! {
    /// Active scoped [`IssTheme`] token stack depth (`0` = no provider active; O(1) fast skip).
    static THEME_TOKEN_DEPTH: Cell<u32> = const { Cell::new(0) };
    /// Nested [`IssTheme`] token stack (outermost first, innermost last for CSS inheritance).
    static THEME_TOKEN_STACK: RefCell<Vec<Arc<IssTheme>>> = const { RefCell::new(Vec::new()) };
}

/// Fast O(1) check returning `true` only when at least one [`IssThemeProvider`] or
/// [`with_iss_theme`] scope is active on the current thread.
#[inline]
pub(crate) fn has_active_iss_theme() -> bool {
    THEME_TOKEN_DEPTH.with(Cell::get) > 0
}

/// Resolves theme-variable bindings on `style` against the currently active thread-local
/// [`IssTheme`] inheritance stack (plus CSS `var(--x, fallback)` literals).
pub(crate) fn resolve_with_active_theme(style: &IssStyle) -> IssStyle {
    if !style.has_theme_tokens() {
        return style.clone();
    }
    if !has_active_iss_theme() {
        return style.resolve_theme_stack(&[]);
    }
    THEME_TOKEN_STACK.with(|stack| {
        let borrow = stack.borrow();
        let refs: Vec<&IssTheme> = borrow.iter().map(Arc::as_ref).collect();
        style.resolve_theme_stack(&refs)
    })
}

/// RAII guard pushing a scoped [`IssTheme`] onto the current thread's token inheritance stack.
pub(crate) struct IssThemeTokenGuard {
    active: bool,
}

impl IssThemeTokenGuard {
    #[inline]
    pub(crate) fn enter(theme: Arc<IssTheme>) -> Self {
        THEME_TOKEN_STACK.with(|s| s.borrow_mut().push(theme));
        THEME_TOKEN_DEPTH.with(|d| d.set(d.get() + 1));
        Self { active: true }
    }
}

impl Drop for IssThemeTokenGuard {
    #[inline]
    fn drop(&mut self) {
        if self.active {
            THEME_TOKEN_DEPTH.with(|d| d.set(d.get().saturating_sub(1)));
            THEME_TOKEN_STACK.with(|s| {
                s.borrow_mut().pop();
            });
        }
    }
}

/// Runs a closure with a scoped [`IssTheme`] token registry active on the current thread.
///
/// Nested calls inherit parent tokens and override only tokens declared in the inner theme,
/// matching CSS custom property scoping.
pub fn with_iss_theme<R>(theme: impl Into<Arc<IssTheme>>, f: impl FnOnce() -> R) -> R {
    let _g = IssThemeTokenGuard::enter(theme.into());
    f()
}

/// Zero-visual scoped [`IssTheme`] token provider widget (`theme_provider(theme, child)`).
///
/// Propagates live Tailwind CSS v4 `@theme` custom properties (`--color-*`, `--spacing-*`,
/// `--radius-*`, `--font-*`, `--text-*`, etc.) to all descendant widgets during layout, draw,
/// and event dispatch with zero recompilation and CSS-style nested inheritance.
pub struct IssThemeProvider<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    theme: Arc<IssTheme>,
}

impl<'a, Message, Theme, Renderer> IssThemeProvider<'a, Message, Theme, Renderer> {
    pub fn new(
        theme: impl Into<Arc<IssTheme>>,
        content: impl Into<Element<'a, Message, Theme, Renderer>>,
    ) -> Self {
        Self {
            content: content.into(),
            theme: theme.into(),
        }
    }

    #[inline]
    pub fn theme(&self) -> &Arc<IssTheme> {
        &self.theme
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssThemeProvider<'a, Message, Theme, Renderer>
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
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let _g = IssThemeTokenGuard::enter(Arc::clone(&self.theme));
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let _g = IssThemeTokenGuard::enter(Arc::clone(&self.theme));
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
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
        let _g = IssThemeTokenGuard::enter(Arc::clone(&self.theme));
        self.content.as_widget_mut().update(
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
        let _g = IssThemeTokenGuard::enter(Arc::clone(&self.theme));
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
        let _g = IssThemeTokenGuard::enter(Arc::clone(&self.theme));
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
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content
            .as_widget_mut()
            .overlay(&mut tree.children[0], layout, renderer, viewport, translation)
    }
}

impl<'a, Message, Theme, Renderer> From<IssThemeProvider<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(provider: IssThemeProvider<'a, Message, Theme, Renderer>) -> Self {
        Element::new(provider)
    }
}

/// Wraps a subtree in a scoped [`IssTheme`] token provider (`theme_provider(theme, child)`).
///
/// Accepts either an `Arc<IssTheme>` or an owned [`IssTheme`]. All descendant widgets referencing
/// `(--var)` or `[var(--var, fallback)]` resolve dynamically against `theme` (inheriting unset
/// tokens from outer providers) with zero recompilation and zero string re-parsing.
pub fn theme_provider<'a, Message, Theme, Renderer>(
    theme: impl Into<Arc<IssTheme>>,
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    IssThemeProvider::new(theme, content).into()
}
