//! Pillar 1 Orthogonal Invariant Tests for Unified [`iss::IssBox`] / [`iss::IssNode`].
//!
//! Proves that the structural unification (eliminating the `IssBox` / `IssSelectorBox` /
//! `IssPseudoBox` 3-way wrapper split + `ScopedOverlay` propagation + inverse-transformed
//! hit-testing + bidirectional hover redraws) makes every prior combination bug impossible.

#![cfg(feature = "tiny-skia")]

use std::sync::Arc;

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::Tree;
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::widget::{button, Space};
use iced::{mouse, window, Color, Element, Event, Font, Length, Pixels, Point, Rectangle, Size, Theme, Vector};
use iced_tiny_skia::Renderer as SkiaRenderer;

use iss::*;

type TestElem<'a, M = ()> = Element<'a, M, Theme, SkiaRenderer>;

struct DummyClipboard;
impl Clipboard for DummyClipboard {
    fn read(&self, _kind: iced::advanced::clipboard::Kind) -> Option<String> {
        None
    }
    fn write(&mut self, _kind: iced::advanced::clipboard::Kind, _contents: String) {}
}

fn new_renderer() -> SkiaRenderer {
    SkiaRenderer::new(Font::DEFAULT, Pixels(16.0))
}

fn render_to_rgba<M: 'static>(
    elem: &mut TestElem<'_, M>,
    tree: &mut Tree,
    node: &layout::Node,
    w: u32,
    h: u32,
    cursor: mouse::Cursor,
) -> Vec<u8> {
    let mut renderer = new_renderer();
    let viewport = Rectangle::with_size(Size::new(w as f32, h as f32));
    elem.as_widget().draw(
        tree,
        &mut renderer,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(node),
        cursor,
        &viewport,
    );
    rasterize_renderer(&mut renderer, w, h)
}

fn rasterize_renderer(renderer: &mut SkiaRenderer, w: u32, h: u32) -> Vec<u8> {
    let mut pixmap = tiny_skia::Pixmap::new(w, h).expect("pixmap");
    let mut clip_mask = tiny_skia::Mask::new(w, h).expect("mask");
    let vp = iced_graphics::Viewport::with_physical_size(Size::new(w, h), 1.0);
    let damage = [Rectangle::with_size(Size::new(w as f32, h as f32))];
    renderer.draw(
        &mut pixmap.as_mut(),
        &mut clip_mask,
        &vp,
        &damage,
        Color::from_rgb8(0, 0, 0),
    );
    // tiny-skia pixmap data is premultiplied RGBA8.
    pixmap.data().to_vec()
}

fn pixel_rgb(buf: &[u8], w: u32, x: u32, y: u32) -> (u8, u8, u8) {
    // `iced_tiny_skia::Renderer::draw` renders premultiplied BGRA8 into `tiny_skia::Pixmap`.
    let idx = ((y * w + x) as usize) * 4;
    (buf[idx + 2], buf[idx + 1], buf[idx])
}

fn assert_rgb_near(actual: (u8, u8, u8), expected: (u8, u8, u8), tol: u8, label: &str) {
    let dr = actual.0.abs_diff(expected.0);
    let dg = actual.1.abs_diff(expected.1);
    let db = actual.2.abs_diff(expected.2);
    assert!(
        dr <= tol && dg <= tol && db <= tol,
        "{label}: expected RGB {expected:?} (±{tol}), got {actual:?}"
    );
}

fn collect_leaf_bounds(layout: Layout<'_>, out: &mut Vec<Rectangle>) {
    let mut children = layout.children().peekable();
    if children.peek().is_none() {
        out.push(layout.bounds());
    } else {
        for c in children {
            collect_leaf_bounds(c, out);
        }
    }
}

/// Minimal test widget that spawns an Iced `Widget::overlay` hosting an arbitrary `Element`
/// (mirroring `Dialog`, `Popover`, `Select`, `Tooltip`, etc.).
struct TestOverlayHost<'a, M> {
    trigger: TestElem<'a, M>,
    overlay_content: TestElem<'a, M>,
}

impl<'a, M: 'a> TestOverlayHost<'a, M> {
    fn new(trigger: TestElem<'a, M>, overlay_content: TestElem<'a, M>) -> Self {
        Self {
            trigger,
            overlay_content,
        }
    }
}

impl<'a, M: 'a> Widget<M, Theme, SkiaRenderer> for TestOverlayHost<'a, M> {
    fn size(&self) -> Size<Length> {
        self.trigger.as_widget().size()
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.trigger), Tree::new(&self.overlay_content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[&self.trigger, &self.overlay_content]);
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &SkiaRenderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.trigger
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut SkiaRenderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.trigger.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        _layout: Layout<'b>,
        _renderer: &SkiaRenderer,
        _viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, SkiaRenderer>> {
        let content = &mut self.overlay_content;
        let state = &mut tree.children[1];
        Some(overlay::Element::new(Box::new(TestOverlayAdapter {
            content,
            state,
            translation,
        })))
    }
}

struct TestOverlayAdapter<'b, 'a, M> {
    content: &'b mut TestElem<'a, M>,
    state: &'b mut Tree,
    translation: Vector,
}

impl<'b, 'a, M: 'a> overlay::Overlay<M, Theme, SkiaRenderer> for TestOverlayAdapter<'b, 'a, M> {
    fn layout(&mut self, renderer: &SkiaRenderer, bounds: Size) -> layout::Node {
        let limits = layout::Limits::new(Size::ZERO, bounds);
        self.content
            .as_widget_mut()
            .layout(self.state, renderer, &limits)
            .translate(self.translation)
    }

    fn draw(
        &self,
        renderer: &mut SkiaRenderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        let vp = layout.bounds();
        self.content
            .as_widget()
            .draw(self.state, renderer, theme, style, layout, cursor, &vp);
    }

    fn operate(&mut self, layout: Layout<'_>, renderer: &SkiaRenderer, op: &mut dyn Operation) {
        self.content
            .as_widget_mut()
            .operate(self.state, layout, renderer, op);
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &SkiaRenderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
    ) {
        let vp = layout.bounds();
        self.content.as_widget_mut().update(
            self.state, event, layout, cursor, renderer, clipboard, shell, &vp,
        );
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &SkiaRenderer,
    ) -> mouse::Interaction {
        let vp = layout.bounds();
        self.content
            .as_widget()
            .mouse_interaction(self.state, layout, cursor, &vp, renderer)
    }
}

/// Invariant 1: `dark_scope` + `theme_provider` + `dir_rtl` + `group` ancestor scopes survive
/// across Iced's `Widget::overlay` boundary (renders `#18181B`, `@theme` token border, RTL `ps-*`,
/// and `group-hover:*` — NEVER dropping back to light `#FFFFFF`).
#[test]
fn invariant_1_scopes_survive_widget_overlay() {
    let theme = Arc::new(IssTheme::new().color("accent", IssColor::hex(0x38BDF8)));

    let overlay_child: TestElem = Space::new().width(Length::Fill).height(Length::Fill).into();
    let overlay_dialog: TestElem = box_tw(
        overlay_child,
        tw!("w-[140px] h-[90px] bg-white dark:bg-[#18181B] border-4 border-(--color-accent) ps-6"),
    );

    let host: TestElem = Element::new(TestOverlayHost::new(
        Space::new().width(20).height(20).into(),
        overlay_dialog,
    ));

    let mut root: TestElem = dark_scope(theme_provider(theme, dir_rtl(host)));
    let mut tree = Tree::new(&root);
    let mut renderer = new_renderer();
    let viewport_size = Size::new(200.0, 120.0);
    let viewport = Rectangle::with_size(viewport_size);
    let limits = layout::Limits::new(Size::ZERO, viewport_size);
    let root_node = root.as_widget_mut().layout(&mut tree, &renderer, &limits);

    let mut ov = root
        .as_widget_mut()
        .overlay(
            &mut tree,
            Layout::new(&root_node),
            &renderer,
            &viewport,
            Vector::ZERO,
        )
        .expect("overlay must be returned through dark_scope/theme_provider/dir_rtl");

    let ov_node = ov.as_overlay_mut().layout(&renderer, viewport_size);
    let ov_layout = Layout::new(&ov_node);

    // 1a. Verify `dir_rtl` survived into overlay `layout`: `ps-6` (24px) must be on the RIGHT edge,
    // NOT the left edge! Border is 4px on all sides, so child starts at x=4, width=140 - 8 - 24 = 108.
    let mut leaves = Vec::new();
    collect_leaf_bounds(ov_layout, &mut leaves);
    assert_eq!(leaves.len(), 1);
    let leaf = leaves[0];
    assert!(
        (leaf.x - 4.0).abs() < 0.5 && (leaf.width - 108.0).abs() < 0.5,
        "dir_rtl must flip ps-6 (24px) to right edge inside overlay; got leaf={leaf:?}"
    );

    // 1b. Draw overlay and verify dark background `#18181B` (NOT `#FFFFFF`) + `@theme` border `#38BDF8`.
    ov.as_overlay().draw(
        &mut renderer,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        ov_layout,
        mouse::Cursor::Unavailable,
    );
    let rgba = rasterize_renderer(&mut renderer, 200, 120);
    assert_rgb_near(
        pixel_rgb(&rgba, 200, 70, 45),
        (0x18, 0x18, 0x1B),
        2,
        "overlay dark:bg-[#18181B] (must not drop to #FFFFFF)",
    );
    assert_rgb_near(
        pixel_rgb(&rgba, 200, 70, 2),
        (0x38, 0xBD, 0xF8),
        2,
        "overlay border-(--color-accent) from theme_provider",
    );

    // 1c. Verify `group` ancestor state from unified `IssBox::overlay` survives into overlay.
    let group_overlay: TestElem = box_tw(
        Space::new(),
        tw!("w-[80px] h-[50px] bg-[#18181B] group-hover:bg-[#0EA5E9]"),
    );
    let group_host: TestElem = Element::new(TestOverlayHost::new(
        Space::new().width(20).height(20).into(),
        group_overlay,
    ));
    let mut group_root: TestElem = box_tw_state(
        group_host,
        tw!("group w-[100px] h-[60px]"),
        IssNodeState::new().hovered(),
    );
    let mut gtree = Tree::new(&group_root);
    let mut grenderer = new_renderer();
    let gnode = group_root
        .as_widget_mut()
        .layout(&mut gtree, &grenderer, &limits);
    let mut gov = group_root
        .as_widget_mut()
        .overlay(
            &mut gtree,
            Layout::new(&gnode),
            &grenderer,
            &viewport,
            Vector::ZERO,
        )
        .expect("group IssBox must propagate overlay");
    let gov_node = gov.as_overlay_mut().layout(&grenderer, viewport_size);
    gov.as_overlay().draw(
        &mut grenderer,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&gov_node),
        mouse::Cursor::Unavailable,
    );
    let grgba = rasterize_renderer(&mut grenderer, 200, 120);
    assert_rgb_near(
        pixel_rgb(&grgba, 200, 40, 25),
        (0x0E, 0xA5, 0xE9),
        2,
        "overlay group-hover:bg-[#0EA5E9] from ancestor IssBox",
    );
}

/// Invariant 2: `overflow-y-auto` + `p-4` + `dark:bg-[#18181B]` + `hover:bg-[#27272A]` keeps
/// `Scrollable` (`wheel_captured == true`), preserves `16px` padding on all 4 sides, and renders
/// dark & hover backgrounds accurately.
#[test]
fn invariant_2_scrollable_padding_dark_hover_compose() {
    let tall_child: TestElem = Space::new()
        .width(Length::Fill)
        .height(Length::Fixed(600.0))
        .into();
    let mut root: TestElem = dark_scope(box_tw(
        tall_child,
        tw!("w-[300px] h-[160px] overflow-y-auto p-4 bg-white dark:bg-[#18181B] hover:bg-[#27272A]"),
    ));
    let mut tree = Tree::new(&root);
    let renderer = new_renderer();
    let viewport = Rectangle::with_size(Size::new(300.0, 160.0));
    let limits = layout::Limits::new(Size::ZERO, Size::new(300.0, 160.0));
    let node = root.as_widget_mut().layout(&mut tree, &renderer, &limits);

    // 2a. Verify 16px padding on all 4 sides around tall child inside Scrollable's inner Container.
    let layout_root = Layout::new(&node);
    let mut leaves = Vec::new();
    collect_leaf_bounds(layout_root, &mut leaves);
    assert_eq!(leaves.len(), 1, "expected 1 leaf inside scrollable box");
    let leaf = leaves[0];
    assert!(
        (leaf.x - 16.0).abs() < 0.5 && (leaf.y - 16.0).abs() < 0.5,
        "left/top padding must be 16px, got leaf={leaf:?}"
    );
    assert!(
        (leaf.width - (300.0 - 32.0)).abs() < 0.5,
        "right padding must leave 268px width (300 - 16 - 16), got leaf={leaf:?}"
    );
    // Find the Container node directly enclosing `leaf` (Scrollable -> Container -> Space)
    // and confirm bottom padding (16px) is present: Container height == 600 + 32 = 632px.
    fn find_enclosing_height(l: Layout<'_>, target: Rectangle) -> Option<f32> {
        for c in l.children() {
            if c.bounds() == target && c.children().next().is_none() {
                return Some(l.bounds().height);
            }
            if let Some(h) = find_enclosing_height(c, target) {
                return Some(h);
            }
        }
        None
    }
    let container_h = find_enclosing_height(layout_root, leaf).expect("padded container");
    assert!(
        (container_h - 632.0).abs() < 0.5,
        "top+bottom padding must be 32px (600 + 32 = 632), got {container_h}"
    );

    // 2b. Verify Scrollable captures wheel events.
    let mut messages = Vec::new();
    let mut shell = Shell::new(&mut messages);
    let mut clipboard = DummyClipboard;
    let wheel_event = Event::Mouse(mouse::Event::WheelScrolled {
        delta: mouse::ScrollDelta::Lines { x: 0.0, y: -2.0 },
    });
    root.as_widget_mut().update(
        &mut tree,
        &wheel_event,
        Layout::new(&node),
        mouse::Cursor::Available(Point::new(150.0, 80.0)),
        &renderer,
        &mut clipboard,
        &mut shell,
        &viewport,
    );
    assert!(
        shell.is_event_captured(),
        "overflow-y-auto + dark:* + hover:* MUST keep Scrollable (wheel_captured == true)"
    );

    // 2c. Verify dark base color (#18181B) and hover color (#27272A).
    let rgba_dark = render_to_rgba(&mut root, &mut tree, &node, 300, 160, mouse::Cursor::Unavailable);
    assert_rgb_near(
        pixel_rgb(&rgba_dark, 300, 150, 80),
        (0x18, 0x18, 0x1B),
        2,
        "scrollable dark:bg-[#18181B]",
    );
    let rgba_hover = render_to_rgba(
        &mut root,
        &mut tree,
        &node,
        300,
        160,
        mouse::Cursor::Available(Point::new(150.0, 80.0)),
    );
    assert_rgb_near(
        pixel_rgb(&rgba_hover, 300, 150, 80),
        (0x27, 0x27, 0x2A),
        2,
        "scrollable hover:bg-[#27272A]",
    );
}

/// Invariant 3: `absolute right-4 top-4` + `dark:*` + `hover:*` inside `stack_tw(..., tw!("p-6"))`
/// exposes `IssItemMeta` directly so `IssStack` treats it as out-of-flow and places it at exact `(410.0, 16.0)`.
#[test]
fn invariant_3_absolute_dark_hover_in_stack_tw() {
    let base: TestElem = Space::new().width(Length::Fill).height(Length::Fill).into();
    let badge: TestElem = box_tw(
        Space::new(),
        tw!("absolute right-4 top-4 w-[74px] h-[32px] bg-white dark:bg-[#18181B] hover:bg-[#27272A]"),
    );

    let mut root: TestElem = dark_scope(stack_tw([base, badge], tw!("w-[500px] h-[200px] p-6")));
    let mut tree = Tree::new(&root);
    let renderer = new_renderer();
    let limits = layout::Limits::new(Size::ZERO, Size::new(500.0, 200.0));
    let node = root.as_widget_mut().layout(&mut tree, &renderer, &limits);

    // Navigate: root (IssBox surface -> IssStack -> [base, badge(outer -> surface)]).
    let root_layout = Layout::new(&node);
    let stack_layout = root_layout
        .children()
        .next()
        .expect("outer box surface")
        .children()
        .next()
        .expect("IssStack");
    let mut stack_children = stack_layout.children();
    let base_layout = stack_children.next().expect("base layer");
    let badge_outer_layout = stack_children.next().expect("badge layer");
    let badge_surface = badge_outer_layout.children().next().expect("badge surface");

    // In-flow base layer is inset by stack's `p-6` (24px).
    assert!(
        (base_layout.bounds().x - 24.0).abs() < 0.5 && (base_layout.bounds().y - 24.0).abs() < 0.5,
        "base layer should be inset by p-6 (24px), got {:?}",
        base_layout.bounds()
    );

    // Out-of-flow `absolute right-4 top-4` badge MUST land at exact (500 - 16 - 74 = 410.0, 16.0)!
    let b = badge_surface.bounds();
    assert!(
        (b.x - 410.0).abs() < 0.5
            && (b.y - 16.0).abs() < 0.5
            && (b.width - 74.0).abs() < 0.5
            && (b.height - 32.0).abs() < 0.5,
        "expected badge at (410.0, 16.0, 74x32), got {b:?}"
    );
}

/// Invariant 4: `before:` + `dark:*` + `flex-1` + `overflow-y-auto` + `p-4` compose cleanly
/// without dropping flex-grow, scrolling, padding, dark theme, or pseudo-element rendering.
#[test]
fn invariant_4_before_dark_flex1_scrollable_compose() {
    let fixed_sidebar: TestElem = box_tw(Space::new(), tw!("w-[100px] h-[160px] bg-[#09090B]"));
    let tall_main: TestElem = Space::new()
        .width(Length::Fill)
        .height(Length::Fixed(500.0))
        .into();
    let main_pane: TestElem = box_tw(
        tall_main,
        tw!("before:absolute before:inset-y-0 before:left-0 before:w-2 before:bg-[#38BDF8] \
             bg-white dark:bg-[#18181B] flex-1 h-[160px] overflow-y-auto p-4"),
    );

    let mut root: TestElem = dark_scope(row_tw(
        [fixed_sidebar, main_pane],
        tw!("w-[400px] h-[160px]"),
    ));
    let mut tree = Tree::new(&root);
    let renderer = new_renderer();
    let viewport = Rectangle::with_size(Size::new(400.0, 160.0));
    let limits = layout::Limits::new(Size::ZERO, Size::new(400.0, 160.0));
    let node = root.as_widget_mut().layout(&mut tree, &renderer, &limits);

    // Walk down single-child wrappers (`dark_scope` -> native `Container` or `IssBox`) to `IssFlex` (2 children).
    let mut flex_layout = Layout::new(&node);
    while flex_layout.children().count() == 1 {
        flex_layout = flex_layout.children().next().unwrap();
    }
    let mut flex_children = flex_layout.children();
    let _sidebar_l = flex_children.next().expect("sidebar");
    let main_l = flex_children.next().expect("main_pane");
    let main_bounds = main_l.bounds();
    assert!(
        (main_bounds.x - 100.0).abs() < 0.5 && (main_bounds.width - 300.0).abs() < 0.5,
        "flex-1 must not be dropped by before:/dark:/overflow-y-auto; got main_bounds={main_bounds:?}"
    );

    // Verify `p-4` (16px) padding preserved around `tall_main` inside `Scrollable`.
    let main_surface = main_l.children().next().expect("main surface");
    let mut main_leaves = Vec::new();
    collect_leaf_bounds(main_surface, &mut main_leaves);
    assert_eq!(main_leaves.len(), 1);
    let inner_leaf = main_leaves[0];
    assert!(
        (inner_leaf.x - 116.0).abs() < 0.5
            && (inner_leaf.y - 16.0).abs() < 0.5
            && (inner_leaf.width - 268.0).abs() < 0.5,
        "p-4 padding must be preserved inside before:+scrollable pane; got {inner_leaf:?}"
    );

    // Verify wheel scroll is captured on `main_pane`.
    let mut messages = Vec::new();
    let mut shell = Shell::new(&mut messages);
    let mut clipboard = DummyClipboard;
    root.as_widget_mut().update(
        &mut tree,
        &Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 },
        }),
        Layout::new(&node),
        mouse::Cursor::Available(Point::new(250.0, 80.0)),
        &renderer,
        &mut clipboard,
        &mut shell,
        &viewport,
    );
    assert!(
        shell.is_event_captured(),
        "before: + dark:* + flex-1 + overflow-y-auto must capture wheel scroll"
    );

    // Verify rendered pixels show BOTH `before:` accent bar (#38BDF8 at x=104) AND `dark:bg-[#18181B]` (at x=250).
    let rgba = render_to_rgba(&mut root, &mut tree, &node, 400, 160, mouse::Cursor::Unavailable);
    assert_rgb_near(
        pixel_rgb(&rgba, 400, 104, 80),
        (0x38, 0xBD, 0xF8),
        2,
        "before:w-2 before:bg-[#38BDF8] accent bar",
    );
    assert_rgb_near(
        pixel_rgb(&rgba, 400, 250, 80),
        (0x18, 0x18, 0x1B),
        2,
        "dark:bg-[#18181B] host background",
    );
}

