//! Integration tests for Milestone 20: `theme!()` macro, `tw!()` `.rodata` theme-variable
//! bindings, `IssViewport::with_theme_tokens`, `with_iss_theme`, nested `theme_provider`,
//! and native `.tw(...)` ergonomics.

use std::sync::Arc;

use iced::widget::{button, container, text};
use iced::Element;

use crate::{
    box_tw, col_tw, palette, text_tw, theme_provider, tw, with_iss_theme, IssColor,
    IssTheme, IssViewport, TwExt, TwStyle,
};

#[test]
fn theme_macro_supports_css_and_rust_syntax() {
    let from_css = theme!(r#"@theme { --color-primary: #38bdf8; --radius-card: 16px; }"#);
    assert_eq!(from_css.get_color("--color-primary"), Some(IssColor::hex(0x38BDF8)));
    assert_eq!(from_css.get_px("--radius-card"), Some(16.0));

    let from_rust = theme! {
        color "primary" => palette::SKY_400,
        spacing_base => 4.0,
        spacing "card" => 16.0,
        radius "card" => 12.0,
        font "display" => "Inter",
        text "title" => 20.0,
        shadow "card" => "0 4px 12px rgba(0, 0, 0, 0.25)",
        ease "fluid" => [0.3, 0.0, 0.0, 1.0],
        breakpoint "3xl" => 1920.0,
        container "sidebar" => 260.0,
        "--custom-tint" => palette::AMBER_400,
    };
    assert_eq!(from_rust.get_color("--color-primary"), Some(palette::SKY_400));
    assert_eq!(from_rust.get_px("--spacing-card"), Some(16.0));
    assert_eq!(from_rust.get_px("--radius-card"), Some(12.0));
    assert_eq!(from_rust.get_font("--font-display"), Some("Inter"));
    assert_eq!(from_rust.get_px("--text-title"), Some(20.0));
    assert!(from_rust.get_shadow("--shadow-card").is_some());
    assert_eq!(from_rust.get_ease("--ease-fluid"), Some([0.3, 0.0, 0.0, 1.0]));
    assert_eq!(from_rust.breakpoint_px("3xl"), Some(1920.0));
    assert_eq!(from_rust.container_breakpoint_px("sidebar"), Some(260.0));
    assert_eq!(from_rust.get_color("--custom-tint"), Some(palette::AMBER_400));
}

#[test]
fn tw_macro_compiles_theme_tokens_into_rodata_and_resolves_via_viewport() {
    const CARD: TwStyle = tw!(
        "p-(--spacing-card) rounded-(--radius-card) bg-(--color-surface) \
         dark:bg-(--color-surface-dark) border border-(--color-border) \
         hover:bg-(--color-primary)/25"
    );
    assert_eq!(core::mem::size_of::<TwStyle>(), 8);
    assert!(CARD.has_theme_tokens());

    let t = Arc::new(
        IssTheme::new()
            .color("surface", IssColor::hex(0x0F172A))
            .color("surface-dark", IssColor::hex(0x020617))
            .color("primary", IssColor::hex(0x38BDF8))
            .color("border", IssColor::hex(0x1E3A5F))
            .spacing("card", 16.0)
            .radius("card", 12.0),
    );
    let vp_light = IssViewport::light(800.0).with_theme_tokens(Arc::clone(&t));
    let vp_dark = IssViewport::dark(800.0).with_theme_tokens(t);

    let r_light = vp_light.tw(CARD);
    assert!(!r_light.has_theme_tokens());
    assert_eq!(r_light.bg(), Some(IssColor::hex(0x0F172A)));
    assert_eq!(r_light.resolved_padding(), [16.0; 4]);
    assert_eq!(r_light.resolved_border_radius(), [12.0; 4]);
    assert_eq!(
        r_light.hover_state().bg,
        Some(IssColor::hex(0x38BDF8).with_opacity(0.25))
    );

    let r_dark = vp_dark.tw(CARD);
    assert_eq!(r_dark.bg(), Some(IssColor::hex(0x020617)));
}

#[test]
fn theme_provider_and_with_iss_theme_build_widgets_cleanly() {
    let cobalt = Arc::new(
        IssTheme::new()
            .color("surface", IssColor::hex(0x0F172A))
            .color("primary", IssColor::hex(0x38BDF8))
            .color("fg", IssColor::hex(0xF8FAFC))
            .spacing("card", 12.0),
    );
    let amber = Arc::new(
        IssTheme::new()
            .color("surface", IssColor::hex(0x1C1917))
            .color("primary", IssColor::hex(0xF59E0B)),
    );

    let card = || -> Element<'_, (), iced::Theme, iced::Renderer> {
        col_tw(
            [
                text("Themed").tw(tw!("text-sm font-bold text-(--color-fg)")),
                button(text("Action").tw(tw!("text-xs text-(--color-fg)")))
                    .on_press(())
                    .tw(tw!("px-3 py-1.5 rounded-lg bg-(--color-primary)/25")),
                container(text_tw("Nested", tw!("text-xs text-(--color-fg)")))
                    .tw(tw!("p-(--spacing-card) bg-(--color-surface) rounded-xl")),
            ],
            tw!("p-(--spacing-card) bg-(--color-surface)"),
        )
    };

    let _scoped: Element<'_, (), iced::Theme, iced::Renderer> = theme_provider(
        Arc::clone(&cobalt),
        col_tw([card(), theme_provider(amber, card())], tw!("gap-3")),
    );

    let _eager: Element<'_, (), iced::Theme, iced::Renderer> = with_iss_theme(cobalt, || {
        box_tw(
            text_tw("Eager", tw!("text-(--color-fg)")),
            tw!("p-(--spacing-card) bg-(--color-surface)"),
        )
    });
}

