//! Layered surface, shadow, border, outline, blend, mask, filter, transform, and pseudo-element
//! drawing for unified [`IssBox`].

use iced::advanced::image as adv_image;
use iced::advanced::layout::Layout;
use iced::advanced::renderer;
use iced::advanced::text as adv_text;
use iced::advanced::widget::tree::Tree;
use iced::advanced::Widget;
use iced::border::Border;
use iced::font::Font;
use iced::widget::image as widget_image;
use iced::{mouse, Background, Color, Rectangle, Shadow};

use iss_core::{
    BorderStyle, ColdEffects, ColdTransforms, MixBlendMode, ResolvedCorners,
};

use crate::decorators::{
    clamp_radii_to_clip_stack, corners_to_radius, has_active_rounded_clip, ChildClampRadiusGuard,
    RoundedClipGuard, RoundedClipRect,
};
use crate::pseudo::{
    build_pseudo_box, pseudo_z_index, try_draw_rounded_clipped_solid_pseudo,
};

#[cfg(feature = "wgpu")]
use super::downcast_box_tree_state;
use super::{
    scale_color_alpha, subtree_needs_backdrop, subtree_needs_mix_blend,
    AbsPseudos, InflowPseudos, IssBox, IssBoxConfig,
};

#[cfg(feature = "wgpu")]
#[inline]
fn subtree_has_backdrop_or_hazard(tree: &Tree) -> bool {
    let f = super::read_subtree_flags(tree);
    f.has_backdrop_or_blend() || f.has_single_pass_hazard()
}

/// Returns `true` only when a backdrop group's child subtree is provably safe for `single_pass`
/// promotion back to `main_renderer`:
/// - One or more pairwise non-overlapping `backdrop-filter` descendants (never overlapping glass
///   and never an intervening painted sibling overlapping a later glass card),
/// - Zero static or conditional `mix-blend-*`, `isolate`, non-zero `z-index`, or pseudo-element layers,
/// - Zero clipped `IssBox` or unknown/native widget (`Scrollable`, `Container::clip`, `PaneGrid`,
///   etc.) wrapping a backdrop/blend/hazardous-selector descendant.
#[cfg(feature = "wgpu")]
#[inline]
fn rect_avoids_rounded_corners(rect: Rectangle, bounds: Rectangle, radii: ResolvedCorners) -> bool {
    if rect.x < bounds.x - 0.5
        || rect.y < bounds.y - 0.5
        || (rect.x + rect.width) > (bounds.x + bounds.width) + 0.5
        || (rect.y + rect.height) > (bounds.y + bounds.height) + 0.5
    {
        return false;
    }
    let [tl, tr, br, bl] = radii.to_array();
    if tl > 0.5 && rect.x < bounds.x + tl && rect.y < bounds.y + tl {
        return false;
    }
    if tr > 0.5
        && (rect.x + rect.width) > (bounds.x + bounds.width - tr)
        && rect.y < bounds.y + tr
    {
        return false;
    }
    if br > 0.5
        && (rect.x + rect.width) > (bounds.x + bounds.width - br)
        && (rect.y + rect.height) > (bounds.y + bounds.height - br)
    {
        return false;
    }
    if bl > 0.5
        && rect.x < bounds.x + bl
        && (rect.y + rect.height) > (bounds.y + bounds.height - bl)
    {
        return false;
    }
    true
}

#[cfg(feature = "wgpu")]
fn subtree_safe_for_single_pass_backdrop(
    tree: &Tree,
    child_layout: Option<Layout<'_>>,
    clip_bounds: Rectangle,
    clip_radii: Option<ResolvedCorners>,
) -> bool {
    fn walk(
        node: &Tree,
        layout: Option<Layout<'_>>,
        glass_rects: &mut Vec<Rectangle>,
        post_glass_painted: &mut Vec<Rectangle>,
        clip_bounds: Rectangle,
        clip_radii: Option<ResolvedCorners>,
    ) -> bool {
        if let Some(st) = downcast_box_tree_state(node) {
            let meta = st.meta;
            let has_hazard = st
                .selector
                .as_deref()
                .is_some_and(|sel| sel.has_single_pass_hazard);
            if meta.has_mix_blend
                || meta.isolated
                || has_hazard
                || (meta.z_explicit && meta.z_index != 0)
                || node.children.len() > 1
            {
                return false;
            }
            let surface_l = layout.and_then(|l| l.children().next());
            let inner_l = surface_l.and_then(|sl| sl.children().next());
            if meta.has_backdrop_filter {
                if let Some(l) = surface_l.or(layout) {
                    let b = l.bounds();
                    if glass_rects.iter().any(|r| r.intersects(&b))
                        || post_glass_painted.iter().any(|p| p.intersects(&b))
                    {
                        return false;
                    }
                    if let Some(cr) = clip_radii {
                        if !rect_avoids_rounded_corners(b, clip_bounds, cr) {
                            return false;
                        }
                    }
                    glass_rects.push(b);
                } else if !glass_rects.is_empty() || clip_radii.is_some() {
                    return false;
                } else {
                    glass_rects.push(Rectangle::with_size(iced::Size::ZERO));
                }
            } else {
                if meta.is_clipped && subtree_has_backdrop_or_hazard(node) {
                    return false;
                }
                if !glass_rects.is_empty()
                    && !super::read_subtree_flags(node).has_backdrop_filter()
                {
                    if let Some(l) = surface_l.or(layout) {
                        let b = l.bounds();
                        if let Some(cr) = clip_radii {
                            if !rect_avoids_rounded_corners(b, clip_bounds, cr) {
                                return false;
                            }
                        }
                        post_glass_painted.push(b);
                    } else {
                        return false;
                    }
                }
            }
            return match node.children.first() {
                Some(c) => walk(
                    c,
                    inner_l,
                    glass_rects,
                    post_glass_painted,
                    clip_bounds,
                    clip_radii,
                ),
                None => true,
            };
        }

        if node.tag
            == iced::advanced::widget::tree::Tag::of::<crate::theme_scope::IssTransparentScopeTag>()
        {
            return match node.children.first() {
                Some(c) => walk(
                    c,
                    layout,
                    glass_rects,
                    post_glass_painted,
                    clip_bounds,
                    clip_radii,
                ),
                None => true,
            };
        }

        if crate::decorators::is_stack_tree(node) || crate::flex_grid::is_flex_grid_tree(node) {
            if let Some(l) = layout {
                if l.children().len() == node.children.len() {
                    return node.children.iter().zip(l.children()).all(|(c, cl)| {
                        walk(
                            c,
                            Some(cl),
                            glass_rects,
                            post_glass_painted,
                            clip_bounds,
                            clip_radii,
                        )
                    });
                }
            }
            return node.children.iter().all(|c| {
                walk(
                    c,
                    None,
                    glass_rects,
                    post_glass_painted,
                    clip_bounds,
                    clip_radii,
                )
            });
        }

        if subtree_has_backdrop_or_hazard(node) {
            return false;
        }
        if !glass_rects.is_empty() {
            if let Some(l) = layout {
                let b = l.bounds();
                if let Some(cr) = clip_radii {
                    if !rect_avoids_rounded_corners(b, clip_bounds, cr) {
                        return false;
                    }
                }
                post_glass_painted.push(b);
            } else {
                return false;
            }
        }
        true
    }

    let mut glass_rects = Vec::new();
    let mut post_glass_painted = Vec::new();
    walk(
        tree,
        child_layout,
        &mut glass_rects,
        &mut post_glass_painted,
        clip_bounds,
        clip_radii,
    ) && !glass_rects.is_empty()
}

#[cfg(feature = "wgpu")]
#[inline]
fn cache_mix(mut h: u64, v: u64) -> u64 {
    h ^= v;
    h.wrapping_mul(0x0000_0100_0000_01b3)
}

/// Computes a deterministic, 100% sound cache key for GPU offscreen subtree capture.
///
/// Returns `None` (forcing a live capture) whenever:
/// - the root has pseudo-elements (`::before`/`::after`) or an active hover override,
/// - any descendant has an active CSS transition or keyframe animation,
/// - any descendant is an `IssSnapScrollable` (dynamic scroll offset),
/// - any descendant `IssBox` is currently hovered, or
/// - a native/opaque descendant (e.g. `Button`, `TextInput`) is inside a hovered root.
///
/// For pure-ISS subtrees (`IssBox`, `IssText`, `IssSvg`, `IssStack`, `IssFlex`, `IssGrid`,
/// `Space`, `Column`, `Row`, `Container`), the key is purely content-addressed (independent of
/// screen `(x, y)` and `node_id`), enabling cross-card deduplication AND instant tab switches.
/// For mixed subtrees containing native widgets, `(root.node_id, root.diff_epoch)` is folded in
/// so any `Tree` rebuild or `diff()` invalidates the cache immediately.
#[cfg(feature = "wgpu")]
#[allow(clippy::too_many_arguments)]
fn compute_subtree_cache_key<Renderer>(
    cfg: &IssBoxConfig,
    tree: &Tree,
    inflow: Option<&InflowPseudos>,
    surface_layout: Layout<'_>,
    root_bounds: Rectangle,
    cursor: mouse::Cursor,
    viewport: &Rectangle,
    style: &renderer::Style,
    include_transform: bool,
    include_opacity: bool,
    include_filters: bool,
    kind_tag: u8,
) -> Option<u64>
where
    Renderer: adv_text::Renderer<Font = Font> + 'static,
{
    compute_subtree_cache_key_impl::<Renderer>(
        cfg,
        tree,
        inflow,
        surface_layout,
        root_bounds,
        cursor,
        viewport,
        style,
        include_transform,
        include_opacity,
        include_filters,
        kind_tag,
        false,
    )
}