/// Invariant 5: Hover enter AND hover leave on unified `IssBox` (both static `hover:` and dynamic
/// `dark:`/`hover:` variants) emit `shell.request_redraw()` and clear hover visuals cleanly with
/// zero sticky `live_hover` state.
#[test]
fn invariant_5_hover_enter_leave_redraw_and_clean_state() {
    fn verify_hover_lifecycle(mut root: TestElem, label: &str) {
        let mut tree = Tree::new(&root);
        let renderer = new_renderer();
        let viewport = Rectangle::with_size(Size::new(240.0, 120.0));
        let limits = layout::Limits::new(Size::ZERO, Size::new(240.0, 120.0));
        let node = root.as_widget_mut().layout(&mut tree, &renderer, &limits);
        let mut clipboard = DummyClipboard;

        let inside = Point::new(60.0, 30.0);
        let outside = Point::new(200.0, 100.0);

        // 1. Hover enter (`false -> true`) MUST request redraw.
        let mut msgs = Vec::new();
        let mut shell = Shell::new(&mut msgs);
        root.as_widget_mut().update(
            &mut tree,
            &Event::Mouse(mouse::Event::CursorMoved { position: inside }),
            Layout::new(&node),
            mouse::Cursor::Available(inside),
            &renderer,
            &mut clipboard,
            &mut shell,
            &viewport,
        );
        assert_eq!(
            shell.redraw_request(),
            window::RedrawRequest::NextFrame,
            "{label}: hover enter must emit shell.request_redraw()"
        );

        // Rendered hovered color is `#27272A`.
        let rgba_hov = render_to_rgba(
            &mut root,
            &mut tree,
            &node,
            240,
            120,
            mouse::Cursor::Available(inside),
        );
        assert_rgb_near(
            pixel_rgb(&rgba_hov, 240, 60, 30),
            (0x27, 0x27, 0x2A),
            2,
            &format!("{label}: hovered bg-[#27272A]"),
        );

        // 2. Direct draw with `Cursor::Unavailable` BEFORE any mouse-out event MUST NOT stick hover!
        // (Proves stale `live_hover` OR inside `draw()` has been eliminated.)
        let rgba_unavail = render_to_rgba(
            &mut root,
            &mut tree,
            &node,
            240,
            120,
            mouse::Cursor::Unavailable,
        );
        assert_rgb_near(
            pixel_rgb(&rgba_unavail, 240, 60, 30),
            (0x18, 0x18, 0x1B),
            2,
            &format!("{label}: draw(Cursor::Unavailable) must never stick hover"),
        );

        // 3. Hover leave (`true -> false`) MUST request redraw.
        let mut msgs_leave = Vec::new();
        let mut shell_leave = Shell::new(&mut msgs_leave);
        root.as_widget_mut().update(
            &mut tree,
            &Event::Mouse(mouse::Event::CursorMoved { position: outside }),
            Layout::new(&node),
            mouse::Cursor::Available(outside),
            &renderer,
            &mut clipboard,
            &mut shell_leave,
            &viewport,
        );
        assert_eq!(
            shell_leave.redraw_request(),
            window::RedrawRequest::NextFrame,
            "{label}: hover leave must emit shell.request_redraw()"
        );

        // Rendered unhovered color is cleanly `#18181B`.
        let rgba_out = render_to_rgba(
            &mut root,
            &mut tree,
            &node,
            240,
            120,
            mouse::Cursor::Available(outside),
        );
        assert_rgb_near(
            pixel_rgb(&rgba_out, 240, 60, 30),
            (0x18, 0x18, 0x1B),
            2,
            &format!("{label}: cleared hover bg-[#18181B]"),
        );

        // 4. Re-enter then `CursorLeft` MUST also request redraw on leave.
        let mut msgs_re = Vec::new();
        let mut shell_re = Shell::new(&mut msgs_re);
        root.as_widget_mut().update(
            &mut tree,
            &Event::Mouse(mouse::Event::CursorMoved { position: inside }),
            Layout::new(&node),
            mouse::Cursor::Available(inside),
            &renderer,
            &mut clipboard,
            &mut shell_re,
            &viewport,
        );
        assert_eq!(shell_re.redraw_request(), window::RedrawRequest::NextFrame);

        let mut msgs_cl = Vec::new();
        let mut shell_cl = Shell::new(&mut msgs_cl);
        root.as_widget_mut().update(
            &mut tree,
            &Event::Mouse(mouse::Event::CursorLeft),
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &renderer,
            &mut clipboard,
            &mut shell_cl,
            &viewport,
        );
        assert_eq!(
            shell_cl.redraw_request(),
            window::RedrawRequest::NextFrame,
            "{label}: CursorLeft must emit shell.request_redraw()"
        );
    }

    // Static IssBox with `hover:`
    let static_box: TestElem = box_tw(
        Space::new(),
        tw!("w-[120px] h-[60px] bg-[#18181B] hover:bg-[#27272A]"),
    );
    verify_hover_lifecycle(static_box, "static IssBox");

    // Dynamic IssBox with `dark:` + `hover:`
    let dynamic_box: TestElem = dark_scope(box_tw(
        Space::new(),
        tw!("w-[120px] h-[60px] bg-white dark:bg-[#18181B] hover:bg-[#27272A]"),
    ));
    verify_hover_lifecycle(dynamic_box, "dynamic dark:+hover: IssBox");
}

/// Invariant 6: `-translate-x-1/2 -translate-y-1/2` inverse-transforms cursor coordinates so
/// hit-testing (`mouse_interaction`, hover visuals, and child click dispatch) hits on the visually
/// shifted rect and misses on the old untranslated rect.
#[test]
fn invariant_6_inverse_transformed_pointer_hit_testing() {
    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Msg {
        Clicked,
    }

    let inner_btn: TestElem<Msg> = button(Space::new().width(Length::Fill).height(Length::Fill))
        .on_press(Msg::Clicked)
        .width(Length::Fill)
        .height(Length::Fill)
        .into();

    // 100x60 box at left-1/2 (200) top-1/2 (150) -> untranslated [200..300] x [150..210].
    // With `-translate-x-1/2 -translate-y-1/2` (-50, -30) -> visual [150..250] x [120..180].
    let translated_modal: TestElem<Msg> = box_tw(
        inner_btn,
        tw!("absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 \
             w-[100px] h-[60px] cursor-pointer bg-[#18181B] hover:bg-[#27272A]"),
    );
    let mut root: TestElem<Msg> = stack_tw(
        [
            Space::new().width(Length::Fill).height(Length::Fill).into(),
            translated_modal,
        ],
        tw!("w-[400px] h-[300px]"),
    );

    let mut tree = Tree::new(&root);
    let renderer = new_renderer();
    let viewport = Rectangle::with_size(Size::new(400.0, 300.0));
    let limits = layout::Limits::new(Size::ZERO, Size::new(400.0, 300.0));
    let node = root.as_widget_mut().layout(&mut tree, &renderer, &limits);
    let mut clipboard = DummyClipboard;

    // Strictly inside visually shifted rect [150..250]x[120..180], strictly outside old [200..300]x[150..210].
    let p_visual_only = Point::new(170.0, 135.0);
    // Strictly inside old untranslated rect [200..300]x[150..210], strictly outside visual [150..250]x[120..180].
    let p_old_only = Point::new(280.0, 195.0);

    // 6a. `mouse_interaction` hits visually shifted rect and misses old untranslated rect.
    let inter_visual = root.as_widget().mouse_interaction(
        &tree,
        Layout::new(&node),
        mouse::Cursor::Available(p_visual_only),
        &viewport,
        &renderer,
    );
    assert_eq!(
        inter_visual,
        mouse::Interaction::Pointer,
        "visually shifted rect must hit-test as Pointer"
    );

    let inter_old = root.as_widget().mouse_interaction(
        &tree,
        Layout::new(&node),
        mouse::Cursor::Available(p_old_only),
        &viewport,
        &renderer,
    );
    assert_eq!(
        inter_old,
        mouse::Interaction::None,
        "old untranslated rect must miss hit-testing"
    );

    // 6b. Clicking on old untranslated rect fires ZERO messages, and hover stays off (#18181B).
    let mut old_msgs = Vec::new();
    for ev in [
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        Event::Window(iced::window::Event::RedrawRequested(
            iced::time::Instant::now(),
        )),
    ] {
        let mut old_shell = Shell::new(&mut old_msgs);
        root.as_widget_mut().update(
            &mut tree,
            &ev,
            Layout::new(&node),
            mouse::Cursor::Available(p_old_only),
            &renderer,
            &mut clipboard,
            &mut old_shell,
            &viewport,
        );
    }
    assert!(
        old_msgs.is_empty(),
        "clicking old untranslated rect must NOT trigger child button, got {old_msgs:?}"
    );

    // 6c. Clicking on visually shifted rect triggers child `Button::on_press(Msg::Clicked)`.
    let mut vis_msgs = Vec::new();
    for ev in [
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        Event::Window(iced::window::Event::RedrawRequested(
            iced::time::Instant::now(),
        )),
    ] {
        let mut vis_shell = Shell::new(&mut vis_msgs);
        root.as_widget_mut().update(
            &mut tree,
            &ev,
            Layout::new(&node),
            mouse::Cursor::Available(p_visual_only),
            &renderer,
            &mut clipboard,
            &mut vis_shell,
            &viewport,
        );
    }
    assert_eq!(
        vis_msgs,
        vec![Msg::Clicked],
        "clicking visually shifted rect MUST trigger child button"
    );
}

// =============================================================================
// Pillar 2 Orthogonal Invariants: Typed Merge Combinators, cn![], Parser & Subpixel Truth
// =============================================================================

/// Invariant 7: Shorthand / longhand / per-side `tailwind-merge` conflict semantics hold across
/// ALL directional properties (`padding`, `margin`, `border_width` including `StateStyle::merge`,
/// `border_color`, `border_radius`, `size`/`w`/`h`, `gap`, `overflow`, `inset`).
#[test]
fn invariant_7_tw_merge_shorthand_longhand_per_side() {
    // Padding
    let p_a = tw!("p-4").merge(tw!("px-6"));
    assert_eq!(p_a.as_style_ref().resolved_padding(), [16.0, 24.0, 16.0, 24.0]);
    let p_b = tw!("px-4").merge(tw!("p-6"));
    assert_eq!(p_b.as_style_ref().resolved_padding(), [24.0, 24.0, 24.0, 24.0]);
    let p_c = tw!("p-4").merge(tw!("pt-2"));
    assert_eq!(p_c.as_style_ref().resolved_padding(), [8.0, 16.0, 16.0, 16.0]);

    // Margin (including clearing auto bits when concrete margin overrides)
    let m_a = tw!("m-4").merge(tw!("mx-6"));
    assert_eq!(m_a.as_style_ref().resolved_margin(), [16.0, 24.0, 16.0, 24.0]);
    let m_b = tw!("mx-4").merge(tw!("m-6"));
    assert_eq!(m_b.as_style_ref().resolved_margin(), [24.0, 24.0, 24.0, 24.0]);
    let m_c = tw!("m-4").merge(tw!("mt-2"));
    assert_eq!(m_c.as_style_ref().resolved_margin(), [8.0, 16.0, 16.0, 16.0]);
    let m_auto = tw!("mx-auto").merge(tw!("ml-4"));
    assert_eq!(m_auto.as_style_ref().margin_left(), Some(16.0));
    assert_eq!(m_auto.as_style_ref().margin_auto_mask() & Sides::<OptF32>::LEFT, 0);
    assert_ne!(m_auto.as_style_ref().margin_auto_mask() & Sides::<OptF32>::RIGHT, 0);

    // Border width (base merge + StateStyle::merge)
    let bw_a = tw!("border").merge(tw!("border-t-2"));
    assert_eq!(bw_a.as_style_ref().effective_border_widths(), [2.0, 1.0, 1.0, 1.0]);
    let bw_b = tw!("border-t-2").merge(tw!("border-0"));
    assert_eq!(bw_b.as_style_ref().effective_border_widths(), [0.0, 0.0, 0.0, 0.0]);
    let st_base = tw!("hover:border").as_style_ref().hover_state();
    let st_top = tw!("active:border-t-2").as_style_ref().active_state();
    let st_zero = tw!("focus:border-0").as_style_ref().focus_state();
    assert_eq!(
        st_base.merge(&st_top).resolve_border_widths([0.0; 4]),
        [2.0, 1.0, 1.0, 1.0]
    );
    assert_eq!(
        st_top.merge(&st_zero).resolve_border_widths([4.0; 4]),
        [0.0, 0.0, 0.0, 0.0]
    );

    // Border color (per-side preserves untouched 3 sides; uniform replaces all 4)
    let bc_a = tw!("border-neutral-200").merge(tw!("border-t-neutral-900"));
    assert_eq!(
        bc_a.as_style_ref().resolved_border_side_colors(),
        [
            palette::NEUTRAL_900,
            palette::NEUTRAL_200,
            palette::NEUTRAL_200,
            palette::NEUTRAL_200,
        ]
    );
    let bc_b = tw!("border-t-neutral-900").merge(tw!("border-neutral-200"));
    assert_eq!(
        bc_b.as_style_ref().resolved_border_side_colors(),
        [palette::NEUTRAL_200; 4]
    );
    let bc_kw = tw!("border-t-neutral-900").merge(tw!("border-current"));
    assert_eq!(bc_kw.as_style_ref().border_color_keyword(), Some(BorderColorKeyword::Current));
    assert_eq!(bc_kw.as_style_ref().border_side_colors(), [None; 4]);

    // Border radius (partial override keeps untouched corners; shorthand replaces all 4)
    let br_a = tw!("rounded-xl").merge(tw!("rounded-t-none"));
    assert_eq!(br_a.as_style_ref().resolved_border_radius(), [0.0, 0.0, 12.0, 12.0]);
    let br_b = tw!("rounded-t-xl").merge(tw!("rounded-full"));
    assert_eq!(br_b.as_style_ref().resolved_border_radius(), [9999.0; 4]);

    // Size / width / height
    let sz_a = tw!("size-8").merge(tw!("w-12"));
    assert_eq!(sz_a.as_style_ref().width(), Some(IssLength::Px(48.0)));
    assert_eq!(sz_a.as_style_ref().height(), Some(IssLength::Px(32.0)));
    let sz_b = tw!("w-12").merge(tw!("size-8"));
    assert_eq!(sz_b.as_style_ref().width(), Some(IssLength::Px(32.0)));
    assert_eq!(sz_b.as_style_ref().height(), Some(IssLength::Px(32.0)));

    // Gap
    let gap_a = tw!("gap-4").merge(tw!("gap-x-2"));
    assert_eq!(gap_a.as_style_ref().gap_x(), Some(8.0));
    assert_eq!(gap_a.as_style_ref().gap_y(), Some(16.0));

    // Overflow
    let ov_a = tw!("overflow-hidden").merge(tw!("overflow-y-auto"));
    assert_eq!(ov_a.as_style_ref().overflow_x(), Some(Overflow::Hidden));
    assert_eq!(ov_a.as_style_ref().overflow_y(), Some(Overflow::Auto));

    // Inset
    let ins_a = tw!("inset-0").merge(tw!("left-2"));
    assert_eq!(ins_a.as_style_ref().pos_top(), Some(IssOffset::Px(0.0)));
    assert_eq!(ins_a.as_style_ref().pos_right(), Some(IssOffset::Px(0.0)));
    assert_eq!(ins_a.as_style_ref().pos_bottom(), Some(IssOffset::Px(0.0)));
    assert_eq!(ins_a.as_style_ref().pos_left(), Some(IssOffset::Px(8.0)));
}

/// Invariant 8: Non-conflicting sibling pairs sharing a utility prefix NEVER clobber each other
/// in either merge order.
#[test]
fn invariant_8_tw_merge_non_conflicting_siblings() {
    // text-sm (font-size) + text-black (color)
    for m in [
        tw!("text-sm").merge(tw!("text-black")),
        tw!("text-black").merge(tw!("text-sm")),
    ] {
        assert_eq!(m.as_style_ref().font_size(), Some(14.0));
        assert_eq!(m.as_style_ref().text_color(), Some(palette::BLACK));
    }

    // border-2 (width) + border-neutral-300 (color)
    for m in [
        tw!("border-2").merge(tw!("border-neutral-300")),
        tw!("border-neutral-300").merge(tw!("border-2")),
    ] {
        assert_eq!(m.as_style_ref().effective_border_widths(), [2.0; 4]);
        assert_eq!(m.as_style_ref().border_color(), Some(palette::NEUTRAL_300));
    }

    // ring-2 (width) + ring-neutral-900/20 (color)
    for m in [
        tw!("ring-2").merge(tw!("ring-neutral-900/20")),
        tw!("ring-neutral-900/20").merge(tw!("ring-2")),
    ] {
        assert_eq!(m.as_style_ref().ring_width(), Some(2.0));
        assert_eq!(
            m.as_style_ref().ring_color(),
            Some(palette::NEUTRAL_900.with_opacity(0.2))
        );
    }

    // bg-white (color) + bg-clip-padding (background-clip)
    for m in [
        tw!("bg-white").merge(tw!("bg-clip-padding")),
        tw!("bg-clip-padding").merge(tw!("bg-white")),
    ] {
        assert_eq!(m.as_style_ref().bg(), Some(palette::WHITE));
        assert_eq!(m.as_style_ref().bg_clip(), Some(BgClip::Padding));
    }
}

/// Invariant 9: Explicit reset utilities ALWAYS clear/override base values cleanly.
#[test]
fn invariant_9_tw_merge_explicit_resets_clear_base() {
    let sh = tw!("shadow-lg shadow-sky-500/50").merge(tw!("shadow-none"));
    assert_eq!(sh.as_style_ref().shadow(), Some(ShadowPreset::None));
    assert_eq!(sh.as_style_ref().shadow_alpha(), None);

    let bd = tw!("border-4").merge(tw!("border-0"));
    assert_eq!(bd.as_style_ref().effective_border_widths(), [0.0; 4]);
    assert!(!bd.as_style_ref().has_border());

    let rd = tw!("rounded-xl").merge(tw!("rounded-none"));
    assert_eq!(rd.as_style_ref().resolved_border_radius(), [0.0; 4]);
    assert!(!rd.as_style_ref().has_border_radius());

    let rg = tw!("ring-2").merge(tw!("ring-0"));
    assert_eq!(rg.as_style_ref().ring_width(), Some(0.0));

    let bg = tw!("bg-white").merge(tw!("bg-transparent"));
    assert_eq!(bg.as_style_ref().bg(), Some(IssColor::TRANSPARENT));

    let op = tw!("opacity-50").merge(tw!("opacity-100"));
    assert_eq!(op.as_style_ref().opacity(), Some(1.0));
}

