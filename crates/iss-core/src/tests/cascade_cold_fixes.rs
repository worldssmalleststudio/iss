//! Permanent regression tests for all cold-audit cascade findings (F-01 through F-11).

use crate::{
    evaluate, evaluate_ref, palette, parse_classes, BgCoord, BgSize, BgSizeDim,
    BorderColorKeyword, CascadeKey, ChildPosition, ContainerType, Cursor, Display, EvalCtx,
    FeatureFlags, FlexDirection, GridLine, IssContrast, IssDirection, IssLength, IssOffset,
    IssStyle, IssTheme, LetterSpacing, NodeStateFlags, OptF32, Overflow, PseudoElement,
    SelectorEvalContext, ShadowPreset, VariantKey, ViewportResolveCtx,
};

#[test]
fn cold_f01_specificity_band_query_and_dark_precedence() {
    // F-01a: Selector specificity dominates variant_band and state_subrank
    // `hover:focus:` (specificity 2) MUST beat `active:` (specificity 1)
    let hf_vs_act = parse_classes("hover:focus:bg-green-500 active:bg-red-500").unwrap();
    let ctx_all = SelectorEvalContext::new().with_self_states(
        NodeStateFlags::HOVER
            .union(NodeStateFlags::FOCUS)
            .union(NodeStateFlags::ACTIVE),
    );
    assert_eq!(
        hf_vs_act.resolve_with_selector_ctx(&ctx_all).get_bg(),
        Some(palette::GREEN_500),
        "hover:focus: (spec 2) must beat active: (spec 1)"
    );

    // `group-hover:first:` (specificity 2) MUST beat `hover:` (specificity 1)
    let ghf_vs_h = parse_classes("group-hover:first:bg-green-500 hover:bg-red-500").unwrap();
    let ctx_ghf = SelectorEvalContext::new()
        .with_self_states(NodeStateFlags::HOVER)
        .with_group_states(NodeStateFlags::HOVER)
        .with_child_pos(ChildPosition::new(0, 3));
    assert_eq!(
        ghf_vs_h.resolve_with_selector_ctx(&ctx_ghf).get_bg(),
        Some(palette::GREEN_500),
        "group-hover:first: (spec 2) must beat hover: (spec 1)"
    );

    // F-01b (Round 2 F-02): Tailwind CSS v4 `:where(:dir(rtl), ...)` has specificity 0 and sits
    // BEFORE `@media` preferences (`motion-reduce:`, `forced-colors:`), `dark:`, `@container`, and `sm..2xl`.
    let rtl_vs_mr = parse_classes("rtl:bg-blue-500 motion-reduce:bg-red-500").unwrap();
    let ctx_rtl_mr = SelectorEvalContext::new()
        .with_direction(IssDirection::Rtl)
        .with_reduced_motion(true);
    let vp_rtl_mr = ViewportResolveCtx {
        width: 800.0,
        direction: IssDirection::Rtl,
        reduced_motion: true,
        ..ViewportResolveCtx::default()
    };
    assert_eq!(
        rtl_vs_mr.resolve_with_selector_ctx(&ctx_rtl_mr).get_bg(),
        Some(palette::RED_500)
    );
    assert_eq!(
        rtl_vs_mr.resolve_viewport(&vp_rtl_mr).get_bg(),
        Some(palette::RED_500)
    );

    let rtl_vs_fc = parse_classes("rtl:bg-blue-500 forced-colors:bg-red-500").unwrap();
    let ctx_rtl_fc = SelectorEvalContext::new()
        .with_direction(IssDirection::Rtl)
        .with_forced_colors(true);
    assert_eq!(
        rtl_vs_fc.resolve_with_selector_ctx(&ctx_rtl_fc).get_bg(),
        Some(palette::RED_500)
    );

    // F-01c: Stacking viewport + `@container` preserves BOTH thresholds (`lg:@md:` > `sm:@md:`)
    let vp_cq = parse_classes("lg:@md:bg-blue-500 sm:@md:bg-red-500").unwrap();
    let ctx_vp_cq = SelectorEvalContext::new()
        .with_viewport_width(1200.0)
        .with_container_width(500.0);
    assert_eq!(
        vp_cq.resolve_with_selector_ctx(&ctx_vp_cq).get_bg(),
        Some(palette::BLUE_500),
        "lg:@md: must beat sm:@md: regardless of token order"
    );

    // F-01c: Stacked media preferences beat single media preference (`motion-reduce:forced-colors:` > `forced-colors:`)
    let mp_stack =
        parse_classes("motion-reduce:forced-colors:bg-green-500 forced-colors:bg-blue-500")
            .unwrap();
    let vp_mp = ViewportResolveCtx {
        width: 800.0,
        reduced_motion: true,
        forced_colors: true,
        contrast: IssContrast::More,
        ..ViewportResolveCtx::default()
    };
    assert_eq!(
        mp_stack.resolve_viewport(&vp_mp).get_bg(),
        Some(palette::GREEN_500)
    );
    let ctx_mp = SelectorEvalContext::new()
        .with_reduced_motion(true)
        .with_forced_colors(true);
    assert_eq!(
        mp_stack.resolve_with_selector_ctx(&ctx_mp).get_bg(),
        Some(palette::GREEN_500)
    );

    // F-01d (Round 2 F-02): Tailwind CSS v4 variant order: `dark:` sorts BEFORE responsive `sm..2xl`
    let sm_dark = parse_classes("sm:bg-blue-500 dark:bg-red-500").unwrap();
    assert_eq!(sm_dark.resolve(800.0, true).get_bg(), Some(palette::BLUE_500));
    assert_eq!(sm_dark.resolve(800.0, false).get_bg(), Some(palette::BLUE_500));
    assert_eq!(sm_dark.resolve(480.0, true).get_bg(), Some(palette::RED_500));

    // Exact 16-byte CascadeKey budget preserved
    assert!(core::mem::size_of::<CascadeKey>() <= 16);
}

