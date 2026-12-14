//! Regression suite verifying all 6 systemic ISS v0.3 seams:
//! 1. Live draw-time Scrollbar resolution (`dark:`, `(--var)`, `[scrollbar-width:thin]`, `[scrollbar-color:...]`)
//! 2. `@theme` named utilities + missing `(--var)` targets + deferred `calc`
//! 3. Arbitrary CSS properties `[prop:val]`, `[&...]`, `pointer-*` media variants, scoped `[--var:val]` inheritance
//! 4. Iced 0.14 `TwExt` widget adapters (further exercised in `tests/six_seams_dual_backend.rs`)
//! 5. Zero dead `TextStrSlot` fields (all 10 wired live) + expanded `TransitionMask`
//! 6. `before:` / `after:` pseudo hit-testing union on `IssBox`

use std::sync::Arc;

use iced::widget::scrollable;
use iced::{Background, Color};
use iss_core::{
    parse_classes, GridTrack, IssLength, IssTheme, Visibility, WillChange,
};

use crate::animations::{
    eval_custom_animation_frame, interpolate_styles, transition_total_ms,
};
use crate::effects::parse_custom_mask_specs;
use crate::filters::resolve_filter_chain;
use crate::interactivity::{
    eval_scrollable_style, resolve_accent_color_from_style, resolve_caret_color_from_style,
    resolve_effective_will_change,
};
use crate::selector_ctx::IssNodeState;
use crate::theme_scope::{IssThemeTokenGuard, ThemeScopeGuard};

fn color_from_bg(bg: Option<Background>) -> Option<Color> {
    match bg {
        Some(Background::Color(c)) => Some(c),
        _ => None,
    }
}

#[test]
fn seam1_scrollbar_resolves_live_at_draw_time_for_dark_and_theme_vars() {
    let theme = Arc::new(
        IssTheme::light()
            .var("--color-hair", "#11223380")
            .var("--color-hair-d", "#eef0ff66"),
    );

    let style = parse_classes(
        "overflow-y-auto [scrollbar-width:thin] [scrollbar-color:var(--color-hair)_transparent] dark:[scrollbar-color:var(--color-hair-d)_transparent]",
    )
    .expect("scrollbar arbitrary props must parse");

    let active = scrollable::Status::Active {
        is_horizontal_scrollbar_disabled: true,
        is_vertical_scrollbar_disabled: false,
    };
    let hovered = scrollable::Status::Hovered {
        is_horizontal_scrollbar_hovered: false,
        is_vertical_scrollbar_hovered: true,
        is_horizontal_scrollbar_disabled: true,
        is_vertical_scrollbar_disabled: false,
    };
    let dragged = scrollable::Status::Dragged {
        is_horizontal_scrollbar_dragged: false,
        is_vertical_scrollbar_dragged: true,
        is_horizontal_scrollbar_disabled: true,
        is_vertical_scrollbar_disabled: false,
    };

    // Evaluate ONE compiled style in Light mode, then Dark mode without rebuilding it.
    let (light_active, light_hovered, light_dragged) = {
        let _tg = IssThemeTokenGuard::enter(Arc::clone(&theme));
        let _dg = ThemeScopeGuard::enter(false);
        (
            eval_scrollable_style(&style, &IssNodeState::NONE, active),
            eval_scrollable_style(&style, &IssNodeState::NONE, hovered),
            eval_scrollable_style(&style, &IssNodeState::NONE, dragged),
        )
    };
    let dark_active = {
        let _tg = IssThemeTokenGuard::enter(Arc::clone(&theme));
        let _dg = ThemeScopeGuard::enter(true);
        eval_scrollable_style(&style, &IssNodeState::NONE, active)
    };

    // Transparent track by default, sleek rounded pill thumb.
    assert!(light_active.vertical_rail.background.is_none());
    assert_eq!(light_active.vertical_rail.scroller.border.radius, iced::border::Radius::from(999.0));

    let la = color_from_bg(Some(light_active.vertical_rail.scroller.background)).expect("light active thumb");
    let lh = color_from_bg(Some(light_hovered.vertical_rail.scroller.background)).expect("light hovered thumb");
    let ld = color_from_bg(Some(light_dragged.vertical_rail.scroller.background)).expect("light dragged thumb");
    let da = color_from_bg(Some(dark_active.vertical_rail.scroller.background)).expect("dark active thumb");

    // Hover and drag smoothly brighten alpha over resting hairline.
    assert!(lh.a > la.a, "hovered alpha ({}) must exceed resting alpha ({})", lh.a, la.a);
    assert!(ld.a >= lh.a, "dragged alpha ({}) must be >= hovered alpha ({})", ld.a, lh.a);

    // Live dark flip switched from dark-blue `--color-hair` to bright `--color-hair-d`!
    assert!(
        da.r > la.r + 0.5 && da.g > la.g + 0.5,
        "dark mode must resolve --color-hair-d live at draw time: light={la:?}, dark={da:?}"
    );
}