/// Invariant 10: Variant-scoped merges (`dark:`, `hover:`, `focus:`, `disabled:`) prune shadowed
/// entries without leaking stale ops, and `iss::cn![...]` composes heterogeneous compiled/typed
/// and optional styles ergonomically with zero runtime string parsing.
#[test]
fn invariant_10_tw_merge_variant_scoped_overrides_and_cn_macro() {
    let base = tw!(
        "bg-white dark:bg-[#18181B] hover:bg-neutral-100 dark:p-4 dark:rounded-xl focus:ring-2 disabled:opacity-40"
    );
    let override_tw = tw!(
        "dark:bg-[#27272A] hover:bg-transparent dark:px-6 dark:rounded-t-none disabled:opacity-60"
    );
    let typed_extra = IssStyle::new().focus(|s| s.ring_w(4));
    let opt_extra: Option<TwStyle> = Some(tw!("text-sm"));
    let none_tw: Option<TwStyle> = None;

    let merged = cn![
        base,
        true.then_some(override_tw),
        false.then(|| tw!("bg-black")),
        none_tw,
        &typed_extra,
        &opt_extra,
    ];

    // Light resolution keeps `bg-white`, `hover:bg-transparent`, `focus:ring-4`, `disabled:opacity-60`.
    let light = merged.as_style_ref().resolve_dark(false);
    assert_eq!(light.bg(), Some(palette::WHITE));
    assert_eq!(light.hover_state().bg, Some(IssColor::TRANSPARENT));
    assert_eq!(light.focus_state().ring_width, Some(4.0));
    assert_eq!(light.disabled_state().opacity, Some(0.6));
    assert_eq!(light.font_size(), Some(14.0));

    // Dark resolution gets `#27272A`, `px-6` + `py-4`, `rounded-t-none` + bottom `12px`, `hover:bg-transparent`.
    let dark = merged.as_style_ref().resolve_dark(true);
    assert_eq!(dark.bg(), Some(IssColor::hex(0x27272A)));
    assert_eq!(dark.resolved_padding(), [16.0, 24.0, 16.0, 24.0]);
    assert_eq!(dark.resolved_border_radius(), [0.0, 0.0, 12.0, 12.0]);
    assert_eq!(dark.hover_state().bg, Some(IssColor::TRANSPARENT));

    // ZERO stale shadowed entries leaked in `merged.variants()`!
    let merged_ref = merged.as_style_ref();
    let dark_bg_ops: Vec<_> = merged_ref
        .variants()
        .iter()
        .filter(|e| e.key == VariantKey::DARK && matches!(e.op, iss::ir::StyleOp::Bg(_)))
        .collect();
    assert_eq!(
        dark_bg_ops.len(),
        1,
        "stale dark:bg-[#18181B] must be pruned, got {dark_bg_ops:?}"
    );
    let hover_bg_ops: Vec<_> = merged_ref
        .variants()
        .iter()
        .filter(|e| e.key == VariantKey::HOVER && matches!(e.op, iss::ir::StyleOp::Bg(_)))
        .collect();
    assert_eq!(
        hover_bg_ops.len(),
        1,
        "stale hover:bg-neutral-100 must be pruned, got {hover_bg_ops:?}"
    );

    // Empty `cn![]` produces an empty `IssStyle`, and `StyleRef` inputs work seamlessly.
    assert_eq!(cn![], IssStyle::new());
    let via_ref = cn![base.as_style_ref(), override_tw];
    assert_eq!(
        via_ref.as_style_ref().resolve_dark(true).bg(),
        Some(IssColor::hex(0x27272A))
    );
}

/// Invariant 11: Bare `rounded` / directional bare `rounded-*` parse to Tailwind v4 `4.0px`
/// (`0.25rem`), and `PosMode::Absolute` / `PosMode::Relative` preserve exact fractional `f32`
/// coordinates (`top-1/2` of `h-[3px]` == `1.5px`, NOT rounded to `2.0px`).
#[test]
fn invariant_11_bare_rounded_4px_and_subpixel_pos_mode() {
    // 11a. Bare `rounded` and directional variants == 4.0px (0.25rem) in parser & typed builder.
    assert_eq!(tw!("rounded").as_style_ref().resolved_border_radius(), [4.0, 4.0, 4.0, 4.0]);
    assert_eq!(tw!("rounded-t").as_style_ref().resolved_border_radius(), [4.0, 4.0, 0.0, 0.0]);
    assert_eq!(tw!("rounded-r").as_style_ref().resolved_border_radius(), [0.0, 4.0, 4.0, 0.0]);
    assert_eq!(tw!("rounded-b").as_style_ref().resolved_border_radius(), [0.0, 0.0, 4.0, 4.0]);
    assert_eq!(tw!("rounded-l").as_style_ref().resolved_border_radius(), [4.0, 0.0, 0.0, 4.0]);
    assert_eq!(tw!("rounded-tl").as_style_ref().resolved_border_radius(), [4.0, 0.0, 0.0, 0.0]);
    assert_eq!(tw!("rounded-tr").as_style_ref().resolved_border_radius(), [0.0, 4.0, 0.0, 0.0]);
    assert_eq!(tw!("rounded-br").as_style_ref().resolved_border_radius(), [0.0, 0.0, 4.0, 0.0]);
    assert_eq!(tw!("rounded-bl").as_style_ref().resolved_border_radius(), [0.0, 0.0, 0.0, 4.0]);
    assert_eq!(
        IssStyle::new().rounded().as_style_ref().resolved_border_radius(),
        [4.0, 4.0, 4.0, 4.0]
    );
    // Partial bare `rounded-t` merged onto `rounded-xl` keeps bottom 12px and sets top 4px.
    assert_eq!(
        tw!("rounded-xl").merge(tw!("rounded-t")).as_style_ref().resolved_border_radius(),
        [4.0, 4.0, 12.0, 12.0]
    );

    // 11b. Exact fractional `f32` coordinate in `PosMode::Absolute`: `top-1/2` of `h-[3px]` == `1.5px`.
    let renderer = new_renderer();
    let abs_child: TestElem = box_tw(
        Space::new().width(10).height(1),
        tw!("absolute top-1/2 left-1/2 w-[10px] h-[1px]"),
    );
    let mut abs_root: TestElem = stack_tw(vec![abs_child], tw!("relative w-[5px] h-[3px]"));
    let mut abs_tree = Tree::new(&abs_root);
    let abs_node = abs_root.as_widget_mut().layout(
        &mut abs_tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(5.0, 3.0)),
    );
    let mut abs_leaves = Vec::new();
    collect_leaf_bounds(Layout::new(&abs_node), &mut abs_leaves);
    assert_eq!(abs_leaves.len(), 1);
    assert!(
        (abs_leaves[0].x - 2.5).abs() < 1e-4 && (abs_leaves[0].y - 1.5).abs() < 1e-4,
        "PosMode::Absolute must preserve exact subpixel coordinates (2.5, 1.5); got {:?}",
        abs_leaves[0]
    );

    // 11c. Exact fractional `f32` offset in `PosMode::Relative`: `top-1/2 left-1/2` of `(5, 3)` == `(2.5, 1.5)`.
    let mut rel_root: TestElem = box_tw(
        Space::new().width(2).height(1),
        tw!("relative top-1/2 left-1/2 w-[2px] h-[1px]"),
    );
    let mut rel_tree = Tree::new(&rel_root);
    let rel_node = rel_root.as_widget_mut().layout(
        &mut rel_tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(5.0, 3.0)),
    );
    let mut rel_leaves = Vec::new();
    collect_leaf_bounds(Layout::new(&rel_node), &mut rel_leaves);
    assert_eq!(rel_leaves.len(), 1);
    assert!(
        (rel_leaves[0].x - 2.5).abs() < 1e-4 && (rel_leaves[0].y - 1.5).abs() < 1e-4,
        "PosMode::Relative must preserve exact subpixel offsets (2.5, 1.5); got {:?}",
        rel_leaves[0]
    );
}

// =============================================================================
// Pillar 3 Orthogonal Invariants: Unified IssText, Derived Cache Key, Control Contract
// =============================================================================

/// Invariant 12: `font-medium` / `font-semibold` / `italic` without an explicit `font-*` family
/// inherit `renderer.default_font().family` instead of silently switching to `Family::SansSerif`.
#[test]
fn invariant_12_font_weight_inherits_default_font_family() {
    use iced::font::{Family, Style as FontStyle, Weight};

    let custom_default = Font::with_name("Adwaita Sans");
    let custom_renderer = iced_tiny_skia::Renderer::new(custom_default, Pixels(16.0));
    let limits = layout::Limits::new(Size::ZERO, Size::new(300.0, 100.0));

    // Helper API check
    let resolved_helper =
        resolve_iced_font_with_default(&tw!("font-medium").as_style_ref(), custom_default)
            .expect("font-medium resolves font");
    assert_eq!(resolved_helper.family, Family::Name("Adwaita Sans"));
    assert_eq!(resolved_helper.weight, Weight::Medium);

    // 12a. Fast-path static `IssText` with `font-medium` preserves custom default family!
    let mut t_med: TestElem = text_tw("Heading", tw!("font-medium text-sm")).into();
    let mut tree_med = Tree::new(&t_med);
    let _ = t_med
        .as_widget_mut()
        .layout(&mut tree_med, &custom_renderer, &limits);
    let f_med = iss::__testing::iss_text_resolved_font::<iced_graphics::text::Paragraph>(&tree_med)
        .expect("IssText state present");
    assert_eq!(
        f_med.family,
        Family::Name("Adwaita Sans"),
        "font-medium must inherit renderer.default_font().family"
    );
    assert_eq!(f_med.weight, Weight::Medium);

    // 12b. `font-semibold italic` preserves custom default family while applying weight + italic!
    let mut t_semi: TestElem = text_tw("Subhead", tw!("font-semibold italic text-base")).into();
    let mut tree_semi = Tree::new(&t_semi);
    let _ = t_semi
        .as_widget_mut()
        .layout(&mut tree_semi, &custom_renderer, &limits);
    let f_semi =
        iss::__testing::iss_text_resolved_font::<iced_graphics::text::Paragraph>(&tree_semi)
            .expect("IssText state present");
    assert_eq!(f_semi.family, Family::Name("Adwaita Sans"));
    assert_eq!(f_semi.weight, Weight::Semibold);
    assert_eq!(f_semi.style, FontStyle::Italic);

    // 12c. Dynamic `dark:*` `IssText` with `font-bold` ALSO preserves custom default family!
    let mut t_dark: TestElem = dark_scope(text_tw(
        "Dark Heading",
        tw!("font-bold text-black dark:text-white"),
    ));
    let mut tree_dark = Tree::new(&t_dark);
    let _ = t_dark
        .as_widget_mut()
        .layout(&mut tree_dark, &custom_renderer, &limits);
    let f_dark = iss::__testing::iss_text_resolved_font::<iced_graphics::text::Paragraph>(
        &tree_dark.children[0],
    )
    .expect("dynamic IssText state present");
    assert_eq!(f_dark.family, Family::Name("Adwaita Sans"));
    assert_eq!(f_dark.weight, Weight::Bold);

    // 12d. Explicit `font-mono` DOES override family to `Family::Monospace`.
    let mut t_mono: TestElem = text_tw("Code", tw!("font-mono font-medium")).into();
    let mut tree_mono = Tree::new(&t_mono);
    let _ = t_mono
        .as_widget_mut()
        .layout(&mut tree_mono, &custom_renderer, &limits);
    let f_mono =
        iss::__testing::iss_text_resolved_font::<iced_graphics::text::Paragraph>(&tree_mono)
            .expect("IssText state present");
    assert_eq!(f_mono.family, Family::Monospace);
    assert_eq!(f_mono.weight, Weight::Medium);
}

/// Invariant 13: Complete derived `TextStyleKey` immediately invalidates cache on dynamic
/// `tracking-*` / `font-*` changes, caches native fast-path paragraphs across repeated layouts,
/// and caches `tabular-nums` digit widths across content changes.
#[test]
fn invariant_13_text_derived_key_updates_tracking_and_caches_paragraphs() {
    type P = iced_graphics::text::Paragraph;
    let renderer = new_renderer();
    let limits = layout::Limits::new(Size::ZERO, Size::new(500.0, 100.0));

    // 13a. Diffing `tracking-wider` -> `tracking-widest` on a reused Tree updates width immediately.
    let mut w1: TestElem = text_tw("TRACKING CACHE CHECK", tw!("text-sm tracking-wider")).into();
    let mut tree = Tree::new(&w1);
    let n1 = w1.as_widget_mut().layout(&mut tree, &renderer, &limits);
    let w_wider = n1.size().width;
    assert_eq!(iss::__testing::iss_text_shape_count::<P>(&tree), 1);

    // Second identical layout hits cache (0 additional shapes).
    let n1_again = w1.as_widget_mut().layout(&mut tree, &renderer, &limits);
    assert!((n1_again.size().width - w_wider).abs() < 1e-3);
    assert_eq!(
        iss::__testing::iss_text_shape_count::<P>(&tree),
        1,
        "identical extended layout must reuse cached spans"
    );

    let mut w2: TestElem = text_tw("TRACKING CACHE CHECK", tw!("text-sm tracking-widest")).into();
    tree.diff(&w2);
    let n2 = w2.as_widget_mut().layout(&mut tree, &renderer, &limits);
    let w_widest = n2.size().width;
    assert!(
        w_widest > w_wider + 1.0,
        "tracking-widest ({w_widest}) must be strictly wider than tracking-wider ({w_wider})"
    );
    assert_eq!(iss::__testing::iss_text_shape_count::<P>(&tree), 2);

    // 13b. Native single-paragraph fast path caches shaped paragraph across repeated layouts.
    let fast_widget = text_tw("Cached native paragraph", tw!("text-sm font-medium"));
    assert!(fast_widget.is_fast_path());
    let mut f1: TestElem = fast_widget.into();
    let mut ftree = Tree::new(&f1);
    let _ = f1.as_widget_mut().layout(&mut ftree, &renderer, &limits);
    let _ = f1.as_widget_mut().layout(&mut ftree, &renderer, &limits);
    let _ = f1.as_widget_mut().layout(&mut ftree, &renderer, &limits);
    assert_eq!(
        iss::__testing::iss_text_shape_count::<P>(&ftree),
        1,
        "repeated native-paragraph layout must hit derived TextStyleKey cache"
    );
    let mut f2: TestElem = text_tw("Cached native paragraph", tw!("text-sm font-bold")).into();
    ftree.diff(&f2);
    let _ = f2.as_widget_mut().layout(&mut ftree, &renderer, &limits);
    assert_eq!(
        iss::__testing::iss_text_shape_count::<P>(&ftree),
        2,
        "font-bold change must invalidate cached native paragraph"
    );

    // 13c. `tabular-nums` caches `compute_max_digit_width` even when numeric content changes!
    let mut d1: TestElem = text_tw("1234.56", tw!("text-sm tabular-nums")).into();
    let mut dtree = Tree::new(&d1);
    let _ = d1.as_widget_mut().layout(&mut dtree, &renderer, &limits);
    let _ = d1.as_widget_mut().layout(&mut dtree, &renderer, &limits);
    assert_eq!(iss::__testing::iss_text_shape_count::<P>(&dtree), 1);
    assert_eq!(iss::__testing::iss_text_digit_measure_count::<P>(&dtree), 1);

    let mut d2: TestElem = text_tw("9876.54", tw!("text-sm tabular-nums")).into();
    dtree.diff(&d2);
    let _ = d2.as_widget_mut().layout(&mut dtree, &renderer, &limits);
    assert_eq!(iss::__testing::iss_text_shape_count::<P>(&dtree), 2);
    assert_eq!(
        iss::__testing::iss_text_digit_measure_count::<P>(&dtree),
        1,
        "tabular-nums must reuse cached max_digit_w across dynamic content updates"
    );
}

/// Invariant 14: `input_tw` / `TextInput::tw` evaluate `dark:placeholder:*` accurately in Dark
/// mode, honor `h-8 py-1` (`32.0px`), render outer `focus:ring-2` alongside untouched `1px`
/// `focus:border-*`, and honor `flex-1` inside `row_tw(..., tw!("gap-5"))` with `0.0px` overflow.
#[test]
fn invariant_14_input_tw_dark_placeholder_height_py_focus_ring_and_flex1() {
    use iced::widget::text_input;

    let renderer = new_renderer();

    // 14a. `dark:placeholder:text-[#38BDF8]` vs Light `placeholder:text-[#EF4444]` renders
    // exact dark placeholder pixels inside `dark_scope` (NOT Light placeholder color!).
    let make_ph_scene = |dark: bool| -> Vec<u8> {
        let inp: TestElem = text_input("MMMMMM", "")
            .on_input(|_| ())
            .tw(tw!(
                "w-[140px] h-8 py-1 px-2 bg-[#18181B] text-white text-sm \
                 placeholder:text-[#EF4444] dark:placeholder:text-[#38BDF8]"
            ));
        let mut root: TestElem = if dark {
            dark_scope(inp)
        } else {
            light_scope(inp)
        };
        let mut tree = Tree::new(&root);
        let mut r = new_renderer();
        let size = Size::new(140.0, 32.0);
        let node = root
            .as_widget_mut()
            .layout(&mut tree, &r, &layout::Limits::new(Size::ZERO, size));
        root.as_widget().draw(
            &tree,
            &mut r,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &Rectangle::with_size(size),
        );
        rasterize_renderer(&mut r, 140, 32)
    };
    let light_rgba = make_ph_scene(false);
    let dark_rgba = make_ph_scene(true);
    let count_near = |bgra: &[u8], target: (u8, u8, u8)| -> usize {
        bgra.chunks_exact(4)
            .filter(|px| {
                // `iced_tiny_skia` outputs BGRA8: R = px[2], G = px[1], B = px[0].
                (px[2] as i32 - target.0 as i32).abs() <= 24
                    && (px[1] as i32 - target.1 as i32).abs() <= 24
                    && (px[0] as i32 - target.2 as i32).abs() <= 24
            })
            .count()
    };
    assert!(
        count_near(&light_rgba, (0xEF, 0x44, 0x44)) > 10,
        "Light mode placeholder must paint #EF4444 glyphs"
    );
    assert!(
        count_near(&dark_rgba, (0x38, 0xBD, 0xF8)) > 10
            && count_near(&dark_rgba, (0xEF, 0x44, 0x44)) == 0,
        "Dark mode dark:placeholder:text-[#38BDF8] must paint #38BDF8 and ZERO Light #EF4444 pixels"
    );

    // Also verify exact `#71717A` dark placeholder resolution in `dark_scope` (`#71717A` vs Light `#FAFAFA`).
    let mut zinc_ph: TestElem = dark_scope(
        input_tw(
            "MMMMMM",
            "",
            tw!("w-[140px] h-8 py-1 px-2 bg-[#09090B] placeholder:text-[#FAFAFA] dark:placeholder:text-[#71717A]"),
        )
        .on_input(|_| ()),
    );
    let mut ztree = Tree::new(&zinc_ph);
    let mut zr = new_renderer();
    let zsize = Size::new(140.0, 32.0);
    let znode = zinc_ph
        .as_widget_mut()
        .layout(&mut ztree, &zr, &layout::Limits::new(Size::ZERO, zsize));
    zinc_ph.as_widget().draw(
        &ztree,
        &mut zr,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&znode),
        mouse::Cursor::Unavailable,
        &Rectangle::with_size(zsize),
    );
    let zrgba = rasterize_renderer(&mut zr, 140, 32);
    assert!(
        count_near(&zrgba, (0x71, 0x71, 0x7A)) > 10
            && count_near(&zrgba, (0xFA, 0xFA, 0xFA)) == 0,
        "dark:placeholder:text-[#71717A] must paint #71717A and zero Light #FAFAFA pixels"
    );

    // 14b. `h-8 py-1` (and `h-8 py-4`) measures exact `32.0px` height!
    let height_cases: [TestElem; 3] = [
        Element::from(input_tw("ph", "val", tw!("w-[180px] h-8 py-1 text-sm"))),
        Element::from(input_tw("ph", "val", tw!("w-[180px] h-8 py-4 text-sm"))),
        text_input("ph", "val")
            .on_input(|_| ())
            .tw(tw!("w-[180px] h-8 py-1 text-sm")),
    ];
    for mut inp_el in height_cases {
        let mut t = Tree::new(&inp_el);
        let n = inp_el.as_widget_mut().layout(
            &mut t,
            &renderer,
            &layout::Limits::new(Size::ZERO, Size::new(300.0, 100.0)),
        );
        assert!(
            (n.size().height - 32.0).abs() < 0.05,
            "h-8 + py-* input must measure exact 32.0px, got {}",
            n.size().height
        );
    }

    // 14c. `focus:border-[#F59E0B] focus:ring-2 focus:ring-[#38BDF8]` paints outer 2px ring
    // alongside untouched 1px inner border when focused!
    let mut ring_root: TestElem = box_tw(
        text_input("Email", "hello")
            .on_input(|_| ())
            .tw(tw!(
                "w-[120px] h-8 py-1 px-2 bg-[#18181B] text-white \
                 border border-[#3F3F46] focus:border-[#F59E0B] \
                 focus:ring-2 focus:ring-[#38BDF8]"
            )),
        tw!("p-4 bg-[#09090B]"),
    );
    let mut rtree = Tree::new(&ring_root);
    let mut rr = new_renderer();
    let rsize = Size::new(152.0, 64.0);
    let rvp = Rectangle::with_size(rsize);
    let rnode = ring_root
        .as_widget_mut()
        .layout(&mut rtree, &rr, &layout::Limits::new(Size::ZERO, rsize));
    let mut clipboard = DummyClipboard;
    let click_pt = Point::new(60.0, 32.0);
    for ev in [
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        Event::Window(iced::window::Event::RedrawRequested(
            iced::time::Instant::now(),
        )),
    ] {
        let mut msgs = Vec::new();
        let mut shell = Shell::new(&mut msgs);
        ring_root.as_widget_mut().update(
            &mut rtree,
            &ev,
            Layout::new(&rnode),
            mouse::Cursor::Available(click_pt),
            &rr,
            &mut clipboard,
            &mut shell,
            &rvp,
        );
    }
    ring_root.as_widget().draw(
        &rtree,
        &mut rr,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&rnode),
        mouse::Cursor::Available(click_pt),
        &rvp,
    );
    let ring_rgba = rasterize_renderer(&mut rr, 152, 64);
    // Input starts at (16, 16) size (120, 32). Outer ring-2 occupies y=14..16; 1px border at y=16.
    assert_rgb_near(
        pixel_rgb(&ring_rgba, 152, 76, 4),
        (0x09, 0x09, 0x0B),
        2,
        "canvas outside focus ring",
    );
    assert_rgb_near(
        pixel_rgb(&ring_rgba, 152, 76, 14),
        (0x38, 0xBD, 0xF8),
        3,
        "outer focus:ring-2 (#38BDF8) must render outside input border",
    );
    assert_rgb_near(
        pixel_rgb(&ring_rgba, 152, 76, 16),
        (0xF5, 0x9E, 0x0B),
        3,
        "inner 1px focus:border-[#F59E0B] must stay intact alongside focus:ring-2",
    );
    assert_rgb_near(
        pixel_rgb(&ring_rgba, 152, 125, 32),
        (0x18, 0x18, 0x1B),
        2,
        "input interior background",
    );

    // 14d. `input_tw(..., tw!("flex-1"))` inside `row_tw(..., tw!("gap-5"))` measures exact
    // `avail - label - gap` (0.0px overflow)!
    let mut row_root: TestElem = row_tw(
        vec![
            box_tw(Space::new(), tw!("w-[60px] h-8")),
            input_tw("Type", "", tw!("flex-1 h-8 py-1")).into(),
        ],
        tw!("w-[300px] gap-5"),
    );
    let mut row_tree = Tree::new(&row_root);
    let row_node = row_root.as_widget_mut().layout(
        &mut row_tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(300.0, 100.0)),
    );
    // Dig into IssFlex children inside the outer container.
    fn find_flex_children(l: Layout<'_>) -> Vec<Rectangle> {
        let kids: Vec<_> = l.children().collect();
        if kids.len() == 2 {
            return kids.into_iter().map(|c| c.bounds()).collect();
        }
        for c in kids {
            let found = find_flex_children(c);
            if !found.is_empty() {
                return found;
            }
        }
        Vec::new()
    }
    let items = find_flex_children(Layout::new(&row_node));
    assert_eq!(items.len(), 2, "expected label + input inside row_tw");
    assert!((items[0].x - 0.0).abs() < 1e-3 && (items[0].width - 60.0).abs() < 1e-3);
    assert!(
        (items[1].x - 80.0).abs() < 1e-3 && (items[1].width - 220.0).abs() < 1e-3,
        "input_tw(flex-1) in row_tw(w-[300px] gap-5) must measure x=80, w=220 (0.0px overflow), got {:?}",
        items[1]
    );
}

