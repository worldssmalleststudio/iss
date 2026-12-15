//! Dual-backend (`wgpu` + `tiny-skia`) integration tests for all 6 ISS v0.3 seams.
//!
//! Compiles and passes under BOTH `--no-default-features --features wgpu` and
//! `--no-default-features --features tiny-skia`.

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
use iced::advanced::layout::Limits;
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
use iced::advanced::widget::tree::Tree;
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
use iced::advanced::{Clipboard, Shell};
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
use iced::widget::{button, Space};
use iced::widget::{
    combo_box, mouse_area, pick_list, rule, scrollable, text, text_editor, tooltip,
    vertical_slider,
};
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
use iced::{mouse, Event, Font, Length, Pixels, Point, Rectangle, Size};
use iced::{Element, Theme};

use iss::*;

define_theme_tw!(
    glass_tw,
    r#"
    @theme {
        --color-frost-shell: #f8f8f69e;
        --color-smoke-shell: #1011158f;
        --color-ink: #141416;
        --color-snow: #f8f8fa;
        --color-hair: #14141a14;
        --color-hair-d: #ffffff12;
        --radius-window: 22px;
        --blur-frost: 26px;
        --shadow-window-frost: 0 28px 70px -28px #1c1c2259;
        --inset-shadow-edge-frost: inset 0 1px 0 #ffffffd9;
        --ease-out-quint: cubic-bezier(0.23, 1, 0.32, 1);
        --animate-fade-up: fade-up 0.22s var(--ease-out-quint);
        --text-meta: 0.8125rem;
        --text-meta--line-height: 1.1875rem;
        --tracking-ui: -0.006em;
    }
    "#
);

#[derive(Debug, Clone)]
enum Msg {
    Picked(String),
    Editor(text_editor::Action),
    Slider(f32),
    Clicked,
}

impl Msg {
    fn touch(&self) -> usize {
        match self {
            Self::Picked(s) => s.len(),
            Self::Editor(a) => usize::from(matches!(a, text_editor::Action::Edit(_))),
            Self::Slider(v) => v.to_bits() as usize,
            Self::Clicked => 1,
        }
    }
}

#[test]
fn seam2_compile_time_theme_macros_resolve_named_tokens() {
    let themed = tw!(
        theme = "@theme { --color-frost-shell: #f8f8f69e; --color-ink: #141416; --radius-window: 22px; --blur-frost: 26px; --inset-shadow-edge-frost: inset 0 1px 0 #ffffffd9; }",
        "bg-frost-shell text-ink rounded-window backdrop-blur-frost inset-shadow-edge-frost"
    );
    assert!(themed.has_theme_tokens());
    // Resolves cleanly against default light theme via compiled @theme fallbacks:
    let resolved = themed.resolve_theme(&IssTheme::light());
    let sr = resolved.as_style_ref();
    assert_eq!(sr.bg(), Some(iss_core::IssColor::rgba(0xf8, 0xf8, 0xf6, 0x9e)));
    assert_eq!(sr.text_color(), Some(iss_core::IssColor::rgba(0x14, 0x14, 0x16, 0xff)));
    let sc = resolved.compute_default();
    assert!(sc
        .effects
        .as_ref()
        .is_some_and(|e| e.backdrop_filters.iter().any(|op| matches!(op, iss_core::values::FilterOp::Blur(v) if (*v - 26.0).abs() < 1e-3))));
    assert!(sc.surface.box_shadows.iter().any(|sh| sh.inset));

    // And runtime theme_provider can STILL override any @theme token dynamically!
    let custom_override =
        IssTheme::light().color("frost-shell", iss_core::IssColor::rgba(10, 20, 30, 255));
    let overridden = themed.resolve_theme(&custom_override);
    assert_eq!(
        overridden.as_style_ref().bg(),
        Some(iss_core::IssColor::rgba(10, 20, 30, 255))
    );

    let from_def = glass_tw!(
        "bg-frost-shell dark:bg-smoke-shell text-ink dark:text-snow border border-hair dark:border-hair-d rounded-window shadow-window-frost inset-shadow-edge-frost backdrop-blur-frost ease-out-quint animate-fade-up text-meta tracking-ui"
    );
    let fr_owned = from_def.resolve_theme(&IssTheme::light());
    let fr = fr_owned.as_style_ref();
    assert!(fr.bg().is_some());
    assert!(fr.font_size().is_some_and(|px| (px - 13.0).abs() < 0.01));
    assert!(fr.letter_spacing().is_some());
    assert!(matches!(
        fr.get_animation(),
        Some(iss_core::AnimationPreset::Custom)
    ));
}

