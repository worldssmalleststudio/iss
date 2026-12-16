//! Multi-line CSS Flexbox layout widget ([`IssFlex`]).

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::{mouse, Element, Event, Length, Point, Rectangle, Size, Vector};

use iss_core::{
    AlignContent, AlignItems, FlexDirection, FlexWrap, IssLength, JustifyContent, VerticalAlign,
};

use crate::decorators::{has_active_rounded_clip, ChildClampRadiusGuard};
use crate::selector_ctx::{
    collect_preceding_peers_flat, is_selector_tree, take_pending_direct_ops, ChildSelectorGuard,
};
use iss_core::ChildPosition;
use super::{
    align_content_to_distribution, compute_appendix_e_paint_order, compute_distribution,
    effective_align_items, justify_to_distribution, read_flex_child_meta, resolve_iss_length,
    FlexGridItemMeta,
};

/// Inline divider metadata (`divide-x-*` / `divide-y-*` + `divide-*-reverse`) rendered
/// directly inside [`IssFlex`] so `flex-wrap`, `flex-*-reverse`, `order-*`, `justify-evenly`,
/// `items-stretch`/`baseline`, `self-*`, `shrink`, and symmetric `gap-*` all stay intact.
#[derive(Debug, Clone, Copy)]
pub(crate) struct IssFlexDivider {
    pub(crate) width: f32,
    pub(crate) color: Option<iced::Color>,
    pub(crate) style: iss_core::BorderStyle,
    pub(crate) reverse: bool,
}

/// `gap-x/y`, all 8 `justify-*`, all 9 `content-*`, all 5 `items-*`, and all 6 `self-*`.
pub struct IssFlex<'a, Message, Theme, Renderer> {
    children: Vec<Element<'a, Message, Theme, Renderer>>,
    direction: FlexDirection,
    wrap: FlexWrap,
    gap_x: f32,
    gap_y: f32,
    space_main: f32,
    space_reverse: bool,
    divider: Option<IssFlexDivider>,
    #[cfg(feature = "wgpu")]
    surface_visual_hash: u64,
    justify_content: JustifyContent,
    align_content: AlignContent,
    align_items: AlignItems,
    width: Length,
    height: Length,
    already_rtl_flipped: bool,
    block_auto_width: bool,
    has_backdrop_host_child: bool,
    inline_formatting: Option<InlineFormatting>,
}

/// Own typography of a non-flex (`block` / `inline-block` / `flow-root`) row that establishes a
/// CSS 2.2 Section 10.8 inline formatting context for its inline-level children. `None` fields
/// inherit the ancestor text environment at layout time.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct InlineFormatting {
    pub(crate) font_size: Option<f32>,
    pub(crate) line_height: Option<iss_core::LineHeight>,
}

impl<'a, Message, Theme, Renderer> IssFlex<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        children: Vec<Element<'a, Message, Theme, Renderer>>,
        direction: FlexDirection,
        wrap: FlexWrap,
        gap_x: f32,
        gap_y: f32,
        justify_content: JustifyContent,
        align_content: AlignContent,
        align_items: AlignItems,
        width: Length,
        height: Length,
    ) -> Self {
        let has_backdrop_host_child = children
            .iter()
            .any(|c| element_tag_may_need_backdrop_host(c.as_widget().tag()));
        Self {
            children,
            direction,
            wrap,
            gap_x,
            gap_y,
            space_main: 0.0,
            space_reverse: false,
            divider: None,
            #[cfg(feature = "wgpu")]
            surface_visual_hash: 0,
            justify_content,
            align_content,
            align_items,
            width,
            height,
            already_rtl_flipped: false,
            block_auto_width: false,
            has_backdrop_host_child,
            inline_formatting: None,
        }
    }
}

impl<'a, Message, Theme, Renderer> IssFlex<'a, Message, Theme, Renderer> {

    /// Configures Tailwind `space-x-*` / `space-y-*` and `space-x-reverse` / `space-y-reverse`
    /// (`& > :not(:last-child)` main-axis sibling margin).
    #[inline]
    pub(crate) fn with_space_main(mut self, space_main: f32, reverse: bool) -> Self {
        self.space_main = space_main.max(0.0);
        self.space_reverse = reverse;
        self
    }

    /// Configures Tailwind `divide-x-*` / `divide-y-*` and `divide-*-reverse` rendered directly
    /// inside [`IssFlex`].
    #[inline]
    pub(crate) fn with_divider(mut self, divider: Option<IssFlexDivider>) -> Self {
        self.divider = divider.filter(|d| d.width > 0.0);
        self
    }

    /// Makes this row an inline formatting context root: children are inline-level boxes sharing
    /// one line box aligned by `vertical-align` against the row's strut (no flex stretching).
    #[inline]
    pub(crate) fn with_inline_formatting(mut self, ifc: Option<InlineFormatting>) -> Self {
        self.inline_formatting = ifc;
        self
    }

    /// Marks whether `direction` was already flipped for RTL by `StyleRef::resolve_viewport`.
    #[inline]
    pub fn with_rtl_flipped(mut self, flipped: bool) -> Self {
        self.already_rtl_flipped = flipped;
        self
    }

    /// Marks whether this flex container is an auto-width block-level vertical container
    /// (no explicit `w-*`/`w-fit`/`inline-flex`) that fills a definite-width enclosing block
    /// container while still shrinking to content when placed as a flex-row sibling.
    #[inline]
    pub(crate) fn with_block_auto_width(mut self, block_auto_width: bool) -> Self {
        self.block_auto_width = block_auto_width;
        self
    }

    /// Records a compact 64-bit visual hash of a wrapping styled native `Container` surface
    /// (`row_tw`/`col_tw`/`flex_tw`) so GPU subtree caching differentiates styled flex delegates.
    #[inline]
    pub(crate) fn with_surface_visual_hash(self, hash: u64) -> Self {
        #[cfg(feature = "wgpu")]
        {
            let mut this = self;
            this.surface_visual_hash = hash;
            this
        }
        #[cfg(not(feature = "wgpu"))]
        {
            let _ = hash;
            self
        }
    }

    #[cfg(feature = "wgpu")]
    #[inline]
    fn compute_divider_visual_hash(&self) -> u64 {
        let Some(d) = self.divider else {
            return 0;
        };
        let mut h: u64 = 0xD171_D3E1_u64;
        let mix = |acc: u64, v: u64| acc.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(v ^ (v >> 30));
        h = mix(h, u64::from(d.width.to_bits()));
        h = mix(h, d.style as u64);
        h = mix(h, u64::from(d.reverse));
        h = mix(h, self.direction as u64);
        match d.color {
            None => h = mix(h, 0),
            Some(c) => {
                h = mix(h, 1);
                h = mix(h, u64::from(c.r.to_bits()));
                h = mix(h, u64::from(c.g.to_bits()));
                h = mix(h, u64::from(c.b.to_bits()));
                h = mix(h, u64::from(c.a.to_bits()));
            }
        }
        if h == 0 { 1 } else { h }
    }
}

/// Marker `Tree` tag for block-level auto-width [`IssFlex`] column containers (`col_tw` without
/// explicit `w-*`, `w-fit`, or `inline-flex`) so enclosing definite-width block containers
/// (`IssBox`, `IssSurface`, `IssStack`) detect them in O(1) while preserving `Length::Shrink`
/// inside `row_tw` siblings.
pub(crate) struct IssBlockFlexTag;

/// Marker `Tree` tag for an [`IssFlex`] or [`IssGrid`] carrying a descendant that may require
/// an enclosing [`crate::iss_box::IssBox`] backdrop host (`mix-blend-*` / `backdrop-*`), preventing
/// styled flex/grid parents from downgrading to a plain native `Container`.
pub(crate) struct IssBackdropHostFlexTag;

/// Marker `Tree` tag combining [`IssBlockFlexTag`] and [`IssBackdropHostFlexTag`].
pub(crate) struct IssBackdropHostBlockFlexTag;

#[inline]
pub(crate) fn is_block_flex_tag(tag: tree::Tag) -> bool {
    tag == tree::Tag::of::<IssBlockFlexTag>()
        || tag == tree::Tag::of::<IssBackdropHostBlockFlexTag>()
}

#[inline]
pub(crate) fn is_backdrop_host_flex_tag(tag: tree::Tag) -> bool {
    tag == tree::Tag::of::<IssBackdropHostFlexTag>()
        || tag == tree::Tag::of::<IssBackdropHostBlockFlexTag>()
}

#[inline]
pub(crate) fn element_tag_may_need_backdrop_host(tag: tree::Tag) -> bool {
    tag == tree::Tag::of::<crate::iss_box::IssBoxTreeState>()
        || tag == tree::Tag::of::<crate::iss_box::IssDynamicBoxTag>()
        || is_backdrop_host_flex_tag(tag)
        || crate::decorators::is_stack_tag(tag)
        || tag == tree::Tag::of::<crate::theme_scope::IssTransparentScopeTag>()
}

#[derive(Debug, Clone, Default)]
pub(super) struct FlexPaintOrderState {
    pub(super) ordered_indices: Vec<usize>,
    pub(super) sr_only_indices: Vec<usize>,
    pub(super) is_identity_order: bool,
    pub(super) needs_layered_paint: bool,
    pub(super) subtree_flags: crate::iss_box::SubtreeFlags,
    pub(super) divider_rects: Vec<Rectangle>,
    pub(super) divider_horizontal: bool,
    #[cfg(feature = "wgpu")]
    pub(super) divider_visual_hash: u64,
    #[cfg(feature = "wgpu")]
    pub(super) surface_visual_hash: u64,
}

impl IssFlex<'static, (), (), ()> {
    #[inline]
    pub(crate) fn read_subtree_flags(tree: &Tree) -> Option<crate::iss_box::SubtreeFlags> {
        if tree.tag == tree::Tag::of::<FlexPaintOrderState>()
            || tree.tag == tree::Tag::of::<IssBlockFlexTag>()
            || tree.tag == tree::Tag::of::<IssBackdropHostFlexTag>()
            || tree.tag == tree::Tag::of::<IssBackdropHostBlockFlexTag>()
        {
            Some(tree.state.downcast_ref::<FlexPaintOrderState>().subtree_flags)
        } else {
            None
        }
    }
}