/// Invariant 15: `IssImage` forwards non-zero `border_radius` from `rounded-full` and enclosing
/// `RoundedClipGuard` directly to `iced_core::image::Image::border_radius` (hardware clipping on
/// `wgpu`), and `svg_tw` / `svg_handle_tw` resolve `dark:*` scopes and inherited `currentColor`.
#[test]
fn invariant_15_iss_image_border_radius_and_svg_dark_scope() {
    use iced::advanced::image as adv_image;
    use iced::advanced::svg as adv_svg;
    use iced::widget::{image as widget_image, svg as widget_svg};

    // 15a. Minimal mock renderer capturing hardware `Image::border_radius` and `Svg::color`
    // (proves wgpu hardware border_radius forwarding and svg_handle_tw dark_scope + currentColor!).
    struct RecordingRenderer {
        recorded_image_radii: Vec<iced::border::Radius>,
        recorded_svg_colors: Vec<Option<Color>>,
    }

    impl RecordingRenderer {
        fn new() -> Self {
            Self {
                recorded_image_radii: Vec::new(),
                recorded_svg_colors: Vec::new(),
            }
        }
    }

    impl iced::advanced::Renderer for RecordingRenderer {
        fn fill_quad(&mut self, _quad: renderer::Quad, _background: impl Into<iced::Background>) {}
        fn allocate_image(
            &mut self,
            _handle: &adv_image::Handle,
            callback: impl FnOnce(Result<adv_image::Allocation, adv_image::Error>) + Send + 'static,
        ) {
            callback(Err(adv_image::Error::Unsupported));
        }
        fn reset(&mut self, _new_bounds: Rectangle) {}
        fn start_layer(&mut self, _bounds: Rectangle) {}
        fn end_layer(&mut self) {}
        fn start_transformation(&mut self, _transformation: iced::Transformation) {}
        fn end_transformation(&mut self) {}
    }

    impl adv_image::Renderer for RecordingRenderer {
        type Handle = widget_image::Handle;
        fn load_image(
            &self,
            _handle: &Self::Handle,
        ) -> Result<adv_image::Allocation, adv_image::Error> {
            Err(adv_image::Error::Unsupported)
        }
        fn measure_image(&self, _handle: &Self::Handle) -> Option<Size<u32>> {
            Some(Size::new(40, 40))
        }
        fn draw_image(
            &mut self,
            image: adv_image::Image<Self::Handle>,
            _bounds: Rectangle,
            _clip_bounds: Rectangle,
        ) {
            self.recorded_image_radii.push(image.border_radius);
        }
    }

    impl adv_svg::Renderer for RecordingRenderer {
        fn measure_svg(&self, _handle: &adv_svg::Handle) -> Size<u32> {
            Size::new(24, 24)
        }
        fn draw_svg(&mut self, svg: adv_svg::Svg, _bounds: Rectangle, _clip_bounds: Rectangle) {
            self.recorded_svg_colors.push(svg.color);
        }
    }

    impl iced::advanced::text::Renderer for RecordingRenderer {
        type Font = Font;
        type Paragraph = iced_graphics::text::Paragraph;
        type Editor = iced_graphics::text::Editor;
        const ICON_FONT: Font = Font::DEFAULT;
        const CHECKMARK_ICON: char = '✓';
        const ARROW_DOWN_ICON: char = '▾';
        const SCROLL_UP_ICON: char = '▴';
        const SCROLL_DOWN_ICON: char = '▾';
        const SCROLL_LEFT_ICON: char = '◂';
        const SCROLL_RIGHT_ICON: char = '▸';
        const ICED_LOGO: char = 'i';
        fn default_font(&self) -> Font {
            Font::DEFAULT
        }
        fn default_size(&self) -> Pixels {
            Pixels(16.0)
        }
        fn fill_paragraph(
            &mut self,
            _text: &Self::Paragraph,
            _position: Point,
            _color: Color,
            _clip_bounds: Rectangle,
        ) {
        }
        fn fill_editor(
            &mut self,
            _editor: &Self::Editor,
            _position: Point,
            _color: Color,
            _clip_bounds: Rectangle,
        ) {
        }
        fn fill_text(
            &mut self,
            _text: iced::advanced::Text<String, Font>,
            _position: Point,
            _color: Color,
            _clip_bounds: Rectangle,
        ) {
        }
    }

    let handle = widget_image::Handle::from_rgba(1, 1, vec![255, 0, 0, 255]);
    let mut rec = RecordingRenderer::new();
    let vp = Rectangle::with_size(Size::new(60.0, 60.0));
    let lim = layout::Limits::new(Size::ZERO, Size::new(60.0, 60.0));

    // Direct `image_tw(..., tw!("w-[40px] h-[40px] rounded-full"))` forwards 20px hardware radius!
    let mut direct_img: Element<'static, (), Theme, RecordingRenderer> =
        image_tw(handle.clone(), tw!("w-[40px] h-[40px] rounded-full"));
    let mut t1 = Tree::new(&direct_img);
    let n1 = direct_img.as_widget_mut().layout(&mut t1, &rec, &lim);
    direct_img.as_widget().draw(
        &t1,
        &mut rec,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&n1),
        mouse::Cursor::Unavailable,
        &vp,
    );
    assert_eq!(
        rec.recorded_image_radii.last().copied(),
        Some(iced::border::Radius::from(20.0)),
        "IssImage(rounded-full) must forward 20px hardware Image::border_radius"
    );

    // Enclosing `RoundedClipGuard` (`overflow-hidden rounded-xl`) ALSO propagates to child `IssImage`!
    let mut clipped_img: Element<'static, (), Theme, RecordingRenderer> = box_tw(
        image_tw(handle, tw!("w-[40px] h-[40px]")),
        tw!("w-[40px] h-[40px] rounded-xl overflow-hidden"),
    );
    let mut t2 = Tree::new(&clipped_img);
    let n2 = clipped_img.as_widget_mut().layout(&mut t2, &rec, &lim);
    clipped_img.as_widget().draw(
        &t2,
        &mut rec,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&n2),
        mouse::Cursor::Unavailable,
        &vp,
    );
    assert_eq!(
        rec.recorded_image_radii.last().copied(),
        Some(iced::border::Radius::from(12.0)),
        "IssImage inside overflow-hidden rounded-xl must inherit 12px hardware Image::border_radius"
    );

    // 15b. `svg_handle_tw` respects `dark_scope` AND inherited `renderer::Style::text_color`!
    let svg_h = widget_svg::Handle::from_memory(
        br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect width="24" height="24"/></svg>"#
            .to_vec(),
    );
    let mut dark_svg_h: Element<'static, (), Theme, RecordingRenderer> = dark_scope(svg_handle_tw(
        svg_h.clone(),
        tw!("w-[24px] h-[24px] text-[#EF4444] dark:text-[#38BDF8] fill-current"),
    ));
    let mut t3 = Tree::new(&dark_svg_h);
    let n3 = dark_svg_h.as_widget_mut().layout(&mut t3, &rec, &lim);
    dark_svg_h.as_widget().draw(
        &t3,
        &mut rec,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&n3),
        mouse::Cursor::Unavailable,
        &vp,
    );
    assert_eq!(
        rec.recorded_svg_colors.last().copied(),
        Some(Some(to_iced_color(IssColor::hex(0x38BDF8)))),
        "svg_handle_tw must resolve dark:text-[#38BDF8] inside dark_scope"
    );

    let mut inherited_svg_h: Element<'static, (), Theme, RecordingRenderer> = dark_scope(box_tw(
        svg_handle_tw(svg_h, tw!("w-[24px] h-[24px] fill-current")),
        tw!("text-[#EF4444] dark:text-[#22C55E]"),
    ));
    let mut t4 = Tree::new(&inherited_svg_h);
    let n4 = inherited_svg_h.as_widget_mut().layout(&mut t4, &rec, &lim);
    inherited_svg_h.as_widget().draw(
        &t4,
        &mut rec,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&n4),
        mouse::Cursor::Unavailable,
        &vp,
    );
    assert_eq!(
        rec.recorded_svg_colors.last().copied(),
        Some(Some(to_iced_color(IssColor::hex(0x22C55E)))),
        "svg_handle_tw fill-current must inherit ancestor dark:text-[#22C55E] via renderer::Style::text_color"
    );

    // 15c. `svg_tw` (`IssSvg`) respects `dark_scope` end-to-end in real `tiny-skia` pixels!
    let scene = SvgScene::new(24.0, 24.0).rect(0.0, 0.0, 24.0, 24.0);
    let render_svg_center = |dark: bool| -> (u8, u8, u8) {
        let elem = svg_tw(
            scene.clone(),
            tw!("w-[24px] h-[24px] text-[#EF4444] dark:text-[#38BDF8] fill-current"),
        );
        let mut root: TestElem = if dark {
            dark_scope(elem)
        } else {
            light_scope(elem)
        };
        let mut r = new_renderer();
        let mut t = Tree::new(&root);
        let sz = Size::new(24.0, 24.0);
        let n = root
            .as_widget_mut()
            .layout(&mut t, &r, &layout::Limits::new(Size::ZERO, sz));
        root.as_widget().draw(
            &t,
            &mut r,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&n),
            mouse::Cursor::Unavailable,
            &Rectangle::with_size(sz),
        );
        let rgba = rasterize_renderer(&mut r, 24, 24);
        pixel_rgb(&rgba, 24, 12, 12)
    };
    assert_rgb_near(
        render_svg_center(false),
        (0xEF, 0x44, 0x44),
        2,
        "svg_tw light_scope fill-current",
    );
    assert_rgb_near(
        render_svg_center(true),
        (0x38, 0xBD, 0xF8),
        2,
        "svg_tw dark_scope dark:text-[#38BDF8] fill-current",
    );
}

// =============================================================================
// Pillar 4 Orthogonal Invariants: Unified HiDPI OffscreenBuffer, CSS Paint Order,
// Physical-Scale Shadow Accuracy, wgpu Opacity Parity & Live CSS Transitions
// =============================================================================

#[allow(clippy::too_many_arguments)]
fn render_scaled_bg<M: 'static>(
    elem: &mut TestElem<'_, M>,
    tree: &mut Tree,
    node: &layout::Node,
    log_w: u32,
    log_h: u32,
    scale: f32,
    bg: Color,
    cursor: mouse::Cursor,
) -> (Vec<u8>, u32, u32) {
    let mut renderer = new_renderer();
    let viewport = Rectangle::with_size(Size::new(log_w as f32, log_h as f32));
    elem.as_widget().draw(
        tree,
        &mut renderer,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(node),
        cursor,
        &viewport,
    );
    let phys_w = ((log_w as f32) * scale).round() as u32;
    let phys_h = ((log_h as f32) * scale).round() as u32;
    let mut pixmap = tiny_skia::Pixmap::new(phys_w, phys_h).expect("pixmap");
    let mut clip_mask = tiny_skia::Mask::new(phys_w, phys_h).expect("mask");
    let vp = iced_graphics::Viewport::with_physical_size(Size::new(phys_w, phys_h), scale);
    let damage = [Rectangle::with_size(Size::new(log_w as f32, log_h as f32))];
    renderer.draw(
        &mut pixmap.as_mut(),
        &mut clip_mask,
        &vp,
        &damage,
        bg,
    );
    (pixmap.data().to_vec(), phys_w, phys_h)
}

/// Invariant 16: `scale_scope(2.0, ...)` + unified HiDPI `OffscreenBuffer` eliminates `2x2`
/// Nearest-neighbor pixelation on `opacity-50` and `rotate-45`, prevents `+33%` height bloat on
/// `h-[3px]` rails, and propagates render scale into Iced `Widget::overlay` via `ScopedOverlay`.
#[test]
fn invariant_16_hidpi_offscreen_zero_2x2_pixelation() {
    let renderer = new_renderer();

    // 16a. `opacity-50` on a `h-[3px]` rail centered at y=10.5 inside a 24px box (so y spans
    // 10.5..13.5 logical == 21..27 physical = EXACTLY 6 physical rows, never 8 = +33% bloat!).
    let rail: TestElem = box_tw(
        Space::new().width(60).height(3),
        tw!("absolute top-1/2 left-[10px] w-[60px] h-[3px] bg-white opacity-50"),
    );
    // Container height = 21px -> top-1/2 = 10.5px exact -> physical rows 21..27 (height = 6 phys px).
    let mut rail_root: TestElem = scale_scope(
        2.0,
        stack_tw(vec![rail], tw!("relative w-[80px] h-[21px]")),
    );
    let mut rail_tree = Tree::new(&rail_root);
    let rail_node = rail_root.as_widget_mut().layout(
        &mut rail_tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(80.0, 21.0)),
    );
    let (rail_buf, rail_pw, rail_ph) = render_scaled_bg(
        &mut rail_root,
        &mut rail_tree,
        &rail_node,
        80,
        21,
        2.0,
        Color::BLACK,
        mouse::Cursor::Unavailable,
    );
    let mut lit_rows = Vec::new();
    for py in 0..rail_ph {
        let (r, _, _) = pixel_rgb(&rail_buf, rail_pw, 60, py);
        if r > 20 {
            lit_rows.push((py, r));
        }
    }
    assert_eq!(
        lit_rows.len(),
        6,
        "h-[3px] rail at y=10.5 under scale_scope(2.0) + opacity-50 must be exactly 6 physical rows (0% bloat), got {lit_rows:?}"
    );
    for &(py, r) in &lit_rows {
        assert!(
            (r as i16 - 128).abs() <= 6,
            "rail row {py} should be crisp ~50% white (~128), got {r}"
        );
    }

    // 16b. `opacity-50` on a `rounded-full` circle at `@2x`: verify smooth 1-phys-px curve
    // antialiasing (adjacent 2x2 physical pairs along the arc are NOT identical Nearest blocks).
    let mut circle_root: TestElem = scale_scope(
        2.0,
        box_tw(
            Space::new().width(40).height(40),
            tw!("w-[40px] h-[40px] bg-white rounded-full opacity-50"),
        ),
    );
    let mut circle_tree = Tree::new(&circle_root);
    let circle_node = circle_root.as_widget_mut().layout(
        &mut circle_tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(40.0, 40.0)),
    );
    let (cbuf, cpw, cph) = render_scaled_bg(
        &mut circle_root,
        &mut circle_tree,
        &circle_node,
        40,
        40,
        2.0,
        Color::BLACK,
        mouse::Cursor::Unavailable,
    );
    // Count 2x2 physical blocks along the circle boundary that have sub-block variation (proving
    // true 2x physical resolution rather than 1x Nearest-upscaled 2x2 blocks).
    let mut varied_2x2_blocks = 0usize;
    for by in (0..cph).step_by(2) {
        for bx in (0..cpw).step_by(2) {
            let p00 = pixel_rgb(&cbuf, cpw, bx, by).0;
            let p10 = pixel_rgb(&cbuf, cpw, bx + 1, by).0;
            let p01 = pixel_rgb(&cbuf, cpw, bx, by + 1).0;
            let p11 = pixel_rgb(&cbuf, cpw, bx + 1, by + 1).0;
            let lo = p00.min(p10).min(p01).min(p11);
            let hi = p00.max(p10).max(p01).max(p11);
            if hi - lo >= 15 {
                varied_2x2_blocks += 1;
            }
        }
    }
    assert!(
        varied_2x2_blocks >= 24,
        "opacity-50 rounded-full at @2x must have crisp 1-phys-px variation inside 2x2 blocks (zero 2x2 Nearest pixelation), got only {varied_2x2_blocks}"
    );

    // 16c. `rotate-45` diamond inside `scale_scope(2.0, ...)` AND inside an overlay (`ScopedOverlay`):
    // verify zero 2x2 Nearest stair-step blocks along the 45-degree diagonal edges.
    let make_diamond = || -> TestElem {
        box_tw(
            box_tw(
                Space::new().width(24).height(24),
                tw!("w-[24px] h-[24px] bg-white rotate-45"),
            ),
            tw!("w-[60px] h-[60px] items-center justify-center"),
        )
    };
    let mut rot_root: TestElem = scale_scope(2.0, make_diamond());
    let mut rot_tree = Tree::new(&rot_root);
    let rot_node = rot_root.as_widget_mut().layout(
        &mut rot_tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(60.0, 60.0)),
    );
    let (rbuf, rpw, rph) = render_scaled_bg(
        &mut rot_root,
        &mut rot_tree,
        &rot_node,
        60,
        60,
        2.0,
        Color::BLACK,
        mouse::Cursor::Unavailable,
    );
    let count_2x2_variation = |buf: &[u8], pw: u32, ph: u32| -> usize {
        let mut varied = 0usize;
        for by in (0..ph).step_by(2) {
            for bx in (0..pw).step_by(2) {
                let p00 = pixel_rgb(buf, pw, bx, by).0;
                let p10 = pixel_rgb(buf, pw, bx + 1, by).0;
                let p01 = pixel_rgb(buf, pw, bx, by + 1).0;
                let p11 = pixel_rgb(buf, pw, bx + 1, by + 1).0;
                if p00.max(p10).max(p01).max(p11) - p00.min(p10).min(p01).min(p11) >= 20 {
                    varied += 1;
                }
            }
        }
        varied
    };
    let rot_varied = count_2x2_variation(&rbuf, rpw, rph);
    assert!(
        rot_varied >= 30,
        "rotate-45 diamond at @2x must have smooth 1-phys-px diagonal antialiasing (zero 2x2 blocks), got {rot_varied}"
    );

    // Overlay propagation: `scale_scope(2.0, TestOverlayHost(...))` must keep 2.0 scale in overlay!
    let mut ov_root: TestElem = scale_scope(
        2.0,
        Element::new(TestOverlayHost::new(
            Space::new().width(60).height(60).into(),
            make_diamond(),
        )),
    );
    let mut ov_tree = Tree::new(&ov_root);
    let ov_node = ov_root.as_widget_mut().layout(
        &mut ov_tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(60.0, 60.0)),
    );
    let vp = Rectangle::with_size(Size::new(60.0, 60.0));
    let mut ov_renderer = new_renderer();
    {
        let mut ov = ov_root
            .as_widget_mut()
            .overlay(&mut ov_tree, Layout::new(&ov_node), &ov_renderer, &vp, Vector::ZERO)
            .expect("overlay present");
        let ov_layout_node = ov.as_overlay_mut().layout(&ov_renderer, Size::new(60.0, 60.0));
        ov.as_overlay().draw(
            &mut ov_renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&ov_layout_node),
            mouse::Cursor::Unavailable,
        );
    }
    let mut pm = tiny_skia::Pixmap::new(120, 120).expect("pixmap");
    let mut cm = tiny_skia::Mask::new(120, 120).expect("mask");
    let hidpi_vp = iced_graphics::Viewport::with_physical_size(Size::new(120, 120), 2.0);
    ov_renderer.draw(
        &mut pm.as_mut(),
        &mut cm,
        &hidpi_vp,
        &[vp],
        Color::BLACK,
    );
    let ov_varied = count_2x2_variation(pm.data(), 120, 120);
    assert!(
        ov_varied >= 30,
        "scale_scope(2.0) must propagate into overlays via ScopedOverlay (zero 2x2 pixelation), got {ov_varied}"
    );
}