#[test]
fn seam4_all_new_iced_014_tw_ext_adapters_compile_with_zero_raw_styles() {
    let options = vec!["Frost".to_owned(), "Smoke".to_owned()];
    let combo_state = combo_box::State::new(options.clone());
    let editor_content = text_editor::Content::new();

    // Every widget authored 100% via `.tw(...)` with zero raw Iced `.style(...)` closures.
    let _p: Element<'_, Msg, Theme, iced::Renderer> =
        pick_list(options, Some("Frost".to_owned()), Msg::Picked)
            .tw(tw!("px-3 py-1.5 rounded-lg bg-white/80 dark:bg-neutral-900/80 border border-neutral-200 dark:border-neutral-700 text-sm text-neutral-900 dark:text-neutral-100 hover:bg-white"));

    let _rh: Element<'_, Msg, Theme, iced::Renderer> =
        rule::horizontal(1).tw(tw!("border-neutral-200 dark:border-neutral-800"));

    let _rv: Element<'_, Msg, Theme, iced::Renderer> =
        rule::vertical(1).tw(tw!("border-neutral-200 dark:border-neutral-800"));

    let _cb: Element<'_, Msg, Theme, iced::Renderer> =
        combo_box(&combo_state, "Search...", None, Msg::Picked)
            .tw(tw!("w-60 px-2.5 py-1.5 rounded-md bg-white/75 dark:bg-neutral-900/75 text-sm border border-neutral-200 caret-blue-500"));

    let _ed: Element<'_, Msg, Theme, iced::Renderer> =
        text_editor(&editor_content)
            .on_action(Msg::Editor)
            .tw(tw!("w-full h-32 p-3 rounded-xl bg-white/85 dark:bg-neutral-900/85 border border-neutral-200 text-sm caret-blue-500"));

    let _ma: Element<'_, Msg, Theme, iced::Renderer> =
        mouse_area(text("Hover me"))
            .on_press(Msg::Clicked)
            .tw(tw!("cursor-pointer px-2 py-1 rounded-md hover:bg-neutral-100"));
    assert_eq!(Msg::Clicked.touch(), 1);

    let _tt: Element<'_, Msg, Theme, iced::Renderer> =
        tooltip(
            text("Target"),
            text("Shortcut ⌘K"),
            tooltip::Position::Bottom,
        )
        .tw(tw!("px-2 py-1 rounded-md bg-neutral-900 text-white text-xs shadow-md"));

    let _vs: Element<'_, Msg, Theme, iced::Renderer> =
        vertical_slider(0.0..=100.0, 50.0, Msg::Slider)
            .tw(tw!("h-32 accent-blue-500 rounded-full"));

    let _sb: Element<'_, Msg, Theme, iced::Renderer> =
        scrollable(text("Scrollable content"))
            .tw(tw!("h-40 [scrollbar-width:thin] [scrollbar-color:var(--color-hair)_transparent] dark:[scrollbar-color:var(--color-hair-d)_transparent]"));
}

#[cfg(feature = "tiny-skia")]
#[test]
fn dual_backend_tiny_skia_scoped_custom_vars_and_pseudo_hit_bridge() {
    let renderer = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
    run_scoped_vars_and_hit_bridge_check(&renderer);
}

#[cfg(feature = "wgpu")]
fn new_headless_wgpu_renderer() -> Option<iced_wgpu::Renderer> {
    let renderer = iced::futures::executor::block_on(
        <iced_wgpu::Renderer as iced::advanced::renderer::Headless>::new(
            Font::DEFAULT,
            Pixels(16.0),
            Some("wgpu"),
        ),
    );
    if renderer.is_none() && std::env::var_os("ISS_REQUIRE_GPU").is_some() {
        panic!(
            "ISS_REQUIRE_GPU is set, but headless iced_wgpu::Renderer::new returned None \
             in six_seams_dual_backend"
        );
    }
    renderer
}

