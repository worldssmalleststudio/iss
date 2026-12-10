use crate::palette;
use crate::style::{
    ContainerBreakpoint, ContainerType, IssLength, IssStyle, IssThemeMode, NodeStateFlags,
    SelectorEvalContext, ViewportResolveCtx,
};
use crate::{parse_classes, Breakpoint, Display, FlexDirection, GridTemplate};
use super::assert_tw_eq;

#[test]
fn max_width_breakpoints_are_strict_less_than() {
    let cases = [
        ("bg-zinc-900 max-sm:bg-red-500", Breakpoint::SM_PX),
        ("bg-zinc-900 max-md:bg-red-500", Breakpoint::MD_PX),
        ("bg-zinc-900 max-lg:bg-red-500", Breakpoint::LG_PX),
        ("bg-zinc-900 max-xl:bg-red-500", Breakpoint::XL_PX),
        ("bg-zinc-900 max-2xl:bg-red-500", Breakpoint::XXL_PX),
    ];
    for (cls, threshold) in cases {
        let s = parse_classes(cls).unwrap();
        let below = s.as_style_ref().resolve_for_width(threshold - 0.1);
        assert_eq!(below.bg(), Some(palette::RED_500), "{cls} below {threshold}");
        let exact = s.as_style_ref().resolve_for_width(threshold);
        assert_eq!(exact.bg(), Some(palette::ZINC_900), "{cls} at exact {threshold} must NOT match");
    }
}

#[test]
fn max_width_cascade_narrower_wins_and_ranges_work() {
    let s = parse_classes("p-8 max-lg:p-4 max-sm:p-2").unwrap();
    assert_eq!(s.as_style_ref().resolve_for_width(500.0).pad_top(), Some(8.0));
    assert_eq!(s.as_style_ref().resolve_for_width(800.0).pad_top(), Some(16.0));
    assert_eq!(s.as_style_ref().resolve_for_width(1100.0).pad_top(), Some(32.0));

    let range = parse_classes("bg-zinc-900 sm:max-lg:bg-amber-500 md:max-xl:p-6").unwrap();
    assert_eq!(range.as_style_ref().resolve_for_width(639.0).bg(), Some(palette::ZINC_900));
    assert_eq!(range.as_style_ref().resolve_for_width(640.0).bg(), Some(palette::AMBER_500));
    assert_eq!(range.as_style_ref().resolve_for_width(1023.9).bg(), Some(palette::AMBER_500));
    assert_eq!(range.as_style_ref().resolve_for_width(1024.0).bg(), Some(palette::ZINC_900));
    assert_eq!(range.as_style_ref().resolve_for_width(767.0).pad_top(), None);
    assert_eq!(range.as_style_ref().resolve_for_width(768.0).pad_top(), Some(24.0));
    assert_eq!(range.as_style_ref().resolve_for_width(1280.0).pad_top(), None);
}

#[test]
fn arbitrary_viewport_breakpoints_and_unified_cascade() {
    let s = parse_classes("p-1 min-[320px]:p-3 sm:p-6 min-[700px]:p-8 max-[600px]:bg-rose-500 min-[30rem]:m-2 max-[40em]:gap-3").unwrap();
    assert_eq!(s.as_style_ref().resolve_for_width(300.0).pad_top(), Some(4.0));
    assert_eq!(s.as_style_ref().resolve_for_width(320.0).pad_top(), Some(12.0));
    assert_eq!(s.as_style_ref().resolve_for_width(650.0).pad_top(), Some(24.0));
    assert_eq!(s.as_style_ref().resolve_for_width(700.0).pad_top(), Some(32.0));
    assert_eq!(s.as_style_ref().resolve_for_width(599.9).bg(), Some(palette::ROSE_500));
    assert_eq!(s.as_style_ref().resolve_for_width(600.0).bg(), None);
    // 30rem = 480px, 40em = 640px
    assert_eq!(s.as_style_ref().resolve_for_width(479.0).margin_top(), None);
    assert_eq!(s.as_style_ref().resolve_for_width(480.0).margin_top(), Some(8.0));
    assert_eq!(s.as_style_ref().resolve_for_width(639.0).gap_x(), Some(12.0));
    assert_eq!(s.as_style_ref().resolve_for_width(640.0).gap_x(), None);
}

