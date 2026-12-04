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
