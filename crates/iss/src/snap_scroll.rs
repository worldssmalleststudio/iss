//! Runtime CSS Scroll Snap (`#173 scroll-margin`, `#175 scroll-snap-align`,
//! `#176 scroll-snap-stop`, `#177 scroll-snap-type`), Smooth Scroll (`#169 scroll-behavior`),
//! and ambient scroll-offset tracking for `position: sticky` and `position: fixed` (`#16`).

use iced::time::Instant;

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::operation;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::{Id, Operation};
use iced::advanced::{Clipboard, Shell, Widget};
use iced::widget::scrollable::AbsoluteOffset;
use iced::{mouse, window, Background, Color, Element, Event, Length, Rectangle, Size, Vector};

use iss_core::{
    AuthoredCorners, ScrollBehavior, ScrollSnapAlign, ScrollSnapStop, ScrollSnapStrictness,
    ScrollSnapType, ScrollbarWidth, StyleRef, TouchAction,
};

use crate::iss_box::read_iss_item_meta;

// ============================================================================
// Ambient Scroll Context Stack (for `position: sticky` & `position: fixed`)
// ============================================================================

/// Active scroll container geometry and offset pushed during `draw`, `update`, and
/// `mouse_interaction` so `sticky` and `fixed` descendants can compute exact offsets.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ScrollContext {
    pub(crate) viewport: Rectangle,
    pub(crate) content_bounds: Rectangle,
    pub(crate) scroll_offset: Vector,
}

/// Returns the innermost active [`ScrollContext`], if currently inside a scroll container.
#[inline]
pub(crate) fn current_scroll_context() -> Option<ScrollContext> {
    crate::frame_context::FrameContext::with(|ctx| ctx.scroll_ctx_stack.borrow().last().copied())
}

/// Inspects a widget subtree (up to depth 3 along single-child wrappers) for a nested
/// [`IssSnapScrollable`] state so an outer [`IssBox`] with `overflow-*` and `bg-local` /
/// `bg-fixed` can read its own live scroll offset during `draw()` with zero allocations.
pub(crate) fn find_child_scroll_context(tree: &Tree) -> Option<ScrollContext> {
    fn visit(node: &Tree, depth: usize) -> Option<ScrollContext> {
        if node.tag == tree::Tag::of::<SnapScrollState>() {
            let st = node.state.downcast_ref::<SnapScrollState>();
            return Some(ScrollContext {
                viewport: st.viewport,
                content_bounds: st.content_bounds,
                scroll_offset: st.last_offset,
            });
        }
        if depth >= 3 {
            return None;
        }
        for child in &node.children {
            if let Some(ctx) = visit(child, depth + 1) {
                return Some(ctx);
            }
        }
        None
    }
    visit(tree, 0)
}

/// RAII guard pushing a [`ScrollContext`] onto the thread-local stack.
pub(crate) struct ScrollContextGuard {
    _private: (),
}

impl ScrollContextGuard {
    #[inline]
    pub(crate) fn enter(ctx: ScrollContext) -> Self {
        crate::frame_context::FrameContext::with(|fc| fc.scroll_ctx_stack.borrow_mut().push(ctx));
        Self { _private: () }
    }
}

impl Drop for ScrollContextGuard {
    fn drop(&mut self) {
        let _ = crate::frame_context::FrameContext::try_with(|fc| {
            let _ = fc.scroll_ctx_stack.borrow_mut().pop();
        });
    }
}

// ============================================================================
// CSS Scroll Snap Target Calculation (`scroll-m-*`, `snap-always`, `mandatory`/`proximity`)
// ============================================================================

/// A single snap-aligned descendant span along a scroll axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapItem {
    pub start: f32,
    pub size: f32,
    pub align: ScrollSnapAlign,
    pub stop_always: bool,
    pub margin_start: f32,
    pub margin_end: f32,
}

