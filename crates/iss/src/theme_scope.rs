//! Zero-`unsafe` scoped dark/light theme subtree propagation ([`IssThemeScope`],
//! [`dark_scope`], [`light_scope`], [`theme_scope`], [`with_theme_scope`]) and live
//! Tailwind CSS v4 `@theme` design-token provider ([`IssThemeProvider`], [`theme_provider`],
//! [`with_iss_theme`]).
//!
//! Enables Tailwind CSS v4 class-based (`.dark`), data-attribute (`data-theme="dark"`),
//! and nested CSS custom property (`@theme` / `var(--*)` / `(--*)`) inheritance during
//! layout, draw, and event dispatch without recompiling or re-parsing styles.

use std::sync::{Arc, Weak};

use iss_core::token::TokenTable;
use iss_core::{IssStyle, IssTheme};

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::{mouse, Element, Event, Length, Rectangle, Size, Vector};

/// Returns the nearest enclosing scoped dark/light theme override (`Some(true)` = dark,
/// `Some(false)` = light, `None` = inherit viewport/system).
#[inline]
pub fn current_theme_scope() -> Option<bool> {
    match crate::frame_context::FrameContext::with(|ctx| ctx.current_theme_scope.get()) {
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
        let prev =
            crate::frame_context::FrameContext::with(|ctx| ctx.current_theme_scope.replace(next));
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
            let _ = crate::frame_context::FrameContext::try_with(|ctx| ctx.current_theme_scope.set(self.prev));
            crate::selector_ctx::dec_selector_depth();
        }
    }
}

/// Runs a closure with a scoped dark/light theme active on the current thread.
pub fn with_theme_scope<R>(is_dark: bool, f: impl FnOnce() -> R) -> R {
    let _g = ThemeScopeGuard::enter(is_dark);
    f()
}

/// Marker tag placed on transparent scope wrappers ([`IssThemeScope`], [`IssDirScope`], and
/// [`IssThemeProvider`]) so parent flex/grid/stack layouts unwrap through them to read inner child
/// `IssItemMeta` (`absolute`, `flex-1`, `order-*`, `col-span-*`, `self-*`) just like CSS `display: contents`.
pub(crate) struct IssTransparentScopeTag;

/// Compact scope metadata stored on `IssTransparentScopeTag` tree nodes so a wrapping
/// `IssBox::direct_child_host` sees child-scoped `dark_scope`/`light_scope`/`dir_rtl`/`dir_ltr`
/// when evaluating parent `*:` selectors (e.g. `*:dark:bg-slate-900`, `*:rtl:ps-4`), and GPU
/// subtree cache keys incorporate theme, direction, token provider, and scale scope changes.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct IssTransparentScopeState {
    pub(crate) theme_dark: Option<bool>,
    pub(crate) dir_rtl: Option<bool>,
    #[cfg(feature = "wgpu")]
    pub(crate) scope_hash: u64,
    #[cfg(feature = "wgpu")]
    pub(crate) has_override: bool,
}

/// Boxed ancestor selector + container-query payload for [`OverlayScope::Ancestor`], keeping
/// common `ThemeDark` / `Direction` / `ThemeTokens` scopes compact (16 bytes).
#[derive(Clone)]
pub(crate) struct AncestorOverlayScope {
    pub(crate) markers: crate::selector_ctx::OwnedMarkers,
    pub(crate) self_states: iss_core::NodeStateFlags,
    pub(crate) desc_states: iss_core::NodeStateFlags,
    pub(crate) self_attrs: Vec<iss_core::NodeAttr>,
    pub(crate) desc_attrs: Vec<iss_core::NodeAttr>,
    pub(crate) descendant_ops: crate::selector_ctx::SharedRules,
    pub(crate) direct_ops: crate::selector_ctx::SharedRules,
    pub(crate) content_is_layout_delegate: bool,
    pub(crate) theme_scope_raw: u8,
    pub(crate) container_query: Option<(f32, Option<String>)>,
}

/// Scoped token payload accepted by [`IssThemeProvider`], [`theme_provider`], and
/// [`with_iss_theme`].
///
/// Unifies compile-time typed [`TokenTable`] (`define_tokens!::default_table()`) and
/// dynamic [`IssTheme`] registries on one `Arc<TokenTable>` propagation path.
#[derive(Debug, Clone)]
pub struct ThemeTokensInput {
    pub(crate) tokens: Arc<TokenTable>,
    pub(crate) legacy_theme: Option<Arc<IssTheme>>,
}

impl ThemeTokensInput {
    #[inline]
    pub(crate) fn from_token_table(tokens: Arc<TokenTable>) -> Self {
        Self {
            tokens,
            legacy_theme: None,
        }
    }

    #[inline]
    pub(crate) fn from_iss_theme(theme: Arc<IssTheme>) -> Self {
        let tokens = theme.to_token_table();
        Self {
            tokens,
            legacy_theme: Some(theme),
        }
    }

    #[cfg(feature = "wgpu")]
    #[inline]
    pub(crate) fn identity_hash(&self) -> u64 {
        match &self.legacy_theme {
            Some(t) => {
                let ptr = Arc::as_ptr(t) as usize as u64;
                ptr.wrapping_mul(0x0000_0100_0000_01b3) ^ (t.len() as u64)
            }
            None => {
                let ptr = Arc::as_ptr(&self.tokens) as usize as u64;
                ptr.wrapping_mul(0x0000_0100_0000_01b3) ^ (self.tokens.own_len() as u64)
            }
        }
    }
}

/// Converts a theme or typed [`TokenTable`] into a scoped provider payload for
/// [`IssThemeProvider`], [`theme_provider`], and [`with_iss_theme`].
pub trait IntoThemeTokens {
    fn into_theme_tokens(self) -> ThemeTokensInput;
}

impl IntoThemeTokens for ThemeTokensInput {
    #[inline]
    fn into_theme_tokens(self) -> ThemeTokensInput {
        self
    }
}

