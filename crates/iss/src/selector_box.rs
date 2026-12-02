//! Dynamic selector-evaluating container widget ([`IssSelectorBox`]).
//!
//! Only instantiated when a widget declares `group`/`group/<name>`/`peer`/`peer/<name>` markers,
//! extended selector variants (`group-*`, `peer-*`, structural `first`/`last`/`odd`/`even`/`nth-*`,
//! `*:*`, `**:*`, `has-*`, `not-*`, `in-*`), or an explicit [`crate::IssNodeState`].
//! Plain widgets without extended selectors continue taking the zero-overhead native Iced
//! `Container` / `IssBox` fast paths.

use std::cell::RefCell;

use iced::advanced::image as adv_image;
use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::alignment;
use iced::widget::{container, image as widget_image, scrollable};
use iced::{mouse, Event, Length, Rectangle, Size, Vector};

use iss_core::{IssStyle, NodeAttr, NodeStateFlags, StyleOp, Visibility};

use crate::container_query::{
    compute_container_content_width, ContainerQueryGuard, DynamicLayoutOverride,
    PendingLayoutOverrideGuard,
};
use crate::iss_box::{IssBox, IssBoxConfig, IssItemMeta};
use crate::selector_ctx::{
    resolve_cascaded_style, snapshot_current_selector_env_with_theme, subtree_node_attrs,
    subtree_node_states, AncestorScopeGuard, IssNativeStyleHint, IssNodeState,
    IssSelectorTreeState, SuppressNativeChildSurfaceGuard,
};
use crate::widgets::build_iss_box_config_and_inner;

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

/// Shared [`IssBoxConfig`] builder for dynamic selector/pseudo host widgets
/// ([`IssSelectorBox`] and [`crate::IssPseudoBox`]).
pub(crate) fn build_selector_box_cfg(
    effective: &IssStyle,
    align_x_override: Option<alignment::Horizontal>,
    align_y_override: Option<alignment::Vertical>,
    skip_user_padding: bool,
    rtl: bool,
    content_is_layout_delegate: bool,
) -> IssBoxConfig {
    let sref = effective.as_style_ref();
    let has_hover_variant = !sref.variants().is_empty()
        && sref
            .variants()
            .iter()
            .any(|v| v.key.contains(iss_core::VariantKey::HOVER));
    let hover_state = if has_hover_variant {
        let hs = sref.hover_state();
        if hs.is_empty() { None } else { Some(hs) }
    } else {
        None
    };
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
        hover_state,
        content_is_layout_delegate,
    )
}