/// Computes the CSS Scroll Snap target offset along one axis honoring per-item `scroll-snap-align`,
/// `scroll-margin` (`scroll-m-*`), `scroll-snap-stop: always` (`snap-always`), container
/// `scroll-padding`, and `snap-mandatory` vs `snap-proximity` strictness.
#[allow(clippy::too_many_arguments)]
pub fn compute_snap_target(
    current_offset: f32,
    gesture_start_offset: f32,
    items: &[SnapItem],
    viewport_extent: f32,
    max_offset: f32,
    scroll_pad_start: f32,
    scroll_pad_end: f32,
    strictness: ScrollSnapStrictness,
) -> f32 {
    if items.is_empty() || max_offset <= 0.0 {
        return current_offset.clamp(0.0, max_offset.max(0.0));
    }
    let snapport = (viewport_extent - scroll_pad_start - scroll_pad_end).max(0.0);
    let max_off = max_offset.max(0.0);

    let item_target = |item: &SnapItem| -> Option<f32> {
        if item.align == ScrollSnapAlign::None {
            return None;
        }
        let eff_start = item.start - item.margin_start;
        let eff_end = item.start + item.size + item.margin_end;
        let eff_size = (eff_end - eff_start).max(0.0);
        let raw = match item.align {
            ScrollSnapAlign::Start => eff_start - scroll_pad_start,
            ScrollSnapAlign::End => eff_end - (viewport_extent - scroll_pad_end),
            ScrollSnapAlign::Center => {
                eff_start + eff_size * 0.5 - (scroll_pad_start + snapport * 0.5)
            }
            ScrollSnapAlign::None => return None,
        };
        Some(raw.clamp(0.0, max_off))
    };

    // Honor `scroll-snap-stop: always` (`snap-always`): never skip past the first `snap-always`
    // target strictly between `gesture_start_offset` and `current_offset`.
    let delta = current_offset - gesture_start_offset;
    if delta > 0.5 {
        let mut first_stop: Option<f32> = None;
        for item in items {
            if !item.stop_always {
                continue;
            }
            if let Some(t) = item_target(item)
                && t > gesture_start_offset + 0.5 && t < current_offset - 0.5 {
                    first_stop = Some(match first_stop {
                        Some(prev) => prev.min(t),
                        None => t,
                    });
                }
        }
        if let Some(stop_t) = first_stop {
            return stop_t;
        }
    } else if delta < -0.5 {
        let mut first_stop: Option<f32> = None;
        for item in items {
            if !item.stop_always {
                continue;
            }
            if let Some(t) = item_target(item)
                && t < gesture_start_offset - 0.5 && t > current_offset + 0.5 {
                    first_stop = Some(match first_stop {
                        Some(prev) => prev.max(t),
                        None => t,
                    });
                }
        }
        if let Some(stop_t) = first_stop {
            return stop_t;
        }
    }

    const SNAP_DIRECTIONAL_DEADZONE: f32 = 2.0;
    let proximity = proximity_range(snapport);

    // Collect valid clamped snap targets once so directional targeting and nearest fallback stay O(N).
    let mut best_target = current_offset;
    let mut best_dist = f32::INFINITY;
    let mut nearest_start = gesture_start_offset;
    let mut nearest_start_dist = f32::INFINITY;
    for item in items {
        let Some(target) = item_target(item) else {
            continue;
        };
        let dist = (target - current_offset).abs();
        if dist < best_dist {
            best_dist = dist;
            best_target = target;
        }
        let sdist = (target - gesture_start_offset).abs();
        if sdist < nearest_start_dist {
            nearest_start_dist = sdist;
            nearest_start = target;
        }
    }

    if !best_dist.is_finite() {
        return current_offset;
    }

    // CSS Scroll Snap Level 1 directional snap targeting: when a wheel/scroll gesture moves
    // strictly beyond a small deadzone (>2px) from a snapped (or initial) position, prefer the
    // nearest snap point strictly in the scroll direction rather than snapping back to start.
    if delta.abs() > SNAP_DIRECTIONAL_DEADZONE {
        let start_snap_tol = (viewport_extent * 0.25).max(24.0);
        let snapped_at_start = nearest_start_dist <= start_snap_tol;
        let mut dir_target: Option<f32> = None;
        let mut dir_dist = f32::INFINITY;
        if delta > 0.0 {
            let lower_bound = if snapped_at_start {
                gesture_start_offset.max(nearest_start)
            } else {
                gesture_start_offset
            };
            for item in items {
                let Some(target) = item_target(item) else {
                    continue;
                };
                if target > lower_bound + 0.5 {
                    let d = (target - current_offset).abs();
                    if d < dir_dist {
                        dir_dist = d;
                        dir_target = Some(target);
                    }
                }
            }
        } else {
            let upper_bound = if snapped_at_start {
                gesture_start_offset.min(nearest_start)
            } else {
                gesture_start_offset
            };
            for item in items {
                let Some(target) = item_target(item) else {
                    continue;
                };
                if target < upper_bound - 0.5 {
                    let d = (target - current_offset).abs();
                    if d < dir_dist {
                        dir_dist = d;
                        dir_target = Some(target);
                    }
                }
            }
        }
        if let Some(dt) = dir_target {
            match strictness {
                ScrollSnapStrictness::Mandatory => return dt,
                ScrollSnapStrictness::Proximity => {
                    if dir_dist <= proximity {
                        return dt;
                    }
                }
            }
        }
    }

    match strictness {
        ScrollSnapStrictness::Mandatory => best_target,
        ScrollSnapStrictness::Proximity => {
            if best_dist <= proximity {
                best_target
            } else {
                current_offset
            }
        }
    }
}

/// `scroll-snap-type: <axis> proximity` snapping range along one axis: one third of the snapport
/// extent (the scrollport shrunk by `scroll-padding`), matching Chromium's
/// `SnapCoordinator::UpdateSnapContainerData` (`kProximityRatio = 1 / 3`).
#[inline]
pub(crate) fn proximity_range(snapport_extent: f32) -> f32 {
    snapport_extent.max(0.0) / 3.0
}

// ============================================================================
// Zero-`unsafe` O(1) Scrollable Probe / Mutator via `Operation::scrollable`
// ============================================================================

struct ScrollProbeOp {
    write_x: Option<f32>,
    write_y: Option<f32>,
    found: bool,
    bounds: Rectangle,
    content_bounds: Rectangle,
    translation: Vector,
}

impl ScrollProbeOp {
    fn read() -> Self {
        Self {
            write_x: None,
            write_y: None,
            found: false,
            bounds: Rectangle::with_size(Size::ZERO),
            content_bounds: Rectangle::with_size(Size::ZERO),
            translation: Vector::ZERO,
        }
    }

    fn write(x: Option<f32>, y: Option<f32>) -> Self {
        Self {
            write_x: x,
            write_y: y,
            found: false,
            bounds: Rectangle::with_size(Size::ZERO),
            content_bounds: Rectangle::with_size(Size::ZERO),
            translation: Vector::ZERO,
        }
    }
}

impl Operation<()> for ScrollProbeOp {
    fn traverse(&mut self, _operate: &mut dyn FnMut(&mut dyn Operation<()>)) {
        // Deliberately do not recurse past the immediate child `Scrollable` (O(1)).
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        content_bounds: Rectangle,
        translation: Vector,
        state: &mut dyn operation::Scrollable,
    ) {
        if self.found {
            return;
        }
        self.found = true;
        self.bounds = bounds;
        self.content_bounds = content_bounds;
        self.translation = translation;
        if self.write_x.is_some() || self.write_y.is_some() {
            state.scroll_to(AbsoluteOffset {
                x: self.write_x,
                y: self.write_y,
            });
            if let Some(nx) = self.write_x {
                self.translation.x = nx;
            }
            if let Some(ny) = self.write_y {
                self.translation.y = ny;
            }
        }
    }
}

