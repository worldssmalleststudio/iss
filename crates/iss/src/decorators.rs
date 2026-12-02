//! Shared rendering context stacks (rounded-clip propagation, z-index stacking passes)
//! and standalone layout widgets ([`IssRoundedClip`], [`IssAlignSnap`], [`IssStack`],
//! and [`IssClipRadiusHook`]).

use std::cell::{Cell, RefCell};

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::border::Radius;
use iced::{mouse, Element, Event, Length, Padding, Point, Rectangle, Size, Vector};

use crate::iss_box::IssItemMeta;

// Active z-index paint pass for CSS stacking contexts (`isolation: isolate` vs `isolation: auto`).
thread_local! {
    static ACTIVE_Z_PASS: Cell<Option<i16>> = const { Cell::new(None) };
    static ROUNDED_CLIP_STACK: RefCell<Vec<RoundedClipRect>> = const { RefCell::new(Vec::new()) };
    static CHILD_CLAMP_RADIUS: Cell<Option<[f32; 4]>> = const { Cell::new(None) };
}

#[inline]
pub(crate) fn current_z_pass() -> Option<i16> {
    ACTIVE_Z_PASS.with(Cell::get)
}

pub(crate) struct ZPassGuard {
    prev: Option<i16>,
}

impl ZPassGuard {
    #[inline]
    pub(crate) fn set(next: Option<i16>) -> Self {
        let prev = ACTIVE_Z_PASS.with(|cell| {
            let old = cell.get();
            cell.set(next);
            old
        });
        Self { prev }
    }
}

impl Drop for ZPassGuard {
    #[inline]
    fn drop(&mut self) {
        ACTIVE_Z_PASS.with(|cell| cell.set(self.prev));
    }
}

/// Active rounded clipping ancestor pushed onto the synchronous render-thread stack
/// during [`crate::iss_box::IssBox::draw`] / [`IssRoundedClip::draw`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct RoundedClipRect {
    pub bounds: Rectangle,
    pub radius: [f32; 4],
}

pub(crate) struct RoundedClipGuard;

impl RoundedClipGuard {
    #[inline]
    pub(crate) fn push(rect: RoundedClipRect) -> Self {
        ROUNDED_CLIP_STACK.with(|stack| stack.borrow_mut().push(rect));
        Self
    }
}

impl Drop for RoundedClipGuard {
    #[inline]
    fn drop(&mut self) {
        ROUNDED_CLIP_STACK.with(|stack| {
            stack.borrow_mut().pop();
        });
    }
}

#[inline]
pub(crate) fn has_active_rounded_clip() -> bool {
    ROUNDED_CLIP_STACK.with(|stack| !stack.borrow().is_empty())
}

#[inline]
pub(crate) fn current_child_clamp_radius() -> Option<[f32; 4]> {
    CHILD_CLAMP_RADIUS.with(Cell::get)
}

pub(crate) struct ChildClampRadiusGuard {
    prev: Option<[f32; 4]>,
}

impl ChildClampRadiusGuard {
    #[inline]
    pub(crate) fn set_for_bounds(bounds: Rectangle) -> Self {
        let next = if has_active_rounded_clip() {
            let clamped = clamp_radii_to_clip_stack(bounds, [0.0; 4]);
            if clamped[0] > 0.0 || clamped[1] > 0.0 || clamped[2] > 0.0 || clamped[3] > 0.0 {
                Some(clamped)
            } else {
                None
            }
        } else {
            None
        };
        let prev = CHILD_CLAMP_RADIUS.with(|cell| {
            let old = cell.get();
            cell.set(next);
            old
        });
        Self { prev }
    }
}

impl Drop for ChildClampRadiusGuard {
    #[inline]
    fn drop(&mut self) {
        CHILD_CLAMP_RADIUS.with(|cell| cell.set(self.prev));
    }
}