#[cfg(feature = "wgpu")]
#[test]
fn dual_backend_wgpu_scoped_custom_vars_and_pseudo_hit_bridge() {
    let Some(renderer) = new_headless_wgpu_renderer() else {
        return;
    };
    run_scoped_vars_and_hit_bridge_check(&renderer);
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
fn run_scoped_vars_and_hit_bridge_check<R>(renderer: &R)
where
    R: iced::advanced::Renderer
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    let viewport = Rectangle::new(Point::ORIGIN, Size::new(500.0, 300.0));
    let limits = Limits::new(Size::ZERO, Size::new(500.0, 300.0));

    // Parent declares scoped CSS variable `[--side-w:216px]`, child consumes `w-(--side-w)`.
    let child: Element<'_, (), Theme, R> = box_tw(Space::new(), tw!("w-(--side-w) h-10 bg-blue-500"));
    let mut parent: Element<'_, (), Theme, R> =
        box_tw(child, tw!("[--side-w:216px] w-[400px] h-[100px]"));
    let mut tree = Tree::new(parent.as_widget());
    let node = parent.as_widget_mut().layout(&mut tree, renderer, &limits);
    // IssBox::layout wraps its surface box as `node.children()[0]`, which contains `child` at `[0]`.
    let surface_node = &node.children()[0];
    let child_bounds = surface_node.children()[0].bounds();
    assert!(
        (child_bounds.width - 216.0).abs() < 1.0,
        "child must inherit parent scoped [--side-w:216px], got width={}",
        child_bounds.width
    );

    // Ariakit before: hit bridge on this backend wrapping a real interactive Button.
    struct NoopClipboard;
    impl Clipboard for NoopClipboard {
        fn read(&self, _kind: iced::advanced::clipboard::Kind) -> Option<String> {
            None
        }
        fn write(&mut self, _kind: iced::advanced::clipboard::Kind, _contents: String) {}
    }

    let mut bridge: Element<'_, Msg, Theme, R> = box_tw(
        button(text("Bridge"))
            .width(Length::Fill)
            .height(Length::Fill)
            .on_press(Msg::Clicked),
        tw!("relative mt-[50px] ms-[20px] w-32 h-8 before:content-[''] before:absolute before:inset-x-0 before:bottom-full before:h-3"),
    );
    let mut btree = Tree::new(bridge.as_widget());
    let bnode = bridge.as_widget_mut().layout(&mut btree, renderer, &limits);
    let blayout = iced::advanced::Layout::new(&bnode);
    let on_bridge_pt = Point::new(60.0, 44.0);
    let on_bridge = mouse::Cursor::Available(on_bridge_pt);
    assert_eq!(
        bridge
            .as_widget()
            .mouse_interaction(&btree, blayout, on_bridge, &viewport, renderer),
        mouse::Interaction::Pointer
    );

    let mut msgs = Vec::new();
    let mut clip = NoopClipboard;
    for ev in [
        Event::Mouse(mouse::Event::CursorMoved {
            position: on_bridge_pt,
        }),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
    ] {
        let mut shell = Shell::new(&mut msgs);
        bridge.as_widget_mut().update(
            &mut btree,
            &ev,
            blayout,
            on_bridge,
            renderer,
            &mut clip,
            &mut shell,
            &viewport,
        );
    }
    assert!(
        matches!(msgs.as_slice(), [Msg::Clicked]),
        "clicking strictly inside the before: bridge rect must fire Button::on_press on this backend, got {msgs:?}"
    );
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
fn render_element_rgba_for_backend<R>(
    renderer: &mut R,
    mut elem: Element<'_, (), Theme, R>,
    w: u32,
    h: u32,
    bg: iced::Color,
) -> Vec<u8>
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    let size = Size::new(w as f32, h as f32);
    let vp_rect = Rectangle::new(Point::ORIGIN, size);
    let limits = Limits::new(Size::ZERO, size);
    let mut tree = Tree::new(elem.as_widget());
    let node = elem.as_widget_mut().layout(&mut tree, renderer, &limits);
    let layout = iced::advanced::Layout::new(&node);
    elem.as_widget().draw(
        &tree,
        renderer,
        &Theme::Light,
        &iced::advanced::renderer::Style::default(),
        layout,
        mouse::Cursor::Unavailable,
        &vp_rect,
    );
    renderer.screenshot(Size::new(w, h), 1.0, bg)
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
fn assert_white_canvas_rounded_backdrop_no_dark_halo<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    let w = 160u32;
    let h = 160u32;
    // White canvas (#FFFFFF) -> rounded-3xl overflow-hidden bg-white parent -> backdrop-blur-md
    // child. Before the pre-blur alpha fix, clipped-out corner pixels turned opaque black [0,0,0,1]
    // and bled a dark fringe into the rounded corners of the white card.
    let child: Element<'_, (), Theme, R> =
        box_tw(Space::new(), tw!("w-full h-full backdrop-blur-md bg-white/40"));
    let card: Element<'_, (), Theme, R> = box_tw(
        child,
        tw!("w-[120px] h-[120px] rounded-3xl overflow-hidden bg-white"),
    );
    let root: Element<'_, (), Theme, R> = backdrop_host(box_tw(
        card,
        tw!("w-[160px] h-[160px] bg-white flex items-center justify-center"),
    ));
    let rgba = render_element_rgba_for_backend(renderer, root, w, h, iced::Color::WHITE);
    assert_eq!(rgba.len(), (w * h * 4) as usize);
    let mut min_rgb = 255u8;
    let mut min_alpha = 255u8;
    let mut worst = (0u32, 0u32, [255u8; 4]);
    let mut worst_alpha = (0u32, 0u32, [255u8; 4]);
    for y in 0..h {
        for x in 0..w {
            let idx = ((y * w + x) * 4) as usize;
            let px = [rgba[idx], rgba[idx + 1], rgba[idx + 2], rgba[idx + 3]];
            let m = px[0].min(px[1]).min(px[2]);
            if m < min_rgb {
                min_rgb = m;
                worst = (x, y, px);
            }
            if px[3] < min_alpha {
                min_alpha = px[3];
                worst_alpha = (x, y, px);
            }
        }
    }
    assert!(
        min_alpha >= 254,
        "{label}: rounded overflow-hidden backdrop-blur on #FFFFFF canvas leaked non-opaque alpha={min_alpha} at ({},{}) rgba={:?}",
        worst_alpha.0,
        worst_alpha.1,
        worst_alpha.2
    );
    assert!(
        min_rgb >= 245,
        "{label}: rounded overflow-hidden backdrop-blur on #FFFFFF canvas bled dark corner halo: min_rgb={min_rgb} at ({},{}) rgba={:?}",
        worst.0,
        worst.1,
        worst.2
    );
}