#[test]
fn cold_f02_partial_evaluate_recomputes_cascade_key() {
    // Stripped `md:` must NOT keep `BAND_VIEWPORT` and block later `.merge(tw!("bg-green-500"))`
    let resolved_md = parse_classes("md:bg-red-500").unwrap().resolve_for_width(800.0);
    assert_eq!(resolved_md.get_bg(), Some(palette::RED_500));
    let merged = resolved_md.merge(parse_classes("bg-green-500").unwrap());
    assert_eq!(
        merged.get_bg(),
        Some(palette::GREEN_500),
        "merging bg-green-500 onto width-resolved md:bg-red-500 must override it"
    );

    // Stripped `sm:` on `sm:hover:bg-red-500` must let later `.merge(tw!("hover:bg-green-500"))` win
    let resolved_sh = parse_classes("sm:hover:bg-red-500")
        .unwrap()
        .resolve_for_width(800.0);
    let merged_sh = resolved_sh.merge(parse_classes("hover:bg-green-500").unwrap());
    let ctx_h = SelectorEvalContext::new().with_self_states(NodeStateFlags::HOVER);
    assert_eq!(
        merged_sh.resolve_with_selector_ctx(&ctx_h).get_bg(),
        Some(palette::GREEN_500)
    );

    // Shorthand resolved from higher band (`pl-2 md:p-4`) preserves winning order across later merge
    let resolved_pad = parse_classes("pl-2 md:p-4").unwrap().resolve_for_width(800.0);
    assert_eq!(resolved_pad.as_style_ref().resolved_padding(), [16.0; 4]);
    let merged_text = resolved_pad.merge(parse_classes("text-white").unwrap());
    assert_eq!(
        merged_text.as_style_ref().resolved_padding(),
        [16.0; 4],
        "pl-2 must not re-beat already-resolved md:p-4 after a subsequent merge"
    );
    let merged_p1 = merged_text.merge(parse_classes("p-1").unwrap());
    assert_eq!(merged_p1.as_style_ref().resolved_padding(), [4.0; 4]);
}

#[test]
fn cold_f03_merge_after_resolve_with_selector_ctx_never_wipes_snapshot() {
    let ctx = SelectorEvalContext::new().with_dark(true);
    let resolved = parse_classes("bg-red-500 dark:p-4")
        .unwrap()
        .resolve_with_selector_ctx(&ctx);
    assert_eq!(resolved.get_bg(), Some(palette::RED_500));
    assert_eq!(resolved.pad_top(), Some(16.0));

    // Merging ONTO resolved style preserves bg-red-500 + p-4
    let m1 = resolved.clone().merge(parse_classes("text-white").unwrap());
    assert_eq!(m1.get_bg(), Some(palette::RED_500));
    assert_eq!(m1.pad_top(), Some(16.0));
    assert_eq!(m1.get_text_color(), Some(palette::WHITE));

    // Merging resolved style ONTO another style preserves both
    let m2 = parse_classes("border-2").unwrap().merge(&resolved);
    assert_eq!(m2.get_bg(), Some(palette::RED_500));
    assert_eq!(m2.pad_top(), Some(16.0));
    assert_eq!(m2.as_style_ref().resolved_border_widths(), [2.0; 4]);

    // Defense-in-depth: even a drop_resolved_decls=true frame preserves its snapshot on .merge()
    let drop_ctx = EvalCtx::from_selector_ctx(&ctx).with_drop_resolved_decls(true);
    let dropped = evaluate(&parse_classes("bg-red-500").unwrap().as_style_ref(), &drop_ctx);
    let m_drop_left = dropped.clone().merge(parse_classes("p-4").unwrap());
    assert_eq!(m_drop_left.get_bg(), Some(palette::RED_500));
    assert_eq!(m_drop_left.pad_top(), Some(16.0));
    let m_drop_right = parse_classes("p-4").unwrap().merge(&dropped);
    assert_eq!(m_drop_right.get_bg(), Some(palette::RED_500));
    assert_eq!(m_drop_right.pad_top(), Some(16.0));
}

