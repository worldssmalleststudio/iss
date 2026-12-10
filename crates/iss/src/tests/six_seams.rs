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
use crate::effects::hydrate_arbitrary_mask_image;
use crate::filters::hydrate_arbitrary_filters;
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

    // 2 & 3. filter_arbitrary & backdrop_filter_arbitrary (with live `var(--*)` resolution)
    let flt = parse_classes("filter-[blur(var(--my-blur))_saturate(150%)_brightness(110%)] backdrop-filter-[blur(var(--my-backdrop-blur))_saturate(165%)]").unwrap();
    assert!(flt.as_style_ref().filter_arbitrary().is_some());
    assert!(flt.as_style_ref().backdrop_filter_arbitrary().is_some());
    let eff = hydrate_arbitrary_filters(&flt.as_style_ref(), None).expect("filters hydrated");
    assert_eq!(eff.blur(), Some(8.0));
    assert!((eff.saturate().unwrap_or(0.0) - 1.5).abs() < 0.01);
    assert!((eff.brightness().unwrap_or(0.0) - 1.1).abs() < 0.01);
    assert_eq!(eff.backdrop_blur(), Some(14.0));
    assert!((eff.backdrop_saturate().unwrap_or(0.0) - 1.65).abs() < 0.01);

    // 4. mask_arbitrary_image
    let msk = parse_classes("mask-[linear-gradient(90deg,transparent_0%,#000_20%)]").unwrap();
    let m_eff = hydrate_arbitrary_mask_image(&msk.as_style_ref(), None).expect("mask hydrated");
    assert!(
        (m_eff.mask_flags & iss_core::ColdEffects::MASK_LINEAR) != 0,
        "arbitrary gradient mask must populate MASK_LINEAR"
    );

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