/// Verifies automatic `@2x` HiDPI scale propagation WITHOUT calling `iss::with_render_scale`
/// or `scale_scope` (driven solely by `window::Event::Rescaled(2.0)` + `2.0x` physical renderer
/// output), producing crisp `@2x` physical geometry and `current_render_scale() == 2.0`.
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
fn assert_auto_hidpi_2x_without_scale_scope<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    struct NoopClip;
    impl Clipboard for NoopClip {
        fn read(&self, _kind: iced::advanced::clipboard::Kind) -> Option<String> {
            None
        }
        fn write(&mut self, _kind: iced::advanced::clipboard::Kind, _contents: String) {}
    }

    let w = 120u32;
    let h = 120u32;
    let scale = 2.0f32;
    let phys_w = (w as f32 * scale) as u32;
    let phys_h = (h as f32 * scale) as u32;
    let size = Size::new(w as f32, h as f32);
    let vp_rect = Rectangle::new(Point::ORIGIN, size);
    let limits = Limits::new(Size::ZERO, size);

    // Build a backdrop-blur + crisp border card inside a rounded overflow-hidden light container
    // so both offscreen raster capture scale (`current_render_scale()`) and vector geometry scale
    // are exercised simultaneously WITHOUT `iss::with_render_scale` or `scale_scope`.
    let inner: Element<'_, (), Theme, R> = box_tw(
        Space::new(),
        tw!("w-[40px] h-[40px] rounded-xl bg-amber-500 border-2 border-stone-900 shadow-sm"),
    );
    let frosted: Element<'_, (), Theme, R> = box_tw(
        inner,
        tw!("w-[80px] h-[80px] rounded-2xl overflow-hidden backdrop-blur-sm bg-white/50 flex items-center justify-center"),
    );
    let mut root: Element<'_, (), Theme, R> = backdrop_host(box_tw(
        frosted,
        tw!("w-[120px] h-[120px] bg-white flex items-center justify-center"),
    ));

    let mut tree = Tree::new(root.as_widget());
    let node = root.as_widget_mut().layout(&mut tree, renderer, &limits);
    let layout = iced::advanced::Layout::new(&node);
    let mut clip = NoopClip;
    let mut msgs = Vec::new();
    let mut shell = Shell::new(&mut msgs);

    // Deliver native Iced window HiDPI rescale event (no manual `with_render_scale`!).
    root.as_widget_mut().update(
        &mut tree,
        &Event::Window(iced::window::Event::Rescaled(scale)),
        layout,
        mouse::Cursor::Unavailable,
        renderer,
        &mut clip,
        &mut shell,
        &vp_rect,
    );
    assert!(
        (current_render_scale() - 2.0).abs() < 1e-4,
        "{label}: Rescaled(2.0) must automatically propagate current_render_scale() == 2.0 without scale_scope, got {}",
        current_render_scale()
    );

    root.as_widget().draw(
        &tree,
        renderer,
        &Theme::Light,
        &iced::advanced::renderer::Style::default(),
        layout,
        mouse::Cursor::Unavailable,
        &vp_rect,
    );
    let rgba = renderer.screenshot(Size::new(phys_w, phys_h), scale, iced::Color::WHITE);

    // Restore thread-local observed scale to 1.0 so later 1x tests stay completely isolated.
    let mut reset_shell = Shell::new(&mut msgs);
    root.as_widget_mut().update(
        &mut tree,
        &Event::Window(iced::window::Event::Rescaled(1.0)),
        layout,
        mouse::Cursor::Unavailable,
        renderer,
        &mut clip,
        &mut reset_shell,
        &vp_rect,
    );

    assert_eq!(rgba.len(), (phys_w * phys_h * 4) as usize);
    let px = |x: u32, y: u32| -> [u8; 4] {
        let i = ((y * phys_w + x) * 4) as usize;
        [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
    };

    // Logical center (60, 60) -> physical (120, 120) must be crisp amber (#f59e0b) at @2x.
    let center = px(120, 120);
    assert!(
        center[3] >= 254 && center[0] > 210 && center[1] > 120 && center[2] < 45,
        "{label}: @2x physical center (120,120) must be crisp amber, got {center:?}"
    );
    // Logical border edge of the 40x40 box (logical x=40..80 -> physical x=80..160) has a 2px logical
    // (4px physical) dark stone-900 border at physical x=81, y=120.
    let border_px = px(81, 120);
    assert!(
        border_px[3] >= 254 && border_px[0] < 65 && border_px[1] < 65 && border_px[2] < 65,
        "{label}: @2x physical 4px border at (81,120) must be crisp dark stone-900, got {border_px:?}"
    );
    // Outer white canvas corner at physical (4, 4) must remain pure opaque white (no dark corner bleed).
    let outer = px(4, 4);
    assert!(
        outer[3] >= 254 && outer[0] >= 248 && outer[1] >= 248 && outer[2] >= 248,
        "{label}: @2x outer canvas (4,4) must stay pure white, got {outer:?}"
    );
}

/// Regression test for the P0 `layer::Stack` transformation-stack underflow: a pure translation
/// (`translate-x-2` / near-identity transition) wrapping a filtered / backdrop-blurred child inside
/// an active backdrop-capturing `stack_tw` must keep `layer::Stack` clip & transform depth strictly
/// balanced across repeated frames on BOTH `tiny-skia` and `wgpu`.
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
fn assert_translated_filter_inside_backdrop_stack_balanced<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    for frame in 0..3 {
        let filtered_btn: Element<'_, (), Theme, R> = box_tw(
            Space::new(),
            tw!("w-[48px] h-[28px] rounded-xl bg-amber-500 translate-x-2 brightness-110"),
        );
        let glass_card: Element<'_, (), Theme, R> = box_tw(
            filtered_btn,
            tw!("w-[120px] h-[80px] rounded-2xl backdrop-blur-md bg-white/60 flex items-center justify-center"),
        );
        let root: Element<'_, (), Theme, R> = stack_tw(
            vec![
                box_tw(Space::new(), tw!("absolute inset-0 bg-sky-500")),
                box_tw(
                    glass_card,
                    tw!("absolute inset-0 flex items-center justify-center"),
                ),
            ],
            tw!("w-[160px] h-[120px] overflow-hidden"),
        );
        let rgba = render_element_rgba_for_backend(renderer, root, 160, 120, iced::Color::WHITE);
        assert_eq!(
            rgba.len(),
            160 * 120 * 4,
            "{label}: frame {frame} translated+filtered backdrop render must complete cleanly"
        );
    }
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
fn assert_ten_op_color_filter_chain<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    let w = 80u32;
    let h = 80u32;
    // 10-op ColorSequence: 9 identity brightness(1) ops followed by 10th op invert(100%).
    // If the GPU backend silently truncates at 8 ops, op #10 (invert) is dropped and the
    // box stays red instead of inverting to cyan.
    let root: Element<'_, (), Theme, R> = box_tw(
        Space::new(),
        tw!(
            "w-[80px] h-[80px] bg-[#dc2828] [filter:brightness(1)_brightness(1)_brightness(1)_brightness(1)_brightness(1)_brightness(1)_brightness(1)_brightness(1)_brightness(1)_invert(100%)]"
        ),
    );
    let rgba = render_element_rgba_for_backend(renderer, root, w, h, iced::Color::BLACK);
    let cx = (w / 2) as usize;
    let cy = (h / 2) as usize;
    let idx = (cy * (w as usize) + cx) * 4;
    let [r, g, b, a] = [rgba[idx], rgba[idx + 1], rgba[idx + 2], rgba[idx + 3]];
    assert!(
        a >= 250 && r < 60 && g > 190 && b > 190,
        "{label}: 10th color filter op invert(100%) on #dc2828 must produce cyan (~[35,215,215]), got [{r},{g},{b},{a}]"
    );
}

