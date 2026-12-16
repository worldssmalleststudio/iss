//! Layered surface, shadow, border, outline, blend, mask, filter, transform, and pseudo-element
//! drawing for unified [`IssBox`].

use iced::advanced::image as adv_image;
use iced::advanced::layout::Layout;
use iced::advanced::renderer;
use iced::advanced::text as adv_text;
use iced::advanced::widget::tree::Tree;
use iced::advanced::Widget;
use iced::font::Font;
use iced::widget::image as widget_image;
use iced::{mouse, Color, Point, Rectangle, Shadow};

use iss_core::values::{CompositorHint, FilterChain, ResolvedClipGeometry};
use iss_core::{BorderStyle, MixBlendMode, ResolvedCorners};

use crate::decorators::{
    clamp_radii_to_clip_stack, has_active_rounded_clip, ChildClampRadiusGuard,
    RoundedClipGuard, RoundedClipRect,
};
use crate::frame_context::FrameContext;
use crate::paint_plan::{
    BackgroundPaintOp, BorderPaintOp, BoxShadowPaintOp, ChildSlot, LayerClipSpec, LayerRole,
    PaintPlanBuilder,
};
use crate::pseudo::{build_inflow_pseudo_box, build_pseudo_box, pseudo_z_index};

use super::{
    downcast_box_tree_state, scale_color_alpha, subtree_needs_backdrop, subtree_needs_mix_blend,
    AbsPseudos, InflowPseudos, IssBox, IssBoxConfig,
};