#[test]
fn m20_opt_multilevel_theme_provider_nested_var_and_stacked_variants() {
    let outer = Arc::new(
        IssTheme::new()
            .color("surface", IssColor::hex(0x0F172A))
            .color("surface-dark", IssColor::hex(0x020617))
            .color("primary", IssColor::hex(0x38BDF8))
            .color("accent", IssColor::hex(0x22C55E))
            .radius("card", 14.0),
    );
    let mid = Arc::new(IssTheme::new().color("border", IssColor::hex(0x334155)));
    let inner = Arc::new(IssTheme::new().color("primary", IssColor::hex(0xF59E0B)));

    // 3-level nested `with_iss_theme` verifies live inheritance stack (outer -> mid -> inner)
    let resolved = with_iss_theme(Arc::clone(&outer), || {
        with_iss_theme(Arc::clone(&mid), || {
            with_iss_theme(Arc::clone(&inner), || {
                crate::theme_scope::resolve_with_active_theme(
                    &tw!(
                        "bg-(--color-surface) border border-(--color-border) \
                         text-(--color-primary) rounded-(--radius-card) \
                         before:bg-(--color-accent) \
                         p-[var(--pad-a,_var(--pad-b,_18px))]"
                    )
                    .to_style(),
                )
            })
        })
    });
    assert_eq!(resolved.as_style_ref().bg(), Some(IssColor::hex(0x0F172A)));
    assert_eq!(resolved.as_style_ref().border_color(), Some(IssColor::hex(0x334155)));
    assert_eq!(resolved.as_style_ref().text_color(), Some(IssColor::hex(0xF59E0B)));
    assert_eq!(resolved.as_style_ref().border_radius(), Some([14.0; 4]));
    assert_eq!(resolved.as_style_ref().pad_top(), Some(18.0));

    // Nested 3-level `theme_provider` widget tree with stacked dark/hover/group-hover/@md/before
    let _tree: Element<'_, (), iced::Theme, iced::Renderer> = theme_provider(
        outer,
        theme_provider(
            mid,
            theme_provider(
                inner,
                col_tw(
                    [
                        text("Nested").tw(tw!(
                            "text-sm text-(--color-primary) group-hover:text-(--color-accent)"
                        )),
                        container(text("Before").tw(tw!("text-xs text-white"))).tw(tw!(
                            "relative pl-3 bg-(--color-surface) dark:bg-(--color-surface-dark) \
                             hover:bg-(--color-primary)/80 @md:p-[var(--pad,_16px)] \
                             before:absolute before:inset-y-0 before:left-0 before:w-1 before:bg-(--color-accent)"
                        )),
                    ],
                    tw!("@container group p-[var(--pad,_12px)] rounded-(--radius-card)"),
                ),
            ),
        ),
    );
}