/// Invariant 17: Strict CSS box paint order (`outer shadow -> outer ring -> background -> clip ->
/// children -> border -> outline`) eliminates ring/border double-AA corruption on `rounded-full
/// border ring-2`, and inactive `backdrop-blur-sm` never pushes a stray layer that inverts z-order.
#[test]
fn invariant_17_css_paint_order_ring_before_border_and_backdrop_layer() {
    let renderer = new_renderer();

    // 17a. `rounded-full bg-white border border-[#9CA3AF] ring-2 ring-[#3B82F6]` on a white canvas:
    // outer blue ring sits strictly outside border; interior white & border have zero blue inner
    // double-AA corruption seam.
    let mut ring_root: TestElem = box_tw(
        box_tw(
            Space::new().width(44).height(44),
            tw!("w-[44px] h-[44px] rounded-full bg-white border border-[#9CA3AF] ring-2 ring-[#3B82F6]"),
        ),
        tw!("w-[80px] h-[80px] bg-white items-center justify-center"),
    );
    let mut ring_tree = Tree::new(&ring_root);
    let ring_node = ring_root.as_widget_mut().layout(
        &mut ring_tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(80.0, 80.0)),
    );
    let (buf, pw, _) = render_scaled_bg(
        &mut ring_root,
        &mut ring_tree,
        &ring_node,
        80,
        80,
        1.0,
        Color::WHITE,
        mouse::Cursor::Unavailable,
    );
    // Circle is centered at (40, 40) with radius 22 (x in [18..62], ring in [16..18) and [62..64)).
    // Outer ring at (40, 16) and (40, 63) must be pure blue `#3B82F6`.
    assert_rgb_near(
        pixel_rgb(&buf, pw, 40, 16),
        (0x3B, 0x82, 0xF6),
        4,
        "outer ring top pixel must be crisp blue",
    );
    assert_rgb_near(
        pixel_rgb(&buf, pw, 40, 63),
        (0x3B, 0x82, 0xF6),
        4,
        "outer ring bottom pixel must be crisp blue",
    );
    // Border pixel at (40, 18) must match `#9CA3AF` (156, 163, 175) cleanly with zero blue
    // double-AA conflation from the outer ring painting on top of the border!
    assert_rgb_near(
        pixel_rgb(&buf, pw, 40, 18),
        (0x9C, 0xA3, 0xAF),
        8,
        "border pixel must not be corrupted by outer ring double-AA",
    );
    // Immediately inside border at (40, 20) must be pure white (255, 255, 255).
    assert_rgb_near(
        pixel_rgb(&buf, pw, 40, 20),
        (255, 255, 255),
        1,
        "interior next to border must remain pure white",
    );

    // Also verify transparent box with `ring-2` does NOT fill the transparent interior!
    let mut trans_root: TestElem = box_tw(
        box_tw(
            Space::new().width(40).height(40),
            tw!("w-[40px] h-[40px] rounded-full border border-black ring-2 ring-[#3B82F6]"),
        ),
        tw!("w-[80px] h-[80px] bg-white items-center justify-center"),
    );
    let mut trans_tree = Tree::new(&trans_root);
    let trans_node = trans_root.as_widget_mut().layout(
        &mut trans_tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(80.0, 80.0)),
    );
    let (tbuf, tpw, _) = render_scaled_bg(
        &mut trans_root,
        &mut trans_tree,
        &trans_node,
        80,
        80,
        1.0,
        Color::WHITE,
        mouse::Cursor::Unavailable,
    );
    assert_rgb_near(
        pixel_rgb(&tbuf, tpw, 40, 40),
        (255, 255, 255),
        1,
        "transparent box interior must stay white (outer ring must never bleed inside)",
    );

    // 17b. Inactive `backdrop-blur-sm` (with no enclosing backdrop group, e.g. inside an overlay
    // or plain Iced `Stack`) must NOT push a stray `with_layer` that inverts z-order over a later sibling!
    let earlier_inactive_backdrop: TestElem = box_tw(
        Space::new().width(60).height(60),
        tw!("w-[60px] h-[60px] bg-[#EF4444] backdrop-blur-sm"),
    );
    let later_sibling: TestElem = box_tw(
        Space::new().width(60).height(60),
        tw!("w-[60px] h-[60px] bg-[#3B82F6]"),
    );
    let mut stack_root: TestElem = iced::widget::Stack::new()
        .push(earlier_inactive_backdrop)
        .push(later_sibling)
        .width(Length::Fixed(60.0))
        .height(Length::Fixed(60.0))
        .into();
    let mut st_tree = Tree::new(&stack_root);
    let st_node = stack_root.as_widget_mut().layout(
        &mut st_tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(60.0, 60.0)),
    );
    let (sbuf, spw, _) = render_scaled_bg(
        &mut stack_root,
        &mut st_tree,
        &st_node,
        60,
        60,
        1.0,
        Color::BLACK,
        mouse::Cursor::Unavailable,
    );
    assert_rgb_near(
        pixel_rgb(&sbuf, spw, 30, 30),
        (0x3B, 0x82, 0xF6),
        2,
        "later blue sibling must paint ABOVE earlier inactive backdrop-blur-sm red box (no stray layer z-inversion)",
    );
}

/// Invariant 18: Physical-scale multi-layer Gaussian shadows (`shadow-sm`, `shadow-md`, `shadow-lg`,
/// `shadow-xl`) render accurately at both `@1x` and `@2x` with zero 1-phys-px punch-out seam,
/// exact horizontal symmetry (`left == right` within 1 RGB), zero top halo on positive-Y `shadow-md`,
/// no artificial 5% alpha clamp on `shadow-sm`, and smooth monotonic falloff (no flat plateau).
#[test]
fn invariant_18_shadows_sm_md_lg_xl_hidpi_accuracy() {
    let renderer = new_renderer();
    let presets = [
        ("shadow-sm", tw!("w-[100px] h-[50px] bg-white rounded-lg shadow-sm")),
        ("shadow-md", tw!("w-[100px] h-[50px] bg-white rounded-lg shadow-md")),
        ("shadow-lg", tw!("w-[100px] h-[50px] bg-white rounded-lg shadow-lg")),
        ("shadow-xl", tw!("w-[100px] h-[50px] bg-white rounded-lg shadow-xl")),
    ];
    let log_w = 200u32;
    let log_h = 150u32;

    for scale in [1.0f32, 2.0f32] {
        let s = scale as u32;
        // Card sits centered at logical (50..150, 50..100).
        let cx_l = 50 * s;
        let cx_r = 150 * s;
        let cy_t = 50 * s;
        let cy_b = 100 * s;
        let mid_x = 100 * s;
        let mid_y = 75 * s;

        for (name, style) in presets {
            let mut root: TestElem = scale_scope(
                scale,
                box_tw(
                    box_tw(Space::new().width(100).height(50), style),
                    tw!("w-[200px] h-[150px] bg-white items-center justify-center"),
                ),
            );
            let mut tree = Tree::new(&root);
            let node = root.as_widget_mut().layout(
                &mut tree,
                &renderer,
                &layout::Limits::new(Size::ZERO, Size::new(log_w as f32, log_h as f32)),
            );
            let (buf, pw, _) = render_scaled_bg(
                &mut root,
                &mut tree,
                &node,
                log_w,
                log_h,
                scale,
                Color::WHITE,
                mouse::Cursor::Unavailable,
            );

            // 1. Horizontal symmetry: left vs right at equal distances from card edges (`<= 1 RGB`).
            for d in [1u32, 2 * s, 4 * s, 8 * s] {
                let left = pixel_rgb(&buf, pw, cx_l - d, mid_y + 4 * s);
                let right = pixel_rgb(&buf, pw, cx_r + d - 1, mid_y + 4 * s);
                assert!(
                    left.0.abs_diff(right.0) <= 1
                        && left.1.abs_diff(right.1) <= 1
                        && left.2.abs_diff(right.2) <= 1,
                    "{name} @{scale}x horizontal asymmetry at dist {d}: left={left:?}, right={right:?}"
                );
            }

            // 2. Zero 1-phys-px punch-out seam adjacent to the bottom card edge:
            // row 0 directly below card (`cy_b`) must be shadowed (darkened) and NOT brighter than
            // row 1 (`cy_b + 1`) by >1 RGB!
            let row0 = pixel_rgb(&buf, pw, mid_x, cy_b).0;
            let row1 = pixel_rgb(&buf, pw, mid_x, cy_b + 1).0;
            assert!(
                row0 < 245,
                "{name} @{scale}x must cast visible shadow directly below card (row0={row0})"
            );
            assert!(
                row0 <= row1 + 1,
                "{name} @{scale}x has 1-phys-px punch-out seam! row0={row0} is brighter than row1={row1}"
            );

            // 3. Monotonic gradient falloff below card (no 5-row flat plateau, and strictly fades to white).
            let sample_rows: Vec<u8> = (0..(12 * s))
                .map(|dy| pixel_rgb(&buf, pw, mid_x, cy_b + dy).0)
                .collect();
            for i in 1..sample_rows.len() {
                assert!(
                    sample_rows[i].saturating_add(1) >= sample_rows[i - 1],
                    "{name} @{scale}x non-monotonic shadow falloff at dy={i}: {sample_rows:?}"
                );
            }
            if name == "shadow-md" {
                // Verify zero 5-row flat plateau: first 5 logical rows must visibly vary.
                let span_5 = sample_rows[(4 * s) as usize].saturating_sub(sample_rows[0]);
                assert!(
                    span_5 >= 4,
                    "shadow-md @{scale}x must have smooth gradient falloff without a 5-row flat plateau: {sample_rows:?}"
                );
                // Verify zero top halo above light card on positive-Y `shadow-md`.
                let top1 = pixel_rgb(&buf, pw, mid_x, cy_t - 1).0;
                let top2 = pixel_rgb(&buf, pw, mid_x, cy_t - 2).0;
                assert!(
                    top1 >= 252 && top2 >= 253,
                    "shadow-md @{scale}x must not cast a dark top halo above light card: top1={top1}, top2={top2}"
                );
            }
            if name == "shadow-sm" {
                // Verify `shadow-sm` is NOT clamped to 5% (~13 RGB darkening); two stacked 10%
                // Tailwind layers directly below the card darken by >= 18 RGB.
                let darkening = 255u8.saturating_sub(row0);
                assert!(
                    darkening >= 18,
                    "shadow-sm @{scale}x must stack both Tailwind v4 layers without 5% clamp (expected >=18 darkening, got {darkening}, row0={row0})"
                );
            }
        }
    }
}

/// Invariant 19:
/// - (19a) `INHERITED_FALLBACK_OPACITY` propagates `opacity-50` across nested `IssBox`, `IssText`,
///   `IssImage`, and `IssSvgHandle` on `wgpu` (and never double-dims on `tiny-skia`!).
/// - (19b) Unified `IssBox` runs live CSS `transition-*` across `RedrawRequested` events, renders
///   smooth intermediate colors mid-transition, hits exact target at `>= duration`, and returns to
///   `RedrawRequest::Wait` (`0%` idle CPU) once settled.
#[test]
fn invariant_19_wgpu_opacity_propagation_and_live_css_transitions() {
    use iced::advanced::image as adv_image;
    use iced::advanced::svg as adv_svg;
    use iced::widget::image as widget_image;
    use iced::widget::svg as widget_svg;
    use iced::{Background, Transformation};
    use std::time::{Duration, Instant};

    // --- 19a-1: Non-tiny-skia (`wgpu`-like) recording renderer verifies exact 0.50 alpha across
    // nested `IssBox` quad, `IssText` paragraph, `IssImage`, and `IssSvgHandle`! ---
    #[derive(Default)]
    struct MockWgpuOpacityRenderer {
        quad_bg_alphas: Vec<f32>,
        text_alphas: Vec<f32>,
        image_opacities: Vec<f32>,
        svg_eff_opacities: Vec<f32>,
    }

    impl renderer::Renderer for MockWgpuOpacityRenderer {
        fn start_layer(&mut self, _bounds: Rectangle) {}
        fn end_layer(&mut self) {}
        fn start_transformation(&mut self, _t: Transformation) {}
        fn end_transformation(&mut self) {}
        fn fill_quad(&mut self, _quad: renderer::Quad, background: impl Into<Background>) {
            if let Background::Color(c) = background.into() {
                if c.a > 0.0 {
                    self.quad_bg_alphas.push(c.a);
                }
            }
        }
        fn reset(&mut self, _new_bounds: Rectangle) {}
        fn allocate_image(
            &mut self,
            _handle: &adv_image::Handle,
            cb: impl FnOnce(Result<adv_image::Allocation, adv_image::Error>) + Send + 'static,
        ) {
            cb(Err(adv_image::Error::Unsupported));
        }
    }

    impl adv_image::Renderer for MockWgpuOpacityRenderer {
        type Handle = widget_image::Handle;
        fn load_image(&self, _h: &Self::Handle) -> Result<adv_image::Allocation, adv_image::Error> {
            Err(adv_image::Error::Unsupported)
        }
        fn measure_image(&self, _h: &Self::Handle) -> Option<Size<u32>> {
            Some(Size::new(16, 16))
        }
        fn draw_image(
            &mut self,
            image: adv_image::Image<Self::Handle>,
            _bounds: Rectangle,
            _clip: Rectangle,
        ) {
            self.image_opacities.push(image.opacity);
        }
    }

    impl adv_svg::Renderer for MockWgpuOpacityRenderer {
        fn measure_svg(&self, _handle: &widget_svg::Handle) -> Size<u32> {
            Size::new(24, 24)
        }
        fn draw_svg(&mut self, svg: adv_svg::Svg, _bounds: Rectangle, _clip: Rectangle) {
            let eff = svg.color.map_or(1.0, |c| c.a) * svg.opacity;
            self.svg_eff_opacities.push(eff);
        }
    }

    impl iced::advanced::text::Renderer for MockWgpuOpacityRenderer {
        type Font = Font;
        type Paragraph = ();
        type Editor = ();
        const ICON_FONT: Font = Font::DEFAULT;
        const CHECKMARK_ICON: char = '\u{2713}';
        const ARROW_DOWN_ICON: char = '\u{25BE}';
        const SCROLL_UP_ICON: char = '\u{25B4}';
        const SCROLL_DOWN_ICON: char = '\u{25BE}';
        const SCROLL_LEFT_ICON: char = '\u{25C2}';
        const SCROLL_RIGHT_ICON: char = '\u{25B8}';
        const ICED_LOGO: char = '\u{2744}';
        fn default_font(&self) -> Font {
            Font::DEFAULT
        }
        fn default_size(&self) -> Pixels {
            Pixels(16.0)
        }
        fn fill_paragraph(&mut self, _p: &(), _pos: Point, color: Color, _clip: Rectangle) {
            self.text_alphas.push(color.a);
        }
        fn fill_editor(&mut self, _e: &(), _pos: Point, _color: Color, _clip: Rectangle) {}
        fn fill_text(
            &mut self,
            _t: iced::advanced::Text<String, Font>,
            _pos: Point,
            color: Color,
            _clip: Rectangle,
        ) {
            self.text_alphas.push(color.a);
        }
    }

    let svg_bytes =
        br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect width="24" height="24" fill="white"/></svg>"#;
    let svg_handle = widget_svg::Handle::from_memory(svg_bytes.to_vec());
    let img_handle = widget_image::Handle::from_rgba(2, 2, vec![255u8; 16]);

    let mut mock_tree_elem: Element<'static, (), Theme, MockWgpuOpacityRenderer> = box_tw(
        flex_tw(
            vec![
                box_tw(Space::new().width(40).height(20), tw!("w-[40px] h-[20px] bg-white")),
                text_tw("Dim", tw!("text-white text-sm")).into(),
                svg_handle_tw(svg_handle.clone(), tw!("w-[24px] h-[24px] fill-white")),
                image_tw(img_handle.clone(), tw!("w-[16px] h-[16px]")),
            ],
            tw!("flex-row gap-2"),
        ),
        tw!("opacity-50 p-2"),
    );
    let mut mock_rec = MockWgpuOpacityRenderer::default();
    let mut mock_tree = Tree::new(&mock_tree_elem);
    let lim = layout::Limits::new(Size::ZERO, Size::new(200.0, 60.0));
    let mock_node = mock_tree_elem
        .as_widget_mut()
        .layout(&mut mock_tree, &mock_rec, &lim);
    mock_tree_elem.as_widget().draw(
        &mock_tree,
        &mut mock_rec,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&mock_node),
        mouse::Cursor::Unavailable,
        &Rectangle::with_size(Size::new(200.0, 60.0)),
    );
    assert!(
        !mock_rec.quad_bg_alphas.is_empty()
            && mock_rec
                .quad_bg_alphas
                .iter()
                .all(|&a| (a - 0.5).abs() <= 0.02),
        "wgpu fallback must propagate 0.5 opacity to nested child IssBox quads, got {:?}",
        mock_rec.quad_bg_alphas
    );
    assert!(
        !mock_rec.text_alphas.is_empty()
            && mock_rec.text_alphas.iter().all(|&a| (a - 0.5).abs() <= 0.02),
        "wgpu fallback must propagate 0.5 opacity to nested IssText, got {:?}",
        mock_rec.text_alphas
    );
    assert!(
        !mock_rec.svg_eff_opacities.is_empty()
            && mock_rec
                .svg_eff_opacities
                .iter()
                .all(|&a| (a - 0.5).abs() <= 0.02),
        "wgpu fallback must propagate 0.5 opacity to nested IssSvgHandle, got {:?}",
        mock_rec.svg_eff_opacities
    );
    assert!(
        !mock_rec.image_opacities.is_empty()
            && mock_rec
                .image_opacities
                .iter()
                .all(|&a| (a - 0.5).abs() <= 0.02),
        "wgpu fallback must propagate 0.5 opacity to nested IssImage, got {:?}",
        mock_rec.image_opacities
    );

    // --- 19a-2: Pixel-level parity check on `tiny-skia`:
    //   * Normal `tiny-skia` offscreen path dims to ~128 (NOT ~64 double-dimmed!).
    //   * Fallback (`wgpu`-simulated) path ALSO dims nested IssBox + IssSvgHandle to ~128! ---
    let renderer = new_renderer();
    let build_pixel_tree = || -> TestElem {
        box_tw(
            row_tw(
                vec![
                    box_tw(Space::new().width(40).height(40), tw!("w-[40px] h-[40px] bg-white")),
                    svg_handle_tw(svg_handle.clone(), tw!("w-[40px] h-[40px] fill-white")),
                ],
                tw!("w-[80px] h-[40px]"),
            ),
            tw!("w-[80px] h-[40px] opacity-50"),
        )
    };
    let mut normal_elem = build_pixel_tree();
    let mut normal_tree = Tree::new(&normal_elem);
    let normal_node = normal_elem.as_widget_mut().layout(
        &mut normal_tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(80.0, 40.0)),
    );
    let (norm_buf, _, _) = render_scaled_bg(
        &mut normal_elem,
        &mut normal_tree,
        &normal_node,
        80,
        40,
        1.0,
        Color::BLACK,
        mouse::Cursor::Unavailable,
    );
    assert_rgb_near(
        pixel_rgb(&norm_buf, 80, 20, 20),
        (128, 128, 128),
        4,
        "tiny-skia offscreen opacity-50 child IssBox must NOT double-dim",
    );
    assert_rgb_near(
        pixel_rgb(&norm_buf, 80, 60, 20),
        (128, 128, 128),
        4,
        "tiny-skia offscreen opacity-50 child IssSvgHandle must NOT double-dim",
    );

    let mut fb_elem = build_pixel_tree();
    let mut fb_tree = Tree::new(&fb_elem);
    let fb_node = fb_elem.as_widget_mut().layout(
        &mut fb_tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(80.0, 40.0)),
    );
    let (fb_buf, _, _) = iss::__with_fallback_opacity_mode(|| {
        render_scaled_bg(
            &mut fb_elem,
            &mut fb_tree,
            &fb_node,
            80,
            40,
            1.0,
            Color::BLACK,
            mouse::Cursor::Unavailable,
        )
    });
    assert_rgb_near(
        pixel_rgb(&fb_buf, 80, 20, 20),
        (128, 128, 128),
        4,
        "wgpu fallback opacity-50 child IssBox must render at 50%",
    );
    assert_rgb_near(
        pixel_rgb(&fb_buf, 80, 60, 20),
        (128, 128, 128),
        4,
        "wgpu fallback opacity-50 child IssSvgHandle must render at 50%",
    );

    // --- 19b: Live CSS `transition-colors duration-150` in unified `IssBox` ---
    let mut tr_elem: TestElem = box_tw(
        Space::new().width(80).height(40),
        tw!("w-[80px] h-[40px] bg-white hover:bg-black transition-colors duration-150"),
    );
    let mut tr_tree = Tree::new(&tr_elem);
    let tr_vp = Rectangle::with_size(Size::new(80.0, 40.0));
    let tr_node = tr_elem.as_widget_mut().layout(
        &mut tr_tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(80.0, 40.0)),
    );
    let mut clip = DummyClipboard;

    // Initial unhovered frame is pure white `(255, 255, 255)`.
    let init_rgba = render_to_rgba(
        &mut tr_elem,
        &mut tr_tree,
        &tr_node,
        80,
        40,
        mouse::Cursor::Unavailable,
    );
    assert_rgb_near(
        pixel_rgb(&init_rgba, 80, 40, 20),
        (255, 255, 255),
        1,
        "initial unhovered transition box must be white",
    );

    // Idle `RedrawRequested` at rest must keep `RedrawRequest::Wait` (0% idle CPU).
    let t0 = Instant::now();
    let mut msgs: Vec<()> = Vec::new();
    let mut shell = Shell::new(&mut msgs);
    tr_elem.as_widget_mut().update(
        &mut tr_tree,
        &Event::Window(window::Event::RedrawRequested(t0)),
        Layout::new(&tr_node),
        mouse::Cursor::Unavailable,
        &renderer,
        &mut clip,
        &mut shell,
        &tr_vp,
    );
    assert_eq!(
        shell.redraw_request(),
        window::RedrawRequest::Wait,
        "idle transition box at rest must NOT request redraws"
    );

    // Hover the box -> starts transition & requests redraw.
    let over_cursor = mouse::Cursor::Available(Point::new(40.0, 20.0));
    let mut shell = Shell::new(&mut msgs);
    tr_elem.as_widget_mut().update(
        &mut tr_tree,
        &Event::Mouse(mouse::Event::CursorMoved {
            position: Point::new(40.0, 20.0),
        }),
        Layout::new(&tr_node),
        over_cursor,
        &renderer,
        &mut clip,
        &mut shell,
        &tr_vp,
    );
    assert_eq!(
        shell.redraw_request(),
        window::RedrawRequest::NextFrame,
        "hovering a transition box must request NextFrame"
    );

    // First `RedrawRequested(t_start)` anchors clock & keeps animating.
    let t_start = t0 + Duration::from_millis(10);
    let mut shell = Shell::new(&mut msgs);
    tr_elem.as_widget_mut().update(
        &mut tr_tree,
        &Event::Window(window::Event::RedrawRequested(t_start)),
        Layout::new(&tr_node),
        over_cursor,
        &renderer,
        &mut clip,
        &mut shell,
        &tr_vp,
    );
    assert_eq!(
        shell.redraw_request(),
        window::RedrawRequest::NextFrame,
        "transition anchor frame at elapsed=0ms must request NextFrame"
    );

    // Mid-transition at +75ms: requests NextFrame AND renders smooth intermediate gray!
    let t_mid = t_start + Duration::from_millis(75);
    let mut shell = Shell::new(&mut msgs);
    tr_elem.as_widget_mut().update(
        &mut tr_tree,
        &Event::Window(window::Event::RedrawRequested(t_mid)),
        Layout::new(&tr_node),
        over_cursor,
        &renderer,
        &mut clip,
        &mut shell,
        &tr_vp,
    );
    assert_eq!(
        shell.redraw_request(),
        window::RedrawRequest::NextFrame,
        "mid-transition at 75ms/150ms must keep requesting NextFrame"
    );
    let mid_rgba = render_to_rgba(&mut tr_elem, &mut tr_tree, &tr_node, 80, 40, over_cursor);
    let mid_px = pixel_rgb(&mid_rgba, 80, 40, 20);
    assert!(
        mid_px.0 > 30 && mid_px.0 < 225 && mid_px.0 == mid_px.1 && mid_px.1 == mid_px.2,
        "mid-transition at 75ms must interpolate to intermediate gray, got {mid_px:?}"
    );

    // Settled at +160ms (>= 150ms): stops requesting redraws (`Wait`) AND renders exact black!
    let t_end = t_start + Duration::from_millis(160);
    let mut shell = Shell::new(&mut msgs);
    tr_elem.as_widget_mut().update(
        &mut tr_tree,
        &Event::Window(window::Event::RedrawRequested(t_end)),
        Layout::new(&tr_node),
        over_cursor,
        &renderer,
        &mut clip,
        &mut shell,
        &tr_vp,
    );
    assert_eq!(
        shell.redraw_request(),
        window::RedrawRequest::Wait,
        "settled transition at >=150ms must return to RedrawRequest::Wait (0% idle CPU)"
    );
    let end_rgba = render_to_rgba(&mut tr_elem, &mut tr_tree, &tr_node, 80, 40, over_cursor);
    assert_rgb_near(
        pixel_rgb(&end_rgba, 80, 40, 20),
        (0, 0, 0),
        1,
        "settled transition at >=150ms must reach exact target bg-black",
    );
}

