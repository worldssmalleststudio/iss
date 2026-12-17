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

use iss_core::{PointerEvents, Resize, UserSelect, Visibility};

use crate::container_query::{
    compute_container_content_size, ContainerQueryGuard, PendingLayoutOverrideGuard,
};
use crate::decorators::{current_z_pass, subtree_has_escaping_z, ZPassGuard};
use crate::interactivity::{
    cursor_with_custom_to_iced_interaction, is_pointer_events_suppressed,
    subtree_has_pointer_events_auto, PointerEventsGuard,
};
use crate::selector_box::{selector_widget_size, style_may_be_hidden};
use crate::selector_ctx::{
    AncestorScopeGuard, DescendantHoverObserverGuard, StaticForwardGuard,
    SuppressNativeChildSurfaceGuard,
};
use crate::theme_scope::{IssThemeTokenGuard, OverlayScope, ScopedOverlay};

use super::{
    inverse_translate_cursor, is_focus_relevant_event, operate_box_content, shift_viewport,
    sync_box_focus_state, FocusReportGuard, IssBox, IssBoxConfig, IssBoxMode, IssBoxTreeState,
    IssDynamicBoxTag, PosMode, ResizeDragState,
};

#[inline]
fn static_hover_states(hover: bool, pressed: bool) -> iss_core::NodeStateFlags {
    let mut f = iss_core::NodeStateFlags::NONE;
    if hover {
        f = f.union(iss_core::NodeStateFlags::HOVER);
    }
    if pressed {
        f = f.union(iss_core::NodeStateFlags::ACTIVE);
    }
    f
}

#[inline]
fn pseudo_pointer_events_none_flags(abs: Option<&super::AbsPseudos>) -> (bool, bool) {
    match abs {
        Some(a) => (
            a.before
                .as_ref()
                .is_some_and(|s| s.get_pointer_events() == Some(PointerEvents::None)),
            a.after
                .as_ref()
                .is_some_and(|s| s.get_pointer_events() == Some(PointerEvents::None)),
        ),
        None => (false, false),
    }
}

#[inline]
fn cached_pseudo_pe_none_flags(tree: &Tree) -> (bool, bool) {
    let st = tree.state.downcast_ref::<IssBoxTreeState>();
    let borrow = st.resolve_cache.borrow();
    pseudo_pointer_events_none_flags(borrow.as_deref().and_then(|c| c.abs_pseudos.as_ref()))
}

#[inline]
fn rect_cursor_hit(cursor: mouse::Cursor, rect: Rectangle, viewport: &Rectangle) -> bool {
    rect.width > 0.0
        && rect.height > 0.0
        && rect.intersection(viewport).is_some_and(|hb| cursor.is_over(hb))
}

#[inline]
fn rect_point_hit(point: Point, rect: Rectangle, viewport: &Rectangle) -> bool {
    rect.width > 0.0
        && rect.height > 0.0
        && rect.intersection(viewport).is_some_and(|hb| hb.contains(point))
}

/// Tests whether `cursor` hits `surface_bounds` OR either active `::before` / `::after`
/// pseudo-element layout rect (unless that pseudo explicitly sets `pointer-events: none`).
#[inline]
fn cursor_over_surface_or_pseudos(
    cursor: mouse::Cursor,
    viewport: &Rectangle,
    surface_bounds: Rectangle,
    abs_before_bounds: Option<Rectangle>,
    abs_after_bounds: Option<Rectangle>,
    before_pe_none: bool,
    after_pe_none: bool,
) -> bool {
    if rect_cursor_hit(cursor, surface_bounds, viewport) {
        return true;
    }
    if !before_pe_none
        && let Some(b) = abs_before_bounds
            && rect_cursor_hit(cursor, b, viewport) {
                return true;
            }
    if !after_pe_none
        && let Some(a) = abs_after_bounds
            && rect_cursor_hit(cursor, a, viewport) {
                return true;
            }
    false
}

#[inline]
fn point_over_surface_or_pseudos(
    point: Point,
    viewport: &Rectangle,
    surface_bounds: Rectangle,
    abs_before_bounds: Option<Rectangle>,
    abs_after_bounds: Option<Rectangle>,
    before_pe_none: bool,
    after_pe_none: bool,
) -> bool {
    if rect_point_hit(point, surface_bounds, viewport) {
        return true;
    }
    if !before_pe_none
        && let Some(b) = abs_before_bounds
            && rect_point_hit(point, b, viewport) {
                return true;
            }
    if !after_pe_none
        && let Some(a) = abs_after_bounds
            && rect_point_hit(point, a, viewport) {
                return true;
            }
    false
}

/// When `cursor` is outside `surface_bounds` (and `content_bounds`) yet hits an active,
/// pointer-enabled `::before` or `::after` pseudo-element rect (e.g. an Ariakit zero-dead-zone
/// hit bridge `before:absolute before:inset-x-0 before:bottom-full before:h-2`), projects
/// (clamps) `cursor` onto the nearest interior point of `content_bounds` (clipped to
/// `child_viewport`) so wrapped interactive children (`Button`, `MouseArea`, nested `IssBox`,
/// etc.) receive real hover, press, click, draw-time hover states, and `mouse_interaction`.
///
/// Returns `(forwarded_cursor, Some(clamped_point))` when projected, or `(cursor, None)` when
/// passed through unmodified.
#[inline]
#[allow(clippy::too_many_arguments)]
fn forward_child_cursor_through_pseudos(
    cursor: mouse::Cursor,
    viewport: &Rectangle,
    surface_bounds: Rectangle,
    content_bounds: Rectangle,
    child_viewport: &Rectangle,
    abs_before_bounds: Option<Rectangle>,
    abs_after_bounds: Option<Rectangle>,
    before_pe_none: bool,
    after_pe_none: bool,
) -> (mouse::Cursor, Option<Point>) {
    if rect_cursor_hit(cursor, content_bounds, child_viewport)
        || rect_cursor_hit(cursor, surface_bounds, viewport)
    {
        return (cursor, None);
    }
    let over_before = !before_pe_none
        && abs_before_bounds.is_some_and(|b| rect_cursor_hit(cursor, b, viewport));
    let over_after = !after_pe_none
        && abs_after_bounds.is_some_and(|a| rect_cursor_hit(cursor, a, viewport));
    if !over_before && !over_after {
        return (cursor, None);
    }
    let Some(p) = cursor.position() else {
        return (cursor, None);
    };
    let Some(cb) = content_bounds.intersection(child_viewport) else {
        return (cursor, None);
    };
    if !cb.x.is_finite()
        || !cb.y.is_finite()
        || !cb.width.is_finite()
        || !cb.height.is_finite()
        || cb.width <= 0.0
        || cb.height <= 0.0
    {
        return (cursor, None);
    }
    let inset_x = (0.5_f32).min(cb.width * 0.5);
    let inset_y = (0.5_f32).min(cb.height * 0.5);
    let clamped = Point {
        x: p.x.clamp(cb.x + inset_x, cb.x + cb.width - inset_x),
        y: p.y.clamp(cb.y + inset_y, cb.y + cb.height - inset_y),
    };
    (mouse::Cursor::Available(clamped), Some(clamped))
}

/// Evaluates whether `cursor` passes all active ancestor `clip-path` geometries AND this box's
/// own resolved `clip-path` geometry (`contains_point`).
#[inline]
fn resolve_box_clip(
    cfg: &IssBoxConfig,
    surface_bounds: Rectangle,
) -> Option<(Rectangle, iss_core::values::ResolvedClipGeometry)> {
    let shape = cfg.clip_path()?;
    let ref_box = crate::backend::clip_mask::clip_reference_box(
        shape,
        surface_bounds,
        cfg.border_widths,
        cfg.user_pad,
        cfg.margin,
    );
    let geom = shape.resolve(ref_box.width, ref_box.height);
    (!geom.is_none()).then_some((ref_box, geom))
}

