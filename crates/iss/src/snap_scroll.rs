//! Runtime CSS Scroll Snap (`#173 scroll-margin`, `#175 scroll-snap-align`,
//! `#176 scroll-snap-stop`, `#177 scroll-snap-type`), Smooth Scroll (`#169 scroll-behavior`),
//! and ambient scroll-offset tracking for `position: sticky` and `position: fixed` (`#16`).

use std::cell::RefCell;
use std::time::Instant;

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::operation;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::{Id, Operation};
use iced::advanced::{Clipboard, Shell, Widget};
use iced::widget::scrollable::AbsoluteOffset;
use iced::{mouse, window, Element, Event, Length, Rectangle, Size, Vector};

use iss_core::{
    ScrollBehavior, ScrollSnapAlign, ScrollSnapStop, ScrollSnapStrictness, ScrollSnapType,
    StyleRef, TouchAction,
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

thread_local! {
    static SCROLL_CTX_STACK: RefCell<Vec<ScrollContext>> = const { RefCell::new(Vec::new()) };
}

/// Returns the innermost active [`ScrollContext`], if currently inside a scroll container.
#[inline]
pub(crate) fn current_scroll_context() -> Option<ScrollContext> {
    SCROLL_CTX_STACK.with(|s| s.borrow().last().copied())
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
        SCROLL_CTX_STACK.with(|s| s.borrow_mut().push(ctx));
        Self { _private: () }
    }
}