/// Shared `Widget::size` calculation for [`IssSelectorBox`] and [`crate::IssPseudoBox`].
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
            tag: <container::Container<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::tag(&self.inner),
            state: <container::Container<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::state(&self.inner),
            children: <container::Container<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::children(&self.inner),
        }]
    }

    #[inline]
    fn diff(&self, tree: &mut Tree) {
        *tree.state.downcast_mut::<IssNativeStyleHint>() = self.hint;
        let inner_tag = <container::Container<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::tag(&self.inner);
        if tree.children.len() == 1 && tree.children[0].tag == inner_tag {
            <container::Container<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::diff(&self.inner, &mut tree.children[0]);
        } else {
            tree.children = self.children();
        }
    }

    #[inline]
    fn size(&self) -> Size<Length> {
        <container::Container<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::size(&self.inner)
    }

    #[inline]
    fn size_hint(&self) -> Size<Length> {
        <container::Container<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::size_hint(&self.inner)
    }

    #[inline]
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        <container::Container<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::layout(
            &mut self.inner,
            &mut tree.children[0],
            renderer,
            limits,
        )
    }

    #[inline]
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        <container::Container<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::operate(
            &mut self.inner,
            &mut tree.children[0],
            layout,
            renderer,
            operation,
        );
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
        <container::Container<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::update(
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
        <container::Container<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::draw(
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
        <container::Container<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::mouse_interaction(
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
        <container::Container<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::overlay(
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

/// Drop guard ensuring the wrapped `Element` is always restored into the `RefCell` even on unwind.
struct RestoreContent<'r, 'a, Message, Theme, Renderer> {
    slot: &'r RefCell<Option<iced::Element<'a, Message, Theme, Renderer>>>,
    elem: Option<iced::Element<'a, Message, Theme, Renderer>>,
}

impl<'r, 'a, Message, Theme, Renderer> Drop for RestoreContent<'r, 'a, Message, Theme, Renderer> {
    fn drop(&mut self) {
        if let Some(el) = self.elem.take() {
            *self.slot.borrow_mut() = Some(el);
        }
    }
}

/// Container widget that evaluates Tailwind CSS v4 extended selectors (`group-*`, `peer-*`,
/// structural, `*:*`, `**:*`, `has-*`, `not-*`, `in-*`) live against [`crate::IssNodeState`] and
/// [`crate::IssGroupState`] while reusing [`IssBox`]'s full layout & rendering pipeline.
pub struct IssSelectorBox<'a, Message, Theme, Renderer> {
    content: RefCell<Option<iced::Element<'a, Message, Theme, Renderer>>>,
    base_style: Box<IssStyle>,
    align_x_override: Option<alignment::Horizontal>,
    align_y_override: Option<alignment::Vertical>,
    skip_user_padding: bool,
    forced_state: IssNodeState,
    content_is_layout_delegate: bool,
    is_empty: bool,
    is_direct_child_host: bool,
}

impl<'a, Message, Theme, Renderer> IssSelectorBox<'a, Message, Theme, Renderer> {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        content: iced::Element<'a, Message, Theme, Renderer>,
        base_style: IssStyle,
        align_x_override: Option<alignment::Horizontal>,
        align_y_override: Option<alignment::Vertical>,
        skip_user_padding: bool,
        forced_state: IssNodeState,
        content_is_layout_delegate: bool,
        is_empty: bool,
    ) -> Self {
        Self {
            content: RefCell::new(Some(content)),
            base_style: Box::new(base_style),
            align_x_override,
            align_y_override,
            skip_user_padding,
            forced_state,
            content_is_layout_delegate,
            is_empty,
            is_direct_child_host: false,
        }
    }

    /// Wraps a plain direct child inside a `*:*` parent so it receives inherited direct-child ops.
    pub(crate) fn direct_child_host(content: iced::Element<'a, Message, Theme, Renderer>) -> Self {
        let mut host = Self::new(
            content,
            IssStyle::EMPTY,
            None,
            None,
            false,
            IssNodeState::NONE,
            false,
            false,
        );
        host.is_direct_child_host = true;
        host
    }

    fn resolve_effective_style(
        &self,
        self_states: NodeStateFlags,
        desc_states: NodeStateFlags,
        desc_attrs: &[NodeAttr],
        child_hint: Option<IssNativeStyleHint>,
    ) -> (IssStyle, bool) {
        let (ctx, desc_ops, direct_ops) = snapshot_current_selector_env_with_theme(
            self_states,
            self.forced_state.attrs(),
            desc_states,
            desc_attrs,
            self.is_empty,
            self.forced_state.theme_scope_raw(),
        );
        let mut resolved = resolve_cascaded_style(&self.base_style, &ctx, &desc_ops, &direct_ops);
        if let Some(hint) = child_hint {
            hint.apply_onto(&mut resolved);
        }
        // Propagate `**:text-<color>` down to native Iced `Text` children via `renderer::Style`.
        if resolved.hot.text_color_opt().is_none() {
            for e in self.base_style.as_style_ref().descendant_entries() {
                if e.chain.is_empty() && e.key == iss_core::VariantKey::BASE {
                    if let StyleOp::TextColor(c) = e.op {
                        resolved.apply_op(StyleOp::TextColor(c));
                    }
                }
            }
        }
        (resolved, ctx.direction.is_rtl())
    }

    #[inline]
    fn direct_child_hint(&self, child_tree: &Tree) -> Option<IssNativeStyleHint> {
        if self.is_direct_child_host && child_tree.tag == tree::Tag::of::<IssNativeStyleHint>() {
            Some(*child_tree.state.downcast_ref::<IssNativeStyleHint>())
        } else {
            None
        }
    }

    fn build_cfg(&self, effective: &IssStyle, rtl: bool) -> IssBoxConfig {
        build_selector_box_cfg(
            effective,
            self.align_x_override,
            self.align_y_override,
            self.skip_user_padding,
            rtl,
            self.content_is_layout_delegate,
        )
    }

    fn with_tmp_box<R>(
        &self,
        cfg: IssBoxConfig,
        f: impl FnOnce(&mut IssBox<'a, Message, Theme, Renderer>) -> R,
    ) -> R {
        let elem = self
            .content
            .borrow_mut()
            .take()
            .expect("IssSelectorBox content slot occupied");
        let mut restore = RestoreContent {
            slot: &self.content,
            elem: None,
        };
        let mut tmp = IssBox::new(elem, cfg);
        let result = f(&mut tmp);
        restore.elem = Some(tmp.into_content());
        result
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssSelectorBox<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<IssSelectorTreeState>()
    }

    fn state(&self) -> tree::State {
        let attrs = if self.forced_state.attrs().is_empty() {
            None
        } else {
            Some(self.forced_state.attrs().into())
        };
        tree::State::new(IssSelectorTreeState::new(
            *self.base_style.selector_markers(),
            self.forced_state.flags(),
            attrs,
            self.is_empty,
            style_may_be_hidden(&self.base_style),
        ))
    }

    fn children(&self) -> Vec<Tree> {
        let borrow = self.content.borrow();
        let inner = borrow.as_ref().expect("IssSelectorBox content present");
        let init_meta = self.build_cfg(&self.base_style, false).meta;
        let box_tree = Tree {
            tag: tree::Tag::of::<IssItemMeta>(),
            state: tree::State::new(init_meta),
            children: vec![Tree::new(inner)],
        };
        vec![box_tree]
    }

    fn diff(&self, tree: &mut Tree) {
        let st = tree.state.downcast_mut::<IssSelectorTreeState>();
        st.markers = *self.base_style.selector_markers();
        st.forced_states = self.forced_state.flags();
        st.forced_attrs = if self.forced_state.attrs().is_empty() {
            None
        } else {
            Some(self.forced_state.attrs().into())
        };
        st.is_empty = self.is_empty;
        st.may_be_hidden = style_may_be_hidden(&self.base_style);
        let init_meta = self.build_cfg(&self.base_style, false).meta;
        let borrow = self.content.borrow();
        let inner = borrow.as_ref().expect("IssSelectorBox content present");
        if tree.children.len() == 1 && tree.children[0].tag == tree::Tag::of::<IssItemMeta>() {
            *tree.children[0].state.downcast_mut::<IssItemMeta>() = init_meta;
            tree.children[0].diff_children(std::slice::from_ref(inner));
        } else {
            tree.children = vec![Tree {
                tag: tree::Tag::of::<IssItemMeta>(),
                state: tree::State::new(init_meta),
                children: vec![Tree::new(inner)],
            }];
        }
    }

    fn size(&self) -> Size<Length> {
        let hint = self
            .content
            .borrow()
            .as_ref()
            .map(|c| c.as_widget().size_hint());
        selector_widget_size(&self.base_style, hint)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let child_tree = &tree.children[0].children[0];
        let desc_states = subtree_node_states(child_tree);
        let desc_attrs = subtree_node_attrs(child_tree);
        let child_hint = self.direct_child_hint(child_tree);
        let self_states = tree
            .state
            .downcast_ref::<IssSelectorTreeState>()
            .effective_self_states();
        let (effective, rtl) =
            self.resolve_effective_style(self_states, desc_states, &desc_attrs, child_hint);
        let is_hidden = effective.is_hidden() || effective.is_sr_only();
        tree.state.downcast_mut::<IssSelectorTreeState>().last_hidden = is_hidden;
        if is_hidden {
            return layout::Node::new(Size::ZERO);
        }
        let cfg = self.build_cfg(&effective, rtl);
        *tree.children[0].state.downcast_mut::<IssItemMeta>() = cfg.meta;

        let sref = self.base_style.as_style_ref();
        let direct_ops = sref.direct_child_entries();
        let desc_ops = sref.descendant_entries();
        let _guard = AncestorScopeGuard::enter(
            *sref.selector_markers(),
            self_states,
            desc_states,
            self.forced_state.attrs().to_vec(),
            desc_attrs,
            desc_ops,
            direct_ops,
            self.content_is_layout_delegate,
            self.forced_state.theme_scope_raw(),
        );
        let _cq_guard = if effective.is_query_container() {
            let cq_w = compute_container_content_width(&cfg, limits);
            ContainerQueryGuard::enter(cq_w, effective.container_name())
        } else {
            ContainerQueryGuard::none()
        };
        let _layout_ov_guard = if self.content_is_layout_delegate {
            PendingLayoutOverrideGuard::enter(DynamicLayoutOverride::from_style(&effective))
        } else {
            PendingLayoutOverrideGuard::none()
        };

        self.with_tmp_box(cfg, |tmp| {
            <IssBox<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::layout(
                tmp,
                &mut tree.children[0],
                renderer,
                limits,
            )
        })
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let surface_bounds = layout
            .children()
            .next()
            .map_or_else(|| layout.bounds(), |l| l.bounds());
        let child_tree = &tree.children[0].children[0];
        let desc_states = subtree_node_states(child_tree);
        let desc_attrs = subtree_node_attrs(child_tree);
        let child_hint = self.direct_child_hint(child_tree);
        let self_states = tree
            .state
            .downcast_ref::<IssSelectorTreeState>()
            .effective_self_states();
        let (effective, rtl) =
            self.resolve_effective_style(self_states, desc_states, &desc_attrs, child_hint);
        let cfg = self.build_cfg(&effective, rtl);
        let sref = self.base_style.as_style_ref();
        let _guard = AncestorScopeGuard::enter(
            *sref.selector_markers(),
            self_states,
            desc_states,
            self.forced_state.attrs().to_vec(),
            desc_attrs,
            sref.descendant_entries(),
            sref.direct_child_entries(),
            self.content_is_layout_delegate,
            self.forced_state.theme_scope_raw(),
        );
        let _cq_guard = if effective.is_query_container() {
            let insets =
                cfg.border_pad.left + cfg.border_pad.right + cfg.user_pad.left + cfg.user_pad.right;
            ContainerQueryGuard::enter(
                (surface_bounds.width - insets).max(0.0),
                effective.container_name(),
            )
        } else {
            ContainerQueryGuard::none()
        };
        self.with_tmp_box(cfg, |tmp| {
            <IssBox<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::operate(
                tmp,
                &mut tree.children[0],
                layout,
                renderer,
                operation,
            );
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
        let surface_bounds = layout
            .children()
            .next()
            .map_or_else(|| layout.bounds(), |l| l.bounds());
        let is_over = cursor.is_over(surface_bounds);
        {
            let st = tree.state.downcast_mut::<IssSelectorTreeState>();
            st.live_hover = is_over;
            match event {
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if is_over => {
                    st.live_pressed = true;
                }
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    st.live_pressed = false;
                }
                _ => {}
            }
        }
        let child_tree = &tree.children[0].children[0];
        let desc_states = subtree_node_states(child_tree);
        let desc_attrs = subtree_node_attrs(child_tree);
        let child_hint = self.direct_child_hint(child_tree);
        let self_states = tree
            .state
            .downcast_ref::<IssSelectorTreeState>()
            .effective_self_states();
        let (effective, rtl) =
            self.resolve_effective_style(self_states, desc_states, &desc_attrs, child_hint);
        if effective.is_hidden() || effective.is_sr_only() {
            return;
        }
        let cfg = self.build_cfg(&effective, rtl);
        let sref = self.base_style.as_style_ref();
        let _guard = AncestorScopeGuard::enter(
            *sref.selector_markers(),
            self_states,
            desc_states,
            self.forced_state.attrs().to_vec(),
            desc_attrs,
            sref.descendant_entries(),
            sref.direct_child_entries(),
            self.content_is_layout_delegate,
            self.forced_state.theme_scope_raw(),
        );
        let _cq_guard = if effective.is_query_container() {
            let insets =
                cfg.border_pad.left + cfg.border_pad.right + cfg.user_pad.left + cfg.user_pad.right;
            ContainerQueryGuard::enter(
                (surface_bounds.width - insets).max(0.0),
                effective.container_name(),
            )
        } else {
            ContainerQueryGuard::none()
        };
        self.with_tmp_box(cfg, |tmp| {
            <IssBox<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::update(
                tmp,
                &mut tree.children[0],
                event,
                layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        });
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
        let surface_bounds = layout
            .children()
            .next()
            .map_or_else(|| layout.bounds(), |l| l.bounds());
        let child_tree = &tree.children[0].children[0];
        let desc_states = subtree_node_states(child_tree);
        let desc_attrs = subtree_node_attrs(child_tree);
        let child_hint = self.direct_child_hint(child_tree);
        let mut self_states = tree
            .state
            .downcast_ref::<IssSelectorTreeState>()
            .effective_self_states();
        if cursor.is_over(surface_bounds) {
            self_states = self_states.union(NodeStateFlags::HOVER);
        }
        let (effective, rtl) =
            self.resolve_effective_style(self_states, desc_states, &desc_attrs, child_hint);
        if effective.is_hidden() || effective.is_sr_only() {
            return;
        }
        let cfg = self.build_cfg(&effective, rtl);
        let sref = self.base_style.as_style_ref();
        let _guard = AncestorScopeGuard::enter(
            *sref.selector_markers(),
            self_states,
            desc_states,
            self.forced_state.attrs().to_vec(),
            desc_attrs,
            sref.descendant_entries(),
            sref.direct_child_entries(),
            self.content_is_layout_delegate,
            self.forced_state.theme_scope_raw(),
        );
        let _cq_guard = if effective.is_query_container() {
            let insets =
                cfg.border_pad.left + cfg.border_pad.right + cfg.user_pad.left + cfg.user_pad.right;
            ContainerQueryGuard::enter(
                (surface_bounds.width - insets).max(0.0),
                effective.container_name(),
            )
        } else {
            ContainerQueryGuard::none()
        };
        let _suppress = SuppressNativeChildSurfaceGuard::enter(child_hint.is_some());
        self.with_tmp_box(cfg, |tmp| {
            <IssBox<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::draw(
                tmp,
                &tree.children[0],
                renderer,
                theme,
                style,
                layout,
                cursor,
                viewport,
            );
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
        let surface_bounds = layout
            .children()
            .next()
            .map_or_else(|| layout.bounds(), |l| l.bounds());
        let child_tree = &tree.children[0].children[0];
        let desc_states = subtree_node_states(child_tree);
        let desc_attrs = subtree_node_attrs(child_tree);
        let child_hint = self.direct_child_hint(child_tree);
        let mut self_states = tree
            .state
            .downcast_ref::<IssSelectorTreeState>()
            .effective_self_states();
        if cursor.is_over(surface_bounds) {
            self_states = self_states.union(NodeStateFlags::HOVER);
        }
        let (effective, rtl) =
            self.resolve_effective_style(self_states, desc_states, &desc_attrs, child_hint);
        let cfg = self.build_cfg(&effective, rtl);
        let sref = self.base_style.as_style_ref();
        let _guard = AncestorScopeGuard::enter(
            *sref.selector_markers(),
            self_states,
            desc_states,
            self.forced_state.attrs().to_vec(),
            desc_attrs,
            sref.descendant_entries(),
            sref.direct_child_entries(),
            self.content_is_layout_delegate,
            self.forced_state.theme_scope_raw(),
        );
        let _cq_guard = if effective.is_query_container() {
            let insets =
                cfg.border_pad.left + cfg.border_pad.right + cfg.user_pad.left + cfg.user_pad.right;
            ContainerQueryGuard::enter(
                (surface_bounds.width - insets).max(0.0),
                effective.container_name(),
            )
        } else {
            ContainerQueryGuard::none()
        };
        self.with_tmp_box(cfg, |tmp| {
            <IssBox<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::mouse_interaction(
                tmp,
                &tree.children[0],
                layout,
                cursor,
                viewport,
                renderer,
            )
        })
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let surface_layout = layout.children().next()?;
        let content_layout = surface_layout.children().next()?;
        self.content.get_mut().as_mut()?.as_widget_mut().overlay(
            &mut tree.children[0].children[0],
            content_layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message, Theme, Renderer> From<IssSelectorBox<'a, Message, Theme, Renderer>>
    for iced::Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    fn from(b: IssSelectorBox<'a, Message, Theme, Renderer>) -> Self {
        iced::Element::new(b)
    }
}
