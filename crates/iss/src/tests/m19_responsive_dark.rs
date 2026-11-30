#[cfg(feature = "tiny-skia")]
use iced::advanced::layout::Limits;
#[cfg(feature = "tiny-skia")]
use iced::advanced::widget::Tree;
#[cfg(feature = "tiny-skia")]
use iced::widget::Space;
#[cfg(feature = "tiny-skia")]
use iced::{Element, Font, Pixels, Size};
use iced::Theme;

use crate::typed::*;
#[cfg(feature = "tiny-skia")]
use crate::{box_tw, box_tw_state, dark_scope, flex_tw, grid_tw, light_scope, theme_scope, IssNodeState};
use crate::{
    text_tw, tw, with_container_width, with_theme_scope, ContainerQueryStack, IssText,
    IssThemeMode, IssViewport,
};

#[cfg(feature = "tiny-skia")]
type TestElem = Element<'static, (), Theme, iced_tiny_skia::Renderer>;

#[cfg(feature = "tiny-skia")]
fn test_renderer() -> iced_tiny_skia::Renderer {
    iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0))
}

#[test]
fn tw_macro_equals_typed_builder_m19() {
    let macro_s = tw!(
        "@container/sidebar p-2 max-md:p-4 min-[320px]:gap-2 max-[600px]:rounded-lg \
         sm:max-lg:bg-amber-500 @3xs:p-3 @max-3xs:p-1 @sm/sidebar:flex-row \
         @min-[220px]:bg-sky-500 @max-[400px]/sidebar:text-xs dark:bg-zinc-900"
    );
    let typed_s = IssStyle::new()
        .container_named("sidebar")
        .p(2)
        .max_md(|s| s.p(4))
        .min_w_bp(320.0, |s| s.gap(2))
        .max_w_bp(600.0, |s| s.rounded_lg())
        .sm(|s| s.max_lg(|s| s.bg(palette::AMBER_500)))
        .cq_3xs(|s| s.p(3))
        .cq_max_3xs(|s| s.p(1))
        .cq_named(ContainerBreakpoint::Sm, "sidebar", |s| s.flex_row())
        .cq_min_px(220.0, |s| s.bg(palette::SKY_500))
        .cq_max_px_named(400.0, "sidebar", |s| s.text_xs())
        .dark(|s| s.bg(palette::ZINC_900));

    assert_eq!(macro_s, typed_s);
    assert_eq!(macro_s.features(), typed_s.hot.features);
}

#[test]
fn container_query_stack_nesting_unnamed_and_named() {
    assert!(ContainerQueryStack::current().is_empty());
    with_container_width(600.0, Some("outer"), || {
        assert_eq!(ContainerQueryStack::current().nearest_width(), Some(600.0));
        assert_eq!(ContainerQueryStack::current().width_for("outer"), Some(600.0));
        with_container_width(240.0, None, || {
            let stack = ContainerQueryStack::current();
            assert_eq!(stack.len(), 2);
            // Nearest unnamed container is the inner 240px one.
            assert_eq!(stack.nearest_width(), Some(240.0));
            // Named query still reaches outer "outer" (600px).
            assert_eq!(stack.width_for("outer"), Some(600.0));
            assert_eq!(stack.width_for("missing"), None);
        });
        assert_eq!(ContainerQueryStack::current().len(), 1);
    });
    assert!(ContainerQueryStack::current().is_empty());
}

