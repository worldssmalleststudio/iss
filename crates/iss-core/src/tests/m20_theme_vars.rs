//! Unit tests for Milestone 20: Tailwind CSS v4 `@theme` / `IssTheme` token registry,
//! `(--var)`, `(--var)/alpha`, `[var(--var)]`, `[var(--var, fallback)]`, typed builders,
//! stacked variants, `mix()`, and CSS emission.

use crate::palette;
use crate::style::{
    AccentColor, CaretColor, DecorationColor, FontFamily, IssLength, IssStyle, IssThemeMode,
    LetterSpacing, LineHeight, NodeStateFlags, OutlineColor, PseudoElement, ScrollbarColorPart,
    SelectorEvalContext, ShadowColor, SvgPaint, VariantKey, ViewportResolveCtx,
};
use crate::{parse_classes, IssColor, IssTheme};

#[test]
fn iss_theme_all_v4_namespaces_from_css_vars_merge_and_emit() {
    let base = IssTheme::from_css_vars(
        r#"
        /* Tailwind CSS v4 @theme block */
        @theme {
            --color-primary: #38bdf8;
            --color-surface: oklch(20.8% 0.042 265.755);
            --spacing: 4px;
            --spacing-card: 1rem;
            --radius-card: 16px;
            --font-display: "Inter", sans-serif;
            --text-title: 1.5rem;
            --shadow-card: 0 4px 12px rgba(0, 0, 0, 0.25);
            --ease-fluid: cubic-bezier(0.3, 0, 0, 1);
            --breakpoint-3xl: 120rem;
            --container-sidebar: 18rem;
            --custom-border-w: 2px;
        }
        "#,
    );

    assert_eq!(base.get_color("--color-primary"), Some(IssColor::hex(0x38BDF8)));
    assert!(base.get_color("--color-surface").is_some());
    assert_eq!(base.spacing_base_px(), 4.0);
    assert_eq!(base.get_px("--spacing-card"), Some(16.0));
    assert_eq!(base.get_px("--radius-card"), Some(16.0));
    assert_eq!(base.get_font("--font-display"), Some("\"Inter\", sans-serif"));
    assert_eq!(base.get_px("--text-title"), Some(24.0));
    assert!(base.get_shadow("--shadow-card").is_some());
    assert_eq!(base.get_ease("--ease-fluid"), Some([0.3, 0.0, 0.0, 1.0]));
    assert_eq!(base.breakpoint_px("3xl"), Some(1920.0));
    assert_eq!(base.container_breakpoint_px("sidebar"), Some(288.0));
    assert_eq!(base.get_px("--custom-border-w"), Some(2.0));

    // Inheritance via `.merge(&child)`
    let child = IssTheme::new()
        .color("primary", palette::AMBER_400)
        .spacing_base(8.0)
        .radius("card", 20.0)
        .ease("snappy", [0.2, 0.8, 0.2, 1.0])
        .var("--custom-accent", palette::EMERALD_500);

    let merged = base.merge(&child);
    assert_eq!(merged.get_color("--color-primary"), Some(palette::AMBER_400));
    assert_eq!(merged.spacing_base_px(), 8.0);
    assert_eq!(merged.get_px("--spacing-card"), Some(16.0));
    assert_eq!(merged.get_px("--radius-card"), Some(20.0));
    assert_eq!(merged.get_ease("--ease-snappy"), Some([0.2, 0.8, 0.2, 1.0]));
    assert_eq!(merged.get_color("--custom-accent"), Some(palette::EMERALD_500));

    let css = merged.to_css_vars();
    assert!(css.contains("--color-primary: #ffba00"), "css: {css}");
    assert!(css.contains("--radius-card: 20px"), "css: {css}");
    assert!(css.contains("--ease-fluid: cubic-bezier(0.3, 0, 0, 1)"), "css: {css}");
}