/// Converts `[top_left, top_right, bottom_right, bottom_left]` into an Iced [`Radius`].
#[inline]
pub(crate) fn corners_to_radius(r: [f32; 4]) -> Radius {
    Radius {
        top_left: r[0],
        top_right: r[1],
        bottom_right: r[2],
        bottom_left: r[3],
    }
}

/// Clamps a child quad's corner radii against all enclosing `overflow-hidden` rounded ancestors
/// so flush edge children cannot poke square corners outside a parent's rounded arc.
pub(crate) fn clamp_radii_to_clip_stack(bounds: Rectangle, base: [f32; 4]) -> [f32; 4] {
    ROUNDED_CLIP_STACK.with(|stack| {
        let stack = stack.borrow();
        if stack.is_empty() {
            return base;
        }
        let mut out = base;
        for clip in stack.iter() {
            let [ctl, ctr, cbr, cbl] = clip.radius;
            let clip_r = clip.bounds.x + clip.bounds.width;
            let clip_b = clip.bounds.y + clip.bounds.height;
            let box_r = bounds.x + bounds.width;
            let box_b = bounds.y + bounds.height;

            let fits_l = bounds.x >= clip.bounds.x - 0.5;
            let fits_t = bounds.y >= clip.bounds.y - 0.5;
            let fits_r = box_r <= clip_r + 0.5;
            let fits_b = box_b <= clip_b + 0.5;

            let dx_l = (bounds.x - clip.bounds.x).max(0.0);
            let dy_t = (bounds.y - clip.bounds.y).max(0.0);
            let dx_r = (clip_r - box_r).max(0.0);
            let dy_b = (clip_b - box_b).max(0.0);

            if ctl > 0.0 && fits_l && fits_t && dx_l < ctl && dy_t < ctl {
                let inset = dx_l.max(dy_t);
                out[0] = out[0].max((ctl - inset).max(0.0));
            }
            if ctr > 0.0 && fits_r && fits_t && dx_r < ctr && dy_t < ctr {
                let inset = dx_r.max(dy_t);
                out[1] = out[1].max((ctr - inset).max(0.0));
            }
            if cbr > 0.0 && fits_r && fits_b && dx_r < cbr && dy_b < cbr {
                let inset = dx_r.max(dy_b);
                out[2] = out[2].max((cbr - inset).max(0.0));
            }
            if cbl > 0.0 && fits_l && fits_b && dx_l < cbl && dy_b < cbl {
                let inset = dx_l.max(dy_b);
                out[3] = out[3].max((cbl - inset).max(0.0));
            }
        }
        out
    })
}

/// Tree metadata for stacking context containers (`IssStack`).
#[derive(Debug, Clone, Copy)]
struct StackState {
    isolated: bool,
}

#[derive(Debug, Clone, Copy)]
struct PositionedInfo {
    z_index: i16,
    z_explicit: bool,
    is_relative: bool,
}

pub(crate) fn collect_escaping_z_layers(tree: &Tree, out: &mut Vec<i16>) {
    let item_tag = tree::Tag::of::<IssItemMeta>();
    let stack_tag = tree::Tag::of::<StackState>();
    if tree.tag == item_tag {
        let meta = *tree.state.downcast_ref::<IssItemMeta>();
        if meta.has_position && meta.z_explicit {
            out.push(meta.z_index);
            return;
        }
        if meta.isolated {
            return;
        }
    } else if tree.tag == stack_tag {
        let st = *tree.state.downcast_ref::<StackState>();
        if st.isolated {
            return;
        }
    }
    for child in &tree.children {
        collect_escaping_z_layers(child, out);
    }
}