#[test]
fn container_markers_and_conditional_override() {
    let base = parse_classes("@container p-4").unwrap();
    assert_eq!(base.container_type(), ContainerType::InlineSize);
    assert_eq!(base.container_name(), None);
    assert!(base.is_query_container());
    assert!(base.to_inline_css().contains("container-type: inline-size"));

    let named = parse_classes("@container/sidebar p-4").unwrap();
    assert_eq!(named.container_type(), ContainerType::InlineSize);
    assert_eq!(named.container_name(), Some("sidebar"));
    assert!(named.is_query_container());
    let css = named.to_inline_css();
    assert!(css.contains("container-type: inline-size"));
    assert!(css.contains("container-name: sidebar"));

    let normal = parse_classes("@container-normal").unwrap();
    assert_eq!(normal.container_type(), ContainerType::Normal);
    assert!(!normal.is_query_container());
    assert!(normal.to_inline_css().contains("container-type: normal"));

    let cond = parse_classes("@container md:@container-normal").unwrap();
    assert!(cond.as_style_ref().resolve_for_width(640.0).is_query_container());
    let at_md = cond.as_style_ref().resolve_for_width(768.0);
    assert!(!at_md.is_query_container());
    assert_eq!(at_md.container_type(), ContainerType::Normal);
}

#[test]
fn container_query_full_scale_max_arbitrary_named_and_ranges() {
    let scale = [
        ("@3xs", ContainerBreakpoint::THREE_XS_PX),
        ("@2xs", ContainerBreakpoint::TWO_XS_PX),
        ("@xs", ContainerBreakpoint::XS_PX),
        ("@sm", ContainerBreakpoint::SM_PX),
        ("@md", ContainerBreakpoint::MD_PX),
        ("@lg", ContainerBreakpoint::LG_PX),
        ("@xl", ContainerBreakpoint::XL_PX),
        ("@2xl", ContainerBreakpoint::TWO_XL_PX),
        ("@3xl", ContainerBreakpoint::THREE_XL_PX),
        ("@4xl", ContainerBreakpoint::FOUR_XL_PX),
        ("@5xl", ContainerBreakpoint::FIVE_XL_PX),
        ("@6xl", ContainerBreakpoint::SIX_XL_PX),
        ("@7xl", ContainerBreakpoint::SEVEN_XL_PX),
    ];
    for (pfx, px) in scale {
        let min_s = parse_classes(&format!("bg-zinc-900 {pfx}:bg-sky-500")).unwrap();
        let below = SelectorEvalContext::new().with_container_width(px - 0.1);
        let at = SelectorEvalContext::new().with_container_width(px);
        assert_eq!(min_s.as_style_ref().resolve_with_selector_ctx(&below).get_bg(), Some(palette::ZINC_900), "{pfx}");
        assert_eq!(min_s.as_style_ref().resolve_with_selector_ctx(&at).get_bg(), Some(palette::SKY_500), "{pfx}");

        let max_pfx = pfx.replacen('@', "@max-", 1);
        let max_s = parse_classes(&format!("bg-zinc-900 {max_pfx}:bg-rose-500")).unwrap();
        assert_eq!(max_s.as_style_ref().resolve_with_selector_ctx(&below).get_bg(), Some(palette::ROSE_500), "{max_pfx}");
        assert_eq!(max_s.as_style_ref().resolve_with_selector_ctx(&at).get_bg(), Some(palette::ZINC_900), "{max_pfx}");
    }

    // Named + arbitrary + range + stacked dark/hover
    let card = parse_classes(
        "flex-col bg-white @min-[220px]:flex-row @sm/sidebar:grid-cols-2 \
         @xs:@max-lg:border-2 @sm:dark:bg-zinc-800 @sm:hover:bg-sky-500",
    )
    .unwrap();
    let ctx_narrow = SelectorEvalContext::new()
        .with_container_width(180.0)
        .with_named_container("sidebar", 300.0)
        .with_dark(true);
    let r_narrow = card.as_style_ref().resolve_with_selector_ctx(&ctx_narrow);
    assert_eq!(r_narrow.flex_direction(), Some(FlexDirection::Col));
    assert_eq!(r_narrow.grid_template_columns(), None);
    assert_eq!(r_narrow.get_bg(), Some(palette::WHITE));

    let ctx_wide = SelectorEvalContext::new()
        .with_container_width(400.0)
        .with_named_container("sidebar", 400.0)
        .with_dark(true);
    let r_wide = card.as_style_ref().resolve_with_selector_ctx(&ctx_wide);
    assert_eq!(r_wide.flex_direction(), Some(FlexDirection::Row));
    assert_eq!(r_wide.grid_template_columns(), Some(GridTemplate::RepeatEqual(2)));
    assert_eq!(r_wide.resolved_border_widths(), [2.0; 4]);
    assert_eq!(r_wide.get_bg(), Some(palette::ZINC_800));

    let ctx_hover = ctx_wide.with_self_states(NodeStateFlags::HOVER);
    let r_hover = card.as_style_ref().resolve_with_selector_ctx(&ctx_hover);
    assert_eq!(r_hover.get_bg(), Some(palette::SKY_500));
}