#[cfg(feature = "wgpu")]
#[allow(clippy::too_many_arguments)]
fn compute_subtree_cache_key_impl<Renderer>(
    cfg: &IssBoxConfig,
    tree: &Tree,
    inflow: Option<&InflowPseudos>,
    surface_layout: Layout<'_>,
    root_bounds: Rectangle,
    cursor: mouse::Cursor,
    viewport: &Rectangle,
    style: &renderer::Style,
    include_transform: bool,
    include_opacity: bool,
    include_filters: bool,
    kind_tag: u8,
    skip_backdrop_filter_descendants: bool,
) -> Option<u64>
where
    Renderer: adv_text::Renderer<Font = Font> + 'static,
{
    if inflow.is_some_and(|p| !p.is_empty()) || tree.children.len() > 1 {
        return None;
    }
    let root_st = downcast_box_tree_state(tree)?;

    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    h = cache_mix(h, u64::from(kind_tag));
    h = cache_mix(
        h,
        cfg.visual_hash(include_transform, include_opacity, include_filters),
    );
    h = cache_mix(h, u64::from(root_bounds.width.round().to_bits()));
    h = cache_mix(h, u64::from(root_bounds.height.round().to_bits()));
    h = cache_mix(h, u64::from(crate::selector_ctx::is_current_forced_colors()));
    h = cache_mix(h, u64::from(crate::selector_ctx::is_current_direction_rtl()));
    h = cache_mix(h, u64::from(crate::selector_ctx::current_effective_dark()));
    h = cache_mix(h, crate::theme_scope::current_theme_stack_hash());
    h = cache_mix(
        h,
        crate::selector_ctx::compute_resolve_env_key(
            0,
            iss_core::NodeStateFlags::NONE,
            &[],
            iss_core::NodeStateFlags::NONE,
            &[],
            false,
            0,
            None,
            None,
        ),
    );
    h = cache_mix(
        h,
        u64::from(crate::effects::current_inherited_fallback_opacity().to_bits()),
    );
    if let Some(sel) = root_st.selector.as_deref() {
        let mut bits = (u64::from(root_st.live_focused) << 2)
            | (u64::from(root_st.live_focus_visible) << 3)
            | (u64::from(root_st.live_focus_within) << 4);
        if sel.hover_sensitive
            || sel.markers.has_any_group()
            || sel.markers.has_any_peer()
            || root_st.subtree_flags.has_in_hover_desc()
        {
            bits |= u64::from(root_st.live_hover) | (u64::from(root_st.live_pressed) << 1);
        }
        h = cache_mix(h, bits);
    }

    let mut has_opaque_native = false;
    let mut has_theme_dep = root_st.selector.is_some();
    let mut has_text_desc = false;
    #[allow(clippy::too_many_arguments)]
    fn walk_desc<R>(
        tree: &Tree,
        layout: Layout<'_>,
        origin_x: f32,
        origin_y: f32,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        root_pressed: bool,
        skip_backdrop_filter_descendants: bool,
        h: &mut u64,
        has_opaque_native: &mut bool,
        has_theme_dep: &mut bool,
        has_text_desc: &mut bool,
    ) -> bool
    where
        R: adv_text::Renderer<Font = Font> + 'static,
    {
        // Unwrap transparent `iced::widget::Container` layout shells around multi-child containers.
        let mut layout = layout;
        if downcast_box_tree_state(tree).is_none() {
            while tree.children.len() > 1 && layout.children().count() == 1 {
                if let Some(next_l) = layout.children().next() {
                    layout = next_l;
                } else {
                    break;
                }
            }
        }

        if let Some(st) = downcast_box_tree_state(tree) {
            if skip_backdrop_filter_descendants && st.meta.has_backdrop_filter {
                return true;
            }
            if st.animation.is_some()
                || st.transition.as_deref().is_some_and(|t| t.active.is_some())
                || st.resize_state.as_deref().is_some_and(|r| r.dragging)
                || tree.children.len() > 1
            {
                return false;
            }
            let b = layout.bounds();
            *h = cache_mix(*h, u64::from((b.x - origin_x).round().to_bits()));
            *h = cache_mix(*h, u64::from((b.y - origin_y).round().to_bits()));
            *h = cache_mix(*h, u64::from(b.width.round().to_bits()));
            *h = cache_mix(*h, u64::from(b.height.round().to_bits()));
            let hover_sensitive = st.selector.as_deref().is_some_and(|sel| {
                sel.hover_sensitive
                    || sel.markers.has_any_group()
                    || sel.markers.has_any_peer()
            }) || st.subtree_flags.has_in_hover_desc()
                || crate::selector_ctx::has_active_inherited_hover_ops();
            if st.selector.is_some() {
                *has_theme_dep = true;
            }
            *h = cache_mix(*h, 0xB001);
            let live_vhash = st
                .resolve_cache
                .borrow()
                .as_ref()
                .map_or(st.visual_hash, |c| c.visual_hash);
            *h = cache_mix(*h, live_vhash);
            if hover_sensitive {
                let over_box = b
                    .intersection(viewport)
                    .is_some_and(|hit| cursor.is_over(hit));
                *h = cache_mix(
                    *h,
                    u64::from(st.live_hover)
                        | (u64::from(st.live_pressed) << 1)
                        | (u64::from(st.live_focused) << 2)
                        | (u64::from(st.live_focus_visible) << 3)
                        | (u64::from(st.live_focus_within) << 4)
                        | (u64::from(over_box) << 5),
                );
            } else if st.selector.is_some() {
                *h = cache_mix(
                    *h,
                    u64::from(st.live_hover)
                        | (u64::from(st.live_pressed) << 1)
                        | (u64::from(st.live_focused) << 2)
                        | (u64::from(st.live_focus_visible) << 3)
                        | (u64::from(st.live_focus_within) << 4),
                );
            }
            if let Some(surface_layout) = layout.children().next() {
                if let (Some(ct), Some(cl)) =
                    (tree.children.first(), surface_layout.children().next())
                {
                    return walk_desc::<R>(
                        ct,
                        cl,
                        origin_x,
                        origin_y,
                        cursor,
                        viewport,
                        root_pressed || st.live_pressed,
                        skip_backdrop_filter_descendants,
                        h,
                        has_opaque_native,
                        has_theme_dep,
                        has_text_desc,
                    );
                }
            }
            return true;
        }

        let b = layout.bounds();
        *h = cache_mix(*h, u64::from((b.x - origin_x).round().to_bits()));
        *h = cache_mix(*h, u64::from((b.y - origin_y).round().to_bits()));
        *h = cache_mix(*h, u64::from(b.width.round().to_bits()));
        *h = cache_mix(*h, u64::from(b.height.round().to_bits()));

        if let Some(th) = crate::typography::iss_text_cached_hash::<R::Paragraph>(tree) {
            *has_text_desc = true;
            *has_theme_dep = true;
            *h = cache_mix(*h, 0x7E57);
            *h = cache_mix(*h, th);
            return true;
        }

        if let Some(th) = crate::widgets::iss_native_text_cache_hash::<R::Paragraph>(tree) {
            *has_text_desc = true;
            *has_theme_dep = true;
            *h = cache_mix(*h, 0x7E58);
            *h = cache_mix(*h, th);
            return true;
        }

        if let Some(sh) = crate::svg::iss_svg_visual_hash(tree) {
            *has_theme_dep = true;
            *h = cache_mix(*h, 0x5647);
            *h = cache_mix(*h, sh);
            return true;
        }

        if let Some((btn_hash, is_pressed)) = crate::widgets::iss_aligned_button_cache_hash(tree) {
            *has_theme_dep = true;
            let over_btn = b
                .intersection(viewport)
                .is_some_and(|hit| cursor.is_over(hit));
            if is_pressed || (over_btn && root_pressed) {
                return false;
            }
            *h = cache_mix(*h, 0xB771);
            *h = cache_mix(*h, btn_hash);
            *h = cache_mix(*h, u64::from(over_btn));
            // `IssAlignedButton`'s `tree.children[0]` is `iced::widget::Button` whose child
            // `children[0]` is the button content, matching `layout.children()[0]`.
            if let (Some(content_tree), Some(content_layout)) = (
                tree.children
                    .first()
                    .and_then(|btn_t| btn_t.children.first()),
                layout.children().next(),
            ) {
                return walk_desc::<R>(
                    content_tree,
                    content_layout,
                    origin_x,
                    origin_y,
                    cursor,
                    viewport,
                    root_pressed,
                    skip_backdrop_filter_descendants,
                    h,
                    has_opaque_native,
                    has_theme_dep,
                    has_text_desc,
                );
            }
            return true;
        }

        if let Some((scroll_hash, is_animating)) = crate::snap_scroll::snap_scroll_cache_hash(tree)
        {
            *has_theme_dep = true;
            let over_scroll = b
                .intersection(viewport)
                .is_some_and(|hit| cursor.is_over(hit));
            if is_animating || (over_scroll && root_pressed) {
                return false;
            }
            *h = cache_mix(*h, 0x5C80);
            *h = cache_mix(*h, scroll_hash);
            *h = cache_mix(*h, u64::from(over_scroll));
            // `IssSnapScrollable`'s `tree.children[0]` is `iced::widget::Scrollable` whose
            // `children[0]` is the scrollable content matching `layout.children()[0]`.
            if let (Some(content_tree), Some(content_layout)) = (
                tree.children
                    .first()
                    .and_then(|sc_t| sc_t.children.first()),
                layout.children().next(),
            ) {
                return walk_desc::<R>(
                    content_tree,
                    content_layout,
                    origin_x,
                    origin_y,
                    cursor,
                    viewport,
                    root_pressed,
                    skip_backdrop_filter_descendants,
                    h,
                    has_opaque_native,
                    has_theme_dep,
                    has_text_desc,
                );
            }
            return true;
        }

        if tree.tag
            == iced::advanced::widget::tree::Tag::of::<crate::theme_scope::IssTransparentScopeTag>()
        {
            let scope_st = tree
                .state
                .downcast_ref::<crate::theme_scope::IssTransparentScopeState>();
            let theme_code: u64 = match scope_st.theme_dark {
                None => 0,
                Some(false) => 1,
                Some(true) => 2,
            };
            let dir_code: u64 = match scope_st.dir_rtl {
                None => 0,
                Some(false) => 1,
                Some(true) => 2,
            };
            if scope_st.theme_dark.is_some() || scope_st.has_override {
                *has_theme_dep = true;
            }
            if scope_st.has_override {
                *has_opaque_native = true;
            }
            *h = cache_mix(*h, 0x5C09);
            *h = cache_mix(*h, theme_code | (dir_code << 2) | (u64::from(scope_st.has_override) << 4));
            *h = cache_mix(*h, scope_st.scope_hash);
            *h = cache_mix(*h, tree.children.len() as u64);
            for (ct, cl) in tree.children.iter().zip(layout.children()) {
                if !walk_desc::<R>(
                    ct,
                    cl,
                    origin_x,
                    origin_y,
                    cursor,
                    viewport,
                    root_pressed,
                    skip_backdrop_filter_descendants,
                    h,
                    has_opaque_native,
                    has_theme_dep,
                    has_text_desc,
                ) {
                    return false;
                }
            }
            return true;
        }

        if tree.tag
            == iced::advanced::widget::tree::Tag::of::<crate::selector_box::IssInertSpaceTag>()
        {
            *h = cache_mix(*h, 0x59AC);
            return true;
        }

        if tree.tag
            == iced::advanced::widget::tree::Tag::of::<crate::selector_ctx::IssNativeStyleHint>()
        {
            let hint = tree
                .state
                .downcast_ref::<crate::selector_ctx::IssNativeStyleHint>();
            *h = cache_mix(*h, 0x4C04);
            *h = cache_mix(*h, hint.visual_hash());
            *h = cache_mix(*h, tree.children.len() as u64);
            if let (Some(ct), Some(cl)) = (tree.children.first(), layout.children().next()) {
                return walk_desc::<R>(
                    ct,
                    cl,
                    origin_x,
                    origin_y,
                    cursor,
                    viewport,
                    root_pressed,
                    skip_backdrop_filter_descendants,
                    h,
                    has_opaque_native,
                    has_theme_dep,
                    has_text_desc,
                );
            }
            return true;
        }

        if crate::theme_scope::is_backdrop_host_tree(tree)
            || crate::decorators::is_stack_tree(tree)
            || crate::flex_grid::is_flex_grid_tree(tree)
        {
            *h = cache_mix(*h, 0xC047);
            if crate::flex_grid::is_flex_grid_tree(tree) {
                let div_hash = crate::flex_grid::flex_grid_divider_hash(tree);
                let surf_hash = crate::flex_grid::flex_grid_surface_hash(tree);
                *h = cache_mix(*h, div_hash);
                *h = cache_mix(*h, surf_hash);
                if div_hash != 0 || surf_hash != 0 {
                    *has_text_desc = true;
                }
            }
            *h = cache_mix(*h, tree.children.len() as u64);
            for (ct, cl) in tree.children.iter().zip(layout.children()) {
                if !walk_desc::<R>(
                    ct,
                    cl,
                    origin_x,
                    origin_y,
                    cursor,
                    viewport,
                    root_pressed,
                    skip_backdrop_filter_descendants,
                    h,
                    has_opaque_native,
                    has_theme_dep,
                    has_text_desc,
                ) {
                    return false;
                }
            }
            return true;
        }

        // Live text inputs mutate internal visual state (caret blink, text selection)
        // without triggering `diff()`.
        if tree.tag
            == iced::advanced::widget::tree::Tag::of::<
                iced::widget::text_input::State<R::Paragraph>,
            >()
        {
            return false;
        }

        // Native interactive/opaque widget (`Button`, `Text`, `Image`, `Slider`, etc.):
        let over_native = b
            .intersection(viewport)
            .is_some_and(|hit| cursor.is_over(hit));
        if over_native && root_pressed {
            return false;
        }
        *has_opaque_native = true;
        *has_theme_dep = true;
        *has_text_desc = true;
        *h = cache_mix(*h, 0x4A71);
        *h = cache_mix(*h, u64::from(over_native));
        *h = cache_mix(*h, tree.children.len() as u64);
        for (ct, cl) in tree.children.iter().zip(layout.children()) {
            if !walk_desc::<R>(
                ct,
                cl,
                origin_x,
                origin_y,
                cursor,
                viewport,
                root_pressed,
                skip_backdrop_filter_descendants,
                h,
                has_opaque_native,
                has_theme_dep,
                has_text_desc,
            ) {
                return false;
            }
        }
        true
    }

    if let (Some(content_tree), Some(content_layout)) =
        (tree.children.first(), surface_layout.children().next())
    {
        if !walk_desc::<Renderer>(
            content_tree,
            content_layout,
            root_bounds.x,
            root_bounds.y,
            cursor,
            viewport,
            root_st.live_pressed,
            skip_backdrop_filter_descendants,
            &mut h,
            &mut has_opaque_native,
            &mut has_theme_dep,
            &mut has_text_desc,
        ) {
            return None;
        }
    }

    if has_theme_dep {
        let theme_code: u64 = match crate::theme_scope::current_theme_scope() {
            None => 0,
            Some(false) => 1,
            Some(true) => 2,
        };
        h = cache_mix(h, theme_code);
    }
    if has_text_desc {
        h = cache_mix(h, u64::from(style.text_color.r.to_bits()));
        h = cache_mix(h, u64::from(style.text_color.g.to_bits()));
        h = cache_mix(h, u64::from(style.text_color.b.to_bits()));
        h = cache_mix(h, u64::from(style.text_color.a.to_bits()));
    }

    if has_opaque_native {
        h = cache_mix(h, root_st.node_id);
        h = cache_mix(h, root_st.diff_epoch);
    }

    Some(h)
}