impl IntoThemeTokens for Arc<TokenTable> {
    #[inline]
    fn into_theme_tokens(self) -> ThemeTokensInput {
        ThemeTokensInput::from_token_table(self)
    }
}

impl IntoThemeTokens for TokenTable {
    #[inline]
    fn into_theme_tokens(self) -> ThemeTokensInput {
        ThemeTokensInput::from_token_table(Arc::new(self))
    }
}

impl IntoThemeTokens for Arc<IssTheme> {
    #[inline]
    fn into_theme_tokens(self) -> ThemeTokensInput {
        ThemeTokensInput::from_iss_theme(self)
    }
}

impl IntoThemeTokens for IssTheme {
    #[inline]
    fn into_theme_tokens(self) -> ThemeTokensInput {
        ThemeTokensInput::from_iss_theme(Arc::new(self))
    }
}

/// Captured RAII scope re-entered around every `iced::advanced::overlay::Overlay` method
/// (`layout`, `draw`, `update`, `mouse_interaction`, `operate`, and nested `overlay`) so
/// `dark:*`, `@theme`, `rtl:*`, `group-*`, `peer-*`, and `@container` never drop inside Iced overlays.
#[derive(Clone)]
pub(crate) enum OverlayScope {
    ThemeDark(bool),
    Direction(iss_core::IssDirection),
    ThemeTokens(ThemeTokensInput),
    RenderScale(f32),
    Ancestor(Box<AncestorOverlayScope>),
    Captured(Box<CapturedOverlayScope>),
    Backdrop(u64),
}

enum OverlayScopeGuard {
    ThemeDark {
        _g: ThemeScopeGuard,
    },
    Direction {
        _g: crate::selector_ctx::DirectionGuard,
    },
    ThemeTokens {
        _g: IssThemeTokenGuard,
    },
    RenderScale {
        _g: crate::effects::RenderScaleGuard,
    },
    Ancestor {
        _ag: crate::selector_ctx::AncestorScopeGuard,
        _cq: crate::container_query::ContainerQueryGuard,
    },
    Captured {
        _g: CapturedOverlayGuard,
    },
    Backdrop,
}

impl OverlayScope {
    fn enter(&self) -> OverlayScopeGuard {
        match self {
            Self::ThemeDark(is_dark) => OverlayScopeGuard::ThemeDark {
                _g: ThemeScopeGuard::enter(*is_dark),
            },
            Self::Direction(dir) => OverlayScopeGuard::Direction {
                _g: crate::selector_ctx::DirectionGuard::enter(*dir),
            },
            Self::ThemeTokens(input) => OverlayScopeGuard::ThemeTokens {
                _g: IssThemeTokenGuard::enter_input(input.clone()),
            },
            Self::RenderScale(scale) => OverlayScopeGuard::RenderScale {
                _g: crate::effects::RenderScaleGuard::enter(*scale),
            },
            Self::Ancestor(anc) => {
                let ag = crate::selector_ctx::AncestorScopeGuard::enter(
                    anc.markers.clone(),
                    anc.self_states,
                    anc.desc_states,
                    anc.self_attrs.clone(),
                    anc.desc_attrs.clone(),
                    anc.descendant_ops.clone(),
                    anc.direct_ops.clone(),
                    anc.content_is_layout_delegate,
                    anc.theme_scope_raw,
                );
                let cq = match &anc.container_query {
                    Some((w, name)) => {
                        crate::container_query::ContainerQueryGuard::enter(*w, name.as_deref())
                    }
                    None => crate::container_query::ContainerQueryGuard::none(),
                };
                OverlayScopeGuard::Ancestor { _ag: ag, _cq: cq }
            }
            Self::Captured(cap) => OverlayScopeGuard::Captured { _g: cap.enter() },
            Self::Backdrop(_) => OverlayScopeGuard::Backdrop,
        }
    }

    #[inline]
    fn confirmed_device_epoch(&self) -> u64 {
        match self {
            Self::Backdrop(epoch) => *epoch,
            _ => 0,
        }
    }
}

/// Snapshot of all active ambient ISS scopes (`dark_scope`/`light_scope`, `dir_rtl`/`dir_ltr`,
/// `@theme` token stack, HiDPI `scale_scope`, `@container` widths, and `group`/media scopes)
/// captured at a trigger site so external portal hosts can re-enter them across hoisted
/// Iced `Overlay` roots.
#[derive(Debug, Clone)]
pub struct CapturedOverlayScope {
    theme_scope: Option<bool>,
    direction: iss_core::IssDirection,
    render_scale: f32,
    theme_tokens: Vec<ThemeTokensInput>,
    container_queries: crate::container_query::ContainerQueryStack,
    selector: crate::selector_ctx::CapturedSelectorSnapshot,
}

struct CapturedOverlayGuard {
    _theme: ThemeScopeGuard,
    _dir: crate::selector_ctx::DirectionGuard,
    _scale: crate::effects::RenderScaleGuard,
    _tokens: IssThemeTokenStackGuard,
    _containers: Vec<crate::container_query::ContainerQueryGuard>,
    _selector: crate::selector_ctx::CapturedSelectorGuard,
}

struct IssThemeTokenStackGuard {
    pushed: usize,
}

impl IssThemeTokenStackGuard {
    fn enter(themes: &[ThemeTokensInput]) -> Self {
        if themes.is_empty() {
            return Self { pushed: 0 };
        }
        crate::frame_context::FrameContext::with(|ctx| {
            let mut st = ctx.theme_token_stack.borrow_mut();
            for input in themes {
                let merged = match st.last() {
                    Some(prev) => TokenTable::merge_over(&prev.merged, &input.tokens),
                    None => Arc::clone(&input.tokens),
                };
                st.push(crate::frame_context::ThemeTokenEntry {
                    tokens: Arc::clone(&input.tokens),
                    merged,
                    legacy_theme: input.legacy_theme.clone(),
                });
            }
            ctx.theme_token_depth
                .set(ctx.theme_token_depth.get() + themes.len() as u32);
        });
        Self {
            pushed: themes.len(),
        }
    }
}

