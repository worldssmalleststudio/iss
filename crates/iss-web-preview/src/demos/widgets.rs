//! Lightweight headless Iced 0.14 interactive widgets for landing & utility WASM demos:
//! - `ScrubberWidget`: pointer-capturing click+drag horizontal scrubber with custom cursor & keyboard nudge
//! - `PointerStageWidget`: non-capturing normalized `(nx, ny)` stage tracker for 3D tilt & specular glare
//! - `XrayStage` + `XrayProbe`: DevTools-style 10-node nested widget hover bounds inspector
//! - `DragSurfaceWidget`: 2D pointer-capturing drag, press, release & wheel surface with custom cursors

use std::cell::RefCell;
use std::rc::Rc;

use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::keyboard::{self, Key};
use iced::mouse::{self, Button, Cursor, Interaction};
use iced::{Element, Event, Length, Point, Rectangle, Size, Theme, Vector};

type PreviewRenderer = iced_tiny_skia::Renderer;

// ============================================================================
// 1. Horizontal Pointer-Capturing Scrubber (`ScrubberWidget`)
// ============================================================================

#[derive(Default)]
struct ScrubberState {
    dragging: bool,
}

pub struct ScrubberWidget<'a, Message> {
    content: Element<'a, Message, Theme, PreviewRenderer>,
    interaction: Interaction,
    on_change: Box<dyn Fn(f32) -> Message + 'a>,
    on_nudge: Option<Box<dyn Fn(i32) -> Message + 'a>>,
}

impl<'a, Message: 'a> ScrubberWidget<'a, Message> {
    pub fn new(
        content: Element<'a, Message, Theme, PreviewRenderer>,
        interaction: Interaction,
        on_change: impl Fn(f32) -> Message + 'a,
    ) -> Self {
        Self {
            content,
            interaction,
            on_change: Box::new(on_change),
            on_nudge: None,
        }
    }

    pub fn on_nudge(mut self, f: impl Fn(i32) -> Message + 'a) -> Self {
        self.on_nudge = Some(Box::new(f));
        self
    }

    #[inline]
    fn norm_x(bounds: Rectangle, x: f32) -> f32 {
        ((x - bounds.x) / bounds.width.max(1.0)).clamp(0.0, 1.0)
    }
}