// ============================================================================
// Runtime `IssSnapScrollable` Wrapper (Snap, Smooth Ease, & Sticky Context)
// ============================================================================

const SNAP_SETTLE_DEBOUNCE_MS: f32 = 100.0;
const SMOOTH_SCROLL_DURATION_MS: f32 = 220.0;
const ANIM_FIRST_FRAME_STEP_MS: f32 = 16.0;

/// Scroll-snap, smooth-scroll, and vertical scrollbar inset configuration extracted from a
/// container's [`StyleRef`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct SnapScrollConfig {
    pub(crate) snap_type: Option<ScrollSnapType>,
    pub(crate) strictness: ScrollSnapStrictness,
    pub(crate) smooth: bool,
    pub(crate) scroll_pad: [f32; 4], // [top, right, bottom, left]
    pub(crate) touch_action: TouchAction,
    pub(crate) own_corners: AuthoredCorners,
    pub(crate) scroll_x: bool,
    pub(crate) inset_vertical_rail: bool,
}

impl SnapScrollConfig {
    #[inline]
    pub(crate) fn from_style(style: &StyleRef<'_>) -> Self {
        let sp = style.scroll_padding();
        let len_px = |l: Option<iss_core::IssLength>| match l {
            Some(iss_core::IssLength::Px(px)) => px,
            _ => 0.0,
        };
        let (scroll_x, scroll_y, _) = crate::interactivity::scrollable_axes(style);
        let own_corners = if style.has_border_radius() {
            style.authored_border_radius()
        } else {
            AuthoredCorners::ZERO
        };
        let inset_vertical_rail = scroll_y && style.scrollbar_width() != Some(ScrollbarWidth::None);
        Self {
            snap_type: style.scroll_snap_type(),
            strictness: style
                .scroll_snap_strictness()
                .unwrap_or(ScrollSnapStrictness::Proximity),
            smooth: style.scroll_behavior() == Some(ScrollBehavior::Smooth),
            scroll_pad: [
                len_px(sp.top),
                len_px(sp.right),
                len_px(sp.bottom),
                len_px(sp.left),
            ],
            touch_action: {
                let ta = style.touch_action();
                if ta.is_empty() { TouchAction::AUTO } else { ta }
            },
            own_corners,
            scroll_x,
            inset_vertical_rail,
        }
    }

    #[inline]
    pub(crate) fn has_snap(&self) -> bool {
        matches!(
            self.snap_type,
            Some(ScrollSnapType::X | ScrollSnapType::Y | ScrollSnapType::Both)
        )
    }
}

#[derive(Debug, Clone, Copy)]
struct SmoothSnapAnim {
    start: Vector,
    target: Vector,
    started_at: Option<Instant>,
    time_bias_ms: f32,
    duration_ms: f32,
}

#[derive(Debug, Clone, Default)]
struct SnapScrollState {
    viewport: Rectangle,
    content_bounds: Rectangle,
    last_offset: Vector,
    gesture_start_offset: Option<Vector>,
    pending_snap: bool,
    settle_anchor: Option<Instant>,
    anim: Option<SmoothSnapAnim>,
    is_pointer_down: bool,
    touch_state: Option<Box<crate::interactivity::TouchTrackState>>,
    subtree_flags: crate::iss_box::SubtreeFlags,
    /// Set once the scroll container has been snapped after its first layout.
    initial_snap_done: bool,
}

#[inline]
pub(crate) fn read_snap_scroll_subtree_flags(tree: &Tree) -> Option<crate::iss_box::SubtreeFlags> {
    if tree.tag == tree::Tag::of::<SnapScrollState>() {
        Some(tree.state.downcast_ref::<SnapScrollState>().subtree_flags)
    } else {
        None
    }
}

#[cfg(feature = "wgpu")]
#[inline]
pub(crate) fn snap_scroll_cache_hash(tree: &Tree) -> Option<(u64, bool)> {
    if tree.tag != tree::Tag::of::<SnapScrollState>() {
        return None;
    }
    let st = tree.state.downcast_ref::<SnapScrollState>();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let sx = (st.last_offset.x * 4.0).round() as i32;
    let sy = (st.last_offset.y * 4.0).round() as i32;
    h = (h ^ (sx as u64)).wrapping_mul(0x1000_0000_01b3);
    h = (h ^ (sy as u64)).wrapping_mul(0x1000_0000_01b3);
    Some((h, st.anim.is_some() || st.pending_snap))
}

/// Lightweight wrapper around Iced [`Scrollable`] providing:
/// - Runtime CSS Scroll Snap (`snap-x`, `snap-y`, `snap-both`, `snap-mandatory`, `snap-proximity`,
///   child `snap-start`/`snap-center`/`snap-end`, `snap-always`, and `scroll-m-*`),
/// - Smooth scroll easing (`scroll-smooth`) settling cleanly to `RedrawRequest::Wait` (`0%` CPU),
/// - Ambient [`ScrollContext`] tracking for `position: sticky` and `position: fixed` descendants.
pub(crate) struct IssSnapScrollable<'a, Message, Theme, Renderer> {
    inner: Element<'a, Message, Theme, Renderer>,
    config: SnapScrollConfig,
}

impl<'a, Message, Theme, Renderer> IssSnapScrollable<'a, Message, Theme, Renderer> {
    #[inline]
    pub(crate) fn new(
        inner: Element<'a, Message, Theme, Renderer>,
        config: SnapScrollConfig,
    ) -> Self {
        Self { inner, config }
    }