#[test]
fn seam5_all_ten_text_str_slots_have_live_runtime_effect() {
    let theme = Arc::new(
        IssTheme::light()
            .var("--wp-accent", "#2563eb")
            .var("--color-hair", "#334455aa")
            .var("--dur", "240ms")
            .var("--dly", "60ms")
            .var("--my-blur", "8px")
            .var("--my-backdrop-blur", "14px"),
    );
    let _tg = IssThemeTokenGuard::enter(theme);

    // 1. scrollbar_color_custom
    let sb = parse_classes("scrollbar-color-[var(--color-hair)_#111111]").unwrap();
    let sb_style = eval_scrollable_style(
        &sb,
        &IssNodeState::NONE,
        scrollable::Status::Active {
            is_horizontal_scrollbar_disabled: true,
            is_vertical_scrollbar_disabled: false,
        },
    );
    assert!(sb_style.vertical_rail.background.is_some());

    // 2 & 3. filter_arbitrary & backdrop_filter_arbitrary (ordered FilterChain + live `var(--*)`)
    let flt = parse_classes("filter-[blur(var(--my-blur))_saturate(150%)_brightness(110%)] backdrop-filter-[blur(var(--my-backdrop-blur))_saturate(165%)]").unwrap();
    assert!(flt.as_style_ref().filter_arbitrary().is_some());
    assert!(flt.as_style_ref().backdrop_filter_arbitrary().is_some());
    let f_chain = resolve_filter_chain(&flt.as_style_ref(), false, Color::BLACK);
    assert_eq!(
        f_chain.as_slice(),
        &[
            iss_core::values::FilterOp::Blur(8.0),
            iss_core::values::FilterOp::Saturate(1.5),
            iss_core::values::FilterOp::Brightness(1.1),
        ]
    );
    let bf_chain = resolve_filter_chain(&flt.as_style_ref(), true, Color::BLACK);
    assert_eq!(
        bf_chain.as_slice(),
        &[
            iss_core::values::FilterOp::Blur(14.0),
            iss_core::values::FilterOp::Saturate(1.65),
        ]
    );

    // 4. mask_arbitrary_image (preserves ALL N stops on 4-stop scroll fade)
    let msk = parse_classes("mask-[linear-gradient(transparent,black_10%,black_90%,transparent)]").unwrap();
    let specs = parse_custom_mask_specs(&msk.as_style_ref()).expect("mask specs parsed");
    assert_eq!(specs.len(), 1);
    let iss_core::values::PaintImageSpec::Gradient(ref gs) = specs[0] else {
        panic!("expected gradient mask spec");
    };
    assert_eq!(gs.stops.len(), 4, "4-stop scroll fade must preserve all middle stops");

    // 5. animation_custom
    let frame0 = eval_custom_animation_frame("fade-up 0.22s cubic-bezier(0.23,1,0.32,1)", 0.0, 1.0);
    let frame1 = eval_custom_animation_frame("fade-up 0.22s cubic-bezier(0.23,1,0.32,1)", 0.22, 1.0);
    assert!(frame0.opacity.unwrap_or(1.0) < 0.1);
    assert!(frame1.opacity.unwrap_or(0.0) > 0.99);

    // 6 & 7. transition_duration_custom & transition_delay_custom
    let tr_from = parse_classes("opacity-0 transition-opacity duration-[var(--dur)] delay-[var(--dly)]").unwrap();
    let tr_to = parse_classes("opacity-100 transition-opacity duration-[var(--dur)] delay-[var(--dly)]").unwrap();
    let total = transition_total_ms(&tr_from.as_style_ref(), &tr_to.as_style_ref());
    assert!((total - 300.0).abs() < 1.0, "expected 240+60=300ms, got {total}");

    // 8. accent_color_custom
    let acc = parse_classes("accent-[var(--wp-accent)]").unwrap();
    let acc_col = resolve_accent_color_from_style(&acc.as_style_ref(), Color::BLACK);
    assert!(acc_col.b > 0.8 && acc_col.r < 0.3, "expected #2563eb, got {acc_col:?}");

    // 9. caret_color_custom
    let car = parse_classes("caret-[var(--wp-accent)]").unwrap();
    let car_col = resolve_caret_color_from_style(&car.as_style_ref(), Color::BLACK)
        .expect("caret color resolved");
    assert!(car_col.b > 0.8 && car_col.r < 0.3, "expected #2563eb, got {car_col:?}");

    // 10. will_change_custom
    let wc = parse_classes("will-change-[scroll-position]").unwrap();
    assert_eq!(resolve_effective_will_change(&wc.as_style_ref()), Some(WillChange::Scroll));
}

