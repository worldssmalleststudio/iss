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