#[cfg(feature = "tiny-skia")]
#[test]
fn iced_layout_container_queries_adapt_identical_component_and_hide_children() {
    fn adaptive_card() -> TestElem {
        flex_tw(
            [
                box_tw(Space::new(0, 0), tw!("w-10 h-10 bg-sky-500")),
                box_tw(Space::new(0, 0), tw!("w-10 h-10 bg-emerald-500")),
                box_tw(Space::new(0, 0), tw!("w-10 h-10 bg-rose-500 @max-[220px]:hidden")),
            ],
            tw!("flex flex-col @min-[220px]:flex-row gap-2"),
        )
    }

    let renderer = test_renderer();
    let limits = Limits::new(Size::ZERO, Size::new(500.0, 400.0));

    // Narrow container (180px): flex-col (width ~40px), 3rd item hidden -> 2 items stacked vertically (40+8+40 = 88px).
    let narrow_pane: TestElem = box_tw(adaptive_card(), tw!("@container w-[180px]"));
    let mut narrow_tree = Tree::new(&narrow_pane);
    let narrow_node = narrow_pane
        .as_widget()
        .layout(&mut narrow_tree, &renderer, &limits);
    assert!((narrow_node.size().width - 180.0).abs() < 1.0);
    assert!(
        (narrow_node.size().height - 88.0).abs() < 1.0,
        "expected 2 stacked 40px boxes + 8px gap = 88px, got {}",
        narrow_node.size().height
    );

    // Wide container (280px): @min-[220px]:flex-row -> 3 items side by side -> height = 40px!
    let wide_pane: TestElem = box_tw(adaptive_card(), tw!("@container w-[280px]"));
    let mut wide_tree = Tree::new(&wide_pane);
    let wide_node = wide_pane
        .as_widget()
        .layout(&mut wide_tree, &renderer, &limits);
    assert!((wide_node.size().width - 280.0).abs() < 1.0);
    assert!(
        (wide_node.size().height - 40.0).abs() < 1.0,
        "expected single-row 40px height at 280px container, got {}",
        wide_node.size().height
    );
}

#[cfg(feature = "tiny-skia")]
#[test]
fn iced_layout_named_container_query_grid_cols() {
    let renderer = test_renderer();
    let limits = Limits::new(Size::ZERO, Size::new(500.0, 400.0));

    let make_grid = || -> TestElem {
        grid_tw(
            [
                box_tw(Space::new(0, 0), tw!("h-10 bg-sky-500")),
                box_tw(Space::new(0, 0), tw!("h-10 bg-emerald-500")),
            ],
            tw!("grid grid-cols-1 @min-[200px]/sidebar:grid-cols-2 gap-2 w-full"),
        )
    };

    // Named sidebar container at 160px -> 1 column (height = 40 + 8 + 40 = 88px).
    let narrow: TestElem = box_tw(
        box_tw(make_grid(), tw!("@container w-full")),
        tw!("@container/sidebar w-[160px]"),
    );
    let mut nt = Tree::new(&narrow);
    let nn = narrow.as_widget().layout(&mut nt, &renderer, &limits);
    assert!((nn.size().height - 88.0).abs() < 1.0, "got {}", nn.size().height);

    // Named sidebar container at 240px (with an inner unnamed @container narrower than 200px) ->
    // named query `@min-[200px]/sidebar:` still matches the outer 240px sidebar -> 2 columns (height = 40px)!
    let wide: TestElem = box_tw(
        box_tw(make_grid(), tw!("@container w-[150px]")),
        tw!("@container/sidebar w-[240px]"),
    );
    let mut wt = Tree::new(&wide);
    let wn = wide.as_widget().layout(&mut wt, &renderer, &limits);
    assert!((wn.size().height - 40.0).abs() < 1.0, "got {}", wn.size().height);
}