    fn collect_snap_items(
        tree: &Tree,
        layout: Layout<'_>,
        content_origin: iced::Point,
        out_x: &mut Vec<SnapItem>,
        out_y: &mut Vec<SnapItem>,
        is_root: bool,
    ) {
        if !is_root && tree.tag == tree::Tag::of::<SnapScrollState>() {
            return;
        }
        // `iced::widget::Container` delegates `Tree::children()` / `tag()` directly to its inner
        // widget (0 Tree wrapper levels) while wrapping `Layout` in 1 extra `layout::Node`.
        // Unwrap transparent `Container` layout shells around multi-child containers (`IssFlex`,
        // `Column`, `Row`, `IssGrid`, `IssStack`) so `tree.children` and `layout.children()` stay
        // 1:1 aligned instead of zipping only the first child against the container layout.
        let mut layout = layout;
        if crate::iss_box::downcast_box_tree_state(tree).is_none() {
            while tree.children.len() > 1 && layout.children().count() == 1 {
                if let Some(next_l) = layout.children().next() {
                    layout = next_l;
                } else {
                    break;
                }
            }
        }
        if let Some(meta) = read_iss_item_meta(tree)
            && let Some(align) = meta.scroll_snap_align
                && align != ScrollSnapAlign::None {
                    let b = layout.bounds();
                    let stop_always = meta.scroll_snap_stop == Some(ScrollSnapStop::Always);
                    out_x.push(SnapItem {
                        start: b.x - content_origin.x,
                        size: b.width,
                        align,
                        stop_always,
                        margin_start: meta.scroll_margin[3],
                        margin_end: meta.scroll_margin[1],
                    });
                    out_y.push(SnapItem {
                        start: b.y - content_origin.y,
                        size: b.height,
                        align,
                        stop_always,
                        margin_start: meta.scroll_margin[0],
                        margin_end: meta.scroll_margin[2],
                    });
                }
        if crate::iss_box::downcast_box_tree_state(tree).is_some() {
            if let Some(surface_layout) = layout.children().next()
                && let (Some(content_tree), Some(content_layout)) =
                    (tree.children.first(), surface_layout.children().next())
                {
                    Self::collect_snap_items(
                        content_tree,
                        content_layout,
                        content_origin,
                        out_x,
                        out_y,
                        false,
                    );
                }
            return;
        }
        for (child_tree, child_layout) in tree.children.iter().zip(layout.children()) {
            Self::collect_snap_items(
                child_tree,
                child_layout,
                content_origin,
                out_x,
                out_y,
                false,
            );
        }
    }

    fn compute_snap_offset_for(
        &self,
        child_tree: &Tree,
        layout: Layout<'_>,
        current_offset: Vector,
        gesture_start: Vector,
        viewport: Rectangle,
        content_bounds: Rectangle,
    ) -> Vector {
        let mut target = current_offset;
        let snap_type = match self.config.snap_type {
            Some(t) => t,
            None => return target,
        };
        let mut items_x = Vec::new();
        let mut items_y = Vec::new();
        if let Some(content_layout) = layout.children().next() {
            let origin = content_layout.bounds().position();
            // `scroll_box_tw` and `wrap_scrollable_if_needed` wrap user content in an
            // `iced::widget::Container` (1 extra `Layout` node, 0 extra `Tree` nodes). Step into
            // the container's child layout so `inner_tree` and `inner_layout` stay 1:1 aligned.
            let inner_layout = content_layout.children().next().unwrap_or(content_layout);
            if let Some(inner_tree) = child_tree.children.first() {
                Self::collect_snap_items(
                    inner_tree,
                    inner_layout,
                    origin,
                    &mut items_x,
                    &mut items_y,
                    true,
                );
            }
        }
        let max_x = (content_bounds.width - viewport.width).max(0.0);
        let max_y = (content_bounds.height - viewport.height).max(0.0);

        if matches!(snap_type, ScrollSnapType::X | ScrollSnapType::Both) && !items_x.is_empty() {
            target.x = compute_snap_target(
                current_offset.x,
                gesture_start.x,
                &items_x,
                viewport.width,
                max_x,
                self.config.scroll_pad[3],
                self.config.scroll_pad[1],
                self.config.strictness,
            );
        }
        if matches!(snap_type, ScrollSnapType::Y | ScrollSnapType::Both) && !items_y.is_empty() {
            target.y = compute_snap_target(
                current_offset.y,
                gesture_start.y,
                &items_y,
                viewport.height,
                max_y,
                self.config.scroll_pad[0],
                self.config.scroll_pad[2],
                self.config.strictness,
            );
        }
        target
    }

    /// CSS Scroll Snap 1 Section 6.2 / Chromium `SnapAfterLayout`: a snap container must come to
    /// rest on a valid snap position as soon as it is laid out, so the initial scroll offset is
    /// the snap target nearest to the unscrolled position (honoring `scroll-padding`,
    /// `scroll-margin`, `scroll-snap-align`, and `mandatory` vs `proximity` strictness).
    fn snap_after_layout(&mut self, tree: &mut Tree, node: &layout::Node, renderer: &Renderer)
    where
        Renderer: iced::advanced::Renderer,
    {
        let view = Layout::new(node);
        let mut probe = ScrollProbeOp::read();
        self.inner
            .as_widget_mut()
            .operate(&mut tree.children[0], view, renderer, &mut probe);
        if !probe.found {
            return;
        }
        let target = self.compute_snap_offset_for(
            &tree.children[0],
            view,
            probe.translation,
            probe.translation,
            probe.bounds,
            probe.content_bounds,
        );
        let moved = (target.x - probe.translation.x).abs() > 0.01
            || (target.y - probe.translation.y).abs() > 0.01;
        if moved {
            let mut write_op = ScrollProbeOp::write(Some(target.x), Some(target.y));
            self.inner
                .as_widget_mut()
                .operate(&mut tree.children[0], view, renderer, &mut write_op);
        }
        let st = tree.state.downcast_mut::<SnapScrollState>();
        st.viewport = probe.bounds;
        st.content_bounds = probe.content_bounds;
        st.last_offset = if moved { target } else { probe.translation };
        st.initial_snap_done = true;
    }