#[cfg(feature = "tiny-skia")]
#[test]
fn dual_backend_tiny_skia_white_canvas_backdrop_and_ten_op_color_filter() {
    let mut renderer = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
    assert_white_canvas_rounded_backdrop_no_dark_halo(&mut renderer, "tiny-skia");
    let mut renderer2 = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
    assert_ten_op_color_filter_chain(&mut renderer2, "tiny-skia");
    let mut renderer3 = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
    assert_auto_hidpi_2x_without_scale_scope(&mut renderer3, "tiny-skia");
    let mut renderer4 = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
    assert_translated_filter_inside_backdrop_stack_balanced(&mut renderer4, "tiny-skia");
}

#[cfg(feature = "wgpu")]
#[test]
fn dual_backend_wgpu_white_canvas_backdrop_and_ten_op_color_filter() {
    let Some(mut renderer) = new_headless_wgpu_renderer() else {
        return;
    };
    assert_white_canvas_rounded_backdrop_no_dark_halo(&mut renderer, "wgpu");
    let Some(mut renderer2) = new_headless_wgpu_renderer() else {
        return;
    };
    assert_ten_op_color_filter_chain(&mut renderer2, "wgpu");
    let Some(mut renderer3) = new_headless_wgpu_renderer() else {
        return;
    };
    assert_auto_hidpi_2x_without_scale_scope(&mut renderer3, "wgpu");
    let Some(mut renderer5) = new_headless_wgpu_renderer() else {
        return;
    };
    assert_translated_filter_inside_backdrop_stack_balanced(&mut renderer5, "wgpu");

    // Also verify pure renderer viewport.scale_factor() = 2.0 propagation on wgpu even without
    // delivering `window::Event::Rescaled`: frame 1 `prepare()` observes `viewport.scale_factor()`.
    let Some(mut renderer4) = new_headless_wgpu_renderer() else {
        return;
    };
    let mut probe: Element<'_, (), Theme, iced_wgpu::Renderer> = backdrop_host(box_tw(
        box_tw(Space::new(), tw!("w-[40px] h-[40px] rounded-lg backdrop-blur-sm bg-white/40")),
        tw!("w-[80px] h-[80px] bg-white flex items-center justify-center"),
    ));
    let sz = Size::new(80.0, 80.0);
    let vp_rect = Rectangle::new(Point::ORIGIN, sz);
    let mut tree = Tree::new(probe.as_widget());
    let node = probe
        .as_widget_mut()
        .layout(&mut tree, &renderer4, &Limits::new(Size::ZERO, sz));
    probe.as_widget().draw(
        &tree,
        &mut renderer4,
        &Theme::Light,
        &iced::advanced::renderer::Style::default(),
        iced::advanced::Layout::new(&node),
        mouse::Cursor::Unavailable,
        &vp_rect,
    );
    // Clear any prior window scale via drop/reset semantics by rendering directly at 2.0x physical viewport.
    let shot2x = iced::advanced::renderer::Headless::screenshot(
        &mut renderer4,
        Size::new(160, 160),
        2.0,
        iced::Color::WHITE,
    );
    assert_eq!(shot2x.len(), 160 * 160 * 4);
    // Drop renderer4 so its `IssGpuPipeline::drop()` cleanly clears `observed_viewport_scale`.
    drop(renderer4);
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
fn render_blur_drop_shadow_chain<R>(renderer: &mut R) -> Vec<u8>
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    let root: Element<'_, (), Theme, R> = box_tw(
        box_tw(
            Space::new(),
            tw!("w-[48px] h-[48px] bg-red-500 blur-md drop-shadow-[8px_8px_4px_rgba(0,0,0,0.8)]"),
        ),
        tw!("w-[180px] h-[180px] bg-white flex items-center justify-center"),
    );
    render_element_rgba_for_backend(renderer, root, 180, 180, iced::Color::WHITE)
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
fn render_double_blur_chain<R>(renderer: &mut R) -> Vec<u8>
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    let root: Element<'_, (), Theme, R> = box_tw(
        box_tw(
            Space::new(),
            tw!("w-[48px] h-[48px] bg-blue-600 [filter:blur(8px)_blur(8px)]"),
        ),
        tw!("w-[180px] h-[180px] bg-white flex items-center justify-center"),
    );
    render_element_rgba_for_backend(renderer, root, 180, 180, iced::Color::WHITE)
}