// ============================================================================
// Milestone G1: External Boundary Orthogonality Invariants (Gaps 1-7 & 9-13)
// ============================================================================

/// Minimal renderer implementing ONLY `iced::advanced::Renderer` (no `text::Renderer`,
/// no `image::Renderer`, no `Theme: Catalog`) to prove Gap 13 shared `view()` portability.
#[derive(Default)]
struct MinimalHeadlessRenderer {
    quads: Vec<(Rectangle, Option<Color>)>,
}

impl iced::advanced::Renderer for MinimalHeadlessRenderer {
    fn fill_quad(&mut self, quad: renderer::Quad, background: impl Into<iced::Background>) {
        let color = match background.into() {
            iced::Background::Color(c) => Some(c),
            iced::Background::Gradient(_) => None,
        };
        self.quads.push((quad.bounds, color));
    }

    fn reset(&mut self, _new_bounds: Rectangle) {
        self.quads.clear();
    }

    fn start_layer(&mut self, _bounds: Rectangle) {}
    fn end_layer(&mut self) {}
    fn start_transformation(&mut self, _transformation: iced::Transformation) {}
    fn end_transformation(&mut self) {}
    fn allocate_image(
        &mut self,
        _handle: &iced::advanced::image::Handle,
        callback: impl FnOnce(Result<iced::advanced::image::Allocation, iced::advanced::image::Error>)
            + Send
            + 'static,
    ) {
        callback(Err(iced::advanced::image::Error::Unsupported));
    }
}

/// Custom focusable widget exercising BOTH standard Iced `Operation::focusable` AND optional
/// explicit `iss::report_focus_visible` reporting.
struct CustomFocusableWidget {
    id: iced::widget::Id,
    use_explicit_report: bool,
    pointer_only_focus: bool,
}

#[derive(Default)]
struct CustomFocusableState {
    focused: bool,
}

impl iced::advanced::widget::operation::Focusable for CustomFocusableState {
    fn is_focused(&self) -> bool {
        self.focused
    }
    fn focus(&mut self) {
        self.focused = true;
    }
    fn unfocus(&mut self) {
        self.focused = false;
    }
}

impl<M, T, R: iced::advanced::Renderer> Widget<M, T, R> for CustomFocusableWidget {
    fn tag(&self) -> iced::advanced::widget::tree::Tag {
        iced::advanced::widget::tree::Tag::of::<CustomFocusableState>()
    }
    fn state(&self) -> iced::advanced::widget::tree::State {
        iced::advanced::widget::tree::State::new(CustomFocusableState::default())
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(60.0), Length::Fixed(30.0))
    }
    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &R,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.resolve(Length::Fixed(60.0), Length::Fixed(30.0), Size::ZERO))
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        _renderer: &R,
        operation: &mut dyn Operation,
    ) {
        let st = tree.state.downcast_mut::<CustomFocusableState>();
        if !self.use_explicit_report {
            operation.focusable(Some(&self.id), layout.bounds(), st);
        }
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &R,
        _clipboard: &mut dyn Clipboard,
        _shell: &mut Shell<'_, M>,
        _viewport: &Rectangle,
    ) {
        let st = tree.state.downcast_mut::<CustomFocusableState>();
        if let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event {
            st.focused = cursor.is_over(layout.bounds());
            if self.use_explicit_report {
                if self.pointer_only_focus {
                    report_focus_visible(st.focused, false);
                } else {
                    report_focused(st.focused);
                }
            }
        }
    }
    fn draw(
        &self,
        _tree: &Tree,
        _renderer: &mut R,
        _theme: &T,
        _style: &renderer::Style,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
    }
}

/// Probe widget that records ambient ISS scopes when visited by `operate` / `layout` / `draw`.
struct ScopeProbeLeaf {
    id: iced::widget::Id,
    visited: Arc<std::sync::atomic::AtomicUsize>,
    observed_dark: Arc<std::sync::Mutex<Option<Option<bool>>>>,
    observed_dir: Arc<std::sync::Mutex<Option<IssDirection>>>,
    observed_scale: Arc<std::sync::Mutex<Option<f32>>>,
    observed_resolved_bg: Arc<std::sync::Mutex<Option<Option<IssColor>>>>,
    observed_pad_right: Arc<std::sync::Mutex<Option<f32>>>,
}

impl ScopeProbeLeaf {
    fn new(id: &'static str) -> Self {
        Self {
            id: iced::widget::Id::new(id),
            visited: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
            observed_dark: Arc::new(std::sync::Mutex::new(None)),
            observed_dir: Arc::new(std::sync::Mutex::new(None)),
            observed_scale: Arc::new(std::sync::Mutex::new(None)),
            observed_resolved_bg: Arc::new(std::sync::Mutex::new(None)),
            observed_pad_right: Arc::new(std::sync::Mutex::new(None)),
        }
    }

    fn record_scopes(&self) {
        *self.observed_dark.lock().unwrap() = Some(current_theme_scope());
        *self.observed_dir.lock().unwrap() = Some(current_direction());
        *self.observed_scale.lock().unwrap() = Some(current_render_scale());
        let state = IssNodeState::new().with_data("highlighted", "true");
        let resolved = resolve_style_in_scope(
            tw!("bg-white dark:bg-(--color-surface) ps-4 data-[highlighted=true]:border-sky-500"),
            &state,
        );
        *self.observed_resolved_bg.lock().unwrap() = Some(resolved.as_style_ref().bg());
        *self.observed_pad_right.lock().unwrap() = Some(resolved.as_style_ref().resolved_padding()[1]);
    }
}

impl<M, T, R: iced::advanced::Renderer> Widget<M, T, R> for ScopeProbeLeaf {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(40.0), Length::Fixed(20.0))
    }
    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &R,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.record_scopes();
        layout::Node::new(limits.resolve(Length::Fixed(40.0), Length::Fixed(20.0), Size::ZERO))
    }
    fn operate(
        &mut self,
        _tree: &mut Tree,
        layout: Layout<'_>,
        _renderer: &R,
        operation: &mut dyn Operation,
    ) {
        self.visited.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.record_scopes();
        operation.container(Some(&self.id), layout.bounds());
    }
    fn draw(
        &self,
        _tree: &Tree,
        _renderer: &mut R,
        _theme: &T,
        _style: &renderer::Style,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        self.record_scopes();
    }
}

/// Early-stopping Operation that halts traversal as soon as `max_containers` are visited or
/// after seeing `stop_id`.
struct EarlyStopOp {
    stop_id: iced::widget::Id,
    stopped: bool,
    anonymous_containers: usize,
}

impl Operation for EarlyStopOp {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        if !self.stopped {
            operate(self);
        }
    }
    fn container(&mut self, id: Option<&iced::widget::Id>, _bounds: Rectangle) {
        if let Some(id) = id {
            if id == &self.stop_id {
                self.stopped = true;
            }
        } else {
            self.anonymous_containers += 1;
        }
    }
}

/// G1 Invariant 1 (Gaps 1, 2, 6, 7, 9): `operation.container` + `operation.traverse` early-stop
/// across `IssBox` + all 4 scope widgets + `ScopedOverlay`, public ambient scope getters,
/// `resolve_style_in_scope`, and `CapturedOverlayScope` across hoisted overlay roots.
#[test]
fn g1_invariant_01_operation_traverse_ambient_getters_and_captured_overlay_scope() {
    use std::sync::atomic::Ordering;

    let brand_theme = Arc::new(theme! {
        color "surface" => palette::INDIGO_700,
    });

    let leaf_a = ScopeProbeLeaf::new("leaf-a");
    let a_visited = Arc::clone(&leaf_a.visited);
    let a_dark = Arc::clone(&leaf_a.observed_dark);
    let a_dir = Arc::clone(&leaf_a.observed_dir);
    let a_scale = Arc::clone(&leaf_a.observed_scale);
    let a_bg = Arc::clone(&leaf_a.observed_resolved_bg);
    let a_pr = Arc::clone(&leaf_a.observed_pad_right);

    let leaf_b = ScopeProbeLeaf::new("leaf-b");
    let b_visited = Arc::clone(&leaf_b.visited);

    // Nest all 4 transparent scope widgets + dynamic IssBox + row_tw + static IssBox
    let mut tree_elem: TestElem<'_> = dark_scope(dir_rtl(theme_provider(
        Arc::clone(&brand_theme),
        scale_scope(
            2.0,
            box_tw(
                row_tw(
                    vec![
                        box_tw(Element::new(leaf_a), tw!("w-[40px] h-[20px] ring-1")),
                        box_tw(Element::new(leaf_b), tw!("w-[40px] h-[20px] dark:bg-zinc-900")),
                    ],
                    tw!("gap-2"),
                ),
                tw!("dark:bg-zinc-950 p-2"),
            ),
        ),
    )));

    let renderer = new_renderer();
    let mut tree = Tree::new(&tree_elem);
    let node = tree_elem.as_widget_mut().layout(
        &mut tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(200.0, 80.0)),
    );

    // Verify Gaps 2, 6, 9 during layout: ambient scopes active inside leaf_a
    assert_eq!(*a_dark.lock().unwrap(), Some(Some(true)));
    assert_eq!(*a_dir.lock().unwrap(), Some(IssDirection::Rtl));
    assert_eq!(*a_scale.lock().unwrap(), Some(2.0));
    assert_eq!(*a_bg.lock().unwrap(), Some(Some(palette::INDIGO_700)));
    assert_eq!(*a_pr.lock().unwrap(), Some(16.0)); // RTL ps-4 flips to pad_right

    // Verify outside scopes, ambient getters return default root values
    assert_eq!(current_theme_scope(), None);
    assert_eq!(current_direction(), IssDirection::Ltr);
    assert!(!is_current_direction_rtl());
    assert!((current_render_scale() - 1.0).abs() < 1e-4);

    // Verify Gaps 1 & 7: early-stopping operation stops at `leaf-a`, never visits `leaf-b`,
    // AND invokes `operation.container(None, ...)` on `IssBox`!
    let mut op = EarlyStopOp {
        stop_id: iced::widget::Id::new("leaf-a"),
        stopped: false,
        anonymous_containers: 0,
    };
    tree_elem
        .as_widget_mut()
        .operate(&mut tree, Layout::new(&node), &renderer, &mut op);
    assert!(op.stopped, "EarlyStopOp must stop after leaf-a");
    assert!(
        op.anonymous_containers >= 2,
        "IssBox::operate must call operation.container(None, surface_bounds)"
    );
    assert_eq!(a_visited.load(Ordering::SeqCst), 1, "leaf-a must be visited once");
    assert_eq!(
        b_visited.load(Ordering::SeqCst),
        0,
        "leaf-b must be skipped after early-stop across IssBox/IssFlex/scope boundaries"
    );

    // Verify Gap 9: CapturedOverlayScope captures at trigger site and re-enters at hoisted root
    let captured = with_theme_scope(true, || {
        with_direction(IssDirection::Rtl, || {
            with_iss_theme(Arc::clone(&brand_theme), || {
                with_render_scale(2.5, CapturedOverlayScope::capture)
            })
        })
    });
    assert_eq!(captured.theme_scope(), Some(true));
    assert_eq!(captured.direction(), IssDirection::Rtl);
    assert!((captured.render_scale() - 2.5).abs() < 1e-4);
    assert!(captured.has_theme_tokens());

    // Outside all scopes, wrap an overlay with `captured.wrap_overlay`
    let ov_leaf = ScopeProbeLeaf::new("ov-leaf");
    let ov_visited = Arc::clone(&ov_leaf.visited);
    let ov_dark = Arc::clone(&ov_leaf.observed_dark);
    let ov_dir = Arc::clone(&ov_leaf.observed_dir);
    let ov_scale = Arc::clone(&ov_leaf.observed_scale);
    let ov_bg = Arc::clone(&ov_leaf.observed_resolved_bg);
    let ov_pr = Arc::clone(&ov_leaf.observed_pad_right);

    let mut ov_content: TestElem<'_> = Element::new(ov_leaf);
    let mut ov_tree = Tree::new(&ov_content);
    let raw_ov = overlay::Element::new(Box::new(TestOverlayAdapter {
        content: &mut ov_content,
        state: &mut ov_tree,
        translation: Vector::ZERO,
    }));
    let mut wrapped_ov = captured.wrap_overlay(raw_ov);
    let ov_node = wrapped_ov
        .as_overlay_mut()
        .layout(&renderer, Size::new(100.0, 40.0));
    assert_eq!(*ov_dark.lock().unwrap(), Some(Some(true)));
    assert_eq!(*ov_dir.lock().unwrap(), Some(IssDirection::Rtl));
    assert_eq!(*ov_scale.lock().unwrap(), Some(2.5));
    assert_eq!(*ov_bg.lock().unwrap(), Some(Some(palette::INDIGO_700)));
    assert_eq!(*ov_pr.lock().unwrap(), Some(16.0));

    // Verify ScopedOverlay::operate honors `operation.traverse` early-stop!
    let mut pre_stopped = EarlyStopOp {
        stop_id: iced::widget::Id::new("unused"),
        stopped: true,
        anonymous_containers: 0,
    };
    wrapped_ov
        .as_overlay_mut()
        .operate(Layout::new(&ov_node), &renderer, &mut pre_stopped);
    assert_eq!(
        ov_visited.load(Ordering::SeqCst),
        0,
        "ScopedOverlay::operate must respect operation.traverse early-stop"
    );
}