#[test]
fn seam5_transition_mask_interpolates_flex_max_width_grid_visibility_and_custom_props() {
    // 1. flex-grow
    let fg_a = parse_classes("grow transition-[flex-grow] duration-200 ease-linear").unwrap();
    let fg_b = parse_classes("grow-[2.4] transition-[flex-grow] duration-200 ease-linear").unwrap();
    let fg_mid = interpolate_styles(&fg_a, &fg_b, 100.0);
    assert!(
        (fg_mid.as_style_ref().flex_grow().unwrap_or(0.0) - 1.7).abs() < 0.05,
        "expected flex-grow midpoint ~1.7, got {:?}",
        fg_mid.as_style_ref().flex_grow()
    );

    // 2. max-width
    let mw_a = parse_classes("max-w-[0px] transition-[max-width] duration-200 ease-linear").unwrap();
    let mw_b = parse_classes("max-w-[140px] transition-[max-width] duration-200 ease-linear").unwrap();
    let mw_mid = interpolate_styles(&mw_a, &mw_b, 100.0);
    match mw_mid.as_style_ref().max_width() {
        Some(IssLength::Px(px)) => assert!((px - 70.0).abs() < 1.0, "expected ~70px, got {px}"),
        other => panic!("expected Px max-width, got {other:?}"),
    }

    // 3. grid-template-columns
    let gc_a = parse_classes("grid-cols-[216px_1fr] transition-[grid-template-columns] duration-200 ease-linear").unwrap();
    let gc_b = parse_classes("grid-cols-[56px_1fr] transition-[grid-template-columns] duration-200 ease-linear").unwrap();
    let gc_mid = interpolate_styles(&gc_a, &gc_b, 100.0);
    let col0 = gc_mid
        .as_style_ref()
        .grid_template_columns()
        .and_then(|g| g.track_at(0));
    assert_eq!(col0, Some(GridTrack::Px(136.0)));

    // 4. grid-template-rows
    let gr_a = parse_classes("grid-rows-[0px_1fr] transition-[grid-template-rows] duration-200 ease-linear").unwrap();
    let gr_b = parse_classes("grid-rows-[80px_1fr] transition-[grid-template-rows] duration-200 ease-linear").unwrap();
    let gr_mid = interpolate_styles(&gr_a, &gr_b, 100.0);
    let row0 = gr_mid
        .as_style_ref()
        .grid_template_rows()
        .and_then(|g| g.track_at(0));
    assert_eq!(row0, Some(GridTrack::Px(40.0)));

    // 5. visibility (W3C discrete: remains Visible for 0 < t < 1 when transitioning to/from Visible)
    let vis_a = parse_classes("visible opacity-100 transition-[opacity,visibility] duration-200 ease-linear").unwrap();
    let vis_b = parse_classes("invisible opacity-0 transition-[opacity,visibility] duration-200 ease-linear").unwrap();
    let vis_mid = interpolate_styles(&vis_a, &vis_b, 100.0);
    assert_eq!(vis_mid.as_style_ref().visibility(), Some(Visibility::Visible));
    let vis_end = interpolate_styles(&vis_a, &vis_b, 200.0);
    assert_eq!(vis_end.as_style_ref().visibility(), Some(Visibility::Hidden));

    // 6. Custom property transition `transition-[--wp-accent,--wp-accent-fill]` maps to color interpolation
    let cp_a = parse_classes("bg-[#000000] transition-[--wp-accent,--wp-accent-fill] duration-200 ease-linear").unwrap();
    let cp_b = parse_classes("bg-[#ffffff] transition-[--wp-accent,--wp-accent-fill] duration-200 ease-linear").unwrap();
    let cp_mid = interpolate_styles(&cp_a, &cp_b, 100.0);
    let bg = cp_mid.as_style_ref().bg().expect("interpolated bg");
    assert!(bg.r > 80 && bg.r < 180, "expected mid gray, got {bg:?}");
}