#[test]
fn cold_f04_unified_inherited_evaluate_themes_dark_viewport_shorthand_and_merge() {
    let theme = IssTheme::new()
        .color("--brand", palette::EMERALD_500)
        .color("--fg", palette::AMBER_400);

    // 1. Inherited theme variables (`*:bg-(--brand)` and `**:text-(--fg)`) resolve cleanly
    let parent_theme = parse_classes("*:bg-(--brand) **:text-(--fg)").unwrap();
    let direct_t = parent_theme.as_style_ref().direct_child_entries();
    let desc_t = parent_theme.as_style_ref().descendant_entries();
    assert_eq!(direct_t.len(), 1);
    assert_eq!(desc_t.len(), 1);

    let sctx = SelectorEvalContext::new();
    let themes = [&theme];
    let ectx = EvalCtx::from_selector_ctx(&sctx)
        .with_themes(&themes)
        .with_inherited(&desc_t, &direct_t);
    let child_res = evaluate(&IssStyle::EMPTY.as_style_ref(), &ectx);
    assert_eq!(child_res.get_bg(), Some(palette::EMERALD_500));
    assert_eq!(child_res.get_text_color(), Some(palette::AMBER_400));

    // 2. Inherited `dark:*:` and `md:*:` respect dark mode & viewport width!
    let parent_cond = parse_classes("dark:*:bg-zinc-900 md:*:p-4").unwrap();
    let direct_c = parent_cond.as_style_ref().direct_child_entries();
    let light_mobile = SelectorEvalContext::new()
        .with_dark(false)
        .with_viewport_width(320.0);
    let r_lm = evaluate(
        &IssStyle::EMPTY.as_style_ref(),
        &EvalCtx::from_selector_ctx(&light_mobile).with_inherited(&[], &direct_c),
    );
    assert_eq!(r_lm.get_bg(), None, "dark:*: must NOT apply in light mode");
    assert_eq!(r_lm.pad_top(), None, "md:*: must NOT apply at 320px");

    let dark_desktop = SelectorEvalContext::new()
        .with_dark(true)
        .with_viewport_width(800.0);
    let r_dd = evaluate(
        &IssStyle::EMPTY.as_style_ref(),
        &EvalCtx::from_selector_ctx(&dark_desktop).with_inherited(&[], &direct_c),
    );
    assert_eq!(r_dd.get_bg(), Some(palette::ZINC_900));
    assert_eq!(r_dd.pad_top(), Some(16.0));

    // 3. Inherited shorthand vs longhand (`*:left-4 *:inset-0`) preserves `left = 16px`
    let parent_inset = parse_classes("*:left-4 *:inset-0").unwrap();
    let direct_i = parent_inset.as_style_ref().direct_child_entries();
    let r_inset = evaluate(
        &IssStyle::EMPTY.as_style_ref(),
        &EvalCtx::from_selector_ctx(&sctx).with_inherited(&[], &direct_i),
    );
    assert_eq!(r_inset.as_style_ref().pos_left(), Some(IssOffset::Px(16.0)));
    assert_eq!(r_inset.as_style_ref().pos_top(), Some(IssOffset::Px(0.0)));

    // 4. Inherited `.merge()` layer (`tw!("*:pl-2").merge(tw!("*:p-4"))`) keeps `*:p-4` winning
    let parent_merged = parse_classes("*:pl-2")
        .unwrap()
        .merge(parse_classes("*:p-4").unwrap());
    let direct_m = parent_merged.as_style_ref().direct_child_entries();
    let r_m = evaluate(
        &IssStyle::EMPTY.as_style_ref(),
        &EvalCtx::from_selector_ctx(&sctx).with_inherited(&[], &direct_m),
    );
    assert_eq!(r_m.as_style_ref().resolved_padding(), [16.0; 4]);
}

#[test]
fn cold_f05_and_f06_property_order_resets_border_axis_size_theme_and_ring_color() {
    // F-05a: Per-TextStrSlot PropertyOrder (`font-['Inter'] font-sans`, `animate-[...] animate-none`)
    let f_override = parse_classes("font-['Inter'] font-sans").unwrap();
    assert_eq!(f_override.as_style_ref().font_family_custom(), None);
    let a_override = parse_classes("animate-[spin_2s_linear_infinite] animate-none").unwrap();
    assert_eq!(a_override.as_style_ref().animation_custom(), None);

    // F-05b: `border-x-4` / `border-y-4` axis collapse (`border-l-2 border-x-4` keeps left=2)
    let bx = parse_classes("border-l-2 border-x-4").unwrap();
    assert_eq!(bx.as_style_ref().resolved_border_widths(), [0.0, 4.0, 0.0, 2.0]);
    let by = parse_classes("border-t-2 border-y-4").unwrap();
    assert_eq!(by.as_style_ref().resolved_border_widths(), [2.0, 0.0, 4.0, 0.0]);

    // F-05c: `w-10 size-(--s)` keeps `w-10` ahead of `size-(--s)`
    let theme = IssTheme::new().spacing("--s", 24.0);
    let sz_t = parse_classes("w-10 size-(--s)")
        .unwrap()
        .resolve_theme(&theme);
    assert_eq!(sz_t.width(), Some(IssLength::Px(40.0)));
    assert_eq!(sz_t.height(), Some(IssLength::Px(24.0)));

    // F-05d: Preset vs arbitrary unified PropertyOrder (source order wins)
    let bg_pos = parse_classes("bg-position-[10px_20px] bg-center").unwrap();
    assert_eq!(
        bg_pos.as_style_ref().bg_position(),
        Some((BgCoord::Percent(50.0), BgCoord::Percent(50.0)))
    );
    let bg_pos_rev = parse_classes("bg-center bg-position-[10px_20px]").unwrap();
    assert_eq!(
        bg_pos_rev.as_style_ref().bg_position(),
        Some((BgCoord::Px(10.0), BgCoord::Px(20.0)))
    );
    let bg_sz = parse_classes("bg-size-[100px_50px] bg-cover").unwrap();
    assert_eq!(bg_sz.as_style_ref().bg_size(), Some(BgSize::Cover));
    let bg_sz_rev = parse_classes("bg-cover bg-size-[100px_50px]").unwrap();
    assert_eq!(
        bg_sz_rev.as_style_ref().bg_size(),
        Some(BgSize::Custom(BgSizeDim::Px(100.0), BgSizeDim::Px(50.0)))
    );
    let orig = parse_classes("origin-[10px_20px] origin-center").unwrap();
    assert_eq!(orig.as_style_ref().origin_x(), Some(BgCoord::Percent(50.0)));

    // F-05e: Reset ops share PropertyOrder with their value ops
    let sc = parse_classes("scale-none scale-150").unwrap();
    assert!(!sc.as_style_ref().scale_none());
    assert_eq!(sc.get_scale_x(), Some(1.5));
    let tr = parse_classes("translate-none translate-4").unwrap();
    assert!(!tr.as_style_ref().translate_none());
    assert_eq!(tr.get_translate_x(), Some(BgCoord::Px(16.0)));
    let sk = parse_classes("transform-none skew-6").unwrap();
    assert!(!sk.as_style_ref().transform_none());
    assert_eq!(sk.get_skew_x(), Some(6.0));
    let mk_reset = parse_classes("mask-radial mask-none").unwrap();
    assert!(mk_reset.to_inline_css().contains("mask-image: none"), "{}", mk_reset.to_inline_css());
    let mk_reapply = parse_classes("mask-none mask-radial").unwrap();
    assert!(!mk_reapply.to_inline_css().contains("mask-image: none"), "{}", mk_reapply.to_inline_css());

    // F-06: `ring-current ring-red-500` clears stale `ring_color_keyword`
    let ring = parse_classes("ring-current ring-red-500").unwrap();
    assert_eq!(ring.as_style_ref().ring_color(), Some(palette::RED_500));
    assert_eq!(ring.as_style_ref().ring_color_keyword(), None);
    let ring_rev = parse_classes("ring-red-500 ring-current").unwrap();
    assert_eq!(ring_rev.as_style_ref().ring_color(), None);
    assert_eq!(
        ring_rev.as_style_ref().ring_color_keyword(),
        Some(BorderColorKeyword::Current)
    );
}