#[test]
fn scoped_dark_mode_and_nested_light_island_and_fast_paths() {
    // 1. Viewport theme modes
    let s = tw!("bg-white dark:bg-zinc-900 max-md:p-2");
    let vp_sys = IssViewport::dark(500.0);
    let r_sys = vp_sys.resolve(s);
    assert_eq!(r_sys.bg(), Some(palette::ZINC_900));
    assert!(!r_sys.has_unresolved_dark());

    let vp_data = IssViewport::new(500.0).with_data_theme_dark_mode();
    let r_data = vp_data.resolve(s);
    assert_eq!(r_data.bg(), Some(palette::WHITE));
    assert_eq!(r_data.pad_top(), Some(8.0));
    assert!(r_data.has_unresolved_dark());

    let vp_cls = IssViewport::new(500.0).with_class_dark_mode();
    assert_eq!(vp_cls.theme_mode, IssThemeMode::Class);

    // 2. Scoped theme nesting via `with_theme_scope` and live Iced layout
    #[cfg(feature = "tiny-skia")]
    {
        let scoped = tw!("w-10 dark:w-20 h-10 bg-white dark:bg-zinc-900");
        let renderer = test_renderer();
        let limits = Limits::new(Size::ZERO, Size::new(400.0, 200.0));

        // Light root -> 40px wide
        let light_box: TestElem = box_tw(Space::new(0, 0), scoped);
        let mut lt = Tree::new(&light_box);
        let ln = light_box.as_widget().layout(&mut lt, &renderer, &limits);
        assert!((ln.size().width - 40.0).abs() < 0.5);

        // Inside `dark_scope` -> 80px wide
        let dark_box: TestElem = dark_scope(box_tw(Space::new(0, 0), scoped));
        let mut dt = Tree::new(&dark_box);
        let dn = dark_box.as_widget().layout(&mut dt, &renderer, &limits);
        assert!((dn.size().width - 80.0).abs() < 0.5);

        // Light island inside `dark_scope` -> back to 40px wide!
        let island: TestElem = dark_scope(light_scope(box_tw(Space::new(0, 0), scoped)));
        let mut it = Tree::new(&island);
        let in_node = island.as_widget().layout(&mut it, &renderer, &limits);
        assert!((in_node.size().width - 40.0).abs() < 0.5);

        // `data-theme="dark"` attribute scope via `box_tw_state` -> 80px wide!
        let data_panel: TestElem = box_tw_state(
            box_tw(Space::new(0, 0), scoped),
            tw!("p-0"),
            IssNodeState::new().with_data("theme", "dark"),
        );
        let mut pt = Tree::new(&data_panel);
        let pn = data_panel.as_widget().layout(&mut pt, &renderer, &limits);
        assert!((pn.size().width - 80.0).abs() < 0.5);

        // `theme_scope(true, ...)`
        let ts: TestElem = theme_scope(true, box_tw(Space::new(0, 0), scoped));
        let mut tst = Tree::new(&ts);
        let tsn = ts.as_widget().layout(&mut tst, &renderer, &limits);
        assert!((tsn.size().width - 80.0).abs() < 0.5);
    }

    with_theme_scope(true, || {
        assert_eq!(crate::theme_scope::current_theme_scope(), Some(true));
        with_theme_scope(false, || {
            assert_eq!(crate::theme_scope::current_theme_scope(), Some(false));
        });
        assert_eq!(crate::theme_scope::current_theme_scope(), Some(true));
    });

    // 3. Hot-path preservation: plain `FeatureFlags::NONE` text & eagerly resolved system-dark text stay fast-path!
    let plain_txt: IssText<'_, Theme, iced::Renderer> = text_tw("Plain", tw!("text-sm text-zinc-900"));
    assert!(plain_txt.is_fast_path());
    let resolved_txt: IssText<'_, Theme, iced::Renderer> =
        text_tw("Resolved", vp_sys.resolve(tw!("text-sm text-zinc-900 dark:text-white")));
    assert!(resolved_txt.is_fast_path());
    let dynamic_dark_txt: IssText<'_, Theme, iced::Renderer> =
        text_tw("Scoped", tw!("text-sm text-zinc-900 dark:text-white"));
    assert!(!dynamic_dark_txt.is_fast_path());
}