#[cfg(feature = "tiny-skia")]
#[test]
fn seam6_before_pseudo_hit_bridge_unions_into_iss_box_and_respects_pointer_events_none() {
    use iced::advanced::layout::Limits;
    use iced::advanced::widget::tree::Tree;
    use iced::advanced::{Clipboard, Shell};
    use iced::widget::Space;
    use iced::{mouse, Element, Event, Font, Pixels, Point, Rectangle, Size};

    use crate::box_tw;

    struct NoopClipboard;
    impl Clipboard for NoopClipboard {
        fn read(&self, _kind: iced::advanced::clipboard::Kind) -> Option<String> {
            None
        }
        fn write(&mut self, _kind: iced::advanced::clipboard::Kind, _contents: String) {}
    }

    let renderer = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
    let viewport = Rectangle::new(Point::ORIGIN, Size::new(400.0, 300.0));
    let limits = Limits::new(Size::ZERO, Size::new(400.0, 300.0));

    // Ariakit zero-dead-zone hit bridge: box starts at y=60 (via mt-[60px]), `before:` extends 16px ABOVE it (y=44..60).
    let mut bridge_box: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> = box_tw(
        Space::new(),
        tw!("relative mt-[60px] ms-[40px] w-40 h-8 cursor-pointer before:content-[''] before:absolute before:inset-x-0 before:bottom-full before:h-4 hover:bg-blue-500"),
    );
    let mut tree = Tree::new(bridge_box.as_widget());
    let node = bridge_box.as_widget_mut().layout(&mut tree, &renderer, &limits);
    let layout = iced::advanced::Layout::new(&node);

    // Point (100, 52) is OUTSIDE surface_bounds (y: 60..92) and INSIDE `before:` hit bridge (y: 44..60).
    let on_before_bridge = mouse::Cursor::Available(Point::new(100.0, 52.0));
    let far_outside = mouse::Cursor::Available(Point::new(100.0, 10.0));

    assert_eq!(
        bridge_box
            .as_widget()
            .mouse_interaction(&tree, layout, on_before_bridge, &viewport, &renderer),
        mouse::Interaction::Pointer,
        "hovering the before: pseudo bridge strip must trigger host mouse_interaction"
    );
    assert_eq!(
        bridge_box
            .as_widget()
            .mouse_interaction(&tree, layout, far_outside, &viewport, &renderer),
        mouse::Interaction::None
    );

    // Send CursorMoved onto the before: bridge strip and verify hover state updates.
    let mut msgs = Vec::new();
    let mut clip = NoopClipboard;
    let mut shell = Shell::new(&mut msgs);
    bridge_box.as_widget_mut().update(
        &mut tree,
        &Event::Mouse(mouse::Event::CursorMoved {
            position: Point::new(100.0, 52.0),
        }),
        layout,
        on_before_bridge,
        &renderer,
        &mut clip,
        &mut shell,
        &viewport,
    );
    let st = crate::iss_box::downcast_box_tree_state(&tree).expect("IssBoxTreeState");
    assert!(
        st.live_hover,
        "IssBox must become hovered when cursor enters its before: pseudo hit bridge"
    );

    // Now verify `before:pointer-events-none` excludes the pseudo bridge from hit-testing!
    let mut inert_box: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> = box_tw(
        Space::new(),
        tw!("relative mt-[60px] ms-[40px] w-40 h-8 cursor-pointer before:content-[''] before:pointer-events-none before:absolute before:inset-x-0 before:bottom-full before:h-4 hover:bg-blue-500"),
    );
    let mut itree = Tree::new(inert_box.as_widget());
    let inode = inert_box.as_widget_mut().layout(&mut itree, &renderer, &limits);
    let ilayout = iced::advanced::Layout::new(&inode);

    assert_eq!(
        inert_box
            .as_widget()
            .mouse_interaction(&itree, ilayout, on_before_bridge, &viewport, &renderer),
        mouse::Interaction::None,
        "before:pointer-events-none must exclude pseudo bounds from hit-testing"
    );
}

