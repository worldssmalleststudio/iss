//! Unified [`iced::advanced::Widget`] implementation for [`IssBox`].

use iced::advanced::image as adv_image;
use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::text as adv_text;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::font::Font;
use iced::widget::image as widget_image;
use iced::{mouse, Event, Length, Point, Rectangle, Size, Vector};

use iss_core::{PointerEvents, Visibility};

use crate::container_query::{
    compute_container_content_width, ContainerQueryGuard, PendingLayoutOverrideGuard,
};
use crate::decorators::{current_z_pass, subtree_has_escaping_z, ZPassGuard};
use crate::interactivity::{
    cursor_with_custom_to_iced_interaction, is_pointer_events_suppressed,
    subtree_has_pointer_events_auto, PointerEventsGuard,
};
use crate::selector_box::{selector_widget_size, style_may_be_hidden};
use crate::selector_ctx::{AncestorScopeGuard, SuppressNativeChildSurfaceGuard};
use crate::theme_scope::{OverlayScope, ScopedOverlay};

use super::{
    is_focus_relevant_event, operate_box_content, sync_box_focus_state, FocusReportGuard, IssBox,
    IssBoxMode, IssBoxTreeState, IssDynamicBoxTag, PosMode,
};

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssBox<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: adv_text::Renderer<Font = Font>
        + adv_image::Renderer<Handle = widget_image::Handle>
        + 'static,
{
    fn tag(&self) -> tree::Tag {
        if self.is_dynamic() {
            tree::Tag::of::<IssDynamicBoxTag>()
        } else {
            tree::Tag::of::<IssBoxTreeState>()
        }
    }

    fn state(&self) -> tree::State {
        tree::State::new(self.make_initial_tree_state())
    }

    fn children(&self) -> Vec<Tree> {
        if self.has_pseudo() {
            vec![Tree::new(&self.content), Tree::empty(), Tree::empty()]
        } else {
            vec![Tree::new(&self.content)]
        }
    }

    fn diff(&self, tree: &mut Tree) {
        let st = tree.state.downcast_mut::<IssBoxTreeState>();
        match &self.mode {
            IssBoxMode::Static(cfg) => {
                st.meta = cfg.meta;
                st.selector = None;
                st.transition = None;
                st.animation = None;
            }
            IssBoxMode::Dynamic(dyn_state) => {
                st.meta = dyn_state.initial_meta();
                if !dyn_state.has_transition {
                    st.transition = None;
                }
                if !dyn_state.has_animation {
                    st.animation = None;
                }
                let attrs = if dyn_state.forced_state.attrs().is_empty() {
                    None
                } else {
                    Some(dyn_state.forced_state.attrs().into())
                };
                if let Some(sel) = st.selector.as_deref_mut() {
                    sel.markers = *dyn_state.base_style.selector_markers();
                    sel.forced_states = dyn_state.forced_state.flags();
                    sel.forced_attrs = attrs;
                    sel.is_empty = dyn_state.is_empty;
                    sel.may_be_hidden = style_may_be_hidden(&dyn_state.base_style);
                } else {
                    st.selector = Some(Box::new(crate::selector_ctx::IssSelectorTreeState::new(
                        *dyn_state.base_style.selector_markers(),
                        dyn_state.forced_state.flags(),
                        attrs,
                        dyn_state.is_empty,
                        style_may_be_hidden(&dyn_state.base_style),
                    )));
                }
            }
        }
        if self.has_pseudo() {
            if tree.children.len() == 3 {
                tree.children[0].diff(&self.content);
            } else {
                tree.children = vec![Tree::new(&self.content), Tree::empty(), Tree::empty()];
            }
        } else {
            tree.diff_children(std::slice::from_ref(&self.content));
        }
    }

    fn size(&self) -> Size<Length> {
        match &self.mode {
            IssBoxMode::Static(cfg) => {
                if cfg.visibility == Visibility::Collapse {
                    return Size::new(Length::Fixed(0.0), Length::Fixed(0.0));
                }
                if cfg.pos_mode == PosMode::Absolute {
                    return Size::new(Length::Fill, Length::Fill);
                }
                Self::box_size_hint(cfg)
            }
            IssBoxMode::Dynamic(dyn_state) => {
                let hint = (!dyn_state.has_pseudo && !self.has_wrapped_scrollable)
                    .then(|| self.content.as_widget().size_hint());
                selector_widget_size(&dyn_state.base_style, hint)
            }
        }
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        // Resolve style in one pass (zero-cost borrow on static path; live evaluation on dynamic).
        let (
            owned_cfg,
            is_hidden,
            is_query_container,
            container_name,
            layout_override,
            inflow_pseudos,
            abs_pseudos,
            self_states,
            desc_states,
            desc_attrs,
        ) = {
            let resolved = self.resolve(tree, None, true, true);
            let meta = resolved.cfg.as_ref().meta;
            let st = tree.state.downcast_mut::<IssBoxTreeState>();
            st.meta = meta;
            if let Some(sel) = st.selector.as_deref_mut() {
                sel.last_hidden = resolved.is_hidden;
            }
            if let Some(target) = resolved.transition_target {
                st.reconcile_transition(*target, None);
            }
            if self.has_animation() {
                let active_anim = (!resolved.is_hidden
                    && resolved.cfg.as_ref().visibility == Visibility::Visible)
                    .then_some(resolved.active_animation)
                    .flatten();
                st.reconcile_animation(active_anim, None);
            }
            if resolved.is_hidden || resolved.cfg.as_ref().visibility == Visibility::Collapse {
                return layout::Node::new(Size::ZERO);
            }
            let owned = match resolved.cfg {
                super::ResolvedCfg::Borrowed(_) => None,
                super::ResolvedCfg::Owned(c) => Some(c),
            };
            (
                owned,
                resolved.is_hidden,
                resolved.is_query_container,
                resolved.container_name,
                resolved.layout_override,
                resolved.inflow_pseudos,
                resolved.abs_pseudos,
                resolved.self_states,
                resolved.desc_states,
                resolved.desc_attrs,
            )
        };
        let _ = is_hidden;

        let (_anc_guard, _cq_guard, _layout_ov_guard) = match &self.mode {
            IssBoxMode::Static(_) => (
                None,
                ContainerQueryGuard::none(),
                PendingLayoutOverrideGuard::none(),
            ),
            IssBoxMode::Dynamic(dyn_state) => {
                let cfg_ref = owned_cfg.as_deref().expect("dynamic mode owns cfg");
                let sref = dyn_state.base_style.as_style_ref();
                let anc = AncestorScopeGuard::enter(
                    *sref.selector_markers(),
                    self_states,
                    desc_states,
                    dyn_state.forced_state.attrs().to_vec(),
                    desc_attrs,
                    sref.descendant_entries(),
                    sref.direct_child_entries(),
                    dyn_state.content_is_layout_delegate,
                    dyn_state.forced_state.theme_scope_raw(),
                );
                let cq = if is_query_container {
                    let cq_w = compute_container_content_width(cfg_ref, limits);
                    ContainerQueryGuard::enter(
                        cq_w,
                        container_name.as_ref().map(iss_core::InlineStr::as_str),
                    )
                } else {
                    ContainerQueryGuard::none()
                };
                let lov = match layout_override {
                    Some(ov) => PendingLayoutOverrideGuard::enter(ov),
                    None => PendingLayoutOverrideGuard::none(),
                };
                (Some(anc), cq, lov)
            }
        };

        // Split borrow cleanly for static vs dynamic config.
        let Self {
            content,
            mode,
            has_wrapped_scrollable,
        } = self;
        let has_wrapped = *has_wrapped_scrollable;
        let cfg_ref: &super::IssBoxConfig = match (&*mode, &owned_cfg) {
            (IssBoxMode::Static(c), None) => c,
            (_, Some(c)) => c,
            _ => unreachable!(),
        };

        // Helper closure to call `layout_with_margin_parts` without borrowing `self.mode` mutably.
        let mut layout_surface_outer =
            |child_trees: &mut [Tree], lim: &layout::Limits| -> (layout::Node, Size) {
                Self::layout_with_margin_parts(
                    content,
                    has_wrapped,
                    cfg_ref,
                    child_trees,
                    renderer,
                    lim,
                    inflow_pseudos.as_ref(),
                )
            };

        let zoom_opt = cfg_ref.active_zoom();
        let (snode, outer_size) = if let Some(z) = zoom_opt {
            if z <= 1e-4 {
                return layout::Node::new(Size::ZERO);
            }
            let inv_z = 1.0 / z;
            let unzoomed_limits = layout::Limits::new(
                Size::new(limits.min().width * inv_z, limits.min().height * inv_z),
                Size::new(limits.max().width * inv_z, limits.max().height * inv_z),
            );
            let (snode, unzoomed_outer) = layout_surface_outer(&mut tree.children, &unzoomed_limits);
            let pos = snode.bounds().position();
            let shifted = snode.move_to(Point::new((pos.x * z).round(), (pos.y * z).round()));
            let zoomed_outer = Size::new(
                (unzoomed_outer.width * z).round(),
                (unzoomed_outer.height * z).round(),
            );
            (shifted, zoomed_outer)
        } else {
            match cfg_ref.pos_mode {
                PosMode::None => layout_surface_outer(&mut tree.children, limits),
                PosMode::Relative => {
                    let ref_size = limits.max();
                    let (snode, outer_size) = layout_surface_outer(&mut tree.children, limits);
                    let dx = match (
                        cfg_ref.pos_left.and_then(|o| o.resolve(ref_size.width)),
                        cfg_ref.pos_right.and_then(|o| o.resolve(ref_size.width)),
                    ) {
                        (Some(l), _) => l,
                        (None, Some(r)) => -r,
                        (None, None) => 0.0,
                    };
                    let dy = match (
                        cfg_ref.pos_top.and_then(|o| o.resolve(ref_size.height)),
                        cfg_ref.pos_bottom.and_then(|o| o.resolve(ref_size.height)),
                    ) {
                        (Some(t), _) => t,
                        (None, Some(b)) => -b,
                        (None, None) => 0.0,
                    };
                    let pos = snode.bounds().position();
                    let shifted = snode.move_to(Point::new(pos.x + dx, pos.y + dy));
                    (shifted, outer_size)
                }
                PosMode::Absolute => {
                    let stack_size = limits.max();
                    let child_hint = Self::box_size_hint(cfg_ref);
                    let left_px = cfg_ref.pos_left.and_then(|o| o.resolve(stack_size.width));
                    let right_px = cfg_ref.pos_right.and_then(|o| o.resolve(stack_size.width));
                    let top_px = cfg_ref.pos_top.and_then(|o| o.resolve(stack_size.height));
                    let bottom_px = cfg_ref.pos_bottom.and_then(|o| o.resolve(stack_size.height));

                    let (min_w, max_w) = match (left_px, right_px) {
                        (Some(l), Some(r)) => {
                            let avail = (stack_size.width - l - r).max(0.0);
                            if matches!(child_hint.width, Length::Fixed(_)) {
                                (0.0, avail)
                            } else {
                                (avail, avail)
                            }
                        }
                        _ => (0.0, stack_size.width.max(0.0)),
                    };
                    let (min_h, max_h) = match (top_px, bottom_px) {
                        (Some(t), Some(b)) => {
                            let avail = (stack_size.height - t - b).max(0.0);
                            if matches!(child_hint.height, Length::Fixed(_)) {
                                (0.0, avail)
                            } else {
                                (avail, avail)
                            }
                        }
                        _ => (0.0, stack_size.height.max(0.0)),
                    };

                    let child_limits =
                        layout::Limits::new(Size::new(min_w, min_h), Size::new(max_w, max_h));
                    let (snode, box_size) = layout_surface_outer(&mut tree.children, &child_limits);

                    let x = match (left_px, right_px) {
                        (Some(l), _) => l,
                        (None, Some(r)) => stack_size.width - r - box_size.width,
                        (None, None) => 0.0,
                    };
                    let y = match (top_px, bottom_px) {
                        (Some(t), _) => t,
                        (None, Some(b)) => stack_size.height - b - box_size.height,
                        (None, None) => 0.0,
                    };
                    let pos = snode.bounds().position();
                    let shifted = snode.move_to(Point::new(pos.x + x, pos.y + y));
                    (shifted, stack_size)
                }
            }
        };

        if let Some(ref abs) = abs_pseudos {
            if !abs.is_empty() && tree.children.len() >= 3 {
                let sb = snode.bounds();
                let pad_box = Rectangle {
                    x: sb.x + cfg_ref.border_pad.left,
                    y: sb.y + cfg_ref.border_pad.top,
                    width: (sb.width - cfg_ref.border_pad.left - cfg_ref.border_pad.right).max(0.0),
                    height: (sb.height - cfg_ref.border_pad.top - cfg_ref.border_pad.bottom)
                        .max(0.0),
                };
                let host_pad = [
                    cfg_ref.user_pad.top,
                    cfg_ref.user_pad.right,
                    cfg_ref.user_pad.bottom,
                    cfg_ref.user_pad.left,
                ];
                let abs_before_node = if let Some(ref ps) = abs.before {
                    Self::layout_abs_pseudo(
                        ps,
                        abs.rtl,
                        &mut tree.children[1],
                        renderer,
                        pad_box,
                        host_pad,
                    )
                } else {
                    layout::Node::new(Size::ZERO)
                };
                let abs_after_node = if let Some(ref ps) = abs.after {
                    Self::layout_abs_pseudo(
                        ps,
                        abs.rtl,
                        &mut tree.children[2],
                        renderer,
                        pad_box,
                        host_pad,
                    )
                } else {
                    layout::Node::new(Size::ZERO)
                };
                return layout::Node::with_children(
                    outer_size,
                    vec![snode, abs_before_node, abs_after_node],
                );
            }
        }

        layout::Node::with_children(outer_size, vec![snode])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let Some(surface_layout) = layout.children().next() else {
            return;
        };
        let Some(content_layout) = surface_layout.children().next() else {
            return;
        };
        let surface_bounds = surface_layout.bounds();

        let (visible, _anc_guard, _cq_guard) = match &self.mode {
            IssBoxMode::Static(cfg) => (
                cfg.visibility == Visibility::Visible,
                None,
                ContainerQueryGuard::none(),
            ),
            IssBoxMode::Dynamic(dyn_state) => {
                let resolved = self.resolve(tree, None, false, false);
                let cfg = resolved.cfg.as_ref();
                if resolved.is_hidden || cfg.visibility != Visibility::Visible {
                    return;
                }
                let sref = dyn_state.base_style.as_style_ref();
                let anc = AncestorScopeGuard::enter(
                    *sref.selector_markers(),
                    resolved.self_states,
                    resolved.desc_states,
                    dyn_state.forced_state.attrs().to_vec(),
                    resolved.desc_attrs,
                    sref.descendant_entries(),
                    sref.direct_child_entries(),
                    dyn_state.content_is_layout_delegate,
                    dyn_state.forced_state.theme_scope_raw(),
                );
                let cq = if resolved.is_query_container {
                    let insets = cfg.border_pad.left
                        + cfg.border_pad.right
                        + cfg.user_pad.left
                        + cfg.user_pad.right;
                    ContainerQueryGuard::enter(
                        (surface_bounds.width - insets).max(0.0),
                        resolved
                            .container_name
                            .as_ref()
                            .map(iss_core::InlineStr::as_str),
                    )
                } else {
                    ContainerQueryGuard::none()
                };
                (true, Some(anc), cq)
            }
        };
        if !visible {
            return;
        }
        let is_dynamic = self.is_dynamic();
        let is_layout_delegate = matches!(
            &self.mode,
            IssBoxMode::Dynamic(d) if d.content_is_layout_delegate
        );
        operate_box_content(
            tree,
            &mut self.content,
            surface_bounds,
            content_layout,
            renderer,
            operation,
            is_dynamic,
            is_layout_delegate,
        );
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
        let Some(surface_layout) = layout.children().next() else {
            return;
        };
        let Some(content_layout) = surface_layout.children().next() else {
            return;
        };
        let surface_bounds = surface_layout.bounds();
        let is_cursor_left = matches!(event, Event::Mouse(mouse::Event::CursorLeft));
        let redraw_now = match event {
            Event::Window(iced::window::Event::RedrawRequested(now)) => Some(*now),
            _ => None,
        };

        // Inverse-map cursor through active 2D/3D transform & CSS zoom so hover/active hit-testing
        // matches the visually transformed box across both backends.
        let (pre_inv_cursor, pre_shifted_vp) = match &self.mode {
            IssBoxMode::Static(cfg) => {
                cfg.inverse_map_cursor_and_viewport(cursor, viewport, surface_bounds)
            }
            IssBoxMode::Dynamic(dyn_state) => {
                dyn_state.base_inverse_map_cursor_and_viewport(cursor, viewport, surface_bounds)
            }
        };
        let pre_hit_bounds = surface_bounds
            .intersection(&pre_shifted_vp)
            .unwrap_or_else(|| Rectangle::with_size(Size::ZERO));

        // Capture previous interactive states before updating.
        let (prev_hover, prev_pressed, prev_focused) = {
            let st = tree.state.downcast_ref::<IssBoxTreeState>();
            (st.live_hover, st.live_pressed, st.live_focused)
        };

        let static_pe_none = matches!(
            &self.mode,
            IssBoxMode::Static(cfg) if cfg.pointer_events == Some(PointerEvents::None)
        );
        let pre_suppressed = static_pe_none || is_pointer_events_suppressed();
        let pre_is_over = !is_cursor_left && !pre_suppressed && pre_inv_cursor.is_over(pre_hit_bounds);

        {
            let st = tree.state.downcast_mut::<IssBoxTreeState>();
            st.live_hover = pre_is_over;
            match event {
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if pre_is_over => {
                    st.live_pressed = true;
                }
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    st.live_pressed = false;
                }
                _ => {}
            }
        }

        // Resolve config (zero-cost borrow for Static, live evaluation for Dynamic).
        let (
            owned_cfg,
            is_hidden,
            is_query_container,
            container_name,
            self_states,
            desc_states,
            desc_attrs,
            mut pre_transition_target,
            pre_active_animation,
        ) = {
            let resolved = self.resolve(tree, None, false, false);
            let owned = match resolved.cfg {
                super::ResolvedCfg::Borrowed(_) => None,
                super::ResolvedCfg::Owned(c) => Some(c),
            };
            (
                owned,
                resolved.is_hidden,
                resolved.is_query_container,
                resolved.container_name,
                resolved.self_states,
                resolved.desc_states,
                resolved.desc_attrs,
                resolved.transition_target,
                resolved.active_animation,
            )
        };

        let cfg_ref: &super::IssBoxConfig = match (&self.mode, &owned_cfg) {
            (IssBoxMode::Static(c), None) => c,
            (_, Some(c)) => c,
            _ => unreachable!(),
        };

        // Reconcile 2D/3D transform, CSS zoom & pointer-events suppression against resolved config.
        let (tx_cursor, tx_viewport) =
            cfg_ref.inverse_map_cursor_and_viewport(cursor, viewport, surface_bounds);
        let hit_bounds = surface_bounds
            .intersection(&tx_viewport)
            .unwrap_or_else(|| Rectangle::with_size(Size::ZERO));

        let (_pe_guard, suppressed, eff_cursor) =
            if cfg_ref.pointer_events != Some(PointerEvents::None)
                && !is_pointer_events_suppressed()
            {
                (None, false, tx_cursor)
            } else if cfg_ref.pointer_events.is_some() {
                let (g, s, c) = PointerEventsGuard::enter(cfg_ref.pointer_events, tx_cursor);
                (Some(g), s, c)
            } else {
                (None, true, mouse::Cursor::Unavailable)
            };

        let final_is_over = !is_cursor_left
            && !is_hidden
            && cfg_ref.visibility == Visibility::Visible
            && !suppressed
            && eff_cursor.is_over(hit_bounds);
        {
            let st = tree.state.downcast_mut::<IssBoxTreeState>();
            st.live_hover = final_is_over;
            if (is_hidden || cfg_ref.visibility != Visibility::Visible || suppressed)
                && matches!(
                    event,
                    Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                )
            {
                st.live_pressed = prev_pressed;
            }
            // ALWAYS request redraw whenever hovered, active, or focused flips in either direction!
            if st.live_hover != prev_hover
                || st.live_pressed != prev_pressed
                || st.live_focused != prev_focused
            {
                shell.request_redraw();
            }
        }

        if is_hidden || cfg_ref.visibility != Visibility::Visible {
            if self.has_transition() {
                let target = if final_is_over != pre_is_over {
                    self.resolve(tree, None, false, false).transition_target
                } else {
                    pre_transition_target.take()
                };
                if let Some(t) = target {
                    let st = tree.state.downcast_mut::<IssBoxTreeState>();
                    if st.reconcile_transition(*t, redraw_now) {
                        shell.request_redraw();
                    }
                }
            }
            if self.has_animation() {
                tree.state.downcast_mut::<IssBoxTreeState>().animation = None;
            }
            return;
        }
        if suppressed
            && matches!(event, Event::Mouse(_) | Event::Touch(_))
            && !subtree_has_pointer_events_auto(&tree.children[0])
        {
            if self.has_transition() || self.has_animation() {
                let (target, active_anim) = if final_is_over != pre_is_over {
                    let r = self.resolve(tree, None, false, false);
                    (r.transition_target, r.active_animation)
                } else {
                    (pre_transition_target.take(), pre_active_animation)
                };
                let st = tree.state.downcast_mut::<IssBoxTreeState>();
                if self.has_transition() {
                    if let Some(t) = target {
                        if st.reconcile_transition(*t, redraw_now) {
                            shell.request_redraw();
                        }
                    }
                }
                if self.has_animation() && st.reconcile_animation(active_anim, redraw_now) {
                    shell.request_redraw();
                }
            }
            return;
        }

        let (_anc_guard, _cq_guard) = match &self.mode {
            IssBoxMode::Static(_) => (None, ContainerQueryGuard::none()),
            IssBoxMode::Dynamic(dyn_state) => {
                let sref = dyn_state.base_style.as_style_ref();
                let anc = AncestorScopeGuard::enter(
                    *sref.selector_markers(),
                    self_states,
                    desc_states,
                    dyn_state.forced_state.attrs().to_vec(),
                    desc_attrs,
                    sref.descendant_entries(),
                    sref.direct_child_entries(),
                    dyn_state.content_is_layout_delegate,
                    dyn_state.forced_state.theme_scope_raw(),
                );
                let cq = if is_query_container {
                    let insets = cfg_ref.border_pad.left
                        + cfg_ref.border_pad.right
                        + cfg_ref.user_pad.left
                        + cfg_ref.user_pad.right;
                    ContainerQueryGuard::enter(
                        (surface_bounds.width - insets).max(0.0),
                        container_name.as_ref().map(iss_core::InlineStr::as_str),
                    )
                } else {
                    ContainerQueryGuard::none()
                };
                (Some(anc), cq)
            }
        };

        let wheel_delta = if !suppressed && cfg_ref.is_scrollable {
            match event {
                Event::Mouse(mouse::Event::WheelScrolled { delta }) => Some(*delta),
                _ => None,
            }
        } else {
            None
        };
        let child_viewport = if cfg_ref.clip_x || cfg_ref.clip_y {
            Self::axis_clip_bounds(cfg_ref, surface_bounds, &tx_viewport)
                .unwrap_or_else(|| Rectangle::with_size(Size::ZERO))
        } else {
            tx_viewport
        };
        let overscroll_x = cfg_ref.overscroll_x;
        let overscroll_y = cfg_ref.overscroll_y;

        let _persp_guard = cfg_ref.push_child_perspective(surface_bounds);
        let focus_guard = FocusReportGuard::enter();
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            content_layout,
            eff_cursor,
            renderer,
            clipboard,
            shell,
            &child_viewport,
        );
        drop(_persp_guard);
        let focus_report = focus_guard.finish();
        if self.is_dynamic() {
            let is_layout_delegate = matches!(
                &self.mode,
                IssBoxMode::Dynamic(d) if d.content_is_layout_delegate
            );
            let focus_changed = sync_box_focus_state(
                tree,
                &mut self.content,
                content_layout,
                renderer,
                focus_report,
                is_focus_relevant_event(event),
                is_layout_delegate,
            );
            if focus_changed {
                shell.request_redraw();
            }
        }

        // Reconcile live CSS `transition-*` and `animate-*` AFTER child update so self
        // hover/active/focus, child focus, and `motion-reduce:animate-none` drive smooth frames
        // on `RedrawRequested(now)` while dropping to `0%` idle CPU (`RedrawRequest::Wait`) at rest.
        if self.has_transition() || self.has_animation() {
            let post = self.resolve(tree, None, false, false);
            let st = tree.state.downcast_mut::<IssBoxTreeState>();
            if self.has_transition() {
                if let Some(t) = post.transition_target.or(pre_transition_target) {
                    if st.reconcile_transition(*t, redraw_now) {
                        shell.request_redraw();
                    }
                }
            }
            if self.has_animation() && st.reconcile_animation(post.active_animation, redraw_now) {
                shell.request_redraw();
            }
        }

        if shell.is_event_captured() {
            return;
        }
        if let Some(delta) = wheel_delta {
            if eff_cursor.is_over(surface_bounds) {
                let (dx, dy) = match delta {
                    mouse::ScrollDelta::Lines { x, y } | mouse::ScrollDelta::Pixels { x, y } => {
                        (x, y)
                    }
                };
                if (dx.abs() > 0.0 && Self::blocks_overscroll(overscroll_x))
                    || (dy.abs() > 0.0 && Self::blocks_overscroll(overscroll_y))
                {
                    shell.capture_event();
                }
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
        let mut l_children = layout.children();
        let Some(surface_layout) = l_children.next() else {
            return;
        };
        let abs_before_layout = l_children.next();
        let abs_after_layout = l_children.next();
        let surface_bounds = surface_layout.bounds();

        // Inverse-transform cursor through active 2D/3D transform & CSS zoom BEFORE live hover evaluation.
        let (pre_inv_cursor, pre_shifted_vp) = match &self.mode {
            IssBoxMode::Static(cfg) => {
                cfg.inverse_map_cursor_and_viewport(cursor, viewport, surface_bounds)
            }
            IssBoxMode::Dynamic(dyn_state) => {
                dyn_state.base_inverse_map_cursor_and_viewport(cursor, viewport, surface_bounds)
            }
        };
        let pre_hit_bounds = surface_bounds
            .intersection(&pre_shifted_vp)
            .unwrap_or_else(|| Rectangle::with_size(Size::ZERO));
        let cursor_over = !is_pointer_events_suppressed() && pre_inv_cursor.is_over(pre_hit_bounds);

        // Single resolve pass using live `cursor_over` directly (never OR'ing stale `live_hover`).
        let resolved = self.resolve(tree, Some(cursor_over), false, true);
        let cfg = resolved.cfg.as_ref();
        if resolved.is_hidden || cfg.visibility != Visibility::Visible {
            return;
        }

        let (eff_cursor, hit_vp) =
            cfg.inverse_map_cursor_and_viewport(cursor, viewport, surface_bounds);

        let (_anc_guard, _cq_guard, _suppress_guard) = match &self.mode {
            IssBoxMode::Static(_) => (None, ContainerQueryGuard::none(), None),
            IssBoxMode::Dynamic(dyn_state) => {
                let sref = dyn_state.base_style.as_style_ref();
                let anc = AncestorScopeGuard::enter(
                    *sref.selector_markers(),
                    resolved.self_states,
                    resolved.desc_states,
                    dyn_state.forced_state.attrs().to_vec(),
                    resolved.desc_attrs,
                    sref.descendant_entries(),
                    sref.direct_child_entries(),
                    dyn_state.content_is_layout_delegate,
                    dyn_state.forced_state.theme_scope_raw(),
                );
                let cq = if resolved.is_query_container {
                    let insets = cfg.border_pad.left
                        + cfg.border_pad.right
                        + cfg.user_pad.left
                        + cfg.user_pad.right;
                    ContainerQueryGuard::enter(
                        (surface_bounds.width - insets).max(0.0),
                        resolved
                            .container_name
                            .as_ref()
                            .map(iss_core::InlineStr::as_str),
                    )
                } else {
                    ContainerQueryGuard::none()
                };
                let sup = resolved
                    .suppress_native_child
                    .then(|| SuppressNativeChildSurfaceGuard::enter(true));
                (Some(anc), cq, sup)
            }
        };

        let child_tree = &tree.children[0];
        let inflow = resolved.inflow_pseudos.as_ref();

        // Negative z-index absolute pseudos behind host.
        if let Some(ref abs) = resolved.abs_pseudos {
            Self::draw_abs_pseudos_behind(
                abs,
                tree,
                abs_before_layout,
                abs_after_layout,
                renderer,
                theme,
                style,
                eff_cursor,
                viewport,
            );
        }

        if let Some(target_z) = current_z_pass() {
            if cfg.meta.has_position && cfg.meta.z_explicit {
                if cfg.meta.z_index != target_z {
                    return;
                }
                let _guard = ZPassGuard::set(None);
                self.draw_surface_and_ring(
                    cfg,
                    tree,
                    inflow,
                    renderer,
                    theme,
                    style,
                    surface_layout,
                    eff_cursor,
                    &hit_vp,
                    viewport,
                );
                if let Some(ref abs) = resolved.abs_pseudos {
                    Self::draw_abs_pseudos_above(
                        cfg,
                        abs,
                        tree,
                        surface_bounds,
                        abs_before_layout,
                        abs_after_layout,
                        renderer,
                        theme,
                        style,
                        eff_cursor,
                        viewport,
                    );
                }
                return;
            }
            if cfg.meta.isolated {
                if target_z != 0 {
                    return;
                }
                let _guard = ZPassGuard::set(None);
                self.draw_surface_and_ring(
                    cfg,
                    tree,
                    inflow,
                    renderer,
                    theme,
                    style,
                    surface_layout,
                    eff_cursor,
                    &hit_vp,
                    viewport,
                );
                if let Some(ref abs) = resolved.abs_pseudos {
                    Self::draw_abs_pseudos_above(
                        cfg,
                        abs,
                        tree,
                        surface_bounds,
                        abs_before_layout,
                        abs_after_layout,
                        renderer,
                        theme,
                        style,
                        eff_cursor,
                        viewport,
                    );
                }
                return;
            }
            if target_z != 0 {
                if subtree_has_escaping_z(child_tree, target_z) {
                    let child_style = renderer::Style {
                        text_color: cfg.text_color.unwrap_or(style.text_color),
                    };
                    let content_layout = surface_layout.children().next().unwrap();
                    if cfg.clip_x || cfg.clip_y {
                        if let Some(clip_bounds) =
                            Self::axis_clip_bounds(cfg, surface_bounds, viewport)
                        {
                            renderer.with_layer(clip_bounds, |renderer| {
                                self.content.as_widget().draw(
                                    child_tree,
                                    renderer,
                                    theme,
                                    &child_style,
                                    content_layout,
                                    eff_cursor,
                                    &clip_bounds,
                                );
                            });
                        }
                    } else {
                        self.content.as_widget().draw(
                            child_tree,
                            renderer,
                            theme,
                            &child_style,
                            content_layout,
                            eff_cursor,
                            viewport,
                        );
                    }
                }
                return;
            }
        }

        let _iso_guard = if cfg.meta.isolated {
            Some(ZPassGuard::set(None))
        } else {
            None
        };
        self.draw_surface_and_ring(
            cfg,
            tree,
            inflow,
            renderer,
            theme,
            style,
            surface_layout,
            eff_cursor,
            &hit_vp,
            viewport,
        );

        // Non-negative z-index absolute pseudos above host.
        if let Some(ref abs) = resolved.abs_pseudos {
            Self::draw_abs_pseudos_above(
                cfg,
                abs,
                tree,
                surface_bounds,
                abs_before_layout,
                abs_after_layout,
                renderer,
                theme,
                style,
                eff_cursor,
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
        let Some(surface_layout) = layout.children().next() else {
            return mouse::Interaction::None;
        };
        let Some(content_layout) = surface_layout.children().next() else {
            return mouse::Interaction::None;
        };
        let surface_bounds = surface_layout.bounds();

        let (pre_inv_cursor, pre_shifted_vp) = match &self.mode {
            IssBoxMode::Static(cfg) => {
                cfg.inverse_map_cursor_and_viewport(cursor, viewport, surface_bounds)
            }
            IssBoxMode::Dynamic(dyn_state) => {
                dyn_state.base_inverse_map_cursor_and_viewport(cursor, viewport, surface_bounds)
            }
        };
        let pre_hit_bounds = surface_bounds
            .intersection(&pre_shifted_vp)
            .unwrap_or_else(|| Rectangle::with_size(Size::ZERO));
        let cursor_over = !is_pointer_events_suppressed() && pre_inv_cursor.is_over(pre_hit_bounds);

        let resolved = self.resolve(tree, Some(cursor_over), false, false);
        let cfg = resolved.cfg.as_ref();
        if resolved.is_hidden || cfg.visibility != Visibility::Visible {
            return mouse::Interaction::None;
        }

        let (tx_cursor, tx_viewport) =
            cfg.inverse_map_cursor_and_viewport(cursor, viewport, surface_bounds);

        let (_pe_guard, suppressed, eff_cursor) =
            if cfg.pointer_events != Some(PointerEvents::None) && !is_pointer_events_suppressed() {
                (None, false, tx_cursor)
            } else if cfg.pointer_events.is_some() {
                let (g, s, c) = PointerEventsGuard::enter(cfg.pointer_events, tx_cursor);
                (Some(g), s, c)
            } else {
                (None, true, mouse::Cursor::Unavailable)
            };
        if suppressed && !subtree_has_pointer_events_auto(&tree.children[0]) {
            return mouse::Interaction::None;
        }

        let (_anc_guard, _cq_guard) = match &self.mode {
            IssBoxMode::Static(_) => (None, ContainerQueryGuard::none()),
            IssBoxMode::Dynamic(dyn_state) => {
                let sref = dyn_state.base_style.as_style_ref();
                let anc = AncestorScopeGuard::enter(
                    *sref.selector_markers(),
                    resolved.self_states,
                    resolved.desc_states,
                    dyn_state.forced_state.attrs().to_vec(),
                    resolved.desc_attrs,
                    sref.descendant_entries(),
                    sref.direct_child_entries(),
                    dyn_state.content_is_layout_delegate,
                    dyn_state.forced_state.theme_scope_raw(),
                );
                let cq = if resolved.is_query_container {
                    let insets = cfg.border_pad.left
                        + cfg.border_pad.right
                        + cfg.user_pad.left
                        + cfg.user_pad.right;
                    ContainerQueryGuard::enter(
                        (surface_bounds.width - insets).max(0.0),
                        resolved
                            .container_name
                            .as_ref()
                            .map(iss_core::InlineStr::as_str),
                    )
                } else {
                    ContainerQueryGuard::none()
                };
                (Some(anc), cq)
            }
        };

        let child_viewport = if cfg.clip_x || cfg.clip_y {
            Self::axis_clip_bounds(cfg, surface_bounds, &tx_viewport)
                .unwrap_or_else(|| Rectangle::with_size(Size::ZERO))
        } else {
            tx_viewport
        };
        let _persp_guard = cfg.push_child_perspective(surface_bounds);
        let child_interaction = self.content.as_widget().mouse_interaction(
            &tree.children[0],
            content_layout,
            eff_cursor,
            &child_viewport,
            renderer,
        );
        drop(_persp_guard);
        if child_interaction != mouse::Interaction::None {
            return child_interaction;
        }
        if !suppressed {
            let hit_bounds = surface_bounds
                .intersection(&tx_viewport)
                .unwrap_or_else(|| Rectangle::with_size(Size::ZERO));
            if eff_cursor.is_over(hit_bounds) {
                if let Some(hc) = cfg.hover_cursor() {
                    return cursor_with_custom_to_iced_interaction(hc, None);
                }
                if let Some(cur) = cfg.cursor {
                    return cursor_with_custom_to_iced_interaction(cur, cfg.cursor_custom());
                }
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
        let surface_layout = layout.children().next()?;
        let content_layout = surface_layout.children().next()?;
        let surface_bounds = surface_layout.bounds();

        let (visible, tx_shift, overlay_scope) = match &self.mode {
            IssBoxMode::Static(cfg) => (
                cfg.visibility == Visibility::Visible,
                cfg.pure_2d_translation(surface_bounds),
                None,
            ),
            IssBoxMode::Dynamic(dyn_state) => {
                let resolved = self.resolve(tree, None, false, false);
                let cfg = resolved.cfg.as_ref();
                if resolved.is_hidden || cfg.visibility != Visibility::Visible {
                    return None;
                }
                let tx = cfg.pure_2d_translation(surface_bounds);
                let sref = dyn_state.base_style.as_style_ref();
                let markers = *sref.selector_markers();
                let desc_ops = sref.descendant_entries();
                let direct_ops = sref.direct_child_entries();
                let self_attrs = dyn_state.forced_state.attrs().to_vec();
                let theme_scope_raw = dyn_state.forced_state.theme_scope_raw();
                let cq = if resolved.is_query_container {
                    let insets = cfg.border_pad.left
                        + cfg.border_pad.right
                        + cfg.user_pad.left
                        + cfg.user_pad.right;
                    Some(((surface_bounds.width - insets).max(0.0), resolved.container_name))
                } else {
                    None
                };
                let needs_scope = !markers.is_empty()
                    || !resolved.self_states.is_empty()
                    || !resolved.desc_states.is_empty()
                    || !self_attrs.is_empty()
                    || !resolved.desc_attrs.is_empty()
                    || !desc_ops.is_empty()
                    || !direct_ops.is_empty()
                    || theme_scope_raw != 0
                    || cq.is_some();
                let scope = needs_scope.then(|| {
                    OverlayScope::Ancestor(Box::new(crate::theme_scope::AncestorOverlayScope {
                        markers,
                        self_states: resolved.self_states,
                        desc_states: resolved.desc_states,
                        self_attrs,
                        desc_attrs: resolved.desc_attrs,
                        descendant_ops: desc_ops,
                        direct_ops,
                        content_is_layout_delegate: dyn_state.content_is_layout_delegate,
                        theme_scope_raw,
                        container_query: cq,
                    }))
                });
                (true, tx, scope)
            }
        };
        if !visible {
            return None;
        }

        let next_translation = translation + tx_shift.unwrap_or(Vector::ZERO);
        match overlay_scope {
            Some(scope) => {
                let _g = match &scope {
                    OverlayScope::Ancestor(anc) => {
                        let ag = AncestorScopeGuard::enter(
                            anc.markers,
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
                            Some((w, name)) => ContainerQueryGuard::enter(
                                *w,
                                name.as_ref().map(iss_core::InlineStr::as_str),
                            ),
                            None => ContainerQueryGuard::none(),
                        };
                        (ag, cq)
                    }
                    _ => unreachable!(),
                };
                self.content
                    .as_widget_mut()
                    .overlay(
                        &mut tree.children[0],
                        content_layout,
                        renderer,
                        viewport,
                        next_translation,
                    )
                    .map(|inner| ScopedOverlay::wrap(inner, scope))
            }
            None => self
                .content
                .as_widget_mut()
                .overlay(
                    &mut tree.children[0],
                    content_layout,
                    renderer,
                    viewport,
                    next_translation,
                )
                .map(|inner| ScopedOverlay::wrap(inner, OverlayScope::Backdrop)),
        }
    }
}