#[cfg(feature = "wgpu")]
#[inline]
pub(crate) fn is_flex_grid_tree(tree: &Tree) -> bool {
    tree.tag == tree::Tag::of::<FlexPaintOrderState>()
        || tree.tag == tree::Tag::of::<IssBlockFlexTag>()
        || tree.tag == tree::Tag::of::<IssBackdropHostFlexTag>()
        || tree.tag == tree::Tag::of::<IssBackdropHostBlockFlexTag>()
}

#[cfg(feature = "wgpu")]
#[inline]
pub(crate) fn flex_grid_divider_hash(tree: &Tree) -> u64 {
    if is_flex_grid_tree(tree) {
        tree.state
            .downcast_ref::<FlexPaintOrderState>()
            .divider_visual_hash
    } else {
        0
    }
}

#[cfg(feature = "wgpu")]
#[inline]
pub(crate) fn flex_grid_surface_hash(tree: &Tree) -> u64 {
    if is_flex_grid_tree(tree) {
        tree.state
            .downcast_ref::<FlexPaintOrderState>()
            .surface_visual_hash
    } else {
        0
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssFlex<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        match (self.block_auto_width, self.has_backdrop_host_child) {
            (false, false) => tree::Tag::of::<FlexPaintOrderState>(),
            (true, false) => tree::Tag::of::<IssBlockFlexTag>(),
            (false, true) => tree::Tag::of::<IssBackdropHostFlexTag>(),
            (true, true) => tree::Tag::of::<IssBackdropHostBlockFlexTag>(),
        }
    }

    fn state(&self) -> tree::State {
        tree::State::new(FlexPaintOrderState {
            #[cfg(feature = "wgpu")]
            divider_visual_hash: self.compute_divider_visual_hash(),
            #[cfg(feature = "wgpu")]
            surface_visual_hash: self.surface_visual_hash,
            ..FlexPaintOrderState::default()
        })
    }

    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.children);
        let flags = crate::iss_box::SubtreeFlags::aggregate_children(&tree.children);
        let st = tree.state.downcast_mut::<FlexPaintOrderState>();
        st.subtree_flags = flags;
        #[cfg(feature = "wgpu")]
        {
            st.divider_visual_hash = self.compute_divider_visual_hash();
            st.surface_visual_hash = self.surface_visual_hash;
        }
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let dyn_ov = crate::container_query::take_pending_layout_override();
        let delegate_insets = crate::frame_context::FrameContext::with(|fc| {
            fc.delegate_insets.take().unwrap_or_default()
        });
        let eff_dir = dyn_ov
            .as_ref()
            .and_then(|o| o.flex_direction)
            .unwrap_or(self.direction);
        let eff_wrap = dyn_ov
            .as_ref()
            .and_then(|o| o.flex_wrap)
            .unwrap_or(self.wrap);
        let eff_gap_x = dyn_ov.as_ref().and_then(|o| o.gap_x).unwrap_or(self.gap_x);
        let eff_gap_y = dyn_ov.as_ref().and_then(|o| o.gap_y).unwrap_or(self.gap_y);
        let eff_justify = dyn_ov
            .as_ref()
            .and_then(|o| o.justify_content)
            .unwrap_or(self.justify_content);
        let eff_align_content = dyn_ov
            .as_ref()
            .and_then(|o| o.align_content)
            .unwrap_or(self.align_content);
        // CSS 2.2 Section 10.8 inline formatting context: the strut carries the row's own font
        // and `line-height`; `align-items` / `align-self` do not apply to inline-level boxes.
        let ifc_is_row = matches!(
            dyn_ov
                .as_ref()
                .and_then(|o| o.flex_direction)
                .unwrap_or(self.direction),
            FlexDirection::Row | FlexDirection::RowReverse
        );
        let ifc_strut = self
            .inline_formatting
            .filter(|_| ifc_is_row)
            .map(|ifc| {
                let fs = ifc
                    .font_size
                    .unwrap_or_else(crate::frame_context::current_inherited_font_size_px);
                let lh = crate::typography::shaper::resolve_line_height_px(ifc.line_height, fs);
                super::inline_line::LineBoxStrut::new(fs, lh)
            });
        let eff_align_items = if ifc_strut.is_some() {
            AlignItems::Start
        } else {
            dyn_ov
                .as_ref()
                .and_then(|o| o.align_items)
                .unwrap_or(self.align_items)
        };
        let eff_rtl_flipped = dyn_ov
            .as_ref()
            .map_or(self.already_rtl_flipped, |o| o.rtl_flipped);

        let is_row = matches!(eff_dir, FlexDirection::Row | FlexDirection::RowReverse);
        let tls_rtl = crate::selector_ctx::is_current_direction_rtl()
            || dyn_ov.as_ref().is_some_and(|o| o.resolved_rtl);
        let row_rtl_flip = is_row && tls_rtl && !eff_rtl_flipped;
        let col_rtl_cross = !is_row && (tls_rtl || eff_rtl_flipped);
        let main_reverse =
            matches!(eff_dir, FlexDirection::RowReverse | FlexDirection::ColReverse) ^ row_rtl_flip;
        let eff_space_main = if let Some(ref ov) = dyn_ov {
            if is_row {
                ov.space_x.unwrap_or(0.0).max(0.0)
            } else {
                ov.space_y.unwrap_or(0.0).max(0.0)
            }
        } else {
            self.space_main
        };
        let eff_space_reverse = if let Some(ref ov) = dyn_ov {
            if is_row {
                ov.space_x_reverse
            } else {
                ov.space_y_reverse
            }
        } else {
            self.space_reverse
        };
        let n = self.children.len();
        let direct_ops = take_pending_direct_ops();
        let peer_snaps = collect_preceding_peers_flat(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(is_selector_tree);

        let (probe_mode, in_throwaway_probe) = crate::frame_context::FrameContext::with(|fc| {
            (
                fc.layout_probe_mode.get(),
                fc.throwaway_probe_depth.get() > 0,
            )
        });
        let (eff_w_spec, eff_h_spec) = match probe_mode {
            crate::frame_context::LayoutProbeMode::FlexContentMinMain { is_row: true }
            | crate::frame_context::LayoutProbeMode::MinContentWidth => {
                (Length::Shrink, self.height)
            }
            crate::frame_context::LayoutProbeMode::FlexContentMinMain { is_row: false } => {
                (self.width, Length::Shrink)
            }
            crate::frame_context::LayoutProbeMode::Normal => (self.width, self.height),
        };
        let _inner_probe_guard = match probe_mode {
            crate::frame_context::LayoutProbeMode::FlexContentMinMain { is_row: false } => Some(
                crate::frame_context::LayoutProbeGuard::enter(
                    crate::frame_context::LayoutProbeMode::Normal,
                ),
            ),
            _ => None,
        };

        let (min_main, max_main, min_cross, max_cross, main_len_spec, cross_len_spec) = if is_row {
            (
                limits.min().width,
                limits.max().width,
                limits.min().height,
                limits.max().height,
                eff_w_spec,
                eff_h_spec,
            )
        } else {
            (
                limits.min().height,
                limits.max().height,
                limits.min().width,
                limits.max().width,
                eff_h_spec,
                eff_w_spec,
            )
        };

        if n == 0 {
            let st = tree.state.downcast_mut::<FlexPaintOrderState>();
            st.ordered_indices.clear();
            st.sr_only_indices.clear();
            st.is_identity_order = true;
            st.subtree_flags = crate::iss_box::SubtreeFlags::populated_empty();
            st.divider_rects.clear();
            let rw = if eff_w_spec.is_fill() && !limits.max().width.is_finite() {
                Length::Shrink
            } else {
                eff_w_spec
            };
            let rh = if eff_h_spec.is_fill() && !limits.max().height.is_finite() {
                Length::Shrink
            } else {
                eff_h_spec
            };
            let resolved = limits.resolve(rw, rh, Size::ZERO);
            return layout::Node::new(resolved);
        }

        let gap_main = if is_row { eff_gap_x } else { eff_gap_y };
        let gap_cross = if is_row { eff_gap_y } else { eff_gap_x };

        let scroll_cross_h =
            crate::frame_context::FrameContext::with(|fc| fc.scroll_flex_cross_h.take());
        let tight_main = max_main.is_finite() && (max_main - min_main).abs() < 1e-3 && max_main > 0.0;
        let tight_cross =
            max_cross.is_finite() && (max_cross - min_cross).abs() < 1e-3 && max_cross > 0.0;
        let orig_definite_main =
            max_main.is_finite() && (!matches!(main_len_spec, Length::Shrink) || tight_main);
        let scroll_shrunk_main = if !is_row && !orig_definite_main {
            scroll_cross_h.filter(|&h| h.is_finite() && h > 0.0)
        } else {
            None
        };
        let definite_main = orig_definite_main || scroll_shrunk_main.is_some();
        let definite_cross =
            max_cross.is_finite() && (!matches!(cross_len_spec, Length::Shrink) || tight_cross);
        let avail_main = if max_main.is_finite() {
            max_main
        } else {
            scroll_shrunk_main.unwrap_or(f32::INFINITY)
        };
        let avail_cross = if max_cross.is_finite() {
            max_cross
        } else {
            f32::INFINITY
        };

        // 1. Read child metadata and compute stable visual order (`order-*`),
        // skipping children dynamically hidden under `@container` / selector queries
        // and treating `sr-only` children (`position: absolute; 1x1`) as out-of-flow.
        let mut hidden_mask = vec![false; n];
        if need_sel || crate::selector_ctx::has_active_inherited_ops() {
            let probe_limits = layout::Limits::new(Size::ZERO, limits.max());
            for (i, slot) in hidden_mask.iter_mut().enumerate() {
                if crate::selector_ctx::is_selector_tree_may_hide(&tree.children[i]) {
                    let _sel_guard = ChildSelectorGuard::enter(
                        ChildPosition::new(i, n),
                        &direct_ops,
                        peer_snaps.as_ref().map(|p| (p, i)),
                    );
                    let _ = self.children[i].as_widget_mut().layout(
                        &mut tree.children[i],
                        renderer,
                        &probe_limits,
                    );
                    if crate::selector_ctx::is_selector_tree_hidden(&tree.children[i]) {
                        *slot = true;
                    }
                }
            }
        }
        let sr_only_mask: Vec<bool> = (0..n)
            .map(|i| !hidden_mask[i] && crate::iss_box::is_sr_only_tree(&tree.children[i]))
            .collect();
        let abs_mask: Vec<bool> = (0..n)
            .map(|i| {
                !hidden_mask[i]
                    && !sr_only_mask[i]
                    && crate::iss_box::read_iss_item_meta(&tree.children[i])
                        .is_some_and(|m| m.is_absolute)
            })
            .collect();
        let mut metas: Vec<FlexGridItemMeta> = self
            .children
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let mut m = read_flex_child_meta(c, &tree.children[i], is_row);
                if ifc_strut.is_some() {
                    m.align_self = None;
                }
                m
            })
            .collect();

        // In-flow flex items ordered stably by `order-*` (excludes hidden, sr-only, and
        // out-of-flow `position: absolute | fixed` children per CSS Flexbox Section 4.1).
        let mut ordered: Vec<usize> = (0..n)
            .filter(|&i| !hidden_mask[i] && !sr_only_mask[i] && !abs_mask[i])
            .collect();
        ordered.sort_by_key(|&i| metas[i].order);

        // Canonical CSS 2.2 Appendix E paint order across all visible children (in-flow + abs).
        let mut paint_candidates: Vec<usize> = Vec::with_capacity(n);
        let mut in_flow_iter = ordered.iter().copied().peekable();
        for i in 0..n {
            if hidden_mask[i] || sr_only_mask[i] {
                continue;
            }
            if abs_mask[i] {
                paint_candidates.push(i);
            } else if let Some(nxt) = in_flow_iter.next() {
                paint_candidates.push(nxt);
            }
        }
        paint_candidates.extend(in_flow_iter);
        let paint_order = compute_appendix_e_paint_order(&paint_candidates, &tree.children, true);
        let is_identity_order = paint_order.len() == n
            && paint_order.iter().enumerate().all(|(pos, &idx)| pos == idx);
        let needs_layered_paint = paint_order.iter().any(|&idx| {
            crate::iss_box::read_iss_item_meta(&tree.children[idx])
                .is_some_and(|m| m.has_position || m.z_explicit)
        });
        if !in_throwaway_probe {
            let st = tree.state.downcast_mut::<FlexPaintOrderState>();
            st.is_identity_order = is_identity_order;
            st.needs_layered_paint = needs_layered_paint;
            st.sr_only_indices.clear();
            for (i, &is_sr) in sr_only_mask.iter().enumerate() {
                if is_sr {
                    st.sr_only_indices.push(i);
                }
            }
            if is_identity_order {
                st.ordered_indices.clear();
            } else {
                st.ordered_indices = paint_order;
            }
        }

        let u_pad = delegate_insets.user_pad;
        let pad_h = u_pad.left + u_pad.right;
        let pad_v = u_pad.top + u_pad.bottom;

        if ordered.is_empty() {
            if !in_throwaway_probe {
                tree.state
                    .downcast_mut::<FlexPaintOrderState>()
                    .divider_rects
                    .clear();
            }
            let rw = if eff_w_spec.is_fill() && !limits.max().width.is_finite() {
                Length::Shrink
            } else {
                eff_w_spec
            };
            let rh = if eff_h_spec.is_fill() && !limits.max().height.is_finite() {
                Length::Shrink
            } else {
                eff_h_spec
            };
            let resolved = limits.resolve(rw, rh, Size::ZERO);
            let self_cb = Size::new(
                (resolved.width + pad_h).max(0.0),
                (resolved.height + pad_v).max(0.0),
            );
            let (abs_cb_size, abs_off) = if delegate_insets.host_is_abs_cb {
                (self_cb, Point::new(-u_pad.left, -u_pad.top))
            } else {
                let anc_cb = crate::frame_context::FrameContext::with(|fc| {
                    fc.layout_cb_stack.borrow().last().copied()
                });
                (anc_cb.unwrap_or(self_cb), Point::ORIGIN)
            };
            let abs_limits = layout::Limits::new(abs_cb_size, abs_cb_size);
            let sr_limits = layout::Limits::new(Size::ZERO, Size::new(1.0, 1.0));
            let final_nodes = (0..n)
                .map(|i| {
                    if abs_mask[i] {
                        let _flex_guard = crate::frame_context::FlexItemLayoutGuard::enter(false);
                        let _sel_guard = need_sel.then(|| {
                            ChildSelectorGuard::enter(
                                ChildPosition::new(i, n),
                                &direct_ops,
                                peer_snaps.as_ref().map(|p| (p, i)),
                            )
                        });
                        self.children[i]
                            .as_widget_mut()
                            .layout(&mut tree.children[i], renderer, &abs_limits)
                            .move_to(abs_off)
                    } else if sr_only_mask[i] {
                        self.children[i].as_widget_mut().layout(
                            &mut tree.children[i],
                            renderer,
                            &sr_limits,
                        )
                    } else {
                        layout::Node::new(Size::ZERO)
                    }
                })
                .collect();
            let flags = crate::iss_box::SubtreeFlags::aggregate_children(&tree.children);
            tree.state
                .downcast_mut::<FlexPaintOrderState>()
                .subtree_flags = flags;
            return layout::Node::with_children(resolved, final_nodes);
        }

        // Per-child main-axis margins (`space-x/y` + `space-*-reverse`) and divider thickness
        // (`divide-x/y` + `divide-*-reverse`) following Tailwind CSS v4 `& > :not(:last-child)`.
        // Reuse pooled per-thread numeric/bool scratch Vecs to avoid per-layout heap allocations.
        let mut scratch = crate::frame_context::FlexScratchGuard::acquire();
        let scratch = &mut *scratch;
        let is_rtl_row = is_row && (tls_rtl || eff_rtl_flipped);
        let last_visible_dom_idx = (0..n)
            .rev()
            .find(|&i| !hidden_mask[i] && !sr_only_mask[i] && !abs_mask[i]);
        let pre_extra = &mut scratch.pre_extra;
        pre_extra.clear();
        pre_extra.resize(n, 0.0);
        let post_extra = &mut scratch.post_extra;
        post_extra.clear();
        post_extra.resize(n, 0.0);
        let pre_div = &mut scratch.pre_div;
        pre_div.clear();
        pre_div.resize(n, 0.0);
        let post_div = &mut scratch.post_div;
        post_div.clear();
        post_div.resize(n, 0.0);
        if ordered.len() >= 2 && (eff_space_main > 0.0 || self.divider.is_some()) {
            let space_on_phys_start = if is_row {
                eff_space_reverse ^ is_rtl_row
            } else {
                eff_space_reverse
            };
            let space_is_pre = space_on_phys_start ^ main_reverse;

            let div_info = self.divider.map(|d| {
                let div_on_phys_start = if is_row {
                    d.reverse ^ is_rtl_row
                } else {
                    d.reverse
                };
                (d.width, div_on_phys_start ^ main_reverse)
            });

            for i in 0..n {
                if !hidden_mask[i]
                    && !sr_only_mask[i]
                    && !abs_mask[i]
                    && last_visible_dom_idx.is_some_and(|last| i != last)
                {
                    if eff_space_main > 0.0 {
                        if space_is_pre {
                            pre_extra[i] += eff_space_main;
                        } else {
                            post_extra[i] += eff_space_main;
                        }
                    }
                    if let Some((dw, div_is_pre)) = div_info {
                        if div_is_pre {
                            pre_div[i] = dw;
                            pre_extra[i] += dw;
                        } else {
                            post_div[i] = dw;
                            post_extra[i] += dw;
                        }
                    }
                }
            }
        }

        // 2. Compute each item's flex base size and hypothetical main size,
        // caching probe layout nodes so unshrunk/ungrown items skip redundant Pass 2 re-layout.
        let base_main = &mut scratch.base_main;
        base_main.clear();
        base_main.resize(n, 0.0);
        let hypo_main = &mut scratch.hypo_main;
        hypo_main.clear();
        hypo_main.resize(n, 0.0);
        let item_min_main = &mut scratch.item_min_main;
        item_min_main.clear();
        item_min_main.resize(n, 0.0);
        let item_max_main = &mut scratch.item_max_main;
        item_max_main.clear();
        item_max_main.resize(n, f32::INFINITY);
        let mut probe_nodes: Vec<Option<layout::Node>> = (0..n).map(|_| None).collect();
        let mut probe_stretched_to: Vec<Option<f32>> = vec![None; n];
        let single_line_definite_cross = eff_wrap == FlexWrap::Nowrap && definite_cross;

        for &i in &ordered {
            let m = metas[i];
            let child_size = self.children[i].as_widget().size();
            let dyn_selector_child = is_selector_tree(&tree.children[i])
                || crate::iss_box::downcast_box_tree_state(
                    crate::iss_box::unwrap_transparent_scopes(&tree.children[i]),
                )
                .is_some_and(|st| st.resize_state.as_deref().and_then(|r| r.size).is_some());
            let eff_align = effective_align_items(eff_align_items, m.align_self);
            let (explicit_cross, dynamic_cross) = if is_row {
                (
                    m.has_explicit_height || matches!(child_size.height, Length::Fixed(_)),
                    m.has_dynamic_height,
                )
            } else {
                (
                    m.has_explicit_width || matches!(child_size.width, Length::Fixed(_)),
                    m.has_dynamic_width,
                )
            };
            let pre_stretch_cross = single_line_definite_cross
                && eff_align == AlignItems::Stretch
                && !explicit_cross
                && !dynamic_cross;
            let cross_min = if pre_stretch_cross { avail_cross } else { 0.0 };
            let stretch_axis = if pre_stretch_cross {
                if is_row { 2 } else { 1 }
            } else {
                0
            };
            let (min_m_opt, max_m_opt, explicit_m, fixed_m) = if is_row {
                (
                    m.min_width,
                    m.max_width,
                    m.has_explicit_width,
                    if dyn_selector_child {
                        None
                    } else {
                        match child_size.width {
                            Length::Fixed(px) => Some(px),
                            _ => None,
                        }
                    },
                )
            } else {
                (
                    m.min_height,
                    m.max_height,
                    m.has_explicit_height,
                    if dyn_selector_child {
                        None
                    } else {
                        match child_size.height {
                            Length::Fixed(px) => Some(px),
                            _ => None,
                        }
                    },
                )
            };

            let content_extra_m = if is_row {
                m.content_extra_x
            } else {
                m.content_extra_y
            };
            let imin = resolve_iss_length(min_m_opt, avail_main)
                .map(|v| (v + content_extra_m).max(0.0))
                .unwrap_or(0.0);
            let imax = resolve_iss_length(max_m_opt, avail_main)
                .map(|v| (v + content_extra_m).max(0.0))
                .unwrap_or(f32::INFINITY);
            item_min_main[i] = imin;
            item_max_main[i] = imax.max(imin);

            let min_box_m = if is_row { m.min_box_x } else { m.min_box_y };
            let base = if let Some(basis_len) = m.flex_basis {
                if let Some(resolved) = resolve_iss_length(Some(basis_len), avail_main) {
                    // CSS Flexbox L1 9.2: flex-basis uses the item's box-sizing (adding
                    // border + padding under box-sizing: content-box).
                    (resolved + content_extra_m).max(min_box_m)
                } else if let Some(fx) = fixed_m {
                    fx
                } else {
                    // `basis-auto`
                    let probe_limits = if is_row {
                        let pw = if explicit_m && avail_main.is_finite() {
                            avail_main
                        } else {
                            f32::INFINITY
                        };
                        layout::Limits::new(Size::new(0.0, cross_min), Size::new(pw, avail_cross))
                    } else {
                        let ph = if explicit_m && avail_main.is_finite() {
                            avail_main
                        } else {
                            f32::INFINITY
                        };
                        layout::Limits::new(Size::new(cross_min, 0.0), Size::new(avail_cross, ph))
                    };
                    let _flex_guard =
                        crate::frame_context::FlexItemLayoutGuard::enter_with_stretch(
                            true,
                            stretch_axis,
                        );
                    let _sel_guard = need_sel.then(|| {
                        ChildSelectorGuard::enter(
                            ChildPosition::new(i, n),
                            &direct_ops,
                            peer_snaps.as_ref().map(|p| (p, i)),
                        )
                    });
                    let probe = self.children[i].as_widget_mut().layout(
                        &mut tree.children[i],
                        renderer,
                        &probe_limits,
                    );
                    if dynamic_cross || dyn_selector_child {
                        metas[i] =
                            read_flex_child_meta(&self.children[i], &tree.children[i], is_row);
                        if ifc_strut.is_some() {
                            metas[i].align_self = None;
                        }
                    }
                    let raw_pm = if is_row {
                        probe.size().width
                    } else {
                        probe.size().height
                    };
                    let pm = if raw_pm.is_finite() {
                        raw_pm.max(0.0)
                    } else {
                        0.0
                    };
                    probe_nodes[i] = Some(probe);
                    if pre_stretch_cross {
                        probe_stretched_to[i] = Some(avail_cross);
                    }
                    pm
                }
            } else if let Some(fx) = fixed_m {
                fx
            } else {
                let probe_limits = if is_row {
                    let pw = if explicit_m && avail_main.is_finite() {
                        avail_main
                    } else {
                        f32::INFINITY
                    };
                    layout::Limits::new(Size::new(0.0, cross_min), Size::new(pw, avail_cross))
                } else {
                    let ph = if explicit_m && avail_main.is_finite() {
                        avail_main
                    } else {
                        f32::INFINITY
                    };
                    layout::Limits::new(Size::new(cross_min, 0.0), Size::new(avail_cross, ph))
                };
                let _flex_guard = crate::frame_context::FlexItemLayoutGuard::enter_with_stretch(
                    true,
                    stretch_axis,
                );
                let _sel_guard = need_sel.then(|| {
                    ChildSelectorGuard::enter(
                        ChildPosition::new(i, n),
                        &direct_ops,
                        peer_snaps.as_ref().map(|p| (p, i)),
                    )
                });
                let probe = self.children[i].as_widget_mut().layout(
                    &mut tree.children[i],
                    renderer,
                    &probe_limits,
                );
                if dynamic_cross || dyn_selector_child {
                    metas[i] = read_flex_child_meta(&self.children[i], &tree.children[i], is_row);
                    if ifc_strut.is_some() {
                        metas[i].align_self = None;
                    }
                }
                let raw_pm = if is_row {
                    probe.size().width
                } else {
                    probe.size().height
                };
                let pm = if raw_pm.is_finite() {
                    raw_pm.max(0.0)
                } else {
                    0.0
                };
                probe_nodes[i] = Some(probe);
                if pre_stretch_cross {
                    probe_stretched_to[i] = Some(avail_cross);
                }
                pm
            };

            base_main[i] = if base.is_finite() { base.max(0.0) } else { 0.0 };
            if !is_row && min_m_opt.is_none() && !explicit_m && m.flex_basis.is_none() {
                let item_clipped = crate::iss_box::downcast_box_tree_state(
                    crate::iss_box::unwrap_transparent_scopes(&tree.children[i]),
                )
                .is_some_and(|st| st.meta.is_clipped);
                if !item_clipped {
                    // CSS Flexbox Level 1 §4.5: automatic minimum main size for non-clipped
                    // `flex-col` items with `height: auto` and `min-height: auto` is their
                    // intrinsic content height (`base_main[i]`).
                    item_min_main[i] = item_min_main[i].max(base_main[i]);
                    item_max_main[i] = item_max_main[i].max(item_min_main[i]);
                }
            }
            hypo_main[i] = base_main[i].clamp(item_min_main[i], item_max_main[i]);
        }

        // 3. Collect items into flex lines (`nowrap` vs `wrap` / `wrap-reverse`).
        let mut lines: Vec<Vec<usize>> = Vec::new();
        if eff_wrap == FlexWrap::Nowrap || !avail_main.is_finite() {
            lines.push(ordered.clone());
        } else {
            let mut cur_line: Vec<usize> = Vec::new();
            let mut cur_main: f32 = 0.0;
            for &i in &ordered {
                let outer_i = hypo_main[i] + pre_extra[i] + post_extra[i];
                let add = if cur_line.is_empty() {
                    outer_i
                } else {
                    gap_main + outer_i
                };
                if !cur_line.is_empty() && cur_main + add > avail_main + 0.05 {
                    lines.push(cur_line);
                    cur_line = vec![i];
                    cur_main = outer_i;
                } else {
                    cur_line.push(i);
                    cur_main += add;
                }
            }
            if !cur_line.is_empty() {
                lines.push(cur_line);
            }
        }

        // Determine container main size.
        let max_line_hypo: f32 = lines
            .iter()
            .map(|line| {
                let sum: f32 = line
                    .iter()
                    .map(|&i| hypo_main[i] + pre_extra[i] + post_extra[i])
                    .sum();
                sum + gap_main * (line.len().saturating_sub(1) as f32)
            })
            .fold(0.0_f32, f32::max);

        let container_main = if definite_main {
            avail_main
        } else {
            max_line_hypo.clamp(min_main, max_main)
        };

        // 4. Resolve flexible lengths per line (W3C CSS Flexbox Section 9.7).
        let final_main = &mut scratch.final_main;
        final_main.clear();
        final_main.extend_from_slice(hypo_main);
        let shrunk_below_probe = &mut scratch.shrunk_below_probe;
        shrunk_below_probe.clear();
        shrunk_below_probe.resize(n, false);
        let frozen = &mut scratch.frozen;
        let target = &mut scratch.target;
        let clamped = &mut scratch.clamped;
        for line in &lines {
            let k = line.len();
            if k == 0 {
                continue;
            }
            let line_extra: f32 = line.iter().map(|&i| pre_extra[i] + post_extra[i]).sum();
            let line_gaps = gap_main * ((k - 1) as f32) + line_extra;
            let sum_hypo: f32 = line.iter().map(|&i| hypo_main[i]).sum();
            let free_space = container_main - line_gaps - sum_hypo;
            let growing = free_space > 0.0;
            let shrinking = free_space < -1e-3;

            // CSS Flexbox Level 1 Section 4.5 automatic minimum main size (`min-width: auto` /
            // `min-height: auto`) evaluated lazily ONLY when a line actually shrinks.
            if shrinking && definite_main {
                for &i in line {
                    let m = metas[i];
                    let min_m_opt = if is_row { m.min_width } else { m.min_height };
                    let s = m.flex_shrink.unwrap_or(1.0);
                    if min_m_opt.is_none() && s > 0.0 {
                        let item_clipped = crate::iss_box::downcast_box_tree_state(
                            crate::iss_box::unwrap_transparent_scopes(&tree.children[i]),
                        )
                        .is_some_and(|st| st.meta.is_clipped);
                        if !item_clipped {
                            let explicit_m = if is_row {
                                m.has_explicit_width
                                    || matches!(self.children[i].as_widget().size().width, Length::Fixed(_))
                            } else {
                                m.has_explicit_height
                                    || matches!(self.children[i].as_widget().size().height, Length::Fixed(_))
                            };
                            let probe_lim = if is_row {
                                layout::Limits::new(Size::ZERO, Size::new(f32::INFINITY, avail_cross))
                            } else {
                                layout::Limits::new(Size::ZERO, Size::new(avail_cross, f32::INFINITY))
                            };
                            let content_min = {
                                let _flex_guard =
                                    crate::frame_context::FlexItemLayoutGuard::enter(true);
                                let _g = crate::frame_context::LayoutProbeGuard::enter(
                                    crate::frame_context::LayoutProbeMode::FlexContentMinMain {
                                        is_row,
                                    },
                                );
                                // Selector-dependent styles (`first:*`, `last:*`, `nth-*`, `*:*`)
                                // must see the child's real position during the content probe.
                                let _sel_guard = need_sel.then(|| {
                                    ChildSelectorGuard::enter(
                                        ChildPosition::new(i, n),
                                        &direct_ops,
                                        peer_snaps.as_ref().map(|p| (p, i)),
                                    )
                                });
                                let pn = self.children[i].as_widget_mut().layout(
                                    &mut tree.children[i],
                                    renderer,
                                    &probe_lim,
                                );
                                let raw_min = if is_row {
                                    pn.size().width
                                } else {
                                    pn.size().height
                                };
                                if raw_min.is_finite() {
                                    raw_min.max(0.0)
                                } else {
                                    0.0
                                }
                            };
                            let specified_m = if explicit_m {
                                base_main[i]
                            } else {
                                f32::INFINITY
                            };
                            let auto_min = content_min.min(specified_m).min(item_max_main[i]);
                            if auto_min > item_min_main[i] {
                                item_min_main[i] = auto_min;
                                hypo_main[i] = base_main[i].clamp(item_min_main[i], item_max_main[i]);
                            }
                        }
                    }
                }
            }

            frozen.clear();
            frozen.resize(k, false);
            target.clear();
            target.resize(k, 0.0);
            clamped.clear();
            clamped.resize(k, 0.0);

            for (pos, &i) in line.iter().enumerate() {
                let g = metas[i].flex_grow.unwrap_or(0.0);
                let s = metas[i].flex_shrink.unwrap_or(1.0);
                let freeze_now = if growing {
                    g <= 0.0 || base_main[i] > hypo_main[i]
                } else {
                    !definite_main || s <= 0.0 || base_main[i] < hypo_main[i]
                };
                if freeze_now {
                    frozen[pos] = true;
                    target[pos] = hypo_main[i];
                } else {
                    target[pos] = base_main[i];
                }
            }

            for _ in 0..k {
                if frozen.iter().all(|&f| f) {
                    break;
                }
                let used: f32 = line
                    .iter()
                    .enumerate()
                    .map(|(pos, &i)| if frozen[pos] { target[pos] } else { base_main[i] })
                    .sum();
                let mut free = container_main - line_gaps - used;
                if !free.is_finite() {
                    for (pos, &i) in line.iter().enumerate() {
                        if !frozen[pos] {
                            target[pos] = if hypo_main[i].is_finite() {
                                hypo_main[i].max(0.0)
                            } else {
                                0.0
                            };
                            frozen[pos] = true;
                        }
                    }
                    break;
                }

                if growing {
                    let sum_grow: f32 = line
                        .iter()
                        .enumerate()
                        .filter(|&(pos, _)| !frozen[pos])
                        .map(|(_, &i)| metas[i].flex_grow.unwrap_or(0.0))
                        .sum();
                    if !sum_grow.is_finite() || sum_grow <= 0.0 || free <= 0.0 {
                        for (pos, &i) in line.iter().enumerate() {
                            if !frozen[pos] {
                                target[pos] = hypo_main[i];
                                frozen[pos] = true;
                            }
                        }
                        break;
                    }
                    if sum_grow < 1.0 {
                        let initial_free = container_main - line_gaps - sum_hypo;
                        if initial_free.is_finite() {
                            free = free.min(initial_free * sum_grow);
                        }
                    }
                    for (pos, &i) in line.iter().enumerate() {
                        if !frozen[pos] {
                            let g = metas[i].flex_grow.unwrap_or(0.0);
                            let next = base_main[i] + free * (g / sum_grow);
                            target[pos] = if next.is_finite() { next.max(0.0) } else { 0.0 };
                        }
                    }
                } else {
                    let sum_scaled: f32 = line
                        .iter()
                        .enumerate()
                        .filter(|&(pos, _)| !frozen[pos])
                        .map(|(_, &i)| {
                            let s = metas[i].flex_shrink.unwrap_or(1.0);
                            s * base_main[i]
                        })
                        .sum();
                    if !sum_scaled.is_finite() || sum_scaled <= 0.0 || free >= 0.0 {
                        for (pos, &i) in line.iter().enumerate() {
                            if !frozen[pos] {
                                target[pos] = hypo_main[i];
                                frozen[pos] = true;
                            }
                        }
                        break;
                    }
                    let sum_shrink: f32 = line
                        .iter()
                        .enumerate()
                        .filter(|&(pos, _)| !frozen[pos])
                        .map(|(_, &i)| metas[i].flex_shrink.unwrap_or(1.0))
                        .sum();
                    if sum_shrink < 1.0 {
                        let initial_free = container_main - line_gaps - sum_hypo;
                        if initial_free.is_finite() {
                            free = free.max(initial_free * sum_shrink);
                        }
                    }
                    for (pos, &i) in line.iter().enumerate() {
                        if !frozen[pos] {
                            let s = metas[i].flex_shrink.unwrap_or(1.0);
                            let scaled = s * base_main[i];
                            let next = base_main[i] + free * (scaled / sum_scaled);
                            target[pos] = if next.is_finite() { next.max(0.0) } else { 0.0 };
                        }
                    }
                }

                // Clamp violations
                let mut total_violation: f32 = 0.0;
                for (pos, &i) in line.iter().enumerate() {
                    if !frozen[pos] {
                        let c = target[pos].clamp(item_min_main[i], item_max_main[i]);
                        clamped[pos] = c;
                        total_violation += c - target[pos];
                    }
                }
                if total_violation.abs() < 1e-4 {
                    for pos in 0..k {
                        if !frozen[pos] {
                            target[pos] = clamped[pos];
                            frozen[pos] = true;
                        }
                    }
                    break;
                } else if total_violation > 0.0 {
                    for pos in 0..k {
                        if !frozen[pos] && clamped[pos] > target[pos] + 1e-4 {
                            target[pos] = clamped[pos];
                            frozen[pos] = true;
                        }
                    }
                } else {
                    for pos in 0..k {
                        if !frozen[pos] && clamped[pos] < target[pos] - 1e-4 {
                            target[pos] = clamped[pos];
                            frozen[pos] = true;
                        }
                    }
                }
            }

            for (pos, &i) in line.iter().enumerate() {
                final_main[i] = target[pos].max(0.0);
                if final_main[i] + 1e-3 < base_main[i] {
                    shrunk_below_probe[i] = true;
                }
            }
        }

        // 5. Measure each item's natural cross size at its resolved `final_main`,
        // reusing Pass 1 probe nodes whenever `final_main == base_main` (eliminates O(3^D) blowup).
        let mut nodes: Vec<Option<layout::Node>> = (0..n).map(|_| None).collect();
        let mut node_stretched_to: Vec<Option<f32>> = vec![None; n];
        let item_cross = &mut scratch.item_cross;
        item_cross.clear();
        item_cross.resize(n, 0.0);
        let item_baseline = &mut scratch.item_baseline;
        item_baseline.clear();
        item_baseline.resize(n, 0.0);

        for line in &lines {
            for &i in line {
                let m = metas[i];
                let can_reuse_probe = probe_nodes[i].is_some()
                    && !shrunk_below_probe[i]
                    && (final_main[i] - base_main[i]).abs() < 1e-3;
                let node = if can_reuse_probe {
                    node_stretched_to[i] = probe_stretched_to[i];
                    probe_nodes[i].take().expect("checked")
                } else {
                    let child_size = self.children[i].as_widget().size();
                    let eff_align = effective_align_items(eff_align_items, m.align_self);
                    let (explicit_cross, dynamic_cross) = if is_row {
                        (
                            m.has_explicit_height || matches!(child_size.height, Length::Fixed(_)),
                            m.has_dynamic_height,
                        )
                    } else {
                        (
                            m.has_explicit_width || matches!(child_size.width, Length::Fixed(_)),
                            m.has_dynamic_width,
                        )
                    };
                    let pre_stretch_cross = single_line_definite_cross
                        && eff_align == AlignItems::Stretch
                        && !explicit_cross
                        && !dynamic_cross;
                    let cross_min = if pre_stretch_cross { avail_cross } else { 0.0 };
                    let stretch_axis = if pre_stretch_cross {
                        if is_row { 2 } else { 1 }
                    } else {
                        0
                    };
                    // Give a tiny 0.25px upper slack on unshrunk auto-sized items so f32 padding
                    // subtraction inside buttons/boxes never falsely wraps single-line text labels.
                    let has_explicit_basis = m
                        .flex_basis
                        .is_some_and(|b| !matches!(b, IssLength::Auto));
                    let slack = if !shrunk_below_probe[i]
                        && !has_explicit_basis
                        && (final_main[i] - base_main[i]).abs() < 1e-3
                    {
                        0.25
                    } else {
                        0.0
                    };
                    let c_limits = if is_row {
                        layout::Limits::new(
                            Size::new(final_main[i], cross_min),
                            Size::new(final_main[i] + slack, avail_cross),
                        )
                    } else {
                        layout::Limits::new(
                            Size::new(cross_min, final_main[i]),
                            Size::new(avail_cross, final_main[i] + slack),
                        )
                    };
                    let _flex_guard =
                        crate::frame_context::FlexItemLayoutGuard::enter_with_stretch(
                            true,
                            stretch_axis,
                        );
                    let _sel_guard = need_sel.then(|| {
                        ChildSelectorGuard::enter(
                            ChildPosition::new(i, n),
                            &direct_ops,
                            peer_snaps.as_ref().map(|p| (p, i)),
                        )
                    });
                    if pre_stretch_cross {
                        node_stretched_to[i] = Some(avail_cross);
                    }
                    let laid = self.children[i]
                        .as_widget_mut()
                        .layout(&mut tree.children[i], renderer, &c_limits);
                    if dynamic_cross {
                        metas[i] =
                            read_flex_child_meta(&self.children[i], &tree.children[i], is_row);
                        if ifc_strut.is_some() {
                            metas[i].align_self = None;
                        }
                    }
                    laid
                };
                let sz = node.size();
                let cr = if is_row { sz.height } else { sz.width };
                item_cross[i] = cr;
                item_baseline[i] = m.baseline_hint.unwrap_or_else(|| {
                    if m.font_size > 0.0 {
                        crate::typography::shaper::blink_estimated_baseline_y(m.font_size, cr)
                    } else {
                        cr
                    }
                });
                nodes[i] = Some(node);
            }
        }

        // 5b. Inline formatting context: measure each inline-level box's real baseline (first
        // in-flow line box baseline, or the bottom margin edge when it has no line boxes per
        // CSS 2.2 Section 10.8.1) and align every line box against the strut.
        let mut ifc_tops: Vec<f32> = Vec::new();
        let mut ifc_line_heights: Vec<f32> = Vec::new();
        if let Some(strut) = ifc_strut {
            ifc_tops.resize(n, 0.0);
            for line in &lines {
                let mut items = Vec::with_capacity(line.len());
                for &i in line {
                    let Some(node) = nodes[i].as_ref() else {
                        items.push(super::inline_line::LineBoxItem {
                            height: 0.0,
                            baseline: 0.0,
                            align: metas[i].vertical_align,
                        });
                        continue;
                    };
                    let size = node.size();
                    let guard = crate::frame_context::FirstBaselineProbeGuard::enter();
                    let tight = layout::Limits::new(size, size);
                    let relaid = {
                        let _flex_guard =
                            crate::frame_context::FlexItemLayoutGuard::enter_with_stretch(true, 0);
                        let _sel_guard = need_sel.then(|| {
                            ChildSelectorGuard::enter(
                                ChildPosition::new(i, n),
                                &direct_ops,
                                peer_snaps.as_ref().map(|p| (p, i)),
                            )
                        });
                        self.children[i]
                            .as_widget_mut()
                            .layout(&mut tree.children[i], renderer, &tight)
                    };
                    let baseline = guard
                        .take_local_baseline()
                        .map_or(size.height, |b| super::first_leaf_y_offset(&relaid) + b);
                    drop(guard);
                    nodes[i] = Some(relaid);
                    item_baseline[i] = baseline;
                    items.push(super::inline_line::LineBoxItem {
                        height: size.height,
                        baseline,
                        align: metas[i].vertical_align,
                    });
                }
                let (line_h, tops) = super::inline_line::align_line_box(&strut, &items);
                for (&i, t) in line.iter().zip(tops) {
                    ifc_tops[i] = t;
                }
                ifc_line_heights.push(line_h);
            }
        }

        // 6. Compute line cross sizes and `align-content` line positions.
        let mut line_cross: Vec<f32> = lines
            .iter()
            .map(|line| {
                let mut max_c: f32 = 0.0;
                let mut max_asc: f32 = 0.0;
                let mut max_desc: f32 = 0.0;
                let mut has_baseline = false;
                for &i in line {
                    let eff_align = effective_align_items(eff_align_items, metas[i].align_self);
                    if eff_align == AlignItems::Baseline && is_row {
                        has_baseline = true;
                        let asc = item_baseline[i];
                        let desc = (item_cross[i] - asc).max(0.0);
                        max_asc = max_asc.max(asc);
                        max_desc = max_desc.max(desc);
                    } else {
                        max_c = max_c.max(item_cross[i]);
                    }
                }
                if has_baseline {
                    max_c.max(max_asc + max_desc)
                } else {
                    max_c
                }
            })
            .collect();
        if !ifc_line_heights.is_empty() {
            line_cross.clone_from(&ifc_line_heights);
        }

        let num_lines = lines.len();
        let total_lines_cross: f32 =
            line_cross.iter().sum::<f32>() + gap_cross * (num_lines.saturating_sub(1) as f32);

        let container_cross = if definite_cross {
            avail_cross
        } else {
            total_lines_cross.clamp(min_cross, max_cross)
        };

        // Single-line `nowrap` expands line cross to container cross; multi-line or `wrap` applies `align-content`.
        let mut line_cross_pos = vec![0.0_f32; num_lines];
        if eff_wrap == FlexWrap::Nowrap && num_lines == 1 && definite_cross {
            line_cross[0] = container_cross;
            line_cross_pos[0] = 0.0;
        } else if definite_cross {
            let free_cross = (container_cross - total_lines_cross).max(0.0);
            if matches!(eff_align_content, AlignContent::Normal | AlignContent::Stretch)
                && free_cross > 0.0
                && num_lines > 0
            {
                let add = free_cross / (num_lines as f32);
                for lc in &mut line_cross {
                    *lc += add;
                }
                let mut cur = 0.0;
                for l in 0..num_lines {
                    line_cross_pos[l] = cur;
                    cur += line_cross[l] + gap_cross;
                }
            } else {
                let (lead, between) = compute_distribution(
                    free_cross,
                    num_lines,
                    align_content_to_distribution(eff_align_content),
                );
                let mut cur = lead;
                for l in 0..num_lines {
                    line_cross_pos[l] = cur;
                    cur += line_cross[l] + gap_cross + between;
                }
            }
        } else {
            let mut cur = 0.0;
            for l in 0..num_lines {
                line_cross_pos[l] = cur;
                cur += line_cross[l] + gap_cross;
            }
        }

        if eff_wrap == FlexWrap::WrapReverse {
            for l in 0..num_lines {
                line_cross_pos[l] = (container_cross - line_cross_pos[l] - line_cross[l]).max(0.0);
            }
        }

        // 7. Re-layout stretched items and place every child at its exact (x, y).
        let mut placed: Vec<Option<layout::Node>> = (0..n).map(|_| None).collect();
        let mut divider_rects: Vec<Rectangle> = Vec::new();

        for (l_idx, line) in lines.iter().enumerate() {
            let k = line.len();
            let lc = line_cross[l_idx];
            let lpos = line_cross_pos[l_idx];

            // Compute line baseline for `items-baseline` / `self-baseline` / `vertical-align` in row flex.
            let line_max_baseline: f32 = if is_row {
                line.iter()
                    .filter(|&&i| {
                        effective_align_items(eff_align_items, metas[i].align_self)
                            == AlignItems::Baseline
                            || matches!(metas[i].vertical_align, Some(VerticalAlign::Baseline))
                    })
                    .map(|&i| item_baseline[i])
                    .fold(0.0_f32, f32::max)
            } else {
                0.0
            };

            let used_main: f32 = line
                .iter()
                .map(|&i| final_main[i] + pre_extra[i] + post_extra[i])
                .sum::<f32>()
                + gap_main * (k.saturating_sub(1) as f32);
            let free_main = (container_main - used_main).max(0.0);

            // CSS Flexbox Level 1 Section 8.1: main-axis `margin: auto` absorbs line free space
            // and takes precedence over `justify-content`.
            let (main_start_bit, main_end_bit) = if is_row {
                if main_reverse { (2u8, 8u8) } else { (8u8, 2u8) }
            } else if main_reverse {
                (4u8, 1u8)
            } else {
                (1u8, 4u8)
            };
            let main_auto_count: usize = line
                .iter()
                .map(|&i| {
                    let am = metas[i].margin_auto_mask;
                    usize::from((am & main_start_bit) != 0) + usize::from((am & main_end_bit) != 0)
                })
                .sum();
            let auto_margin_slot = if main_auto_count > 0 && free_main > 0.0 {
                free_main / (main_auto_count as f32)
            } else {
                0.0
            };
            let (lead_main, between_main) = if main_auto_count > 0 {
                (0.0, 0.0)
            } else {
                compute_distribution(free_main, k, justify_to_distribution(eff_justify))
            };

            // Precompute effective CSS line-box bottom when vertical-align items (e.g. `align-sub`)
            // extend below the nominal line cross size `lc`.
            let mut effective_lc = lc;
            if is_row && ifc_strut.is_none() {
                let base_y = if line_max_baseline > 0.0 {
                    line_max_baseline
                } else {
                    lc * 0.72
                };
                for &idx in line {
                    let m = metas[idx];
                    if let Some(va) = m.vertical_align
                        && let Some(ref nd) = nodes[idx] {
                            let h = nd.size().height;
                            let off = match va {
                                VerticalAlign::Sub => (base_y - item_baseline[idx] + 4.0).round(),
                                VerticalAlign::Baseline => (base_y - item_baseline[idx]).round().max(0.0),
                                VerticalAlign::Px(px) => (base_y - item_baseline[idx] - px).round(),
                                _ => 0.0,
                            };
                            effective_lc = effective_lc.max(off + h);
                        }
                }
            }

            let mut cur_main = lead_main;
            let mut placed_spans: Vec<(f32, f32)> = if self.divider.is_some() {
                Vec::with_capacity(k)
            } else {
                Vec::new()
            };
            let snap_lpos = lpos.round();
            let snap_lc = if lc >= 1.0 && (lc - lc.round()).abs() > 1e-3 {
                ((lpos + lc).round() - snap_lpos).max(0.0)
            } else {
                lc
            };
            for &i in line {
                let am = metas[i].margin_auto_mask;
                let auto_main_pre = if (am & main_start_bit) != 0 {
                    auto_margin_slot
                } else {
                    0.0
                };
                let auto_main_post = if (am & main_end_bit) != 0 {
                    auto_margin_slot
                } else {
                    0.0
                };
                cur_main += pre_extra[i] + auto_main_pre;
                let m = metas[i];
                let eff_align = effective_align_items(eff_align_items, m.align_self);
                let explicit_cross = if is_row {
                    m.has_explicit_height
                        || matches!(self.children[i].as_widget().size().height, Length::Fixed(_))
                } else {
                    m.has_explicit_width
                        || matches!(self.children[i].as_widget().size().width, Length::Fixed(_))
                };
                let (cross_start_bit, cross_end_bit) = if is_row { (1u8, 4u8) } else { (8u8, 2u8) };
                let auto_cross_start = (am & cross_start_bit) != 0;
                let auto_cross_end = (am & cross_end_bit) != 0;
                let has_auto_cross = auto_cross_start || auto_cross_end;

                // Edge-consistent Blink-parity integer pixel snapping (`round(start)`,
                // `round(end) - round(start)`) so adjacent flex siblings sum exactly to the
                // parent's integer inner dimension with zero 1px fractional fringes or gaps.
                let raw_main_coord = if main_reverse {
                    container_main - cur_main - final_main[i]
                } else {
                    cur_main
                };
                let is_flex_distributed = m.flex_grow.is_some_and(|g| g > 0.0)
                    || shrunk_below_probe[i]
                    || matches!(
                        m.flex_basis,
                        Some(
                            IssLength::Percent(_)
                                | IssLength::Fraction(_, _)
                                | IssLength::CalcLinear(_, _)
                        )
                    );
                let snap_start = raw_main_coord.round();
                let snap_end = (raw_main_coord + final_main[i]).round();
                let snap_main = (snap_end - snap_start).max(0.0);
                let use_snapped_main = is_flex_distributed
                    && final_main[i] >= 1.0
                    && (snap_main - final_main[i]).abs() > 1e-3;
                let commit_main = if use_snapped_main {
                    snap_main
                } else {
                    final_main[i]
                };

                let needs_stretch =
                    eff_align == AlignItems::Stretch && !explicit_cross && !has_auto_cross;
                // Stretching (`align-items: stretch`) expands items up to the snapped line cross
                // size, but must never shrink an item below its measured intrinsic cross size
                // (`snap_lc < item_cross[i]` when subpixel cross sizes round down), which would
                // otherwise force single-line text children in auto-width flex columns to wrap and
                // clip their last word.
                let target_cross = if needs_stretch {
                    snap_lc.max(item_cross[i])
                } else {
                    item_cross[i]
                };
                let already_stretched = node_stretched_to[i]
                    .is_some_and(|s| (s - target_cross).abs() < 1e-3)
                    || (item_cross[i] - target_cross).abs() < 1e-3;
                let node = if (needs_stretch && !already_stretched) || use_snapped_main {
                    let commit_limits = if is_row {
                        if needs_stretch {
                            layout::Limits::new(
                                Size::new(commit_main, target_cross),
                                Size::new(commit_main, target_cross),
                            )
                        } else {
                            layout::Limits::new(
                                Size::new(commit_main, 0.0),
                                Size::new(commit_main, lc.max(item_cross[i])),
                            )
                        }
                    } else if needs_stretch {
                        layout::Limits::new(
                            Size::new(target_cross, commit_main),
                            Size::new(target_cross, commit_main),
                        )
                    } else {
                        layout::Limits::new(
                            Size::new(0.0, commit_main),
                            Size::new(lc.max(item_cross[i]), commit_main),
                        )
                    };
                    let commit_stretch_axis = if needs_stretch {
                        if is_row { 2 } else { 1 }
                    } else {
                        0
                    };
                    let _flex_guard =
                        crate::frame_context::FlexItemLayoutGuard::enter_with_stretch(
                            true,
                            commit_stretch_axis,
                        );
                    let _sel_guard = need_sel.then(|| {
                        ChildSelectorGuard::enter(
                            ChildPosition::new(i, n),
                            &direct_ops,
                            peer_snaps.as_ref().map(|p| (p, i)),
                        )
                    });
                    self.children[i].as_widget_mut().layout(
                        &mut tree.children[i],
                        renderer,
                        &commit_limits,
                    )
                } else {
                    nodes[i].take().unwrap()
                };

                let actual_cross = if is_row {
                    node.size().height
                } else {
                    node.size().width
                };

                let cross_off = if ifc_strut.is_some() {
                    ifc_tops[i].round()
                } else if has_auto_cross {
                    let free_c = (snap_lc - actual_cross).max(0.0);
                    match (auto_cross_start, auto_cross_end) {
                        (true, true) => (free_c * 0.5).round(),
                        (true, false) => free_c.round(),
                        (false, true) => 0.0,
                        (false, false) => 0.0,
                    }
                } else if let (true, Some(va)) = (is_row, m.vertical_align) {
                    let ref_fs = if m.font_size > 0.0 { m.font_size } else { 16.0 };
                    let base_y = if line_max_baseline > 0.0 {
                        line_max_baseline
                    } else {
                        effective_lc * 0.72
                    };
                    match va {
                        VerticalAlign::Top | VerticalAlign::TextTop => 0.0,
                        VerticalAlign::Middle => {
                            if line_max_baseline > 0.0 {
                                (base_y - ref_fs * 0.25 - actual_cross * 0.5).round().max(0.0)
                            } else {
                                ((effective_lc - actual_cross) * 0.5).round()
                            }
                        }
                        VerticalAlign::Bottom | VerticalAlign::TextBottom => (effective_lc - actual_cross).max(0.0),
                        VerticalAlign::Baseline => (base_y - item_baseline[i]).round().max(0.0),
                        VerticalAlign::Sub => (base_y - item_baseline[i] + 4.0).round(),
                        VerticalAlign::Super => (base_y - item_baseline[i] - 6.0).round(),
                        VerticalAlign::Px(px) => (base_y - item_baseline[i] - px).round(),
                    }
                } else {
                    let cross_rev = (eff_wrap == FlexWrap::WrapReverse) ^ col_rtl_cross;
                    match eff_align {
                        AlignItems::Start | AlignItems::Stretch => {
                            if cross_rev {
                                (snap_lc - actual_cross).max(0.0).round()
                            } else {
                                0.0
                            }
                        }
                        AlignItems::End => {
                            if cross_rev {
                                0.0
                            } else {
                                (snap_lc - actual_cross).round()
                            }
                        }
                        AlignItems::EndSafe => {
                            if cross_rev {
                                0.0
                            } else {
                                (snap_lc - actual_cross).max(0.0).round()
                            }
                        }
                        AlignItems::Center => {
                            ((snap_lc - actual_cross) * 0.5).round()
                        }
                        AlignItems::CenterSafe => {
                            ((snap_lc - actual_cross) * 0.5).max(0.0).round()
                        }
                        AlignItems::Baseline => {
                            if is_row {
                                (line_max_baseline - item_baseline[i]).round().max(0.0)
                            } else {
                                0.0
                            }
                        }
                    }
                };

                let main_coord = if use_snapped_main
                    || matches!(
                        eff_justify,
                        JustifyContent::Center
                            | JustifyContent::CenterSafe
                            | JustifyContent::End
                            | JustifyContent::EndSafe
                            | JustifyContent::Around
                            | JustifyContent::Evenly
                            | JustifyContent::Between
                    )
                {
                    snap_start
                } else {
                    raw_main_coord.round()
                };
                let cross_coord = snap_lpos + cross_off;

                let pt = if is_row {
                    Point::new(main_coord, cross_coord)
                } else {
                    Point::new(cross_coord, main_coord)
                };
                if self.divider.is_some() {
                    placed_spans.push((main_coord, main_coord + commit_main));
                }
                placed[i] = Some(node.move_to(pt));
                cur_main += final_main[i] + post_extra[i] + auto_main_post + gap_main + between_main;
            }

            if let Some(div) = self.divider {
                let dw = div.width;
                for (pos, &i) in line.iter().enumerate() {
                    if post_div[i] > 0.0 {
                        let d_main = if pos + 1 < k {
                            let (lo, hi) = if main_reverse {
                                (placed_spans[pos + 1].1, placed_spans[pos].0)
                            } else {
                                (placed_spans[pos].1, placed_spans[pos + 1].0)
                            };
                            lo + ((hi - lo - dw) * 0.5).max(0.0)
                        } else if main_reverse {
                            placed_spans[pos].0 - dw
                        } else {
                            placed_spans[pos].1
                        };
                        let rect = if is_row {
                            Rectangle {
                                x: d_main,
                                y: lpos,
                                width: dw,
                                height: lc,
                            }
                        } else {
                            Rectangle {
                                x: lpos,
                                y: d_main,
                                width: lc,
                                height: dw,
                            }
                        };
                        divider_rects.push(rect);
                    }
                    if pre_div[i] > 0.0 {
                        let d_main = if pos > 0 {
                            let (lo, hi) = if main_reverse {
                                (placed_spans[pos].1, placed_spans[pos - 1].0)
                            } else {
                                (placed_spans[pos - 1].1, placed_spans[pos].0)
                            };
                            lo + ((hi - lo - dw) * 0.5).max(0.0)
                        } else if main_reverse {
                            placed_spans[pos].1
                        } else {
                            placed_spans[pos].0 - dw
                        };
                        let rect = if is_row {
                            Rectangle {
                                x: d_main,
                                y: lpos,
                                width: dw,
                                height: lc,
                            }
                        } else {
                            Rectangle {
                                x: lpos,
                                y: d_main,
                                width: lc,
                                height: dw,
                            }
                        };
                        divider_rects.push(rect);
                    }
                }
            }
        }

        if !in_throwaway_probe {
            let st = tree.state.downcast_mut::<FlexPaintOrderState>();
            st.divider_rects = divider_rects;
            st.divider_horizontal = !is_row;
        }

        let reported_main = if scroll_shrunk_main.is_some() {
            let max_final_line: f32 = lines
                .iter()
                .map(|line| {
                    let sum: f32 = line
                        .iter()
                        .map(|&i| final_main[i] + pre_extra[i] + post_extra[i])
                        .sum();
                    sum + gap_main * (line.len().saturating_sub(1) as f32)
                })
                .fold(0.0_f32, f32::max);
            max_final_line.max(container_main)
        } else {
            container_main
        };
        let final_size = if is_row {
            Size::new(reported_main, container_cross)
        } else {
            Size::new(container_cross, reported_main)
        };
        let resolve_w = if eff_w_spec.is_fill() && !limits.max().width.is_finite() {
            Length::Shrink
        } else {
            eff_w_spec
        };
        let resolve_h = if eff_h_spec.is_fill() && !limits.max().height.is_finite() {
            Length::Shrink
        } else {
            eff_h_spec
        };
        let resolved = limits.resolve(resolve_w, resolve_h, final_size);
        let self_cb = Size::new(
            (resolved.width + pad_h).max(0.0),
            (resolved.height + pad_v).max(0.0),
        );
        let (abs_cb_size, abs_off) = if delegate_insets.host_is_abs_cb {
            (self_cb, Point::new(-u_pad.left, -u_pad.top))
        } else {
            let anc_cb = crate::frame_context::FrameContext::with(|fc| {
                fc.layout_cb_stack.borrow().last().copied()
            });
            (anc_cb.unwrap_or(self_cb), Point::ORIGIN)
        };
        let abs_limits = layout::Limits::new(abs_cb_size, abs_cb_size);
        let sr_limits = layout::Limits::new(Size::ZERO, Size::new(1.0, 1.0));
        let final_nodes: Vec<layout::Node> = placed
            .into_iter()
            .enumerate()
            .map(|(i, opt)| {
                opt.unwrap_or_else(|| {
                    if abs_mask[i] {
                        let _flex_guard = crate::frame_context::FlexItemLayoutGuard::enter(false);
                        let _sel_guard = need_sel.then(|| {
                            ChildSelectorGuard::enter(
                                ChildPosition::new(i, n),
                                &direct_ops,
                                peer_snaps.as_ref().map(|p| (p, i)),
                            )
                        });
                        self.children[i]
                            .as_widget_mut()
                            .layout(&mut tree.children[i], renderer, &abs_limits)
                            .move_to(abs_off)
                    } else if sr_only_mask[i] {
                        self.children[i].as_widget_mut().layout(
                            &mut tree.children[i],
                            renderer,
                            &sr_limits,
                        )
                    } else {
                        layout::Node::new(Size::ZERO)
                    }
                })
            })
            .collect();
        let flags = crate::iss_box::SubtreeFlags::aggregate_children(&tree.children);
        tree.state
            .downcast_mut::<FlexPaintOrderState>()
            .subtree_flags = flags;
        layout::Node::with_children(resolved, final_nodes)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let n = self.children.len();
        let direct_ops = take_pending_direct_ops();
        let peer_snaps = collect_preceding_peers_flat(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(is_selector_tree);
        operation.traverse(&mut |operation| {
            for (idx, ((child, child_tree), child_layout)) in self
                .children
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
                .enumerate()
            {
                let _sel_guard = need_sel.then(|| {
                    ChildSelectorGuard::enter(
                        ChildPosition::new(idx, n),
                        &direct_ops,
                        peer_snaps.as_ref().map(|p| (p, idx)),
                    )
                });
                child
                    .as_widget_mut()
                    .operate(child_tree, child_layout, renderer, operation);
            }
        });
        let flags = crate::iss_box::SubtreeFlags::aggregate_children(&tree.children);
        tree.state
            .downcast_mut::<FlexPaintOrderState>()
            .subtree_flags = flags;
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
        let n = self.children.len();
        let direct_ops = take_pending_direct_ops();
        let peer_snaps = collect_preceding_peers_flat(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(is_selector_tree);
        let is_identity = tree
            .state
            .downcast_ref::<FlexPaintOrderState>()
            .is_identity_order;
        let layout_len = layout.children().len();
        if is_identity {
            let count = n.min(tree.children.len()).min(layout_len);
            for idx in (0..count).rev() {
                let _sel_guard = need_sel.then(|| {
                    ChildSelectorGuard::enter(
                        ChildPosition::new(idx, n),
                        &direct_ops,
                        peer_snaps.as_ref().map(|p| (p, idx)),
                    )
                });
                self.children[idx].as_widget_mut().update(
                    &mut tree.children[idx],
                    event,
                    layout.child(idx),
                    cursor,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
            }
            let flags = crate::iss_box::SubtreeFlags::aggregate_children(&tree.children);
            tree.state
                .downcast_mut::<FlexPaintOrderState>()
                .subtree_flags = flags;
            return;
        }
        let (order, sr_only) = {
            let st = tree.state.downcast_ref::<FlexPaintOrderState>();
            (st.ordered_indices.clone(), st.sr_only_indices.clone())
        };
        for &idx in order.iter().rev() {
            if idx < n && idx < tree.children.len() && idx < layout_len {
                let _sel_guard = need_sel.then(|| {
                    ChildSelectorGuard::enter(
                        ChildPosition::new(idx, n),
                        &direct_ops,
                        peer_snaps.as_ref().map(|p| (p, idx)),
                    )
                });
                self.children[idx].as_widget_mut().update(
                    &mut tree.children[idx],
                    event,
                    layout.child(idx),
                    cursor,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
            }
        }
        // Keep `sr-only` children reachable in `update()` for keyboard/focus events (e.g. `sr-only focus:not-sr-only`).
        for &idx in sr_only.iter().rev() {
            if idx < n && idx < tree.children.len() && idx < layout_len {
                let _sel_guard = need_sel.then(|| {
                    ChildSelectorGuard::enter(
                        ChildPosition::new(idx, n),
                        &direct_ops,
                        peer_snaps.as_ref().map(|p| (p, idx)),
                    )
                });
                self.children[idx].as_widget_mut().update(
                    &mut tree.children[idx],
                    event,
                    layout.child(idx),
                    cursor,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
            }
        }
        let flags = crate::iss_box::SubtreeFlags::aggregate_children(&tree.children);
        tree.state
            .downcast_mut::<FlexPaintOrderState>()
            .subtree_flags = flags;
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
        let st = tree.state.downcast_ref::<FlexPaintOrderState>();
        let clip_active = has_active_rounded_clip();
        let n = self.children.len();
        let direct_ops = take_pending_direct_ops();
        let peer_snaps = collect_preceding_peers_flat(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(is_selector_tree);
        let draw_one = |idx: usize, child_layout: Layout<'_>, renderer: &mut Renderer| {
            let _sel_guard = need_sel.then(|| {
                ChildSelectorGuard::enter(
                    ChildPosition::new(idx, n),
                    &direct_ops,
                    peer_snaps.as_ref().map(|p| (p, idx)),
                )
            });
            let _r = if clip_active {
                Some(ChildClampRadiusGuard::set_for_bounds(child_layout.bounds()))
            } else {
                None
            };
            self.children[idx].as_widget().draw(
                &tree.children[idx],
                renderer,
                theme,
                style,
                child_layout,
                cursor,
                viewport,
            );
        };
        if st.is_identity_order {
            let mut drawn = false;
            for (idx, child_layout) in layout.children().enumerate() {
                if idx >= self.children.len() {
                    break;
                }
                if st.needs_layered_paint && drawn {
                    #[cfg(feature = "wgpu")]
                    let _bclip = crate::gpu::GpuBackdropClipGuard::push(*viewport);
                    #[cfg(feature = "tiny-skia")]
                    let _sbclip = crate::effects::SkiaBackdropClipGuard::push(*viewport);
                    renderer.with_layer(*viewport, |r| draw_one(idx, child_layout, r));
                } else {
                    draw_one(idx, child_layout, renderer);
                }
                drawn = true;
            }
        } else {
            let layout_len = layout.children().len();
            let mut drawn = false;
            for &idx in &st.ordered_indices {
                if idx < self.children.len() && idx < layout_len {
                    let child_layout = layout.child(idx);
                    if st.needs_layered_paint && drawn {
                        #[cfg(feature = "wgpu")]
                        let _bclip = crate::gpu::GpuBackdropClipGuard::push(*viewport);
                        #[cfg(feature = "tiny-skia")]
                        let _sbclip = crate::effects::SkiaBackdropClipGuard::push(*viewport);
                        renderer.with_layer(*viewport, |r| draw_one(idx, child_layout, r));
                    } else {
                        draw_one(idx, child_layout, renderer);
                    }
                    drawn = true;
                }
            }
        }
        if let Some(div) = self.divider
            && !st.divider_rects.is_empty() {
                let origin = layout.bounds().position();
                let inh_op = crate::effects::current_inherited_fallback_opacity();
                for &r in &st.divider_rects {
                    let screen_rect = Rectangle {
                        x: origin.x + r.x,
                        y: origin.y + r.y,
                        width: r.width,
                        height: r.height,
                    };
                    crate::borders::draw_divider_rect(
                        renderer,
                        screen_rect,
                        div.width,
                        st.divider_horizontal,
                        div.color,
                        style.text_color,
                        inh_op,
                        div.style,
                    );
                }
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
        let st = tree.state.downcast_ref::<FlexPaintOrderState>();
        let n = self.children.len();
        let direct_ops = take_pending_direct_ops();
        let peer_snaps = collect_preceding_peers_flat(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(is_selector_tree);
        let layout_len = layout.children().len();
        if st.is_identity_order {
            let count = n.min(tree.children.len()).min(layout_len);
            for idx in (0..count).rev() {
                let _sel_guard = need_sel.then(|| {
                    ChildSelectorGuard::enter(
                        ChildPosition::new(idx, n),
                        &direct_ops,
                        peer_snaps.as_ref().map(|p| (p, idx)),
                    )
                });
                let inter = self.children[idx].as_widget().mouse_interaction(
                    &tree.children[idx],
                    layout.child(idx),
                    cursor,
                    viewport,
                    renderer,
                );
                if inter != mouse::Interaction::None {
                    return inter;
                }
            }
            return mouse::Interaction::None;
        }
        for &idx in st.ordered_indices.iter().rev() {
            if idx < n && idx < tree.children.len() && idx < layout_len {
                let _sel_guard = need_sel.then(|| {
                    ChildSelectorGuard::enter(
                        ChildPosition::new(idx, n),
                        &direct_ops,
                        peer_snaps.as_ref().map(|p| (p, idx)),
                    )
                });
                let inter = self.children[idx].as_widget().mouse_interaction(
                    &tree.children[idx],
                    layout.child(idx),
                    cursor,
                    viewport,
                    renderer,
                );
                if inter != mouse::Interaction::None {
                    return inter;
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
        let n = self.children.len();
        let direct_ops = take_pending_direct_ops();
        let peer_snaps = collect_preceding_peers_flat(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(is_selector_tree);
        if !need_sel {
            return overlay::from_children(
                &mut self.children,
                tree,
                layout,
                renderer,
                viewport,
                translation,
            );
        }
        let overlays: Vec<overlay::Element<'b, Message, Theme, Renderer>> = self
            .children
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
            .enumerate()
            .filter_map(|(idx, ((child, child_tree), child_layout))| {
                let _sel_guard = ChildSelectorGuard::enter(
                    ChildPosition::new(idx, n),
                    &direct_ops,
                    peer_snaps.as_ref().map(|p| (p, idx)),
                );
                child.as_widget_mut().overlay(
                    child_tree,
                    child_layout,
                    renderer,
                    viewport,
                    translation,
                )
            })
            .collect();
        if overlays.is_empty() {
            None
        } else {
            Some(overlay::Group::with_children(overlays).overlay())
        }
    }
}

impl<'a, Message, Theme, Renderer> From<IssFlex<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(flex: IssFlex<'a, Message, Theme, Renderer>) -> Self {
        Element::new(flex)
    }
}