impl<'a, Message: 'a> Widget<Message, Theme, PreviewRenderer> for ScrubberWidget<'a, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<ScrubberState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(ScrubberState::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &PreviewRenderer, limits: &Limits) -> Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &PreviewRenderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: Cursor,
        renderer: &PreviewRenderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let st = tree.state.downcast_mut::<ScrubberState>();

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(Button::Left)) => {
                if let Some(pos) = cursor.position_over(bounds) {
                    st.dragging = true;
                    shell.publish((self.on_change)(Self::norm_x(bounds, pos.x)));
                    shell.capture_event();
                    shell.request_redraw();
                    return;
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) if st.dragging => {
                shell.publish((self.on_change)(Self::norm_x(bounds, position.x)));
                shell.capture_event();
                shell.request_redraw();
                return;
            }
            Event::Mouse(mouse::Event::ButtonReleased(Button::Left)) if st.dragging => {
                st.dragging = false;
                if let Some(pos) = cursor.position() {
                    shell.publish((self.on_change)(Self::norm_x(bounds, pos.x)));
                }
                shell.capture_event();
                shell.request_redraw();
                return;
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) => {
                if let Some(ref on_nudge) = self.on_nudge {
                    match key {
                        Key::Named(keyboard::key::Named::ArrowLeft) => {
                            shell.publish(on_nudge(-1));
                            shell.capture_event();
                            shell.request_redraw();
                            return;
                        }
                        Key::Named(keyboard::key::Named::ArrowRight) => {
                            shell.publish(on_nudge(1));
                            shell.capture_event();
                            shell.request_redraw();
                            return;
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }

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
        renderer: &mut PreviewRenderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: Cursor,
        viewport: &Rectangle,
    ) {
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
        cursor: Cursor,
        viewport: &Rectangle,
        renderer: &PreviewRenderer,
    ) -> Interaction {
        let st = tree.state.downcast_ref::<ScrubberState>();
        if st.dragging || cursor.is_over(layout.bounds()) {
            self.interaction
        } else {
            self.content.as_widget().mouse_interaction(
                &tree.children[0],
                layout,
                cursor,
                viewport,
                renderer,
            )
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &PreviewRenderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, PreviewRenderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message: 'a> From<ScrubberWidget<'a, Message>>
    for Element<'a, Message, Theme, PreviewRenderer>
{
    fn from(w: ScrubberWidget<'a, Message>) -> Self {
        Element::new(w)
    }
}

// ============================================================================
// 2. Non-Capturing Stage Pointer Tracker (`PointerStageWidget`)
// ============================================================================

#[derive(Default)]
struct PointerStageState {
    inside: bool,
}

pub struct PointerStageWidget<'a, Message> {
    content: Element<'a, Message, Theme, PreviewRenderer>,
    on_move: Box<dyn Fn(f32, f32) -> Message + 'a>,
    on_leave: Message,
}

impl<'a, Message: Clone + 'a> PointerStageWidget<'a, Message> {
    pub fn new(
        content: Element<'a, Message, Theme, PreviewRenderer>,
        on_move: impl Fn(f32, f32) -> Message + 'a,
        on_leave: Message,
    ) -> Self {
        Self {
            content,
            on_move: Box::new(on_move),
            on_leave,
        }
    }
}

impl<'a, Message: Clone + 'a> Widget<Message, Theme, PreviewRenderer>
    for PointerStageWidget<'a, Message>
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<PointerStageState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(PointerStageState::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &PreviewRenderer, limits: &Limits) -> Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &PreviewRenderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: Cursor,
        renderer: &PreviewRenderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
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

        let bounds = layout.bounds();
        let st = tree.state.downcast_mut::<PointerStageState>();
        match event {
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                if bounds.contains(*position) {
                    st.inside = true;
                    let nx = ((position.x - bounds.x) / bounds.width.max(1.0)).clamp(0.0, 1.0);
                    let ny = ((position.y - bounds.y) / bounds.height.max(1.0)).clamp(0.0, 1.0);
                    shell.publish((self.on_move)(nx, ny));
                } else if st.inside {
                    st.inside = false;
                    shell.publish(self.on_leave.clone());
                }
            }
            Event::Mouse(mouse::Event::CursorLeft) if st.inside => {
                st.inside = false;
                shell.publish(self.on_leave.clone());
            }
            _ => {}
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut PreviewRenderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: Cursor,
        viewport: &Rectangle,
    ) {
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
        cursor: Cursor,
        viewport: &Rectangle,
        renderer: &PreviewRenderer,
    ) -> Interaction {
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
        renderer: &PreviewRenderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, PreviewRenderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message: Clone + 'a> From<PointerStageWidget<'a, Message>>
    for Element<'a, Message, Theme, PreviewRenderer>
{
    fn from(w: PointerStageWidget<'a, Message>) -> Self {
        Element::new(w)
    }
}

// ============================================================================
// 3. DevTools X-Ray Nested Bounds Inspector (`XrayStage` + `XrayProbe`)
// ============================================================================

#[derive(Default)]
pub struct XrayCollector {
    hits: Vec<(usize, u8, Rectangle)>,
}

pub type SharedXrayCollector = Rc<RefCell<XrayCollector>>;

pub fn new_xray_collector() -> SharedXrayCollector {
    Rc::new(RefCell::new(XrayCollector::default()))
}

pub struct XrayProbe<'a, Message> {
    id: usize,
    depth: u8,
    collector: SharedXrayCollector,
    content: Element<'a, Message, Theme, PreviewRenderer>,
}

impl<'a, Message: 'a> XrayProbe<'a, Message> {
    pub fn new(
        id: usize,
        depth: u8,
        collector: SharedXrayCollector,
        content: Element<'a, Message, Theme, PreviewRenderer>,
    ) -> Self {
        Self {
            id,
            depth,
            collector,
            content,
        }
    }
}

impl<'a, Message: 'a> Widget<Message, Theme, PreviewRenderer> for XrayProbe<'a, Message> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &PreviewRenderer, limits: &Limits) -> Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &PreviewRenderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: Cursor,
        renderer: &PreviewRenderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if matches!(event, Event::Mouse(mouse::Event::CursorMoved { .. }))
            && cursor.is_over(layout.bounds())
        {
            self.collector
                .borrow_mut()
                .hits
                .push((self.id, self.depth, layout.bounds()));
        }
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
        renderer: &mut PreviewRenderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: Cursor,
        viewport: &Rectangle,
    ) {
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
        cursor: Cursor,
        viewport: &Rectangle,
        renderer: &PreviewRenderer,
    ) -> Interaction {
        let child = self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        );
        if child != Interaction::None {
            return child;
        }
        if cursor.is_over(layout.bounds()) {
            Interaction::Crosshair
        } else {
            Interaction::None
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &PreviewRenderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, PreviewRenderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message: 'a> From<XrayProbe<'a, Message>>
    for Element<'a, Message, Theme, PreviewRenderer>
{
    fn from(w: XrayProbe<'a, Message>) -> Self {
        Element::new(w)
    }
}

type XrayHoverCallback<'a, Message> =
    Box<dyn Fn(Option<(usize, Rectangle, Size)>) -> Message + 'a>;

pub struct XrayStage<'a, Message> {
    collector: SharedXrayCollector,
    active_target: Option<(usize, Rectangle)>,
    content: Element<'a, Message, Theme, PreviewRenderer>,
    on_hover: XrayHoverCallback<'a, Message>,
}