pub(crate) fn subtree_has_escaping_z(tree: &Tree, target_z: i16) -> bool {
    let item_tag = tree::Tag::of::<IssItemMeta>();
    let stack_tag = tree::Tag::of::<StackState>();
    if tree.tag == item_tag {
        let meta = *tree.state.downcast_ref::<IssItemMeta>();
        if meta.has_position && meta.z_explicit {
            return meta.z_index == target_z;
        }
        if meta.isolated {
            return false;
        }
    } else if tree.tag == stack_tag {
        let st = *tree.state.downcast_ref::<StackState>();
        if st.isolated {
            return false;
        }
    }
    tree.children
        .iter()
        .any(|child| subtree_has_escaping_z(child, target_z))
}

/// Standalone rounded clipping wrapper for arbitrary Iced subtrees (`overflow-hidden` + corner radii).
pub struct IssRoundedClip<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    radius: [f32; 4],
}

impl<'a, Message, Theme, Renderer> IssRoundedClip<'a, Message, Theme, Renderer> {
    pub fn new(content: impl Into<Element<'a, Message, Theme, Renderer>>, radius: [f32; 4]) -> Self {
        Self {
            content: content.into(),
            radius,
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssRoundedClip<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag { self.content.as_widget().tag() }
    fn state(&self) -> tree::State { self.content.as_widget().state() }
    fn children(&self) -> Vec<Tree> { self.content.as_widget().children() }
    fn diff(&self, tree: &mut Tree) { self.content.as_widget().diff(tree); }
    fn size(&self) -> Size<Length> { self.content.as_widget().size() }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.content.as_widget_mut().layout(tree, renderer, limits)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.content.as_widget_mut().operate(tree, layout, renderer, operation);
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
        let clip_bounds = layout
            .bounds()
            .intersection(viewport)
            .unwrap_or_else(|| Rectangle::with_size(Size::ZERO));
        self.content.as_widget_mut().update(
            tree, event, layout, cursor, renderer, clipboard, shell, &clip_bounds,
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
        let bounds = layout.bounds();
        if let Some(clip_bounds) = bounds.intersection(viewport) {
            let _guard = RoundedClipGuard::push(RoundedClipRect {
                bounds,
                radius: self.radius,
            });
            let _child_r = ChildClampRadiusGuard::set_for_bounds(bounds);
            renderer.with_layer(clip_bounds, |renderer| {
                self.content.as_widget().draw(
                    tree, renderer, theme, style, layout, cursor, &clip_bounds,
                );
            });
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
        let clip_bounds = layout
            .bounds()
            .intersection(viewport)
            .unwrap_or_else(|| Rectangle::with_size(Size::ZERO));
        self.content
            .as_widget()
            .mouse_interaction(tree, layout, cursor, &clip_bounds, renderer)
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(tree, layout, renderer, viewport, translation)
    }
}

impl<'a, Message, Theme, Renderer> From<IssRoundedClip<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(clip: IssRoundedClip<'a, Message, Theme, Renderer>) -> Self {
        Element::new(clip)
    }
}

/// Zero-layout-change hook forwarding concentric rounded clip bounds to native Iced `Container`
/// children inside `divide-*` + `overflow-hidden` + `rounded-*` stacks.
pub(crate) struct IssClipRadiusHook<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
}

impl<'a, Message, Theme, Renderer> IssClipRadiusHook<'a, Message, Theme, Renderer> {
    pub(crate) fn new(content: Element<'a, Message, Theme, Renderer>) -> Self {
        Self { content }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssClipRadiusHook<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag { self.content.as_widget().tag() }
    fn state(&self) -> tree::State { self.content.as_widget().state() }
    fn children(&self) -> Vec<Tree> { self.content.as_widget().children() }
    fn diff(&self, tree: &mut Tree) { self.content.as_widget().diff(tree); }
    fn size(&self) -> Size<Length> { self.content.as_widget().size() }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.content.as_widget_mut().layout(tree, renderer, limits)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.content.as_widget_mut().operate(tree, layout, renderer, operation);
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
        self.content.as_widget_mut().update(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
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
        let _r = ChildClampRadiusGuard::set_for_bounds(layout.bounds());
        self.content.as_widget().draw(tree, renderer, theme, style, layout, cursor, viewport);
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(tree, layout, cursor, viewport, renderer)
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(tree, layout, renderer, viewport, translation)
    }
}

impl<'a, Message, Theme, Renderer> From<IssClipRadiusHook<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(h: IssClipRadiusHook<'a, Message, Theme, Renderer>) -> Self {
        Element::new(h)
    }
}