#[test]
fn cold_f07_container_merge_preserves_conditional_and_clears_stale_name() {
    // 1. Merging `@container` onto `md:@container-normal` MUST NOT strip `md:@container-normal`
    let m1 = parse_classes("md:@container-normal")
        .unwrap()
        .merge(parse_classes("@container").unwrap());
    assert_eq!(m1.container_type(), ContainerType::InlineSize);
    assert_eq!(
        m1.resolve_for_width(800.0).container_type(),
        ContainerType::Normal,
        "md:@container-normal must survive merge with base @container"
    );

    // 2. `@container/card` merged with `@container` clears stale name "card"
    let m2 = parse_classes("@container/card")
        .unwrap()
        .merge(parse_classes("@container").unwrap());
    assert_eq!(m2.container_type(), ContainerType::InlineSize);
    assert_eq!(m2.container_name(), None);

    // 3. `@container/card` merged with `@container-normal` clears stale name "card"
    let m3 = parse_classes("@container/card")
        .unwrap()
        .merge(parse_classes("@container-normal").unwrap());
    assert_eq!(m3.container_type(), ContainerType::Normal);
    assert_eq!(m3.container_name(), None);
}

#[test]
fn cold_f10_rtl_preserved_across_merge_and_width_resolve_and_mixed_css() {
    let rtl_vp = ViewportResolveCtx {
        width: 800.0,
        direction: IssDirection::Rtl,
        ..ViewportResolveCtx::default()
    };

    // 1. `.merge()` onto RTL-resolved style preserves RTL
    let rtl_s = parse_classes("ps-4").unwrap().resolve_viewport(&rtl_vp);
    assert_eq!(rtl_s.as_style_ref().resolved_padding(), [0.0, 16.0, 0.0, 0.0]);
    let merged = rtl_s.merge(parse_classes("bg-red-500").unwrap());
    assert!(merged.as_style_ref().rtl_flipped());
    assert_eq!(merged.as_style_ref().resolved_padding(), [0.0, 16.0, 0.0, 0.0]);
    assert_eq!(merged.get_bg(), Some(palette::RED_500));

    // 2. `.resolve_for_width()` on RTL-resolved style preserves RTL
    let rtl_bp = parse_classes("ps-4 md:bg-blue-500")
        .unwrap()
        .resolve_viewport(&ViewportResolveCtx {
            width: 400.0,
            direction: IssDirection::Rtl,
            ..ViewportResolveCtx::default()
        });
    assert!(rtl_bp.as_style_ref().rtl_flipped());
    let after_w = rtl_bp.resolve_for_width(800.0);
    assert!(after_w.as_style_ref().rtl_flipped());
    assert_eq!(after_w.as_style_ref().resolved_padding(), [0.0, 16.0, 0.0, 0.0]);

    // 3. `to_inline_css()` emits BOTH logical and physical properties on mixed pairs
    let css_pad = parse_classes("ps-4 pl-2").unwrap().to_inline_css();
    assert!(css_pad.contains("padding-inline-start: 16px"), "{css_pad}");
    assert!(css_pad.contains("padding-left: 8px"), "{css_pad}");
    assert!(
        css_pad.find("padding-inline-start").unwrap() < css_pad.find("padding-left").unwrap(),
        "{css_pad}"
    );

    let css_m = parse_classes("ms-4 ml-2").unwrap().to_inline_css();
    assert!(css_m.contains("margin-inline-start: 16px"), "{css_m}");
    assert!(css_m.contains("margin-left: 8px"), "{css_m}");

    let css_in = parse_classes("start-4 left-2").unwrap().to_inline_css();
    assert!(css_in.contains("inset-inline-start: 16px"), "{css_in}");
    assert!(css_in.contains("left: 8px"), "{css_in}");
}

#[test]
fn cold_f11_builder_important_size_and_layer_bump_parity() {
    // 1. `IssStyle::important()` snapshot matches `.resolve()` and fluent call order (`pl(2).p(4)` -> `[16; 4]`)
    let imp = IssStyle::EMPTY.important(|s| s.pl(2).p(4));
    assert_eq!(
        imp.as_style_ref().resolved_padding(),
        [16.0, 16.0, 16.0, 16.0],
        "important(|s| s.pl(2).p(4)) snapshot must match fluent call order"
    );
    assert_eq!(
        imp.resolve(800.0, false).as_style_ref().resolved_padding(),
        [16.0, 16.0, 16.0, 16.0]
    );

    // 2. `IssStyle::size()` emits SIZE_SHORTHAND so CSS-cascade merge matches `tw!("w-10 size-4")`
    let css_sz = parse_classes("w-10")
        .unwrap()
        .merge_css_cascade(IssStyle::EMPTY.size(4));
    assert_eq!(css_sz.width(), Some(IssLength::Px(40.0)));
    assert_eq!(css_sz.height(), Some(IssLength::Px(16.0)));

    // Fluent builder `.w(10).size(4)` still overrides width via layer bump
    let fluent_sz = IssStyle::EMPTY.w(10).size(4);
    assert_eq!(fluent_sz.width(), Some(IssLength::Px(16.0)));
    assert_eq!(fluent_sz.height(), Some(IssLength::Px(16.0)));
}