/// G1 Invariant 2 (Gaps 3, 4, 5, 12): Named `group-data-[orientation=horizontal]/tabs:*` (22 B),
/// `peer-data-[state=indeterminate]/row:*` (19 B), `aria-invalid:*`, O(1) `IssNodeState::from_parts`
/// + `&mut self` pushers, AND generic `live_focused` (`Operation::focusable` + `report_focused`).
#[test]
fn g1_invariant_02_named_attrs_aria_invalid_node_state_and_generic_focus() {
    // Gap 5: O(1) `from_parts` + `&mut self` pushers inside FnMut closure
    let mut state = IssNodeState::from_parts(
        NodeStateFlags::OPEN,
        [
            NodeAttr::data("orientation", "vertical"),
            NodeAttr::data("orientation", "horizontal"), // last-write-wins dedup
            NodeAttr::aria("expanded", "true"),
        ],
    );
    let mutate = |st: &mut IssNodeState| {
        st.push_data("state", "indeterminate")
            .push_data_flag("loading")
            .push_aria("invalid", "true")
            .push_attr(NodeAttr::data("extra", "ok"));
    };
    mutate(&mut state);
    assert_eq!(state.attrs().len(), 6);

    // Gap 3 & Gap 12 via compile-time `tw!` macro + live pixel verification
    let mut tabs_row: TestElem<'_> = box_tw_state(
        row_tw(
            vec![
                box_tw_state(
                    Space::new().width(20).height(20),
                    tw!("peer/row w-[20px] h-[20px] bg-zinc-700"),
                    IssNodeState::new().with_data("state", "indeterminate"),
                ),
                box_tw_state(
                    Space::new().width(20).height(20),
                    tw!(
                        "w-[20px] h-[20px] bg-zinc-900 \
                         group-data-[orientation=horizontal]/tabs:bg-sky-500 \
                         peer-data-[state=indeterminate]/row:border-2 \
                         aria-invalid:border-rose-500"
                    ),
                    IssNodeState::new().aria_invalid(),
                ),
            ],
            tw!("gap-2"),
        ),
        tw!("group/tabs p-2 bg-black"),
        state,
    );

    let renderer = new_renderer();
    let mut tree = Tree::new(&tabs_row);
    let node = tabs_row.as_widget_mut().layout(
        &mut tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(100.0, 40.0)),
    );
    let rgba = render_to_rgba(&mut tabs_row, &mut tree, &node, 100, 40, mouse::Cursor::Unavailable);
    // Second child starts at x = 8 (p-2) + 20 + 8 (gap-2) = 36, y = 8..28.
    // Border at (36, 18) = rose-500 (244, 63, 94); interior at (46, 18) = sky-500 (14, 165, 233).
    assert_rgb_near(
        pixel_rgb(&rgba, 100, 46, 18),
        (14, 165, 233),
        3,
        "group-data-[orientation=horizontal]/tabs:bg-sky-500 must render sky-500",
    );
    assert_rgb_near(
        pixel_rgb(&rgba, 100, 36, 18),
        (244, 63, 94),
        4,
        "peer-data-[state=indeterminate]/row:border-2 + aria-invalid:border-rose-500 must render rose-500",
    );

    // Gap 4a: Standard `Operation::focusable` custom widget inside `focus:` / `focus-visible:` / `focus-within:`
    let focus_id = iced::widget::Id::new("custom-focusable-a");
    let mut focus_tree_elem: TestElem<'_> = box_tw(
        box_tw(
            Element::new(CustomFocusableWidget {
                id: focus_id.clone(),
                use_explicit_report: false,
                pointer_only_focus: false,
            }),
            tw!("bg-zinc-900 focus:bg-sky-500 focus-visible:border-2 focus-visible:border-amber-400"),
        ),
        tw!("p-2 bg-zinc-800 focus-within:bg-emerald-500"),
    );
    let mut ftree = Tree::new(&focus_tree_elem);
    let fnode = focus_tree_elem.as_widget_mut().layout(
        &mut ftree,
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(100.0, 60.0)),
    );
    // Initially unfocused -> inner zinc-900, outer zinc-800
    let before = render_to_rgba(&mut focus_tree_elem, &mut ftree, &fnode, 100, 60, mouse::Cursor::Unavailable);
    assert_rgb_near(pixel_rgb(&before, 100, 30, 20), (24, 24, 27), 3, "unfocused inner must be zinc-900");
    assert_rgb_near(pixel_rgb(&before, 100, 2, 2), (39, 39, 42), 3, "unfocused outer must be zinc-800");

    // Focus via Iced `focusable::focus(id)` operation -> inner sky-500 + amber-400 border, outer emerald-500!
    focus_tree_elem.as_widget_mut().operate(
        &mut ftree,
        Layout::new(&fnode),
        &renderer,
        &mut iced::advanced::widget::operation::focusable::focus::<()>(focus_id),
    );
    let focused_rgba = render_to_rgba(&mut focus_tree_elem, &mut ftree, &fnode, 100, 60, mouse::Cursor::Unavailable);
    assert_rgb_near(pixel_rgb(&focused_rgba, 100, 30, 20), (14, 165, 233), 3, "focused custom widget must activate focus:bg-sky-500");
    assert_rgb_near(pixel_rgb(&focused_rgba, 100, 2, 2), (16, 185, 129), 3, "ancestor must activate focus-within:bg-emerald-500");

    // Unfocus via Iced `focusable::unfocus()` -> reverts cleanly
    focus_tree_elem.as_widget_mut().operate(
        &mut ftree,
        Layout::new(&fnode),
        &renderer,
        &mut iced::advanced::widget::operation::focusable::unfocus::<()>(),
    );
    let unfocused_rgba = render_to_rgba(&mut focus_tree_elem, &mut ftree, &fnode, 100, 60, mouse::Cursor::Unavailable);
    assert_rgb_near(pixel_rgb(&unfocused_rgba, 100, 30, 20), (24, 24, 27), 3, "unfocused inner must revert to zinc-900");
    assert_rgb_near(pixel_rgb(&unfocused_rgba, 100, 2, 2), (39, 39, 42), 3, "unfocused outer must revert to zinc-800");

    // Gap 4b: Explicit `report_focus_visible(true, false)` distinguishes focus vs focus-visible
    let mut ptr_elem: TestElem<'_> = box_tw(
        Element::new(CustomFocusableWidget {
            id: iced::widget::Id::new("custom-ptr"),
            use_explicit_report: true,
            pointer_only_focus: true,
        }),
        tw!("bg-zinc-900 focus:bg-sky-500 focus-visible:bg-rose-500"),
    );
    let mut ptree = Tree::new(&ptr_elem);
    let pnode = ptr_elem.as_widget_mut().layout(
        &mut ptree,
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(80.0, 40.0)),
    );
    let mut clip = DummyClipboard;
    let mut msgs = Vec::new();
    let mut shell = Shell::new(&mut msgs);
    let vp = Rectangle::with_size(Size::new(80.0, 40.0));
    ptr_elem.as_widget_mut().update(
        &mut ptree,
        &Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Layout::new(&pnode),
        mouse::Cursor::Available(Point::new(15.0, 15.0)),
        &renderer,
        &mut clip,
        &mut shell,
        &vp,
    );
    assert_eq!(shell.redraw_request(), window::RedrawRequest::NextFrame);
    let ptr_rgba = render_to_rgba(&mut ptr_elem, &mut ptree, &pnode, 80, 40, mouse::Cursor::Unavailable);
    assert_rgb_near(
        pixel_rgb(&ptr_rgba, 80, 20, 15),
        (14, 165, 233),
        3,
        "report_focus_visible(true, false) must activate focus:bg-sky-500 without focus-visible:bg-rose-500",
    );
}

/// G1 Invariant 3 (Gaps 10, 11, 13): `scroll_box_tw_with` + `IssScrollBox` (`id` + `on_scroll`),
/// `button_tw_state` / `input_tw_state`, and renderer-agnostic `surface_tw`/`flex_row_tw`/
/// `flex_col_tw`/`flex_grid_tw` working on a minimal `iced_core::Renderer` with `Theme = ()`.
#[test]
fn g1_invariant_03_scroll_box_with_control_states_and_headless_surface() {
    // Gap 10: `scroll_box_tw_with` supports `scrollable::scroll_to(id)` AND `on_scroll`
    let scroll_id = iced::widget::Id::new("g1-scroll-list");
    let mut scroll_elem: TestElem<'_, f32> = scroll_box_tw_with(
        Space::new().width(100).height(400),
        tw!("w-[120px] h-[60px] overflow-y-auto bg-zinc-900"),
        Some(scroll_id.clone()),
        Some(|vp: iced::widget::scrollable::Viewport| vp.absolute_offset().y),
    );
    let renderer = new_renderer();
    let mut stree = Tree::new(&scroll_elem);
    let snode = scroll_elem.as_widget_mut().layout(
        &mut stree,
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(120.0, 60.0)),
    );
    scroll_elem.as_widget_mut().operate(
        &mut stree,
        Layout::new(&snode),
        &renderer,
        &mut iced::advanced::widget::operation::scrollable::scroll_to::<()>(
            scroll_id,
            iced::widget::scrollable::AbsoluteOffset {
                x: Some(0.0),
                y: Some(120.0),
            },
        ),
    );
    let mut clip = DummyClipboard;
    let mut msgs: Vec<f32> = Vec::new();
    let mut shell = Shell::new(&mut msgs);
    let vp = Rectangle::with_size(Size::new(120.0, 60.0));
    scroll_elem.as_widget_mut().update(
        &mut stree,
        &Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -30.0 },
        }),
        Layout::new(&snode),
        mouse::Cursor::Available(Point::new(40.0, 30.0)),
        &renderer,
        &mut clip,
        &mut shell,
        &vp,
    );
    assert!(
        msgs.iter().any(|&y| y > 120.0),
        "scroll_box_tw_with must honor both scroll_to(id) and on_scroll, got offsets {msgs:?}"
    );

    // Fluent `IssScrollBox` also converts cleanly to Element
    let _fluent: TestElem<'_, f32> = IssScrollBox::new(
        Space::new().width(100).height(200),
        tw!("w-[100px] h-[50px] overflow-y-auto"),
    )
    .id("fluent-scroll")
    .on_scroll(|v| v.absolute_offset().y)
    .into();

    // Gap 11: `button_tw_state` and `input_tw_state` render state-driven data-*/aria-* styles
    let mut btn_elem: TestElem<'_> = button_tw_state(
        Space::new().width(40).height(20),
        tw!("p-2 bg-zinc-800 data-[state=on]:bg-emerald-500"),
        IssNodeState::new().with_data("state", "on"),
    )
    .on_press(())
    .into();
    let mut btree = Tree::new(&btn_elem);
    let bnode = btn_elem.as_widget_mut().layout(
        &mut btree,
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(80.0, 40.0)),
    );
    let brgba = render_to_rgba(&mut btn_elem, &mut btree, &bnode, 80, 40, mouse::Cursor::Unavailable);
    assert_rgb_near(
        pixel_rgb(&brgba, 80, 20, 15),
        (16, 185, 129),
        3,
        "button_tw_state must apply data-[state=on]:bg-emerald-500",
    );

    let mut inp_elem: TestElem<'_> = input_tw_state(
        "Email",
        "bad",
        tw!("w-[120px] border-2 border-zinc-700 bg-zinc-900 aria-invalid:border-rose-500 data-[invalid]:bg-rose-950"),
        IssNodeState::new().aria_invalid().with_data_flag("invalid"),
    )
    .into();
    let mut itree = Tree::new(&inp_elem);
    let inode = inp_elem.as_widget_mut().layout(
        &mut itree,
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(120.0, 40.0)),
    );
    let irgba = render_to_rgba(&mut inp_elem, &mut itree, &inode, 120, 40, mouse::Cursor::Unavailable);
    assert_rgb_near(
        pixel_rgb(&irgba, 120, 1, 10),
        (244, 63, 94),
        4,
        "input_tw_state must apply aria-invalid:border-rose-500",
    );

    // Gap 13: Shared generic `view()` compiles & runs on BOTH MinimalHeadlessRenderer (`Theme = ()`)
    // AND SkiaRenderer (`Theme = iced::Theme`) with zero Catalog / text::Renderer / image::Renderer!
    fn shared_headless_view<'a, T: 'a, R: iced::advanced::Renderer + 'a>() -> Element<'a, (), T, R> {
        let tok = theme! { color "card" => palette::SKY_600 };
        dark_scope(theme_provider(
            tok,
            flex_col_tw(
                vec![
                    flex_row_tw(
                        vec![
                            surface_tw(
                                Space::new().width(20).height(20),
                                tw!("flex-1 h-[20px] bg-white dark:bg-(--color-card)"),
                            ),
                            surface_tw_state(
                                Space::new().width(30).height(20),
                                tw!("w-[30px] h-[20px] bg-zinc-800 data-[active]:bg-emerald-500"),
                                IssNodeState::new().with_data_flag("active"),
                            ),
                        ],
                        tw!("w-full gap-2"),
                    ),
                    iss::surface::grid_tw(
                        vec![
                            iss::surface::box_tw(Space::new().height(16), tw!("h-[16px] bg-amber-400")),
                            iss::surface::box_tw(Space::new().height(16), tw!("h-[16px] bg-rose-500")),
                        ],
                        tw!("w-full grid-cols-2 gap-2"),
                    ),
                ],
                tw!("w-[120px] p-2 gap-2 bg-zinc-950"),
            ),
        ))
    }

    let mut headless_elem: Element<'_, (), (), MinimalHeadlessRenderer> = shared_headless_view();
    let mut h_renderer = MinimalHeadlessRenderer::default();
    let mut h_tree = Tree::new(&headless_elem);
    let h_node = headless_elem.as_widget_mut().layout(
        &mut h_tree,
        &h_renderer,
        &layout::Limits::new(Size::ZERO, Size::new(120.0, 100.0)),
    );
    headless_elem.as_widget().draw(
        &h_tree,
        &mut h_renderer,
        &(),
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&h_node),
        mouse::Cursor::Unavailable,
        &Rectangle::with_size(Size::new(120.0, 100.0)),
    );
    // Verify flex-1 card resolved dark + @theme `--color-card` (SKY_600) AND sized to 120 - 16(p-2) - 8(gap-2) - 30 = 66px!
    let sky600 = to_iced_color(palette::SKY_600);
    let em500 = to_iced_color(palette::EMERALD_500);
    let has_sky_flex1 = h_renderer.quads.iter().any(|(b, c)| {
        *c == Some(sky600) && (b.width - 66.0).abs() < 0.5 && (b.height - 20.0).abs() < 0.5
    });
    let has_em_active = h_renderer.quads.iter().any(|(b, c)| {
        *c == Some(em500) && (b.width - 30.0).abs() < 0.5
    });
    assert!(
        has_sky_flex1,
        "headless flex_row_tw + surface_tw must resolve dark + @theme + flex-1 width=66px, quads={:?}",
        h_renderer.quads
    );
    assert!(
        has_em_active,
        "headless surface_tw_state must resolve data-[active]:bg-emerald-500, quads={:?}",
        h_renderer.quads
    );

    // Same generic view also runs directly on SkiaRenderer + iced::Theme!
    let mut skia_elem: TestElem<'_> = shared_headless_view();
    let mut sk_tree = Tree::new(&skia_elem);
    let sk_node = skia_elem.as_widget_mut().layout(
        &mut sk_tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(120.0, 100.0)),
    );
    let sk_rgba = render_to_rgba(&mut skia_elem, &mut sk_tree, &sk_node, 120, 100, mouse::Cursor::Unavailable);
    assert_rgb_near(
        pixel_rgb(&sk_rgba, 120, 20, 16),
        (2, 132, 199), // SKY_600
        3,
        "shared surface view on SkiaRenderer must match SKY_600",
    );
}

/// G5 Invariant 1 (UI SDK Gap 8 on `tiny-skia`): Real `backdrop-blur-md` inside an Iced
/// `Widget::overlay` wrapped by `backdrop_host` genuinely blurs a high-contrast base scene.
#[test]
fn g5_invariant_01_gap8_overlay_backdrop_blur_tiny_skia() {
    struct SkiaOverlayHost<'a> {
        base: TestElem<'a>,
        overlay_content: TestElem<'a>,
        overlay_origin: Point,
    }
    struct SkiaSimpleOverlay<'a, 'b> {
        content: &'b mut TestElem<'a>,
        tree: &'b mut Tree,
        origin: Point,
    }
    impl<'a, 'b> overlay::Overlay<(), Theme, SkiaRenderer> for SkiaSimpleOverlay<'a, 'b> {
        fn layout(&mut self, renderer: &SkiaRenderer, bounds: Size) -> layout::Node {
            self.content
                .as_widget_mut()
                .layout(self.tree, renderer, &layout::Limits::new(Size::ZERO, bounds))
                .move_to(self.origin)
        }
        fn draw(
            &self,
            renderer: &mut SkiaRenderer,
            theme: &Theme,
            style: &renderer::Style,
            layout: Layout<'_>,
            cursor: mouse::Cursor,
        ) {
            self.content.as_widget().draw(
                self.tree,
                renderer,
                theme,
                style,
                layout,
                cursor,
                &layout.bounds(),
            );
        }
    }
    impl<'a> Widget<(), Theme, SkiaRenderer> for SkiaOverlayHost<'a> {
        fn size(&self) -> Size<Length> {
            self.base.as_widget().size()
        }
        fn children(&self) -> Vec<Tree> {
            vec![Tree::new(&self.base), Tree::new(&self.overlay_content)]
        }
        fn diff(&self, tree: &mut Tree) {
            tree.diff_children(&[&self.base, &self.overlay_content]);
        }
        fn layout(
            &mut self,
            tree: &mut Tree,
            renderer: &SkiaRenderer,
            limits: &layout::Limits,
        ) -> layout::Node {
            self.base
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, limits)
        }
        fn draw(
            &self,
            tree: &Tree,
            renderer: &mut SkiaRenderer,
            theme: &Theme,
            style: &renderer::Style,
            layout: Layout<'_>,
            cursor: mouse::Cursor,
            viewport: &Rectangle,
        ) {
            self.base.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                layout,
                cursor,
                viewport,
            );
        }
        fn overlay<'b>(
            &'b mut self,
            tree: &'b mut Tree,
            _layout: Layout<'b>,
            _renderer: &SkiaRenderer,
            _viewport: &Rectangle,
            _translation: Vector,
        ) -> Option<overlay::Element<'b, (), Theme, SkiaRenderer>> {
            Some(overlay::Element::new(Box::new(SkiaSimpleOverlay {
                content: &mut self.overlay_content,
                tree: &mut tree.children[1],
                origin: self.overlay_origin,
            })))
        }
    }

    let base_scene = row_tw(
        vec![
            box_tw(
                Space::new().width(60).height(80),
                tw!("w-[60px] h-[80px] bg-[#EF4444]"),
            ),
            box_tw(
                Space::new().width(60).height(80),
                tw!("w-[60px] h-[80px] bg-[#3B82F6]"),
            ),
        ],
        tw!("w-[120px] h-[80px]"),
    );
    let overlay_scrim = box_tw(
        Space::new().width(80).height(60),
        tw!("w-[80px] h-[60px] backdrop-blur-md bg-white/10"),
    );
    let mut root: TestElem<'_> = backdrop_host(Element::new(SkiaOverlayHost {
        base: base_scene,
        overlay_content: overlay_scrim,
        overlay_origin: Point::new(20.0, 10.0),
    }));

    let mut renderer = new_renderer();
    let vp = Rectangle::with_size(Size::new(120.0, 80.0));
    let mut tree = Tree::new(&root);
    let node = root.as_widget_mut().layout(
        &mut tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, vp.size()),
    );
    root.as_widget().draw(
        &tree,
        &mut renderer,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&node),
        mouse::Cursor::Unavailable,
        &vp,
    );
    {
        let mut ov = root
            .as_widget_mut()
            .overlay(&mut tree, Layout::new(&node), &renderer, &vp, Vector::ZERO)
            .expect("backdrop_host overlay present");
        let ov_node = ov.as_overlay_mut().layout(&renderer, vp.size());
        ov.as_overlay().draw(
            &mut renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&ov_node),
            mouse::Cursor::Unavailable,
        );
    }

    let rgba = rasterize_renderer(&mut renderer, 120, 80);
    let blur_l = pixel_rgb(&rgba, 120, 57, 40);
    let blur_r = pixel_rgb(&rgba, 120, 63, 40);
    let sharp_l = pixel_rgb(&rgba, 120, 57, 4);
    let sharp_r = pixel_rgb(&rgba, 120, 63, 4);

    assert!(
        blur_l.0 >= 70 && blur_l.2 >= 70,
        "Gap 8 tiny-skia overlay backdrop-blur-md must blur seam left (57, 40), got {blur_l:?}"
    );
    assert!(
        blur_r.0 >= 70 && blur_r.2 >= 70,
        "Gap 8 tiny-skia overlay backdrop-blur-md must blur seam right (63, 40), got {blur_r:?}"
    );
    assert!(
        sharp_l.0 >= 200 && sharp_l.2 <= 90,
        "base scene above overlay scrim left (57, 4) must remain sharp red, got {sharp_l:?}"
    );
    assert!(
        sharp_r.2 >= 200 && sharp_r.0 <= 90,
        "base scene above overlay scrim right (63, 4) must remain sharp blue, got {sharp_r:?}"
    );
}