impl<'a, Message, Theme, Renderer> IssBox<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: adv_text::Renderer<Font = Font>
        + adv_image::Renderer<Handle = widget_image::Handle>
        + 'static,
{
    #[inline]
    fn has_uniform_solid_border_eff(
        cfg: &IssBoxConfig,
        border_widths: [f32; 4],
        border_colors: [Color; 4],
    ) -> Option<(f32, Color)> {
        if cfg.border_style != BorderStyle::Solid {
            return None;
        }
        let bw = border_widths[0];
        if (bw - border_widths[1]).abs() >= 1e-4
            || (bw - border_widths[2]).abs() >= 1e-4
            || (bw - border_widths[3]).abs() >= 1e-4
        {
            return None;
        }
        let c = border_colors;
        let same_col = (c[0].r - c[1].r).abs() < 1e-4
            && (c[0].g - c[1].g).abs() < 1e-4
            && (c[0].b - c[1].b).abs() < 1e-4
            && (c[0].a - c[1].a).abs() < 1e-4
            && (c[1].r - c[2].r).abs() < 1e-4
            && (c[1].g - c[2].g).abs() < 1e-4
            && (c[1].b - c[2].b).abs() < 1e-4
            && (c[1].a - c[2].a).abs() < 1e-4
            && (c[2].r - c[3].r).abs() < 1e-4
            && (c[2].g - c[3].g).abs() < 1e-4
            && (c[2].b - c[3].b).abs() < 1e-4
            && (c[2].a - c[3].a).abs() < 1e-4;
        if same_col {
            Some((bw, c[0]))
        } else {
            None
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_surface_and_ring(
        &self,
        cfg: &IssBoxConfig,
        tree: &Tree,
        inflow: Option<&InflowPseudos>,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        surface_layout: Layout<'_>,
        eff_cursor: mouse::Cursor,
        hit_viewport: &Rectangle,
        viewport: &Rectangle,
    ) {
        #[cfg(not(feature = "wgpu"))]
        let _ = hit_viewport;
        let raw_bounds = surface_layout.bounds();
        let eff_opacity = cfg.opacity.clamp(0.0, 1.0);
        if eff_opacity <= 0.001 {
            return;
        }
        let snap_for_outline_or_styled_border = cfg.outline.is_some()
            || matches!(
                cfg.border_style,
                BorderStyle::Dashed | BorderStyle::Dotted | BorderStyle::Double
            );
        let bounds = if snap_for_outline_or_styled_border {
            let x0 = raw_bounds.x.round();
            let y0 = raw_bounds.y.round();
            let x1 = (raw_bounds.x + raw_bounds.width).round();
            let y1 = (raw_bounds.y + raw_bounds.height).round();
            Rectangle {
                x: x0,
                y: y0,
                width: (x1 - x0).max(0.0),
                height: (y1 - y0).max(0.0),
            }
        } else {
            raw_bounds
        };
        if !bounds.width.is_finite()
            || !bounds.height.is_finite()
            || bounds.width <= 0.0
            || bounds.height <= 0.0
        {
            return;
        }

        let _will_change_guard = cfg.will_change.and_then(|wc| match wc {
            iss_core::WillChange::Auto => None,
            iss_core::WillChange::Transform
            | iss_core::WillChange::Contents
            | iss_core::WillChange::Scroll
            | iss_core::WillChange::Custom => {
                let mut h: u64 = 0xcbf2_9ce4_8422_2325;
                crate::effects::fnv1a_u64(&mut h, &[wc as u8]);
                crate::effects::fnv1a_u64(&mut h, &bounds.x.round().to_bits().to_le_bytes());
                crate::effects::fnv1a_u64(&mut h, &bounds.y.round().to_bits().to_le_bytes());
                crate::effects::fnv1a_u64(&mut h, &bounds.width.round().to_bits().to_le_bytes());
                crate::effects::fnv1a_u64(&mut h, &bounds.height.round().to_bits().to_le_bytes());
                Some(crate::interactivity::WillChangePinGuard::enter(Some(h)))
            }
        });

        let tr_opt = cfg.cold_transforms.as_ref();
        let zoom_opt = cfg.active_zoom();
        let has_transform = tr_opt.is_some_and(ColdTransforms::has_active_transform);
        let eff_bounds = match zoom_opt {
            Some(z) => Rectangle {
                x: bounds.x,
                y: bounds.y,
                width: (bounds.width * z).round(),
                height: (bounds.height * z).round(),
            },
            None => bounds,
        };

        let eff_opacity_top = cfg.opacity.clamp(0.0, 1.0);
        if eff_opacity_top <= 1e-4 {
            return;
        }

        // Fold opacity into the GPU transform-warp shader when no zoom/mix-blend/mask/filter is
        // active so combined transform+opacity animations (e.g. `animate-ping`) capture ONCE and
        // hit 100% GPU texture cache across all 60fps frames!
        #[cfg(feature = "wgpu")]
        let fold_opacity_in_transform = has_transform
            && eff_opacity_top < 0.999
            && zoom_opt.is_none()
            && crate::gpu::is_wgpu_renderer(renderer)
            && cfg
                .cold_effects
                .as_ref()
                .and_then(ColdEffects::mix_blend_mode)
                .is_none_or(|m| m == MixBlendMode::Normal)
            && !cfg.has_active_mask()
            && !cfg.has_active_clip_path()
            && cfg.filter_chain.is_empty()
            && cfg.backdrop_filter_chain.is_empty()
            && tr_opt.is_some_and(|tr| {
                crate::transforms::pure_2d_translation(tr, cfg.transform_arbitrary(), eff_bounds)
                    .is_none()
            });
        #[cfg(not(feature = "wgpu"))]
        let fold_opacity_in_transform = false;

        let draw_with_zoom_and_effects = |r: &mut Renderer, vp: &Rectangle, opacity_folded: bool| {
            let _persp_guard = tr_opt
                .and_then(|tr| crate::transforms::perspective_ctx_for_container(tr, eff_bounds))
                .map(|ctx| crate::transforms::PerspectiveGuard::push(Some(ctx)));

            if let Some(z) = zoom_opt {
                #[cfg(feature = "wgpu")]
                let _cache_guard = crate::gpu::is_wgpu_renderer(r).then(|| {
                    crate::gpu::CaptureCacheKeyGuard::enter(compute_subtree_cache_key::<Renderer>(
                        cfg,
                        tree,
                        inflow,
                        surface_layout,
                        bounds,
                        eff_cursor,
                        hit_viewport,
                        style,
                        false,
                        true,
                        true,
                        2,
                    ))
                });
                if crate::transforms::draw_subtree_with_zoom(r, bounds, z, vp, |zr, zvp| {
                    self.draw_surface_with_blend(
                        cfg,
                        tree,
                        inflow,
                        zr,
                        theme,
                        style,
                        surface_layout,
                        bounds,
                        eff_cursor,
                        zvp,
                        opacity_folded,
                    );
                }) {
                    return;
                }
            }

            self.draw_surface_with_blend(
                cfg,
                tree,
                inflow,
                r,
                theme,
                style,
                surface_layout,
                bounds,
                eff_cursor,
                vp,
                opacity_folded,
            );
        };

        if has_transform {
            let tr = tr_opt.expect("checked");
            #[cfg(feature = "wgpu")]
            let _cache_guard = crate::gpu::is_wgpu_renderer(renderer).then(|| {
                crate::gpu::CaptureCacheKeyGuard::enter(compute_subtree_cache_key::<Renderer>(
                    cfg,
                    tree,
                    inflow,
                    surface_layout,
                    bounds,
                    eff_cursor,
                    hit_viewport,
                    style,
                    false,
                    !fold_opacity_in_transform,
                    true,
                    1,
                ))
            });
            let transform_op = if fold_opacity_in_transform {
                eff_opacity_top
            } else {
                1.0
            };
            let capture_pad = cfg.transform_capture_pad();
            if crate::transforms::draw_subtree_with_transform(
                renderer,
                eff_bounds,
                tr,
                cfg.transform_arbitrary(),
                viewport,
                transform_op,
                capture_pad,
                |r, vp| draw_with_zoom_and_effects(r, vp, fold_opacity_in_transform),
            ) {
                return;
            }
        }

        draw_with_zoom_and_effects(renderer, viewport, false);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_surface_with_blend(
        &self,
        cfg: &IssBoxConfig,
        tree: &Tree,
        inflow: Option<&InflowPseudos>,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        surface_layout: Layout<'_>,
        bounds: Rectangle,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        opacity_folded: bool,
    ) {
        let mix_blend = cfg
            .cold_effects
            .as_ref()
            .and_then(ColdEffects::mix_blend_mode)
            .filter(|&m| m != MixBlendMode::Normal);

        if let Some(mode) = mix_blend {
            if crate::effects::draw_with_mix_blend(renderer, bounds, mode, viewport, |r, vp| {
                self.draw_surface_layered(
                    cfg,
                    tree,
                    inflow,
                    r,
                    theme,
                    style,
                    surface_layout,
                    bounds,
                    cursor,
                    vp,
                    opacity_folded,
                );
            }) {
                return;
            }
        }

        self.draw_surface_layered(
            cfg,
            tree,
            inflow,
            renderer,
            theme,
            style,
            surface_layout,
            bounds,
            cursor,
            viewport,
            opacity_folded,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_surface_layered(
        &self,
        cfg: &IssBoxConfig,
        tree: &Tree,
        inflow: Option<&InflowPseudos>,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        surface_layout: Layout<'_>,
        bounds: Rectangle,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        opacity_folded: bool,
    ) {
        let eff_opacity = if opacity_folded {
            1.0
        } else {
            cfg.opacity.clamp(0.0, 1.0)
        };
        // CSS `opacity: 0` hides the entire subtree on ALL backends (both `tiny-skia` and `wgpu`)
        // without allocating an offscreen surface.
        if eff_opacity <= 1e-4 {
            return;
        }
        let eff_border_radius = cfg.border_radius.resolve(bounds.width, bounds.height);
        let eff_border_widths = cfg.border_widths;
        let has_mask = cfg.has_active_mask();
        let resolved_clip = cfg.clip_path().map(|shape| {
            let ref_box = crate::backend::clip_mask::clip_reference_box(
                shape,
                bounds,
                eff_border_widths,
                cfg.user_pad,
                cfg.margin,
            );
            let geom = shape.resolve(ref_box.width, ref_box.height);
            (ref_box, geom)
        });
        let clip_arg = resolved_clip.as_ref().map(|(rb, g)| (*rb, g));
        let has_clip_path = resolved_clip.as_ref().is_some_and(|(_, g)| !g.is_none());
        let has_element_filter = !cfg.filter_chain.is_empty();
        let needs_subtree_layer =
            eff_opacity < 0.999 || has_mask || has_element_filter || has_clip_path;

        // If this element has BOTH a backdrop-filter AND an offscreen subtree layer (opacity/mask/filter),
        // flush the active backdrop BEFORE swapping to the offscreen subtree renderer.
        #[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
        let flushed_backdrop = {
            let has_backdrop_filter = !cfg.backdrop_filter_chain.is_empty();
            if has_backdrop_filter && needs_subtree_layer && crate::effects::has_active_backdrop() {
                crate::effects::flush_active_backdrop(renderer)
            } else {
                false
            }
        };
        #[cfg(not(any(feature = "tiny-skia", feature = "wgpu")))]
        let flushed_backdrop = false;

        if has_element_filter {
            let current_color = cfg.text_color.unwrap_or(style.text_color);
            let live_chain;
            let active_chain = if cfg
                .cold_filters
                .as_ref()
                .is_some_and(|f| {
                    matches!(
                        f.drop_shadow_color(),
                        Some(iss_core::ShadowColor::Current | iss_core::ShadowColor::Inherit)
                    )
                })
            {
                live_chain = crate::filters::filter_chain_from_cold_filters(
                    cfg.cold_filters.as_ref().expect("checked"),
                    false,
                    current_color,
                );
                &live_chain
            } else {
                &cfg.filter_chain
            };
            #[cfg(feature = "wgpu")]
            let _cache_guard = crate::gpu::is_wgpu_renderer(renderer).then(|| {
                crate::gpu::CaptureCacheKeyGuard::enter(compute_subtree_cache_key::<Renderer>(
                    cfg,
                    tree,
                    inflow,
                    surface_layout,
                    bounds,
                    cursor,
                    viewport,
                    style,
                    false,
                    false,
                    false,
                    3,
                ))
            });
            let extra_outer_pad = crate::effects::decorations_outer_bleed_pad(
                cfg.shadow_preset,
                cfg.shadow,
                cfg.ring_width,
                cfg.ring_inset,
                cfg.outline,
                cfg.cold_effects.as_ref(),
            );
            if crate::filters::draw_subtree_with_filters_with_pad(
                renderer,
                bounds,
                eff_border_widths,
                eff_border_radius,
                cfg.user_pad,
                eff_opacity,
                cfg.cold_effects.as_ref(),
                cfg.custom_mask_specs(),
                clip_arg,
                active_chain,
                viewport,
                extra_outer_pad,
                |r, vp| {
                    self.draw_surface_maybe_backdrop(
                        cfg,
                        tree,
                        inflow,
                        r,
                        theme,
                        style,
                        surface_layout,
                        bounds,
                        cursor,
                        vp,
                        1.0,
                        1.0,
                        flushed_backdrop,
                    );
                },
            ) {
                return;
            }
        } else if needs_subtree_layer {
            #[cfg(feature = "wgpu")]
            let _cache_guard = crate::gpu::is_wgpu_renderer(renderer).then(|| {
                crate::gpu::CaptureCacheKeyGuard::enter(compute_subtree_cache_key::<Renderer>(
                    cfg,
                    tree,
                    inflow,
                    surface_layout,
                    bounds,
                    cursor,
                    viewport,
                    style,
                    false,
                    false,
                    true,
                    4,
                ))
            });
            let extra_outer_pad = crate::effects::decorations_outer_bleed_pad(
                cfg.shadow_preset,
                cfg.shadow,
                cfg.ring_width,
                cfg.ring_inset,
                cfg.outline,
                cfg.cold_effects.as_ref(),
            );
            if crate::effects::draw_subtree_with_opacity_and_mask_with_pad(
                renderer,
                bounds,
                eff_border_widths,
                eff_border_radius,
                cfg.user_pad,
                eff_opacity,
                cfg.cold_effects.as_ref(),
                cfg.custom_mask_specs(),
                clip_arg,
                viewport,
                extra_outer_pad,
                |r, vp| {
                    self.draw_surface_maybe_backdrop(
                        cfg,
                        tree,
                        inflow,
                        r,
                        theme,
                        style,
                        surface_layout,
                        bounds,
                        cursor,
                        vp,
                        1.0,
                        1.0,
                        flushed_backdrop,
                    );
                },
            ) {
                return;
            }
        }

        // Fallback path (`wgpu` or when offscreen compositing is unavailable / not needed):
        // multiply thread-local `INHERITED_FALLBACK_OPACITY` via RAII guard so every nested
        // `IssBox`, `Container`, `IssText`, `IssImage`, and `IssSvg`/`IssSvgHandle` dims cleanly
        // without double-dimming when `tiny-skia` offscreen compositing handled opacity above.
        let own_fallback = if needs_subtree_layer {
            eff_opacity
        } else {
            1.0
        };
        let _fb_guard = crate::effects::FallbackOpacityGuard::multiply(own_fallback);
        let fallback_opacity = crate::effects::current_inherited_fallback_opacity();
        self.draw_surface_maybe_backdrop(
            cfg,
            tree,
            inflow,
            renderer,
            theme,
            style,
            surface_layout,
            bounds,
            cursor,
            viewport,
            fallback_opacity,
            own_fallback,
            flushed_backdrop,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_surface_maybe_backdrop(
        &self,
        cfg: &IssBoxConfig,
        tree: &Tree,
        inflow: Option<&InflowPseudos>,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        surface_layout: Layout<'_>,
        bounds: Rectangle,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        fallback_opacity: f32,
        own_fallback: f32,
        flushed_backdrop: bool,
    ) {
        let Some(child_tree) = tree.children.first() else {
            return;
        };
        let in_overlay = crate::effects::is_in_overlay_draw();
        let starts_backdrop = (!crate::effects::has_active_backdrop()
            && if in_overlay {
                subtree_needs_mix_blend(child_tree)
            } else {
                subtree_needs_backdrop(child_tree)
            })
            || (cfg.meta.isolated && subtree_needs_mix_blend(child_tree));

        if starts_backdrop {
            let clip_radii = if cfg.clip_rounded {
                let resolved_r = cfg.border_radius.resolve(bounds.width, bounds.height);
                Some(clamp_radii_to_clip_stack(bounds, resolved_r))
            } else {
                None
            };
            #[cfg(feature = "wgpu")]
            let (_cache_guard, _pre_glass_guard) = if crate::gpu::is_wgpu_renderer(renderer)
                && !crate::effects::has_active_backdrop()
            {
                let has_mix = subtree_needs_mix_blend(child_tree);
                let can_single_pass = !has_mix
                    && inflow.is_none_or(|p| p.is_empty())
                    && tree.children.len() == 1
                    && cfg.backdrop_filter_chain.is_empty()
                    && subtree_safe_for_single_pass_backdrop(
                        child_tree,
                        surface_layout.children().next(),
                        bounds,
                        clip_radii,
                    );
                let full_k = if !can_single_pass {
                    compute_subtree_cache_key::<Renderer>(
                        cfg,
                        tree,
                        inflow,
                        surface_layout,
                        bounds,
                        cursor,
                        viewport,
                        style,
                        true,
                        true,
                        true,
                        5,
                    )
                } else {
                    None
                };
                let pre_glass_k = can_single_pass
                    .then(|| {
                        compute_subtree_cache_key_impl::<Renderer>(
                            cfg,
                            tree,
                            inflow,
                            surface_layout,
                            bounds,
                            cursor,
                            viewport,
                            style,
                            true,
                            true,
                            true,
                            7,
                            true,
                        )
                    })
                    .flatten();
                (
                    Some(crate::gpu::CaptureCacheKeyGuard::enter(full_k)),
                    Some(crate::gpu::BackdropPreGlassKeyGuard::enter(
                        pre_glass_k,
                        can_single_pass,
                    )),
                )
            } else {
                (None, None)
            };
            if crate::effects::run_backdrop_group_clipped(
                renderer,
                bounds,
                clip_radii,
                viewport,
                |r, vp| {
                    self.draw_surface_raw(
                        cfg,
                        tree,
                        inflow,
                        r,
                        theme,
                        style,
                        surface_layout,
                        bounds,
                        cursor,
                        vp,
                        fallback_opacity,
                        own_fallback,
                        flushed_backdrop,
                    );
                },
            ) {
                return;
            }
        }

        self.draw_surface_raw(
            cfg,
            tree,
            inflow,
            renderer,
            theme,
            style,
            surface_layout,
            bounds,
            cursor,
            viewport,
            fallback_opacity,
            own_fallback,
            flushed_backdrop,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_surface_raw(
        &self,
        cfg: &IssBoxConfig,
        tree: &Tree,
        inflow: Option<&InflowPseudos>,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        surface_layout: Layout<'_>,
        bounds: Rectangle,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        fallback_opacity: f32,
        own_fallback: f32,
        flushed_backdrop: bool,
    ) {
        let explicit_text_color = cfg.text_color;
        let resolved_text_color = explicit_text_color.unwrap_or(style.text_color);
        let child_style = renderer::Style {
            text_color: match explicit_text_color {
                Some(c) => scale_color_alpha(c, fallback_opacity),
                None => scale_color_alpha(style.text_color, own_fallback),
            },
        };
        let has_active_backdrop = !cfg.backdrop_filter_chain.is_empty();
        // Snap backdrop-filter surfaces to Blink integer pixel bounds (`ToPixelSnappedRect`)
        // only when an enclosing backdrop group is active so inactive `backdrop-blur-*` on
        // overlays or `wgpu` never perturbs subpixel bounds.
        let bounds = if has_active_backdrop
            && (crate::effects::has_active_backdrop() || crate::effects::is_in_overlay_draw())
        {
            let sx = bounds.x.round();
            let sy = bounds.y.round();
            let sw = ((bounds.x + bounds.width).round() - sx).max(0.0);
            let sh = ((bounds.y + bounds.height).round() - sy).max(0.0);
            Rectangle {
                x: sx,
                y: sy,
                width: sw,
                height: sh,
            }
        } else {
            bounds
        };
        let raw_radius = cfg.border_radius.resolve(bounds.width, bounds.height);
        let eff_radius = clamp_radii_to_clip_stack(bounds, raw_radius);

        // Only push a dedicated compositing layer when `draw_backdrop_filter` actually emitted a
        // filtered backdrop image (`returns true`); otherwise an inactive `backdrop-blur-*` on an
        // overlay or `wgpu` would push a stray layer that inverts sibling z-order!
        let drew_backdrop = if has_active_backdrop {
            crate::filters::draw_backdrop_filter(
                renderer,
                bounds,
                eff_radius,
                &cfg.backdrop_filter_chain,
                !flushed_backdrop,
            )
        } else {
            false
        };
        if drew_backdrop {
            #[cfg(feature = "wgpu")]
            let _bclip = crate::gpu::GpuBackdropClipGuard::push(*viewport);
            renderer.with_layer(*viewport, |renderer| {
                self.draw_surface_raw_body(
                    cfg,
                    tree,
                    inflow,
                    renderer,
                    theme,
                    &child_style,
                    resolved_text_color,
                    surface_layout,
                    bounds,
                    raw_radius,
                    eff_radius,
                    cursor,
                    viewport,
                    fallback_opacity,
                );
            });
            #[cfg(feature = "tiny-skia")]
            if !flushed_backdrop
                && crate::effects::has_active_backdrop()
                && crate::effects::downcast_skia_mut(renderer).is_some()
            {
                crate::effects::flush_active_backdrop(renderer);
            }
        } else {
            self.draw_surface_raw_body(
                cfg,
                tree,
                inflow,
                renderer,
                theme,
                &child_style,
                resolved_text_color,
                surface_layout,
                bounds,
                raw_radius,
                eff_radius,
                cursor,
                viewport,
                fallback_opacity,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_surface_raw_body(
        &self,
        cfg: &IssBoxConfig,
        tree: &Tree,
        inflow: Option<&InflowPseudos>,
        renderer: &mut Renderer,
        theme: &Theme,
        child_style: &renderer::Style,
        resolved_text_color: Color,
        surface_layout: Layout<'_>,
        bounds: Rectangle,
        raw_radius: ResolvedCorners,
        eff_radius: ResolvedCorners,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        fallback_opacity: f32,
    ) {
        let Some(child_tree) = tree.children.first() else {
            return;
        };
        let mut s_children = surface_layout.children();
        let Some(content_layout) = s_children.next() else {
            return;
        };
        if cfg.is_contents {
            self.content.as_widget().draw(
                child_tree,
                renderer,
                theme,
                child_style,
                content_layout,
                cursor,
                viewport,
            );
            return;
        }
        let before_inflow_layout = s_children.next();
        let after_inflow_layout = s_children.next();

        let _fca_guard =
            crate::selector_ctx::ForcedColorAdjustGuard::enter(cfg.forced_color_adjust);
        let forced_pal =
            crate::selector_ctx::effective_forced_colors_palette(cfg.forced_color_adjust);

        let mut child_style = *child_style;
        let resolved_text_color = if let Some(pal) = forced_pal {
            child_style.text_color = pal.canvas_text;
            pal.canvas_text
        } else {
            resolved_text_color
        };
        let eff_border_widths = cfg.border_widths;
        let [bt, br, bb, bl] = eff_border_widths;
        let inner_bounds = Rectangle {
            x: bounds.x + bl,
            y: bounds.y + bt,
            width: (bounds.width - bl - br).max(0.0),
            height: (bounds.height - bt - bb).max(0.0),
        };
        let inner_radius = eff_radius.inset_edges(bt, br, bb, bl);

        // Custom / colored / multi-layer outer box shadows via `effects.rs`.
        // Per W3C Forced Colors Mode Level 1, `box-shadow` is forced to `none` unless opted out.
        let eff_shadow_preset = if forced_pal.is_some() {
            None
        } else {
            cfg.shadow_preset
        };
        let custom_outer = forced_pal.is_none()
            && crate::effects::needs_custom_outer_shadow(
                eff_shadow_preset,
                cfg.cold_effects.as_ref(),
            );
        if custom_outer {
            if let Some(preset) = eff_shadow_preset {
                let layers = crate::effects::resolve_outer_shadow_layers(
                    preset,
                    cfg.cold_effects.as_ref(),
                    resolved_text_color,
                    fallback_opacity,
                );
                crate::effects::draw_outer_shadows(renderer, bounds, eff_radius, &layers);
            }
        }
        let quad_shadow = if forced_pal.is_some() || custom_outer {
            Shadow::default()
        } else {
            Shadow {
                color: scale_color_alpha(cfg.shadow.color, fallback_opacity),
                ..cfg.shadow
            }
        };
        let has_shadow = quad_shadow.color.a > 0.0;
        let raw_bg_color = cfg
            .background
            .or_else(|| cfg.bg_is_current.then_some(resolved_text_color))
            .map(|c| scale_color_alpha(c, fallback_opacity));
        let bg_color = match (forced_pal, raw_bg_color) {
            (Some(pal), Some(c)) if c.a > 0.001 => {
                Some(scale_color_alpha(pal.canvas, fallback_opacity))
            }
            (Some(pal), None)
                if cfg
                    .cold_bg
                    .as_ref()
                    .is_some_and(iss_core::ColdBackground::has_gradient) =>
            {
                Some(scale_color_alpha(pal.canvas, fallback_opacity))
            }
            (_, c) => c,
        };
        let mut border_colors = if eff_border_widths.iter().any(|&w| w > 0.0) {
            cfg.border_colors.map(|opt| {
                scale_color_alpha(opt.unwrap_or(resolved_text_color), fallback_opacity)
            })
        } else {
            [Color::TRANSPARENT; 4]
        };
        if let Some(pal) = forced_pal {
            let sys_border = scale_color_alpha(pal.canvas_text, fallback_opacity);
            for (c, &w) in border_colors.iter_mut().zip(eff_border_widths.iter()) {
                if w > 0.0 && c.a > 0.001 {
                    *c = sys_border;
                }
            }
        }
        let bg_blend = if forced_pal.is_some() {
            None
        } else {
            cfg.cold_effects
                .as_ref()
                .and_then(ColdEffects::bg_blend_mode)
        };

        let eff_ring_width = cfg.ring_width;
        let eff_ring_color = if let Some(pal) = forced_pal {
            pal.highlight
        } else if cfg.ring_width > 0.0 {
            cfg.ring_color.unwrap_or(resolved_text_color)
        } else {
            resolved_text_color
        };

        let inset_layers = if forced_pal.is_some() {
            Vec::new()
        } else {
            cfg.cold_effects
                .as_ref()
                .map(|ef| {
                    crate::effects::resolve_inset_shadow_layers(
                        ef,
                        resolved_text_color,
                        fallback_opacity,
                    )
                })
                .unwrap_or_default()
        };
        let effective_inset_ring_color = if let Some(pal) = forced_pal {
            pal.highlight
        } else {
            cfg.inset_ring_color.unwrap_or(resolved_text_color)
        };
        let has_inset_ring_or_shadow = !inset_layers.is_empty()
            || (cfg.inset_ring_width > 0.0 && effective_inset_ring_color.a > 0.0)
            || (cfg.ring_inset && eff_ring_width > 0.0 && eff_ring_color.a > 0.0);

        let draw_inset_effects = |renderer: &mut Renderer| {
            if !inset_layers.is_empty() {
                crate::effects::draw_inset_shadows(
                    renderer,
                    inner_bounds,
                    inner_radius,
                    &inset_layers,
                );
            }
            if cfg.inset_ring_width > 0.0 && effective_inset_ring_color.a > 0.0 {
                let col = scale_color_alpha(effective_inset_ring_color, fallback_opacity);
                crate::effects::draw_inset_ring(
                    renderer,
                    inner_bounds,
                    inner_radius,
                    cfg.inset_ring_width,
                    col,
                );
            }
            if cfg.ring_inset && eff_ring_width > 0.0 {
                let col = scale_color_alpha(eff_ring_color, fallback_opacity);
                crate::effects::draw_inset_ring(
                    renderer,
                    inner_bounds,
                    inner_radius,
                    eff_ring_width,
                    col,
                );
            }
        };

        let draw_content = |renderer: &mut Renderer, vp: &Rectangle| {
            let _surf_r = if !inner_radius.is_zero() {
                Some(crate::decorators::RoundedSurfaceGuard::push(
                    RoundedClipRect {
                        bounds: inner_bounds,
                        radius: inner_radius,
                    },
                ))
            } else {
                None
            };
            let _child_r = if has_active_rounded_clip() {
                Some(ChildClampRadiusGuard::set_for_bounds(content_layout.bounds()))
            } else {
                None
            };
            if let Some(inf) = inflow {
                if let (Some(ref ps), Some(bl), Some(bt)) =
                    (&inf.before, before_inflow_layout, tree.children.get(1))
                {
                    let b = build_pseudo_box::<Message, Theme, Renderer>(ps, inf.rtl);
                    <IssBox<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::draw(
                        &b, bt, renderer, theme, &child_style, bl, cursor, vp,
                    );
                }
            }
            self.content.as_widget().draw(
                child_tree,
                renderer,
                theme,
                &child_style,
                content_layout,
                cursor,
                vp,
            );
            if let Some(inf) = inflow {
                if let (Some(ref ps), Some(al), Some(at)) =
                    (&inf.after, after_inflow_layout, tree.children.get(2))
                {
                    let a = build_pseudo_box::<Message, Theme, Renderer>(ps, inf.rtl);
                    <IssBox<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::draw(
                        &a, at, renderer, theme, &child_style, al, cursor, vp,
                    );
                }
            }
        };

        let has_custom_bg = forced_pal.is_none()
            && (cfg.cold_bg.is_some() || cfg.bg_arbitrary_image().is_some());
        let uniform_solid_border =
            Self::has_uniform_solid_border_eff(cfg, eff_border_widths, border_colors);

        // Strict CSS box paint order:
        //   1. outer shadow (already emitted above)
        //   2. outer ring (`ring-*` when not `ring-inset`, matching CSS `box-shadow` paint order)
        //   3. background (+ inset shadows / inset rings)
        //   4. clip -> 5. children
        //   6. border
        //   7. outline
        if !cfg.ring_inset && eff_ring_width > 0.0 && eff_ring_color.a > 0.0 {
            let expanded = bounds.expand(eff_ring_width);
            let max_r = (bounds.width.min(bounds.height) * 0.5).max(0.0);
            let outer_r = ResolvedCorners::from_px(raw_radius.to_array().map(|r| {
                let eff = r.min(max_r);
                if eff > 0.0 {
                    eff + eff_ring_width
                } else {
                    0.0
                }
            }));
            let ring_col = scale_color_alpha(eff_ring_color, fallback_opacity);
            // When the element has an opaque solid fill (or uniform opaque border), extending the
            // ring slightly underneath the opaque border-box eliminates inner-edge AA conflation
            // seams on `rounded-full border ring-2` circles and inputs while preserving strict
            // border-box punch-out for transparent/translucent elements.
            let opaque_solid_fill = !has_custom_bg && bg_color.is_some_and(|c| c.a >= 0.999);
            if opaque_solid_fill {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: expanded,
                        border: Border {
                            color: Color::TRANSPARENT,
                            width: 0.0,
                            radius: corners_to_radius(outer_r),
                        },
                        shadow: Shadow::default(),
                        snap: false,
                    },
                    Background::Color(ring_col),
                );
            } else {
                let stroke_w = match uniform_solid_border.filter(|&(bw, bc)| bw >= 0.75 && bc.a >= 0.999) {
                    Some((bw, _)) => eff_ring_width + (bw * 0.5).min(0.75),
                    None => eff_ring_width,
                };
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: expanded,
                        border: Border {
                            color: ring_col,
                            width: stroke_w,
                            radius: corners_to_radius(outer_r),
                        },
                        shadow: Shadow::default(),
                        snap: false,
                    },
                    Background::Color(Color::TRANSPARENT),
                );
            }
        }

        // 3. Background
        if has_custom_bg {
            let own_scroll = crate::snap_scroll::find_child_scroll_context(tree);
            crate::backgrounds::draw_background(
                renderer,
                bounds,
                *viewport,
                own_scroll,
                eff_border_widths,
                cfg.user_pad,
                eff_radius,
                bg_color,
                resolved_text_color,
                quad_shadow,
                cfg.cold_bg.as_ref(),
                cfg.bg_arbitrary_image(),
                bg_blend,
                fallback_opacity,
            );
        } else if bg_color.is_some() || has_shadow {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: corners_to_radius(eff_radius),
                    },
                    shadow: quad_shadow,
                    snap: true,
                },
                bg_color
                    .map(Background::Color)
                    .unwrap_or(Background::Color(Color::TRANSPARENT)),
            );
        }

        draw_inset_effects(renderer);

        // 4. Clip & 5. Children
        let skip_layer_for_backdrop =
            crate::effects::has_active_backdrop() && subtree_needs_backdrop(child_tree);
        #[cfg(feature = "wgpu")]
        let wgpu_needs_bg_layer = crate::gpu::is_wgpu_renderer(renderer)
            && (has_custom_bg || has_inset_ring_or_shadow);
        #[cfg(not(feature = "wgpu"))]
        let wgpu_needs_bg_layer = false;
        #[cfg(feature = "tiny-skia")]
        if has_custom_bg && skip_layer_for_backdrop && !wgpu_needs_bg_layer {
            crate::effects::flush_active_backdrop(renderer);
        }
        if cfg.clip_rounded {
            if let Some(clip_bounds) = inner_bounds.intersection(viewport) {
                let _guard = RoundedClipGuard::push(RoundedClipRect {
                    bounds: inner_bounds,
                    radius: inner_radius,
                });
                // Non-scrollable corner-clearance fast path: when padding and child layout bounds
                // sit strictly inside the 4 corner arc chord clearances (`r * (1 - 1/sqrt(2))` <= `0.30 * r`),
                // no child pixel can intersect a rounded corner, so skip offscreen capture completely.
                let corners_clear = !cfg.is_scrollable && {
                    let [itl, itr, ibr, ibl] = inner_radius.to_array();
                    let top_clr = itl.max(itr) * 0.30;
                    let bot_clr = ibr.max(ibl) * 0.30;
                    let left_clr = itl.max(ibl) * 0.30;
                    let right_clr = itr.max(ibr) * 0.30;
                    cfg.user_pad.top >= top_clr
                        && cfg.user_pad.bottom >= bot_clr
                        && cfg.user_pad.left >= left_clr
                        && cfg.user_pad.right >= right_clr
                        && surface_layout.children().all(|cl| {
                            let cb = cl.bounds();
                            cb.x >= inner_bounds.x + left_clr - 0.5
                                && cb.y >= inner_bounds.y + top_clr - 0.5
                                && cb.x + cb.width <= inner_bounds.x + inner_bounds.width - right_clr + 0.5
                                && cb.y + cb.height <= inner_bounds.y + inner_bounds.height - bot_clr + 0.5
                        })
                };
                if skip_layer_for_backdrop {
                    if wgpu_needs_bg_layer {
                        #[cfg(feature = "wgpu")]
                        let _bclip = crate::gpu::GpuBackdropClipGuard::push(clip_bounds);
                        renderer.with_layer(clip_bounds, |renderer| {
                            draw_content(renderer, &clip_bounds);
                        });
                    } else {
                        draw_content(renderer, &clip_bounds);
                    }
                } else if corners_clear {
                    #[cfg(feature = "wgpu")]
                    let _bclip = crate::gpu::GpuBackdropClipGuard::push(clip_bounds);
                    renderer.with_layer(clip_bounds, |renderer| {
                        draw_content(renderer, &clip_bounds);
                    });
                } else {
                    #[cfg(feature = "wgpu")]
                    let _cache_guard = crate::gpu::is_wgpu_renderer(renderer).then(|| {
                        crate::gpu::CaptureCacheKeyGuard::enter(
                            compute_subtree_cache_key::<Renderer>(
                                cfg,
                                tree,
                                inflow,
                                surface_layout,
                                bounds,
                                cursor,
                                viewport,
                                &child_style,
                                true,
                                true,
                                true,
                                6,
                            ),
                        )
                    });
                    if !crate::effects::draw_subtree_rounded_clip(
                        renderer,
                        inner_bounds,
                        inner_radius,
                        clip_bounds,
                        |r, vp| draw_content(r, vp),
                    ) {
                        #[cfg(feature = "wgpu")]
                        let _bclip = crate::gpu::GpuBackdropClipGuard::push(clip_bounds);
                        renderer.with_layer(clip_bounds, |renderer| {
                            draw_content(renderer, &clip_bounds);
                        });
                    }
                }
            }
        } else if cfg.clip_x || cfg.clip_y {
            if let Some(clip_bounds) = Self::axis_clip_bounds(cfg, inner_bounds, viewport) {
                if skip_layer_for_backdrop && !wgpu_needs_bg_layer {
                    draw_content(renderer, &clip_bounds);
                } else {
                    #[cfg(feature = "wgpu")]
                    let _bclip = crate::gpu::GpuBackdropClipGuard::push(clip_bounds);
                    renderer.with_layer(clip_bounds, |renderer| {
                        draw_content(renderer, &clip_bounds);
                    });
                }
            }
        } else if (has_custom_bg || has_inset_ring_or_shadow)
            && (!skip_layer_for_backdrop || wgpu_needs_bg_layer)
        {
            #[cfg(feature = "wgpu")]
            let _bclip = crate::gpu::GpuBackdropClipGuard::push(*viewport);
            renderer.with_layer(*viewport, |renderer| {
                draw_content(renderer, viewport);
            });
        } else {
            draw_content(renderer, viewport);
        }

        // 6. Border & 7. CSS outline (`outline-*` + `outline-offset-*`)
        // When `has_custom_bg` or `has_inset_ring_or_shadow` emitted an `Image` or `Custom`
        // primitive (e.g. `GRADIENT_WGSL`) in the outer layer, Iced sorts all `quads` BEFORE
        // `images`/`primitives` inside a single layer, which would bury borders underneath the
        // gradient. Push a dedicated layer above the background whenever a border or outline is
        // painted over a custom background or inset effect.
        let has_any_border = uniform_solid_border.is_some_and(|(bw, bcol)| bw > 0.0 && bcol.a > 0.0)
            || (uniform_solid_border.is_none() && eff_border_widths.iter().any(|&w| w > 0.0));
        let has_outline = cfg.outline.is_some();
        let needs_border_layer = (has_custom_bg || has_inset_ring_or_shadow)
            && (!skip_layer_for_backdrop || wgpu_needs_bg_layer)
            && (has_any_border || has_outline);

        let draw_border_and_outline = |renderer: &mut Renderer| {
            if let Some((bw, bcol)) = uniform_solid_border {
                if bw > 0.0 && bcol.a > 0.0 {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds,
                            border: Border {
                                color: bcol,
                                width: bw,
                                radius: corners_to_radius(eff_radius),
                            },
                            shadow: Shadow::default(),
                            snap: true,
                        },
                        Background::Color(Color::TRANSPARENT),
                    );
                }
            } else if has_any_border {
                crate::borders::draw_borders(
                    renderer,
                    bounds,
                    eff_border_widths,
                    border_colors,
                    eff_radius,
                    cfg.border_style,
                    viewport,
                );
            }

            if let Some((ow, ostyle, bc, ooffset)) = cfg.outline {
                let ocol = bc.unwrap_or(resolved_text_color);
                let eff_ocol = forced_pal.map_or(ocol, |pal| pal.highlight);
                crate::borders::draw_outline(
                    renderer,
                    bounds,
                    raw_radius,
                    ow,
                    ostyle,
                    scale_color_alpha(eff_ocol, fallback_opacity),
                    ooffset,
                    viewport,
                );
            }
        };

        if needs_border_layer {
            #[cfg(feature = "wgpu")]
            let _bclip = crate::gpu::GpuBackdropClipGuard::push(*viewport);
            renderer.with_layer(*viewport, |renderer| {
                draw_border_and_outline(renderer);
            });
        } else {
            draw_border_and_outline(renderer);
        }

        // 8. Interactive `resize` corner grip ticks (`resize`, `resize-x`, `resize-y`).
        if let Some(mode) = cfg.resize.filter(|&r| r != iss_core::Resize::None) {
            let tick_col = scale_color_alpha(
                Color::from_rgba(0.62, 0.62, 0.66, 0.55),
                fallback_opacity,
            );
            if tick_col.a > 0.001 && bounds.width >= 14.0 && bounds.height >= 14.0 {
                let draw_tick = |r: &mut Renderer, x: f32, y: f32, w: f32, h: f32| {
                    r.fill_quad(
                        renderer::Quad {
                            bounds: Rectangle { x, y, width: w, height: h },
                            border: Border::default(),
                            shadow: Shadow::default(),
                            snap: true,
                        },
                        Background::Color(tick_col),
                    );
                };
                let rx = bounds.x + bounds.width;
                let by = bounds.y + bounds.height;
                match mode {
                    iss_core::Resize::Both => {
                        for step in [3.0_f32, 6.0, 9.0] {
                            let mut k = 0.0;
                            while k < step {
                                draw_tick(renderer, rx - 3.0 - k, by - 3.0 - (step - k), 1.5, 1.5);
                                k += 2.0;
                            }
                        }
                    }
                    iss_core::Resize::Horizontal => {
                        draw_tick(renderer, rx - 4.0, bounds.y + bounds.height * 0.5 - 6.0, 1.5, 12.0);
                        draw_tick(renderer, rx - 7.0, bounds.y + bounds.height * 0.5 - 4.0, 1.5, 8.0);
                    }
                    iss_core::Resize::Vertical => {
                        draw_tick(renderer, bounds.x + bounds.width * 0.5 - 6.0, by - 4.0, 12.0, 1.5);
                        draw_tick(renderer, bounds.x + bounds.width * 0.5 - 4.0, by - 7.0, 8.0, 1.5);
                    }
                    iss_core::Resize::None => {}
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_abs_pseudos_behind(
        abs: &AbsPseudos,
        tree: &Tree,
        abs_before_layout: Option<Layout<'_>>,
        abs_after_layout: Option<Layout<'_>>,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        if let (Some(ref ps), Some(al), Some(at)) =
            (&abs.before, abs_before_layout, tree.children.get(1))
        {
            if pseudo_z_index(ps) < 0 {
                let pbox = build_pseudo_box::<Message, Theme, Renderer>(ps, abs.rtl);
                <IssBox<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::draw(
                    &pbox, at, renderer, theme, style, al, cursor, viewport,
                );
            }
        }
        if let (Some(ref ps), Some(al), Some(at)) =
            (&abs.after, abs_after_layout, tree.children.get(2))
        {
            if pseudo_z_index(ps) < 0 {
                let pbox = build_pseudo_box::<Message, Theme, Renderer>(ps, abs.rtl);
                <IssBox<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::draw(
                    &pbox, at, renderer, theme, style, al, cursor, viewport,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_abs_pseudos_above(
        cfg: &IssBoxConfig,
        abs: &AbsPseudos,
        tree: &Tree,
        surface_bounds: Rectangle,
        abs_before_layout: Option<Layout<'_>>,
        abs_after_layout: Option<Layout<'_>>,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let is_clipped = cfg.is_clipped || cfg.is_scrollable;
        let [bt, br, bb, bl] = cfg.border_widths;
        let inner_bounds = Rectangle {
            x: surface_bounds.x + bl,
            y: surface_bounds.y + bt,
            width: (surface_bounds.width - bl - br).max(0.0),
            height: (surface_bounds.height - bt - bb).max(0.0),
        };
        let clip_rect = if is_clipped {
            inner_bounds.intersection(viewport)
        } else {
            Some(*viewport)
        };
        let Some(clip) = clip_rect else {
            return;
        };

        let draw_abs = |renderer: &mut Renderer, ps: &iss_core::IssStyle, al: Layout<'_>, at: &Tree| {
            let pbox = build_pseudo_box::<Message, Theme, Renderer>(ps, abs.rtl);
            <IssBox<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::draw(
                &pbox, at, renderer, theme, style, al, cursor, viewport,
            );
        };

        if is_clipped {
            let outer_r = cfg
                .border_radius
                .resolve(surface_bounds.width, surface_bounds.height);
            let inner_r = outer_r.inset_edges(bt, br, bb, bl);
            let has_inner_r = !inner_r.is_zero();
            let _rclip = has_inner_r.then(|| {
                RoundedClipGuard::push(RoundedClipRect {
                    bounds: inner_bounds,
                    radius: inner_r,
                })
            });
            #[cfg(feature = "wgpu")]
            let _bclip = crate::gpu::GpuBackdropClipGuard::push(clip);
            renderer.with_layer(clip, |renderer| {
                if let (Some(ref ps), Some(al), Some(at)) =
                    (&abs.before, abs_before_layout, tree.children.get(1))
                {
                    let p_bounds = al
                        .children()
                        .next()
                        .map_or_else(|| al.bounds(), |l| l.bounds());
                    if pseudo_z_index(ps) >= 0
                        && (!has_inner_r
                            || !try_draw_rounded_clipped_solid_pseudo(
                                renderer,
                                ps,
                                p_bounds,
                                inner_bounds,
                                inner_r,
                            ))
                    {
                        draw_abs(renderer, ps, al, at);
                    }
                }
                if let (Some(ref ps), Some(al), Some(at)) =
                    (&abs.after, abs_after_layout, tree.children.get(2))
                {
                    let p_bounds = al
                        .children()
                        .next()
                        .map_or_else(|| al.bounds(), |l| l.bounds());
                    if pseudo_z_index(ps) >= 0
                        && (!has_inner_r
                            || !try_draw_rounded_clipped_solid_pseudo(
                                renderer,
                                ps,
                                p_bounds,
                                inner_bounds,
                                inner_r,
                            ))
                    {
                        draw_abs(renderer, ps, al, at);
                    }
                }
            });
        } else {
            if let (Some(ref ps), Some(al), Some(at)) =
                (&abs.before, abs_before_layout, tree.children.get(1))
            {
                if pseudo_z_index(ps) >= 0 {
                    draw_abs(renderer, ps, al, at);
                }
            }
            if let (Some(ref ps), Some(al), Some(at)) =
                (&abs.after, abs_after_layout, tree.children.get(2))
            {
                if pseudo_z_index(ps) >= 0 {
                    draw_abs(renderer, ps, al, at);
                }
            }
        }
    }
}