#[cfg(all(feature = "wgpu", feature = "tiny-skia"))]
#[test]
fn stage_h5_p0_3_blur_md_drop_shadow_and_chained_blur_dual_backend_parity() {
    let Some(mut wgpu_r) = new_headless_wgpu_renderer() else {
        return;
    };
    let mut skia_r = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));

    // 1. `blur-md drop-shadow-[8px_8px_4px_rgba(0,0,0,0.8)]`
    let wgpu_rgba = render_blur_drop_shadow_chain(&mut wgpu_r);
    let skia_rgba = render_blur_drop_shadow_chain(&mut skia_r);
    assert_eq!(wgpu_rgba.len(), skia_rgba.len());

    let mut total_abs_diff = 0u64;
    let mut max_diff = 0u8;
    for (a, b) in wgpu_rgba.iter().zip(skia_rgba.iter()) {
        let d = a.abs_diff(*b);
        total_abs_diff += u64::from(d);
        if d > max_diff {
            max_diff = d;
        }
    }
    let mae = (total_abs_diff as f64) / (wgpu_rgba.len() as f64);
    // Note: `wgpu` blends semi-transparent black `rgba(0,0,0,0.8)` over `bg-white` in linear
    // swapchain space (`0.5^(1/2.2)*255 = 187`) while `tiny-skia` blends in sRGB (`0.5*255 = 128`,
    // theoretical max delta = 59), so we check tight MAE (< 5.0), bounded max_diff (<= 64), AND
    // exact spatial centroid alignment of both the blurred red core and the +8px drop-shadow.
    assert!(
        mae < 5.0 && max_diff <= 64,
        "blur-md + drop-shadow wgpu vs tiny-skia diverged: MAE={mae:.3}, max_diff={max_diff}"
    );

    let shadow_centroid = |buf: &[u8]| -> (f64, f64) {
        let mut wx = 0.0f64;
        let mut wy = 0.0f64;
        let mut wsum = 0.0f64;
        for y in 0..180usize {
            for x in 0..180usize {
                let i = (y * 180 + x) * 4;
                let darkness = f64::from(255u8.saturating_sub(buf[i]));
                if darkness > 8.0 {
                    wx += (x as f64) * darkness;
                    wy += (y as f64) * darkness;
                    wsum += darkness;
                }
            }
        }
        (wx / wsum.max(1.0), wy / wsum.max(1.0))
    };
    let (wcx, wcy) = shadow_centroid(&wgpu_rgba);
    let (scx, scy) = shadow_centroid(&skia_rgba);
    assert!(
        (wcx - 90.0) > 6.0
            && (wcx - 90.0) < 13.0
            && (wcy - 90.0) > 6.0
            && (wcy - 90.0) < 13.0
            && (wcx - scx).abs() < 2.5
            && (wcy - scy).abs() < 2.5,
        "blur-md + drop-shadow centroid diverged (broken 2x-8x downscale shift): wgpu=({wcx:.2},{wcy:.2}) vs skia=({scx:.2},{scy:.2})"
    );

    // Verify shadow lands near +8px offset (not 4x = +32px away).
    let px_at = |buf: &[u8], x: usize, y: usize| -> [u8; 4] {
        let i = (y * 180 + x) * 4;
        [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
    };
    let far_wgpu = px_at(&wgpu_rgba, 152, 152);
    let far_skia = px_at(&skia_rgba, 152, 152);
    assert!(
        far_wgpu[0] > 235 && far_wgpu[1] > 235 && far_wgpu[2] > 235,
        "wgpu must not shift drop-shadow 4x out to (152,152): got {far_wgpu:?} (skia={far_skia:?})"
    );
    let near_shadow_wgpu = px_at(&wgpu_rgba, 118, 118);
    let near_shadow_skia = px_at(&skia_rgba, 118, 118);
    assert!(
        near_shadow_wgpu[0] < 220 && near_shadow_skia[0] < 220,
        "drop-shadow must darken near +8px offset (118,118): wgpu={near_shadow_wgpu:?}, skia={near_shadow_skia:?}"
    );

    // 2. Chained `[filter:blur(8px)_blur(8px)]`
    let Some(mut wgpu_r2) = new_headless_wgpu_renderer() else {
        return;
    };
    let mut skia_r2 = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
    let wgpu_b2 = render_double_blur_chain(&mut wgpu_r2);
    let skia_b2 = render_double_blur_chain(&mut skia_r2);
    let b2_diff: u64 = wgpu_b2
        .iter()
        .zip(skia_b2.iter())
        .map(|(a, b)| u64::from(a.abs_diff(*b)))
        .sum();
    let b2_mae = (b2_diff as f64) / (wgpu_b2.len() as f64);
    assert!(
        b2_mae < 4.0,
        "[filter:blur(8px)_blur(8px)] wgpu vs tiny-skia diverged: MAE={b2_mae:.3}"
    );
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
fn assert_blurred_text_shadow_clipped_by_overflow_hidden<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    let w = 200usize;
    let h = 120usize;
    // Centered 80x36 `overflow-hidden` box at (60..140, 42..78) with a wide blurred red text-shadow-lg.
    let inner: Element<'_, (), Theme, R> = box_tw(
        text_tw(
            "CLIPME",
            tw!("text-2xl font-bold text-black tracking-wide text-shadow-lg text-shadow-red-600"),
        ),
        tw!("w-[80px] h-[36px] overflow-hidden bg-white flex items-center justify-center"),
    );
    let root: Element<'_, (), Theme, R> = box_tw(
        inner,
        tw!("w-[200px] h-[120px] bg-white flex items-center justify-center"),
    );
    let rgba = render_element_rgba_for_backend(renderer, root, w as u32, h as u32, iced::Color::WHITE);

    // Every pixel strictly outside [60..140, 42..78] (1px AA margin) must remain pure white.
    for y in 0..h {
        for x in 0..w {
            if (59..=140).contains(&x) && (41..=78).contains(&y) {
                continue;
            }
            let i = (y * w + x) * 4;
            let [r, g, b, a] = [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]];
            assert!(
                a >= 254 && r >= 252 && g >= 252 && b >= 252,
                "{label}: blurred text-shadow-lg bled outside overflow-hidden at ({x},{y}): [{r},{g},{b},{a}]"
            );
        }
    }
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
fn assert_parent_rounded_clip_straight_edge_no_dark_bleed<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    let w = 200usize;
    let h = 200usize;
    // 1. Chroma-bleed oracle: bright `bg-red-600` outer backdrop + 120x120 `rounded-3xl
    //    overflow-hidden bg-white` card (40..160, 40..160) + `w-full h-full backdrop-blur-md
    //    bg-white/40`. If pre-blur `parent_rounded_clip` skips straight-edge exterior pixels,
    //    red bleeds into the mid-edge interior (`r - g > 30`). Properly zeroed exterior pixels
    //    keep all 4 mid-edges strictly neutral (zero red chroma bleed).
    let card_red: Element<'_, (), Theme, R> = box_tw(
        box_tw(Space::new(), tw!("w-full h-full backdrop-blur-md bg-white/40")),
        tw!("w-[120px] h-[120px] rounded-3xl overflow-hidden bg-white"),
    );
    let root_red: Element<'_, (), Theme, R> = backdrop_host(box_tw(
        card_red,
        tw!("w-[200px] h-[200px] bg-red-600 flex items-center justify-center"),
    ));
    let rgba_red =
        render_element_rgba_for_backend(renderer, root_red, w as u32, h as u32, iced::Color::BLACK);

    let px_of = |buf: &[u8], x: usize, y: usize| -> [u8; 4] {
        let i = (y * w + x) * 4;
        [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
    };
    for (name, x, y) in [
        ("left-mid", 44, 100),
        ("right-mid", 155, 100),
        ("top-mid", 100, 44),
        ("bottom-mid", 100, 155),
        ("center", 100, 100),
    ] {
        let p = px_of(&rgba_red, x, y);
        assert!(
            p[3] >= 254 && p[0].abs_diff(p[1]) <= 3 && p[0].abs_diff(p[2]) <= 3,
            "{label}: straight-edge {name} ({x},{y}) leaked exterior bg-red-600 chroma into backdrop-blur-md: {p:?}"
        );
    }

    // 2. Exact Wave 3 P1-3 `bg-zinc-950` backdrop scenario: card center stays pure white
    //    and straight mid-edges stay clean neutral (~200-215) matching both backends.
    let card_zinc: Element<'_, (), Theme, R> = box_tw(
        box_tw(Space::new(), tw!("w-full h-full backdrop-blur-md bg-white/40")),
        tw!("w-[120px] h-[120px] rounded-3xl overflow-hidden bg-white"),
    );
    let root_zinc: Element<'_, (), Theme, R> = backdrop_host(box_tw(
        card_zinc,
        tw!("w-[200px] h-[200px] bg-zinc-950 flex items-center justify-center"),
    ));
    let rgba_zinc =
        render_element_rgba_for_backend(renderer, root_zinc, w as u32, h as u32, iced::Color::BLACK);
    let center = px_of(&rgba_zinc, 100, 100);
    assert!(
        center[3] >= 254 && center[0] >= 250 && center[1] >= 250 && center[2] >= 250,
        "{label}: bg-zinc-950 card center must stay pure white: {center:?}"
    );
    for (name, x, y) in [
        ("left-mid", 44, 100),
        ("right-mid", 155, 100),
        ("top-mid", 100, 44),
        ("bottom-mid", 100, 155),
    ] {
        let p = px_of(&rgba_zinc, x, y);
        assert!(
            p[3] >= 254 && p[0] >= 190 && p[0].abs_diff(p[1]) <= 3 && p[0].abs_diff(p[2]) <= 3,
            "{label}: bg-zinc-950 straight-edge {name} ({x},{y}) corrupted: {p:?}"
        );
    }
}