#[test]
fn theme_modes_and_css_emission() {
    let s = parse_classes(
        "bg-white dark:bg-zinc-900 sm:p-4 max-md:p-2 @sm/sidebar:gap-4 @max-xs:hidden",
    )
    .unwrap();
    assert!(s.has_unresolved_dark());

    // System mode resolves `dark:` eagerly.
    let sys_ctx = ViewportResolveCtx {
        width: 500.0,
        is_dark: true,
        theme_mode: IssThemeMode::System,
        ..ViewportResolveCtx::default()
    };
    let r_sys = s.as_style_ref().resolve_viewport(&sys_ctx);
    assert_eq!(r_sys.bg(), Some(palette::ZINC_900));
    assert_eq!(r_sys.pad_top(), Some(8.0));
    assert!(!r_sys.has_unresolved_dark());

    // Class & DataAttribute modes preserve `dark:` for scoped subtrees while resolving viewport bps.
    let cls_ctx = ViewportResolveCtx {
        width: 500.0,
        is_dark: true,
        theme_mode: IssThemeMode::Class,
        ..ViewportResolveCtx::default()
    };
    let r_cls = s.as_style_ref().resolve_viewport(&cls_ctx);
    assert_eq!(r_cls.bg(), Some(palette::WHITE));
    assert_eq!(r_cls.pad_top(), Some(8.0));
    assert!(r_cls.has_unresolved_dark());

    // CSS rule emission across all 3 theme modes + @media + @container.
    let sys_rules = s.to_css_rules_with_theme_mode(".c0", IssThemeMode::System).join("\n");
    assert!(sys_rules.contains("@media (width >= 640px)"));
    assert!(sys_rules.contains("@media (width < 768px)"));
    assert!(sys_rules.contains("@media (prefers-color-scheme: dark)"));
    assert!(sys_rules.contains("@container sidebar (width >= 384px)"));
    assert!(sys_rules.contains("@container (width < 320px)"));

    let cls_rules = s.to_css_rules_with_theme_mode(".c0", IssThemeMode::Class).join("\n");
    assert!(cls_rules.contains(":where(.dark, .dark *):not(:where(.dark .light, .dark .light *))"));

    let data_rules = s
        .to_css_rules_with_theme_mode(".c0", IssThemeMode::DATA_THEME_DARK)
        .join("\n");
    assert!(data_rules.contains(r#":where([data-theme="dark"], [data-theme="dark"] *)"#));
    assert!(data_rules.contains(r#"[data-theme="dark"]"#));
    assert!(data_rules.contains(
        r#":not(:where([data-theme="dark"] [data-theme]:not([data-theme="dark"]), [data-theme="dark"] [data-theme]:not([data-theme="dark"]) *))"#
    ));
}

#[test]
fn typed_builder_equals_parsed_classes_for_m19() {
    assert_tw_eq(
        "@container/card w-full p-2 max-md:p-3 min-[320px]:p-4 max-[600px]:bg-amber-500 \
         sm:max-lg:rounded-xl @3xs:gap-2 @sm:flex-row @max-xs:hidden \
         @min-[220px]/card:bg-sky-600 @max-[300px]/card:text-xs dark:bg-zinc-900",
        IssStyle::new()
            .container_named("card")
            .w_full()
            .p(2)
            .max_md(|s| s.p(3))
            .min_w_bp(320.0, |s| s.p(4))
            .max_w_bp(600.0, |s| s.bg(palette::AMBER_500))
            .sm(|s| s.max_lg(|s| s.rounded_xl()))
            .cq_3xs(|s| s.gap(2))
            .cq_sm(|s| s.flex_row())
            .cq_max_xs(|s| s.hidden())
            .cq_min_px_named(220.0, "card", |s| s.bg(palette::SKY_600))
            .cq_max_px_named(300.0, "card", |s| s.text_xs())
            .dark(|s| s.bg(palette::ZINC_900)),
    );

    // `IssStyle::mix()` preserves `@container`, `@container-normal`, and M19 variants.
    let a = IssStyle::new().container_query().w_px(240.0);
    let b = parse_classes("@container-normal @sm:flex-row").unwrap();
    let mixed = a.mix(b);
    assert_eq!(mixed.container_type(), ContainerType::Normal);
    assert_eq!(mixed.width(), Some(IssLength::Px(240.0)));
    assert!(mixed.has_container_query_variants());
    assert_eq!(
        mixed
            .as_style_ref()
            .resolve_with_selector_ctx(&SelectorEvalContext::new().with_container_width(400.0))
            .flex_direction(),
        Some(FlexDirection::Row)
    );
    // Mixing base `@container` onto a conditionally-disabled `md:@container-normal` style restores InlineSize!
    let disabled_at_md = parse_classes("@container md:@container-normal")
        .unwrap()
        .resolve_for_width(800.0);
    assert_eq!(disabled_at_md.container_type(), ContainerType::Normal);
    let reenabled = disabled_at_md.mix(parse_classes("@container").unwrap());
    assert_eq!(reenabled.container_type(), ContainerType::InlineSize);
    assert!(reenabled.is_query_container());

    assert_eq!(
        parse_classes("@max-xs:hidden")
            .unwrap()
            .as_style_ref()
            .resolve_with_selector_ctx(&SelectorEvalContext::new().with_container_width(200.0))
            .display(),
        Some(Display::None)
    );
}

#[test]
fn m19_opt_audit_boundaries_decimal_units_custom_data_attr_and_stacked_cascade() {
    // 1. Exact boundary semantics: strict `<` for max-* vs `>=` for min-*
    let bp = parse_classes(
        "bg-zinc-900 sm:bg-sky-600 max-sm:bg-amber-500 min-[320px]:p-4 max-[320px]:p-2",
    )
    .unwrap();
    let at_640 = bp.resolve_for_width(640.0);
    assert_eq!(at_640.get_bg(), Some(palette::SKY_600));
    let at_639_9 = bp.resolve_for_width(639.9);
    assert_eq!(at_639_9.get_bg(), Some(palette::AMBER_500));
    let at_320 = bp.resolve_for_width(320.0);
    assert_eq!(at_320.resolved_padding(), [16.0; 4]);
    let at_319_9 = bp.resolve_for_width(319.9);
    assert_eq!(at_319_9.resolved_padding(), [8.0; 4]);

    // 2. Decimal rem/em/px arbitrary viewport & container breakpoints
    let dec = parse_classes(
        "p-1 min-[22.5rem]:p-3 max-[37.5rem]:bg-amber-500 \
         @min-[18.5rem]:gap-3 @max-[20.5em]:rounded-lg",
    )
    .unwrap();
    // 22.5rem = 360px, 37.5rem = 600px, 18.5rem = 296px, 20.5em = 328px
    let d_in = dec.resolve_with_selector_ctx(
        &SelectorEvalContext::new()
            .with_viewport_width(360.0)
            .with_container_width(296.0),
    );
    assert_eq!(d_in.resolved_padding(), [12.0; 4]);
    assert_eq!(d_in.get_bg(), Some(palette::AMBER_500));
    assert_eq!(d_in.hot.gap[0].get(), Some(12.0));
    assert_eq!(d_in.authored_border_radius().as_authored_raw(), [8.0; 4]);

    let d_out = dec.resolve_with_selector_ctx(
        &SelectorEvalContext::new()
            .with_viewport_width(600.0)
            .with_container_width(328.0),
    );
    assert_eq!(d_out.get_bg(), None); // strict `< 600px`
    assert_eq!(d_out.authored_border_radius().as_authored_raw(), [0.0; 4]); // strict `< 328px`

    // 3. Custom `IssThemeMode::DataAttribute { name: "mode", value: "night" }` CSS selector
    let night_mode = IssThemeMode::data_attr("mode", "night");
    let themed = parse_classes("bg-white dark:bg-slate-950").unwrap();
    let rules = themed.to_css_rules_with_theme_mode(".n1", night_mode).join("\n");
    assert!(rules.contains(r#"[data-mode="night"]"#));
    assert!(rules.contains(r#":not([data-mode="night"])"#));
    assert!(!rules.contains("prefers-color-scheme"));

    // 4. Stacked dark + @container + hover + before + max-* cascade independence of authoring order
    let stacked = parse_classes(
        "bg-white text-zinc-900 @md:dark:bg-zinc-800 dark:@sm/sidebar:border-sky-400 \
         max-md:dark:text-white dark:before:bg-amber-400 before:bg-sky-500 \
         hover:@sm:bg-emerald-600",
    )
    .unwrap();
    let ctx = SelectorEvalContext::new()
        .with_viewport_width(600.0)
        .with_dark(true)
        .with_container_width(460.0)
        .with_named_container("sidebar", 400.0);
    let r = stacked.resolve_with_selector_ctx(&ctx);
    assert_eq!(r.get_bg(), Some(palette::ZINC_800));
    assert_eq!(r.get_border_color(), Some(palette::SKY_400));
    assert_eq!(r.get_text_color(), Some(palette::WHITE));

    // Pseudo-element cascade: `dark:before:bg-amber-400` MUST beat `before:bg-sky-500` even when authored first!
    let before_dark = stacked
        .resolve_pseudo_style(crate::style::PseudoElement::Before, &ctx)
        .unwrap();
    assert_eq!(before_dark.get_bg(), Some(palette::AMBER_400));

    let ctx_hover = ctx.with_self_states(NodeStateFlags::HOVER);
    let r_hover = stacked.resolve_with_selector_ctx(&ctx_hover);
    assert_eq!(r_hover.get_bg(), Some(palette::EMERALD_600));
}