#[test]
fn theme_var_color_utilities_alpha_and_fallback_resolve_cleanly() {
    let theme = IssTheme::new()
        .color("primary", IssColor::hex(0x38BDF8))
        .color("fg", IssColor::hex(0xF8FAFC))
        .color("border", IssColor::hex(0x334155))
        .color("ring", IssColor::hex(0x6366F1))
        .color("accent", IssColor::hex(0xF59E0B))
        .color("a", IssColor::hex(0x0EA5E9))
        .color("b", IssColor::hex(0x22C55E))
        .color("c", IssColor::hex(0xA855F7))
        .color("glow", IssColor::hex(0xEC4899))
        .color("icon", IssColor::hex(0x14B8A6))
        .color("thumb", IssColor::hex(0x475569))
        .color("track", IssColor::hex(0x0F172A));

    let s = parse_classes(
        "bg-(--color-primary)/25 text-(--color-fg) border border-(--color-border) \
         border-t-(--color-accent) outline-(--color-ring) ring-(--color-ring) \
         inset-ring-(--color-ring) decoration-(--color-accent) \
         bg-linear-to-r from-(--color-a) via-(--color-b) to-(--color-c) \
         shadow-lg shadow-(--color-glow)/40 inset-shadow-sm inset-shadow-(--color-glow)/30 \
         text-shadow-sm text-shadow-(--color-glow)/50 drop-shadow-md drop-shadow-(--color-glow)/50 \
         fill-(--color-icon) stroke-(--color-icon) accent-(--color-primary) caret-(--color-primary) \
         scrollbar-thumb-(--color-thumb) scrollbar-track-(--color-track)",
    )
    .expect("all theme var color utilities must parse");
    assert!(s.has_theme_tokens());

    let r = s.resolve_theme(&theme);
    let rr = r.as_style_ref();
    let rc = r.compute_default();
    assert!(!rr.has_theme_tokens());
    assert_eq!(rr.bg(), Some(IssColor::hex(0x38BDF8).with_opacity(0.25)));
    assert_eq!(rr.text_color(), Some(IssColor::hex(0xF8FAFC)));
    assert_eq!(rr.border_color(), Some(IssColor::hex(0x334155)));
    assert_eq!(rc.surface.border_colors.top, IssColor::hex(0xF59E0B));
    assert_eq!(rr.outline_color(), Some(OutlineColor::Color(IssColor::hex(0x6366F1))));
    assert_eq!(rr.ring_color(), Some(IssColor::hex(0x6366F1)));
    assert_eq!(
        rr.get_inset_ring_color(),
        Some(ShadowColor::Color(IssColor::hex(0x6366F1)))
    );
    assert_eq!(
        rr.decoration_color(),
        Some(DecorationColor::Color(IssColor::hex(0xF59E0B)))
    );
    match &rc.surface.background_layers.iter().next().expect("gradient layer").source {
        crate::values::PaintImage::Gradient(g) => {
            let colors: Vec<IssColor> = g.stops.iter().map(|st| st.color).collect();
            assert_eq!(
                colors,
                vec![
                    IssColor::hex(0x0EA5E9),
                    IssColor::hex(0x22C55E),
                    IssColor::hex(0xA855F7),
                ]
            );
        }
        other => panic!("expected gradient, got {other:?}"),
    }
    assert!(rc.surface.box_shadows.iter().any(|sh| !sh.inset && sh.color == IssColor::hex(0xEC4899).with_opacity(0.40)));
    assert!(rc.surface.box_shadows.iter().any(|sh| sh.inset && sh.color == IssColor::hex(0xEC4899).with_opacity(0.30)));
    assert!(rc.text.reset.as_ref().unwrap().text_shadows.iter().any(|sh| sh.color == IssColor::hex(0xEC4899).with_opacity(0.50)));
    assert!(rc.effects.as_ref().unwrap().filters.iter().any(|op| matches!(op, crate::values::FilterOp::DropShadow(ds) if ds.color == IssColor::hex(0xEC4899).with_opacity(0.50))));
    assert_eq!(rr.svg_fill(), Some(SvgPaint::Color(IssColor::hex(0x14B8A6))));
    assert_eq!(rr.svg_stroke(), Some(SvgPaint::Color(IssColor::hex(0x14B8A6))));
    assert_eq!(rr.accent_color(), Some(AccentColor::Color(IssColor::hex(0x38BDF8))));
    assert_eq!(rr.caret_color(), Some(CaretColor::Color(IssColor::hex(0x38BDF8))));
    assert_eq!(
        rc.interaction.scrollbar_color,
        crate::values::ResolvedScrollbarColors::Custom {
            thumb: IssColor::hex(0x475569),
            track: IssColor::hex(0x0F172A),
        }
    );

    // Fallback syntax `[var(--missing, #22c55e)]` works even with an empty theme.
    let fb = parse_classes("bg-[var(--surface,#18181b)] p-[var(--pad,16px)] border-[var(--border-w,2px)]")
        .expect("var with fallback");
    let fb_resolved = fb.resolve_theme(&IssTheme::new());
    let fbr = fb_resolved.as_style_ref();
    assert_eq!(fbr.bg(), Some(IssColor::hex(0x18181B)));
    assert_eq!(fbr.resolved_padding(), [16.0, 16.0, 16.0, 16.0]);
    assert_eq!(fbr.resolved_border_widths(), [2.0, 2.0, 2.0, 2.0]);
}