#[test]
fn round2_f02_and_f12_tailwind_v4_variant_order_specificity_and_lossless_queries() {
    // 1. Tailwind CSS v4 variant band order:
    //    rtl/ltr < dark < motion-reduce/forced-colors < @container < sm..2xl < selectors < states
    let dark_md = parse_classes("dark:bg-blue-500 md:bg-red-500").unwrap();
    assert_eq!(dark_md.resolve(800.0, true).get_bg(), Some(palette::RED_500));
    let rules_dm = dark_md.to_css_rules(".x").join("\n");
    let pos_dark = rules_dm.find("prefers-color-scheme: dark").expect("dark rule");
    let pos_md = rules_dm
        .find("min-width: 768px")
        .or_else(|| rules_dm.find("48rem"))
        .or_else(|| rules_dm.find("768px"))
        .unwrap_or_else(|| panic!("md rule not found in:\n{rules_dm}"));
    assert!(pos_dark < pos_md, "dark rule must precede md rule in CSS:\n{rules_dm}");

    let rtl_md = parse_classes("rtl:bg-red-500 md:bg-blue-500").unwrap();
    let ctx_rm = SelectorEvalContext::new()
        .with_direction(IssDirection::Rtl)
        .with_viewport_width(800.0);
    assert_eq!(rtl_md.resolve_with_selector_ctx(&ctx_rm).get_bg(), Some(palette::BLUE_500));

    let mr_md = parse_classes("motion-reduce:bg-red-500 md:bg-blue-500").unwrap();
    let ctx_mrm = SelectorEvalContext::new()
        .with_reduced_motion(true)
        .with_viewport_width(800.0);
    assert_eq!(mr_md.resolve_with_selector_ctx(&ctx_mrm).get_bg(), Some(palette::BLUE_500));

    // 2. CSS emitter wraps `.group`/`.peer` in `:where(...)` and `rtl:` in `:where(:dir(rtl), ...)`
    let gh_h = parse_classes("group-hover:bg-red-500 hover:bg-blue-500").unwrap();
    let ctx_gh = SelectorEvalContext::new()
        .with_self_states(NodeStateFlags::HOVER)
        .with_group_states(NodeStateFlags::HOVER);
    assert_eq!(gh_h.resolve_with_selector_ctx(&ctx_gh).get_bg(), Some(palette::BLUE_500));
    let gh_css = gh_h.to_css_rules(".n").join("\n");
    assert!(gh_css.contains(":where(.group)"), "{gh_css}");
    assert!(
        gh_css.find(":where(.group)").unwrap() < gh_css.find(".n:is(:hover").unwrap(),
        "group-hover must precede hover in CSS:\n{gh_css}"
    );
    let rtl_css = parse_classes("rtl:bg-red-500").unwrap().to_css_rules(".n").join("\n");
    assert!(rtl_css.contains(":where(:dir(rtl)"), "{rtl_css}");

    // 3. F-12: Lossless viewport + container query thresholds (no 8px/16px collisions or 2040px clamping)
    let q1 = parse_classes("min-[700px]:@md:bg-red-500 min-[703px]:@md:bg-blue-500").unwrap();
    let q2 = parse_classes("min-[703px]:@md:bg-blue-500 min-[700px]:@md:bg-red-500").unwrap();
    let ctx_q = SelectorEvalContext::new()
        .with_viewport_width(800.0)
        .with_container_width(500.0);
    assert_eq!(q1.resolve_with_selector_ctx(&ctx_q).get_bg(), Some(palette::BLUE_500));
    assert_eq!(q2.resolve_with_selector_ctx(&ctx_q).get_bg(), Some(palette::BLUE_500));

    let hi1 = parse_classes("min-[2560px]:@md:bg-green-500 min-[2048px]:@md:bg-red-500").unwrap();
    let ctx_hi = SelectorEvalContext::new()
        .with_viewport_width(3000.0)
        .with_container_width(500.0);
    assert_eq!(hi1.resolve_with_selector_ctx(&ctx_hi).get_bg(), Some(palette::GREEN_500));

    let sm_lg = parse_classes("sm:@md:bg-red-500 lg:@sm:bg-blue-500").unwrap();
    let ctx_sl = SelectorEvalContext::new()
        .with_viewport_width(1200.0)
        .with_container_width(500.0);
    assert_eq!(sm_lg.resolve_with_selector_ctx(&ctx_sl).get_bg(), Some(palette::BLUE_500));

    assert_eq!(core::mem::size_of::<CascadeKey>(), 16);
}

