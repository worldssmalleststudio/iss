//! Integration tests for Milestone 20: `theme!()` macro, `tw!()` `.rodata` theme-variable
//! bindings, `IssViewport::with_theme_tokens`, `with_iss_theme`, nested `theme_provider`,
//! and native `.tw(...)` ergonomics.

use std::sync::Arc;

use iced::widget::{button, checkbox, container, text, text_input};
use iced::Element;

#[cfg(feature = "tiny-skia")]
use crate::checkbox_tw;
use crate::{
    box_tw, col_tw, palette, text_tw, theme_provider, with_iss_theme, IssColor, IssTheme,
    IssViewport, TwExt, TwStyle,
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
    assert_eq!(r_light.authored_border_radius().as_authored_raw(), [12.0; 4]);
    assert_eq!(
        r_light
            .resolve_with_states(800.0, false, iss_core::VariantKey::HOVER)
            .bg(),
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
    assert_eq!(
        resolved.as_style_ref().authored_border_radius(),
        crate::AuthoredCorners::from_px([14.0; 4])
    );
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

#[test]
fn native_text_input_and_checkbox_tw_resolve_live_caret_and_theme_tokens() {
    let cobalt = Arc::new(
        IssTheme::new()
            .color("surface", IssColor::hex(0x0F172A))
            .color("primary", IssColor::hex(0x38BDF8))
            .color("accent", IssColor::hex(0xF43F5E))
            .color("border", IssColor::hex(0x1E3A5F))
            .color("fg", IssColor::hex(0xF8FAFC)),
    );
    let amber = Arc::new(
        IssTheme::new()
            .color("surface", IssColor::hex(0x1C1917))
            .color("primary", IssColor::hex(0xF59E0B))
            .color("accent", IssColor::hex(0x22C55E))
            .color("border", IssColor::hex(0x78350F))
            .color("fg", IssColor::hex(0xFEF3C7)),
    );

    // Verify `caret-(--color-accent)` + `bg-(--color-surface)` + `accent-(--color-primary)`
    // resolve dynamically via `resolve_cascaded_style` inside `with_iss_theme`.
    let input_tw_style = tw!(
        "w-[160px] h-[32px] px-2 bg-(--color-surface) border border-(--color-border) \
         text-(--color-fg) caret-(--color-accent)"
    );
    assert!(input_tw_style.has_theme_tokens());

    let resolve_input_snap = |theme: &Arc<IssTheme>| {
        with_iss_theme(Arc::clone(theme), || {
            let owned = input_tw_style.to_style();
            let (ctx, desc_ops, direct_ops) = crate::selector_ctx::snapshot_current_selector_env(
                iss_core::NodeStateFlags::ENABLED,
                &[],
                iss_core::NodeStateFlags::NONE,
                &[],
                false,
            );
            let eff =
                crate::selector_ctx::resolve_cascaded_style(&owned, &ctx, &desc_ops, &direct_ops);
            crate::widgets::InteractiveSnapshot::from_style(&eff.as_style_ref())
                .input_style(iced::widget::text_input::Status::Focused { is_hovered: false })
        })
    };

    let s_cobalt = resolve_input_snap(&cobalt);
    let s_amber = resolve_input_snap(&amber);
    assert_eq!(
        s_cobalt.background,
        iced::Background::Color(crate::to_iced_color(IssColor::hex(0x0F172A)))
    );
    assert_eq!(
        s_amber.background,
        iced::Background::Color(crate::to_iced_color(IssColor::hex(0x1C1917)))
    );
    assert_ne!(
        s_cobalt.selection, s_amber.selection,
        "caret-(--color-accent) selection tint must track the active theme_provider"
    );

    // Build native `TextInput::tw` and `Checkbox::tw` trees under `theme_provider`.
    let _tree: Element<'_, (), iced::Theme, iced::Renderer> = theme_provider(
        cobalt,
        col_tw(
            [
                text_input("Token", "ok")
                    .on_input(|_| ())
                    .tw(input_tw_style),
                checkbox(true)
                    .label("Live accent")
                    .on_toggle(|_| ())
                    .tw(tw!("accent-(--color-primary) border-(--color-border) text-(--color-fg)")),
            ],
            tw!("gap-2"),
        ),
    );
}

#[cfg(feature = "tiny-skia")]
#[test]
fn native_text_input_and_checkbox_tw_render_live_theme_provider_pixels() {
    use iced::advanced::layout::Limits;
    use iced::advanced::renderer as adv_renderer;
    use iced::advanced::widget::Tree;
    use iced::{mouse, Color, Font, Pixels, Point, Rectangle, Size};

    let render_rgba = |mut elem: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer>,
                       w: u32,
                       h: u32|
     -> Vec<u8> {
        let mut renderer = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
        let mut tree = Tree::new(&elem);
        let limits = Limits::new(Size::ZERO, Size::new(w as f32, h as f32));
        let node = elem.as_widget_mut().layout(&mut tree, &renderer, &limits);
        let vp = Rectangle::new(Point::ORIGIN, Size::new(w as f32, h as f32));
        let mut clipboard = iced::advanced::clipboard::Null;
        let mut messages = Vec::new();
        let mut shell = iced::advanced::Shell::new(&mut messages);
        elem.as_widget_mut().update(
            &mut tree,
            &iced::Event::Window(iced::window::Event::RedrawRequested(
                iced::time::Instant::now(),
            )),
            iced::advanced::Layout::new(&node),
            mouse::Cursor::Unavailable,
            &renderer,
            &mut clipboard,
            &mut shell,
            &vp,
        );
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
        pixmap.data().to_vec()
    };

    // `iced_tiny_skia` stores premultiplied BGRA in `tiny_skia::Pixmap`.
    let has_rgb_near = |bgra: &[u8], tr: u8, tg: u8, tb: u8| -> bool {
        bgra.chunks_exact(4).any(|px| {
            let [b, g, r, a] = [px[0], px[1], px[2], px[3]];
            a > 240
                && (r as i16 - tr as i16).abs() <= 4
                && (g as i16 - tg as i16).abs() <= 4
                && (b as i16 - tb as i16).abs() <= 4
        })
    };

    const INPUT_STYLE: TwStyle = tw!(
        "w-[140px] h-[32px] bg-(--color-surface) border border-(--color-border) caret-(--color-accent)"
    );
    const CB_STYLE: TwStyle = tw!("w-[24px] accent-(--color-primary) border-(--color-border)");

    let cobalt = Arc::new(
        IssTheme::new()
            .color("surface", IssColor::hex(0x1E3A8A)) // blue-900 (30, 58, 138)
            .color("primary", IssColor::hex(0x10B981)) // emerald-500 (16, 185, 129)
            .color("accent", IssColor::hex(0xF43F5E))
            .color("border", IssColor::hex(0x38BDF8)),
    );
    let amber = Arc::new(
        IssTheme::new()
            .color("surface", IssColor::hex(0x9A3412)) // orange-800 (154, 52, 18)
            .color("primary", IssColor::hex(0xE11D48)) // rose-600 (225, 29, 72)
            .color("accent", IssColor::hex(0x22C55E))
            .color("border", IssColor::hex(0xF59E0B)),
    );

    // 1. Native `TextInput::tw` resolves `bg-(--color-surface)` live from `theme_provider`.
    let inp_cobalt = render_rgba(
        theme_provider(
            Arc::clone(&cobalt),
            text_input("", "").on_input(|_| ()).tw(INPUT_STYLE),
        ),
        160,
        48,
    );
    let inp_amber = render_rgba(
        theme_provider(
            Arc::clone(&amber),
            text_input("", "").on_input(|_| ()).tw(INPUT_STYLE),
        ),
        160,
        48,
    );
    assert!(
        has_rgb_near(&inp_cobalt, 30, 58, 138),
        "TextInput::tw must render cobalt --color-surface (#1E3A8A)"
    );
    assert!(
        has_rgb_near(&inp_amber, 154, 52, 18),
        "TextInput::tw must render amber --color-surface (#9A3412)"
    );

    // 2. Native `Checkbox::tw` resolves `accent-(--color-primary)` live from `theme_provider`.
    let cb_cobalt = render_rgba(
        theme_provider(
            cobalt,
            checkbox(true).label("").on_toggle(|_| ()).tw(CB_STYLE),
        ),
        48,
        48,
    );
    let cb_amber = render_rgba(
        theme_provider(
            amber,
            checkbox(true).label("").on_toggle(|_| ()).tw(CB_STYLE),
        ),
        48,
        48,
    );
    assert!(
        has_rgb_near(&cb_cobalt, 16, 185, 129),
        "Checkbox::tw must render cobalt --color-primary (#10B981)"
    );
    assert!(
        has_rgb_near(&cb_amber, 225, 29, 72),
        "Checkbox::tw must render amber --color-primary (#E11D48)"
    );

    // 3. `checkbox_tw` and `Checkbox::tw` agree bit-for-bit on default accent (#0ea5e9) and `accent-current`.
    let def_legacy = render_rgba(checkbox_tw("", true, tw!("w-[20px]")).on_toggle(|_| ()).into(), 32, 32);
    let def_tw = render_rgba(checkbox(true).label("").on_toggle(|_| ()).tw(tw!("w-[20px]")), 32, 32);
    assert_eq!(def_legacy, def_tw, "checkbox_tw and Checkbox::tw must render identically on default accent");
    assert!(
        has_rgb_near(&def_tw, 0x0e, 0xa5, 0xe9),
        "default checkbox accent must be #0ea5e9 (sky-500)"
    );

    let cur_legacy = render_rgba(
        checkbox_tw("", true, tw!("w-[20px] text-emerald-500 accent-current"))
            .on_toggle(|_| ())
            .into(),
        32,
        32,
    );
    let cur_tw = render_rgba(
        checkbox(true)
            .label("")
            .on_toggle(|_| ())
            .tw(tw!("w-[20px] text-emerald-500 accent-current")),
        32,
        32,
    );
    assert_eq!(cur_legacy, cur_tw, "checkbox_tw and Checkbox::tw must agree on accent-current");
    assert!(
        has_rgb_near(&cur_tw, 0x00, 0xbc, 0x7d),
        "accent-current must inherit text-emerald-500 (#00bc7d)"
    );
}