#[test]
fn theme_var_spacing_sizing_radii_typography_and_variants() {
    let theme = IssTheme::new()
        .color("surface", IssColor::hex(0xFFFFFF))
        .color("surface-dark", IssColor::hex(0x09090B))
        .color("primary", IssColor::hex(0x38BDF8))
        .spacing("card", 20.0)
        .spacing("lg", 32.0)
        .spacing("sidebar", 240.0)
        .radius("card", 14.0)
        .font("display", "Liberation Serif")
        .text_size("title", 22.0)
        .var("--leading-body", "1.5")
        .var("--tracking-tight", "-0.025em");

    let s = parse_classes(
        "p-(--spacing-card) w-(--spacing-sidebar) rounded-(--radius-card) \
         font-(--font-display) text-[length:var(--text-title)] \
         leading-(--leading-body) tracking-(--tracking-tight) \
         bg-(--color-surface) dark:bg-(--color-surface-dark) \
         hover:bg-(--color-primary)/80 @md:p-(--spacing-lg)",
    )
    .expect("theme vars + variants");

    let themed = s.resolve_theme(&theme);
    let tr = themed.as_style_ref();
    assert_eq!(tr.resolved_padding(), [20.0; 4]);
    assert_eq!(tr.width(), Some(IssLength::Px(240.0)));
    assert_eq!(tr.authored_border_radius().as_authored_raw(), [14.0; 4]);
    assert_eq!(tr.font_family_custom(), Some("Liberation Serif"));
    assert_eq!(tr.font_size(), Some(22.0));
    assert_eq!(tr.line_height(), Some(LineHeight::Relative(1.5)));
    assert_eq!(tr.letter_spacing(), Some(LetterSpacing::Em(-0.025)));
    assert_eq!(tr.bg(), Some(IssColor::hex(0xFFFFFF)));

    // Stacked dark + hover + @md container query resolution
    let dark_hover = themed.resolve_with_states(800.0, true, VariantKey::HOVER);
    assert_eq!(
        dark_hover.as_style_ref().bg(),
        Some(IssColor::hex(0x38BDF8).with_opacity(0.8))
    );
    let dark_only = themed.resolve(800.0, true);
    assert_eq!(dark_only.as_style_ref().bg(), Some(IssColor::hex(0x09090B)));

    let cq_ctx = SelectorEvalContext::new().with_container_width(480.0);
    let cq_res = themed.resolve_with_selector_ctx(&cq_ctx);
    assert_eq!(cq_res.as_style_ref().resolved_padding(), [32.0; 4]);

    // Font family keyword mapping (`font-(--font-mono)` -> `FontFamily::Mono`)
    let mono_theme = IssTheme::new().font("mono", "monospace");
    let mf = parse_classes("font-(--font-mono)").unwrap().resolve_theme(&mono_theme);
    assert_eq!(mf.as_style_ref().font_family(), Some(FontFamily::Mono));
}