impl<'a, Message: 'a> XrayStage<'a, Message> {
    pub fn new(
        collector: SharedXrayCollector,
        active_target: Option<(usize, Rectangle)>,
        content: Element<'a, Message, Theme, PreviewRenderer>,
        on_hover: impl Fn(Option<(usize, Rectangle, Size)>) -> Message + 'a,
    ) -> Self {
        Self {
            collector,
            active_target,
            content,
            on_hover: Box::new(on_hover),
        }
    }
}

impl<'a, Message: 'a> Widget<Message, Theme, PreviewRenderer> for XrayStage<'a, Message> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &PreviewRenderer, limits: &Limits) -> Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &PreviewRenderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: Cursor,
        renderer: &PreviewRenderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let is_move = matches!(event, Event::Mouse(mouse::Event::CursorMoved { .. }));
        let is_leave = matches!(event, Event::Mouse(mouse::Event::CursorLeft));

        if is_move {
            self.collector.borrow_mut().hits.clear();
        }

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

        if is_move {
            let stage_bounds = layout.bounds();
            let deepest = {
                let col = self.collector.borrow();
                col.hits
                    .iter()
                    .copied()
                    .max_by_key(|&(_, depth, _)| depth)
            };
            match deepest {
                Some((id, _, rect)) => {
                    let rel = Rectangle {
                        x: rect.x - stage_bounds.x,
                        y: rect.y - stage_bounds.y,
                        width: rect.width,
                        height: rect.height,
                    };
                    let changed = match self.active_target {
                        Some((prev_id, prev_r)) => {
                            prev_id != id
                                || (prev_r.x - rel.x).abs() > 0.5
                                || (prev_r.y - rel.y).abs() > 0.5
                                || (prev_r.width - rel.width).abs() > 0.5
                                || (prev_r.height - rel.height).abs() > 0.5
                        }
                        None => true,
                    };
                    if changed {
                        shell.publish((self.on_hover)(Some((id, rel, stage_bounds.size()))));
                    }
                }
                None if self.active_target.is_some() => {
                    shell.publish((self.on_hover)(None));
                }
                None => {}
            }
        } else if is_leave && self.active_target.is_some() {
            shell.publish((self.on_hover)(None));
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut PreviewRenderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: Cursor,
        viewport: &Rectangle,
    ) {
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
        cursor: Cursor,
        viewport: &Rectangle,
        renderer: &PreviewRenderer,
    ) -> Interaction {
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
        renderer: &PreviewRenderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, PreviewRenderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message: 'a> From<XrayStage<'a, Message>>
    for Element<'a, Message, Theme, PreviewRenderer>
{
    fn from(w: XrayStage<'a, Message>) -> Self {
        Element::new(w)
    }
}

// ============================================================================
// 4. 2D Pointer-Capturing Drag, Press & Wheel Surface (`DragSurfaceWidget`)
// ============================================================================

#[derive(Debug, Clone, Copy)]
pub struct DragPoint {
    pub local_x: f32,
    pub local_y: f32,
    pub dx: f32,
    pub dy: f32,
    pub norm_x: f32,
    pub norm_y: f32,
    pub bounds: Rectangle,
}

impl DragPoint {
    fn compute(bounds: Rectangle, start: Point, current: Point) -> Self {
        let local_x = current.x - bounds.x;
        let local_y = current.y - bounds.y;
        let norm_x = (local_x / bounds.width.max(1.0)).clamp(0.0, 1.0);
        let norm_y = (local_y / bounds.height.max(1.0)).clamp(0.0, 1.0);
        Self {
            local_x,
            local_y,
            dx: current.x - start.x,
            dy: current.y - start.y,
            norm_x,
            norm_y,
            bounds,
        }
    }
}

#[derive(Default)]
struct DragSurfaceState {
    dragging: bool,
    start_pos: Point,
}

type DragCallback<'a, Message> = Box<dyn Fn(DragPoint) -> Message + 'a>;
type WheelCallback<'a, Message> = Box<dyn Fn(f32, f32) -> Message + 'a>;
type NudgeCallback<'a, Message> = Box<dyn Fn(i32) -> Message + 'a>;

pub struct DragSurfaceWidget<'a, Message> {
    content: Element<'a, Message, Theme, PreviewRenderer>,
    idle_cursor: Interaction,
    active_cursor: Interaction,
    on_press: Option<DragCallback<'a, Message>>,
    on_drag: Option<DragCallback<'a, Message>>,
    on_release: Option<DragCallback<'a, Message>>,
    on_wheel: Option<WheelCallback<'a, Message>>,
    on_nudge: Option<NudgeCallback<'a, Message>>,
}