#[cfg(feature = "tiny-skia")]
#[test]
fn m19_opt_audit_container_normal_skip_content_box_and_custom_data_attr_runtime() {
    let renderer = test_renderer();
    let limits = Limits::new(Size::ZERO, Size::new(500.0, 400.0));

    // 1. `@container-normal` MUST NOT trap size queries: child skips narrow 160px `@container-normal`
    //    wrapper and queries the enclosing 420px `@container` ancestor (`@sm:` = 384px matches!).
    let probe = tw!("w-8 h-10 @sm:h-24");
    let skipped_tree: TestElem = col_tw(
        vec![col_tw(
            vec![box_tw(Space::new(0, 0), probe)],
            tw!("@container-normal w-[160px]"),
        )],
        tw!("@container w-[420px]"),
    );
    let mut t1 = Tree::new(&skipped_tree);
    let n1 = skipped_tree.as_widget().layout(&mut t1, &renderer, &limits);
    assert!(
        (n1.size().height - 96.0).abs() < 1.0,
        "@container-normal must be skipped so child sees outer 420px container -> @sm:h-24 (96px); got height {}",
        n1.size().height
    );

    // 2. `md:@container-normal` disables container behavior at md (>= 768px):
    let vp_md = IssViewport::new(800.0);
    let disabled_style = vp_md.resolve(tw!("@container md:@container-normal w-[420px]"));
    assert!(!disabled_style.is_query_container());
    let disabled_tree: TestElem = col_tw(vec![box_tw(Space::new(0, 0), probe)], disabled_style);
    let mut t2 = Tree::new(&disabled_tree);
    let n2 = disabled_tree.as_widget().layout(&mut t2, &renderer, &limits);
    assert!(
        (n2.size().height - 40.0).abs() < 1.0,
        "md:@container-normal must disable container behavior at 800px -> h-10 (40px); got height {}",
        n2.size().height
    );

    // 3. Content-box inline size subtracts BOTH horizontal border AND horizontal padding:
    //    `w-[260px] p-4 border-4` -> content-box = 260 - 32 - 8 = 220px.
    //    Child matches `@min-[220px]:h-20` (80px) and NOT `@min-[221px]:h-32` (128px).
    //    Outer height = 80 + 32 (py-4) + 8 (border-4) = 120px.
    let cb_probe = tw!("w-8 h-10 @min-[220px]:h-20 @min-[221px]:h-32");
    let cb_tree: TestElem = col_tw(
        vec![box_tw(Space::new(0, 0), cb_probe)],
        tw!("@container w-[260px] p-4 border-4"),
    );
    let mut t3 = Tree::new(&cb_tree);
    let n3 = cb_tree.as_widget().layout(&mut t3, &renderer, &limits);
    assert!(
        (n3.size().height - 120.0).abs() < 1.0,
        "content-box width must be exactly 220px (260 - 32 pad - 8 border) -> h-20 (80 + 40 insets = 120px), got {}",
        n3.size().height
    );

    // 4. Custom `IssThemeMode::data_attr("mode", "night")` with nested `data-mode="day"` light reset:
    let vp_night = IssViewport::new(480.0).with_theme_mode(IssThemeMode::data_attr("mode", "night"));
    let dark_probe = vp_night.resolve(tw!("w-10 dark:w-24 h-8"));
    let custom_dark_tree: TestElem = box_tw_state(
        row_tw(
            vec![
                box_tw(Space::new(0, 0), dark_probe.clone()),
                box_tw_state(
                    box_tw(Space::new(0, 0), dark_probe),
                    tw!("p-0"),
                    IssNodeState::new().with_data("mode", "day"),
                ),
            ],
            tw!("gap-2"),
        ),
        tw!("p-0"),
        IssNodeState::new().with_data("mode", "night"),
    );
    crate::with_media_prefs(&vp_night, || {
        let mut t4 = Tree::new(&custom_dark_tree);
        let n4 = custom_dark_tree.as_widget().layout(&mut t4, &renderer, &limits);
        // Width should be 96 (night dark:w-24) + 8 (gap-2) + 40 (day reset w-10) = 144px!
        assert!(
            (n4.size().width - 144.0).abs() < 1.5,
            "data-mode=\"night\" (96px) + gap (8px) + nested data-mode=\"day\" (40px) = 144px, got {}",
            n4.size().width
        );
    });
}