#[test]
fn round2_f03_parent_vs_child_inherited_selectors_and_nested_depth() {
    // 1. `focus:*:bg-red-500`, `disabled:*:opacity-50`, `first:*:border-2`, `hover:*:text-white`
    //    MUST evaluate on the PARENT, not on the child!
    let parent = parse_classes(
        "focus:*:bg-red-500 disabled:*:opacity-50 first:*:border-2 hover:*:text-white *:hover:bg-blue-500",
    )
    .unwrap();
    let p_idle = SelectorEvalContext::new();
    let p_focused = SelectorEvalContext::new().with_self_states(NodeStateFlags::FOCUS);
    let p_disabled = SelectorEvalContext::new().with_self_states(NodeStateFlags::DISABLED);
    let p_first = SelectorEvalContext::new().with_child_pos(ChildPosition::new(0, 3));

    // When parent is idle, NONE of focus:* / disabled:* / first:* / hover:* may leak to child,
    // even if the child itself is focused, disabled, and :first-child!
    let idle_entries = parent.as_style_ref().direct_child_entries_for_ctx(&p_idle);
    let c_focused_first = SelectorEvalContext::new()
        .with_self_states(NodeStateFlags::FOCUS.union(NodeStateFlags::DISABLED))
        .with_child_pos(ChildPosition::new(0, 3));
    let r_idle = evaluate(
        &IssStyle::EMPTY.as_style_ref(),
        &EvalCtx::from_selector_ctx(&c_focused_first).with_inherited(&[], &idle_entries),
    );
    assert_eq!(r_idle.get_bg(), None, "focus:*: must NOT fire when only child is focused");
    assert_eq!(r_idle.as_style_ref().opacity(), None, "disabled:*: must NOT fire when only child is disabled");
    assert!(!r_idle.as_style_ref().has_border(), "first:*: must NOT fire when only child is first");

    // When parent IS focused, unfocused child receives bg-red-500!
    let foc_entries = parent.as_style_ref().direct_child_entries_for_ctx(&p_focused);
    let c_unfocused = SelectorEvalContext::new();
    let r_foc = evaluate(
        &IssStyle::EMPTY.as_style_ref(),
        &EvalCtx::from_selector_ctx(&c_unfocused).with_inherited(&[], &foc_entries),
    );
    assert_eq!(r_foc.get_bg(), Some(palette::RED_500));

    // When parent IS disabled, enabled child receives opacity-50!
    let dis_entries = parent.as_style_ref().direct_child_entries_for_ctx(&p_disabled);
    let r_dis = evaluate(
        &IssStyle::EMPTY.as_style_ref(),
        &EvalCtx::from_selector_ctx(&c_unfocused).with_inherited(&[], &dis_entries),
    );
    assert_eq!(r_dis.as_style_ref().opacity(), Some(0.5));

    // When parent IS :first-child, non-first child receives border-2!
    let first_entries = parent.as_style_ref().direct_child_entries_for_ctx(&p_first);
    let c_second = SelectorEvalContext::new().with_child_pos(ChildPosition::new(1, 3));
    let r_first = evaluate(
        &IssStyle::EMPTY.as_style_ref(),
        &EvalCtx::from_selector_ctx(&c_second).with_inherited(&[], &first_entries),
    );
    assert_eq!(r_first.as_style_ref().uniform_border_width(), Some(2.0));

    // Meanwhile `*:hover:bg-blue-500` STILL evaluates hover on the CHILD!
    let c_hovered = SelectorEvalContext::new().with_self_states(NodeStateFlags::HOVER);
    let r_ch = evaluate(
        &IssStyle::EMPTY.as_style_ref(),
        &EvalCtx::from_selector_ctx(&c_hovered).with_inherited(&[], &idle_entries),
    );
    assert_eq!(r_ch.get_bg(), Some(palette::BLUE_500));

    // 2. Nested `**:*` monotonic ancestor_depth: inner ancestor ALWAYS beats outer ancestor
    //    even when outer has a higher per-style `source_order`!
    let outer = parse_classes("p-2 **:bg-red-500").unwrap(); // **:bg-red-500 has source_order = 1
    let inner = parse_classes("**:bg-blue-500").unwrap(); // **:bg-blue-500 has source_order = 0
    let mut desc = Vec::new();
    for mut d in outer.as_style_ref().descendant_entries_for_ctx(&p_idle) {
        d.ancestor_depth = 1;
        desc.push(d);
    }
    for mut d in inner.as_style_ref().descendant_entries_for_ctx(&p_idle) {
        d.ancestor_depth = 2;
        desc.push(d);
    }
    let r_nested = evaluate(
        &IssStyle::EMPTY.as_style_ref(),
        &EvalCtx::from_selector_ctx(&p_idle).with_inherited(&desc, &[]),
    );
    assert_eq!(
        r_nested.get_bg(),
        Some(palette::BLUE_500),
        "closer inner **: ancestor must beat outer **: ancestor regardless of source_order"
    );
}