#[derive(Clone, Copy)]
pub(super) struct AbsPseudoDraw<'a> {
    pub(super) abs: &'a AbsPseudos,
    pub(super) before_layout: Option<Layout<'a>>,
    pub(super) after_layout: Option<Layout<'a>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BackdropDrawMode {
    Normal,
    #[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
    Flushed,
    DrawnExternally,
}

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
                || (meta.isolated && node.children.iter().any(subtree_has_backdrop_or_hazard))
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
                    if let Some(cr) = clip_radii
                        && !rect_avoids_rounded_corners(b, clip_bounds, cr) {
                            return false;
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
                        if let Some(cr) = clip_radii
                            && !rect_avoids_rounded_corners(b, clip_bounds, cr) {
                                return false;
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
            if let Some(l) = layout
                && l.children().len() == node.children.len() {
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
                if let Some(cr) = clip_radii
                    && !rect_avoids_rounded_corners(b, clip_bounds, cr) {
                        return false;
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
    h = cache_mix(
        h,
        crate::frame_context::current_inherited_color_scheme()
            .map_or(0u64, |cs| (cs as u64) + 1),
    );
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
            if let Some(surface_layout) = layout.children().next()
                && let (Some(ct), Some(cl)) =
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
        && !walk_desc::<Renderer>(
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
        if cfg.border_styles.uniform_style() != Some(BorderStyle::Solid) {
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
        abs_draw: Option<AbsPseudoDraw<'_>>,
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
            || cfg.border_styles.sides().iter().any(|s| {
                !matches!(s, BorderStyle::Solid | BorderStyle::None | BorderStyle::Hidden)
            });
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
                // Key `will-change` GPU texture pins by stable widget node identity + 64px-bucketed
                // size instead of screen `(x, y)` so scrolling/translating elements reuse their
                // pinned pool slot without thrashing the 64 MiB VRAM cap.
                let node_id = tree.state.downcast_ref::<super::IssBoxTreeState>().node_id;
                let bw_bucket = (bounds.width.round().max(1.0) as u32).div_ceil(64) * 64;
                let bh_bucket = (bounds.height.round().max(1.0) as u32).div_ceil(64) * 64;
                let mut h: u64 = 0xcbf2_9ce4_8422_2325;
                crate::effects::fnv1a_u64(&mut h, &[wc as u8]);
                crate::effects::fnv1a_u64(&mut h, &node_id.to_le_bytes());
                crate::effects::fnv1a_u64(&mut h, &bw_bucket.to_le_bytes());
                crate::effects::fnv1a_u64(&mut h, &bh_bucket.to_le_bytes());
                Some(crate::interactivity::WillChangePinGuard::enter(Some(h)))
            }
        });

        let eff_opt = cfg.effects();
        let zoom_opt = cfg.active_zoom();
        let has_transform = eff_opt.is_some_and(|e| !e.transforms.is_empty());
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

        // Fold opacity into the transform-warp pass (both `wgpu` shader and `tiny-skia` native
        // `PixmapPaint.opacity`) when no zoom/mix-blend/mask/filter is active so combined
        // transform+opacity animations (e.g. `animate-ping` or scaled translucent cards) capture
        // ONCE instead of nesting a second offscreen buffer!
        let fold_opacity_in_transform = has_transform
            && eff_opacity_top < 0.999
            && zoom_opt.is_none()
            && {
                let mut ok = false;
                #[cfg(feature = "wgpu")]
                if crate::gpu::is_wgpu_renderer(renderer) {
                    ok = true;
                }
                #[cfg(feature = "tiny-skia")]
                if crate::effects::downcast_skia_mut(renderer).is_some() {
                    ok = true;
                }
                ok
            }
            && eff_opt
                .map(|e| e.mix_blend_mode)
                .is_none_or(|m| m == MixBlendMode::Normal)
            && !cfg.has_active_mask()
            && !cfg.has_active_clip_path()
            && cfg.filter_chain.is_empty()
            && eff_opt.is_some_and(|e| {
                crate::transforms::pure_2d_translation(e, eff_bounds).is_none()
            })
            && {
                // On `wgpu`, keep `backdrop_filter_chain.is_empty()` guard because `backdrop_filter`
                // with `opacity < 1` draws externally before the opacity layer. On `tiny-skia`,
                // folding `opacity` into the transform blit ALSO matches translucent glass cards
                // cleanly when there are no nested `mix-blend` children.
                #[cfg(feature = "wgpu")]
                let is_wgpu = crate::gpu::is_wgpu_renderer(renderer);
                #[cfg(not(feature = "wgpu"))]
                let is_wgpu = false;
                !is_wgpu || cfg.backdrop_filter_chain.is_empty()
            };

        let draw_with_zoom_and_effects = |r: &mut Renderer, vp: &Rectangle, opacity_folded: bool| {
            let _persp_guard = eff_opt
                .and_then(|e| crate::transforms::perspective_ctx_for_container(e, eff_bounds))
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
                    self.draw_surface_layered(
                        cfg,
                        tree,
                        inflow,
                        abs_draw,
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

            self.draw_surface_layered(
                cfg,
                tree,
                inflow,
                abs_draw,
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

        let draw_transformed_surface = |r: &mut Renderer, vp: &Rectangle| {
            let in_scene_3d = crate::transforms::has_active_scene_3d();
            let has_flattening_effect = eff_opacity_top < 0.999
                || cfg.is_clipped
                || cfg.has_active_mask()
                || cfg.has_active_clip_path()
                || !cfg.filter_chain.is_empty()
                || !cfg.backdrop_filter_chain.is_empty()
                || eff_opt.is_some_and(|e| e.mix_blend_mode != MixBlendMode::Normal)
                || zoom_opt.is_some();
            let is_preserve_3d = eff_opt
                .is_some_and(|e| e.transform_style == iss_core::TransformStyle::Preserve3d)
                && !has_flattening_effect;
            let has_3d_child = is_preserve_3d
                && tree
                    .children
                    .first()
                    .is_some_and(super::subtree_has_box_descendant);
            let has_own_chrome = cfg.background.is_some()
                || cfg.bg_is_current
                || !cfg.computed.surface.background_layers.is_empty()
                || cfg.border_widths.iter().any(|&w| w > 0.0)
                || cfg.shadow.color.a > 0.0
                || !cfg.computed.surface.box_shadows.is_empty()
                || cfg.ring_width > 0.0
                || cfg.inset_ring_width > 0.0
                || cfg.outline.is_some()
                || inflow.is_some();

            // 1. Root of a CSS `transform-style: preserve-3d` 3D rendering context:
            // accumulate child 4x4 matrices and depth-sort leaf planes without flattening to 2D.
            if !in_scene_3d && is_preserve_3d && has_3d_child {
                let eff = eff_opt.expect("checked");
                let (root_guard, persp_mat, local_mat) =
                    crate::transforms::Scene3DRootGuard::enter(eff, eff_bounds, *vp);
                if has_own_chrome {
                    let full_mat = persp_mat.mul(local_mat);
                    let capture_pad = cfg.transform_capture_pad();
                    #[cfg(feature = "wgpu")]
                    let _cache_guard = crate::gpu::is_wgpu_renderer(r).then(|| {
                        crate::gpu::CaptureCacheKeyGuard::enter(compute_subtree_cache_key::<
                            Renderer,
                        >(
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
                            11,
                        ))
                    });
                    let _ = crate::transforms::capture_and_push_plane_3d(
                        r,
                        eff_bounds,
                        full_mat,
                        local_mat,
                        eff.backface_visibility,
                        vp,
                        1.0,
                        capture_pad,
                        |tr, tvp| {
                            self.draw_surface_raw(
                                cfg,
                                tree,
                                inflow,
                                None,
                                tr,
                                theme,
                                style,
                                surface_layout,
                                bounds,
                                eff_cursor,
                                tvp,
                                1.0,
                                1.0,
                                BackdropDrawMode::Normal,
                                true,
                            );
                        },
                    );
                }
                if let (Some(child_tree), Some(content_layout)) =
                    (tree.children.first(), surface_layout.children().next())
                {
                    let child_style = renderer::Style {
                        text_color: cfg.text_color.unwrap_or(style.text_color),
                    };
                    self.content.as_widget().draw(
                        child_tree,
                        r,
                        theme,
                        &child_style,
                        content_layout,
                        eff_cursor,
                        vp,
                    );
                }
                if let Some(frame) = root_guard.finish() {
                    crate::transforms::blit_scene_3d_planes(r, frame);
                }
                return;
            }

            // 2. Participant inside an active `preserve-3d` 3D rendering context:
            // compose this element's local 4x4 matrix onto the parent's accumulated 3D matrix.
            if in_scene_3d
                && let Some((persp_mat, parent_model, scene_vp)) =
                    crate::transforms::active_scene_3d_matrices()
                {
                    let local_mat = if has_transform {
                        crate::transforms::compose_local_matrix(
                            eff_opt.expect("checked"),
                            eff_bounds,
                        )
                    } else {
                        crate::transforms::Mat4::IDENTITY
                    };
                    let accum_model = parent_model.mul(local_mat);
                    let full_mat = persp_mat.mul(accum_model);
                    let backface = eff_opt.map_or(
                        iss_core::BackfaceVisibility::Visible,
                        |e| e.backface_visibility,
                    );

                    if is_preserve_3d && has_3d_child {
                        let eff = eff_opt.expect("checked");
                        let child_model = if let Some(own_p) =
                            crate::transforms::perspective_ctx_for_container(eff, eff_bounds)
                        {
                            accum_model.mul(crate::transforms::perspective_matrix(own_p))
                        } else {
                            accum_model
                        };
                        if has_own_chrome {
                            let capture_pad = cfg.transform_capture_pad();
                            #[cfg(feature = "wgpu")]
                            let _cache_guard = crate::gpu::is_wgpu_renderer(r).then(|| {
                                crate::gpu::CaptureCacheKeyGuard::enter(compute_subtree_cache_key::<
                                    Renderer,
                                >(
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
                                    12,
                                ))
                            });
                            let _ = crate::transforms::capture_and_push_plane_3d(
                                r,
                                eff_bounds,
                                full_mat,
                                accum_model,
                                backface,
                                &scene_vp,
                                1.0,
                                capture_pad,
                                |tr, tvp| {
                                    self.draw_surface_raw(
                                        cfg,
                                        tree,
                                        inflow,
                                        None,
                                        tr,
                                        theme,
                                        style,
                                        surface_layout,
                                        bounds,
                                        eff_cursor,
                                        tvp,
                                        1.0,
                                        1.0,
                                        BackdropDrawMode::Normal,
                                        true,
                                    );
                                },
                            );
                        }
                        let _m_guard = crate::transforms::Scene3DModelGuard::push(child_model);
                        if let (Some(child_tree), Some(content_layout)) =
                            (tree.children.first(), surface_layout.children().next())
                        {
                            let child_style = renderer::Style {
                                text_color: cfg.text_color.unwrap_or(style.text_color),
                            };
                            self.content.as_widget().draw(
                                child_tree,
                                r,
                                theme,
                                &child_style,
                                content_layout,
                                eff_cursor,
                                vp,
                            );
                        }
                        return;
                    }

                    // Leaf 3D plane (flattened or terminal box inside `preserve-3d`):
                    // capture once at unwarped bounds and project once with `P * M_accum`.
                    #[cfg(feature = "wgpu")]
                    let _cache_guard = crate::gpu::is_wgpu_renderer(r).then(|| {
                        crate::gpu::CaptureCacheKeyGuard::enter(compute_subtree_cache_key::<
                            Renderer,
                        >(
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
                            13,
                        ))
                    });
                    let transform_op = if fold_opacity_in_transform {
                        eff_opacity_top
                    } else {
                        1.0
                    };
                    let capture_pad = cfg.transform_capture_pad();
                    if crate::transforms::capture_and_push_plane_3d(
                        r,
                        eff_bounds,
                        full_mat,
                        accum_model,
                        backface,
                        &scene_vp,
                        transform_op,
                        capture_pad,
                        |tr, tvp| draw_with_zoom_and_effects(tr, tvp, fold_opacity_in_transform),
                    ) {
                        return;
                    }
                }

            if has_transform {
                let eff = eff_opt.expect("checked");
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
                let flush_outer_bd = !cfg.backdrop_filter_chain.is_empty()
                    || tree.children.first().is_some_and(subtree_needs_backdrop);
                if crate::transforms::draw_subtree_with_transform(
                    r,
                    eff_bounds,
                    eff,
                    vp,
                    transform_op,
                    capture_pad,
                    flush_outer_bd,
                    |tr, tvp| draw_with_zoom_and_effects(tr, tvp, fold_opacity_in_transform),
                ) {
                    return;
                }
            }

            draw_with_zoom_and_effects(r, vp, false);
        };

        // Per W3C Compositing & Blending Level 1, `mix-blend-mode` is ALWAYS the outermost
        // compositing step: the element's local transform/zoom/opacity/mask/filter produce the
        // screen-space source surface FIRST, and `mix-blend-mode` composites it onto the active
        // backdrop group AFTER. This also guarantees `draw_with_mix_blend` never runs inside an
        // offscreen transform capture.
        let mix_blend = eff_opt
            .map(|e| e.mix_blend_mode)
            .filter(|&m| m != MixBlendMode::Normal);
        if let Some(mode) = mix_blend {
            let blend_bounds = if has_transform {
                crate::transforms::transformed_screen_aabb(eff_opt.expect("checked"), eff_bounds)
            } else {
                eff_bounds
            };
            if crate::effects::draw_with_mix_blend(
                renderer,
                blend_bounds,
                mode,
                viewport,
                draw_transformed_surface,
            ) {
                return;
            }
        }

        draw_transformed_surface(renderer, viewport);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_surface_layered(
        &self,
        cfg: &IssBoxConfig,
        tree: &Tree,
        inflow: Option<&InflowPseudos>,
        abs_draw: Option<AbsPseudoDraw<'_>>,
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

        // Per Blink/Skia compositing for `backdrop-filter` + `opacity < 1`: draw the filtered
        // backdrop directly onto the enclosing backdrop surface at `eff_opacity` FIRST, then
        // composite the element's own content inside the `eff_opacity` offscreen layer above it.
        // For other offscreen subtree layers (element `filter`/`mask`/`clip-path`), flush the
        // active backdrop before swapping to the offscreen subtree renderer.
        #[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
        let backdrop_mode = {
            let has_backdrop_filter = !cfg.backdrop_filter_chain.is_empty();
            if has_backdrop_filter
                && eff_opacity < 0.999
                && !has_element_filter
                && !has_mask
                && !has_clip_path
                && (crate::effects::has_active_backdrop() || crate::effects::is_in_overlay_draw())
            {
                let sx = bounds.x.round();
                let sy = bounds.y.round();
                let sw = ((bounds.x + bounds.width).round() - sx).max(0.0);
                let sh = ((bounds.y + bounds.height).round() - sy).max(0.0);
                let bd_bounds = Rectangle {
                    x: sx,
                    y: sy,
                    width: sw,
                    height: sh,
                };
                let raw_ellip = iss_core::ResolvedEllipticalCorners::from_computed(
                    &cfg.computed.surface.border_radius,
                    bd_bounds.width,
                    bd_bounds.height,
                );
                let raw_r = raw_ellip.to_circular();
                let parent_bd_clip = crate::effects::active_backdrop_rounded_clip();
                let pre_blur_clip =
                    parent_bd_clip.or_else(crate::decorators::innermost_rounded_clip);
                let eff_bd_r = if parent_bd_clip.is_some() && raw_ellip.is_zero() {
                    ResolvedCorners::ZERO
                } else if !raw_ellip.fits_native_quad(bd_bounds.width, bd_bounds.height) {
                    raw_r
                } else {
                    clamp_radii_to_clip_stack(bd_bounds, raw_r)
                };
                FrameContext::with(|ctx| {
                    let mut bd_builder = PaintPlanBuilder::from_plan(ctx.take_paint_plan());
                    bd_builder.draw_backdrop(
                        bd_bounds,
                        eff_bd_r,
                        cfg.backdrop_filter_chain.clone(),
                        eff_opacity,
                        true,
                        pre_blur_clip,
                    );
                    let bd_plan = bd_builder.finish();
                    crate::backend::execute_plan(renderer, &bd_plan, ctx, |_slot, _r| {});
                    ctx.recycle_paint_plan(bd_plan);
                });
                BackdropDrawMode::DrawnExternally
            } else if has_backdrop_filter
                && needs_subtree_layer
                && crate::effects::has_active_backdrop()
            {
                if crate::effects::flush_active_backdrop(renderer) {
                    BackdropDrawMode::Flushed
                } else {
                    BackdropDrawMode::Normal
                }
            } else {
                BackdropDrawMode::Normal
            }
        };
        #[cfg(not(any(feature = "tiny-skia", feature = "wgpu")))]
        let backdrop_mode = BackdropDrawMode::Normal;

        if has_element_filter {
            let active_chain = &cfg.filter_chain;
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
            let child_overflow_pad = if !cfg.is_clipped && !cfg.is_scrollable {
                subtree_overflow_bleed_pad(surface_layout, bounds)
            } else {
                0.0
            };
            let extra_outer_pad =
                crate::filters::decorations_outer_bleed_pad(&cfg.computed, cfg.shadow)
                    .max(child_overflow_pad);
            let flush_outer_bd = !cfg.backdrop_filter_chain.is_empty()
                || tree.children.first().is_some_and(subtree_needs_backdrop);
            if crate::filters::draw_subtree_with_filters_with_pad(
                renderer,
                bounds,
                eff_border_widths,
                eff_border_radius,
                cfg.user_pad,
                eff_opacity,
                cfg.effects().map(|e| &e.mask),
                clip_arg,
                active_chain,
                viewport,
                extra_outer_pad,
                flush_outer_bd,
                |r, vp| {
                    self.draw_surface_maybe_backdrop(
                        cfg,
                        tree,
                        inflow,
                        abs_draw,
                        r,
                        theme,
                        style,
                        surface_layout,
                        bounds,
                        cursor,
                        vp,
                        1.0,
                        1.0,
                        backdrop_mode,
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
            let child_overflow_pad = if !cfg.is_clipped && !cfg.is_scrollable {
                subtree_overflow_bleed_pad(surface_layout, bounds)
            } else {
                0.0
            };
            let extra_outer_pad =
                crate::filters::decorations_outer_bleed_pad(&cfg.computed, cfg.shadow)
                    .max(child_overflow_pad);
            let flush_outer_bd = !cfg.backdrop_filter_chain.is_empty()
                || tree.children.first().is_some_and(subtree_needs_backdrop);
            if crate::effects::draw_subtree_with_opacity_and_mask_with_pad(
                renderer,
                bounds,
                eff_border_widths,
                eff_border_radius,
                cfg.user_pad,
                eff_opacity,
                cfg.effects().map(|e| &e.mask),
                clip_arg,
                viewport,
                extra_outer_pad,
                flush_outer_bd,
                |r, vp| {
                    self.draw_surface_maybe_backdrop(
                        cfg,
                        tree,
                        inflow,
                        abs_draw,
                        r,
                        theme,
                        style,
                        surface_layout,
                        bounds,
                        cursor,
                        vp,
                        1.0,
                        1.0,
                        backdrop_mode,
                    );
                },
            ) {
                return;
            }
        }

        // Fallback path (when offscreen compositing is unavailable or not needed):
        // multiply `FrameContext` fallback opacity via RAII guard so every nested widget dims
        // cleanly without double-dimming when offscreen compositing handled opacity above.
        let own_fallback = if needs_subtree_layer {
            eff_opacity
        } else {
            1.0
        };
        let _fb_guard = crate::effects::FallbackOpacityGuard::multiply(own_fallback);
        let fallback_opacity = crate::effects::current_inherited_fallback_opacity();
        let fallback_clip_spec = resolved_clip
            .filter(|(_, g)| !g.is_none())
            .map(|(ref_box, shape)| LayerClipSpec { ref_box, shape });
        if let Some(clip_spec) = fallback_clip_spec {
            const SLOT_FALLBACK_SURFACE: ChildSlot = ChildSlot(0);
            FrameContext::with(|ctx| {
                let mut builder = PaintPlanBuilder::from_plan(ctx.take_paint_plan());
                builder.push_layer(
                    bounds,
                    *viewport,
                    eff_opacity,
                    MixBlendMode::Normal,
                    FilterChain::default(),
                    Some(clip_spec),
                    false,
                    CompositorHint::default(),
                    None,
                    LayerRole::Standard,
                );
                builder.draw_child(SLOT_FALLBACK_SURFACE);
                builder.pop_layer();
                let plan = builder.finish();
                crate::backend::execute_plan(renderer, &plan, ctx, |slot, r| {
                    if slot == SLOT_FALLBACK_SURFACE {
                        self.draw_surface_maybe_backdrop(
                            cfg,
                            tree,
                            inflow,
                            abs_draw,
                            r,
                            theme,
                            style,
                            surface_layout,
                            bounds,
                            cursor,
                            viewport,
                            fallback_opacity,
                            own_fallback,
                            backdrop_mode,
                        );
                    }
                });
                ctx.recycle_paint_plan(plan);
            });
            return;
        }
        self.draw_surface_maybe_backdrop(
            cfg,
            tree,
            inflow,
            abs_draw,
            renderer,
            theme,
            style,
            surface_layout,
            bounds,
            cursor,
            viewport,
            fallback_opacity,
            own_fallback,
            backdrop_mode,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_surface_maybe_backdrop(
        &self,
        cfg: &IssBoxConfig,
        tree: &Tree,
        inflow: Option<&InflowPseudos>,
        abs_draw: Option<AbsPseudoDraw<'_>>,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        surface_layout: Layout<'_>,
        bounds: Rectangle,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        fallback_opacity: f32,
        own_fallback: f32,
        backdrop_mode: BackdropDrawMode,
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
            || (cfg.meta.backdrop_root && subtree_needs_backdrop(child_tree))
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
                        abs_draw,
                        r,
                        theme,
                        style,
                        surface_layout,
                        bounds,
                        cursor,
                        vp,
                        fallback_opacity,
                        own_fallback,
                        backdrop_mode,
                        false,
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
            abs_draw,
            renderer,
            theme,
            style,
            surface_layout,
            bounds,
            cursor,
            viewport,
            fallback_opacity,
            own_fallback,
            backdrop_mode,
            false,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_surface_raw(
        &self,
        cfg: &IssBoxConfig,
        tree: &Tree,
        inflow: Option<&InflowPseudos>,
        abs_draw: Option<AbsPseudoDraw<'_>>,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        surface_layout: Layout<'_>,
        bounds: Rectangle,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        fallback_opacity: f32,
        own_fallback: f32,
        backdrop_mode: BackdropDrawMode,
        skip_children: bool,
    ) {
        let Some(child_tree) = tree.children.first() else {
            return;
        };
        let mut s_children = surface_layout.children();
        let Some(content_layout) = s_children.next() else {
            return;
        };

        let explicit_text_color = cfg
            .text_deferred
            .map(|d| d.resolve(style.text_color, cfg.own_color_scheme))
            .or(cfg.text_color);
        let resolved_text_color = explicit_text_color.unwrap_or(style.text_color);
        let mut child_style = renderer::Style {
            text_color: match explicit_text_color {
                Some(c) => scale_color_alpha(c, fallback_opacity),
                None => scale_color_alpha(style.text_color, own_fallback),
            },
        };
        if cfg.is_contents {
            self.content.as_widget().draw(
                child_tree,
                renderer,
                theme,
                &child_style,
                content_layout,
                cursor,
                viewport,
            );
            return;
        }
        let before_inflow_layout = s_children.next();
        let after_inflow_layout = s_children.next();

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
        let raw_ellip_radius = iss_core::ResolvedEllipticalCorners::from_computed(
            &cfg.computed.surface.border_radius,
            bounds.width,
            bounds.height,
        );
        let raw_radius = raw_ellip_radius.to_circular();
        let parent_backdrop_clip = crate::effects::active_backdrop_rounded_clip();
        // When an enclosing rounded backdrop group already applies its parent rounded clip on
        // exit, a `backdrop-filter` child with zero own radius (`raw_radius.is_zero()`) must NOT
        // inherit the parent radius a second time onto its own quad (which double-AAs the arc).
        let (eff_radius, eff_ellip_radius) = if has_active_backdrop
            && parent_backdrop_clip.is_some()
            && raw_ellip_radius.is_zero()
        {
            (ResolvedCorners::ZERO, iss_core::ResolvedEllipticalCorners::ZERO)
        } else if !raw_ellip_radius.fits_native_quad(bounds.width, bounds.height) {
            (raw_radius, raw_ellip_radius)
        } else {
            let clamped = clamp_radii_to_clip_stack(bounds, raw_radius);
            (clamped, iss_core::ResolvedEllipticalCorners::from_circular(clamped))
        };
        let needs_elliptical_surface = !eff_ellip_radius.fits_native_quad(bounds.width, bounds.height);

        let _fca_guard =
            crate::selector_ctx::ForcedColorAdjustGuard::enter(cfg.forced_color_adjust);
        let forced_pal =
            crate::selector_ctx::effective_forced_colors_palette(cfg.forced_color_adjust);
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
        let inner_ellip_radius = eff_ellip_radius
            .inset_edges(bt, br, bb, bl)
            .clamp_for_size(inner_bounds.width, inner_bounds.height);
        let inner_radius = inner_ellip_radius.to_circular();

        // Per W3C Forced Colors Mode Level 1, `box-shadow` is forced to `none` unless opted out.
        let custom_outer = forced_pal.is_none()
            && crate::effects::needs_custom_outer_shadow(&cfg.computed.surface.box_shadows);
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
            .or_else(|| {
                cfg.bg_is_current.then(|| {
                    crate::deferred_color::resolve_or(
                        cfg.bg_deferred,
                        resolved_text_color,
                        resolved_text_color,
                        cfg.own_color_scheme,
                    )
                })
            })
            .map(|c| scale_color_alpha(c, fallback_opacity));
        let bg_color = match (forced_pal, raw_bg_color) {
            (Some(pal), Some(c)) if c.a > 0.001 => {
                Some(scale_color_alpha(pal.canvas, fallback_opacity))
            }
            (Some(pal), None) if !cfg.computed.surface.background_layers.is_empty() => {
                Some(scale_color_alpha(pal.canvas, fallback_opacity))
            }
            (_, c) => c,
        };
        let mut border_colors = if eff_border_widths.iter().any(|&w| w > 0.0) {
            std::array::from_fn::<Color, 4, _>(|i| {
                let side = cfg.border_colors[i].unwrap_or_else(|| {
                    crate::deferred_color::resolve_or(
                        cfg.border_deferred[i],
                        resolved_text_color,
                        resolved_text_color,
                        cfg.own_color_scheme,
                    )
                });
                scale_color_alpha(side, fallback_opacity)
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
            crate::effects::resolve_inset_shadow_layers(
                &cfg.computed.surface.box_shadows,
                fallback_opacity,
            )
        };
        let effective_inset_ring_color = if let Some(pal) = forced_pal {
            pal.highlight
        } else {
            cfg.inset_ring_color.unwrap_or(resolved_text_color)
        };
        let has_inset_ring_or_shadow = !inset_layers.is_empty()
            || (cfg.inset_ring_width > 0.0 && effective_inset_ring_color.a > 0.0)
            || (cfg.ring_inset && eff_ring_width > 0.0 && eff_ring_color.a > 0.0);

        let has_custom_bg = forced_pal.is_none()
            && (!cfg.computed.surface.background_layers.is_empty()
                || cfg.computed.surface.background_clip != iss_core::BgClip::Border
                || (needs_elliptical_surface && bg_color.is_some_and(|c| c.a > 0.0)));
        let has_bg_or_inset = has_custom_bg || has_inset_ring_or_shadow;
        let has_border_image = forced_pal.is_none()
            && cfg
                .computed
                .surface
                .border_image
                .as_deref()
                .is_some_and(|bi| bi.source.is_some())
            && !cfg.border_styles.is_all_none_or_hidden();
        let uniform_solid_border = if needs_elliptical_surface || has_border_image {
            None
        } else {
            Self::has_uniform_solid_border_eff(cfg, eff_border_widths, border_colors)
        };
        let skip_layer_for_backdrop =
            crate::effects::has_active_backdrop() && subtree_needs_backdrop(child_tree);
        let has_any_border = has_border_image
            || uniform_solid_border.is_some_and(|(bw, bcol)| bw > 0.0 && bcol.a > 0.0)
            || (uniform_solid_border.is_none() && eff_border_widths.iter().any(|&w| w > 0.0));
        let has_outline = cfg.outline.is_some();

        let clip_rect_inner = if cfg.clip_margin > 0.0 {
            Rectangle {
                x: inner_bounds.x - cfg.clip_margin,
                y: inner_bounds.y - cfg.clip_margin,
                width: inner_bounds.width + cfg.clip_margin * 2.0,
                height: inner_bounds.height + cfg.clip_margin * 2.0,
            }
        } else {
            inner_bounds
        };
        let clip_radius_inner = if cfg.clip_margin > 0.0 {
            let [tl, tr, br, bl] = inner_radius.to_array();
            let m = cfg.clip_margin;
            ResolvedCorners::from_px([
                if tl > 0.0 { tl + m } else { 0.0 },
                if tr > 0.0 { tr + m } else { 0.0 },
                if br > 0.0 { br + m } else { 0.0 },
                if bl > 0.0 { bl + m } else { 0.0 },
            ])
        } else {
            inner_radius
        };
        let rounded_clip_bounds = if cfg.clip_rounded {
            clip_rect_inner.intersection(viewport)
        } else {
            None
        };
        let axis_clip_bounds = if !cfg.clip_rounded && (cfg.clip_x || cfg.clip_y) {
            Self::axis_clip_bounds(cfg, clip_rect_inner, viewport)
        } else {
            None
        };
        let host_is_sc = cfg.meta.isolated || (cfg.meta.has_position && cfg.meta.z_explicit);
        let has_stacked_neg_abs = host_is_sc
            && abs_draw.is_some_and(|ad| {
                ad.abs.before.as_ref().is_some_and(|ps| pseudo_z_index(ps) < 0)
                    || ad.abs.after.as_ref().is_some_and(|ps| pseudo_z_index(ps) < 0)
            });
        let abs_clears_corners = |left_clr: f32, top_clr: f32, right_clr: f32, bot_clr: f32| {
            let Some(ad) = abs_draw else {
                return true;
            };
            let check = |ps_opt: Option<&iss_core::IssStyle>, lay_opt: Option<Layout<'_>>| {
                let (Some(ps), Some(al)) = (ps_opt, lay_opt) else {
                    return true;
                };
                if pseudo_z_index(ps) < 0 && !host_is_sc {
                    return true;
                }
                layout_subtree_clears_corners(
                    al,
                    clip_rect_inner,
                    left_clr,
                    top_clr,
                    right_clr,
                    bot_clr,
                )
            };
            check(ad.abs.before.as_ref(), ad.before_layout)
                && check(ad.abs.after.as_ref(), ad.after_layout)
        };
        let corners_clear = if cfg.clip_rounded && rounded_clip_bounds.is_some() {
            // Non-scrollable corner-clearance fast path: verify EVERY descendant layout node
            // (not just direct children!) sits strictly inside the 4 corner arc chord clearances
            // (`r * (1 - 1/sqrt(2))` <= `0.30 * r`) and no descendant applies a transform.
            !cfg.is_scrollable && !subtree_has_transform(child_tree) && {
                let [itl, itr, ibr, ibl] = clip_radius_inner.to_array();
                let top_clr = itl.max(itr) * 0.30;
                let bot_clr = ibr.max(ibl) * 0.30;
                let left_clr = itl.max(ibl) * 0.30;
                let right_clr = itr.max(ibr) * 0.30;
                (cfg.user_pad.top + cfg.clip_margin) >= top_clr
                    && (cfg.user_pad.bottom + cfg.clip_margin) >= bot_clr
                    && (cfg.user_pad.left + cfg.clip_margin) >= left_clr
                    && (cfg.user_pad.right + cfg.clip_margin) >= right_clr
                    && abs_clears_corners(left_clr, top_clr, right_clr, bot_clr)
                    && surface_layout.children().all(|cl| {
                        layout_subtree_clears_corners(
                            cl,
                            clip_rect_inner,
                            left_clr,
                            top_clr,
                            right_clr,
                            bot_clr,
                        )
                    })
            }
        } else {
            false
        };

        let needs_escaping_abs_pass = cfg.meta.is_abs_cb
            && super::read_subtree_flags(child_tree).has_escaping_abs()
            && subtree_has_escaping_abs_in_static_clip(child_tree, false);

        const SLOT_OUTER_SHADOW: ChildSlot = ChildSlot(0);
        const SLOT_CUSTOM_BG: ChildSlot = ChildSlot(1);
        const SLOT_INSET_SHADOW: ChildSlot = ChildSlot(2);
        const SLOT_CONTENT_VIEWPORT: ChildSlot = ChildSlot(3);
        const SLOT_CONTENT_AXIS_CLIP: ChildSlot = ChildSlot(4);
        const SLOT_CONTENT_ROUNDED_GUARDED: ChildSlot = ChildSlot(5);
        const SLOT_CONTENT_ROUNDED_OFFSCREEN: ChildSlot = ChildSlot(6);
        const SLOT_STYLED_BORDER: ChildSlot = ChildSlot(7);
        const SLOT_OUTLINE: ChildSlot = ChildSlot(8);
        const SLOT_ESCAPING_ABS: ChildSlot = ChildSlot(9);

        let draw_content = |renderer: &mut Renderer, vp: &Rectangle| {
            struct AbsCbScopeGuard {
                prev_has_cb: bool,
                prev_static_clip: bool,
            }
            impl Drop for AbsCbScopeGuard {
                fn drop(&mut self) {
                    let _ = crate::frame_context::FrameContext::try_with(|fc| {
                        fc.draw_has_abs_cb.set(self.prev_has_cb);
                        fc.draw_in_static_clip.set(self.prev_static_clip);
                    });
                }
            }
            let _abs_scope_guard = crate::frame_context::FrameContext::with(|fc| {
                let prev_has_cb = fc.draw_has_abs_cb.get();
                let prev_static_clip = fc.draw_in_static_clip.get();
                if cfg.meta.is_abs_cb {
                    fc.draw_has_abs_cb.set(true);
                    fc.draw_in_static_clip.set(false);
                } else if (cfg.clip_rounded || cfg.clip_x || cfg.clip_y) && prev_has_cb {
                    fc.draw_in_static_clip.set(true);
                }
                AbsCbScopeGuard {
                    prev_has_cb,
                    prev_static_clip,
                }
            });
            let _bg_clip_text_guard = {
                let is_bg_clip_text = cfg.computed.surface.background_clip == iss_core::BgClip::Text
                    || cfg
                        .computed
                        .surface
                        .background_layers
                        .get(0)
                        .is_some_and(|l| l.clip == iss_core::BgClip::Text);
                if is_bg_clip_text
                    && (!cfg.computed.surface.background_layers.is_empty()
                        || bg_color.is_some_and(|c| c.a > 0.0))
                {
                    struct BgClipTextGuard;
                    impl Drop for BgClipTextGuard {
                        fn drop(&mut self) {
                            let _ = crate::frame_context::FrameContext::try_with(|fc| {
                                fc.bg_clip_text_stack.borrow_mut().pop();
                            });
                        }
                    }
                    crate::frame_context::FrameContext::with(|fc| {
                        fc.bg_clip_text_stack.borrow_mut().push(
                            crate::backgrounds::BgClipTextCtx {
                                bounds,
                                border_widths: eff_border_widths,
                                user_pad: cfg.user_pad,
                                eff_radius,
                                bg_color,
                                layers: cfg.computed.surface.background_layers.clone(),
                                opacity: fallback_opacity,
                            },
                        );
                    });
                    Some(BgClipTextGuard)
                } else {
                    None
                }
            };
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
            let draw_inflow_and_main = |r: &mut Renderer, clip_vp: &Rectangle| {
                if let Some(inf) = inflow
                    && let (Some(ps), Some(bl), Some(bt)) =
                        (&inf.before, before_inflow_layout, tree.children.get(1))
                {
                    let b = build_inflow_pseudo_box::<Message, Theme, Renderer>(ps, inf.rtl);
                    <IssBox<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::draw(
                        &b, bt, r, theme, &child_style, bl, cursor, clip_vp,
                    );
                }
                if !skip_children {
                    self.content.as_widget().draw(
                        child_tree,
                        r,
                        theme,
                        &child_style,
                        content_layout,
                        cursor,
                        clip_vp,
                    );
                }
                if let Some(inf) = inflow
                    && let (Some(ps), Some(al), Some(at)) =
                        (&inf.after, after_inflow_layout, tree.children.get(2))
                {
                    let a = build_inflow_pseudo_box::<Message, Theme, Renderer>(ps, inf.rtl);
                    <IssBox<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::draw(
                        &a, at, r, theme, &child_style, al, cursor, clip_vp,
                    );
                }
            };

            if let Some(ad) = abs_draw
                && !skip_children
            {
                let before_entry = match (&ad.abs.before, ad.before_layout, tree.children.get(1)) {
                    (Some(ps), Some(al), Some(at)) => Some((ps, pseudo_z_index(ps), al, at)),
                    _ => None,
                };
                let after_entry = match (&ad.abs.after, ad.after_layout, tree.children.get(2)) {
                    (Some(ps), Some(al), Some(at)) => Some((ps, pseudo_z_index(ps), al, at)),
                    _ => None,
                };
                let draw_abs_one =
                    |r: &mut Renderer,
                     ps: &iss_core::IssStyle,
                     al: Layout<'_>,
                     at: &Tree,
                     clip_vp: &Rectangle| {
                        let pbox = build_pseudo_box::<Message, Theme, Renderer>(ps, ad.abs.rtl);
                        <IssBox<'a, Message, Theme, Renderer> as Widget<
                            Message,
                            Theme,
                            Renderer,
                        >>::draw(&pbox, at, r, theme, &child_style, al, cursor, clip_vp);
                    };

                let mut child_z: Vec<i16> = Vec::new();
                crate::decorators::collect_escaping_z_layers(child_tree, &mut child_z);
                child_z.sort_unstable();
                child_z.dedup();
                let child_has_explicit_z = !child_z.is_empty();
                let child_is_positioned = super::downcast_box_tree_state(
                    super::unwrap_transparent_scopes(child_tree),
                )
                .is_some_and(|st| st.meta.has_position);

                let mut neg_layers: Vec<i16> = Vec::new();
                if host_is_sc {
                    for &z in &child_z {
                        if z < 0 {
                            neg_layers.push(z);
                        }
                    }
                    if let Some((_, bz, _, _)) = before_entry
                        && bz < 0
                    {
                        neg_layers.push(bz);
                    }
                    if let Some((_, az, _, _)) = after_entry
                        && az < 0
                    {
                        neg_layers.push(az);
                    }
                    neg_layers.sort_unstable();
                    neg_layers.dedup();
                }

                let mut pos_layers: Vec<i16> = Vec::new();
                for &z in &child_z {
                    if z > 0 {
                        pos_layers.push(z);
                    }
                }
                if let Some((_, bz, _, _)) = before_entry
                    && bz > 0
                {
                    pos_layers.push(bz);
                }
                if let Some((_, az, _, _)) = after_entry
                    && az > 0
                {
                    pos_layers.push(az);
                }
                pos_layers.sort_unstable();
                pos_layers.dedup();

                let draw_non_neg = |r: &mut Renderer, clip_vp: &Rectangle| {
                    let before_z0 = before_entry.filter(|(_, z, _, _)| *z == 0);
                    let after_z0 = after_entry.filter(|(_, z, _, _)| *z == 0);
                    let draw_main_z0 = |r2: &mut Renderer, cvp: &Rectangle| {
                        let _z0 = child_has_explicit_z
                            .then(|| crate::decorators::ZPassGuard::set(Some(0)));
                        draw_inflow_and_main(r2, cvp);
                    };

                    if let Some((ps, _, al, at)) = before_z0 {
                        if child_is_positioned || child_has_explicit_z {
                            draw_abs_one(r, ps, al, at, clip_vp);
                            r.with_layer(*clip_vp, |r2| {
                                draw_main_z0(r2, clip_vp);
                            });
                        } else {
                            draw_main_z0(r, clip_vp);
                            r.with_layer(*clip_vp, |r2| {
                                draw_abs_one(r2, ps, al, at, clip_vp);
                            });
                        }
                    } else {
                        draw_main_z0(r, clip_vp);
                    }

                    if let Some((ps, _, al, at)) = after_z0 {
                        r.with_layer(*clip_vp, |r2| {
                            draw_abs_one(r2, ps, al, at, clip_vp);
                        });
                    }

                    for z in &pos_layers {
                        let target_z = *z;
                        r.with_layer(*clip_vp, |r2| {
                            if let Some((ps, bz, al, at)) = before_entry
                                && bz == target_z
                            {
                                draw_abs_one(r2, ps, al, at, clip_vp);
                            }
                            if child_z.binary_search(&target_z).is_ok() {
                                let _zg = crate::decorators::ZPassGuard::set(Some(target_z));
                                self.content.as_widget().draw(
                                    child_tree,
                                    r2,
                                    theme,
                                    &child_style,
                                    content_layout,
                                    cursor,
                                    clip_vp,
                                );
                            }
                            if let Some((ps, az, al, at)) = after_entry
                                && az == target_z
                            {
                                draw_abs_one(r2, ps, al, at, clip_vp);
                            }
                        });
                    }
                };

                if !neg_layers.is_empty() {
                    for z in &neg_layers {
                        let target_z = *z;
                        if let Some((ps, bz, al, at)) = before_entry
                            && bz == target_z
                        {
                            draw_abs_one(renderer, ps, al, at, vp);
                        }
                        if child_z.binary_search(&target_z).is_ok() {
                            let _zg = crate::decorators::ZPassGuard::set(Some(target_z));
                            self.content.as_widget().draw(
                                child_tree,
                                renderer,
                                theme,
                                &child_style,
                                content_layout,
                                cursor,
                                vp,
                            );
                        }
                        if let Some((ps, az, al, at)) = after_entry
                            && az == target_z
                        {
                            draw_abs_one(renderer, ps, al, at, vp);
                        }
                    }
                    renderer.with_layer(*vp, |r| {
                        draw_non_neg(r, vp);
                    });
                } else {
                    draw_non_neg(renderer, vp);
                }
            } else {
                draw_inflow_and_main(renderer, vp);
            }
        };

        FrameContext::with(|ctx| {
            let mut builder = PaintPlanBuilder::from_plan(ctx.take_paint_plan());

            // 0. Backdrop filter (with parent rounded-clip pre-mask before blur/filter)
            if has_active_backdrop && backdrop_mode != BackdropDrawMode::DrawnExternally {
                let flush_backdrop = backdrop_mode == BackdropDrawMode::Normal;
                let pre_blur_clip =
                    parent_backdrop_clip.or_else(crate::decorators::innermost_rounded_clip);
                builder.draw_backdrop(
                    bounds,
                    eff_radius,
                    cfg.backdrop_filter_chain.clone(),
                    1.0,
                    flush_backdrop,
                    pre_blur_clip,
                );
                builder.push_layer(
                    bounds,
                    *viewport,
                    1.0,
                    MixBlendMode::Normal,
                    FilterChain::default(),
                    None,
                    false,
                    CompositorHint::default(),
                    None,
                    LayerRole::BackdropForeground {
                        flush_on_pop: flush_backdrop,
                    },
                );
            }

            // Strict CSS box paint order:
            //   1. outer box shadow (and outer ring when composed with custom outer shadows,
            //      since CSS/Tailwind v4 places `--tw-ring-shadow` ABOVE `--tw-shadow` and
            //      Iced batches `fill_quad` before `draw_image` within a layer)
            //   2. outer ring (`ring-*` when not `ring-inset` and not folded into outer shadows)
            //   3. background (+ inset shadows / inset rings)
            //   4. clip -> 5. children
            //   6. border & 7. outline
            //   8. resize grip ticks
            let has_outer_ring = !cfg.ring_inset && eff_ring_width > 0.0 && eff_ring_color.a > 0.0;
            let fold_outer_ring_into_shadow = custom_outer && has_outer_ring;
            if custom_outer {
                builder.draw_box_shadow(BoxShadowPaintOp::OuterSlot(SLOT_OUTER_SHADOW));
            }

            if has_outer_ring && !fold_outer_ring_into_shadow {
                let clamped_box = raw_radius.clamp_for_size(bounds.width, bounds.height);
                let outer_r = ResolvedCorners::from_px(clamped_box.to_array().map(|r| {
                    if r > 0.0 {
                        r + eff_ring_width
                    } else {
                        0.0
                    }
                }));
                let ring_col = scale_color_alpha(eff_ring_color, fallback_opacity);
                let opaque_solid_fill = !has_custom_bg && bg_color.is_some_and(|c| c.a >= 0.999);
                builder.draw_background(BackgroundPaintOp::OuterRing {
                    bounds,
                    width: eff_ring_width,
                    color: ring_col,
                    outer_radius: outer_r,
                    opaque_solid_fill,
                    uniform_solid_border,
                });
            }

            if has_custom_bg {
                builder.draw_background(BackgroundPaintOp::CustomSlot(SLOT_CUSTOM_BG));
            } else if bg_color.is_some() || has_shadow {
                builder.draw_background(BackgroundPaintOp::Solid {
                    bounds,
                    color: bg_color.unwrap_or(Color::TRANSPARENT),
                    radius: eff_radius,
                    shadow: quad_shadow,
                    snap: true,
                });
            }

            if !inset_layers.is_empty() {
                builder.draw_box_shadow(BoxShadowPaintOp::InsetSlot(SLOT_INSET_SHADOW));
            }
            if cfg.inset_ring_width > 0.0 && effective_inset_ring_color.a > 0.0 {
                builder.draw_background(BackgroundPaintOp::InsetRing {
                    bounds: inner_bounds,
                    width: cfg.inset_ring_width,
                    color: scale_color_alpha(effective_inset_ring_color, fallback_opacity),
                    radius: inner_radius,
                });
            }
            if cfg.ring_inset && eff_ring_width > 0.0 {
                builder.draw_background(BackgroundPaintOp::InsetRing {
                    bounds: inner_bounds,
                    width: eff_ring_width,
                    color: scale_color_alpha(eff_ring_color, fallback_opacity),
                    radius: inner_radius,
                });
            }

            // 4. Clip & 5. Children
            // Paint the border BEFORE children per CSS 2.2 Appendix E when `overflow-clip-margin > 0`,
            // when an isolated stacking context has unclipped negative-z absolute pseudos, or when
            // inside an active backdrop group with `mix-blend-*` descendants (so borders are part of
            // `dst_pixels` before `mix-blend-*` snapshots and never race `BlendState::REPLACE`).
            let border_before_children = (cfg.clip_margin > 0.0
                || (has_stacked_neg_abs && !cfg.clip_rounded && !cfg.clip_x && !cfg.clip_y)
                || (crate::effects::has_active_backdrop() && subtree_needs_mix_blend(child_tree)))
                && has_any_border;
            if border_before_children {
                if let Some((bw, bcol)) = uniform_solid_border {
                    if bw > 0.0 && bcol.a > 0.0 {
                        builder.draw_border(BorderPaintOp::UniformSolid {
                            bounds,
                            width: bw,
                            color: bcol,
                            radius: eff_radius,
                        });
                    }
                } else {
                    builder.draw_border(BorderPaintOp::StyledSlot(SLOT_STYLED_BORDER));
                }
            }
            let mut flushed_custom_bg_for_backdrop = false;
            if cfg.clip_rounded {
                if let Some(clip_bounds) = rounded_clip_bounds {
                    if skip_layer_for_backdrop {
                        if has_bg_or_inset {
                            builder.push_layer(
                                inner_bounds,
                                clip_bounds,
                                1.0,
                                MixBlendMode::Normal,
                                FilterChain::default(),
                                None,
                                false,
                                CompositorHint::default(),
                                None,
                                LayerRole::AboveCustomBg {
                                    skip_for_backdrop: true,
                                    flush_backdrop_first: has_custom_bg,
                                },
                            );
                            flushed_custom_bg_for_backdrop = has_custom_bg;
                            builder.draw_child(SLOT_CONTENT_ROUNDED_GUARDED);
                            builder.pop_layer();
                        } else {
                            builder.draw_child(SLOT_CONTENT_ROUNDED_GUARDED);
                        }
                    } else if corners_clear {
                        builder.push_clip(clip_bounds, ResolvedClipGeometry::None);
                        builder.draw_child(SLOT_CONTENT_ROUNDED_GUARDED);
                        builder.pop_clip();
                    } else {
                        builder.draw_child(SLOT_CONTENT_ROUNDED_OFFSCREEN);
                    }
                }
            } else if cfg.clip_x || cfg.clip_y {
                if let Some(clip_bounds) = axis_clip_bounds {
                    if skip_layer_for_backdrop {
                        if has_bg_or_inset {
                            builder.push_layer(
                                inner_bounds,
                                clip_bounds,
                                1.0,
                                MixBlendMode::Normal,
                                FilterChain::default(),
                                None,
                                false,
                                CompositorHint::default(),
                                None,
                                LayerRole::AboveCustomBg {
                                    skip_for_backdrop: true,
                                    flush_backdrop_first: has_custom_bg,
                                },
                            );
                            flushed_custom_bg_for_backdrop = has_custom_bg;
                            builder.draw_child(SLOT_CONTENT_AXIS_CLIP);
                            builder.pop_layer();
                        } else {
                            builder.draw_child(SLOT_CONTENT_AXIS_CLIP);
                        }
                    } else {
                        builder.push_clip(clip_bounds, ResolvedClipGeometry::None);
                        builder.draw_child(SLOT_CONTENT_AXIS_CLIP);
                        builder.pop_clip();
                    }
                }
            } else if has_bg_or_inset {
                builder.push_layer(
                    bounds,
                    *viewport,
                    1.0,
                    MixBlendMode::Normal,
                    FilterChain::default(),
                    None,
                    false,
                    CompositorHint::default(),
                    None,
                    LayerRole::AboveCustomBg {
                        skip_for_backdrop: skip_layer_for_backdrop,
                        flush_backdrop_first: has_custom_bg && skip_layer_for_backdrop,
                    },
                );
                if has_custom_bg && skip_layer_for_backdrop {
                    flushed_custom_bg_for_backdrop = true;
                }
                builder.draw_child(SLOT_CONTENT_VIEWPORT);
                builder.pop_layer();
            } else {
                builder.draw_child(SLOT_CONTENT_VIEWPORT);
            }
            if has_custom_bg && skip_layer_for_backdrop && !flushed_custom_bg_for_backdrop {
                builder.push_layer(
                    bounds,
                    *viewport,
                    1.0,
                    MixBlendMode::Normal,
                    FilterChain::default(),
                    None,
                    false,
                    CompositorHint::default(),
                    None,
                    LayerRole::AboveCustomBg {
                        skip_for_backdrop: true,
                        flush_backdrop_first: true,
                    },
                );
                builder.pop_layer();
            }

            // 5b. Escaping `position: absolute` descendants that sat inside a `position: static`
            // `overflow-hidden`/`overflow-clip` wrapper: paint them anchored to this containing
            // block (`inner_bounds`) and unclipped by the intermediate static box.
            if needs_escaping_abs_pass {
                builder.draw_child(SLOT_ESCAPING_ABS);
            }

            // 6. Border & 7. CSS outline
            let draw_post_border = !border_before_children && has_any_border;
            let needs_border_layer = (has_bg_or_inset || crate::effects::has_active_backdrop())
                && (draw_post_border || has_outline);
            if needs_border_layer {
                builder.push_layer(
                    bounds,
                    *viewport,
                    1.0,
                    MixBlendMode::Normal,
                    FilterChain::default(),
                    None,
                    false,
                    CompositorHint::default(),
                    None,
                    LayerRole::AboveCustomBg {
                        skip_for_backdrop: skip_layer_for_backdrop,
                        flush_backdrop_first: false,
                    },
                );
            }
            if draw_post_border {
                if let Some((bw, bcol)) = uniform_solid_border {
                    if bw > 0.0 && bcol.a > 0.0 {
                        builder.draw_border(BorderPaintOp::UniformSolid {
                            bounds,
                            width: bw,
                            color: bcol,
                            radius: eff_radius,
                        });
                    }
                } else {
                    builder.draw_border(BorderPaintOp::StyledSlot(SLOT_STYLED_BORDER));
                }
            }
            if has_outline {
                builder.draw_border(BorderPaintOp::StyledSlot(SLOT_OUTLINE));
            }
            if needs_border_layer {
                builder.pop_layer();
            }

            // 8. Interactive `resize` corner grip ticks (`resize`, `resize-x`, `resize-y`).
            if let Some(mode) = cfg.resize.filter(|&r| r != iss_core::Resize::None) {
                let tick_col = scale_color_alpha(
                    Color::from_rgba(0.62, 0.62, 0.66, 0.55),
                    fallback_opacity,
                );
                if tick_col.a > 0.001 && bounds.width >= 14.0 && bounds.height >= 14.0 {
                    let mut emit_tick = |x: f32, y: f32, w: f32, h: f32| {
                        let (from, to, width) = if w >= h {
                            (Point::new(x, y), Point::new(x + w, y), h)
                        } else {
                            (Point::new(x, y), Point::new(x, y + h), w)
                        };
                        builder.draw_border(BorderPaintOp::Divider {
                            from,
                            to,
                            width,
                            color: tick_col,
                            style: BorderStyle::Solid,
                        });
                    };
                    let rx = bounds.x + bounds.width;
                    let by = bounds.y + bounds.height;
                    match mode {
                        iss_core::Resize::Both => {
                            for step in [3.0_f32, 6.0, 9.0] {
                                let mut k = 0.0;
                                while k < step {
                                    emit_tick(rx - 3.0 - k, by - 3.0 - (step - k), 1.5, 1.5);
                                    k += 2.0;
                                }
                            }
                        }
                        iss_core::Resize::Horizontal => {
                            emit_tick(rx - 4.0, bounds.y + bounds.height * 0.5 - 6.0, 1.5, 12.0);
                            emit_tick(rx - 7.0, bounds.y + bounds.height * 0.5 - 4.0, 1.5, 8.0);
                        }
                        iss_core::Resize::Vertical => {
                            emit_tick(bounds.x + bounds.width * 0.5 - 6.0, by - 4.0, 12.0, 1.5);
                            emit_tick(bounds.x + bounds.width * 0.5 - 4.0, by - 7.0, 8.0, 1.5);
                        }
                        iss_core::Resize::None => {}
                    }
                }
            }

            if has_active_backdrop && backdrop_mode != BackdropDrawMode::DrawnExternally {
                builder.pop_layer();
            }

            let plan = builder.finish();
            crate::backend::execute_plan(renderer, &plan, ctx, |slot, r| match slot {
                SLOT_OUTER_SHADOW => {
                    let mut layers = crate::effects::resolve_outer_shadow_layers(
                        &cfg.computed.surface.box_shadows,
                        fallback_opacity,
                    );
                    if fold_outer_ring_into_shadow {
                        let ring_col = scale_color_alpha(eff_ring_color, fallback_opacity);
                        if ring_col.a > 0.0 {
                            layers.insert(
                                0,
                                crate::effects::shadows::ResolvedShadowLayer {
                                    dx: 0.0,
                                    dy: 0.0,
                                    blur: 0.0,
                                    spread: eff_ring_width,
                                    color: ring_col,
                                },
                            );
                        }
                    }
                    crate::effects::draw_outer_shadows(r, bounds, eff_ellip_radius, &layers);
                }
                SLOT_CUSTOM_BG => {
                    let own_scroll = crate::snap_scroll::find_child_scroll_context(tree);
                    let dynamic_bg_layers;
                    let bg_layers = if let Some(ref src) = cfg.bg_current_color_source {
                        let (mut parent, eval_env) =
                            crate::frame_context::current_live_compute_env(None);
                        let cur_iss = iss_core::IssColor::rgba(
                            (resolved_text_color.r * 255.0).round().clamp(0.0, 255.0) as u8,
                            (resolved_text_color.g * 255.0).round().clamp(0.0, 255.0) as u8,
                            (resolved_text_color.b * 255.0).round().clamp(0.0, 255.0) as u8,
                            (resolved_text_color.a * 255.0).round().clamp(0.0, 255.0) as u8,
                        );
                        let mut text = (*parent.text).clone();
                        text.color = cur_iss;
                        parent.text = std::sync::Arc::new(text);
                        dynamic_bg_layers = src
                            .compute(&parent, &eval_env)
                            .surface
                            .background_layers;
                        &dynamic_bg_layers
                    } else {
                        &cfg.computed.surface.background_layers
                    };
                    crate::backgrounds::draw_background(
                        r,
                        bounds,
                        *viewport,
                        own_scroll,
                        eff_border_widths,
                        cfg.user_pad,
                        eff_ellip_radius,
                        bg_color,
                        cfg.computed.surface.background_clip,
                        quad_shadow,
                        bg_layers,
                        fallback_opacity,
                    );
                }
                SLOT_INSET_SHADOW => {
                    crate::effects::draw_inset_shadows(
                        r,
                        inner_bounds,
                        inner_ellip_radius,
                        &inset_layers,
                    );
                }
                SLOT_CONTENT_VIEWPORT => {
                    draw_content(r, viewport);
                }
                SLOT_CONTENT_AXIS_CLIP => {
                    if let Some(clip_bounds) = axis_clip_bounds {
                        draw_content(r, &clip_bounds);
                    }
                }
                SLOT_CONTENT_ROUNDED_GUARDED => {
                    if let Some(clip_bounds) = rounded_clip_bounds {
                        let _guard = RoundedClipGuard::push(RoundedClipRect {
                            bounds: clip_rect_inner,
                            radius: clip_radius_inner,
                        });
                        draw_content(r, &clip_bounds);
                    }
                }
                SLOT_CONTENT_ROUNDED_OFFSCREEN => {
                    if let Some(clip_bounds) = rounded_clip_bounds {
                        let _guard = RoundedClipGuard::push(RoundedClipRect {
                            bounds: clip_rect_inner,
                            radius: clip_radius_inner,
                        });
                        #[cfg(feature = "wgpu")]
                        let _cache_guard = crate::backend::is_wgpu_renderer(r).then(|| {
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
                            r,
                            clip_rect_inner,
                            clip_radius_inner,
                            clip_bounds,
                            subtree_needs_backdrop(child_tree),
                            |r2, vp| draw_content(r2, vp),
                        ) {
                            let mut fb = PaintPlanBuilder::from_plan(ctx.take_paint_plan());
                            fb.push_clip(clip_bounds, ResolvedClipGeometry::None);
                            fb.draw_child(SLOT_CONTENT_ROUNDED_GUARDED);
                            fb.pop_clip();
                            let fb_plan = fb.finish();
                            crate::backend::execute_plan(r, &fb_plan, ctx, |s, r2| {
                                if s == SLOT_CONTENT_ROUNDED_GUARDED {
                                    draw_content(r2, &clip_bounds);
                                }
                            });
                            ctx.recycle_paint_plan(fb_plan);
                        }
                    }
                }
                SLOT_STYLED_BORDER => {
                    let drew_bi = has_border_image
                        && cfg.computed.surface.border_image.as_deref().is_some_and(|bi| {
                            crate::borders::draw_border_image(
                                r,
                                bounds,
                                eff_border_widths,
                                bi,
                                fallback_opacity,
                            )
                        });
                    if !drew_bi {
                        crate::borders::draw_borders(
                            r,
                            bounds,
                            eff_border_widths,
                            border_colors,
                            eff_ellip_radius,
                            cfg.border_styles,
                            viewport,
                        );
                    }
                }
                SLOT_OUTLINE => {
                    if let Some((ow, ostyle, bc, ooffset)) = cfg.outline {
                        let ocol = bc.unwrap_or(resolved_text_color);
                        let eff_ocol = forced_pal.map_or(ocol, |pal| pal.highlight);
                        crate::borders::draw_outline(
                            r,
                            bounds,
                            raw_ellip_radius,
                            ow,
                            ostyle,
                            scale_color_alpha(eff_ocol, fallback_opacity),
                            ooffset,
                            viewport,
                        );
                    }
                }
                SLOT_ESCAPING_ABS => {
                    struct EscapePassGuard(Option<Rectangle>);
                    impl Drop for EscapePassGuard {
                        fn drop(&mut self) {
                            let _ = crate::frame_context::FrameContext::try_with(|fc| {
                                fc.draw_abs_escape_cb.set(self.0);
                            });
                        }
                    }
                    let _esc_guard = crate::frame_context::FrameContext::with(|fc| {
                        EscapePassGuard(fc.draw_abs_escape_cb.replace(Some(inner_bounds)))
                    });
                    self.content.as_widget().draw(
                        child_tree,
                        r,
                        theme,
                        &child_style,
                        content_layout,
                        cursor,
                        viewport,
                    );
                }
                _ => {}
            });
            ctx.recycle_paint_plan(plan);
        });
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
        if let (Some(ps), Some(al), Some(at)) =
            (&abs.before, abs_before_layout, tree.children.get(1))
            && pseudo_z_index(ps) < 0 {
                let pbox = build_pseudo_box::<Message, Theme, Renderer>(ps, abs.rtl);
                <IssBox<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::draw(
                    &pbox, at, renderer, theme, style, al, cursor, viewport,
                );
            }
        if let (Some(ps), Some(al), Some(at)) =
            (&abs.after, abs_after_layout, tree.children.get(2))
            && pseudo_z_index(ps) < 0 {
                let pbox = build_pseudo_box::<Message, Theme, Renderer>(ps, abs.rtl);
                <IssBox<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::draw(
                    &pbox, at, renderer, theme, style, al, cursor, viewport,
                );
            }
    }
}

/// Recursively verifies that every layout node in `layout` sits strictly inside the 4 corner arc
/// chord clearances of `clip_rect` so the `corners_clear` fast path never leaks square corners
/// from negatively-margined or oversized grandchildren.
fn layout_subtree_clears_corners(
    layout: Layout<'_>,
    clip_rect: Rectangle,
    left_clr: f32,
    top_clr: f32,
    right_clr: f32,
    bot_clr: f32,
) -> bool {
    let cb = layout.bounds();
    if cb.width > 0.0
        && cb.height > 0.0
        && (cb.x < clip_rect.x + left_clr - 0.5
            || cb.y < clip_rect.y + top_clr - 0.5
            || cb.x + cb.width > clip_rect.x + clip_rect.width - right_clr + 0.5
            || cb.y + cb.height > clip_rect.y + clip_rect.height - bot_clr + 0.5)
    {
        return false;
    }
    for child in layout.children() {
        if !layout_subtree_clears_corners(child, clip_rect, left_clr, top_clr, right_clr, bot_clr) {
            return false;
        }
    }
    true
}

/// Returns `true` if any box in `tree` applies a CSS transform (whose warped ink can extend
/// beyond its unwarped layout bounds into rounded-clip corners).
fn subtree_has_transform(tree: &Tree) -> bool {
    let inner = super::unwrap_transparent_scopes(tree);
    if let Some(st) = downcast_box_tree_state(inner)
        && st.meta.has_transform {
            return true;
        }
    inner.children.iter().any(subtree_has_transform)
}

/// Returns `true` if `tree` contains any `position: absolute` box nested inside a `position: static`
/// clipped box before encountering a nested containing block (`is_abs_cb`).
fn subtree_has_escaping_abs_in_static_clip(tree: &Tree, in_static_clip: bool) -> bool {
    if !super::read_subtree_flags(tree).has_escaping_abs() {
        return false;
    }
    let inner = super::unwrap_transparent_scopes(tree);
    let mut next_in_static = in_static_clip;
    if let Some(st) = downcast_box_tree_state(inner) {
        if st.meta.is_absolute {
            return in_static_clip;
        }
        if st.meta.is_abs_cb {
            return false;
        }
        if st.meta.is_clipped {
            next_in_static = true;
        }
    }
    inner
        .children
        .iter()
        .any(|c| subtree_has_escaping_abs_in_static_clip(c, next_in_static))
}

/// Computes the maximum outward protrusion of descendant layout bounds beyond `host_bounds`
/// so unclipped offscreen layers (`opacity < 1`, `filter`) never guillotine overflowing children.
fn subtree_overflow_bleed_pad(layout: Layout<'_>, host_bounds: Rectangle) -> f32 {
    fn walk(l: Layout<'_>, host: Rectangle, max_bleed: &mut f32) {
        let cb = l.bounds();
        if cb.x.is_finite()
            && cb.y.is_finite()
            && cb.width.is_finite()
            && cb.height.is_finite()
            && cb.width > 0.0
            && cb.height > 0.0
        {
            let bleed_l = (host.x - cb.x).max(0.0);
            let bleed_t = (host.y - cb.y).max(0.0);
            let bleed_r = ((cb.x + cb.width) - (host.x + host.width)).max(0.0);
            let bleed_b = ((cb.y + cb.height) - (host.y + host.height)).max(0.0);
            let local = bleed_l.max(bleed_t).max(bleed_r).max(bleed_b);
            if local > *max_bleed {
                *max_bleed = local;
            }
        }
        for c in l.children() {
            walk(c, host, max_bleed);
        }
    }
    let mut max_bleed = 0.0_f32;
    for child in layout.children() {
        walk(child, host_bounds, &mut max_bleed);
    }
    if max_bleed > 0.0 {
        (max_bleed + 4.0).min(220.0)
    } else {
        0.0
    }
}