/// Aligns its child inside available space while snapping the computed offset to integer
/// device pixels (`.round()`), used inside `button_tw` when `justify-center`/`items-center` is set.
pub(crate) struct IssAlignSnap<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    align_x: Option<iced::alignment::Horizontal>,
    align_y: Option<iced::alignment::Vertical>,
    fill_x: bool,
    fill_y: bool,
}

impl<'a, Message, Theme, Renderer> IssAlignSnap<'a, Message, Theme, Renderer> {
    pub(crate) fn new(
        content: Element<'a, Message, Theme, Renderer>,
        align_x: Option<iced::alignment::Horizontal>,
        align_y: Option<iced::alignment::Vertical>,
        fill_x: bool,
        fill_y: bool,
    ) -> Self {
        Self {
            content,
            align_x,
            align_y,
            fill_x,
            fill_y,
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssAlignSnap<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag { self.content.as_widget().tag() }
    fn state(&self) -> tree::State { self.content.as_widget().state() }
    fn children(&self) -> Vec<Tree> { self.content.as_widget().children() }
    fn diff(&self, tree: &mut Tree) { self.content.as_widget().diff(tree); }

    fn size(&self) -> Size<Length> {
        let mut s = self.content.as_widget().size();
        if self.align_x.is_some() && self.fill_x { s.width = Length::Fill; }
        if self.align_y.is_some() && self.fill_y { s.height = Length::Fill; }
        s
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let loose = limits.loose();
        let mut child_node = self.content.as_widget_mut().layout(tree, renderer, &loose);
        let child_size = child_node.size();

        let width = if self.align_x.is_some() && self.fill_x && limits.max().width.is_finite() {
            limits.max().width.max(child_size.width)
        } else {
            child_size.width.clamp(limits.min().width, limits.max().width)
        };
        let height = if self.align_y.is_some() && self.fill_y && limits.max().height.is_finite() {
            limits.max().height.max(child_size.height)
        } else {
            child_size.height.clamp(limits.min().height, limits.max().height)
        };

        let dx = match self.align_x {
            Some(iced::alignment::Horizontal::Center) => ((width - child_size.width) * 0.5).round(),
            Some(iced::alignment::Horizontal::Right) => (width - child_size.width).round(),
            _ => 0.0,
        };
        let dy = match self.align_y {
            Some(iced::alignment::Vertical::Center) => ((height - child_size.height) * 0.5).round(),
            Some(iced::alignment::Vertical::Bottom) => (height - child_size.height).round(),
            _ => 0.0,
        };

        child_node = child_node.move_to(Point::new(dx.max(0.0), dy.max(0.0)));
        layout::Node::with_children(Size::new(width, height), vec![child_node])
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.content.as_widget_mut().operate(tree, layout.children().next().unwrap(), renderer, operation);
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
        self.content.as_widget_mut().update(
            tree, event, layout.children().next().unwrap(), cursor, renderer, clipboard, shell, viewport,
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
        self.content.as_widget().draw(
            tree, renderer, theme, style, layout.children().next().unwrap(), cursor, viewport,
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
            tree, layout.children().next().unwrap(), cursor, viewport, renderer,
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
        self.content.as_widget_mut().overlay(
            tree, layout.children().next().unwrap(), renderer, viewport, translation,
        )
    }
}

impl<'a, Message, Theme, Renderer> From<IssAlignSnap<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(snap: IssAlignSnap<'a, Message, Theme, Renderer>) -> Self {
        Element::new(snap)
    }
}

/// Overlay stack container (`relative`) reading positioning & z-index metadata directly from
/// [`crate::iss_box::IssBox`]'s [`IssItemMeta`] tree state.
pub(crate) struct IssStack<'a, Message, Theme, Renderer> {
    children: Vec<Element<'a, Message, Theme, Renderer>>,
    base_padding: Padding,
    width: Length,
    height: Length,
    isolated: bool,
}

impl<'a, Message, Theme, Renderer> IssStack<'a, Message, Theme, Renderer> {
    pub(crate) fn new(
        children: Vec<Element<'a, Message, Theme, Renderer>>,
        base_padding: Padding,
        width: Length,
        height: Length,
        isolated: bool,
    ) -> Self {
        Self { children, base_padding, width, height, isolated }
    }

