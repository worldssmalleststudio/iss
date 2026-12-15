//! Stage H2 root-cause hardening regression tests:
//! 1. `define_tokens!` `default_table()` through `theme_provider` into live `StyleSpec::compute()`
//! 2. Live `EvalEnv` (`clamp`, `min`, `max`, `50vw`, `50cqw`, `2em`, `1lh`, `calc(10%+4px)`, `calc(var(--*))`)
//! 3. `resolve_cache` 100% hit rate across repeated identical `diff()` cycles
//! 4. `end_text_frame()` L1 `cosmic-text` pin rotation
//! 5. `enabled:*` on `IssBox`, keyboard vs pointer `focus-visible:*`, and `IssAlignSnap` safety

use std::sync::Arc;

use iced::advanced::layout::Limits;
use iced::advanced::widget::Tree;
use iced::widget::Space;
use iced::{Element, Font, Pixels, Size};

use crate::{box_tw, theme_provider, with_iss_theme, IssColor, IssTheme, ResolvedLength};

#[cfg(feature = "tiny-skia")]
fn render_skia_bgra(
    mut elem: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer>,
    w: u32,
    h: u32,
) -> (Vec<u8>, Size) {
    use iced::advanced::renderer as adv_renderer;
    use iced::{mouse, Color, Point, Rectangle};

    let mut renderer = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
    let mut tree = Tree::new(&elem);
    let limits = Limits::new(Size::ZERO, Size::new(w as f32, h as f32));
    let node = elem.as_widget_mut().layout(&mut tree, &renderer, &limits);
    let measured = node.size();
    let vp = Rectangle::new(Point::ORIGIN, Size::new(w as f32, h as f32));
    elem.as_widget().draw(
        &tree,
        &mut renderer,
        &iced::Theme::Dark,
        &adv_renderer::Style {
            text_color: Color::WHITE,
        },
        iced::advanced::Layout::new(&node),
        mouse::Cursor::Unavailable,
        &vp,
    );
    let mut pixmap = tiny_skia::Pixmap::new(w, h).expect("pixmap");
    let mut clip_mask = tiny_skia::Mask::new(w, h).expect("mask");
    renderer.draw(
        &mut pixmap.as_mut(),
        &mut clip_mask,
        &iced_graphics::Viewport::with_physical_size(Size::new(w, h), 1.0),
        &[vp],
        Color::BLACK,
    );
    (pixmap.data().to_vec(), measured)
}

#[cfg(feature = "tiny-skia")]
fn has_rgb_near(bgra: &[u8], tr: u8, tg: u8, tb: u8) -> bool {
    bgra.chunks_exact(4).any(|px| {
        let [b, g, r, a] = [px[0], px[1], px[2], px[3]];
        a > 240
            && (r as i16 - tr as i16).abs() <= 4
            && (g as i16 - tg as i16).abs() <= 4
            && (b as i16 - tb as i16).abs() <= 4
    })
}

iss_core::define_tokens! {
    mod h2_design_tokens {
        pub BRAND: IssColor = "--brand" => IssColor::hex(0x1E78B8);
        pub CARD_W: ResolvedLength = "--card-w" => ResolvedLength::Px(144.0);
        pub CARD_PAD: ResolvedLength = "--card-pad" => ResolvedLength::Px(12.0);
    }
}