#[test]
fn typed_builders_mix_and_css_emission_parity() {
    let parsed = parse_classes(
        "p-(--spacing-card) gap-(--spacing-gap) rounded-(--radius-card) \
         bg-(--color-primary)/25 text-(--color-fg) border border-(--color-border) \
         bg-linear-to-r from-(--color-a) to-(--color-b) \
         dark:bg-(--color-surface-dark) bg-[var(--missing,#22c55e)]",
    )
    .unwrap();

    let typed = IssStyle::new()
        .p_var("--spacing-card")
        .gap_var("--spacing-gap")
        .rounded_var("--radius-card")
        .bg_var_alpha("--color-primary", 0.25)
        .text_color_var("--color-fg")
        .border()
        .border_color_var("--color-border")
        .bg_linear_to_r()
        .from_var("--color-a")
        .to_var("--color-b")
        .dark(|s| s.bg_var("--color-surface-dark"))
        .bg_var_or("--missing", "#22c55e");

    assert_eq!(parsed, typed);

    // `mix()` preserves theme bindings across both operands
    let mixed = IssStyle::new()
        .p_var("--spacing-card")
        .mix(IssStyle::new().bg_var("--color-surface"));
    assert!(mixed.has_theme_tokens());
    assert!(mixed.rule_count() >= 2);

    // CSS emission emits real `var(--...)` and `color-mix(in oklab, ...)`
    let inline_css = parsed.to_inline_css();
    assert!(inline_css.contains("padding: var(--spacing-card)"), "{inline_css}");
    assert!(inline_css.contains("gap: var(--spacing-gap)"), "{inline_css}");
    assert!(inline_css.contains("border-radius: var(--radius-card)"), "{inline_css}");
    // Later `bg-[var(--missing,#22c55e)]` overrides earlier `bg-(--color-primary)/25` cleanly
    assert!(!inline_css.contains("var(--color-primary)"), "{inline_css}");
    assert!(inline_css.contains("background-color: var(--missing, #22c55e)"), "{inline_css}");
    let alpha_css = parse_classes("bg-(--color-primary)/25").unwrap().to_inline_css();
    assert!(
        alpha_css.contains("background-color: color-mix(in oklab, var(--color-primary) 25%, transparent)"),
        "{alpha_css}"
    );
    assert!(
        inline_css.contains("linear-gradient(to right in oklab, var(--color-a), var(--color-b))"),
        "{inline_css}"
    );
    assert!(inline_css.contains("border-color: var(--color-border)"), "{inline_css}");

    let rules = parsed
        .to_css_rules_with_theme_mode(".card", IssThemeMode::DATA_THEME_DARK)
        .join("\n");
    assert!(rules.contains("background-color: var(--color-surface-dark)"), "{rules}");
    assert!(rules.contains(r#"[data-theme="dark"]"#), "{rules}");

    // Strict validation rejects invalid CSS variable tokens
    assert!(parse_classes("bg-(not-a-var)").is_err());
    assert!(parse_classes("bg-(--color-primary)/banana").is_err());
    assert!(parse_classes("banana-(--color-primary)").is_err());
    // Unbalanced / compound var() expressions must not be misparsed as a single var()
    assert!(parse_classes("bg-[var(--a)+var(--b)]").is_err());
}

#[test]
fn m20_opt_nested_var_fallbacks_underscore_spaces_and_var_aliases() {
    // Nested var(--a, var(--b, fallback)) + Tailwind underscore-as-space syntax in brackets
    let s = parse_classes(
        "bg-[var(--color-x,_#22c55e)] \
         p-[var(--pad,_16px)] \
         text-[var(--a,_var(--b,_#ef4444))] \
         border-[var(--bw,_var(--bw2,_3px))]",
    )
    .unwrap();

    // 1. Neither --a nor --b defined -> terminal literal fallbacks win
    let empty = IssTheme::new();
    let r_empty = s.resolve_theme(&empty);
    assert_eq!(r_empty.as_style_ref().bg(), Some(IssColor::hex(0x22C55E)));
    assert_eq!(r_empty.as_style_ref().pad_top(), Some(16.0));
    assert_eq!(r_empty.as_style_ref().text_color(), Some(IssColor::hex(0xEF4444)));
    assert_eq!(r_empty.as_style_ref().uniform_border_width(), Some(3.0));

    // 2. --b defined -> second level of nested var() wins!
    let with_b = IssTheme::new()
        .var("--b", IssColor::hex(0x38BDF8))
        .var("--bw2", 5.0);
    let r_b = s.resolve_theme(&with_b);
    assert_eq!(r_b.as_style_ref().text_color(), Some(IssColor::hex(0x38BDF8)));
    assert_eq!(r_b.as_style_ref().uniform_border_width(), Some(5.0));

    // 3. --a defined -> first level wins over --b
    let with_a = with_b.clone().var("--a", IssColor::hex(0xA855F7));
    let r_a = s.resolve_theme(&with_a);
    assert_eq!(r_a.as_style_ref().text_color(), Some(IssColor::hex(0xA855F7)));

    // 4. CSS custom property aliasing (`--color-accent: var(--color-primary)`) + cycle guard
    let aliased = IssTheme::from_css_vars(
        r#"@theme {
            --color-primary: #0ea5e9;
            --color-accent: var(--color-primary);
            --cycle-a: var(--cycle-b);
            --cycle-b: var(--cycle-a);
        }"#,
    );
    let alias_s = parse_classes("bg-(--color-accent) text-[var(--cycle-a,#f59e0b)]").unwrap();
    let alias_r = alias_s.resolve_theme(&aliased);
    assert_eq!(alias_r.as_style_ref().bg(), Some(IssColor::hex(0x0EA5E9)));
    // Cycle terminates cleanly and falls back to caller's fallback literal!
    assert_eq!(alias_r.as_style_ref().text_color(), Some(IssColor::hex(0xF59E0B)));
}

#[test]
fn m20_opt_semitransparent_color_mix_alpha_multiplication() {
    // W3C CSS Color 5: color-mix(in oklab, rgba(56, 189, 248, 0.8) 25%, transparent)
    // multiplies alpha: 0.8 * 0.25 = 0.20 (51/255).
    // And #38bdf880 (alpha 128/255 = 0.502) * 0.25 = 32/255!
    let t = IssTheme::from_css_vars(
        r#"@theme {
            --color-semi-rgba: rgba(56, 189, 248, 0.8);
            --color-semi-hex: #38bdf880;
        }"#,
    );
    let s = parse_classes("bg-(--color-semi-rgba)/25 text-(--color-semi-hex)/25").unwrap();
    let r = s.resolve_theme(&t);
    assert_eq!(r.as_style_ref().bg(), Some(IssColor::rgba(56, 189, 248, 51)));
    assert_eq!(r.as_style_ref().text_color(), Some(IssColor::rgba(56, 189, 248, 32)));
}