    fn child_pos_info(child_tree: &Tree) -> Option<PositionedInfo> {
        if child_tree.tag == tree::Tag::of::<IssItemMeta>() {
            let meta = *child_tree.state.downcast_ref::<IssItemMeta>();
            if meta.has_position {
                return Some(PositionedInfo {
                    z_index: meta.z_index,
                    z_explicit: meta.z_explicit,
                    is_relative: meta.is_relative,
                });
            }
        }
        None
    }

    fn z_sorted_indices(&self, tree: &Tree) -> Vec<usize> {
        let mut order: Vec<(i16, usize)> = self
            .children
            .iter()
            .enumerate()
            .map(|(i, _)| {
                let z = Self::child_pos_info(&tree.children[i])
                    .map(|st| st.z_index)
                    .unwrap_or(0);
                (z, i)
            })
            .collect();
        order.sort_by_key(|&(z, idx)| (z, idx));
        order.into_iter().map(|(_, idx)| idx).collect()
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssStack<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag { tree::Tag::of::<StackState>() }

    fn state(&self) -> tree::State {
        tree::State::new(StackState { isolated: self.isolated })
    }

    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.state.downcast_mut::<StackState>().isolated = self.isolated;
        tree.diff_children(&self.children);
    }

    fn size(&self) -> Size<Length> { Size::new(self.width, self.height) }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let pad_h = self.base_padding.left + self.base_padding.right;
        let pad_v = self.base_padding.top + self.base_padding.bottom;
        let base_limits = limits.loose().shrink(Size::new(pad_h, pad_v));

        let mut nodes: Vec<Option<layout::Node>> = (0..self.children.len()).map(|_| None).collect();
        let mut intrinsic_w: f32 = 0.0;
        let mut intrinsic_h: f32 = 0.0;

        for (i, child) in self.children.iter_mut().enumerate() {
            let is_out_of_flow = Self::child_pos_info(&tree.children[i])
                .map(|st| !st.is_relative)
                .unwrap_or(false);
            if !is_out_of_flow {
                let node = child
                    .as_widget_mut()
                    .layout(&mut tree.children[i], renderer, &base_limits)
                    .move_to(Point::new(self.base_padding.left, self.base_padding.top));
                intrinsic_w = intrinsic_w.max(node.size().width + pad_h);
                intrinsic_h = intrinsic_h.max(node.size().height + pad_v);
                nodes[i] = Some(node);
            }
        }

        let stack_size = limits.resolve(
            self.width,
            self.height,
            Size::new(intrinsic_w, intrinsic_h),
        );

        let overlay_limits = layout::Limits::new(stack_size, stack_size);
        for (i, child) in self.children.iter_mut().enumerate() {
            if nodes[i].is_none() {
                let node = child
                    .as_widget_mut()
                    .layout(&mut tree.children[i], renderer, &overlay_limits);
                nodes[i] = Some(node);
            }
        }