#[cfg(feature = "tiny-skia")]
#[test]
fn seam6_before_after_hit_bridge_forwards_hover_and_clicks_to_wrapped_button_and_mouse_area() {
    use iced::advanced::layout::Limits;
    use iced::advanced::widget::tree::Tree;
    use iced::advanced::{Clipboard, Shell};
    use iced::widget::{button, mouse_area, text, Space};
    use iced::{mouse, Element, Event, Font, Length, Pixels, Point, Rectangle, Size};

    use crate::box_tw;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Msg {
        ButtonPressed,
        AreaEntered,
        AreaPressed,
    }

    struct NoopClipboard;
    impl Clipboard for NoopClipboard {
        fn read(&self, _kind: iced::advanced::clipboard::Kind) -> Option<String> {
            None
        }
        fn write(&mut self, _kind: iced::advanced::clipboard::Kind, _contents: String) {}
    }

    let renderer = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
    let viewport = Rectangle::new(Point::ORIGIN, Size::new(400.0, 300.0));
    let limits = Limits::new(Size::ZERO, Size::new(400.0, 300.0));

    // 1. Real interactive `iced::widget::button` wrapped in `IssBox` with `before:h-2` bridge.
    //    Deliberately omit `cursor-pointer` on the outer `IssBox` so Pointer interaction MUST
    //    come from the wrapped `Button` receiving the forwarded clamped cursor!
    let mut btn_bridge: Element<'_, Msg, iced::Theme, iced_tiny_skia::Renderer> = box_tw(
        button(text("Hit Bridge Button"))
            .width(Length::Fill)
            .height(Length::Fill)
            .on_press(Msg::ButtonPressed),
        tw!("relative mt-[60px] ms-[40px] w-40 h-8 before:content-[''] before:absolute before:inset-x-0 before:bottom-full before:h-2"),
    );
    let mut btree = Tree::new(btn_bridge.as_widget());
    let bnode = btn_bridge.as_widget_mut().layout(&mut btree, &renderer, &limits);
    let blayout = iced::advanced::Layout::new(&bnode);

    // Button sits at x=40..200, y=60..92. `before:h-2` bridge sits strictly above at y=52..60.
    let btn_bounds = blayout
        .children()
        .next()
        .unwrap()
        .children()
        .next()
        .unwrap()
        .bounds();
    let on_before_pt = Point::new(100.0, 56.0);
    assert!(
        !btn_bounds.contains(on_before_pt),
        "test point {on_before_pt:?} must lie strictly outside button bounds {btn_bounds:?}"
    );
    let on_before = mouse::Cursor::Available(on_before_pt);
    let far_outside = mouse::Cursor::Available(Point::new(100.0, 10.0));

    assert_eq!(
        btn_bridge
            .as_widget()
            .mouse_interaction(&btree, blayout, on_before, &viewport, &renderer),
        mouse::Interaction::Pointer,
        "hovering before: bridge must forward cursor to child Button so Button reports Pointer"
    );
    assert_eq!(
        btn_bridge
            .as_widget()
            .mouse_interaction(&btree, blayout, far_outside, &viewport, &renderer),
        mouse::Interaction::None
    );

    let mut msgs = Vec::new();
    let mut clip = NoopClipboard;
    for ev in [
        Event::Mouse(mouse::Event::CursorMoved {
            position: on_before_pt,
        }),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
    ] {
        let mut shell = Shell::new(&mut msgs);
        btn_bridge.as_widget_mut().update(
            &mut btree,
            &ev,
            blayout,
            on_before,
            &renderer,
            &mut clip,
            &mut shell,
            &viewport,
        );
    }
    assert_eq!(
        msgs,
        vec![Msg::ButtonPressed],
        "clicking strictly inside the before: bridge rect must fire wrapped Button::on_press"
    );

    // 2. Real interactive `iced::widget::mouse_area` with BOTH `before:` (top) and `after:` (bottom) bridges.
    let mut area_bridge: Element<'_, Msg, iced::Theme, iced_tiny_skia::Renderer> = box_tw(
        mouse_area(Space::new().width(Length::Fill).height(Length::Fill))
            .on_enter(Msg::AreaEntered)
            .on_press(Msg::AreaPressed)
            .interaction(mouse::Interaction::Pointer),
        tw!("relative mt-[60px] ms-[40px] w-40 h-8 before:content-[''] before:absolute before:inset-x-0 before:bottom-full before:h-2 after:content-[''] after:absolute after:inset-x-0 after:top-full after:h-2"),
    );
    let mut atree = Tree::new(area_bridge.as_widget());
    let anode = area_bridge.as_widget_mut().layout(&mut atree, &renderer, &limits);
    let alayout = iced::advanced::Layout::new(&anode);
    let on_after_pt = Point::new(100.0, 96.0);
    let on_after = mouse::Cursor::Available(on_after_pt);

    assert_eq!(
        area_bridge
            .as_widget()
            .mouse_interaction(&atree, alayout, on_before, &viewport, &renderer),
        mouse::Interaction::Pointer
    );
    assert_eq!(
        area_bridge
            .as_widget()
            .mouse_interaction(&atree, alayout, on_after, &viewport, &renderer),
        mouse::Interaction::Pointer
    );

    let mut area_msgs = Vec::new();
    for (ev, cur) in [
        (
            Event::Mouse(mouse::Event::CursorMoved {
                position: on_before_pt,
            }),
            on_before,
        ),
        (
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            on_before,
        ),
        (
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            on_after,
        ),
    ] {
        let mut shell = Shell::new(&mut area_msgs);
        area_bridge.as_widget_mut().update(
            &mut atree,
            &ev,
            alayout,
            cur,
            &renderer,
            &mut clip,
            &mut shell,
            &viewport,
        );
    }
    assert_eq!(
        area_msgs,
        vec![Msg::AreaEntered, Msg::AreaPressed, Msg::AreaPressed],
        "hovering/clicking before: and after: bridges must trigger wrapped MouseArea events"
    );

    // 3. `before:pointer-events-none` MUST NOT forward hover or clicks to wrapped Button.
    let mut inert_btn_bridge: Element<'_, Msg, iced::Theme, iced_tiny_skia::Renderer> = box_tw(
        button(text("Blocked"))
            .width(Length::Fill)
            .height(Length::Fill)
            .on_press(Msg::ButtonPressed),
        tw!("relative mt-[60px] ms-[40px] w-40 h-8 before:content-[''] before:pointer-events-none before:absolute before:inset-x-0 before:bottom-full before:h-2"),
    );
    let mut itree = Tree::new(inert_btn_bridge.as_widget());
    let inode = inert_btn_bridge
        .as_widget_mut()
        .layout(&mut itree, &renderer, &limits);
    let ilayout = iced::advanced::Layout::new(&inode);
    assert_eq!(
        inert_btn_bridge
            .as_widget()
            .mouse_interaction(&itree, ilayout, on_before, &viewport, &renderer),
        mouse::Interaction::None
    );
    let mut blocked_msgs = Vec::new();
    for ev in [
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
    ] {
        let mut shell = Shell::new(&mut blocked_msgs);
        inert_btn_bridge.as_widget_mut().update(
            &mut itree,
            &ev,
            ilayout,
            on_before,
            &renderer,
            &mut clip,
            &mut shell,
            &viewport,
        );
    }
    assert!(
        blocked_msgs.is_empty(),
        "before:pointer-events-none must block click forwarding to wrapped Button"
    );
}