#[test]
fn m20_opt_nested_theme_stack_stacked_variants_gradient_via_none_and_mix() {
    // 3-level nested theme inheritance: outer -> mid -> inner
    let outer = IssTheme::new()
        .color("surface", IssColor::hex(0x0F172A))
        .color("surface-dark", IssColor::hex(0x020617))
        .color("primary", IssColor::hex(0x38BDF8))
        .color("accent", IssColor::hex(0x22C55E))
        .color("a", IssColor::hex(0x0EA5E9))
        .color("b", IssColor::hex(0x6366F1))
        .color("c", IssColor::hex(0xEC4899))
        .radius("card", 14.0)
        .spacing("lg", 24.0);
    let mid = IssTheme::new().color("border", IssColor::hex(0x334155));
    let inner = IssTheme::new().color("primary", IssColor::hex(0xF59E0B));

    // Stacked with ALL Core Concepts variants: dark:, hover:, group-hover:, @md:, before:
    let stacked = parse_classes(
        "bg-(--color-surface) dark:bg-(--color-surface-dark) \
         hover:bg-(--color-primary)/80 group-hover:text-(--color-accent) \
         @md:p-(--spacing-lg) before:bg-(--color-accent) \
         border border-(--color-border) rounded-(--radius-card)",
    )
    .unwrap();
    let themed = stacked.resolve_theme_with_stack(&[&outer, &mid, &inner]);
    assert!(!themed.has_theme_tokens());
    assert_eq!(themed.as_style_ref().bg(), Some(IssColor::hex(0x0F172A)));
    assert_eq!(themed.as_style_ref().border_color(), Some(IssColor::hex(0x334155)));
    assert_eq!(themed.as_style_ref().authored_border_radius(), crate::AuthoredCorners::from_px([14.0; 4]));

    // Evaluate dark + hover + group-hover + @md (450px >= 448px)
    let ctx = SelectorEvalContext::default()
        .with_dark(true)
        .with_self_states(NodeStateFlags::HOVER)
        .with_group_states(NodeStateFlags::HOVER)
        .with_container_width(450.0);
    let eval = themed.as_style_ref().resolve_with_selector_ctx(&ctx);
    // hover:bg-(--color-primary)/80 uses inner override (#F59E0B @ 80% = alpha 204), beating dark:
    assert_eq!(eval.as_style_ref().bg(), Some(IssColor::hex(0xF59E0B).with_opacity(0.8)));
    assert_eq!(eval.as_style_ref().text_color(), Some(IssColor::hex(0x22C55E)));
    assert_eq!(eval.as_style_ref().pad_top(), Some(24.0));

    // Pseudo-element `before:bg-(--color-accent)` resolves cleanly
    let before = themed
        .as_style_ref()
        .resolve_pseudo_style(PseudoElement::Before, &ctx)
        .expect("before pseudo style present");
    assert_eq!(before.as_style_ref().bg(), Some(IssColor::hex(0x22C55E)));

    // Gradient alpha modifiers (`from-(--a)/60 via-(--b)/50 to-(--c)/80`) + `via-none` reset!
    let grad = parse_classes("bg-linear-to-r from-(--color-a)/60 via-(--color-b)/50 to-(--color-c)/80").unwrap();
    let grad_typed = IssStyle::new()
        .bg_linear_to_r()
        .from_var_alpha("--color-a", 0.6)
        .via_var_alpha("--color-b", 0.5)
        .to_var_alpha("--color-c", 0.8);
    assert_eq!(grad, grad_typed);
    let grad_r = grad.resolve_theme(&outer);
    let grad_stops = |spec: &IssStyle| -> Vec<IssColor> {
        match &spec.compute_default().surface.background_layers.iter().next().unwrap().source {
            crate::values::PaintImage::Gradient(g) => g.stops.iter().map(|st| st.color).collect(),
            other => panic!("expected gradient, got {other:?}"),
        }
    };
    assert_eq!(
        grad_stops(&grad_r),
        vec![
            IssColor::hex(0x0EA5E9).with_opacity(0.6),
            IssColor::hex(0x6366F1).with_opacity(0.5),
            IssColor::hex(0xEC4899).with_opacity(0.8),
        ]
    );

    // 1. Same-class `via-(--color-b) via-none` clears `via` cleanly
    let grad_reset_same = parse_classes("bg-linear-to-r from-(--color-a) via-(--color-b) via-none to-(--color-c)").unwrap();
    let gr1 = grad_reset_same.resolve_theme(&outer);
    assert_eq!(grad_stops(&gr1), vec![IssColor::hex(0x0EA5E9), IssColor::hex(0xEC4899)]);

    // 2. `.mix(parse_classes("via-none"))` clears earlier `via-(--color-b)` cleanly
    let grad_reset_mix = grad.clone().mix(parse_classes("via-none").unwrap());
    let gr2 = grad_reset_mix.resolve_theme(&outer);
    assert_eq!(
        grad_stops(&gr2),
        vec![
            IssColor::hex(0x0EA5E9).with_opacity(0.6),
            IssColor::hex(0xEC4899).with_opacity(0.8),
        ]
    );

    // 3. Typed `.via_var("--color-b").via_none()` clears earlier `via_var` cleanly
    let grad_reset_typed = IssStyle::new()
        .bg_linear_to_r()
        .from_var("--color-a")
        .via_var("--color-b")
        .via_none()
        .to_var("--color-c");
    let gr3 = grad_reset_typed.resolve_theme(&outer);
    assert_eq!(grad_stops(&gr3), vec![IssColor::hex(0x0EA5E9), IssColor::hex(0xEC4899)]);

    // 4. `dark:via-none` clears `via-(--color-b)` in dark mode via fused `resolve_theme_and_viewport`
    let grad_dark_reset = parse_classes("bg-linear-to-r from-(--color-a) via-(--color-b) dark:via-none to-(--color-c)").unwrap();
    let vp_dark = ViewportResolveCtx { width: 800.0, is_dark: true, ..ViewportResolveCtx::default() };
    let gr4 = grad_dark_reset.as_style_ref().resolve_theme_and_viewport(&[&outer], &vp_dark);
    assert_eq!(grad_stops(&gr4), vec![IssColor::hex(0x0EA5E9), IssColor::hex(0xEC4899)]);

    // 5. Concrete utility overriding earlier theme binding in same class list & `mix()`
    let override_same = parse_classes("bg-(--color-surface) bg-sky-500").unwrap().resolve_theme(&outer);
    assert_eq!(override_same.as_style_ref().bg(), Some(palette::SKY_500));
    let override_mix = parse_classes("bg-(--color-surface)").unwrap()
        .mix(parse_classes("bg-sky-500").unwrap())
        .resolve_theme(&outer);
    assert_eq!(override_mix.as_style_ref().bg(), Some(palette::SKY_500));

    // 6. Fused `resolve_theme_and_viewport` matches two-step `resolve_theme_stack().resolve_viewport()` identically!
    let vp_ctx = ViewportResolveCtx { width: 800.0, is_dark: true, ..ViewportResolveCtx::default() };
    let fused = stacked.as_style_ref().resolve_theme_and_viewport(&[&outer, &mid, &inner], &vp_ctx);
    let two_step = stacked.resolve_theme_with_stack(&[&outer, &mid, &inner]).resolve_viewport(&vp_ctx);
    assert_eq!(fused, two_step);
}