#[cfg(feature = "tiny-skia")]
#[test]
fn stage_h5_tiny_skia_text_shadow_clip_parent_clip_and_origin_zero_backdrop_clear() {
    // 1. P1-1: blurred text-shadow-lg inside overflow-hidden does not bleed on tiny-skia.
    let mut r1 = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
    assert_blurred_text_shadow_clipped_by_overflow_hidden(&mut r1, "tiny-skia");

    // 2. P1-3: straight-edge exterior pixels in parent_rounded_clip do not bleed dark backdrop.
    let mut r2 = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
    assert_parent_rounded_clip_straight_edge_no_dark_bleed(&mut r2, "tiny-skia");

    // 3. P1-2: `(0, 0)` backdrop root clears unblurred pixels cleanly via `ensure_pixmap_mut()`,
    //    matching an identically structured backdrop root offset to `(8, 8)`.
    let make_scene = |offset: bool| -> Element<'static, (), Theme, iced_tiny_skia::Renderer> {
        let host: Element<'static, (), Theme, iced_tiny_skia::Renderer> = backdrop_host(stack_tw(
            vec![
                box_tw(Space::new(), tw!("absolute inset-0 bg-white")),
                box_tw(
                    Space::new(),
                    tw!("absolute top-[60px] left-0 w-[140px] h-[20px] bg-black"),
                ),
                box_tw(
                    box_tw(
                        Space::new(),
                        tw!("w-[84px] h-[84px] rounded-2xl backdrop-blur-md bg-white/10"),
                    ),
                    tw!("absolute inset-0 flex items-center justify-center"),
                ),
            ],
            tw!("w-[140px] h-[140px] overflow-hidden"),
        ));
        if offset {
            box_tw(host, tw!("w-[160px] h-[160px] pl-[8px] pt-[8px] bg-white"))
        } else {
            box_tw(host, tw!("w-[160px] h-[160px] bg-white"))
        }
    };

    let mut r_zero = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
    // Render twice so frame 2 hits the `(0, 0)` `cached_bgra` path where `top.pixmap == None`.
    let _ = render_element_rgba_for_backend(&mut r_zero, make_scene(false), 160, 160, iced::Color::WHITE);
    let zero_rgba =
        render_element_rgba_for_backend(&mut r_zero, make_scene(false), 160, 160, iced::Color::WHITE);

    let mut r_off = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
    let off_rgba =
        render_element_rgba_for_backend(&mut r_off, make_scene(true), 160, 160, iced::Color::WHITE);

    let mut max_diff = 0u8;
    for gy in 34usize..106 {
        for gx in 34usize..106 {
            let i0 = (gy * 160 + gx) * 4;
            let i1 = ((gy + 8) * 160 + (gx + 8)) * 4;
            for ch in 0..4 {
                let d = zero_rgba[i0 + ch].abs_diff(off_rgba[i1 + ch]);
                if d > max_diff {
                    max_diff = d;
                }
            }
        }
    }
    assert!(
        max_diff <= 2,
        "tiny-skia (0,0) backdrop root diverged from (8,8) backdrop root inside glass card (max_diff={max_diff})"
    );
}