#[cfg(feature = "tiny-skia")]
#[test]
fn seam1_scrollbar_vertical_rail_insets_away_from_rounded_pane_corners() {
    use iced::advanced::layout::Limits;
    use iced::advanced::renderer::{self, Headless};
    use iced::advanced::widget::tree::Tree;
    use iced::widget::Space;
    use iced::{mouse, Element, Font, Pixels, Point, Rectangle, Size};

    use crate::interactivity::ScrollbarStyleSnapshot;
    use crate::{box_tw, scroll_box_tw};

    // 1. Unit assertions on vertical_rail_inset & corner_inset scaling.
    let sq = parse_classes("overflow-y-auto scrollbar-thin").unwrap();
    let sq_snap = ScrollbarStyleSnapshot::from_style(&sq.as_style_ref());
    assert_eq!(sq_snap.corner_inset, 2.0);
    assert_eq!(sq_snap.vertical_rail_inset, 4.0);

    let r_lg = parse_classes("overflow-y-auto rounded-lg scrollbar-thin").unwrap();
    let r_lg_snap = ScrollbarStyleSnapshot::from_style(&r_lg.as_style_ref());
    assert_eq!(r_lg_snap.corner_inset, 2.5);
    assert_eq!(r_lg_snap.vertical_rail_inset, 6.0);

    let r_2xl = parse_classes("overflow-y-auto rounded-2xl [scrollbar-width:thin]").unwrap();
    let r_2xl_snap = ScrollbarStyleSnapshot::from_style(&r_2xl.as_style_ref());
    assert_eq!(r_2xl_snap.corner_inset, 3.0);
    assert_eq!(r_2xl_snap.vertical_rail_inset, 12.0);

    let none_sb = parse_classes("overflow-y-auto rounded-2xl scrollbar-none").unwrap();
    let none_snap = ScrollbarStyleSnapshot::from_style(&none_sb.as_style_ref());
    assert_eq!(none_snap.corner_inset, 0.0);
    assert_eq!(none_snap.vertical_rail_inset, 0.0);

    // 2. Pixel-level verification: a `scroll_box_tw` with NO own `rounded-*` inside a
    //    `rounded-2xl` (16px) glass pane inherits the pane's rounded corners at draw time
    //    and insets its slim vertical pill away from the top/bottom 12px corner arc zones!
    let mut renderer = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
    let w = 120u32;
    let h = 120u32;
    let viewport = Rectangle::new(Point::ORIGIN, Size::new(w as f32, h as f32));
    let limits = Limits::new(Size::ZERO, Size::new(w as f32, h as f32));

    let scroller: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> = scroll_box_tw(
        Space::new().width(100.0).height(400.0),
        tw!("w-full h-full overflow-y-auto [scrollbar-width:thin] [scrollbar-color:#ff0088ff_transparent]"),
    );
    let mut pane: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> =
        box_tw(scroller, tw!("w-[120px] h-[120px] rounded-2xl bg-[#101018]"));

    let mut tree = Tree::new(pane.as_widget());
    let node = pane.as_widget_mut().layout(&mut tree, &renderer, &limits);
    let layout = iced::advanced::Layout::new(&node);
    pane.as_widget().draw(
        &tree,
        &mut renderer,
        &iced::Theme::Dark,
        &renderer::Style::default(),
        layout,
        mouse::Cursor::Unavailable,
        &viewport,
    );

    let rgba = renderer.screenshot(
        Size::new(w, h),
        1.0,
        iced::Color::from_rgb8(0, 0, 0),
    );
    let is_thumb_px = |x: u32, y: u32| -> bool {
        let idx = ((y * w + x) * 4) as usize;
        rgba[idx] > 200 && rgba[idx + 1] < 40 && rgba[idx + 2] > 100
    };

    // Vertical pill sits at x = 120 - 3 - 4 = 113..117.
    // Top corner zone y = 0..11 must have ZERO thumb pixels (inset = 12px for rounded-2xl).
    let top_corner_hits: usize = (0..11)
        .flat_map(|y| (110..120).map(move |x| (x, y)))
        .filter(|&(x, y)| is_thumb_px(x, y))
        .count();
    assert_eq!(
        top_corner_hits, 0,
        "vertical scrollbar pill must not collide with top rounded-2xl corner (y=0..11)"
    );

    // Bottom corner zone y = 110..120 must also have ZERO thumb pixels.
    let bottom_corner_hits: usize = (110..120)
        .flat_map(|y| (110..120).map(move |x| (x, y)))
        .filter(|&(x, y)| is_thumb_px(x, y))
        .count();
    assert_eq!(
        bottom_corner_hits, 0,
        "vertical scrollbar pill must not collide with bottom rounded-2xl corner (y=110..120)"
    );

    // Inset vertical rail region y = 14..36 at x = 113..117 MUST render the bright magenta pill.
    let inset_pill_hits: usize = (14..36)
        .flat_map(|y| (113..117).map(move |x| (x, y)))
        .filter(|&(x, y)| is_thumb_px(x, y))
        .count();
    assert!(
        inset_pill_hits >= 40,
        "expected vertically-inset pill thumb pixels in y=14..36, x=113..117, got {inset_pill_hits}"
    );
}