#[cfg(feature = "tiny-skia")]
#[test]
fn define_tokens_flows_through_theme_provider_into_rendered_widgets() {
    let table = h2_design_tokens::default_table();

    // 1. Typed `Token<T>` + `var(--*)` flow through `theme_provider(table, ...)` into live
    //    `StyleSpec::compute()` and rendered pixels & layout dimensions.
    let typed_style = crate::typed::style()
        .bg_token(h2_design_tokens::BRAND)
        .w_token(h2_design_tokens::CARD_W)
        .h_px(48.0);
    let elem: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> = theme_provider(
        Arc::clone(&table),
        box_tw(Space::new(), typed_style),
    );
    let (bgra, measured) = render_skia_bgra(elem, 200, 80);
    assert!(
        (measured.width - 144.0).abs() <= 1.0,
        "expected Token<ResolvedLength> width 144px from theme_provider, got {:?}",
        measured
    );
    assert!(
        has_rgb_near(&bgra, 0x1E, 0x78, 0xB8),
        "expected Token<IssColor> #1E78B8 rendered via theme_provider(define_tokens!::default_table())"
    );

    // 2. `tw!("bg-(--brand) w-[var(--card-w)] p-(--card-pad)")` also resolves from `default_table()`.
    let var_elem: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> = theme_provider(
        Arc::clone(&table),
        box_tw(
            Space::new(),
            tw!("bg-(--brand) w-[var(--card-w)] h-[40px] p-(--card-pad)"),
        ),
    );
    let (var_bgra, var_measured) = render_skia_bgra(var_elem, 200, 80);
    assert!(
        (var_measured.width - 144.0).abs() <= 1.0,
        "expected var(--card-w) width 144px, got {:?}",
        var_measured
    );
    assert!(
        has_rgb_near(&var_bgra, 0x1E, 0x78, 0xB8),
        "expected bg-(--brand) #1E78B8 rendered from Arc<TokenTable>"
    );

    // 3. Nested precedence: outer `IssTheme` overridden by inner `Arc<TokenTable>` (lexical order).
    let outer_theme = Arc::new(IssTheme::new().var("--brand", IssColor::hex(0xDC2626)));
    let nested_elem: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> = theme_provider(
        outer_theme,
        theme_provider(
            Arc::clone(&table),
            box_tw(Space::new(), tw!("bg-(--brand) w-[64px] h-[32px]")),
        ),
    );
    let (nested_bgra, _) = render_skia_bgra(nested_elem, 100, 60);
    assert!(
        has_rgb_near(&nested_bgra, 0x1E, 0x78, 0xB8),
        "inner Arc<TokenTable> must override outer IssTheme"
    );
    assert!(
        !has_rgb_near(&nested_bgra, 0xDC, 0x26, 0x26),
        "outer IssTheme color must not overwrite inner Arc<TokenTable>"
    );

    // 4. `with_iss_theme` accepts `Arc<TokenTable>` and feeds `current_active_token_table()`.
    with_iss_theme(Arc::clone(&table), || {
        let active = crate::current_active_token_table();
        assert_eq!(active.get_typed(h2_design_tokens::BRAND), Some(IssColor::hex(0x1E78B8)));
        assert_eq!(
            active.get_typed(h2_design_tokens::CARD_W),
            Some(ResolvedLength::Px(144.0))
        );
    });
}

#[cfg(feature = "tiny-skia")]
fn layout_box_size(
    mut elem: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer>,
    max_w: f32,
    max_h: f32,
) -> Size {
    let renderer = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
    let mut tree = Tree::new(&elem);
    let limits = Limits::new(Size::ZERO, Size::new(max_w, max_h));
    elem.as_widget_mut().layout(&mut tree, &renderer, &limits).size()
}