impl Drop for ScrollContextGuard {
    fn drop(&mut self) {
        SCROLL_CTX_STACK.with(|s| {
            let _ = s.borrow_mut().pop();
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
            if let Some(t) = item_target(item) {
                if t > gesture_start_offset + 0.5 && t < current_offset - 0.5 {
                    first_stop = Some(match first_stop {
                        Some(prev) => prev.min(t),
                        None => t,
                    });
                }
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
            if let Some(t) = item_target(item) {
                if t < gesture_start_offset - 0.5 && t > current_offset + 0.5 {
                    first_stop = Some(match first_stop {
                        Some(prev) => prev.max(t),
                        None => t,
                    });
                }
            }
        }
        if let Some(stop_t) = first_stop {
            return stop_t;
        }
    }

    let mut best_target = current_offset;
    let mut best_dist = f32::INFINITY;
    for item in items {
        let Some(target) = item_target(item) else {
            continue;
        };
        let dist = (target - current_offset).abs();
        if dist < best_dist {
            best_dist = dist;
            best_target = target;
        }
    }

    if !best_dist.is_finite() {
        return current_offset;
    }

    match strictness {
        ScrollSnapStrictness::Mandatory => best_target,
        ScrollSnapStrictness::Proximity => {
            if best_dist <= viewport_extent * 0.3 {
                best_target
            } else {
                current_offset
            }
        }
    }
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

const SNAP_SETTLE_DEBOUNCE_MS: f32 = 120.0;
const SMOOTH_SCROLL_DURATION_MS: f32 = 200.0;

/// Scroll-snap and smooth-scroll configuration extracted from a container's [`StyleRef`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct SnapScrollConfig {
    pub(crate) snap_type: Option<ScrollSnapType>,
    pub(crate) strictness: ScrollSnapStrictness,
    pub(crate) smooth: bool,
    pub(crate) scroll_pad: [f32; 4], // [top, right, bottom, left]
    pub(crate) touch_action: TouchAction,
}

impl SnapScrollConfig {
    #[inline]
    pub(crate) fn from_style(style: &StyleRef<'_>) -> Self {
        let [pt, pr, pb, pl] = style.scroll_padding();
        Self {
            snap_type: style.scroll_snap_type(),
            strictness: style
                .scroll_snap_strictness()
                .unwrap_or(ScrollSnapStrictness::Proximity),
            smooth: style.scroll_behavior() == Some(ScrollBehavior::Smooth),
            scroll_pad: [
                pt.unwrap_or(0.0),
                pr.unwrap_or(0.0),
                pb.unwrap_or(0.0),
                pl.unwrap_or(0.0),
            ],
            touch_action: style.touch_action(),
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
    started_at: Instant,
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
        if let Some(meta) = read_iss_item_meta(tree) {
            if let Some(align) = meta.scroll_snap_align {
                if align != ScrollSnapAlign::None {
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
            }
        }
        if crate::iss_box::downcast_box_tree_state(tree).is_some() {
            if let Some(surface_layout) = layout.children().next() {
                if let (Some(content_tree), Some(content_layout)) =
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

    fn compute_snap_offset(
        &self,
        child_tree: &Tree,
        layout: Layout<'_>,
        st: &SnapScrollState,
    ) -> Vector {
        let mut target = st.last_offset;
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
        let gesture_start = st.gesture_start_offset.unwrap_or(st.last_offset);
        let max_x = (st.content_bounds.width - st.viewport.width).max(0.0);
        let max_y = (st.content_bounds.height - st.viewport.height).max(0.0);

        if matches!(snap_type, ScrollSnapType::X | ScrollSnapType::Both) && !items_x.is_empty() {
            target.x = compute_snap_target(
                st.last_offset.x,
                gesture_start.x,
                &items_x,
                st.viewport.width,
                max_x,
                self.config.scroll_pad[3],
                self.config.scroll_pad[1],
                self.config.strictness,
            );
        }
        if matches!(snap_type, ScrollSnapType::Y | ScrollSnapType::Both) && !items_y.is_empty() {
            target.y = compute_snap_target(
                st.last_offset.y,
                gesture_start.y,
                &items_y,
                st.viewport.height,
                max_y,
                self.config.scroll_pad[0],
                self.config.scroll_pad[2],
                self.config.strictness,
            );
        }
        target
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
        let st = tree.state.downcast_mut::<SnapScrollState>();
        if st.viewport.width <= 0.0 && st.viewport.height <= 0.0 {
            st.viewport = node.bounds();
        }
        if let Some(content_node) = node.children().first() {
            st.content_bounds = content_node.bounds();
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
        self.inner
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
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

        if self.config.has_snap() && (moved || (is_wheel && over_self)) {
            let st = tree.state.downcast_mut::<SnapScrollState>();
            if st.gesture_start_offset.is_none() {
                st.gesture_start_offset = Some(prev_offset);
            }
            st.pending_snap = true;
            st.settle_anchor = None;
            st.anim = None;
            shell.request_redraw();
        }

        // 3. Advance debounce settle / smooth scroll animation on `RedrawRequested(now)`,
        //    dropping strictly to `RedrawRequest::Wait` (0% idle CPU) once settled.
        if let Some(now) = redraw_now {
            let mut apply_target: Option<Vector> = None;
            let mut need_redraw = false;

            let (should_compute_snap, active_anim) = {
                let st = tree.state.downcast_mut::<SnapScrollState>();
                if st.pending_snap {
                    let anchor = *st.settle_anchor.get_or_insert(now);
                    let elapsed_ms = now.saturating_duration_since(anchor).as_secs_f32() * 1000.0;
                    if elapsed_ms >= SNAP_SETTLE_DEBOUNCE_MS {
                        st.pending_snap = false;
                        st.settle_anchor = None;
                        (true, None)
                    } else {
                        need_redraw = true;
                        (false, None)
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
                    st.anim = Some(SmoothSnapAnim {
                        start: st.last_offset,
                        target: snap_target,
                        started_at: now,
                        duration_ms: SMOOTH_SCROLL_DURATION_MS,
                    });
                    need_redraw = true;
                } else {
                    apply_target = Some(snap_target);
                    st.gesture_start_offset = None;
                    st.anim = None;
                }
            } else if let Some(anim) = active_anim {
                let elapsed_ms =
                    now.saturating_duration_since(anim.started_at).as_secs_f32() * 1000.0;
                let u = (elapsed_ms / anim.duration_ms.max(1.0)).clamp(0.0, 1.0);
                // Cubic ease-out `1 - (1 - u)^3`
                let e = 1.0 - (1.0 - u).powi(3);
                let next = Vector::new(
                    anim.start.x + (anim.target.x - anim.start.x) * e,
                    anim.start.y + (anim.target.y - anim.start.y) * e,
                );
                apply_target = Some(next);
                let st = tree.state.downcast_mut::<SnapScrollState>();
                if u >= 1.0 {
                    st.anim = None;
                    st.gesture_start_offset = None;
                } else {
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

        let mut z_layers = Vec::new();
        if crate::decorators::current_z_pass().is_none() {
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
        collect_positioned_z_layers(child, false, out);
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