#[test]
fn round2_f04_f07_f10_css_partial_important_mixed_logical_and_theme_override() {
    // F-04a: Partial base `!important` must NOT emit 0px shorthands that clobber non-important sides!
    let css_pad = parse_classes("p-4 pl-2!").unwrap().to_inline_css();
    assert!(css_pad.contains("padding: 16px"), "{css_pad}");
    assert!(css_pad.contains("padding-left: 8px !important"), "{css_pad}");
    assert!(!css_pad.contains("0px 0px 0px 8px !important"), "{css_pad}");

    let css_m = parse_classes("m-4 ml-2!").unwrap().to_inline_css();
    assert!(css_m.contains("margin-left: 8px !important"), "{css_m}");
    assert!(!css_m.contains("0px 0px 0px 8px !important"), "{css_m}");

    let css_rad = parse_classes("rounded-lg rounded-tl-none!").unwrap().to_inline_css();
    assert!(css_rad.contains("border-top-left-radius: 0px !important"), "{css_rad}");
    assert!(!css_rad.contains("border-radius: 0px !important"), "{css_rad}");

    let css_bw = parse_classes("border-4 border-t-2!").unwrap().to_inline_css();
    assert!(css_bw.contains("border-top-width: 2px !important"), "{css_bw}");
    assert!(!css_bw.contains("border-style: solid !important"), "{css_bw}");
    assert!(!css_bw.contains("border-color: currentColor !important"), "{css_bw}");

    // F-04b: Partial conditional padding rule emits longhand `padding-left: 8px`, not `padding: 0px 0px 0px 8px`
    let hover_rules = parse_classes("p-4 hover:pl-2").unwrap().to_css_rules(".x").join("\n");
    assert!(hover_rules.contains("padding-left: 8px"), "{hover_rules}");
    assert!(!hover_rules.contains("padding: 0px 0px 0px 8px"), "{hover_rules}");

    // F-04c: Concrete op after theme var suppresses overridden base ThemeVarBinding in CSS!
    let css_tv = parse_classes("bg-(--brand) bg-red-500").unwrap().to_inline_css();
    assert!(!css_tv.contains("var(--brand)"), "overridden theme var must not leak into CSS: {css_tv}");
    assert!(css_tv.contains("background-color: #fb2c36"), "{css_tv}");

    let css_tv_pad = parse_classes("p-(--sp) pl-2").unwrap().to_inline_css();
    assert!(css_tv_pad.contains("padding-left: 8px"), "{css_tv_pad}");
    assert!(css_tv_pad.contains("padding-top: var(--sp)"), "{css_tv_pad}");
    assert!(css_tv_pad.contains("padding-right: var(--sp)"), "{css_tv_pad}");
    assert!(css_tv_pad.contains("padding-bottom: var(--sp)"), "{css_tv_pad}");
    assert!(!css_tv_pad.contains("padding: var(--sp)"), "{css_tv_pad}");

    // F-07: Mixed logical+physical borders/radii + rtl_flipped() in to_inline_css()
    let css_bs_br = parse_classes("border-s-4 border-r-2").unwrap().to_inline_css();
    assert!(css_bs_br.contains("border-inline-start-width: 4px"), "{css_bs_br}");
    assert!(css_bs_br.contains("border-right-width: 2px"), "{css_bs_br}");
    assert!(!css_bs_br.contains("border-inline-end-width"), "{css_bs_br}");

    let css_bs_bl = parse_classes("border-s-4 border-l-2").unwrap().to_inline_css();
    assert!(css_bs_bl.contains("border-inline-start-width: 4px"), "{css_bs_bl}");
    assert!(css_bs_bl.contains("border-left-width: 2px"), "{css_bs_bl}");

    let css_bc = parse_classes("border border-s-red-500 border-r-blue-500").unwrap().to_inline_css();
    assert!(css_bc.contains("border-inline-start-color: #fb2c36"), "{css_bc}");
    assert!(css_bc.contains("border-right-color: #2b7fff"), "{css_bc}");
    assert!(!css_bc.contains("border-inline-end-color"), "{css_bc}");

    let css_rad_mix = parse_classes("rounded-ss-lg rounded-tr-sm").unwrap().to_inline_css();
    assert!(css_rad_mix.contains("border-start-start-radius: 8px"), "{css_rad_mix}");
    assert!(css_rad_mix.contains("border-top-right-radius: 4px"), "{css_rad_mix}");
    assert!(!css_rad_mix.contains("border-start-end-radius"), "{css_rad_mix}");

    let vp_rtl = ViewportResolveCtx {
        width: 800.0,
        direction: IssDirection::Rtl,
        ..ViewportResolveCtx::default()
    };
    let css_rtl = parse_classes("ps-4").unwrap().resolve_viewport(&vp_rtl).to_inline_css();
    assert!(css_rtl.contains("padding-right: 16px"), "{css_rtl}");
    assert!(!css_rtl.contains("padding-inline-start"), "{css_rtl}");

    // F-10: `IssStyle::new().pl(4).p_var("--sp")` bumps max_layer so `--sp` wins on ALL 4 sides!
    let tv_theme = IssTheme::new().spacing("--sp", 8.0);
    let b_pvar = IssStyle::new().pl(4).p_var("--sp");
    let resolved_pvar = b_pvar.as_style_ref().resolve_theme(&tv_theme);
    assert_eq!(resolved_pvar.as_style_ref().resolved_padding(), [8.0; 4]);
}