#[inline]
fn cursor_passes_clip(
    cursor: mouse::Cursor,
    own_clip: Option<&(Rectangle, iss_core::values::ResolvedClipGeometry)>,
) -> bool {
    let Some(pt) = cursor.position() else {
        return false;
    };
    if !crate::backend::clip_mask::point_inside_ancestor_clips(pt) {
        return false;
    }
    if let Some((ref_box, geom)) = own_clip {
        return geom.contains_point([pt.x - ref_box.x, pt.y - ref_box.y]);
    }
    true
}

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
            IssBoxMode::Static(_) | IssBoxMode::StaticLogical(_) => {
                let rtl = crate::selector_ctx::is_current_direction_rtl();
                let cfg = self.mode.static_cfg().expect("static cfg");
                let opts_hash =
                    super::compute_static_diff_opts_hash(cfg, self.has_wrapped_scrollable);
                let unchanged = st.selector.is_none()
                    && st.last_rtl == rtl
                    && st.last_diff_opts_hash == opts_hash
                    && st.last_diff_style.as_ref() == Some(&cfg.source_spec);
                if !unchanged {
                    st.diff_epoch = st.diff_epoch.wrapping_add(1);
                    st.meta = cfg.meta;
                    st.cond_flags = 0;
                    st.visual_hash = cfg.visual_hash(true, true, true);
                    st.last_rtl = rtl;
                    st.last_diff_style = Some(cfg.source_spec.clone());
                    st.last_diff_opts_hash = opts_hash;
                    st.selector = None;
                    st.transition = None;
                    st.animation = None;
                    *st.resolve_cache.borrow_mut() = None;
                }
            }
            IssBoxMode::Dynamic(dyn_state) => {
                let opts_hash = super::compute_dynamic_diff_opts_hash(
                    &dyn_state.forced_state,
                    dyn_state.align_x_override,
                    dyn_state.align_y_override,
                    dyn_state.skip_user_padding,
                    dyn_state.is_empty,
                    dyn_state.has_pseudo,
                    dyn_state.content_is_layout_delegate,
                    dyn_state.is_direct_child_host,
                    self.has_wrapped_scrollable,
                );
                let unchanged = st.selector.is_some()
                    && st.last_diff_opts_hash == opts_hash
                    && st.last_diff_style.as_ref() == Some(dyn_state.base_style.as_ref());
                if !unchanged {
                    st.diff_epoch = st.diff_epoch.wrapping_add(1);
                    st.meta = dyn_state.initial_meta();
                    st.cond_flags = dyn_state.cond_flags;
                    st.last_diff_style = Some((*dyn_state.base_style).clone());
                    st.last_diff_opts_hash = opts_hash;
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
                        sel.markers = dyn_state.base_style.selector_markers();
                        sel.forced_states = dyn_state.forced_state.flags();
                        sel.forced_attrs = attrs;
                        sel.is_empty = dyn_state.is_empty;
                        sel.may_be_hidden = style_may_be_hidden(&dyn_state.base_style);
                        sel.hover_sensitive = dyn_state.has_hover_effect;
                        sel.has_single_pass_hazard = dyn_state.has_single_pass_hazard;
                    } else {
                        st.selector = Some(Box::new(
                            crate::selector_ctx::IssSelectorTreeState::new(
                                dyn_state.base_style.selector_markers(),
                                dyn_state.forced_state.flags(),
                                attrs,
                                dyn_state.is_empty,
                                style_may_be_hidden(&dyn_state.base_style),
                            )
                            .with_hints(
                                dyn_state.has_hover_effect,
                                dyn_state.has_single_pass_hazard,
                            ),
                        ));
                    }
                }
            }
        }
        if self.has_pseudo() {
            if tree.children.len() == 3 {
                tree.children[0].diff(&self.content);
            } else {
                tree.children = vec![Tree::new(&self.content), Tree::empty(), Tree::empty()];
            }
        } else if tree.children.len() == 3 {
            tree.children[0].diff(&self.content);
        } else {
            tree.diff_children(std::slice::from_ref(&self.content));
        }
        let flags = tree
            .state
            .downcast_ref::<IssBoxTreeState>()
            .compute_subtree_flags(&tree.children);
        tree.state.downcast_mut::<IssBoxTreeState>().subtree_flags = flags;
    }

    fn size(&self) -> Size<Length> {
        match &self.mode {
            IssBoxMode::Static(_) | IssBoxMode::StaticLogical(_) => {
                let cfg = self.mode.static_cfg().expect("static cfg");
                if cfg.visibility == Visibility::Collapse {
                    return Size::new(Length::Fixed(0.0), Length::Fixed(0.0));
                }
                if matches!(cfg.pos_mode, PosMode::Absolute | PosMode::Fixed) {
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
        let _vp_guard = crate::frame_context::LiveViewportGuard::enter_if_unset(
            limits.max().width,
            limits.max().height,
        );
        // Resolve style in one pass (zero-cost borrow on static path; env-keyed cache on dynamic).
        let cached_rc = {
            let mut resolved = self.resolve(tree, None, true, self.has_transition());
            let base_env_key = resolved.base_env_key;
            let meta = resolved.cfg().meta;
            let is_hidden = resolved.is_hidden();
            let is_collapse = resolved.cfg().visibility == Visibility::Collapse;
            let cached_vhash = resolved.cached_visual_hash();
            let active_anim_opt = if !is_hidden && resolved.cfg().visibility == Visibility::Visible
            {
                resolved.active_animation()
            } else {
                None
            };
            let transition_target = resolved.transition_target.take();
            let cached = resolved.into_cached();
            let st = tree.state.downcast_mut::<IssBoxTreeState>();
            st.meta = meta;
            if let Some(vhash) = cached_vhash {
                st.visual_hash = vhash;
            } else if matches!(self.mode, IssBoxMode::StaticLogical(_)) {
                let rtl = crate::selector_ctx::is_current_direction_rtl();
                if st.visual_hash == 0 || st.last_rtl != rtl {
                    st.visual_hash = self
                        .mode
                        .static_cfg()
                        .expect("static cfg")
                        .visual_hash(true, true, true);
                    st.last_rtl = rtl;
                }
            } else if st.visual_hash == 0 {
                st.visual_hash = self
                    .mode
                    .static_cfg()
                    .expect("static cfg")
                    .visual_hash(true, true, true);
            }
            if let Some(sel) = st.selector.as_deref_mut() {
                sel.last_hidden = is_hidden;
            }
            if let Some(target) = transition_target {
                st.reconcile_transition(*target, base_env_key, None);
            }
            if self.has_animation() {
                st.reconcile_animation(active_anim_opt, None);
            }
            if is_hidden || is_collapse {
                let desc = st.subtree_desc_states(&tree.children);
                st.subtree_flags = super::SubtreeFlags::populated_with_desc(desc);
                return layout::Node::new(Size::ZERO);
            }
            cached
        };

        let _custom_vars_guard = match (&self.mode, &cached_rc) {
            (IssBoxMode::Static(_) | IssBoxMode::StaticLogical(_), None) => self
                .mode
                .static_cfg()
                .and_then(IssBoxConfig::custom_vars_tokens)
                .map(IssThemeTokenGuard::enter_tokens),
            (_, Some(c)) => c
                .cfg
                .custom_vars_tokens()
                .map(IssThemeTokenGuard::enter_tokens),
            _ => None,
        };
        let _dir_guard = match (&self.mode, &cached_rc) {
            (IssBoxMode::Static(_) | IssBoxMode::StaticLogical(_), None) => self
                .mode
                .static_cfg()
                .and_then(|c| c.explicit_direction)
                .map(crate::selector_ctx::DirectionGuard::enter),
            (_, Some(c)) => c
                .cfg
                .explicit_direction
                .map(crate::selector_ctx::DirectionGuard::enter),
            _ => None,
        };

        let (_anc_guard, _fwd_guard, _cq_guard, _layout_ov_guard) = match &self.mode {
            IssBoxMode::Static(_) | IssBoxMode::StaticLogical(_) => {
                if let Some(cached) = cached_rc.as_deref() {
                    let has_fwd = !cached.desc_entries.is_empty()
                        || !cached.direct_entries.is_empty()
                        || !cached.self_states.is_empty();
                    let anc = has_fwd.then(|| {
                        AncestorScopeGuard::enter(
                            crate::selector_ctx::OwnedMarkers::default(),
                            cached.self_states,
                            cached.desc_states,
                            Vec::new(),
                            cached.desc_attrs.clone(),
                            cached.desc_entries.clone(),
                            cached.direct_entries.clone(),
                            cached.cfg.content_is_layout_delegate,
                            0,
                        )
                    });
                    let fwd = if anc.is_some() {
                        StaticForwardGuard::none()
                    } else {
                        StaticForwardGuard::enter_if_needed(cached.cfg.content_is_layout_delegate)
                    };
                    let lov = match &cached.layout_override {
                        Some(ov) => PendingLayoutOverrideGuard::enter(ov.clone()),
                        None => PendingLayoutOverrideGuard::none(),
                    };
                    (anc, fwd, ContainerQueryGuard::none(), lov)
                } else {
                    let child_has_in_hover = tree
                        .children
                        .first()
                        .is_some_and(|c| super::read_subtree_flags(c).has_in_hover_desc());
                    let st_ref = tree.state.downcast_ref::<IssBoxTreeState>();
                    let h_states = if child_has_in_hover {
                        static_hover_states(st_ref.live_hover, st_ref.live_pressed)
                    } else {
                        iss_core::NodeStateFlags::NONE
                    };
                    let anc = (!h_states.is_empty()).then(|| {
                        AncestorScopeGuard::enter(
                            crate::selector_ctx::OwnedMarkers::default(),
                            h_states,
                            iss_core::NodeStateFlags::NONE,
                            Vec::new(),
                            Vec::new(),
                            crate::selector_ctx::SharedRules::empty(),
                            crate::selector_ctx::SharedRules::empty(),
                            false,
                            0,
                        )
                    });
                    let fwd = if anc.is_some() {
                        StaticForwardGuard::none()
                    } else {
                        StaticForwardGuard::enter_if_needed(false)
                    };
                    (
                        anc,
                        fwd,
                        ContainerQueryGuard::none(),
                        PendingLayoutOverrideGuard::none(),
                    )
                }
            }
            IssBoxMode::Dynamic(dyn_state) => {
                let cached = cached_rc.as_deref().expect("dynamic mode has cached box");
                let sref = dyn_state.base_style.as_style_ref();
                let anc = AncestorScopeGuard::enter(
                    sref.selector_markers(),
                    cached.self_states,
                    cached.desc_states,
                    dyn_state.forced_state.attrs().to_vec(),
                    cached.desc_attrs.clone(),
                    cached.desc_entries.clone(),
                    cached.direct_entries.clone(),
                    dyn_state.content_is_layout_delegate,
                    dyn_state.forced_state.theme_scope_raw(),
                );
                let cq = if cached.is_query_container {
                    let (cq_w, cq_h) = compute_container_content_size(&cached.cfg, limits);
                    ContainerQueryGuard::enter_with_axes(
                        cq_w,
                        cached.is_size_container.then_some(cq_h),
                        cached.container_name.as_deref(),
                        cached.is_vertical_container,
                    )
                } else {
                    ContainerQueryGuard::none()
                };
                let lov = match &cached.layout_override {
                    Some(ov) => PendingLayoutOverrideGuard::enter(ov.clone()),
                    None => PendingLayoutOverrideGuard::none(),
                };
                (Some(anc), StaticForwardGuard::none(), cq, lov)
            }
        };

        // Ensure pseudo-element tree slots exist when inherited `*:before:`/`**:after:` pseudos
        // are active even if the node's own `base_style` declared none.
        let need_pseudo_slots = cached_rc.as_deref().is_some_and(|c| {
            c.inflow_pseudos.as_ref().is_some_and(|p| !p.is_empty())
                || c.abs_pseudos.as_ref().is_some_and(|p| !p.is_empty())
        });
        if need_pseudo_slots {
            while tree.children.len() < 3 {
                tree.children.push(Tree::empty());
            }
        } else if !self.has_pseudo() && tree.children.len() > 1 {
            tree.children.truncate(1);
        }

        // Split borrow cleanly for static vs dynamic config.
        let Self {
            content,
            mode,
            has_wrapped_scrollable,
        } = self;
        let has_wrapped = *has_wrapped_scrollable;
        let cfg_ref: &super::IssBoxConfig = match (&*mode, &cached_rc) {
            (IssBoxMode::Static(_) | IssBoxMode::StaticLogical(_), None) => {
                mode.static_cfg().expect("static cfg")
            }
            (_, Some(c)) => &c.cfg,
            _ => unreachable!(),
        };
        let _lh_guard = crate::typography::shaper::TextEnvLineHeightGuard::push(cfg_ref.line_height);
        let _text_env_guard = if cfg_ref
            .source_spec
            .prop_mask()
            .intersects(iss_core::schema::PropBitSet::INHERITED_TEXT)
        {
            crate::frame_context::TextEnvGuard::push(std::sync::Arc::clone(
                &cfg_ref.computed.text.env,
            ))
        } else {
            crate::frame_context::TextEnvGuard::none()
        };
        let _typo_guard =
            crate::frame_context::InheritedTypoGuard::push(cfg_ref.inherited_typo.as_deref());
        let _control_guard =
            crate::frame_context::ControlCtxGuard::push(cfg_ref.inherited_control);
        let inflow_pseudos = cached_rc.as_deref().and_then(|c| c.inflow_pseudos.as_ref());
        let abs_pseudos = cached_rc.as_deref().and_then(|c| c.abs_pseudos.as_ref());

        let user_resized = tree
            .state
            .downcast_ref::<IssBoxTreeState>()
            .resize_state
            .as_deref()
            .and_then(|r| r.size);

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
                    inflow_pseudos,
                    user_resized,
                )
            };

        let result_node = if cfg_ref.sr_only {
            // Tailwind CSS v4 `sr-only`: 1x1 clipped box that keeps its child alive in the widget
            // tree so keyboard Tab traversal (`operate`) and focus/a11y events (`focus:not-sr-only`)
            // continue working while occupying 1x1 and painting zero pixels.
            let sr_limits = layout::Limits::new(Size::ZERO, Size::new(1.0, 1.0));
            let (snode, _) = layout_surface_outer(&mut tree.children, &sr_limits);
            let outer_size = limits.resolve(
                Length::Fixed(1.0),
                Length::Fixed(1.0),
                Size::new(1.0, 1.0),
            );
            layout::Node::with_children(outer_size, vec![snode])
        } else {
            let zoom_opt = cfg_ref.active_zoom();
            if zoom_opt.is_some_and(|z| z <= 1e-4) {
                layout::Node::new(Size::ZERO)
            } else {
                let (snode, outer_size) = if let Some(z) = zoom_opt {
                    let inv_z = 1.0 / z;
                    let unzoomed_limits = layout::Limits::new(
                        Size::new(limits.min().width * inv_z, limits.min().height * inv_z),
                        Size::new(limits.max().width * inv_z, limits.max().height * inv_z),
                    );
                    let (snode, unzoomed_outer) =
                        layout_surface_outer(&mut tree.children, &unzoomed_limits);
                    let pos = snode.bounds().position();
                    let shifted =
                        snode.move_to(Point::new((pos.x * z).round(), (pos.y * z).round()));
                    let zoomed_outer = Size::new(
                        (unzoomed_outer.width * z).round(),
                        (unzoomed_outer.height * z).round(),
                    );
                    (shifted, zoomed_outer)
                } else {
                    match cfg_ref.pos_mode {
                        PosMode::None | PosMode::Sticky => {
                            layout_surface_outer(&mut tree.children, limits)
                        }
                        PosMode::Relative => {
                            let ref_size = limits.max();
                            let (snode, outer_size) =
                                layout_surface_outer(&mut tree.children, limits);
                            let inset = &cfg_ref.computed.layout.inset;
                            let dx = match (
                                inset.left.resolve_px(ref_size.width),
                                inset.right.resolve_px(ref_size.width),
                            ) {
                                (Some(l), _) => l,
                                (None, Some(r)) => -r,
                                (None, None) => 0.0,
                            };
                            let dy = match (
                                inset.top.resolve_px(ref_size.height),
                                inset.bottom.resolve_px(ref_size.height),
                            ) {
                                (Some(t), _) => t,
                                (None, Some(b)) => -b,
                                (None, None) => 0.0,
                            };
                            let pos = snode.bounds().position();
                            let shifted = snode.move_to(Point::new(pos.x + dx, pos.y + dy));
                            (shifted, outer_size)
                        }
                        PosMode::Absolute | PosMode::Fixed => {
                            let raw_max = limits.max();
                            let cb_fallback = crate::frame_context::FrameContext::with(|fc| {
                                fc.layout_cb_stack
                                    .borrow()
                                    .last()
                                    .copied()
                                    .unwrap_or(Size::ZERO)
                            });
                            let stack_size = Size::new(
                                if raw_max.width.is_finite() {
                                    raw_max.width.max(0.0)
                                } else {
                                    cb_fallback.width.max(0.0)
                                },
                                if raw_max.height.is_finite() {
                                    raw_max.height.max(0.0)
                                } else {
                                    cb_fallback.height.max(0.0)
                                },
                            );
                            let child_hint = Self::surface_size_hint(cfg_ref);
                            let inset = &cfg_ref.computed.layout.inset;
                            let left_px = inset.left.resolve_px(stack_size.width);
                            let right_px = inset.right.resolve_px(stack_size.width);
                            let top_px = inset.top.resolve_px(stack_size.height);
                            let bottom_px = inset.bottom.resolve_px(stack_size.height);

                            let has_def_w = matches!(child_hint.width, Length::Fixed(_))
                                || cfg_ref.style_width.is_some();
                            let has_def_h = matches!(child_hint.height, Length::Fixed(_))
                                || cfg_ref.style_height.is_some();
                            let (min_w, max_w) = match (left_px, right_px) {
                                (Some(l), Some(r)) => {
                                    let avail = (stack_size.width - l - r).max(0.0);
                                    if has_def_w || (cfg_ref.margin_auto_mask & 0b1010) != 0 {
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
                                    if has_def_h || (cfg_ref.margin_auto_mask & 0b0101) != 0 {
                                        (0.0, avail)
                                    } else {
                                        (avail, avail)
                                    }
                                }
                                _ => (0.0, stack_size.height.max(0.0)),
                            };

                            let child_limits = layout::Limits::new(
                                Size::new(min_w, min_h),
                                Size::new(max_w, max_h),
                            );
                            let (snode, box_size) =
                                layout_surface_outer(&mut tree.children, &child_limits);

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
                            let x = if x.is_finite() { x } else { 0.0 };
                            let y = if y.is_finite() { y } else { 0.0 };
                            let pos = snode.bounds().position();
                            let shifted = snode.move_to(Point::new(pos.x + x, pos.y + y));
                            (shifted, stack_size)
                        }
                    }
                };

                if let Some(abs) = abs_pseudos {
                    if !abs.is_empty() && tree.children.len() >= 3 {
                        let sb = snode.bounds();
                        let pad_box = Rectangle {
                            x: sb.x + cfg_ref.border_pad.left,
                            y: sb.y + cfg_ref.border_pad.top,
                            width: (sb.width - cfg_ref.border_pad.left - cfg_ref.border_pad.right)
                                .max(0.0),
                            height: (sb.height
                                - cfg_ref.border_pad.top
                                - cfg_ref.border_pad.bottom)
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
                        layout::Node::with_children(
                            outer_size,
                            vec![snode, abs_before_node, abs_after_node],
                        )
                    } else {
                        layout::Node::with_children(outer_size, vec![snode])
                    }
                } else {
                    layout::Node::with_children(outer_size, vec![snode])
                }
            }
        };

        let flags = tree
            .state
            .downcast_ref::<IssBoxTreeState>()
            .compute_subtree_flags(&tree.children);
        tree.state.downcast_mut::<IssBoxTreeState>().subtree_flags = flags;
        result_node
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

        let (visible, _anc_guard, _fwd_guard, _cq_guard) = match &self.mode {
            IssBoxMode::Static(_) | IssBoxMode::StaticLogical(_) => {
                if crate::selector_ctx::has_active_inherited_ops() {
                    let resolved = self.resolve(tree, None, false, false);
                    let cfg = resolved.cfg();
                    if resolved.is_hidden() || cfg.visibility != Visibility::Visible {
                        return;
                    }
                    let has_fwd = !resolved.desc_entries().is_empty()
                        || !resolved.direct_entries().is_empty();
                    let anc = has_fwd.then(|| {
                        AncestorScopeGuard::enter(
                            crate::selector_ctx::OwnedMarkers::default(),
                            resolved.self_states(),
                            resolved.desc_states(),
                            Vec::new(),
                            resolved.desc_attrs().to_vec(),
                            resolved.desc_entries(),
                            resolved.direct_entries(),
                            cfg.content_is_layout_delegate,
                            0,
                        )
                    });
                    let fwd = if anc.is_some() {
                        StaticForwardGuard::none()
                    } else {
                        StaticForwardGuard::enter_if_needed(cfg.content_is_layout_delegate)
                    };
                    (true, anc, fwd, ContainerQueryGuard::none())
                } else {
                    (
                        self.mode.static_cfg().expect("static cfg").visibility == Visibility::Visible,
                        None,
                        StaticForwardGuard::enter_if_needed(false),
                        ContainerQueryGuard::none(),
                    )
                }
            }
            IssBoxMode::Dynamic(dyn_state) => {
                let resolved = self.resolve(tree, None, false, false);
                let cfg = resolved.cfg();
                if resolved.is_hidden() || cfg.visibility != Visibility::Visible {
                    return;
                }
                let sref = dyn_state.base_style.as_style_ref();
                let anc = AncestorScopeGuard::enter(
                    sref.selector_markers(),
                    resolved.self_states(),
                    resolved.desc_states(),
                    dyn_state.forced_state.attrs().to_vec(),
                    resolved.desc_attrs().to_vec(),
                    resolved.desc_entries(),
                    resolved.direct_entries(),
                    dyn_state.content_is_layout_delegate,
                    dyn_state.forced_state.theme_scope_raw(),
                );
                let cq = if resolved.is_query_container() {
                    let insets_h = cfg.border_pad.left
                        + cfg.border_pad.right
                        + cfg.user_pad.left
                        + cfg.user_pad.right;
                    let cq_h = resolved.is_size_container().then(|| {
                        let insets_v = cfg.border_pad.top
                            + cfg.border_pad.bottom
                            + cfg.user_pad.top
                            + cfg.user_pad.bottom;
                        (surface_bounds.height - insets_v).max(0.0)
                    });
                    ContainerQueryGuard::enter_with_axes(
                        (surface_bounds.width - insets_h).max(0.0),
                        cq_h,
                        resolved.container_name(),
                        resolved.is_vertical_container(),
                    )
                } else {
                    ContainerQueryGuard::none()
                };
                (true, Some(anc), StaticForwardGuard::none(), cq)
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
        let flags = tree
            .state
            .downcast_ref::<IssBoxTreeState>()
            .compute_subtree_flags(&tree.children);
        tree.state.downcast_mut::<IssBoxTreeState>().subtree_flags = flags;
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
        let _vp_guard = crate::frame_context::LiveViewportGuard::enter_if_unset(
            viewport.width,
            viewport.height,
        );
        let scale_changed =
            crate::frame_context::FrameContext::with(|fc| fc.record_input_modality(event));
        if scale_changed {
            shell.request_redraw();
        }
        let mut l_children = layout.children();
        let Some(surface_layout) = l_children.next() else {
            return;
        };
        let abs_before_bounds = l_children.next().map(|l| l.bounds());
        let abs_after_bounds = l_children.next().map(|l| l.bounds());
        let Some(content_layout) = surface_layout.children().next() else {
            return;
        };
        let surface_bounds = surface_layout.bounds();
        let is_cursor_left = matches!(event, Event::Mouse(mouse::Event::CursorLeft));
        let redraw_now = match event {
            Event::Window(iced::window::Event::RedrawRequested(now)) => {
                crate::frame_context::FrameContext::with(|fc| {
                    fc.maybe_rotate_text_frame_on_redraw(*now);
                });
                Some(*now)
            }
            _ => None,
        };

        // Inverse-map cursor through active 2D/3D transform & CSS zoom so hover/active hit-testing
        // matches the visually transformed box across both backends.
        let (pre_inv_cursor, pre_shifted_vp) = match &self.mode {
            IssBoxMode::Static(_) | IssBoxMode::StaticLogical(_) => self
                .mode
                .static_cfg()
                .expect("static cfg")
                .inverse_map_cursor_and_viewport(cursor, viewport, surface_bounds),
            IssBoxMode::Dynamic(dyn_state) => {
                dyn_state.base_inverse_map_cursor_and_viewport(cursor, viewport, surface_bounds)
            }
        };
        let (pre_before_pe_none, pre_after_pe_none) = cached_pseudo_pe_none_flags(tree);

        // Capture previous interactive states before updating.
        let (prev_hover, prev_pressed, prev_focused) = {
            let st = tree.state.downcast_ref::<IssBoxTreeState>();
            (st.live_hover, st.live_pressed, st.live_focused)
        };

        let static_pe_none = self
            .mode
            .static_cfg()
            .is_some_and(|cfg| cfg.pointer_events == Some(PointerEvents::None));
        let pre_suppressed = static_pe_none || is_pointer_events_suppressed();
        let pre_clip_ok = match &self.mode {
            IssBoxMode::Static(_) | IssBoxMode::StaticLogical(_) => {
                let own = resolve_box_clip(self.mode.static_cfg().expect("static cfg"), surface_bounds);
                cursor_passes_clip(pre_inv_cursor, own.as_ref())
            }
            IssBoxMode::Dynamic(dyn_state) => {
                let own = dyn_state.base_style.as_style_ref().clip_path().and_then(|shape| {
                    let sref = dyn_state.base_style.as_style_ref();
                    let pad = sref.resolved_padding();
                    let rb = crate::backend::clip_mask::clip_reference_box(
                        &shape,
                        surface_bounds,
                        sref.resolved_border_widths(),
                        iced::Padding {
                            top: pad[0],
                            right: pad[1],
                            bottom: pad[2],
                            left: pad[3],
                        },
                        sref.resolved_margin(),
                    );
                    let geom = shape.resolve(rb.width, rb.height);
                    (!geom.is_none()).then_some((rb, geom))
                });
                cursor_passes_clip(pre_inv_cursor, own.as_ref())
            }
        };
        let pre_is_over = !is_cursor_left
            && !pre_suppressed
            && pre_clip_ok
            && cursor_over_surface_or_pseudos(
                pre_inv_cursor,
                &pre_shifted_vp,
                surface_bounds,
                abs_before_bounds,
                abs_after_bounds,
                pre_before_pe_none,
                pre_after_pe_none,
            );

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

        // Resolve config (zero-cost borrow for Static, env-keyed cache for Dynamic).
        let (cached_rc, pre_base_env_key, mut pre_transition_target, pre_active_animation) = {
            let mut resolved = self.resolve(tree, None, false, self.has_transition());
            let base_key = resolved.base_env_key;
            let tr_target = resolved.transition_target.take();
            let anim = resolved.active_animation();
            (resolved.into_cached(), base_key, tr_target, anim)
        };

        let is_hidden = cached_rc.as_deref().is_some_and(|c| c.is_hidden);
        let cfg_ref: &super::IssBoxConfig = match (&self.mode, &cached_rc) {
            (IssBoxMode::Static(_) | IssBoxMode::StaticLogical(_), None) => {
                self.mode.static_cfg().expect("static cfg")
            }
            (_, Some(c)) => &c.cfg,
            _ => unreachable!(),
        };

        // Keep `st.meta` synchronized on live hover/active/focus redraws so `IssStack` multi-pass
        // z-index collection and backdrop-filter / mix-blend detection see live `hover:z-*` etc.
        if self.is_dynamic() {
            let st = tree.state.downcast_mut::<IssBoxTreeState>();
            if st.meta.has_position != cfg_ref.meta.has_position
                || st.meta.z_explicit != cfg_ref.meta.z_explicit
                || st.meta.z_index != cfg_ref.meta.z_index
                || st.meta.has_backdrop_filter != cfg_ref.meta.has_backdrop_filter
                || st.meta.has_mix_blend != cfg_ref.meta.has_mix_blend
            {
                st.meta = cfg_ref.meta;
            }
        }

        // Enter `PointerEventsGuard` BEFORE inverse-transforming the cursor so a nested
        // `pointer-events-auto` child inside `pointer-events-none` restores `PE_SAVED_CURSOR`
        // and applies its own 2D/3D inverse transform to the restored cursor.
        let (_pe_guard, suppressed, pe_cursor) =
            if cfg_ref.pointer_events != Some(PointerEvents::None)
                && !is_pointer_events_suppressed()
            {
                (None, false, cursor)
            } else if cfg_ref.pointer_events.is_some() {
                let (g, s, c) = PointerEventsGuard::enter(cfg_ref.pointer_events, cursor);
                (Some(g), s, c)
            } else {
                (None, true, mouse::Cursor::Unavailable)
            };

        // Reconcile 2D/3D transform, CSS zoom, sticky/fixed scroll clamp, & pointer-events suppression.
        let sticky_shift = cfg_ref.active_sticky_or_fixed_shift(surface_bounds);
        let (base_cursor, base_viewport) = match sticky_shift {
            Some(shift) => (
                inverse_translate_cursor(pe_cursor, shift),
                shift_viewport(viewport, shift),
            ),
            None => (pe_cursor, *viewport),
        };
        let (eff_cursor, tx_viewport) =
            cfg_ref.inverse_map_cursor_and_viewport(base_cursor, &base_viewport, surface_bounds);
        let (before_pe_none, after_pe_none) = pseudo_pointer_events_none_flags(
            cached_rc.as_deref().and_then(|c| c.abs_pseudos.as_ref()),
        );
        let is_suppressed_or_hidden =
            is_hidden || cfg_ref.visibility != Visibility::Visible || suppressed;

        // CSS `touch-action` (`#178`): filter disallowed touch pan/pinch & wheel scroll axes.
        if !cfg_ref.touch_action.is_empty()
            && cfg_ref.touch_action != iss_core::TouchAction::AUTO
            && !is_suppressed_or_hidden
        {
            let over_touch = cursor_over_surface_or_pseudos(
                eff_cursor,
                &tx_viewport,
                surface_bounds,
                abs_before_bounds,
                abs_after_bounds,
                before_pe_none,
                after_pe_none,
            ) || matches!(
                event,
                Event::Touch(
                    iced::touch::Event::FingerPressed { position, .. }
                        | iced::touch::Event::FingerMoved { position, .. }
                ) if point_over_surface_or_pseudos(
                    *position,
                    &tx_viewport,
                    surface_bounds,
                    abs_before_bounds,
                    abs_after_bounds,
                    before_pe_none,
                    after_pe_none,
                )
            );
            let st = tree.state.downcast_mut::<IssBoxTreeState>();
            if crate::interactivity::filter_touch_action_event(
                cfg_ref.touch_action,
                &mut st.touch_state,
                event,
                over_touch,
            ) {
                shell.capture_event();
                return;
            }
        }

        // Interactive CSS `resize` handle (`resize`, `resize-x`, `resize-y`): intercepts drag on
        // the grip zone and stores clamped live `Size` in `IssBoxTreeState::resize_state`.
        if let Some(resize_mode) = cfg_ref.resize.filter(|&r| r != Resize::None) {
            let is_dragging = tree
                .state
                .downcast_ref::<IssBoxTreeState>()
                .resize_state
                .as_deref()
                .is_some_and(|r| r.dragging);
            match event {
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                    if !is_suppressed_or_hidden =>
                {
                    if let Some(grip) = IssBoxConfig::resize_grip_rect(surface_bounds, resize_mode)
                        && let Some(pos) = eff_cursor.position()
                            && grip.contains(pos) {
                                let st = tree.state.downcast_mut::<IssBoxTreeState>();
                                let cur_size = st
                                    .resize_state
                                    .as_deref()
                                    .and_then(|r| r.size)
                                    .unwrap_or_else(|| surface_bounds.size());
                                st.resize_state = Some(Box::new(ResizeDragState {
                                    size: Some(cur_size),
                                    dragging: true,
                                    grab_origin: pos,
                                    start_size: cur_size,
                                }));
                                shell.capture_event();
                                shell.request_redraw();
                                return;
                            }
                }
                Event::Mouse(mouse::Event::CursorMoved { .. }) if is_dragging => {
                    if let Some(pos) = eff_cursor.position() {
                        let st = tree.state.downcast_mut::<IssBoxTreeState>();
                        if let Some(rs) = st.resize_state.as_deref_mut() {
                            let dx = pos.x - rs.grab_origin.x;
                            let dy = pos.y - rs.grab_origin.y;
                            let raw_w = if matches!(resize_mode, Resize::Both | Resize::Horizontal) {
                                rs.start_size.width + dx
                            } else {
                                rs.start_size.width
                            };
                            let raw_h = if matches!(resize_mode, Resize::Both | Resize::Vertical) {
                                rs.start_size.height + dy
                            } else {
                                rs.start_size.height
                            };
                            let clamped = Self::clamp_user_resize(
                                cfg_ref,
                                Size::new(raw_w, raw_h),
                                Size::new(f32::INFINITY, f32::INFINITY),
                            );
                            let prev = rs.size;
                            rs.size = Some(clamped);
                            shell.capture_event();
                            if prev != rs.size {
                                shell.invalidate_layout();
                            }
                            shell.request_redraw();
                            return;
                        }
                    }
                }
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if is_dragging => {
                    let st = tree.state.downcast_mut::<IssBoxTreeState>();
                    if let Some(rs) = st.resize_state.as_deref_mut() {
                        rs.dragging = false;
                    }
                    shell.capture_event();
                    shell.request_redraw();
                    return;
                }
                _ => {}
            }
        }

        let own_clip = resolve_box_clip(cfg_ref, surface_bounds);
        let clip_ok = cursor_passes_clip(eff_cursor, own_clip.as_ref());
        let final_is_over = !is_cursor_left
            && !is_suppressed_or_hidden
            && clip_ok
            && cursor_over_surface_or_pseudos(
                eff_cursor,
                &tx_viewport,
                surface_bounds,
                abs_before_bounds,
                abs_after_bounds,
                before_pe_none,
                after_pe_none,
            );
        let child_flags = super::read_subtree_flags(&tree.children[0]);
        let layout_possible = self.has_conditional_layout()
            || child_flags.has_conditional_layout()
            || self.is_peer()
            || crate::selector_ctx::has_active_inherited_ops();
        let (post_live_hover, post_live_pressed) = {
            let st = tree.state.downcast_mut::<IssBoxTreeState>();
            st.live_hover = final_is_over;
            if matches!(
                event,
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            ) {
                if is_suppressed_or_hidden {
                    st.live_pressed = prev_pressed;
                } else if final_is_over {
                    st.live_pressed = true;
                }
            }
            // Request redraw (and layout invalidation when conditional layout properties exist)
            // when active/focused flips, or when hover flips on a box that has hover/active/
            // group/peer/inherited-hover, `in-hover:` descendant dependencies, or an active
            // pointer-enabled `before:`/`after:` hit bridge wrapping an interactive child.
            let has_active_pseudo_bridge = (!before_pe_none
                && abs_before_bounds.is_some_and(|b| b.width > 0.0 && b.height > 0.0))
                || (!after_pe_none
                    && abs_after_bounds.is_some_and(|a| a.width > 0.0 && a.height > 0.0));
            let hover_effect = self.has_hover_effect()
                || has_active_pseudo_bridge
                || crate::selector_ctx::has_active_inherited_hover_ops()
                || child_flags.has_in_hover_desc();
            if (st.live_hover != prev_hover && hover_effect)
                || (st.live_pressed != prev_pressed && hover_effect)
                || st.live_focused != prev_focused
            {
                if layout_possible {
                    shell.invalidate_layout();
                }
                shell.request_redraw();
            }
            (st.live_hover, st.live_pressed)
        };

        if is_hidden || cfg_ref.visibility != Visibility::Visible {
            if self.has_transition() {
                let (target, key) = if final_is_over != pre_is_over {
                    let mut r = self.resolve(tree, None, false, true);
                    (r.transition_target.take(), r.base_env_key)
                } else {
                    (pre_transition_target.take(), pre_base_env_key)
                };
                let st = tree.state.downcast_mut::<IssBoxTreeState>();
                let was_active = st.transition.as_deref().is_some_and(|t| t.active.is_some());
                let ticked = if let Some(t) = target {
                    st.reconcile_transition(*t, key, redraw_now)
                } else {
                    st.advance_active_transition(redraw_now)
                };
                if ticked {
                    if layout_possible {
                        shell.invalidate_layout();
                    }
                    shell.request_redraw();
                } else if was_active && redraw_now.is_some() && layout_possible {
                    shell.invalidate_layout();
                }
            }
            if self.has_animation() {
                tree.state.downcast_mut::<IssBoxTreeState>().animation = None;
            }
            let flags = tree
                .state
                .downcast_ref::<IssBoxTreeState>()
                .compute_subtree_flags(&tree.children);
            tree.state.downcast_mut::<IssBoxTreeState>().subtree_flags = flags;
            return;
        }
        if suppressed
            && matches!(event, Event::Mouse(_) | Event::Touch(_))
            && !subtree_has_pointer_events_auto(&tree.children[0])
        {
            if self.has_transition() || self.has_animation() {
                let (target, key, active_anim) = if final_is_over != pre_is_over {
                    let mut r = self.resolve(tree, None, false, self.has_transition());
                    (r.transition_target.take(), r.base_env_key, r.active_animation())
                } else {
                    (
                        pre_transition_target.take(),
                        pre_base_env_key,
                        pre_active_animation,
                    )
                };
                let st = tree.state.downcast_mut::<IssBoxTreeState>();
                if self.has_transition() {
                    let was_active =
                        st.transition.as_deref().is_some_and(|t| t.active.is_some());
                    let ticked = if let Some(t) = target {
                        st.reconcile_transition(*t, key, redraw_now)
                    } else {
                        st.advance_active_transition(redraw_now)
                    };
                    if ticked {
                        if layout_possible {
                            shell.invalidate_layout();
                        }
                        shell.request_redraw();
                    } else if was_active && redraw_now.is_some() && layout_possible {
                        shell.invalidate_layout();
                    }
                }
                if self.has_animation() && st.reconcile_animation(active_anim, redraw_now) {
                    shell.request_redraw();
                }
            }
            let flags = tree
                .state
                .downcast_ref::<IssBoxTreeState>()
                .compute_subtree_flags(&tree.children);
            tree.state.downcast_mut::<IssBoxTreeState>().subtree_flags = flags;
            return;
        }

        let _custom_vars_guard = cfg_ref
            .custom_vars_tokens()
            .map(IssThemeTokenGuard::enter_tokens);
        let _dir_guard = cfg_ref
            .explicit_direction
            .map(crate::selector_ctx::DirectionGuard::enter);
        let _lh_guard =
            crate::typography::shaper::TextEnvLineHeightGuard::push(cfg_ref.line_height);
        let _text_env_guard = if cfg_ref
            .source_spec
            .prop_mask()
            .intersects(iss_core::schema::PropBitSet::INHERITED_TEXT)
        {
            crate::frame_context::TextEnvGuard::push(std::sync::Arc::clone(
                &cfg_ref.computed.text.env,
            ))
        } else {
            crate::frame_context::TextEnvGuard::none()
        };

        let (_anc_guard, _obs_guard, _fwd_guard, _cq_guard) = match &self.mode {
            IssBoxMode::Static(_) | IssBoxMode::StaticLogical(_) => {
                if let Some(cached) = cached_rc.as_deref() {
                    let h_states = if child_flags.has_in_hover_desc() {
                        cached
                            .self_states
                            .union(static_hover_states(post_live_hover, post_live_pressed))
                    } else {
                        cached.self_states
                    };
                    let has_fwd = !cached.desc_entries.is_empty()
                        || !cached.direct_entries.is_empty()
                        || !h_states.is_empty();
                    let anc = has_fwd.then(|| {
                        AncestorScopeGuard::enter(
                            crate::selector_ctx::OwnedMarkers::default(),
                            h_states,
                            cached.desc_states,
                            Vec::new(),
                            cached.desc_attrs.clone(),
                            cached.desc_entries.clone(),
                            cached.direct_entries.clone(),
                            cached.cfg.content_is_layout_delegate,
                            0,
                        )
                    });
                    let fwd = if anc.is_some() {
                        StaticForwardGuard::none()
                    } else {
                        StaticForwardGuard::enter_if_needed(cached.cfg.content_is_layout_delegate)
                    };
                    (
                        anc,
                        DescendantHoverObserverGuard::enter(false),
                        fwd,
                        ContainerQueryGuard::none(),
                    )
                } else {
                    let h_states = if child_flags.has_in_hover_desc() {
                        static_hover_states(post_live_hover, post_live_pressed)
                    } else {
                        iss_core::NodeStateFlags::NONE
                    };
                    let anc = (!h_states.is_empty()).then(|| {
                        AncestorScopeGuard::enter(
                            crate::selector_ctx::OwnedMarkers::default(),
                            h_states,
                            iss_core::NodeStateFlags::NONE,
                            Vec::new(),
                            Vec::new(),
                            crate::selector_ctx::SharedRules::empty(),
                            crate::selector_ctx::SharedRules::empty(),
                            false,
                            0,
                        )
                    });
                    let fwd = if anc.is_some() {
                        StaticForwardGuard::none()
                    } else {
                        StaticForwardGuard::enter_if_needed(false)
                    };
                    (
                        anc,
                        DescendantHoverObserverGuard::enter(false),
                        fwd,
                        ContainerQueryGuard::none(),
                    )
                }
            }
            IssBoxMode::Dynamic(dyn_state) => {
                let cached = cached_rc.as_deref().expect("dynamic mode has cached box");
                let sref = dyn_state.base_style.as_style_ref();
                let anc = AncestorScopeGuard::enter(
                    sref.selector_markers(),
                    cached.self_states,
                    cached.desc_states,
                    dyn_state.forced_state.attrs().to_vec(),
                    cached.desc_attrs.clone(),
                    cached.desc_entries.clone(),
                    cached.direct_entries.clone(),
                    dyn_state.content_is_layout_delegate,
                    dyn_state.forced_state.theme_scope_raw(),
                );
                let obs = DescendantHoverObserverGuard::enter(dyn_state.has_has_selector);
                let cq = if cached.is_query_container {
                    let insets_h = cfg_ref.border_pad.left
                        + cfg_ref.border_pad.right
                        + cfg_ref.user_pad.left
                        + cfg_ref.user_pad.right;
                    let cq_h = cached.is_size_container.then(|| {
                        let insets_v = cfg_ref.border_pad.top
                            + cfg_ref.border_pad.bottom
                            + cfg_ref.user_pad.top
                            + cfg_ref.user_pad.bottom;
                        (surface_bounds.height - insets_v).max(0.0)
                    });
                    ContainerQueryGuard::enter_with_axes(
                        (surface_bounds.width - insets_h).max(0.0),
                        cq_h,
                        cached.container_name.as_deref(),
                        cached.is_vertical_container,
                    )
                } else {
                    ContainerQueryGuard::none()
                };
                (Some(anc), obs, StaticForwardGuard::none(), cq)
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

        let ti_tag = tree::Tag::of::<iced::widget::text_input::State<Renderer::Paragraph>>();
        let was_ti_focused = tree.children[0].tag == ti_tag
            && tree.children[0]
                .state
                .downcast_ref::<iced::widget::text_input::State<Renderer::Paragraph>>()
                .is_focused();
        let is_left_press_over = matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
        ) && final_is_over;
        let is_select_none_drag = cfg_ref.user_select == Some(UserSelect::None)
            && tree.children[0].tag == ti_tag
            && matches!(event, Event::Mouse(mouse::Event::CursorMoved { .. }))
            && tree.state.downcast_ref::<IssBoxTreeState>().live_pressed;

        let gated_eff_cursor = if clip_ok {
            eff_cursor
        } else {
            mouse::Cursor::Unavailable
        };
        let (child_cursor, projected_pt) = if !is_cursor_left && !is_suppressed_or_hidden && clip_ok {
            forward_child_cursor_through_pseudos(
                gated_eff_cursor,
                &tx_viewport,
                surface_bounds,
                content_layout.bounds(),
                &child_viewport,
                abs_before_bounds,
                abs_after_bounds,
                before_pe_none,
                after_pe_none,
            )
        } else {
            (gated_eff_cursor, None)
        };
        let virtual_move_event = projected_pt.and_then(|position| {
            matches!(event, Event::Mouse(mouse::Event::CursorMoved { .. }))
                .then_some(Event::Mouse(mouse::Event::CursorMoved { position }))
        });
        let child_event = virtual_move_event.as_ref().unwrap_or(event);

        let _clip_guard = own_clip
            .map(|(rb, g)| crate::backend::clip_mask::ActiveClipGuard::push(rb, g));
        let _persp_guard = cfg_ref.push_child_perspective(surface_bounds);
        let focus_guard = FocusReportGuard::enter();
        if !is_select_none_drag {
            self.content.as_widget_mut().update(
                &mut tree.children[0],
                child_event,
                content_layout,
                child_cursor,
                renderer,
                clipboard,
                shell,
                &child_viewport,
            );
        }
        drop(_persp_guard);
        let focus_report = focus_guard.finish();

        // Runtime `user-select` (`select-all` / `select-none`) for wrapped `TextInput`.
        if tree.children[0].tag == ti_tag {
            match cfg_ref.user_select {
                Some(UserSelect::All) => {
                    let ti_st = tree.children[0]
                        .state
                        .downcast_mut::<iced::widget::text_input::State<Renderer::Paragraph>>();
                    if is_left_press_over || (!was_ti_focused && ti_st.is_focused()) {
                        if !ti_st.is_focused() {
                            ti_st.focus();
                        }
                        ti_st.select_all();
                        shell.request_redraw();
                    }
                }
                Some(UserSelect::None) if is_left_press_over || is_select_none_drag => {
                    let ti_st = tree.children[0]
                        .state
                        .downcast_mut::<iced::widget::text_input::State<Renderer::Paragraph>>();
                    ti_st.move_cursor_to_end();
                }
                _ => {}
            }
        }
        if self.has_focus_variant() {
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
                if layout_possible {
                    shell.invalidate_layout();
                }
                shell.request_redraw();
            }
        }

        // Reconcile live CSS `transition-*` and `animate-*` AFTER child update so self
        // hover/active/focus, child focus, and `motion-reduce:animate-none` drive smooth frames
        // on `RedrawRequested(now)` while dropping to `0%` idle CPU (`RedrawRequest::Wait`) at rest.
        // When `post_env_key == pre_base_env_key`, skip the redundant second `self.resolve()`!
        if self.has_transition() || self.has_animation() {
            let post_env_key = self.compute_base_env_key(tree);
            if post_env_key == pre_base_env_key {
                let st = tree.state.downcast_mut::<IssBoxTreeState>();
                if self.has_transition() {
                    let was_active =
                        st.transition.as_deref().is_some_and(|t| t.active.is_some());
                    let ticked = if let Some(t) = pre_transition_target {
                        st.reconcile_transition(*t, pre_base_env_key, redraw_now)
                    } else {
                        st.advance_active_transition(redraw_now)
                    };
                    if ticked {
                        if layout_possible {
                            shell.invalidate_layout();
                        }
                        shell.request_redraw();
                    } else if was_active && redraw_now.is_some() && layout_possible {
                        shell.invalidate_layout();
                    }
                }
                if self.has_animation() && st.reconcile_animation(pre_active_animation, redraw_now)
                {
                    shell.request_redraw();
                }
            } else {
                let mut post = self.resolve(tree, None, false, self.has_transition());
                let post_anim = post.active_animation();
                let post_target = post.transition_target.take();
                let st = tree.state.downcast_mut::<IssBoxTreeState>();
                if self.has_transition() {
                    let was_active =
                        st.transition.as_deref().is_some_and(|t| t.active.is_some());
                    let ticked = if let Some(t) = post_target {
                        st.reconcile_transition(*t, post_env_key, redraw_now)
                    } else {
                        st.advance_active_transition(redraw_now)
                    };
                    if ticked {
                        if layout_possible {
                            shell.invalidate_layout();
                        }
                        shell.request_redraw();
                    } else if was_active && redraw_now.is_some() && layout_possible {
                        shell.invalidate_layout();
                    }
                }
                if self.has_animation() && st.reconcile_animation(post_anim, redraw_now) {
                    shell.request_redraw();
                }
            }
        }

        let flags = tree
            .state
            .downcast_ref::<IssBoxTreeState>()
            .compute_subtree_flags(&tree.children);
        tree.state.downcast_mut::<IssBoxTreeState>().subtree_flags = flags;

        if shell.is_event_captured() {
            return;
        }
        if let Some(delta) = wheel_delta
            && eff_cursor.is_over(surface_bounds) {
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
        let _vp_guard = crate::frame_context::LiveViewportGuard::enter_if_unset(
            viewport.width,
            viewport.height,
        );
        let mut l_children = layout.children();
        let Some(surface_layout) = l_children.next() else {
            return;
        };
        let abs_before_layout = l_children.next();
        let abs_after_layout = l_children.next();
        let surface_bounds = surface_layout.bounds();

        // Inverse-transform cursor through active 2D/3D transform & CSS zoom BEFORE live hover evaluation.
        let (pre_inv_cursor, pre_shifted_vp) = match &self.mode {
            IssBoxMode::Static(_) | IssBoxMode::StaticLogical(_) => self
                .mode
                .static_cfg()
                .expect("static cfg")
                .inverse_map_cursor_and_viewport(cursor, viewport, surface_bounds),
            IssBoxMode::Dynamic(dyn_state) => {
                dyn_state.base_inverse_map_cursor_and_viewport(cursor, viewport, surface_bounds)
            }
        };
        let abs_before_bounds = abs_before_layout.map(|l| l.bounds());
        let abs_after_bounds = abs_after_layout.map(|l| l.bounds());
        let (pre_before_pe_none, pre_after_pe_none) = cached_pseudo_pe_none_flags(tree);
        let pre_clip_ok = match &self.mode {
            IssBoxMode::Static(_) | IssBoxMode::StaticLogical(_) => {
                let own = resolve_box_clip(self.mode.static_cfg().expect("static cfg"), surface_bounds);
                cursor_passes_clip(pre_inv_cursor, own.as_ref())
            }
            IssBoxMode::Dynamic(dyn_state) => {
                let own = dyn_state.base_style.as_style_ref().clip_path().and_then(|shape| {
                    let sref = dyn_state.base_style.as_style_ref();
                    let pad = sref.resolved_padding();
                    let rb = crate::backend::clip_mask::clip_reference_box(
                        &shape,
                        surface_bounds,
                        sref.resolved_border_widths(),
                        iced::Padding {
                            top: pad[0],
                            right: pad[1],
                            bottom: pad[2],
                            left: pad[3],
                        },
                        sref.resolved_margin(),
                    );
                    let geom = shape.resolve(rb.width, rb.height);
                    (!geom.is_none()).then_some((rb, geom))
                });
                cursor_passes_clip(pre_inv_cursor, own.as_ref())
            }
        };
        let cursor_over = !is_pointer_events_suppressed()
            && pre_clip_ok
            && cursor_over_surface_or_pseudos(
                pre_inv_cursor,
                &pre_shifted_vp,
                surface_bounds,
                abs_before_bounds,
                abs_after_bounds,
                pre_before_pe_none,
                pre_after_pe_none,
            );

        // Single resolve pass using live `cursor_over` directly (never OR'ing stale `live_hover`).
        let mut resolved = self.resolve(tree, Some(cursor_over), true, false);
        if resolved.is_hidden() {
            return;
        }
        let (_pe_guard, pe_suppressed, pe_cursor) = {
            let pe = resolved.cfg().pointer_events;
            if pe != Some(PointerEvents::None) && !is_pointer_events_suppressed() {
                (None, false, cursor)
            } else if pe.is_some() {
                let (g, s, c) = PointerEventsGuard::enter(pe, cursor);
                (Some(g), s, c)
            } else {
                (None, true, mouse::Cursor::Unavailable)
            }
        };
        let sticky_shift = resolved.cfg().active_sticky_or_fixed_shift(surface_bounds);
        let (eff_cursor, hit_vp) = match sticky_shift {
            Some(shift) => resolved.cfg().inverse_map_cursor_and_viewport(
                inverse_translate_cursor(pe_cursor, shift),
                &shift_viewport(viewport, shift),
                surface_bounds,
            ),
            None => resolved
                .cfg()
                .inverse_map_cursor_and_viewport(pe_cursor, viewport, surface_bounds),
        };
        let (before_pe_none, after_pe_none) =
            pseudo_pointer_events_none_flags(resolved.abs_pseudos());
        let draw_own_clip = resolve_box_clip(resolved.cfg(), surface_bounds);
        let draw_clip_ok = cursor_passes_clip(eff_cursor, draw_own_clip.as_ref());
        let eff_cursor_over = !pe_suppressed
            && draw_clip_ok
            && cursor_over_surface_or_pseudos(
                eff_cursor,
                &hit_vp,
                surface_bounds,
                abs_before_bounds,
                abs_after_bounds,
                before_pe_none,
                after_pe_none,
            );
        if eff_cursor_over != cursor_over
            && (self.is_dynamic() || crate::selector_ctx::has_active_inherited_ops())
        {
            resolved = self.resolve(tree, Some(eff_cursor_over), true, false);
        }
        let cfg = resolved.cfg();
        if resolved.is_hidden() || cfg.sr_only || cfg.visibility != Visibility::Visible {
            return;
        }
        let _custom_vars_guard = cfg
            .custom_vars_tokens()
            .map(IssThemeTokenGuard::enter_tokens);
        let _dir_guard = cfg
            .explicit_direction
            .map(crate::selector_ctx::DirectionGuard::enter);
        let _lh_guard = crate::typography::shaper::TextEnvLineHeightGuard::push(cfg.line_height);
        let _text_env_guard = if cfg
            .source_spec
            .prop_mask()
            .intersects(iss_core::schema::PropBitSet::INHERITED_TEXT)
        {
            crate::frame_context::TextEnvGuard::push(std::sync::Arc::clone(
                &cfg.computed.text.env,
            ))
        } else {
            crate::frame_context::TextEnvGuard::none()
        };
        let _typo_guard =
            crate::frame_context::InheritedTypoGuard::push(cfg.inherited_typo.as_deref());
        let _control_guard =
            crate::frame_context::ControlCtxGuard::push(cfg.inherited_control);

        let (_anc_guard, _fwd_guard, _cq_guard, _suppress_guard) = match &self.mode {
            IssBoxMode::Static(_) | IssBoxMode::StaticLogical(_) => {
                let child_has_in_hover = tree
                    .children
                    .first()
                    .is_some_and(|c| super::read_subtree_flags(c).has_in_hover_desc());
                let live_pressed = tree.state.downcast_ref::<IssBoxTreeState>().live_pressed;
                let h_states = if child_has_in_hover {
                    resolved
                        .self_states()
                        .union(static_hover_states(eff_cursor_over, live_pressed))
                } else {
                    resolved.self_states()
                };
                let has_fwd = !resolved.desc_entries().is_empty()
                    || !resolved.direct_entries().is_empty()
                    || !h_states.is_empty();
                let anc = has_fwd.then(|| {
                    AncestorScopeGuard::enter(
                        crate::selector_ctx::OwnedMarkers::default(),
                        h_states,
                        resolved.desc_states(),
                        Vec::new(),
                        resolved.desc_attrs().to_vec(),
                        resolved.desc_entries(),
                        resolved.direct_entries(),
                        cfg.content_is_layout_delegate,
                        0,
                    )
                });
                let fwd = if anc.is_some() {
                    StaticForwardGuard::none()
                } else {
                    StaticForwardGuard::enter_if_needed(cfg.content_is_layout_delegate)
                };
                (anc, fwd, ContainerQueryGuard::none(), None)
            }
            IssBoxMode::Dynamic(dyn_state) => {
                let sref = dyn_state.base_style.as_style_ref();
                let anc = AncestorScopeGuard::enter(
                    sref.selector_markers(),
                    resolved.self_states(),
                    resolved.desc_states(),
                    dyn_state.forced_state.attrs().to_vec(),
                    resolved.desc_attrs().to_vec(),
                    resolved.desc_entries(),
                    resolved.direct_entries(),
                    dyn_state.content_is_layout_delegate,
                    dyn_state.forced_state.theme_scope_raw(),
                );
                let cq = if resolved.is_query_container() {
                    let insets_h = cfg.border_pad.left
                        + cfg.border_pad.right
                        + cfg.user_pad.left
                        + cfg.user_pad.right;
                    let cq_h = resolved.is_size_container().then(|| {
                        let insets_v = cfg.border_pad.top
                            + cfg.border_pad.bottom
                            + cfg.user_pad.top
                            + cfg.user_pad.bottom;
                        (surface_bounds.height - insets_v).max(0.0)
                    });
                    ContainerQueryGuard::enter_with_axes(
                        (surface_bounds.width - insets_h).max(0.0),
                        cq_h,
                        resolved.container_name(),
                        resolved.is_vertical_container(),
                    )
                } else {
                    ContainerQueryGuard::none()
                };
                let sup = resolved
                    .suppress_native_child()
                    .then(|| SuppressNativeChildSurfaceGuard::enter(true));
                (Some(anc), StaticForwardGuard::none(), cq, sup)
            }
        };

        let Some(child_tree) = tree.children.first() else {
            return;
        };
        let inflow = resolved.inflow_pseudos();
        let child_draw_cursor = if !pe_suppressed {
            if let Some(content_layout) = surface_layout.children().next() {
                let child_vp = if cfg.clip_x || cfg.clip_y {
                    Self::axis_clip_bounds(cfg, surface_bounds, &hit_vp)
                        .unwrap_or_else(|| Rectangle::with_size(Size::ZERO))
                } else {
                    hit_vp
                };
                forward_child_cursor_through_pseudos(
                    eff_cursor,
                    &hit_vp,
                    surface_bounds,
                    content_layout.bounds(),
                    &child_vp,
                    abs_before_bounds,
                    abs_after_bounds,
                    before_pe_none,
                    after_pe_none,
                )
                .0
            } else {
                eff_cursor
            }
        } else {
            eff_cursor
        };

        let host_is_sc = cfg.meta.isolated || (cfg.meta.has_position && cfg.meta.z_explicit);
        let abs_draw = resolved.abs_pseudos().map(|abs| super::draw::AbsPseudoDraw {
            abs,
            before_layout: abs_before_layout,
            after_layout: abs_after_layout,
        });

        // Negative z-index absolute pseudos behind host when host does NOT create its own
        // stacking context (isolated/z-indexed hosts paint negative-z pseudos inside
        // `draw_surface_and_ring` right after host background & border per CSS 2.2 Appendix E).
        // During an escaping-absolute pass the host was already painted by the normal pass; only an
        // escaped absolute host repaints itself (below, at its shifted position).
        let in_escape_pass = crate::frame_context::FrameContext::with(|fc| {
            fc.draw_abs_escape_cb.get().is_some()
        });
        if !host_is_sc
            && !in_escape_pass
            && let Some(abs) = resolved.abs_pseudos()
        {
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

        // Escaping `position: absolute` pass initiated by an enclosing containing block
        // so absolute children inside `position: static` `overflow-hidden`/`overflow-clip`
        // wrappers anchor to their true containing block and paint unclipped.
        if let Some(cb_rect) =
            crate::frame_context::FrameContext::with(|fc| fc.draw_abs_escape_cb.get())
        {
            if cfg.meta.is_absolute {
                struct EscapeClearGuard {
                    prev_cb: Option<Rectangle>,
                    prev_static: bool,
                }
                impl Drop for EscapeClearGuard {
                    fn drop(&mut self) {
                        let _ = crate::frame_context::FrameContext::try_with(|fc| {
                            fc.draw_abs_escape_cb.set(self.prev_cb);
                            fc.draw_in_static_clip.set(self.prev_static);
                        });
                    }
                }
                let _guard = crate::frame_context::FrameContext::with(|fc| {
                    let prev_cb = fc.draw_abs_escape_cb.replace(None);
                    let prev_static = fc.draw_in_static_clip.replace(false);
                    EscapeClearGuard {
                        prev_cb,
                        prev_static,
                    }
                });
                let left_px = cfg.pos_left.and_then(|o| o.resolve(cb_rect.width));
                let right_px = cfg.pos_right.and_then(|o| o.resolve(cb_rect.width));
                let top_px = cfg.pos_top.and_then(|o| o.resolve(cb_rect.height));
                let bottom_px = cfg.pos_bottom.and_then(|o| o.resolve(cb_rect.height));
                let target_x = match (left_px, right_px) {
                    (Some(l), _) => cb_rect.x + l,
                    (None, Some(r)) => cb_rect.x + cb_rect.width - r - surface_bounds.width,
                    (None, None) => surface_bounds.x,
                };
                let target_y = match (top_px, bottom_px) {
                    (Some(t), _) => cb_rect.y + t,
                    (None, Some(b)) => cb_rect.y + cb_rect.height - b - surface_bounds.height,
                    (None, None) => surface_bounds.y,
                };
                let dx = if target_x.is_finite() {
                    target_x - surface_bounds.x
                } else {
                    0.0
                };
                let dy = if target_y.is_finite() {
                    target_y - surface_bounds.y
                } else {
                    0.0
                };
                let shift = Vector::new(dx, dy);
                let shifted_vp = shift_viewport(viewport, shift);
                crate::effects::with_backdrop_tracked_translation(renderer, shift, |renderer| {
                    if !host_is_sc && let Some(abs) = resolved.abs_pseudos() {
                        Self::draw_abs_pseudos_behind(
                            abs,
                            tree,
                            abs_before_layout,
                            abs_after_layout,
                            renderer,
                            theme,
                            style,
                            eff_cursor,
                            &shifted_vp,
                        );
                    }
                    self.draw_surface_and_ring(
                        cfg,
                        tree,
                        inflow,
                        abs_draw,
                        renderer,
                        theme,
                        style,
                        surface_layout,
                        child_draw_cursor,
                        &hit_vp,
                        &shifted_vp,
                    );
                });
                return;
            }
            if cfg.meta.is_abs_cb {
                return;
            }
            if let (Some(child_tree), Some(content_layout)) =
                (tree.children.first(), surface_layout.children().next())
                && super::read_subtree_flags(child_tree).has_escaping_abs() {
                    let child_style = renderer::Style {
                        text_color: cfg.text_color.unwrap_or(style.text_color),
                    };
                    self.content.as_widget().draw(
                        child_tree,
                        renderer,
                        theme,
                        &child_style,
                        content_layout,
                        child_draw_cursor,
                        viewport,
                    );
                }
            return;
        }
        if cfg.meta.is_absolute
            && crate::frame_context::FrameContext::with(|fc| fc.draw_in_static_clip.get())
        {
            return;
        }

        if let Some(target_z) = current_z_pass() {
            if cfg.meta.has_position && cfg.meta.z_explicit {
                if cfg.meta.z_index != target_z {
                    return;
                }
                let _guard = ZPassGuard::set(None);
                if let Some(shift) = sticky_shift {
                    let shifted_vp = shift_viewport(viewport, shift);
                    crate::effects::with_backdrop_tracked_translation(renderer, shift, |renderer| {
                        self.draw_surface_and_ring(
                            cfg,
                            tree,
                            inflow,
                            abs_draw,
                            renderer,
                            theme,
                            style,
                            surface_layout,
                            child_draw_cursor,
                            &hit_vp,
                            &shifted_vp,
                        );
                    });
                } else {
                    self.draw_surface_and_ring(
                        cfg,
                        tree,
                        inflow,
                        abs_draw,
                        renderer,
                        theme,
                        style,
                        surface_layout,
                        child_draw_cursor,
                        &hit_vp,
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
                if let Some(shift) = sticky_shift {
                    let shifted_vp = shift_viewport(viewport, shift);
                    crate::effects::with_backdrop_tracked_translation(renderer, shift, |renderer| {
                        self.draw_surface_and_ring(
                            cfg,
                            tree,
                            inflow,
                            abs_draw,
                            renderer,
                            theme,
                            style,
                            surface_layout,
                            child_draw_cursor,
                            &hit_vp,
                            &shifted_vp,
                        );
                    });
                } else {
                    self.draw_surface_and_ring(
                        cfg,
                        tree,
                        inflow,
                        abs_draw,
                        renderer,
                        theme,
                        style,
                        surface_layout,
                        child_draw_cursor,
                        &hit_vp,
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
                    let Some(content_layout) = surface_layout.children().next() else {
                        return;
                    };
                    if cfg.clip_x || cfg.clip_y {
                        if let Some(clip_bounds) =
                            Self::axis_clip_bounds(cfg, surface_bounds, viewport)
                        {
                            #[cfg(feature = "wgpu")]
                            let _bclip = crate::gpu::GpuBackdropClipGuard::push(clip_bounds);
                            #[cfg(feature = "tiny-skia")]
                            let _sbclip = crate::effects::SkiaBackdropClipGuard::push(clip_bounds);
                            renderer.with_layer(clip_bounds, |renderer| {
                                self.content.as_widget().draw(
                                    child_tree,
                                    renderer,
                                    theme,
                                    &child_style,
                                    content_layout,
                                    child_draw_cursor,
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
                            child_draw_cursor,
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
        if let Some(shift) = sticky_shift {
            let shifted_vp = shift_viewport(viewport, shift);
            crate::effects::with_backdrop_tracked_translation(renderer, shift, |renderer| {
                self.draw_surface_and_ring(
                    cfg,
                    tree,
                    inflow,
                    abs_draw,
                    renderer,
                    theme,
                    style,
                    surface_layout,
                    child_draw_cursor,
                    &hit_vp,
                    &shifted_vp,
                );
            });
        } else {
            self.draw_surface_and_ring(
                cfg,
                tree,
                inflow,
                abs_draw,
                renderer,
                theme,
                style,
                surface_layout,
                child_draw_cursor,
                &hit_vp,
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
        let _vp_guard = crate::frame_context::LiveViewportGuard::enter_if_unset(
            viewport.width,
            viewport.height,
        );
        let mut l_children = layout.children();
        let Some(surface_layout) = l_children.next() else {
            return mouse::Interaction::None;
        };
        let abs_before_bounds = l_children.next().map(|l| l.bounds());
        let abs_after_bounds = l_children.next().map(|l| l.bounds());
        let Some(content_layout) = surface_layout.children().next() else {
            return mouse::Interaction::None;
        };
        let surface_bounds = surface_layout.bounds();

        let (pre_inv_cursor, pre_shifted_vp) = match &self.mode {
            IssBoxMode::Static(_) | IssBoxMode::StaticLogical(_) => self
                .mode
                .static_cfg()
                .expect("static cfg")
                .inverse_map_cursor_and_viewport(cursor, viewport, surface_bounds),
            IssBoxMode::Dynamic(dyn_state) => {
                dyn_state.base_inverse_map_cursor_and_viewport(cursor, viewport, surface_bounds)
            }
        };
        let (pre_before_pe_none, pre_after_pe_none) = cached_pseudo_pe_none_flags(tree);
        let pre_clip_ok = match &self.mode {
            IssBoxMode::Static(_) | IssBoxMode::StaticLogical(_) => {
                let own = resolve_box_clip(self.mode.static_cfg().expect("static cfg"), surface_bounds);
                cursor_passes_clip(pre_inv_cursor, own.as_ref())
            }
            IssBoxMode::Dynamic(dyn_state) => {
                let own = dyn_state.base_style.as_style_ref().clip_path().and_then(|shape| {
                    let sref = dyn_state.base_style.as_style_ref();
                    let pad = sref.resolved_padding();
                    let rb = crate::backend::clip_mask::clip_reference_box(
                        &shape,
                        surface_bounds,
                        sref.resolved_border_widths(),
                        iced::Padding {
                            top: pad[0],
                            right: pad[1],
                            bottom: pad[2],
                            left: pad[3],
                        },
                        sref.resolved_margin(),
                    );
                    let geom = shape.resolve(rb.width, rb.height);
                    (!geom.is_none()).then_some((rb, geom))
                });
                cursor_passes_clip(pre_inv_cursor, own.as_ref())
            }
        };
        let cursor_over = !is_pointer_events_suppressed()
            && pre_clip_ok
            && cursor_over_surface_or_pseudos(
                pre_inv_cursor,
                &pre_shifted_vp,
                surface_bounds,
                abs_before_bounds,
                abs_after_bounds,
                pre_before_pe_none,
                pre_after_pe_none,
            );

        let mut resolved = self.resolve(tree, Some(cursor_over), false, false);
        if resolved.is_hidden() {
            return mouse::Interaction::None;
        }
        let (_pe_guard, suppressed, pe_cursor) = {
            let pe = resolved.cfg().pointer_events;
            if pe != Some(PointerEvents::None) && !is_pointer_events_suppressed() {
                (None, false, cursor)
            } else if pe.is_some() {
                let (g, s, c) = PointerEventsGuard::enter(pe, cursor);
                (Some(g), s, c)
            } else {
                (None, true, mouse::Cursor::Unavailable)
            }
        };
        let sticky_shift = resolved.cfg().active_sticky_or_fixed_shift(surface_bounds);
        let (base_cursor, base_viewport) = match sticky_shift {
            Some(shift) => (
                inverse_translate_cursor(pe_cursor, shift),
                shift_viewport(viewport, shift),
            ),
            None => (pe_cursor, *viewport),
        };
        let (eff_cursor, tx_viewport) = resolved
            .cfg()
            .inverse_map_cursor_and_viewport(base_cursor, &base_viewport, surface_bounds);
        let (before_pe_none, after_pe_none) =
            pseudo_pointer_events_none_flags(resolved.abs_pseudos());
        let own_clip = resolve_box_clip(resolved.cfg(), surface_bounds);
        let clip_ok = cursor_passes_clip(eff_cursor, own_clip.as_ref());
        let eff_cursor_over = !suppressed
            && clip_ok
            && cursor_over_surface_or_pseudos(
                eff_cursor,
                &tx_viewport,
                surface_bounds,
                abs_before_bounds,
                abs_after_bounds,
                before_pe_none,
                after_pe_none,
            );
        if eff_cursor_over != cursor_over
            && (self.is_dynamic() || crate::selector_ctx::has_active_inherited_ops())
        {
            resolved = self.resolve(tree, Some(eff_cursor_over), false, false);
        }
        let cfg = resolved.cfg();
        if resolved.is_hidden() || cfg.sr_only || cfg.visibility != Visibility::Visible {
            return mouse::Interaction::None;
        }
        let _custom_vars_guard = cfg
            .custom_vars_tokens()
            .map(IssThemeTokenGuard::enter_tokens);
        let _dir_guard = cfg
            .explicit_direction
            .map(crate::selector_ctx::DirectionGuard::enter);
        let _lh_guard = crate::typography::shaper::TextEnvLineHeightGuard::push(cfg.line_height);
        let _text_env_guard = if cfg
            .source_spec
            .prop_mask()
            .intersects(iss_core::schema::PropBitSet::INHERITED_TEXT)
        {
            crate::frame_context::TextEnvGuard::push(std::sync::Arc::clone(
                &cfg.computed.text.env,
            ))
        } else {
            crate::frame_context::TextEnvGuard::none()
        };
        let _typo_guard =
            crate::frame_context::InheritedTypoGuard::push(cfg.inherited_typo.as_deref());
        let _control_guard =
            crate::frame_context::ControlCtxGuard::push(cfg.inherited_control);

        if let Some(resize_mode) = cfg.resize.filter(|&r| r != Resize::None) {
            let is_dragging = tree
                .state
                .downcast_ref::<IssBoxTreeState>()
                .resize_state
                .as_deref()
                .is_some_and(|r| r.dragging);
            if is_dragging {
                return IssBoxConfig::resize_interaction(resize_mode);
            }
            if let Some(grip) = IssBoxConfig::resize_grip_rect(surface_bounds, resize_mode)
                && let Some(pos) = eff_cursor.position()
                    && grip.contains(pos) {
                        return IssBoxConfig::resize_interaction(resize_mode);
                    }
        }

        if suppressed && !subtree_has_pointer_events_auto(&tree.children[0]) {
            return mouse::Interaction::None;
        }

        let (_anc_guard, _fwd_guard, _cq_guard) = match &self.mode {
            IssBoxMode::Static(_) | IssBoxMode::StaticLogical(_) => {
                let child_has_in_hover = tree
                    .children
                    .first()
                    .is_some_and(|c| super::read_subtree_flags(c).has_in_hover_desc());
                let live_pressed = tree.state.downcast_ref::<IssBoxTreeState>().live_pressed;
                let h_states = if child_has_in_hover {
                    resolved
                        .self_states()
                        .union(static_hover_states(eff_cursor_over, live_pressed))
                } else {
                    resolved.self_states()
                };
                let has_fwd = !resolved.desc_entries().is_empty()
                    || !resolved.direct_entries().is_empty()
                    || !h_states.is_empty();
                let anc = has_fwd.then(|| {
                    AncestorScopeGuard::enter(
                        crate::selector_ctx::OwnedMarkers::default(),
                        h_states,
                        resolved.desc_states(),
                        Vec::new(),
                        resolved.desc_attrs().to_vec(),
                        resolved.desc_entries(),
                        resolved.direct_entries(),
                        cfg.content_is_layout_delegate,
                        0,
                    )
                });
                let fwd = if anc.is_some() {
                    StaticForwardGuard::none()
                } else {
                    StaticForwardGuard::enter_if_needed(cfg.content_is_layout_delegate)
                };
                (anc, fwd, ContainerQueryGuard::none())
            }
            IssBoxMode::Dynamic(dyn_state) => {
                let sref = dyn_state.base_style.as_style_ref();
                let anc = AncestorScopeGuard::enter(
                    sref.selector_markers(),
                    resolved.self_states(),
                    resolved.desc_states(),
                    dyn_state.forced_state.attrs().to_vec(),
                    resolved.desc_attrs().to_vec(),
                    resolved.desc_entries(),
                    resolved.direct_entries(),
                    dyn_state.content_is_layout_delegate,
                    dyn_state.forced_state.theme_scope_raw(),
                );
                let cq = if resolved.is_query_container() {
                    let insets_h = cfg.border_pad.left
                        + cfg.border_pad.right
                        + cfg.user_pad.left
                        + cfg.user_pad.right;
                    let cq_h = resolved.is_size_container().then(|| {
                        let insets_v = cfg.border_pad.top
                            + cfg.border_pad.bottom
                            + cfg.user_pad.top
                            + cfg.user_pad.bottom;
                        (surface_bounds.height - insets_v).max(0.0)
                    });
                    ContainerQueryGuard::enter_with_axes(
                        (surface_bounds.width - insets_h).max(0.0),
                        cq_h,
                        resolved.container_name(),
                        resolved.is_vertical_container(),
                    )
                } else {
                    ContainerQueryGuard::none()
                };
                (Some(anc), StaticForwardGuard::none(), cq)
            }
        };

        let child_viewport = if cfg.clip_x || cfg.clip_y {
            Self::axis_clip_bounds(cfg, surface_bounds, &tx_viewport)
                .unwrap_or_else(|| Rectangle::with_size(Size::ZERO))
        } else {
            tx_viewport
        };
        let child_cursor = if !suppressed && clip_ok {
            forward_child_cursor_through_pseudos(
                eff_cursor,
                &tx_viewport,
                surface_bounds,
                content_layout.bounds(),
                &child_viewport,
                abs_before_bounds,
                abs_after_bounds,
                before_pe_none,
                after_pe_none,
            )
            .0
        } else {
            mouse::Cursor::Unavailable
        };
        let prev_explicit = crate::surface::replace_child_cursor_explicit(false);
        let _clip_guard = own_clip
            .map(|(rb, g)| crate::backend::clip_mask::ActiveClipGuard::push(rb, g));
        let _persp_guard = cfg.push_child_perspective(surface_bounds);
        let mut child_interaction = self.content.as_widget().mouse_interaction(
            &tree.children[0],
            content_layout,
            child_cursor,
            &child_viewport,
            renderer,
        );
        drop(_persp_guard);
        drop(_clip_guard);
        let child_explicit = crate::surface::replace_child_cursor_explicit(prev_explicit);
        if cfg.user_select == Some(UserSelect::None)
            && child_interaction == mouse::Interaction::Text
        {
            child_interaction = mouse::Interaction::None;
        }
        if child_interaction != mouse::Interaction::None && child_explicit {
            crate::surface::report_cursor_explicit();
            return child_interaction;
        }
        if !suppressed
            && clip_ok
            && cursor_over_surface_or_pseudos(
                eff_cursor,
                &tx_viewport,
                surface_bounds,
                abs_before_bounds,
                abs_after_bounds,
                before_pe_none,
                after_pe_none,
            )
            && let Some(cur) = cfg.cursor {
                if cur != iss_core::Cursor::Auto {
                    crate::surface::report_cursor_explicit();
                    return cursor_with_custom_to_iced_interaction(cur, cfg.cursor_custom());
                }
                if child_interaction != mouse::Interaction::None {
                    crate::surface::report_cursor_explicit();
                    return child_interaction;
                }
            }
        if child_interaction != mouse::Interaction::None {
            return child_interaction;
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
            IssBoxMode::Static(_) | IssBoxMode::StaticLogical(_) => {
                if crate::selector_ctx::has_active_inherited_ops() {
                    let resolved = self.resolve(tree, None, false, false);
                    let cfg = resolved.cfg();
                    (
                        !resolved.is_hidden()
                            && !cfg.sr_only
                            && cfg.visibility == Visibility::Visible,
                        cfg.pure_2d_translation(surface_bounds),
                        None,
                    )
                } else {
                    let cfg = self.mode.static_cfg().expect("static cfg");
                    (
                        !cfg.sr_only && cfg.visibility == Visibility::Visible,
                        cfg.pure_2d_translation(surface_bounds),
                        None,
                    )
                }
            }
            IssBoxMode::Dynamic(dyn_state) => {
                let resolved = self.resolve(tree, None, false, false);
                let cfg = resolved.cfg();
                if resolved.is_hidden() || cfg.sr_only || cfg.visibility != Visibility::Visible {
                    return None;
                }
                let tx = cfg.pure_2d_translation(surface_bounds);
                let sref = dyn_state.base_style.as_style_ref();
                let markers = sref.selector_markers();
                let self_states = resolved.self_states();
                let desc_states = resolved.desc_states();
                let desc_attrs = resolved.desc_attrs().to_vec();
                let desc_ops = resolved.desc_entries();
                let direct_ops = resolved.direct_entries();
                let self_attrs = dyn_state.forced_state.attrs().to_vec();
                let theme_scope_raw = dyn_state.forced_state.theme_scope_raw();
                let cq = if resolved.is_query_container() {
                    let insets = cfg.border_pad.left
                        + cfg.border_pad.right
                        + cfg.user_pad.left
                        + cfg.user_pad.right;
                    Some((
                        (surface_bounds.width - insets).max(0.0),
                        resolved.container_name().map(str::to_string),
                    ))
                } else {
                    None
                };
                let needs_scope = !markers.is_empty()
                    || !self_states.is_empty()
                    || !desc_states.is_empty()
                    || !self_attrs.is_empty()
                    || !desc_attrs.is_empty()
                    || !desc_ops.is_empty()
                    || !direct_ops.is_empty()
                    || theme_scope_raw != 0
                    || cq.is_some();
                let scope = needs_scope.then(|| {
                    OverlayScope::Ancestor(Box::new(crate::theme_scope::AncestorOverlayScope {
                        markers,
                        self_states,
                        desc_states,
                        self_attrs,
                        desc_attrs,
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
                            Some((w, name)) => ContainerQueryGuard::enter(*w, name.as_deref()),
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
                .map(|inner| ScopedOverlay::wrap(inner, OverlayScope::Backdrop(0))),
        }
    }
}