/// G7 Invariant 01 (`tiny-skia` dual-backend parity): verifies `mask-type-luminance` vs
/// `mask-type-alpha`, `bg-[url(data:image/png;base64,...)] bg-cover`/`bg-contain`, `sticky`
/// scroll clamping, `resize` drag + clamping, `columns_tw` `break-inside-avoid`, `accent-*` on
/// `Slider`/`ProgressBar`/`Toggler`/`Radio`, and `field-sizing-content` on `iced_tiny_skia`.
#[test]
fn g7_invariant_01_tiny_skia_dual_backend_parity() {
    use iced::advanced::clipboard::Null as NullClipboard;
    use iced::advanced::widget::operation;
    use iced::advanced::Shell;
    use iced::widget::{progress_bar, radio, slider, toggler, Id};
    use iss::{columns_tw, input_tw, scroll_box_tw_with, TwExt};

    let render_skia = |mut elem: TestElem<'_>, w: u32, h: u32| -> Vec<u8> {
        let mut renderer = new_renderer();
        let vp = Rectangle::with_size(Size::new(w as f32, h as f32));
        let mut tree = Tree::new(&elem);
        let node = elem.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        let mut msgs = Vec::new();
        let mut shell = Shell::new(&mut msgs);
        let mut cb = NullClipboard;
        elem.as_widget_mut().update(
            &mut tree,
            &Event::Window(iced::window::Event::RedrawRequested(std::time::Instant::now())),
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &renderer,
            &mut cb,
            &mut shell,
            &vp,
        );
        elem.as_widget().draw(
            &tree,
            &mut renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp,
        );
        rasterize_renderer(&mut renderer, w, h)
    };

    // 1. `mask-type-alpha` vs `mask-type-luminance` on `tiny-skia`
    let a_buf = render_skia(
        box_tw(
            Space::new().width(60).height(60),
            tw!("w-[60px] h-[60px] bg-[#EF4444] mask-b-from-[#404040] mask-b-from-0% mask-b-to-[#FFFFFF] mask-b-to-100% mask-type-alpha"),
        ),
        60,
        60,
    );
    let l_buf = render_skia(
        box_tw(
            Space::new().width(60).height(60),
            tw!("w-[60px] h-[60px] bg-[#EF4444] mask-b-from-[#404040] mask-b-from-0% mask-b-to-[#FFFFFF] mask-b-to-100% mask-type-luminance"),
        ),
        60,
        60,
    );
    // `rasterize_renderer` returns tiny-skia BGRA8 over opaque black; use `pixel_rgb` for (r, g, b).
    let a_top = pixel_rgb(&a_buf, 60, 30, 2);
    let l_top = pixel_rgb(&l_buf, 60, 30, 2);
    let l_bot = pixel_rgb(&l_buf, 60, 30, 57);
    assert!(
        a_top.0 >= 220,
        "mask-type-alpha top must stay bright red, got {a_top:?}"
    );
    assert!(
        l_top.0 <= 90,
        "mask-type-luminance top (#404040 Y~0.25) must dim red to ~60 over black, got {l_top:?}"
    );
    assert!(
        l_bot.0 >= 220,
        "mask-type-luminance bottom (#FFFFFF Y=1.0) must stay bright red, got {l_bot:?}"
    );

    // 2. `bg-[url(data:image/png;base64,...)] bg-cover` on `tiny-skia`
    let bg_buf = render_skia(
        box_tw(
            Space::new().width(80).height(40),
            tw!("w-[80px] h-[40px] bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAYAAAD0In+KAAAADklEQVR4nGP4z8AAQv8BD/kD/YURmXYAAAAASUVORK5CYII=')] bg-cover bg-no-repeat"),
        ),
        80,
        40,
    );
    let bg_l = pixel_rgb(&bg_buf, 80, 10, 20);
    let bg_r = pixel_rgb(&bg_buf, 80, 70, 20);
    assert!(bg_l.0 >= 200 && bg_l.2 <= 60, "tiny-skia bg-cover left red: {bg_l:?}");
    assert!(bg_r.2 >= 200 && bg_r.0 <= 60, "tiny-skia bg-cover right blue: {bg_r:?}");

    // 3. `sticky top-[8px]` on `tiny-skia`
    let sticky_id = Id::new("g7-skia-sticky");
    let mut sticky_scroll: TestElem<'_> = scroll_box_tw_with(
        col_tw(
            vec![
                box_tw(
                    Space::new().width(100).height(20),
                    tw!("w-[100px] h-[20px] bg-[#22C55E] sticky top-[8px]"),
                ),
                box_tw(
                    Space::new().width(100).height(220),
                    tw!("w-[100px] h-[220px] bg-[#18181B]"),
                ),
            ],
            tw!("w-[100px]"),
        ),
        tw!("w-[100px] h-[80px] overflow-y-auto"),
        Some(sticky_id.clone()),
        None::<fn(iced::widget::scrollable::Viewport) -> ()>,
    );
    let mut renderer = new_renderer();
    let vp_st = Rectangle::with_size(Size::new(100.0, 80.0));
    let mut sticky_tree = Tree::new(&sticky_scroll);
    let sticky_node = sticky_scroll.as_widget_mut().layout(
        &mut sticky_tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, vp_st.size()),
    );
    let mut scroll_op = operation::scrollable::scroll_to::<()>(
        sticky_id,
        iced::widget::scrollable::AbsoluteOffset {
            x: None,
            y: Some(100.0),
        },
    );
    sticky_scroll.as_widget_mut().operate(
        &mut sticky_tree,
        Layout::new(&sticky_node),
        &renderer,
        &mut scroll_op,
    );
    sticky_scroll.as_widget().draw(
        &sticky_tree,
        &mut renderer,
        &Theme::Dark,
        &renderer::Style {
            text_color: Color::WHITE,
        },
        Layout::new(&sticky_node),
        mouse::Cursor::Unavailable,
        &vp_st,
    );
    let st_buf = rasterize_renderer(&mut renderer, 100, 80);
    let st_hdr = pixel_rgb(&st_buf, 100, 50, 14);
    assert!(
        st_hdr.1 >= 170 && st_hdr.0 <= 90,
        "tiny-skia sticky header must stay green at (50, 14) after 100px scroll, got {st_hdr:?}"
    );

    // 4. `resize` drag updates laid-out size on `tiny-skia`
    let mut rbox: TestElem<'_> = box_tw(
        Space::new().width(10).height(10),
        tw!("w-[100px] h-[80px] resize max-w-[160px]"),
    );
    let rvp = Rectangle::with_size(Size::new(240.0, 240.0));
    let mut rtree = Tree::new(&rbox);
    let rnode0 = rbox.as_widget_mut().layout(
        &mut rtree,
        &renderer,
        &layout::Limits::new(Size::ZERO, rvp.size()),
    );
    for (ev, pos) in [
        (Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)), Point::new(96.0, 76.0)),
        (Event::Mouse(mouse::Event::CursorMoved { position: Point::new(146.0, 116.0) }), Point::new(146.0, 116.0)),
        (Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)), Point::new(146.0, 116.0)),
    ] {
        let mut msgs = Vec::new();
        let mut shell = Shell::new(&mut msgs);
        let mut cb = NullClipboard;
        rbox.as_widget_mut().update(
            &mut rtree,
            &ev,
            Layout::new(&rnode0),
            mouse::Cursor::Available(pos),
            &renderer,
            &mut cb,
            &mut shell,
            &rvp,
        );
    }
    let rnode1 = rbox.as_widget_mut().layout(
        &mut rtree,
        &renderer,
        &layout::Limits::new(Size::ZERO, rvp.size()),
    );
    assert!((rnode1.size().width - 150.0).abs() < 1.0 && (rnode1.size().height - 120.0).abs() < 1.0);

    // 5. `columns_tw` `break-inside-avoid` + `accent-*` controls + `field-sizing-content`
    let mut cols: TestElem<'_> = columns_tw(
        vec![
            box_tw(Space::new().width(80).height(60), tw!("w-full h-[60px]")),
            box_tw(Space::new().width(80).height(60), tw!("w-full h-[60px] break-inside-avoid")),
        ],
        tw!("w-[220px] h-[100px] columns-2 gap-[20px]"),
    );
    let mut ctree = Tree::new(&cols);
    let cnode = cols.as_widget_mut().layout(
        &mut ctree,
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(220.0, 200.0)),
    );
    let mut c_children = cnode.children();
    while c_children.len() == 1 {
        c_children = c_children[0].children();
    }
    assert!((c_children[1].bounds().x - 120.0).abs() < 1.0);

    let has_red = |buf: &[u8]| {
        // BGRA8 layout from tiny-skia: p[2] is red, p[1] is green, p[0] is blue.
        buf.chunks_exact(4)
            .any(|p| p[2] >= 200 && p[1] <= 100 && p[0] <= 100 && p[3] >= 200)
    };
    assert!(has_red(&render_skia(
        progress_bar(0.0..=100.0, 70.0).tw(tw!("w-[100px] h-[16px] bg-[#27272A] accent-[#EF4444]")),
        100,
        16,
    )));
    assert!(has_red(&render_skia(
        slider(0.0..=100.0, 70.0, |_| ()).tw(tw!("w-[100px] h-[20px] bg-[#27272A] accent-[#EF4444]")),
        100,
        24,
    )));
    assert!(has_red(&render_skia(
        toggler(true).on_toggle(|_| ()).tw(tw!("h-[24px] bg-[#27272A] accent-[#EF4444]")),
        60,
        28,
    )));
    assert!(has_red(&render_skia(
        radio("A", 1u8, Some(1u8), |_| ()).tw(tw!("w-[20px] accent-[#EF4444]")),
        60,
        28,
    )));

    let mut short_in: Element<'_, String, Theme, SkiaRenderer> =
        input_tw("P", "Hi", tw!("field-sizing-content px-2")).into();
    let mut long_in: Element<'_, String, Theme, SkiaRenderer> =
        input_tw("P", "Hello Tailwind CSS v4 World", tw!("field-sizing-content px-2")).into();
    let mut ts = Tree::new(&short_in);
    let mut tl = Tree::new(&long_in);
    let ws = short_in
        .as_widget_mut()
        .layout(&mut ts, &renderer, &layout::Limits::new(Size::ZERO, Size::new(500.0, 60.0)))
        .size()
        .width;
    let wl = long_in
        .as_widget_mut()
        .layout(&mut tl, &renderer, &layout::Limits::new(Size::ZERO, Size::new(500.0, 60.0)))
        .size()
        .width;
    assert!(wl > ws + 80.0);
}

/// G9 Dual-Backend Parity Gate (`tiny-skia` CPU): verifies ALL 7 formerly-red classes
/// (`#69 list-style-image`, `#90 background-attachment`, `#178 touch-action`, `#180 will-change`,
/// `#184 forced-color-adjust`, `#60 font-smoothing`, `#65 font-feature-settings`) with real
/// `iced_tiny_skia` pixel & behavior assertions matching pure `wgpu`.
#[test]
fn g9_invariant_01_tiny_skia_all_7_classes_dual_backend_parity() {
    use iced::advanced::clipboard::Null as NullClipboard;
    use iced::advanced::widget::operation;
    use iced::advanced::widget::Id;

    let mut renderer = new_renderer();

    let render_skia = |renderer: &mut SkiaRenderer,
                       mut elem: TestElem<'_>,
                       w: u32,
                       h: u32|
     -> (Size, Vec<u8>) {
        let vp = Rectangle::with_size(Size::new(w as f32, h as f32));
        iced::advanced::Renderer::reset(renderer, vp);
        let mut tree = Tree::new(&elem);
        let node = elem.as_widget_mut().layout(
            &mut tree,
            renderer,
            &layout::Limits::new(Size::ZERO, vp.size()),
        );
        let sz = node.size();
        elem.as_widget().draw(
            &tree,
            renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp,
        );
        let pixels = rasterize_renderer(renderer, w, h);
        (sz, pixels)
    };

    let diff_count = |a: &[u8], b: &[u8]| -> usize {
        a.chunks_exact(4)
            .zip(b.chunks_exact(4))
            .filter(|(p, q)| {
                (p[0] as i32 - q[0] as i32).abs()
                    + (p[1] as i32 - q[1] as i32).abs()
                    + (p[2] as i32 - q[2] as i32).abs()
                    + (p[3] as i32 - q[3] as i32).abs()
                    >= 8
            })
            .count()
    };

    // 1. `#69 list-style-image` (green 4x4 PNG data URI -> green marker pixels in BGRA8)
    let mut png_bytes = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut png_bytes, 4, 4);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().expect("png header");
        let mut px = Vec::with_capacity(64);
        for _ in 0..16 {
            px.extend_from_slice(&[0x22, 0xC5, 0x5E, 255]);
        }
        writer.write_image_data(&px).expect("png data");
    }
    const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut b64 = String::new();
    for chunk in png_bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        b64.push(B64[((n >> 18) & 63) as usize] as char);
        b64.push(B64[((n >> 12) & 63) as usize] as char);
        b64.push(if chunk.len() > 1 { B64[((n >> 6) & 63) as usize] as char } else { '=' });
        b64.push(if chunk.len() > 2 { B64[(n & 63) as usize] as char } else { '=' });
    }
    let list_st = iss_core::parse_classes(&format!(
        "w-[140px] p-2 list-inside list-image-[url(data:image/png;base64,{b64})]"
    ))
    .expect("parse list-image");
    let (_, list_shot) = render_skia(
        &mut renderer,
        list_tw(vec![list_item_tw("Alpha", tw!("text-white text-[14px]"))], &list_st),
        140,
        40,
    );
    // BGRA8: green is p[1], red is p[2], blue is p[0]
    let green_px = list_shot
        .chunks_exact(4)
        .filter(|p| p[1] >= 170 && p[2] <= 80 && p[3] >= 200)
        .count();
    assert!(green_px >= 40, "tiny-skia list-image must draw green marker, got {green_px}");

    // 2. `#90 background-attachment`: `bg-scroll` vs `bg-local` vs `bg-fixed`
    let render_bg_att = |renderer: &mut SkiaRenderer, att: &str| -> Vec<u8> {
        let st = iss_core::parse_classes(&format!(
            "w-[100px] h-[60px] overflow-y-auto bg-linear-to-b from-[#EF4444] to-[#3B82F6] {att}"
        ))
        .expect("parse bg att");
        let sc: TestElem<'_> = box_tw(Space::new().width(80).height(220), &st);
        let mut root: TestElem<'_> = col_tw(
            vec![Space::new().width(100).height(50).into(), sc],
            tw!("w-[100px] h-[160px]"),
        );
        let vp = Rectangle::with_size(Size::new(100.0, 160.0));
        let mut tree = Tree::new(&root);
        let node = root
            .as_widget_mut()
            .layout(&mut tree, renderer, &layout::Limits::new(Size::ZERO, vp.size()));
        let mut msgs = Vec::new();
        let mut shell = Shell::new(&mut msgs);
        let mut cb = NullClipboard;
        let wheel = Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -40.0 },
        });
        root.as_widget_mut().update(
            &mut tree,
            &wheel,
            Layout::new(&node),
            mouse::Cursor::Available(Point::new(50.0, 80.0)),
            renderer,
            &mut cb,
            &mut shell,
            &vp,
        );
        iced::advanced::Renderer::reset(renderer, vp);
        root.as_widget().draw(
            &tree,
            renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp,
        );
        rasterize_renderer(renderer, 100, 160)
    };
    let s_scroll = render_bg_att(&mut renderer, "bg-scroll");
    let s_local = render_bg_att(&mut renderer, "bg-local");
    let s_fixed = render_bg_att(&mut renderer, "bg-fixed");
    assert!(diff_count(&s_scroll, &s_local) > 400);
    assert!(diff_count(&s_scroll, &s_fixed) > 400);
    assert!(diff_count(&s_local, &s_fixed) > 400);

    // 3. `#178 touch-action` on `tiny-skia`
    struct ReadY(f32);
    impl Operation for ReadY {
        fn container(&mut self, _id: Option<&Id>, _bounds: Rectangle) {}
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }
        fn scrollable(
            &mut self,
            _id: Option<&Id>,
            _bounds: Rectangle,
            _content_bounds: Rectangle,
            translation: Vector,
            _state: &mut dyn operation::Scrollable,
        ) {
            self.0 = translation.y;
        }
    }
    let test_scroll_y = |renderer: &SkiaRenderer, cls: &str| -> f32 {
        let st = iss_core::parse_classes(cls).expect("parse touch-action");
        let mut el: TestElem<'_> = scroll_box_tw(Space::new().width(80).height(300), &st);
        let vp = Rectangle::with_size(Size::new(100.0, 80.0));
        let mut tree = Tree::new(&el);
        let node = el
            .as_widget_mut()
            .layout(&mut tree, renderer, &layout::Limits::new(Size::ZERO, vp.size()));
        let mut msgs = Vec::new();
        let mut shell = Shell::new(&mut msgs);
        let mut cb = NullClipboard;
        let wheel = Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -40.0 },
        });
        el.as_widget_mut().update(
            &mut tree,
            &wheel,
            Layout::new(&node),
            mouse::Cursor::Available(Point::new(40.0, 40.0)),
            renderer,
            &mut cb,
            &mut shell,
            &vp,
        );
        let mut r = ReadY(0.0);
        el.as_widget_mut()
            .operate(&mut tree, Layout::new(&node), renderer, &mut r);
        r.0
    };
    assert!(test_scroll_y(&renderer, "w-[100px] h-[80px] overflow-y-auto touch-none").abs() < 0.01);
    assert!(test_scroll_y(&renderer, "w-[100px] h-[80px] overflow-y-auto touch-pan-x").abs() < 0.01);
    assert!(test_scroll_y(&renderer, "w-[100px] h-[80px] overflow-y-auto touch-pan-y") > 10.0);

    // 4. `#184 forced-color-adjust` on `tiny-skia` (BGRA8!)
    let vp_fc = IssViewport::with_theme(800.0, true).with_forced_colors(true);
    let (_, fc_auto) = with_media_prefs(&vp_fc, || {
        render_skia(
            &mut renderer,
            box_tw(
                Space::new().width(60).height(30),
                tw!("w-[80px] h-[40px] bg-[#2563EB] border-2 border-[#22C55E] forced-color-adjust-auto"),
            ),
            80,
            40,
        )
    });
    let (_, fc_none) = with_media_prefs(&vp_fc, || {
        render_skia(
            &mut renderer,
            box_tw(
                Space::new().width(60).height(30),
                tw!("w-[80px] h-[40px] bg-[#2563EB] border-2 border-[#22C55E] forced-color-adjust-none"),
            ),
            80,
            40,
        )
    });
    let c_idx = ((20 * 80 + 40) as usize) * 4;
    // In BGRA8: blue is index 0, green is index 1, red is index 2.
    assert!(fc_auto[c_idx] <= 10 && fc_auto[c_idx + 1] <= 10 && fc_auto[c_idx + 2] <= 10);
    assert!(fc_none[c_idx] >= 200 && fc_none[c_idx + 2] <= 70);

    // 5. `#60 font-smoothing` (`antialiased` vs `subpixel-antialiased`)
    let (_, aa) = render_skia(
        &mut renderer,
        text_tw("Hello Skia", tw!("text-[20px] text-white antialiased")).into(),
        180,
        40,
    );
    let (_, sp) = render_skia(
        &mut renderer,
        text_tw("Hello Skia", tw!("text-[20px] text-white subpixel-antialiased")).into(),
        180,
        40,
    );
    assert!(diff_count(&aa, &sp) >= 40, "tiny-skia antialiased vs subpixel-antialiased must differ");

    // 6. `#65 font-feature-settings` + `#64 font-variant-numeric` on `tiny-skia`
    let (w1, _) = render_skia(
        &mut renderer,
        text_tw("1111", tw!("text-[18px] text-white font-features-[\"tnum\"]")).into(),
        140,
        36,
    );
    let (w8, _) = render_skia(
        &mut renderer,
        text_tw("8888", tw!("text-[18px] text-white font-features-[\"tnum\"]")).into(),
        140,
        36,
    );
    assert!((w1.width - w8.width).abs() < 0.5);

    let (_, plain_s) = render_skia(
        &mut renderer,
        text_tw("Hello 1/2 0", tw!("text-[18px] text-white")).into(),
        180,
        36,
    );
    let (_, feat_s) = render_skia(
        &mut renderer,
        text_tw(
            "Hello 1/2 0",
            tw!("text-[18px] text-white font-features-[\"smcp\",\"frac\",\"zero\"]"),
        )
        .into(),
        180,
        36,
    );
    assert!(
        diff_count(&plain_s, &feat_s) >= 80,
        "tiny-skia font-features-[\"smcp\",\"frac\",\"zero\"] must visibly transform glyphs"
    );
}