#[cfg(feature = "tiny-skia")]
#[test]
fn live_eval_env_resolves_clamp_min_max_vw_cqw_em_lh_and_calc_var() {
    // 1. `w-[clamp(200px,50%,600px)]` evaluates dynamically across 300px / 800px / 1600px parents.
    for (parent_w, expected_w) in [(300.0, 200.0), (800.0, 400.0), (1600.0, 600.0)] {
        let elem: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> =
            box_tw(Space::new(), tw!("w-[clamp(200px,50%,600px)] h-[24px]"));
        let sz = layout_box_size(elem, parent_w, 200.0);
        assert!(
            (sz.width - expected_w).abs() <= 1.0,
            "clamp(200px,50%,600px) in {parent_w}px parent: expected {expected_w}, got {:?}",
            sz
        );
    }

    // 2. `w-[min(100%,400px)]` and `w-[max(50%,300px)]` evaluate cleanly against parent bounds.
    let min_narrow = layout_box_size(
        box_tw(Space::new(), tw!("w-[min(100%,400px)] h-[20px]")),
        300.0,
        200.0,
    );
    let min_wide = layout_box_size(
        box_tw(Space::new(), tw!("w-[min(100%,400px)] h-[20px]")),
        800.0,
        200.0,
    );
    assert!((min_narrow.width - 300.0).abs() <= 1.0, "min(100%,400px) @300: {min_narrow:?}");
    assert!((min_wide.width - 400.0).abs() <= 1.0, "min(100%,400px) @800: {min_wide:?}");

    let max_narrow = layout_box_size(
        box_tw(Space::new(), tw!("w-[max(50%,300px)] h-[20px]")),
        400.0,
        200.0,
    );
    let max_wide = layout_box_size(
        box_tw(Space::new(), tw!("w-[max(50%,300px)] h-[20px]")),
        800.0,
        200.0,
    );
    assert!((max_narrow.width - 300.0).abs() <= 1.0, "max(50%,300px) @400: {max_narrow:?}");
    assert!((max_wide.width - 400.0).abs() <= 1.0, "max(50%,300px) @800: {max_wide:?}");

    // 3. `w-[50vw]` uses real viewport width (480px -> 240px, NOT hardcoded 640px).
    let vw_sz = layout_box_size(
        box_tw(Space::new(), tw!("w-[50vw] h-[20px]")),
        480.0,
        320.0,
    );
    assert!(
        (vw_sz.width - 240.0).abs() <= 1.0,
        "w-[50vw] on 480x320 viewport must be 240px, got {:?}",
        vw_sz
    );

    // 4. `w-[50cqw]` inside a 300px `@container` resolves to 150px.
    let mut cq_elem: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> = box_tw(
        box_tw(Space::new(), tw!("w-[50cqw] h-[20px]")),
        tw!("@container w-[300px] h-[100px]"),
    );
    let renderer = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
    let mut tree = Tree::new(&cq_elem);
    let node = cq_elem.as_widget_mut().layout(
        &mut tree,
        &renderer,
        &Limits::new(Size::ZERO, Size::new(800.0, 400.0)),
    );
    let child_bounds = node.children()[0].children()[0].bounds();
    assert!(
        (child_bounds.width - 150.0).abs() <= 1.0,
        "w-[50cqw] inside 300px @container must be 150px, got {:?}",
        child_bounds
    );

    // 5. `text-[32px] p-[2em]` resolves 2em = 64px padding (128px horizontal padding + 10px inner).
    let em_sz = layout_box_size(
        box_tw(
            box_tw(Space::new(), tw!("w-[10px] h-[10px]")),
            tw!("text-[32px] p-[2em]"),
        ),
        400.0,
        400.0,
    );
    assert!(
        (em_sz.width - 138.0).abs() <= 1.0 && (em_sz.height - 138.0).abs() <= 1.0,
        "text-[32px] p-[2em] around 10x10 must be 138x138, got {:?}",
        em_sz
    );

    // 6. `leading-10 p-[1lh]` resolves 1lh = 40px padding (80px + 10px = 90px).
    let lh_sz = layout_box_size(
        box_tw(
            box_tw(Space::new(), tw!("w-[10px] h-[10px]")),
            tw!("leading-10 p-[1lh]"),
        ),
        400.0,
        400.0,
    );
    assert!(
        (lh_sz.width - 90.0).abs() <= 1.0 && (lh_sz.height - 90.0).abs() <= 1.0,
        "leading-10 p-[1lh] around 10x10 must be 90x90, got {:?}",
        lh_sz
    );

    // 7. `p-[calc(10%+4px)]` inside 200px parent resolves to 24px per side (48 + 10 = 58px).
    let calc_pad_sz = layout_box_size(
        box_tw(
            box_tw(Space::new(), tw!("w-[10px] h-[10px]")),
            tw!("p-[calc(10%+4px)]"),
        ),
        200.0,
        200.0,
    );
    assert!(
        (calc_pad_sz.width - 58.0).abs() <= 1.0 && (calc_pad_sz.height - 58.0).abs() <= 1.0,
        "p-[calc(10%+4px)] in 200px parent around 10x10 must be 58x58, got {:?}",
        calc_pad_sz
    );

    // 8. `w-[calc(var(--card-w)+24px)]` via `theme_provider(default_table())` resolves 144+24 = 168px.
    let table = h2_design_tokens::default_table();
    let calc_var_sz = layout_box_size(
        theme_provider(
            table,
            box_tw(Space::new(), tw!("w-[calc(var(--card-w)+24px)] h-[20px]")),
        ),
        400.0,
        200.0,
    );
    assert!(
        (calc_var_sz.width - 168.0).abs() <= 1.0,
        "w-[calc(var(--card-w)+24px)] must be 168px, got {:?}",
        calc_var_sz
    );

    // 9. `IssRuntime::consume_computed` dispatches `overflow_clip_margin`.
    let clip_computed = tw!("overflow-clip [overflow-clip-margin:12px]")
        .as_style_ref()
        .compute_default();
    let rt = crate::runtime::IssRuntime::consume_computed(&clip_computed);
    assert!(
        (rt.overflow_clip_margin_px - 12.0).abs() <= 1e-3,
        "IssRuntime must consume overflow_clip_margin=12px, got {}",
        rt.overflow_clip_margin_px
    );
}