impl<'a, Message: 'a> DragSurfaceWidget<'a, Message> {
    pub fn new(
        content: Element<'a, Message, Theme, PreviewRenderer>,
        idle_cursor: Interaction,
        active_cursor: Interaction,
    ) -> Self {
        Self {
            content,
            idle_cursor,
            active_cursor,
            on_press: None,
            on_drag: None,
            on_release: None,
            on_wheel: None,
            on_nudge: None,
        }
    }

    pub fn on_press(mut self, f: impl Fn(DragPoint) -> Message + 'a) -> Self {
        self.on_press = Some(Box::new(f));
        self
    }

    pub fn on_drag(mut self, f: impl Fn(DragPoint) -> Message + 'a) -> Self {
        self.on_drag = Some(Box::new(f));
        self
    }

    pub fn on_release(mut self, f: impl Fn(DragPoint) -> Message + 'a) -> Self {
        self.on_release = Some(Box::new(f));
        self
    }

    pub fn on_wheel(mut self, f: impl Fn(f32, f32) -> Message + 'a) -> Self {
        self.on_wheel = Some(Box::new(f));
        self
    }

    pub fn on_nudge(mut self, f: impl Fn(i32) -> Message + 'a) -> Self {
        self.on_nudge = Some(Box::new(f));
        self
    }
}

impl<'a, Message: 'a> Widget<Message, Theme, PreviewRenderer> for DragSurfaceWidget<'a, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<DragSurfaceState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(DragSurfaceState::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &PreviewRenderer, limits: &Limits) -> Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &PreviewRenderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: Cursor,
        renderer: &PreviewRenderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let st = tree.state.downcast_mut::<DragSurfaceState>();

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(Button::Left)) => {
                if let Some(pos) = cursor.position_over(bounds) {
                    st.dragging = true;
                    st.start_pos = pos;
                    if let Some(ref f) = self.on_press {
                        shell.publish(f(DragPoint::compute(bounds, pos, pos)));
                    }
                    shell.capture_event();
                    shell.request_redraw();
                    return;
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) if st.dragging => {
                if let Some(ref f) = self.on_drag {
                    shell.publish(f(DragPoint::compute(bounds, st.start_pos, *position)));
                }
                shell.capture_event();
                shell.request_redraw();
                return;
            }
            Event::Mouse(mouse::Event::ButtonReleased(Button::Left)) if st.dragging => {
                st.dragging = false;
                let end_pos = cursor.position().unwrap_or(st.start_pos);
                if let Some(ref f) = self.on_release {
                    shell.publish(f(DragPoint::compute(bounds, st.start_pos, end_pos)));
                }
                shell.capture_event();
                shell.request_redraw();
                return;
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if cursor.is_over(bounds) => {
                if let Some(ref f) = self.on_wheel {
                    let (dx, dy) = match *delta {
                        mouse::ScrollDelta::Lines { x, y } => (x * 48.0, y * 48.0),
                        mouse::ScrollDelta::Pixels { x, y } => (x, y),
                    };
                    shell.publish(f(dx, dy));
                    shell.capture_event();
                    shell.request_redraw();
                    return;
                }
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) => {
                if let Some(ref on_nudge) = self.on_nudge {
                    match key {
                        Key::Named(keyboard::key::Named::ArrowLeft) => {
                            shell.publish(on_nudge(-1));
                            shell.capture_event();
                            shell.request_redraw();
                            return;
                        }
                        Key::Named(keyboard::key::Named::ArrowRight) => {
                            shell.publish(on_nudge(1));
                            shell.capture_event();
                            shell.request_redraw();
                            return;
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }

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
        renderer: &mut PreviewRenderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: Cursor,
        viewport: &Rectangle,
    ) {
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
        cursor: Cursor,
        viewport: &Rectangle,
        renderer: &PreviewRenderer,
    ) -> Interaction {
        let st = tree.state.downcast_ref::<DragSurfaceState>();
        if st.dragging {
            self.active_cursor
        } else if cursor.is_over(layout.bounds()) {
            self.idle_cursor
        } else {
            self.content.as_widget().mouse_interaction(
                &tree.children[0],
                layout,
                cursor,
                viewport,
                renderer,
            )
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &PreviewRenderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, PreviewRenderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message: 'a> From<DragSurfaceWidget<'a, Message>>
    for Element<'a, Message, Theme, PreviewRenderer>
{
    fn from(w: DragSurfaceWidget<'a, Message>) -> Self {
        Element::new(w)
    }
}