impl Drop for IssThemeTokenStackGuard {
    fn drop(&mut self) {
        if self.pushed == 0 {
            return;
        }
        let _ = crate::frame_context::FrameContext::try_with(|ctx| {
            ctx.theme_token_depth
                .set(ctx.theme_token_depth.get().saturating_sub(self.pushed as u32));
            let mut st = ctx.theme_token_stack.borrow_mut();
            let next_len = st.len().saturating_sub(self.pushed);
            st.truncate(next_len);
        });
    }
}

impl CapturedOverlayScope {
    /// Captures the currently active ambient ISS scope stack on this thread.
    pub fn capture() -> Self {
        let theme_tokens = if has_active_iss_theme() {
            crate::frame_context::FrameContext::with(|ctx| {
                ctx.theme_token_stack
                    .borrow()
                    .iter()
                    .map(|e| ThemeTokensInput {
                        tokens: Arc::clone(&e.tokens),
                        legacy_theme: e.legacy_theme.clone(),
                    })
                    .collect()
            })
        } else {
            Vec::new()
        };
        Self {
            theme_scope: current_theme_scope(),
            direction: crate::selector_ctx::current_direction(),
            render_scale: crate::effects::current_render_scale(),
            theme_tokens,
            container_queries: crate::container_query::ContainerQueryStack::current(),
            selector: crate::selector_ctx::CapturedSelectorSnapshot::capture(),
        }
    }

    /// Captured scoped dark/light override (`Some(true)` = dark, `Some(false)` = light, `None` = unset).
    #[inline]
    pub fn theme_scope(&self) -> Option<bool> {
        self.theme_scope
    }

    /// Captured writing direction (`IssDirection::Rtl` or `IssDirection::Ltr`).
    #[inline]
    pub fn direction(&self) -> iss_core::IssDirection {
        self.direction
    }

    /// Captured HiDPI render scale factor (default `1.0`).
    #[inline]
    pub fn render_scale(&self) -> f32 {
        self.render_scale
    }

    /// Returns `true` if any `@theme` token providers were active when captured.
    #[inline]
    pub fn has_theme_tokens(&self) -> bool {
        !self.theme_tokens.is_empty()
    }

    fn enter(&self) -> CapturedOverlayGuard {
        let theme = match self.theme_scope {
            Some(is_dark) => ThemeScopeGuard::enter(is_dark),
            None => ThemeScopeGuard::none(),
        };
        let dir = crate::selector_ctx::DirectionGuard::enter(self.direction);
        let scale = crate::effects::RenderScaleGuard::enter(self.render_scale);
        let tokens = IssThemeTokenStackGuard::enter(&self.theme_tokens);
        let containers = self
            .container_queries
            .frames()
            .iter()
            .map(|f| crate::container_query::ContainerQueryGuard::enter(f.width, f.name_str()))
            .collect();
        let selector = crate::selector_ctx::CapturedSelectorGuard::enter(&self.selector);
        CapturedOverlayGuard {
            _theme: theme,
            _dir: dir,
            _scale: scale,
            _tokens: tokens,
            _containers: containers,
            _selector: selector,
        }
    }

    /// Runs `f` with the captured ambient ISS scope stack active on the current thread.
    pub fn with_scope<R>(&self, f: impl FnOnce() -> R) -> R {
        let _g = self.enter();
        f()
    }

    /// Wraps an Iced `overlay::Element` so every overlay lifecycle pass (`layout`, `draw`,
    /// `operate`, `update`, `mouse_interaction`, and nested `overlay`) re-enters the captured
    /// ambient ISS scope stack automatically.
    pub fn wrap_overlay<'b, Message, Theme, Renderer>(
        &self,
        overlay: overlay::Element<'b, Message, Theme, Renderer>,
    ) -> overlay::Element<'b, Message, Theme, Renderer>
    where
        Message: 'b,
        Theme: 'b,
        Renderer: iced::advanced::Renderer + 'b,
    {
        ScopedOverlay::wrap(overlay, OverlayScope::Captured(Box::new(self.clone())))
    }
}

/// Shared lightweight adapter wrapping any Iced `overlay::Element` to re-enter an [`OverlayScope`]
/// RAII guard across the entire overlay lifecycle (including nested overlays).
pub(crate) struct ScopedOverlay<'b, Message, Theme, Renderer> {
    inner: overlay::Element<'b, Message, Theme, Renderer>,
    scope: OverlayScope,
    window_size: std::cell::Cell<Option<Size>>,
}

impl<'b, Message, Theme, Renderer> ScopedOverlay<'b, Message, Theme, Renderer>
where
    Message: 'b,
    Theme: 'b,
    Renderer: iced::advanced::Renderer + 'b,
{
    #[inline]
    pub(crate) fn wrap(
        inner: overlay::Element<'b, Message, Theme, Renderer>,
        scope: OverlayScope,
    ) -> overlay::Element<'b, Message, Theme, Renderer> {
        overlay::Element::new(Box::new(Self {
            inner,
            scope,
            window_size: std::cell::Cell::new(None),
        }))
    }
}

impl<'b, Message, Theme, Renderer> overlay::Overlay<Message, Theme, Renderer>
    for ScopedOverlay<'b, Message, Theme, Renderer>