#[cfg(feature = "wgpu")]
#[test]
fn stage_h5_wgpu_text_shadow_clip_and_parent_rounded_clip() {
    let Some(mut r1) = new_headless_wgpu_renderer() else {
        return;
    };
    assert_blurred_text_shadow_clipped_by_overflow_hidden(&mut r1, "wgpu");

    let Some(mut r2) = new_headless_wgpu_renderer() else {
        return;
    };
    assert_parent_rounded_clip_straight_edge_no_dark_bleed(&mut r2, "wgpu");
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
fn assert_fractional_125x_filtered_masked_49x49_no_stride_shear<R>(
    renderer: &mut R,
    label: &str,
    rescale_before_draw: bool,
) where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    struct NoopClipboard;
    impl Clipboard for NoopClipboard {
        fn read(&self, _kind: iced::advanced::clipboard::Kind) -> Option<String> {
            None
        }
        fn write(&mut self, _kind: iced::advanced::clipboard::Kind, _contents: String) {}
    }

    let log_w = 80.0f32;
    let log_h = 80.0f32;
    let scale = 1.25f32;
    let phys_w = 100u32;
    let phys_h = 100u32;

    // 49x49 at 1.25x -> 49 * 1.25 = 61.25: capture buffer stride is ceil(61.25) = 62,
    // whereas round(61.25) = 61. A sharp horizontal 50% mask over `brightness-110` detects
    // both diagonal stride shear (Frame 1+ when cap.phys_w=62 vs phys_w=61) and silent mask
    // drop (Frame 0 when cap.phys_w=49 < phys_w=61).
    let mut root: Element<'_, (), Theme, R> = box_tw(
        box_tw(
            Space::new(),
            tw!(
                "w-[49px] h-[49px] bg-red-600 brightness-110 [mask-image:linear-gradient(to_right,black_0%,black_50%,transparent_50%,transparent_100%)]"
            ),
        ),
        tw!("w-[80px] h-[80px] bg-white"),
    );

    let vp_rect = Rectangle::new(Point::ORIGIN, Size::new(log_w, log_h));
    let mut tree = Tree::new(root.as_widget());
    let node = root
        .as_widget_mut()
        .layout(&mut tree, renderer, &Limits::new(Size::ZERO, Size::new(log_w, log_h)));
    let layout = iced::advanced::Layout::new(&node);

    let mut msgs = Vec::new();
    let mut clip = NoopClipboard;
    let initial_scale = if rescale_before_draw { scale } else { 1.0 };
    {
        let mut shell = Shell::new(&mut msgs);
        root.as_widget_mut().update(
            &mut tree,
            &Event::Window(iced::window::Event::Rescaled(initial_scale)),
            layout,
            mouse::Cursor::Unavailable,
            renderer,
            &mut clip,
            &mut shell,
            &vp_rect,
        );
    }

    root.as_widget().draw(
        &tree,
        renderer,
        &Theme::Light,
        &iced::advanced::renderer::Style::default(),
        layout,
        mouse::Cursor::Unavailable,
        &vp_rect,
    );
    let rgba = renderer.screenshot(Size::new(phys_w, phys_h), scale, iced::Color::WHITE);

    // Always restore thread-local scale to 1.0 before asserting.
    {
        let mut reset_shell = Shell::new(&mut msgs);
        root.as_widget_mut().update(
            &mut tree,
            &Event::Window(iced::window::Event::Rescaled(1.0)),
            layout,
            mouse::Cursor::Unavailable,
            renderer,
            &mut clip,
            &mut reset_shell,
            &vp_rect,
        );
    }

    assert_eq!(rgba.len(), (phys_w * phys_h * 4) as usize);
    let px = |x: u32, y: u32| -> [u8; 4] {
        let i = ((y * phys_w + x) * 4) as usize;
        [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
    };

    // Left half of the 61px physical box (x=12) must remain bright red from top to bottom.
    // Right half (x=48) must remain masked out to pure white from top to bottom.
    for y in [6u32, 20, 35, 50] {
        let left = px(12, y);
        assert!(
            left[3] >= 254 && left[0] > 200 && left[1] < 90 && left[2] < 90,
            "{label} (rescale={rescale_before_draw}): left masked half at (12,{y}) must stay bright red, got {left:?}"
        );
        let right = px(48, y);
        assert!(
            right[3] >= 254 && right[0] >= 248 && right[1] >= 248 && right[2] >= 248,
            "{label} (rescale={rescale_before_draw}): right masked half at (48,{y}) must stay white (no shear/drop), got {right:?}"
        );
    }
}

#[cfg(feature = "tiny-skia")]
#[test]
fn stage_h6_p1_3_tiny_skia_fractional_125x_49x49_filtered_masked() {
    let mut r = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
    assert_fractional_125x_filtered_masked_49x49_no_stride_shear(&mut r, "tiny-skia", true);
}

#[cfg(feature = "wgpu")]
#[test]
fn stage_h6_p1_3_wgpu_fractional_125x_49x49_filtered_masked() {
    let Some(mut r1) = new_headless_wgpu_renderer() else {
        return;
    };
    assert_fractional_125x_filtered_masked_49x49_no_stride_shear(&mut r1, "wgpu", true);
    drop(r1);

    let Some(mut r0) = new_headless_wgpu_renderer() else {
        return;
    };
    assert_fractional_125x_filtered_masked_49x49_no_stride_shear(&mut r0, "wgpu", false);
}