#[cfg(feature = "tiny-skia")]
#[test]
fn p1_5_clip_path_polygon_and_circle_hit_testing_and_pixel_clip() {
    use iced::advanced::layout::Limits;
    use iced::advanced::renderer::Headless as _;
    use iced::advanced::widget::Tree;
    use iced::advanced::{renderer, Layout};
    use iced::{mouse, Point, Rectangle, Size};
    use crate::box_tw;

    let style_poly = crate::tw!(
        "w-[200px] h-[100px] bg-red-500 hover:bg-blue-500 cursor-pointer [clip-path:polygon(0_0,68%_0,46%_100%,0_100%)]"
    );
    let mut el: iced::Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> =
        box_tw(iced::widget::Space::new(), style_poly);
    let mut renderer = iced_tiny_skia::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0));
    let mut tree = Tree::new(&el);
    let limits = Limits::new(Size::ZERO, Size::new(200.0, 100.0));
    let node = el.as_widget_mut().layout(&mut tree, &renderer, &limits);
    let layout = Layout::new(&node);
    let viewport = Rectangle::with_size(Size::new(200.0, 100.0));

    // Geometric hit-testing: (90%, 10%) = (180, 10) is OUTSIDE diagonal polygon -> Interaction::None.
    let outside_hit = el.as_widget().mouse_interaction(
        &tree,
        layout,
        mouse::Cursor::Available(Point::new(180.0, 10.0)),
        &viewport,
        &renderer,
    );
    assert_eq!(outside_hit, mouse::Interaction::None);

    // (30%, 50%) = (60, 50) is INSIDE diagonal polygon -> Interaction::Pointer.
    let inside_hit = el.as_widget().mouse_interaction(
        &tree,
        layout,
        mouse::Cursor::Available(Point::new(60.0, 50.0)),
        &viewport,
        &renderer,
    );
    assert_eq!(inside_hit, mouse::Interaction::Pointer);

    // Pixel verification: inside polygon is red, outside polygon at (180, 10) is black backdrop!
    el.as_widget().draw(
        &tree,
        &mut renderer,
        &iced::Theme::Light,
        &renderer::Style::default(),
        layout,
        mouse::Cursor::Unavailable,
        &viewport,
    );
    let rgba = renderer.screenshot(Size::new(200, 100), 1.0, iced::Color::BLACK);
    let idx_in = ((50 * 200 + 40) * 4) as usize;
    let idx_out = ((10 * 200 + 180) * 4) as usize;
    assert!(
        rgba[idx_in] > 200 && rgba[idx_in + 1] < 80,
        "inside polygon must be red, got {:?}",
        &rgba[idx_in..idx_in + 4]
    );
    assert!(
        rgba[idx_out] < 10 && rgba[idx_out + 1] < 10 && rgba[idx_out + 2] < 10,
        "outside diagonal polygon must be clipped to black backdrop, got {:?}",
        &rgba[idx_out..idx_out + 4]
    );

    // Circular badge clip-path: [clip-path:circle(50%_at_50%_50%)]
    let style_circ = crate::tw!("w-[100px] h-[100px] bg-emerald-500 cursor-pointer [clip-path:circle(50%_at_50%_50%)]");
    let mut el_c: iced::Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> =
        box_tw(iced::widget::Space::new(), style_circ);
    let mut tree_c = Tree::new(&el_c);
    let node_c = el_c
        .as_widget_mut()
        .layout(&mut tree_c, &renderer, &Limits::new(Size::ZERO, Size::new(100.0, 100.0)));
    let layout_c = Layout::new(&node_c);
    let vp_c = Rectangle::with_size(Size::new(100.0, 100.0));
    assert_eq!(
        el_c.as_widget().mouse_interaction(
            &tree_c,
            layout_c,
            mouse::Cursor::Available(Point::new(5.0, 5.0)),
            &vp_c,
            &renderer,
        ),
        mouse::Interaction::None
    );
    assert_eq!(
        el_c.as_widget().mouse_interaction(
            &tree_c,
            layout_c,
            mouse::Cursor::Available(Point::new(50.0, 50.0)),
            &vp_c,
            &renderer,
        ),
        mouse::Interaction::Pointer
    );
}