    fn compute_snap_offset(
        &self,
        child_tree: &Tree,
        layout: Layout<'_>,
        st: &SnapScrollState,
    ) -> Vector {
        let gesture_start = st.gesture_start_offset.unwrap_or(st.last_offset);
        self.compute_snap_offset_for(
            child_tree,
            layout,
            st.last_offset,
            gesture_start,
            st.viewport,
            st.content_bounds,
        )
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssSnapScrollable<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<SnapScrollState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(SnapScrollState::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.inner)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.inner));
        let flags = crate::iss_box::SubtreeFlags::aggregate_children(&tree.children);
        tree.state.downcast_mut::<SnapScrollState>().subtree_flags = flags;
    }

    fn size(&self) -> Size<Length> {
        self.inner.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let node = self
            .inner
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        let flags = crate::iss_box::SubtreeFlags::aggregate_children(&tree.children);
        let st = tree.state.downcast_mut::<SnapScrollState>();
        st.subtree_flags = flags;
        if st.viewport.width <= 0.0 && st.viewport.height <= 0.0 {
            st.viewport = node.bounds();
        }
        if let Some(content_node) = node.children().first() {
            st.content_bounds = content_node.bounds();
        }
        // Throwaway probes (flex/grid/table intrinsic sizing) must neither scroll nor latch
        // `initial_snap_done`, otherwise the real layout pass would never perform its initial snap.
        let in_throwaway_probe =
            crate::frame_context::FrameContext::with(|fc| fc.throwaway_probe_depth.get() > 0);
        let needs_initial_snap = self.config.has_snap() && !st.initial_snap_done && !in_throwaway_probe;
        if needs_initial_snap {
            self.snap_after_layout(tree, &node, renderer);
        }
        node
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.traverse(&mut |operation| {
            self.inner
                .as_widget_mut()
                .operate(&mut tree.children[0], layout, renderer, operation);
        });
        let mut probe = ScrollProbeOp::read();
        self.inner
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, &mut probe);
        if probe.found {
            let st = tree.state.downcast_mut::<SnapScrollState>();
            st.viewport = probe.bounds;
            st.content_bounds = probe.content_bounds;
            st.last_offset = probe.translation;
        }
        let flags = crate::iss_box::SubtreeFlags::aggregate_children(&tree.children);
        tree.state.downcast_mut::<SnapScrollState>().subtree_flags = flags;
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
        let redraw_now = match event {
            Event::Window(window::Event::RedrawRequested(now)) => Some(*now),
            _ => None,
        };
        let is_wheel_lines = matches!(
            event,
            Event::Mouse(mouse::Event::WheelScrolled {
                delta: mouse::ScrollDelta::Lines { .. }
            })
        );
        let is_wheel = matches!(event, Event::Mouse(mouse::Event::WheelScrolled { .. }));

        // 0. Enforce CSS `touch-action` (`#178`) before forwarding scroll/touch gestures.
        if !self.config.touch_action.is_empty() && self.config.touch_action != TouchAction::AUTO {
            let hit = layout
                .bounds()
                .intersection(viewport)
                .unwrap_or_else(|| Rectangle::with_size(Size::ZERO));
            let is_over = cursor.is_over(hit)
                || matches!(
                    event,
                    Event::Touch(
                        iced::touch::Event::FingerPressed { position, .. }
                            | iced::touch::Event::FingerMoved { position, .. }
                    ) if hit.contains(*position)
                );
            let st = tree.state.downcast_mut::<SnapScrollState>();
            if crate::interactivity::filter_touch_action_event(
                self.config.touch_action,
                &mut st.touch_state,
                event,
                is_over,
            ) {
                shell.capture_event();
                return;
            }
        }

        let need_scroll_probe = {
            let st = tree.state.downcast_mut::<SnapScrollState>();
            match event {
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                    if cursor.is_over(layout.bounds()) {
                        st.is_pointer_down = true;
                    }
                    true
                }
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    let was = st.is_pointer_down;
                    st.is_pointer_down = false;
                    was || self.config.has_snap()
                }
                Event::Mouse(mouse::Event::WheelScrolled { .. })
                | Event::Keyboard(iced::keyboard::Event::KeyPressed { .. })
                | Event::Touch(_) => true,
                Event::Mouse(mouse::Event::CursorMoved { .. }) => st.is_pointer_down,
                Event::Window(window::Event::RedrawRequested(_)) => {
                    st.anim.is_some() || st.pending_snap
                }
                _ => false,
            }
        };

        // 1. Read live scroll geometry ONLY on scroll-relevant events (skips 2x `operate()`
        //    per scrollable container on every idle `CursorMoved` and `RedrawRequested`!).
        let prev_offset = if need_scroll_probe {
            let mut pre_probe = ScrollProbeOp::read();
            self.inner
                .as_widget_mut()
                .operate(&mut tree.children[0], layout, renderer, &mut pre_probe);
            if pre_probe.found {
                let st = tree.state.downcast_mut::<SnapScrollState>();
                st.viewport = pre_probe.bounds;
                st.content_bounds = pre_probe.content_bounds;
                st.last_offset = pre_probe.translation;
                pre_probe.translation
            } else {
                tree.state.downcast_ref::<SnapScrollState>().last_offset
            }
        } else {
            tree.state.downcast_ref::<SnapScrollState>().last_offset
        };

        let ctx = {
            let st = tree.state.downcast_ref::<SnapScrollState>();
            ScrollContext {
                viewport: if st.viewport.width > 0.0 || st.viewport.height > 0.0 {
                    st.viewport
                } else {
                    layout.bounds()
                },
                content_bounds: st.content_bounds,
                scroll_offset: st.last_offset,
            }
        };
        let _scroll_guard = ScrollContextGuard::enter(ctx);

        self.inner.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        drop(_scroll_guard);

        // 2. Probe post-event offset only on scroll-relevant events.
        let cur_offset = if need_scroll_probe {
            let mut post_probe = ScrollProbeOp::read();
            self.inner
                .as_widget_mut()
                .operate(&mut tree.children[0], layout, renderer, &mut post_probe);
            if post_probe.found {
                let st = tree.state.downcast_mut::<SnapScrollState>();
                st.viewport = post_probe.bounds;
                st.content_bounds = post_probe.content_bounds;
                st.last_offset = post_probe.translation;
                post_probe.translation
            } else {
                prev_offset
            }
        } else {
            prev_offset
        };

        let moved = (cur_offset.x - prev_offset.x).abs() > 0.01
            || (cur_offset.y - prev_offset.y).abs() > 0.01;
        let over_self = cursor.is_over(
            layout
                .bounds()
                .intersection(viewport)
                .unwrap_or_else(|| Rectangle::with_size(Size::ZERO)),
        );

        if self.config.has_snap() && is_wheel_lines && moved {
            // Discrete mouse-wheel ticks (`ScrollDelta::Lines`): avoid the raw 60px teleport ->
            // 100ms stall -> lurch triple-jitter. Restore the visual `prev_offset` immediately
            // before any draw occurs and glide in ONE continuous cubic ease-out curve directly to
            // the directional snap target (retargeting smoothly from `anim.target` on rapid ticks).
            let (viewport_rect, content_rect, in_flight) = {
                let st = tree.state.downcast_mut::<SnapScrollState>();
                (st.viewport, st.content_bounds, st.anim.take())
            };
            let max_x = (content_rect.width - viewport_rect.width).max(0.0);
            let max_y = (content_rect.height - viewport_rect.height).max(0.0);
            let raw_delta = cur_offset - prev_offset;
            let (virtual_start, virtual_cur) = if let Some(anim) = in_flight {
                let dx_anim = anim.target.x - anim.start.x;
                let dy_anim = anim.target.y - anim.start.y;
                let (sx, cx) = if raw_delta.x * dx_anim > 0.0 {
                    (anim.target.x, (anim.target.x + raw_delta.x).clamp(0.0, max_x))
                } else {
                    (prev_offset.x, cur_offset.x)
                };
                let (sy, cy) = if raw_delta.y * dy_anim > 0.0 {
                    (anim.target.y, (anim.target.y + raw_delta.y).clamp(0.0, max_y))
                } else {
                    (prev_offset.y, cur_offset.y)
                };
                (Vector::new(sx, sy), Vector::new(cx, cy))
            } else {
                (prev_offset, cur_offset)
            };

            let snap_target = self.compute_snap_offset_for(
                &tree.children[0],
                layout,
                virtual_cur,
                virtual_start,
                viewport_rect,
                content_rect,
            );
            let dist_sq = (snap_target.x - prev_offset.x).powi(2)
                + (snap_target.y - prev_offset.y).powi(2);

            if self.config.smooth && dist_sq > 0.25 {
                let mut restore_op =
                    ScrollProbeOp::write(Some(prev_offset.x), Some(prev_offset.y));
                self.inner
                    .as_widget_mut()
                    .operate(&mut tree.children[0], layout, renderer, &mut restore_op);
                let st = tree.state.downcast_mut::<SnapScrollState>();
                st.last_offset = prev_offset;
                st.pending_snap = false;
                st.settle_anchor = None;
                st.gesture_start_offset = None;
                st.anim = Some(SmoothSnapAnim {
                    start: prev_offset,
                    target: snap_target,
                    started_at: None,
                    time_bias_ms: ANIM_FIRST_FRAME_STEP_MS,
                    duration_ms: SMOOTH_SCROLL_DURATION_MS,
                });
            } else {
                let mut write_op =
                    ScrollProbeOp::write(Some(snap_target.x), Some(snap_target.y));
                self.inner
                    .as_widget_mut()
                    .operate(&mut tree.children[0], layout, renderer, &mut write_op);
                let st = tree.state.downcast_mut::<SnapScrollState>();
                st.last_offset = snap_target;
                st.pending_snap = false;
                st.settle_anchor = None;
                st.gesture_start_offset = None;
                st.anim = None;
            }
            shell.request_redraw();
        } else if self.config.has_snap() && (moved || (is_wheel && over_self && !is_wheel_lines)) {
            let st = tree.state.downcast_mut::<SnapScrollState>();
            if let Some(anim) = st.anim.take() {
                let dx_cur = cur_offset.x - prev_offset.x;
                let dy_cur = cur_offset.y - prev_offset.y;
                let dx_anim = anim.target.x - anim.start.x;
                let dy_anim = anim.target.y - anim.start.y;
                let start_x = if dx_cur * dx_anim > 0.0 {
                    anim.target.x
                } else {
                    prev_offset.x
                };
                let start_y = if dy_cur * dy_anim > 0.0 {
                    anim.target.y
                } else {
                    prev_offset.y
                };
                st.gesture_start_offset = Some(Vector::new(start_x, start_y));
            } else if st.gesture_start_offset.is_none() {
                st.gesture_start_offset = Some(prev_offset);
            }
            st.pending_snap = true;
            st.settle_anchor = None;
            shell.request_redraw();
        }

        // 3. Advance debounce settle / smooth scroll animation on `RedrawRequested(now)`,
        //    using a single timed redraw during debounce and dropping strictly to
        //    `RedrawRequest::Wait` (0% idle CPU) once settled.
        if let Some(now) = redraw_now {
            let mut apply_target: Option<Vector> = None;
            let mut need_redraw = false;
            let mut redraw_at: Option<Instant> = None;

            let (should_compute_snap, mut active_anim) = {
                let st = tree.state.downcast_mut::<SnapScrollState>();
                if st.pending_snap {
                    if st.is_pointer_down {
                        st.settle_anchor = None;
                        (false, None)
                    } else {
                        let anchor = *st.settle_anchor.get_or_insert(now);
                        let elapsed_ms =
                            now.saturating_duration_since(anchor).as_secs_f32() * 1000.0;
                        if elapsed_ms >= SNAP_SETTLE_DEBOUNCE_MS {
                            st.pending_snap = false;
                            st.settle_anchor = None;
                            (true, None)
                        } else {
                            redraw_at = Some(
                                anchor
                                    + std::time::Duration::from_millis(
                                        SNAP_SETTLE_DEBOUNCE_MS as u64,
                                    ),
                            );
                            (false, None)
                        }
                    }
                } else {
                    (false, st.anim)
                }
            };

            if should_compute_snap {
                let snap_target = {
                    let st = tree.state.downcast_ref::<SnapScrollState>();
                    self.compute_snap_offset(&tree.children[0], layout, st)
                };
                let st = tree.state.downcast_mut::<SnapScrollState>();
                let dist_sq = (snap_target.x - st.last_offset.x).powi(2)
                    + (snap_target.y - st.last_offset.y).powi(2);
                if dist_sq <= 0.25 {
                    st.gesture_start_offset = None;
                    st.anim = None;
                } else if self.config.smooth {
                    let new_anim = SmoothSnapAnim {
                        start: st.last_offset,
                        target: snap_target,
                        started_at: None,
                        time_bias_ms: ANIM_FIRST_FRAME_STEP_MS,
                        duration_ms: SMOOTH_SCROLL_DURATION_MS,
                    };
                    st.anim = Some(new_anim);
                    active_anim = Some(new_anim);
                } else {
                    apply_target = Some(snap_target);
                    st.gesture_start_offset = None;
                    st.anim = None;
                }
            }

            if let Some(mut anim) = active_anim {
                let anchor = *anim.started_at.get_or_insert(now);
                let elapsed_ms = anim.time_bias_ms
                    + now.saturating_duration_since(anchor).as_secs_f32() * 1000.0;
                let u = (elapsed_ms / anim.duration_ms.max(1.0)).clamp(0.0, 1.0);
                // Cubic ease-out `1 - (1 - u)^3`
                let e = 1.0 - (1.0 - u).powi(3);
                let mut next = Vector::new(
                    anim.start.x + (anim.target.x - anim.start.x) * e,
                    anim.start.y + (anim.target.y - anim.start.y) * e,
                );
                let finished = u >= 1.0
                    || ((anim.target.x - next.x).abs() < 0.5
                        && (anim.target.y - next.y).abs() < 0.5);
                if finished {
                    next = anim.target;
                }
                apply_target = Some(next);
                let st = tree.state.downcast_mut::<SnapScrollState>();
                if finished {
                    st.anim = None;
                    st.gesture_start_offset = None;
                } else {
                    st.anim = Some(anim);
                    need_redraw = true;
                }
            }

            if let Some(target) = apply_target {
                let mut write_op = ScrollProbeOp::write(Some(target.x), Some(target.y));
                self.inner
                    .as_widget_mut()
                    .operate(&mut tree.children[0], layout, renderer, &mut write_op);
                let st = tree.state.downcast_mut::<SnapScrollState>();
                st.last_offset = target;
            }
            if need_redraw {
                shell.request_redraw();
            } else if let Some(wake_at) = redraw_at {
                shell.request_redraw_at(wake_at);
            }
        }
        let flags = crate::iss_box::SubtreeFlags::aggregate_children(&tree.children);
        tree.state.downcast_mut::<SnapScrollState>().subtree_flags = flags;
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
        let st = tree.state.downcast_ref::<SnapScrollState>();
        let ctx = ScrollContext {
            viewport: if st.viewport.width > 0.0 || st.viewport.height > 0.0 {
                st.viewport
            } else {
                layout.bounds()
            },
            content_bounds: st.content_bounds,
            scroll_offset: st.last_offset,
        };
        let _scroll_guard = ScrollContextGuard::enter(ctx);

        let intercept_guard = (self.config.inset_vertical_rail
            && crate::decorators::current_z_pass().is_none_or(|z| z == 0))
        .then(crate::interactivity::VerticalRailInterceptGuard::enter);

        let mut z_layers = Vec::new();
        if crate::decorators::current_z_pass().is_none()
            && crate::iss_box::read_subtree_flags(&tree.children[0]).has_explicit_z()
        {
            collect_positioned_z_layers(&tree.children[0], true, &mut z_layers);
        }
        if z_layers.is_empty() {
            self.inner.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                layout,
                cursor,
                viewport,
            );
        } else {
            z_layers.push(0);
            z_layers.sort_unstable();
            z_layers.dedup();
            for z in z_layers {
                let _z_guard = crate::decorators::ZPassGuard::set(Some(z));
                self.inner.as_widget().draw(
                    &tree.children[0],
                    renderer,
                    theme,
                    style,
                    layout,
                    cursor,
                    viewport,
                );
            }
        }

        if let Some(cap) = intercept_guard.and_then(|g| g.take()) {
            let bounds = layout.bounds();
            let content_bounds = layout
                .children()
                .next()
                .map(|l| l.bounds())
                .unwrap_or(st.content_bounds);
            if !cap.is_disabled && content_bounds.height > bounds.height + 0.5
                && let Some(visible_bounds) = bounds.intersection(viewport) {
                    let own_r = self.config.own_corners.resolve(bounds.width, bounds.height);
                    let eff_r =
                        crate::decorators::effective_rounded_corners_for_bounds(bounds, own_r);
                    let top_r = eff_r.top_right();
                    let bot_r = eff_r.bottom_right();
                    let top_inset =
                        crate::interactivity::ScrollbarStyleSnapshot::vertical_rail_inset_for_corner(
                            top_r,
                            cap.width_mode,
                        );
                    let bot_inset =
                        crate::interactivity::ScrollbarStyleSnapshot::vertical_rail_inset_for_corner(
                            bot_r,
                            cap.width_mode,
                        );
                    let eff_margin = cap.bar_margin.max(
                        crate::interactivity::ScrollbarStyleSnapshot::horizontal_margin_for_corner(
                            top_r.max(bot_r),
                            cap.width_mode,
                        ),
                    );
                    let x_scrollbar_height =
                        if self.config.scroll_x && content_bounds.width > bounds.width + 0.5 {
                            cap.bar_width + cap.bar_margin
                        } else {
                            0.0
                        };
                    let avail_h = (bounds.height - x_scrollbar_height).max(0.0);
                    let max_each_inset = (avail_h * 0.25).max(0.0);
                    let top_pad = top_inset.min(max_each_inset);
                    let bot_pad = bot_inset.min(max_each_inset);
                    let rail_h = (avail_h - top_pad - bot_pad).max(0.0);
                    let rail_y = bounds.y + top_pad;
                    let rail_x = bounds.x + bounds.width - eff_margin - cap.bar_width;
                    let ratio = (bounds.height / content_bounds.height).clamp(0.0, 1.0);
                    let scroller_h = (rail_h * ratio).clamp(16.0_f32.min(rail_h), rail_h);
                    let max_scroll_y = (content_bounds.height - bounds.height).max(1.0);
                    let scroll_frac = (st.last_offset.y / max_scroll_y).clamp(0.0, 1.0);
                    let scroller_y = rail_y + scroll_frac * (rail_h - scroller_h).max(0.0);

                    let rail_bounds = Rectangle {
                        x: rail_x,
                        y: rail_y,
                        width: cap.bar_width,
                        height: rail_h,
                    };
                    let scroller_bounds = Rectangle {
                        x: rail_x,
                        y: scroller_y,
                        width: cap.bar_width,
                        height: scroller_h,
                    };

                    let rail_visible = rail_bounds.width > 0.0
                        && rail_bounds.height > 0.0
                        && (cap.rail.background.is_some()
                            || (cap.rail.border.color != Color::TRANSPARENT
                                && cap.rail.border.width > 0.0));
                    let scroller_visible = scroller_bounds.width > 0.0
                        && scroller_bounds.height > 0.0
                        && (cap.rail.scroller.background != Background::Color(Color::TRANSPARENT)
                            || (cap.rail.scroller.border.color != Color::TRANSPARENT
                                && cap.rail.scroller.border.width > 0.0));

                    if rail_visible || scroller_visible {
                        renderer.with_layer(
                            Rectangle {
                                width: (visible_bounds.width + 2.0).min(viewport.width),
                                height: (visible_bounds.height + 2.0).min(viewport.height),
                                ..visible_bounds
                            },
                            |renderer| {
                                if rail_visible {
                                    renderer.fill_quad(
                                        renderer::Quad {
                                            bounds: rail_bounds,
                                            border: cap.rail.border,
                                            ..renderer::Quad::default()
                                        },
                                        cap.rail
                                            .background
                                            .unwrap_or(Background::Color(Color::TRANSPARENT)),
                                    );
                                }
                                if scroller_visible {
                                    renderer.fill_quad(
                                        renderer::Quad {
                                            bounds: scroller_bounds,
                                            border: cap.rail.scroller.border,
                                            ..renderer::Quad::default()
                                        },
                                        cap.rail.scroller.background,
                                    );
                                }
                            },
                        );
                    }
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
        let st = tree.state.downcast_ref::<SnapScrollState>();
        let ctx = ScrollContext {
            viewport: if st.viewport.width > 0.0 || st.viewport.height > 0.0 {
                st.viewport
            } else {
                layout.bounds()
            },
            content_bounds: st.content_bounds,
            scroll_offset: st.last_offset,
        };
        let _scroll_guard = ScrollContextGuard::enter(ctx);
        self.inner.as_widget().mouse_interaction(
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
        self.inner.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

fn collect_positioned_z_layers(tree: &Tree, is_root: bool, out: &mut Vec<i16>) {
    if !is_root && tree.tag == tree::Tag::of::<SnapScrollState>() {
        return;
    }
    if !crate::iss_box::read_subtree_flags(tree).has_explicit_z() {
        return;
    }
    if let Some(meta) = read_iss_item_meta(tree) {
        if meta.has_position && meta.z_explicit && meta.z_index != 0 && !out.contains(&meta.z_index)
        {
            out.push(meta.z_index);
        }
        if meta.isolated {
            return;
        }
    }
    for child in &tree.children {
        if crate::iss_box::read_subtree_flags(child).has_explicit_z() {
            collect_positioned_z_layers(child, false, out);
        }
    }
}

impl<'a, Message, Theme, Renderer> From<IssSnapScrollable<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(w: IssSnapScrollable<'a, Message, Theme, Renderer>) -> Self {
        Element::new(w)
    }
}