#[test]
fn round2_f05_f06_f09_f11_f13_f14_snapshot_merge_resets_builders_pseudo_and_containers() {
    // F-05: Snapshot-only `.merge()` preserves ALL cold slabs + hot.flags + chained `.merge()`!
    let mut snap = IssStyle::EMPTY;
    snap.hot.flags.set_display(Some(Display::Grid));
    snap.hot.flags.set_flex_direction(Some(FlexDirection::Row));
    snap.hot.flags.set_shadow(Some(ShadowPreset::Lg));
    snap.cold.make_mut_filters().set_blur(8.0);
    snap.cold.make_mut_transforms().set_rotate(45.0);
    snap.cold.make_mut().ring_width = OptF32::some(2.0);
    snap.cold.make_mut_interactivity().set_cursor(Some(Cursor::Pointer));
    snap.typo.make_mut().letter_spacing = Some(LetterSpacing::Em(0.05));
    snap.recompute_features();

    let m1 = snap.merge(parse_classes("bg-red-500").unwrap());
    let m2 = m1.merge(parse_classes("text-white").unwrap());
    assert_eq!(m2.as_style_ref().display(), Some(Display::Grid));
    assert_eq!(m2.as_style_ref().shadow(), Some(ShadowPreset::Lg));
    assert_eq!(m2.as_style_ref().filter_blur(), Some(8.0));
    assert_eq!(m2.as_style_ref().rotate(), Some(45.0));
    assert_eq!(m2.as_style_ref().ring_width(), Some(2.0));
    assert_eq!(m2.as_style_ref().cursor(), Some(Cursor::Pointer));
    assert_eq!(m2.as_style_ref().letter_spacing(), Some(LetterSpacing::Em(0.05)));
    assert_eq!(m2.get_bg(), Some(palette::RED_500));
    assert_eq!(m2.get_text_color(), Some(palette::WHITE));

    // F-06: PropertyOrder resets & shorthand/axis parity
    let ds_reset = parse_classes("drop-shadow-md filter-none").unwrap();
    assert!(ds_reset.as_style_ref().filter_none());
    assert_eq!(
        ds_reset
            .as_style_ref()
            .cold_filters()
            .and_then(|f| f.drop_shadow()),
        None
    );

    let ds_reapply = parse_classes("filter-none drop-shadow-md").unwrap();
    assert!(!ds_reapply.as_style_ref().filter_none());
    assert!(ds_reapply
        .as_style_ref()
        .cold_filters()
        .and_then(|f| f.drop_shadow())
        .is_some());

    let mask_re = parse_classes("mask-none mask-x-from-50%").unwrap();
    assert!(!mask_re.to_inline_css().contains("mask-image: none"));
    assert!(mask_re.to_inline_css().contains("50%"), "{}", mask_re.to_inline_css());
    let mask_clr = parse_classes("mask-x-from-50% mask-none").unwrap();
    assert!(mask_clr.to_inline_css().contains("mask-image: none"), "{}", mask_clr.to_inline_css());

    let sc = parse_classes("scale-100 scale-x-50").unwrap();
    assert_eq!(sc.get_scale_x(), Some(0.5));
    assert_eq!(sc.get_scale_y(), Some(1.0));
    let sc_none = parse_classes("scale-x-50 scale-none").unwrap();
    assert!(sc_none.as_style_ref().scale_none());
    assert_eq!(sc_none.get_scale_x(), None);

    let tr = parse_classes("translate-2 translate-x-4").unwrap();
    assert_eq!(tr.get_translate_x(), Some(BgCoord::Px(16.0)));
    assert_eq!(tr.get_translate_y(), Some(BgCoord::Px(8.0)));

    let sk = parse_classes("skew-6 skew-x-12").unwrap();
    assert_eq!(sk.get_skew_x(), Some(12.0));
    assert_eq!(sk.get_skew_y(), Some(6.0));

    let trunc_vis = parse_classes("truncate overflow-visible").unwrap();
    assert_eq!(trunc_vis.as_style_ref().overflow_x(), Some(Overflow::Visible));
    assert_eq!(trunc_vis.as_style_ref().overflow_y(), Some(Overflow::Visible));
    let trunc_css = trunc_vis.to_inline_css();
    assert!(!trunc_css.contains("overflow: hidden"), "{trunc_css}");

    // F-09: `needs_evaluation()` scans `pseudo_decls()`, and `evaluate()` filters/strips `media_vp` on pseudo_slice
    let vp_md_dark = ViewportResolveCtx {
        width: 800.0,
        is_dark: true,
        direction: IssDirection::Rtl,
        reduced_motion: true,
        ..ViewportResolveCtx::default()
    };
    let ps = parse_classes("bg-black md:before:bg-red-500 dark:after:bg-blue-500").unwrap();
    let ps_ref = evaluate_ref(ps.as_style_ref(), &EvalCtx::from_viewport(&vp_md_dark));
    let empty_sctx = SelectorEvalContext::new();
    let before_s = ps_ref
        .resolve_pseudo_style(PseudoElement::Before, &empty_sctx)
        .expect("md:before: must be evaluated & stripped by evaluate_ref");
    assert_eq!(before_s.get_bg(), Some(palette::RED_500));
    let after_s = ps_ref
        .resolve_pseudo_style(PseudoElement::After, &empty_sctx)
        .expect("dark:after: must be evaluated & stripped by evaluate_ref");
    assert_eq!(after_s.get_bg(), Some(palette::BLUE_500));

    let ps_media = parse_classes(
        "before:content-['a'] rtl:before:content-['b'] motion-reduce:before:opacity-0",
    )
    .unwrap();
    let ps_media_res = ps_media.resolve_viewport(&vp_md_dark);
    let ps_before = ps_media_res
        .as_style_ref()
        .resolve_pseudo_style(PseudoElement::Before, &empty_sctx)
        .expect("before pseudo must evaluate & strip media_vp");
    assert_eq!(ps_before.as_style_ref().content_str(), Some("b"));
    assert_eq!(ps_before.as_style_ref().opacity(), Some(0.0));

    // F-11: VariantBuilder fluent parity with base IssStyle + logical start_auto/end_auto/border_s_*
    let vb_pad = IssStyle::EMPTY.hover(|s| s.pl(2).p(4));
    let vb_pad_css = vb_pad.as_style_ref().resolve_with_states(800.0, false, VariantKey::HOVER);
    assert_eq!(vb_pad_css.resolved_padding(), [16.0, 16.0, 16.0, 16.0]);

    let vb_col = IssStyle::EMPTY.md(|s| s.col_span(3).col_start(2));
    let vb_col_r = vb_col.resolve_for_width(800.0);
    assert_eq!(vb_col_r.as_style_ref().grid_col_start(), Some(GridLine::Line(2)));

    let b_log = IssStyle::new().start_auto().border_s_color(palette::RED_500);
    assert!(b_log.hot.features.contains(FeatureFlags::HAS_LOGICAL_PROPS));
    let b_log_rtl = b_log.resolve_viewport(&vp_md_dark);
    assert_eq!(b_log_rtl.as_style_ref().pos_right(), Some(IssOffset::Auto));
    assert_eq!(b_log_rtl.as_style_ref().pos_left(), None);
    assert_eq!(b_log_rtl.as_style_ref().border_side_colors()[1], Some(palette::RED_500));

    // F-13: Conditional/important `@container/<name>` + clearing `container_name()` on `@container-normal`
    let cq_md = parse_classes("md:@container/sidebar").unwrap();
    assert!(!cq_md.resolve_for_width(480.0).is_query_container());
    assert!(cq_md.resolve_for_width(800.0).is_query_container());
    let cq_imp = parse_classes("@container/sidebar!").unwrap();
    assert!(cq_imp.is_query_container());
    assert_eq!(cq_imp.as_style_ref().container_name(), Some("sidebar"));

    let cq_norm = parse_classes("@container/card md:@container-normal")
        .unwrap()
        .resolve_for_width(800.0);
    assert!(!cq_norm.is_query_container());
    assert_eq!(cq_norm.as_style_ref().container_name(), None);

    // F-14: `merge_css_cascade` preserves prior `.merge()` layers, and builder avoids cross-family bump
    let ab = parse_classes("pl-4").unwrap().merge(parse_classes("p-2").unwrap());
    assert_eq!(ab.as_style_ref().pad_left(), Some(8.0));
    let ab_css = IssStyle::EMPTY.merge_css_cascade(ab);
    assert_eq!(ab_css.as_style_ref().pad_left(), Some(8.0));

    let unrelated = IssStyle::new().text_sm().p(4);
    assert_eq!(unrelated.decls.max_layer(), 0, "unrelated text_sm().p(4) must not bump max_layer");
}