        layout::Node::with_children(
            stack_size,
            nodes.into_iter().map(Option::unwrap).collect(),
        )
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        for ((child, child_tree), child_layout) in self
            .children
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            child.as_widget_mut().operate(child_tree, child_layout, renderer, operation);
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
        let layouts: Vec<Layout<'_>> = layout.children().collect();
        let order = self.z_sorted_indices(tree);
        for i in order.into_iter().rev() {
            self.children[i].as_widget_mut().update(
                &mut tree.children[i],
                event,
                layouts[i],
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
            if shell.is_event_captured() {
                return;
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
        let layouts: Vec<Layout<'_>> = layout.children().collect();
        let clip_active = has_active_rounded_clip();

        let draw_child = |i: usize, renderer: &mut Renderer| {
            let _r = if clip_active {
                Some(ChildClampRadiusGuard::set_for_bounds(layouts[i].bounds()))
            } else {
                None
            };
            self.children[i].as_widget().draw(
                &tree.children[i],
                renderer,
                theme,
                style,
                layouts[i],
                cursor,
                viewport,
            );
        };

        if let Some(outer_z) = current_z_pass() {
            if !self.isolated {
                for i in 0..self.children.len() {
                    let pos = Self::child_pos_info(&tree.children[i]);
                    if outer_z == 0 {
                        match pos {
                            Some(st) if st.z_explicit => {
                                if st.z_index == 0 {
                                    let _guard = ZPassGuard::set(None);
                                    draw_child(i, renderer);
                                }
                            }
                            _ => draw_child(i, renderer),
                        }
                    } else {
                        match pos {
                            Some(st) if st.z_explicit => {
                                if st.z_index == outer_z {
                                    let _guard = ZPassGuard::set(None);
                                    draw_child(i, renderer);
                                }
                            }
                            _ => {
                                if subtree_has_escaping_z(&tree.children[i], outer_z) {
                                    draw_child(i, renderer);
                                }
                            }
                        }
                    }
                }
                return;
            }
            if outer_z != 0 {
                return;
            }
        }

        let mut layers: Vec<i16> = vec![0];
        for i in 0..self.children.len() {
            collect_escaping_z_layers(&tree.children[i], &mut layers);
        }
        layers.sort_unstable();
        layers.dedup();

        let use_layers = layers.len() > 1;
        for layer_z in layers {
            let draw_layer = |renderer: &mut Renderer| {
                let _pass = ZPassGuard::set(Some(layer_z));
                for i in 0..self.children.len() {
                    let pos = Self::child_pos_info(&tree.children[i]);
                    if layer_z == 0 {
                        match pos {
                            Some(st) if st.z_explicit => {
                                if st.z_index == 0 {
                                    let _local = ZPassGuard::set(None);
                                    draw_child(i, renderer);
                                }
                            }
                            _ => draw_child(i, renderer),
                        }
                    } else {
                        match pos {
                            Some(st) if st.z_explicit => {
                                if st.z_index == layer_z {
                                    let _local = ZPassGuard::set(None);
                                    draw_child(i, renderer);
                                }
                            }
                            _ => {
                                if subtree_has_escaping_z(&tree.children[i], layer_z) {
                                    draw_child(i, renderer);
                                }
                            }
                        }
                    }
                }
            };
            if use_layers {
                renderer.with_layer(*viewport, draw_layer);
            } else {
                draw_layer(renderer);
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
        let layouts: Vec<Layout<'_>> = layout.children().collect();
        let order = self.z_sorted_indices(tree);
        for i in order.into_iter().rev() {
            let interaction = self.children[i].as_widget().mouse_interaction(
                &tree.children[i],
                layouts[i],
                cursor,
                viewport,
                renderer,
            );
            if interaction != mouse::Interaction::None {
                return interaction;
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
        overlay::from_children(&mut self.children, tree, layout, renderer, viewport, translation)
    }
}

impl<'a, Message, Theme, Renderer> From<IssStack<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(stack: IssStack<'a, Message, Theme, Renderer>) -> Self {
        Element::new(stack)
    }
}