where
    Message: 'b,
    Theme: 'b,
    Renderer: iced::advanced::Renderer + 'b,
{
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        if bounds.width.is_finite()
            && bounds.height.is_finite()
            && bounds.width > 0.0
            && bounds.height > 0.0
        {
            self.window_size.set(Some(bounds));
        }
        let _g = self.scope.enter();
        self.inner.as_overlay_mut().layout(renderer, bounds)
    }

    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        let _g = self.scope.enter();
        let device_epoch = self.scope.confirmed_device_epoch();
        #[cfg(feature = "wgpu")]
        let _gpu_scope = if device_epoch != 0 {
            Some(crate::gpu::ActiveGpuScopeGuard::enter(
                crate::gpu::GpuDeviceContext::lookup_by_epoch(device_epoch),
            ))
        } else {
            None
        };
        let _ov_guard = crate::effects::OverlayDrawGuard::enter_with_device_epoch(
            layout.bounds(),
            self.window_size.get(),
            device_epoch,
        );
        self.inner
            .as_overlay()
            .draw(renderer, theme, style, layout, cursor);
    }

    fn operate(
        &mut self,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let _g = self.scope.enter();
        operation.traverse(&mut |operation| {
            self.inner
                .as_overlay_mut()
                .operate(layout, renderer, operation);
        });
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        let _g = self.scope.enter();
        self.inner
            .as_overlay_mut()
            .update(event, layout, cursor, renderer, clipboard, shell);
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let _g = self.scope.enter();
        self.inner
            .as_overlay()
            .mouse_interaction(layout, cursor, renderer)
    }

    fn overlay<'c>(
        &'c mut self,
        layout: Layout<'c>,
        renderer: &Renderer,
    ) -> Option<overlay::Element<'c, Message, Theme, Renderer>> {
        let _g = self.scope.enter();
        self.inner
            .as_overlay_mut()
            .overlay(layout, renderer)
            .map(|nested| ScopedOverlay::wrap(nested, self.scope.clone()))
    }

    fn index(&self) -> f32 {
        self.inner.as_overlay().index()
    }
}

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
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<IssTransparentScopeTag>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(IssTransparentScopeState {
            theme_dark: Some(self.is_dark),
            dir_rtl: None,
            #[cfg(feature = "wgpu")]
            scope_hash: 0,
            #[cfg(feature = "wgpu")]
            has_override: false,
        })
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
        let st = tree.state.downcast_mut::<IssTransparentScopeState>();
        st.theme_dark = Some(self.is_dark);
        st.dir_rtl = None;
        #[cfg(feature = "wgpu")]
        {
            st.scope_hash = 0;
            st.has_override = false;
        }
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
        operation.traverse(&mut |operation| {
            self.content
                .as_widget_mut()
                .operate(&mut tree.children[0], layout, renderer, operation);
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
        if crate::frame_context::FrameContext::with(|fc| fc.record_input_modality(event)) {
            shell.request_redraw();
        }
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
        let _g = ThemeScopeGuard::enter(self.is_dark);
        self.content
            .as_widget_mut()
            .overlay(&mut tree.children[0], layout, renderer, viewport, translation)
            .map(|inner| ScopedOverlay::wrap(inner, OverlayScope::ThemeDark(self.is_dark)))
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
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<IssTransparentScopeTag>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(IssTransparentScopeState {
            theme_dark: None,
            dir_rtl: Some(self.direction.is_rtl()),
            #[cfg(feature = "wgpu")]
            scope_hash: 0,
            #[cfg(feature = "wgpu")]
            has_override: false,
        })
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
        let st = tree.state.downcast_mut::<IssTransparentScopeState>();
        st.theme_dark = None;
        st.dir_rtl = Some(self.direction.is_rtl());
        #[cfg(feature = "wgpu")]
        {
            st.scope_hash = 0;
            st.has_override = false;
        }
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
        operation.traverse(&mut |operation| {
            self.content
                .as_widget_mut()
                .operate(&mut tree.children[0], layout, renderer, operation);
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
        let _g = crate::selector_ctx::DirectionGuard::enter(self.direction);
        self.content
            .as_widget_mut()
            .overlay(&mut tree.children[0], layout, renderer, viewport, translation)
            .map(|inner| ScopedOverlay::wrap(inner, OverlayScope::Direction(self.direction)))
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

/// Fast O(1) check returning `true` only when at least one [`IssThemeProvider`] or
/// [`with_iss_theme`] scope is active on the current thread.
#[inline]
pub(crate) fn has_active_iss_theme() -> bool {
    crate::frame_context::FrameContext::with(|ctx| ctx.theme_token_depth.get() > 0)
}

/// Computes a fast deterministic 64-bit fingerprint of the currently active `@theme` / `TokenTable`
/// stack (`0` in one TLS `Cell::get()` when no theme provider is active).
#[inline]
pub(crate) fn current_theme_stack_hash() -> u64 {
    if !has_active_iss_theme() {
        return 0;
    }
    crate::frame_context::FrameContext::with(|ctx| {
        let borrow = ctx.theme_token_stack.borrow();
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for entry in borrow.iter() {
            match &entry.legacy_theme {
                Some(t) => {
                    h ^= Arc::as_ptr(t) as usize as u64;
                    h = h.wrapping_mul(0x0000_0100_0000_01b3);
                    h ^= t.len() as u64;
                    h = h.wrapping_mul(0x0000_0100_0000_01b3);
                }
                None => {
                    h ^= Arc::as_ptr(&entry.tokens) as usize as u64;
                    h = h.wrapping_mul(0x0000_0100_0000_01b3);
                    h ^= entry.tokens.own_len() as u64;
                    h = h.wrapping_mul(0x0000_0100_0000_01b3);
                }
            }
        }
        h
    })
}

#[derive(Clone)]
enum WeakThemeEntry {
    IssTheme(Weak<IssTheme>),
    TokenTable(Weak<TokenTable>),
}

impl WeakThemeEntry {
    #[inline]
    fn from_entry(e: &crate::frame_context::ThemeTokenEntry) -> Self {
        match &e.legacy_theme {
            Some(t) => Self::IssTheme(Arc::downgrade(t)),
            None => Self::TokenTable(Arc::downgrade(&e.tokens)),
        }
    }

    #[inline]
    fn is_alive(&self) -> bool {
        match self {
            Self::IssTheme(w) => w.strong_count() > 0,
            Self::TokenTable(w) => w.strong_count() > 0,
        }
    }
}

/// ABA-free liveness guard keeping `Weak` handles for cached style resolutions so
/// `Arc::as_ptr` addresses cannot be reused by a newly allocated `IssTheme` or `TokenTable`.
#[derive(Clone, Default)]
pub(crate) struct ThemeCacheGuard {
    first: Option<WeakThemeEntry>,
    rest: Vec<WeakThemeEntry>,
}

impl ThemeCacheGuard {
    #[inline]
    pub(crate) fn capture() -> Self {
        if !has_active_iss_theme() {
            return Self::default();
        }
        crate::frame_context::FrameContext::with(|ctx| {
            let borrow = ctx.theme_token_stack.borrow();
            let mut iter = borrow.iter();
            let first = iter.next().map(WeakThemeEntry::from_entry);
            let rest = if borrow.len() > 1 {
                iter.map(WeakThemeEntry::from_entry).collect()
            } else {
                Vec::new()
            };
            Self { first, rest }
        })
    }

    #[inline]
    pub(crate) fn is_valid(&self) -> bool {
        if let Some(ref w) = self.first
            && !w.is_alive() {
                return false;
            }
        for w in &self.rest {
            if !w.is_alive() {
                return false;
            }
        }
        true
    }
}

/// Returns the active merged `Arc<TokenTable>` from [`crate::frame_context::FrameContext`] in O(1).
#[inline]
pub fn current_active_token_table() -> Arc<TokenTable> {
    if !has_active_iss_theme() {
        return TokenTable::empty();
    }
    crate::frame_context::FrameContext::with(|ctx| {
        ctx.theme_token_stack
            .borrow()
            .last()
            .map_or_else(TokenTable::empty, |e| Arc::clone(&e.merged))
    })
}

/// Returns the active merged `Arc<TokenTable>` evaluated for a live viewport `(vp_w, vp_h)`.
///
/// Fast-paths in O(1) via `Arc::clone` whenever no `IssTheme` layer is present or viewport is the
/// default `1280x720`; otherwise compiles `IssTheme` layers in exact lexical nesting order.
pub(crate) fn current_active_token_table_for_viewport(vp_w: f32, vp_h: f32) -> Arc<TokenTable> {
    if !has_active_iss_theme() {
        return TokenTable::empty();
    }
    let is_default_vp = (vp_w - 1280.0).abs() < 0.5 && (vp_h - 720.0).abs() < 0.5;
    crate::frame_context::FrameContext::with(|ctx| {
        let stack = ctx.theme_token_stack.borrow();
        let Some(top) = stack.last() else {
            return TokenTable::empty();
        };
        if is_default_vp || stack.iter().all(|e| e.legacy_theme.is_none()) {
            return Arc::clone(&top.merged);
        }
        let mut merged = TokenTable::empty();
        for entry in stack.iter() {
            let layer = match &entry.legacy_theme {
                Some(t) => t.to_token_table_with_viewport(vp_w, vp_h),
                None => Arc::clone(&entry.tokens),
            };
            merged = TokenTable::merge_over(&merged, &layer);
        }
        merged
    })
}

/// Passes the active merged `Arc<TokenTable>` and any legacy [`IssTheme`] references to `f`
/// (zero allocation when no theme provider is active).
pub(crate) fn with_active_theme_and_tokens<R>(
    vp_w: f32,
    vp_h: f32,
    f: impl FnOnce(Option<&Arc<TokenTable>>, &[&IssTheme]) -> R,
) -> R {
    if !has_active_iss_theme() {
        return f(None, &[]);
    }
    let table = current_active_token_table_for_viewport(vp_w, vp_h);
    crate::frame_context::FrameContext::with(|ctx| {
        let borrow = ctx.theme_token_stack.borrow();
        let refs: Vec<&IssTheme> = borrow
            .iter()
            .filter_map(|e| e.legacy_theme.as_deref())
            .collect();
        f(Some(&table), &refs)
    })
}

/// Passes a slice of currently active scoped [`IssTheme`] references to `f`
/// (zero allocation when no theme provider is active).
pub(crate) fn with_active_theme_refs<R>(f: impl FnOnce(&[&IssTheme]) -> R) -> R {
    if !has_active_iss_theme() {
        return f(&[]);
    }
    crate::frame_context::FrameContext::with(|ctx| {
        let borrow = ctx.theme_token_stack.borrow();
        let refs: Vec<&IssTheme> = borrow
            .iter()
            .filter_map(|e| e.legacy_theme.as_deref())
            .collect();
        f(&refs)
    })
}

/// Resolves theme-variable bindings on `style` against the currently active thread-local
/// `TokenTable` / [`IssTheme`] inheritance stack (plus CSS `var(--x, fallback)` literals).
pub(crate) fn resolve_with_active_theme(style: &IssStyle) -> IssStyle {
    if !style.has_theme_tokens() {
        return style.clone();
    }
    let (vp_w, vp_h) = crate::selector_ctx::current_media_viewport_dims();
    with_active_theme_and_tokens(vp_w, vp_h, |tokens, refs| {
        let mut ctx = iss_core::EvalCtx::from_themes(refs);
        if let Some(t) = tokens {
            ctx = ctx.with_token_table(t);
        }
        iss_core::evaluate(&style.as_style_ref(), &ctx)
    })
}

/// RAII guard pushing a scoped [`TokenTable`] or [`IssTheme`] onto the current thread's token stack.
pub(crate) struct IssThemeTokenGuard {
    active: bool,
}

impl IssThemeTokenGuard {
    #[cfg(test)]
    #[inline]
    pub(crate) fn enter(theme: impl IntoThemeTokens) -> Self {
        Self::enter_input(theme.into_theme_tokens())
    }

    #[inline]
    pub(crate) fn enter_input(input: ThemeTokensInput) -> Self {
        crate::frame_context::FrameContext::with(|ctx| {
            let mut st = ctx.theme_token_stack.borrow_mut();
            let merged = match st.last() {
                Some(prev) => TokenTable::merge_over(&prev.merged, &input.tokens),
                None => Arc::clone(&input.tokens),
            };
            st.push(crate::frame_context::ThemeTokenEntry {
                tokens: input.tokens,
                merged,
                legacy_theme: input.legacy_theme,
            });
            ctx.theme_token_depth.set(ctx.theme_token_depth.get() + 1);
        });
        Self { active: true }
    }

    #[inline]
    pub(crate) fn enter_tokens(tokens: Arc<TokenTable>) -> Self {
        Self::enter_input(ThemeTokensInput::from_token_table(tokens))
    }
}

impl Drop for IssThemeTokenGuard {
    #[inline]
    fn drop(&mut self) {
        if self.active {
            let _ = crate::frame_context::FrameContext::try_with(|ctx| {
                ctx.theme_token_depth
                    .set(ctx.theme_token_depth.get().saturating_sub(1));
                ctx.theme_token_stack.borrow_mut().pop();
            });
        }
    }
}

/// Runs a closure with a scoped [`TokenTable`] or [`IssTheme`] token registry active on the current thread.
///
/// Accepts `Arc<TokenTable>` (including `define_tokens!::default_table()`), `TokenTable`,
/// `Arc<IssTheme>`, or `IssTheme`. Nested calls inherit parent tokens and override only tokens
/// declared in the inner scope, matching CSS custom property scoping.
pub fn with_iss_theme<R>(theme: impl IntoThemeTokens, f: impl FnOnce() -> R) -> R {
    let _g = IssThemeTokenGuard::enter_input(theme.into_theme_tokens());
    f()
}

/// Zero-visual scoped [`TokenTable`] / [`IssTheme`] token provider widget (`theme_provider(theme, child)`).
///
/// Propagates live Tailwind CSS v4 `@theme` custom properties and compile-time `define_tokens!`
/// tables to all descendant widgets during layout, draw, and event dispatch via `Arc<TokenTable>`
/// with zero recompilation and CSS-style nested inheritance.
pub struct IssThemeProvider<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    input: ThemeTokensInput,
}

impl<'a, Message, Theme, Renderer> IssThemeProvider<'a, Message, Theme, Renderer> {
    pub fn new(
        theme: impl IntoThemeTokens,
        content: impl Into<Element<'a, Message, Theme, Renderer>>,
    ) -> Self {
        Self {
            content: content.into(),
            input: theme.into_theme_tokens(),
        }
    }

    #[inline]
    pub fn tokens(&self) -> &Arc<TokenTable> {
        &self.input.tokens
    }

    #[inline]
    pub fn theme(&self) -> Option<&Arc<IssTheme>> {
        self.input.legacy_theme.as_ref()
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssThemeProvider<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<IssTransparentScopeTag>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(IssTransparentScopeState {
            theme_dark: None,
            dir_rtl: None,
            #[cfg(feature = "wgpu")]
            scope_hash: self.input.identity_hash() ^ 0x5448_454D_u64,
            #[cfg(feature = "wgpu")]
            has_override: true,
        })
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
        *tree.state.downcast_mut::<IssTransparentScopeState>() = IssTransparentScopeState {
            theme_dark: None,
            dir_rtl: None,
            #[cfg(feature = "wgpu")]
            scope_hash: self.input.identity_hash() ^ 0x5448_454D_u64,
            #[cfg(feature = "wgpu")]
            has_override: true,
        };
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let _g = IssThemeTokenGuard::enter_input(self.input.clone());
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
        let _g = IssThemeTokenGuard::enter_input(self.input.clone());
        operation.traverse(&mut |operation| {
            self.content
                .as_widget_mut()
                .operate(&mut tree.children[0], layout, renderer, operation);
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
        let _g = IssThemeTokenGuard::enter_input(self.input.clone());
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
        let _g = IssThemeTokenGuard::enter_input(self.input.clone());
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
        let _g = IssThemeTokenGuard::enter_input(self.input.clone());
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
        let _g = IssThemeTokenGuard::enter_input(self.input.clone());
        self.content
            .as_widget_mut()
            .overlay(&mut tree.children[0], layout, renderer, viewport, translation)
            .map(|inner| {
                ScopedOverlay::wrap(inner, OverlayScope::ThemeTokens(self.input.clone()))
            })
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

/// Wraps a subtree in a scoped [`TokenTable`] or [`IssTheme`] token provider (`theme_provider(theme, child)`).
///
/// Accepts `Arc<TokenTable>` (such as `define_tokens!::default_table()`), `TokenTable`,
/// `Arc<IssTheme>`, or `IssTheme`. All descendant widgets referencing typed `Token<T>`,
/// `(--var)`, or `[var(--var, fallback)]` resolve dynamically against the active token table
/// (inheriting unset tokens from outer providers) with zero recompilation.
pub fn theme_provider<'a, Message, Theme, Renderer>(
    theme: impl IntoThemeTokens,
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    IssThemeProvider::new(theme, content).into()
}

/// Zero-visual scoped HiDPI scale wrapper widget (`scale_scope(scale, child)`) that propagates
/// the active display scale factor (e.g. `2.0` on Retina/HiDPI) to all descendant offscreen
/// compositing passes, shadows, transforms, filters, SVGs, and overlays.
pub struct IssScaleScope<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    scale: f32,
}

impl<'a, Message, Theme, Renderer> IssScaleScope<'a, Message, Theme, Renderer> {
    pub fn new(scale: f32, content: impl Into<Element<'a, Message, Theme, Renderer>>) -> Self {
        let clamped = if scale.is_finite() && scale >= 0.5 {
            scale.clamp(0.5, 4.0)
        } else {
            1.0
        };
        Self {
            content: content.into(),
            scale: clamped,
        }
    }

    #[inline]
    pub fn scale(&self) -> f32 {
        self.scale
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssScaleScope<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<IssTransparentScopeTag>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(IssTransparentScopeState {
            theme_dark: None,
            dir_rtl: None,
            #[cfg(feature = "wgpu")]
            scope_hash: u64::from(self.scale.to_bits()) ^ 0x5343_414C_0000_0000_u64,
            #[cfg(feature = "wgpu")]
            has_override: true,
        })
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
        *tree.state.downcast_mut::<IssTransparentScopeState>() = IssTransparentScopeState {
            theme_dark: None,
            dir_rtl: None,
            #[cfg(feature = "wgpu")]
            scope_hash: u64::from(self.scale.to_bits()) ^ 0x5343_414C_0000_0000_u64,
            #[cfg(feature = "wgpu")]
            has_override: true,
        };
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let _g = crate::effects::RenderScaleGuard::enter(self.scale);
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
        let _g = crate::effects::RenderScaleGuard::enter(self.scale);
        operation.traverse(&mut |operation| {
            self.content
                .as_widget_mut()
                .operate(&mut tree.children[0], layout, renderer, operation);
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
        let _g = crate::effects::RenderScaleGuard::enter(self.scale);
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
        let _g = crate::effects::RenderScaleGuard::enter(self.scale);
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
        let _g = crate::effects::RenderScaleGuard::enter(self.scale);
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
        let _g = crate::effects::RenderScaleGuard::enter(self.scale);
        self.content
            .as_widget_mut()
            .overlay(&mut tree.children[0], layout, renderer, viewport, translation)
            .map(|inner| ScopedOverlay::wrap(inner, OverlayScope::RenderScale(self.scale)))
    }
}

impl<'a, Message, Theme, Renderer> From<IssScaleScope<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(scope: IssScaleScope<'a, Message, Theme, Renderer>) -> Self {
        Element::new(scope)
    }
}

/// Wraps a subtree in a scoped HiDPI physical pixel scale factor (e.g. `scale_scope(2.0, content)`).
///
/// Sets the active render scale for all descendant offscreen passes (`opacity-*`, `mask-*`,
/// `overflow-hidden rounded-*`, `rotate-*`/`scale-*`, filters, shadows, and SVGs) and
/// automatically propagates it into Iced overlays (`Dialog`, `Popover`, `Select`, `Tooltip`).
pub fn scale_scope<'a, Message, Theme, Renderer>(
    scale: f32,
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    IssScaleScope::new(scale, content).into()
}

/// Transparent host wrapper ensuring every descendant Iced `Overlay` (`Dialog`, `Popover`,
/// `Command`, `Sheet`, `Select`, `Tooltip`) automatically enters `ScopedOverlay` so
/// `backdrop-blur-*` / `backdrop-*` frosted-glass scrims sample the live rendered base scene
/// across overlays on both `wgpu` and `tiny-skia`.
pub struct IssBackdropHost<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
}

impl<'a, Message, Theme, Renderer> IssBackdropHost<'a, Message, Theme, Renderer> {
    pub fn new(content: impl Into<Element<'a, Message, Theme, Renderer>>) -> Self {
        Self {
            content: content.into(),
        }
    }
}

#[cfg(feature = "wgpu")]
pub(crate) struct IssBackdropHostState {
    confirmed_device: Arc<std::sync::atomic::AtomicU64>,
    needs_handshake_redraw: std::cell::Cell<bool>,
    overlay_active: std::cell::Cell<bool>,
    base_event_epoch: u64,
    anim_frame_tick: std::cell::Cell<u64>,
}

#[cfg(feature = "wgpu")]
impl Default for IssBackdropHostState {
    fn default() -> Self {
        Self {
            confirmed_device: Arc::new(std::sync::atomic::AtomicU64::new(0)),
            needs_handshake_redraw: std::cell::Cell::new(true),
            overlay_active: std::cell::Cell::new(false),
            base_event_epoch: 0,
            anim_frame_tick: std::cell::Cell::new(0),
        }
    }
}

#[cfg(feature = "wgpu")]
#[inline]
pub(crate) fn is_backdrop_host_tree(tree: &Tree) -> bool {
    tree.tag == tree::Tag::of::<IssBackdropHostState>()
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssBackdropHost<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'static,
{
    fn tag(&self) -> tree::Tag {
        #[cfg(feature = "wgpu")]
        {
            tree::Tag::of::<IssBackdropHostState>()
        }
        #[cfg(not(feature = "wgpu"))]
        {
            tree::Tag::of::<IssTransparentScopeTag>()
        }
    }

    fn state(&self) -> tree::State {
        #[cfg(feature = "wgpu")]
        {
            tree::State::new(IssBackdropHostState::default())
        }
        #[cfg(not(feature = "wgpu"))]
        {
            tree::State::new(IssTransparentScopeState::default())
        }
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
        #[cfg(feature = "wgpu")]
        {
            let st = tree.state.downcast_mut::<IssBackdropHostState>();
            st.base_event_epoch = st.base_event_epoch.wrapping_add(1);
        }
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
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
        operation.traverse(&mut |operation| {
            self.content
                .as_widget_mut()
                .operate(&mut tree.children[0], layout, renderer, operation);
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
        #[cfg(feature = "wgpu")]
        let mut is_input_event = false;
        #[cfg(feature = "wgpu")]
        {
            let st = tree.state.downcast_mut::<IssBackdropHostState>();
            if matches!(event, Event::Window(iced::window::Event::RedrawRequested(_))) {
                if st.needs_handshake_redraw.replace(false)
                    && crate::gpu::current_live_gpu_device_epoch() == 0
                {
                    shell.request_redraw();
                }
            } else if matches!(
                event,
                Event::Mouse(
                    mouse::Event::WheelScrolled { .. }
                        | mouse::Event::ButtonPressed(_)
                        | mouse::Event::ButtonReleased(_)
                        | mouse::Event::CursorMoved { .. }
                        | mouse::Event::CursorLeft
                ) | Event::Keyboard(iced::keyboard::Event::KeyPressed { .. })
                    | Event::Window(iced::window::Event::Resized(_))
            ) {
                is_input_event = true;
            }
        }
        #[cfg(feature = "wgpu")]
        let was_captured_before = shell.is_event_captured();
        #[cfg(feature = "wgpu")]
        let prev_redraw = shell.redraw_request();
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
        #[cfg(feature = "wgpu")]
        {
            let base_consumed_or_dirtied = (!was_captured_before && shell.is_event_captured())
                || shell.redraw_request() != prev_redraw
                || matches!(event, Event::Window(iced::window::Event::Resized(_)));
            let st = tree.state.downcast_mut::<IssBackdropHostState>();
            if base_consumed_or_dirtied || (is_input_event && !st.overlay_active.get()) {
                st.base_event_epoch = st.base_event_epoch.wrapping_add(1);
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
        #[cfg(feature = "wgpu")]
        let _gpu_scope = {
            let cur_epoch = tree
                .state
                .downcast_ref::<IssBackdropHostState>()
                .confirmed_device
                .load(std::sync::atomic::Ordering::Relaxed);
            if cur_epoch != 0 {
                crate::gpu::ActiveGpuScopeGuard::enter(
                    crate::gpu::GpuDeviceContext::lookup_by_epoch(cur_epoch),
                )
            } else {
                crate::gpu::ActiveGpuScopeGuard::enter_current()
            }
        };
        #[cfg(feature = "wgpu")]
        let _f0_handshake_guard = {
            let st = tree.state.downcast_ref::<IssBackdropHostState>();
            let cur_epoch = st
                .confirmed_device
                .load(std::sync::atomic::Ordering::Relaxed);
            let live_epoch = crate::gpu::current_live_gpu_device_epoch();
            if cur_epoch == 0 || cur_epoch != live_epoch {
                crate::gpu::draw_gpu_device_handshake(renderer, Arc::clone(&st.confirmed_device));
            }
            // Compute a fast base-scene signature for persistent `OVERLAY_GPU_BACKDROP_CACHE`
            // reuse across unchanged warm modal frames.
            let b = layout.bounds();
            let theme_code: u64 = match current_theme_scope() {
                None => 0,
                Some(false) => 1,
                Some(true) => 2,
            };
            let mut sig: u64 = 0xcbf2_9ce4_8422_2325;
            let mix = |h: &mut u64, v: u64| {
                *h ^= v;
                *h = h.wrapping_mul(0x0100_0000_01b3);
            };
            mix(&mut sig, live_epoch);
            mix(&mut sig, st.base_event_epoch);
            mix(&mut sig, theme_code);
            mix(&mut sig, u64::from(crate::selector_ctx::current_effective_dark()));
            mix(&mut sig, current_theme_stack_hash());
            mix(&mut sig, u64::from(crate::selector_ctx::is_current_direction_rtl()));
            mix(&mut sig, u64::from(crate::selector_ctx::is_current_forced_colors()));
            mix(&mut sig, u64::from(b.width.round().to_bits()));
            mix(&mut sig, u64::from(b.height.round().to_bits()));
            mix(&mut sig, u64::from(viewport.width.round().to_bits()));
            mix(&mut sig, u64::from(viewport.height.round().to_bits()));
            let mut has_active_anim = false;
            if let Some(root_c) = tree.children.first() {
                let mut stack: Vec<&Tree> = Vec::with_capacity(32);
                stack.push(root_c);
                let mut visited: usize = 0;
                const MAX_WALK_NODES: usize = 512;
                while let Some(node) = stack.pop() {
                    visited += 1;
                    if visited > MAX_WALK_NODES {
                        has_active_anim = true;
                        break;
                    }
                    mix(&mut sig, node.children.len() as u64);
                    if let Some(bst) = crate::iss_box::downcast_box_tree_state(node) {
                        let vhash = bst
                            .resolve_cache
                            .borrow()
                            .as_ref()
                            .map_or(bst.visual_hash, |c| c.visual_hash);
                        mix(&mut sig, vhash);
                        let live_bits = u64::from(bst.live_hover)
                            | (u64::from(bst.live_pressed) << 1)
                            | (u64::from(bst.live_focused) << 2)
                            | (u64::from(bst.live_focus_visible) << 3)
                            | (u64::from(bst.live_focus_within) << 4);
                        mix(&mut sig, live_bits);
                        if let Some(ref sel) = bst.selector {
                            mix(
                                &mut sig,
                                u64::from(sel.forced_states.0) | (u64::from(sel.last_hidden) << 32),
                            );
                        }
                        if let Some(ref tr) = bst.transition {
                            mix(&mut sig, tr.frame_epoch);
                            if tr.active.is_some() {
                                has_active_anim = true;
                            }
                        }
                        if let Some(ref anim) = bst.animation {
                            mix(&mut sig, anim.frame_epoch);
                            has_active_anim = true;
                        }
                    }
                    for child in &node.children {
                        stack.push(child);
                    }
                }
            }
            if has_active_anim {
                let tick = st.anim_frame_tick.get().wrapping_add(1);
                st.anim_frame_tick.set(tick);
                mix(&mut sig, tick);
            }
            crate::gpu::set_overlay_base_scene_sig(sig);
            crate::gpu::FrameZeroHandshakeGuard::enter(cur_epoch == 0 && live_epoch == 0)
        };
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
        #[cfg(feature = "wgpu")]
        let device_epoch = tree
            .state
            .downcast_ref::<IssBackdropHostState>()
            .confirmed_device
            .load(std::sync::atomic::Ordering::Relaxed);
        #[cfg(not(feature = "wgpu"))]
        let device_epoch = 0u64;
        let ov = self
            .content
            .as_widget_mut()
            .overlay(&mut tree.children[0], layout, renderer, viewport, translation)
            .map(|inner| ScopedOverlay::wrap(inner, OverlayScope::Backdrop(device_epoch)));
        #[cfg(feature = "wgpu")]
        {
            tree.state
                .downcast_ref::<IssBackdropHostState>()
                .overlay_active
                .set(ov.is_some());
            if ov.is_none() {
                crate::gpu::GpuDeviceContext::clear_overlay_backdrop_cache_for_epoch(device_epoch);
            }
        }
        ov
    }
}

impl<'a, Message, Theme, Renderer> From<IssBackdropHost<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'static,
{
    fn from(host: IssBackdropHost<'a, Message, Theme, Renderer>) -> Self {
        Element::new(host)
    }
}

/// Wraps a subtree so any descendant Iced `Overlay` (`Dialog`, `Popover`, `Command`, `Sheet`)
/// automatically enables cross-overlay frosted-glass `backdrop-blur-*` / `backdrop-*` on both
/// `wgpu` and `tiny-skia`.
pub fn backdrop_host<'a, Message, Theme, Renderer>(
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'static,
{
    IssBackdropHost::new(content).into()
}
