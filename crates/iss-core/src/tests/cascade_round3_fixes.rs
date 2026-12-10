//! Permanent regression tests for all Round 3 cold-audit fixes (`P0-1`..`P0-7`, `P1-1`..`P1-7`).

use crate::{
    evaluate, evaluate_pseudo, forward_nested_inherited, palette, parse_classes, BgCoord, BgSize,
    BorderStyle, ContainerType, Cursor, EvalCtx, GridLine, GridTemplate, IssDirection, IssStyle,
    IssTheme, MixBlendMode, NodeStateFlags, Overflow, PseudoElement, SelectorEvalContext,
    ShadowColor, SvgPaint, TextOverflow, TextTransform, UserSelect, VariantKey, ViewportResolveCtx,
    WhiteSpace,
};

#[test]
fn r3_p0_1_resets_3token_merge_css_cascade_and_variant_builder() {
    // 1. Single-string 3-token reset + reapply without lookback hack
    let sc = parse_classes("scale-x-50 scale-none scale-100").unwrap();
    assert!(!sc.as_style_ref().scale_none());
    assert_eq!(sc.get_scale_x(), Some(1.0));
    assert_eq!(sc.get_scale_y(), Some(1.0));

    let tr = parse_classes("translate-x-4 translate-none translate-8").unwrap();
    assert!(!tr.as_style_ref().translate_none());
    assert_eq!(tr.get_translate_x(), Some(BgCoord::Px(32.0)));
    assert_eq!(tr.get_translate_y(), Some(BgCoord::Px(32.0)));

    let mk = parse_classes("mask-t-from-50% mask-none mask-linear-45").unwrap();
    let mk_css = mk.to_inline_css();
    assert!(!mk_css.contains("mask-image: none"), "{mk_css}");
    assert!(mk_css.contains("linear-gradient(45deg"), "{mk_css}");

    // 2. merge_css_cascade resets
    let sc_css = parse_classes("scale-x-50")
        .unwrap()
        .merge_css_cascade(parse_classes("scale-none").unwrap());
    assert!(sc_css.as_style_ref().scale_none());
    assert_eq!(sc_css.get_scale_x(), None);

    let tf_css = parse_classes("transform-[rotate(45deg)]")
        .unwrap()
        .merge_css_cascade(parse_classes("transform-none").unwrap());
    assert!(tf_css.as_style_ref().transform_none());
    assert_eq!(
        tf_css
            .as_style_ref()
            .text_strings()
            .and_then(|s| s.get(crate::TextStrSlot::TransformCustom)),
        None
    );

    // 3. VariantBuilder reset
    let vb = IssStyle::new().hover(|s| s.scale_x(0.5).scale_none());
    let vb_res = vb.as_style_ref().resolve_with_states(800.0, false, VariantKey::HOVER);
    assert!(vb_res.scale_none());
    assert_eq!(vb_res.scale_x(), None);
}

#[test]
fn r3_p0_2_drop_shadow_theme_var_and_truncate_property_order() {
    let theme = IssTheme::new().color("--c", palette::BLUE_500);

    // 1. drop-shadow-(--c) followed by filter-none must clear drop shadow
    let fn_s = parse_classes("drop-shadow-(--c) filter-none")
        .unwrap()
        .as_style_ref()
        .resolve_theme(&theme);
    assert!(fn_s.as_style_ref().filter_none());
    assert_eq!(
        fn_s.as_style_ref()
            .cold_filters()
            .and_then(|f| f.drop_shadow_color()),
        None
    );

    // 2. drop-shadow-md drop-shadow-(--c) drop-shadow-red-500 -> red wins over earlier theme var
    let ds_s = parse_classes("drop-shadow-md drop-shadow-(--c) drop-shadow-red-500")
        .unwrap()
        .as_style_ref()
        .resolve_theme(&theme);
    assert_eq!(
        ds_s.as_style_ref()
            .cold_filters()
            .and_then(|f| f.drop_shadow_color()),
        Some(ShadowColor::Color(palette::RED_500))
    );

    // 3. text-clip truncate & whitespace-normal truncate -> truncate wins
    let tc = parse_classes("text-clip truncate").unwrap();
    assert!(tc.is_truncate());
    assert_eq!(tc.as_style_ref().text_overflow(), Some(TextOverflow::Ellipsis));
    assert_eq!(tc.as_style_ref().white_space(), Some(WhiteSpace::Nowrap));
    assert_eq!(tc.as_style_ref().overflow_x(), Some(Overflow::Hidden));

    let wn = parse_classes("whitespace-normal truncate").unwrap();
    assert!(wn.is_truncate());
    assert_eq!(wn.as_style_ref().white_space(), Some(WhiteSpace::Nowrap));

    // 4. truncate overflow-visible keeps overflow: visible; overflow-visible truncate sets hidden
    let tv = parse_classes("truncate overflow-visible").unwrap();
    assert_eq!(tv.as_style_ref().overflow_x(), Some(Overflow::Visible));
    assert_eq!(tv.as_style_ref().overflow_y(), Some(Overflow::Visible));

    let vt = parse_classes("overflow-visible truncate").unwrap();
    assert_eq!(vt.as_style_ref().overflow_x(), Some(Overflow::Hidden));
    assert_eq!(vt.as_style_ref().overflow_y(), Some(Overflow::Hidden));
}

#[test]
fn r3_p0_3_p1_1_p1_2_css_emission_merge_layer_important_rtl_and_mixed_logical() {
    // P0-3.1: ps-4! merged with p-6! must NOT emit padding-inline-start after padding: 24px !important
    let imp_p = parse_classes("ps-4!")
        .unwrap()
        .merge(parse_classes("p-6!").unwrap());
    assert_eq!(imp_p.as_style_ref().resolved_padding(), [24.0; 4]);
    let imp_css = imp_p.to_inline_css();
    assert!(imp_css.contains("padding: 24px !important"), "{imp_css}");
    assert!(!imp_css.contains("padding-inline-start"), "{imp_css}");

    // P0-3.2: hover:ps-4 merged with hover:p-6 -> no padding-inline-start overriding padding: 24px
    let hov_p = parse_classes("hover:ps-4")
        .unwrap()
        .merge(parse_classes("hover:p-6").unwrap());
    let hov_rules = hov_p.to_css_rules(".x").join("\n");
    assert!(hov_rules.contains("padding: 24px"), "{hov_rules}");
    assert!(!hov_rules.contains("padding-inline-start"), "{hov_rules}");

    // P0-3.3: hover:pl-(--a) merged with hover:p-6 -> concrete p-6 wins over var(--a)
    let hov_var = parse_classes("hover:pl-(--a)")
        .unwrap()
        .merge(parse_classes("hover:p-6").unwrap());
    let hov_var_rules = hov_var.to_css_rules(".x").join("\n");
    assert!(hov_var_rules.contains("padding: 24px"), "{hov_var_rules}");
    assert!(!hov_var_rules.contains("var(--a)"), "{hov_var_rules}");

    // P0-3.4: hover:w-10 hover:size-(--s) and w-10! size-(--s)! -> w-10 wins over size-(--s)
    let hov_sz = parse_classes("hover:w-10 hover:size-(--s)")
        .unwrap()
        .to_css_rules(".x")
        .join("\n");
    assert!(hov_sz.contains("width: 40px"), "{hov_sz}");
    assert!(!hov_sz.contains("width: var(--s)"), "{hov_sz}");
    assert!(hov_sz.contains("height: var(--s)"), "{hov_sz}");

    let imp_sz = parse_classes("w-10! size-(--s)!").unwrap().to_inline_css();
    assert!(imp_sz.contains("width: 40px !important"), "{imp_sz}");
    assert!(!imp_sz.contains("width: var(--s)"), "{imp_sz}");
    assert!(imp_sz.contains("height: var(--s) !important"), "{imp_sz}");

    // P1-1.1: bg-red-500 bg-(--my-bg)! -> single background-color: var(--my-bg) !important
    let dup_bg = parse_classes("bg-red-500 bg-(--my-bg)!")
        .unwrap()
        .to_inline_css();
    assert_eq!(
        dup_bg.matches("background-color:").count(),
        1,
        "must not duplicate background-color: {dup_bg}"
    );
    assert!(
        dup_bg.contains("background-color: var(--my-bg) !important"),
        "{dup_bg}"
    );

    // P1-1.2: border-2 border-(--c)! and bg-linear-to-r from-(--a)! to-(--b)!
    let imp_bc = parse_classes("border-2 border-(--c)!")
        .unwrap()
        .to_inline_css();
    assert!(
        !imp_bc.contains("border-color: currentColor"),
        "spurious currentColor: {imp_bc}"
    );
    assert!(
        imp_bc.contains("border-color: var(--c) !important"),
        "{imp_bc}"
    );

    let imp_grad = parse_classes("bg-linear-to-r from-(--a)! to-(--b)!")
        .unwrap()
        .to_inline_css();
    assert!(imp_grad.contains("var(--a)"), "{imp_grad}");
    assert!(imp_grad.contains("var(--b)"), "{imp_grad}");

    // P1-1.3: ps-4! resolved in RTL -> padding-right: 16px !important, no padding-inline-start
    let rtl_vp = ViewportResolveCtx {
        width: 800.0,
        direction: IssDirection::Rtl,
        ..ViewportResolveCtx::default()
    };
    let rtl_imp = parse_classes("ps-4!")
        .unwrap()
        .resolve_viewport(&rtl_vp)
        .to_inline_css();
    assert!(
        rtl_imp.contains("padding-right: 16px !important"),
        "{rtl_imp}"
    );
    assert!(!rtl_imp.contains("padding-inline-start"), "{rtl_imp}");

    // P1-2.1: border-red-500 border-t-blue-500 (no width) preserves uniform border-color
    let bc_mix = parse_classes("border-red-500 border-t-blue-500")
        .unwrap()
        .to_inline_css();
    assert!(bc_mix.contains("border-color: #fb2c36"), "{bc_mix}");
    assert!(bc_mix.contains("border-top-color: #2b7fff"), "{bc_mix}");

    // P1-2.2: border-2 border-red-500 border-s-blue-500 emits physical left + logical inline-start
    let bc_log = parse_classes("border-2 border-red-500 border-s-blue-500")
        .unwrap()
        .to_inline_css();
    assert!(bc_log.contains("border-left-color: #fb2c36"), "{bc_log}");
    assert!(
        bc_log.contains("border-inline-start-color: #2b7fff"),
        "{bc_log}"
    );

    // P1-2.3: scroll-ms-4 scroll-ml-2 and scroll-ps-4 scroll-pl-2 preserve both logical & physical
    let sm_css = parse_classes("scroll-ms-4 scroll-ml-2")
        .unwrap()
        .to_inline_css();
    assert!(
        sm_css.contains("scroll-margin-inline-start: 16px"),
        "{sm_css}"
    );
    assert!(sm_css.contains("scroll-margin-left: 8px"), "{sm_css}");

    let sp_css = parse_classes("scroll-ps-4 scroll-pl-2")
        .unwrap()
        .to_inline_css();
    assert!(
        sp_css.contains("scroll-padding-inline-start: 16px"),
        "{sp_css}"
    );
    assert!(sp_css.contains("scroll-padding-left: 8px"), "{sp_css}");
}

#[test]
fn r3_p0_4_snapshot_overlay_per_field_all_9_cold_slabs_and_css_cascade() {
    let drop_ctx = EvalCtx {
        drop_resolved_decls: true,
        ..EvalCtx::default()
    };
    let snap = |cls: &str| {
        let s = parse_classes(cls).unwrap();
        evaluate(&s.as_style_ref(), &drop_ctx)
    };

    // 1. ColdTypography
    let m_typo = parse_classes("underline uppercase tracking-wide")
        .unwrap()
        .merge(snap("text-ellipsis"));
    assert!(m_typo.as_style_ref().decoration_line().has_any_line());
    assert_eq!(m_typo.as_style_ref().text_transform(), Some(TextTransform::Uppercase));
    assert!(m_typo.as_style_ref().letter_spacing().is_some());
    assert_eq!(m_typo.as_style_ref().text_overflow(), Some(TextOverflow::Ellipsis));

    // 2. ColdFilters
    let m_filt = parse_classes("blur-sm")
        .unwrap()
        .merge(snap("brightness-125"));
    assert!(m_filt.as_style_ref().filter_blur().is_some());
    assert_eq!(m_filt.as_style_ref().filter_brightness(), Some(1.25));

    // 3. ColdTransforms
    let m_tr = parse_classes("scale-110")
        .unwrap()
        .merge(snap("rotate-45"));
    assert_eq!(m_tr.get_scale_x(), Some(1.1));
    assert_eq!(m_tr.get_rotate(), Some(45.0));

    // 4. ColdInteractivity
    let m_ia = parse_classes("cursor-pointer")
        .unwrap()
        .merge(snap("select-none"));
    assert_eq!(m_ia.as_style_ref().cursor(), Some(Cursor::Pointer));
    assert_eq!(m_ia.as_style_ref().user_select(), Some(UserSelect::None));

    // 5. ColdBorderOutline
    let m_bo = parse_classes("border-dashed")
        .unwrap()
        .merge(snap("outline-2"));
    assert_eq!(m_bo.as_style_ref().border_style(), Some(BorderStyle::Dashed));
    assert_eq!(m_bo.as_style_ref().outline_width(), Some(2.0));

    // 6. ColdGrid
    let m_grid = parse_classes("grid-cols-3")
        .unwrap()
        .merge(snap("col-span-2"));
    assert_eq!(
        m_grid.as_style_ref().grid_template_columns(),
        Some(GridTemplate::RepeatEqual(3))
    );
    assert_eq!(m_grid.as_style_ref().grid_col_start(), Some(GridLine::Span(2)));

    // 7. ColdMotionSvg
    let m_mo = parse_classes("duration-300")
        .unwrap()
        .merge(snap("fill-red-500"));
    assert_eq!(m_mo.as_style_ref().transition_duration_ms(), Some(300.0));
    assert_eq!(
        m_mo.as_style_ref().svg_fill(),
        Some(SvgPaint::Color(palette::RED_500))
    );

    // 8. ColdEffects
    let m_ef = parse_classes("shadow-red-500")
        .unwrap()
        .merge(snap("mix-blend-multiply"));
    assert_eq!(
        m_ef.as_style_ref().shadow_color(),
        Some(ShadowColor::Color(palette::RED_500))
    );
    assert_eq!(
        m_ef.as_style_ref().mix_blend_mode(),
        Some(MixBlendMode::Multiply)
    );

    // 9. ColdBackground
    let m_bg = parse_classes("bg-linear-to-r from-red-500")
        .unwrap()
        .merge(snap("bg-cover"));
    assert_eq!(
        m_bg.as_style_ref().cold_bg().and_then(|b| b.from_color()),
        Some(palette::RED_500)
    );
    assert_eq!(m_bg.as_style_ref().bg_size(), Some(BgSize::Cover));

    // 10. merge_css_cascade onto snapshot-only style preserves longhands
    let snap_px4 = snap("px-4");
    let merged_css = snap_px4.merge_css_cascade(parse_classes("p-6").unwrap());
    assert_eq!(
        merged_css.as_style_ref().resolved_padding(),
        [24.0, 16.0, 24.0, 16.0]
    );
}

#[test]
fn r3_p0_6_p0_7_cascade_key_tailwind_v4_order_and_parent_child_specificity() {
    // P0-6.1: responsive / container / dark / motion-reduce combined with hover beats plain active (same CSS specificity)
    let md_hov = parse_classes("md:hover:bg-blue-500 active:bg-red-500").unwrap();
    let res = md_hov.as_style_ref().resolve_with_states(
        800.0,
        false,
        VariantKey::HOVER.union(VariantKey::ACTIVE),
    );
    assert_eq!(res.bg(), Some(palette::BLUE_500));

    let dark_hov = parse_classes("dark:hover:bg-blue-500 active:bg-red-500").unwrap();
    let res_d = dark_hov.as_style_ref().resolve_with_states(
        800.0,
        true,
        VariantKey::HOVER.union(VariantKey::ACTIVE),
    );
    assert_eq!(res_d.bg(), Some(palette::BLUE_500));

    let mut sctx_cq = SelectorEvalContext::new();
    sctx_cq.viewport_width = Some(800.0);
    sctx_cq.container_width = Some(500.0);
    sctx_cq.self_states = NodeStateFlags::HOVER.union(NodeStateFlags::ACTIVE);
    sctx_cq.reduced_motion = true;
    sctx_cq.group_states = NodeStateFlags::HOVER.union(NodeStateFlags::ACTIVE);
    sctx_cq.ancestor_states = NodeStateFlags::HOVER;
    sctx_cq.is_dark = Some(true);

    let cq_hov = parse_classes("@md:hover:bg-blue-500 active:bg-red-500").unwrap();
    assert_eq!(
        cq_hov.resolve_with_selector_ctx(&sctx_cq).get_bg(),
        Some(palette::BLUE_500)
    );

    let mr_hov = parse_classes("motion-reduce:hover:bg-blue-500 active:bg-red-500").unwrap();
    assert_eq!(
        mr_hov.resolve_with_selector_ctx(&sctx_cq).get_bg(),
        Some(palette::BLUE_500)
    );

    let grp_md = parse_classes("md:group-hover:bg-blue-500 group-active:bg-red-500").unwrap();
    assert_eq!(
        grp_md.resolve_with_selector_ctx(&sctx_cq).get_bg(),
        Some(palette::BLUE_500)
    );

    // P0-6.2: mobile-first responsive cascade (`lg:` beats `motion-reduce:sm:`, `@lg:` beats `motion-reduce:@sm:`)
    let mut sctx_lg = sctx_cq.clone();
    sctx_lg.viewport_width = Some(1200.0);
    sctx_lg.container_width = Some(600.0);
    let mr_sm_lg = parse_classes("motion-reduce:sm:bg-red-500 lg:bg-blue-500").unwrap();
    assert_eq!(
        mr_sm_lg.resolve_with_selector_ctx(&sctx_lg).get_bg(),
        Some(palette::BLUE_500)
    );

    let mr_cq = parse_classes("motion-reduce:@sm:bg-red-500 @lg:bg-blue-500").unwrap();
    assert_eq!(
        mr_cq.resolve_with_selector_ctx(&sctx_lg).get_bg(),
        Some(palette::BLUE_500)
    );

    // P0-6.3: zero-specificity `in-hover:` loses to `md:`, `@md:`, `dark:`, `motion-reduce:`
    for cls in [
        "in-hover:bg-red-500 md:bg-blue-500",
        "in-hover:bg-red-500 @md:bg-blue-500",
        "in-hover:bg-red-500 dark:bg-blue-500",
        "in-hover:bg-red-500 motion-reduce:bg-blue-500",
    ] {
        let s = parse_classes(cls).unwrap();
        assert_eq!(
            s.resolve_with_selector_ctx(&sctx_cq).get_bg(),
            Some(palette::BLUE_500),
            "expected blue for `{cls}`"
        );
    }

    // P0-7: Tailwind CSS v4 emits `*:` as `:is(& > *)` and `**:` as `:is(& *)` with (0,1,0)
    // class specificity (never zero-specificity `:where(.p)`).
    let parent_hov_css = parse_classes("hover:*:bg-red-500")
        .unwrap()
        .to_css_rules(".p")
        .join("\n");
    assert!(
        parent_hov_css.starts_with(":is(.p:is(:hover, .iss-hover) > *)"),
        "{parent_hov_css}"
    );
    assert!(
        !parent_hov_css.contains(":where(.p"),
        "parent-scoped hover:* must not zero specificity with :where: {parent_hov_css}"
    );
    let plain_child_css = parse_classes("*:bg-red-500")
        .unwrap()
        .to_css_rules(".p")
        .join("\n");
    assert!(plain_child_css.starts_with(":is(.p > *)"), "{plain_child_css}");
}

#[test]
fn r3_p1_3_p1_4_p1_5_p1_6_p1_7_pseudo_bucket_container_builder_nested_and_pseudo_eval() {
    // P1-3: host & pseudo decls must not cross-pollute merge_layer in recompute_retained_cascade
    let mixed_hp = parse_classes("hover:px-4 dark:hover:before:p-2")
        .unwrap()
        .resolve_dark(true);
    assert_eq!(
        mixed_hp.decls.max_layer(),
        0,
        "host hover:px-4 and dark:hover:before:p-2 must not cross-pollute max_layer"
    );

    // P1-4.1: conditional @container/sidebar does not leak name below md
    let cq_cond = parse_classes("@container md:@container/sidebar").unwrap();
    let cq_400 = cq_cond.resolve_for_width(400.0);
    assert_eq!(cq_400.container_type(), ContainerType::InlineSize);
    assert_eq!(cq_400.container_name(), None);
    let cq_800 = cq_cond.resolve_for_width(800.0);
    assert_eq!(cq_800.container_type(), ContainerType::InlineSize);
    assert_eq!(cq_800.container_name(), Some("sidebar"));

    // P1-4.2: !important @container overrides survive merge with non-important @container / @container-normal
    let imp_norm = parse_classes("@container-normal!")
        .unwrap()
        .merge(parse_classes("@container").unwrap());
    assert_eq!(imp_norm.container_type(), ContainerType::Normal);

    let imp_cont = parse_classes("@container!")
        .unwrap()
        .merge(parse_classes("@container-normal").unwrap());
    assert_eq!(imp_cont.container_type(), ContainerType::InlineSize);

    // P1-5.1: VariantBuilder::children(|s| s.hover(...)) matches *:hover:text-white
    let vb_ch = IssStyle::new().children(|s| s.hover(|s| s.text_color(palette::WHITE)));
    let tw_ch = parse_classes("*:hover:text-white").unwrap();
    assert_eq!(vb_ch.to_css_rules(".p"), tw_ch.to_css_rules(".p"));

    // P1-5.2: snapshot-only .important(|s| s.hover(|s| s.bg(...))) does not leak onto base snapshot
    let drop_ctx = EvalCtx {
        drop_resolved_decls: true,
        ..EvalCtx::default()
    };
    let snap_only = evaluate(&parse_classes("p-4").unwrap().as_style_ref(), &drop_ctx);
    let snap_imp_hov = snap_only.important(|s| s.hover(|s| s.bg(palette::RED_500)));
    assert_eq!(snap_imp_hov.get_bg(), None);
    let snap_imp_hov_active = snap_imp_hov
        .as_style_ref()
        .resolve_with_states(800.0, false, VariantKey::HOVER);
    assert_eq!(snap_imp_hov_active.bg(), Some(palette::RED_500));

    // P1-5.3: base vs VariantBuilder shorthand parity
    let base_p = IssStyle::new().px(2).p(4);
    let hov_p_src = IssStyle::new().hover(|s| s.px(2).p(4));
    let hov_p = hov_p_src
        .as_style_ref()
        .resolve_with_states(800.0, false, VariantKey::HOVER);
    assert_eq!(base_p.as_style_ref().resolved_padding(), [16.0; 4]);
    assert_eq!(hov_p.resolved_padding(), [16.0; 4]);

    // P1-6.1: multi-combinator **:*: CSS + runtime forwarding
    let nested = parse_classes("**:*:bg-red-500").unwrap();
    let nested_css = nested.to_css_rules(".p").join("\n");
    assert!(nested_css.starts_with(":is(.p * > *)"), "{nested_css}");

    let pctx = SelectorEvalContext::new();
    let desc_ops = nested.as_style_ref().descendant_entries_for_ctx(&pctx);
    assert_eq!(desc_ops.len(), 1);
    let mut direct_ops = Vec::new();
    forward_nested_inherited(&desc_ops, &pctx, true, &mut direct_ops);
    assert_eq!(direct_ops.len(), 1);
    let child_eval = evaluate(
        &IssStyle::EMPTY.as_style_ref(),
        &EvalCtx {
            selector_ctx: Some(&pctx),
            direct_decls: &direct_ops,
            ..EvalCtx::default()
        },
    );
    assert_eq!(child_eval.get_bg(), Some(palette::RED_500));

    // P1-6.2: light parent with *:dark:bg-slate-900 forwards SelfState(Dark) to dark_scope child
    let star_dark = parse_classes("*:dark:bg-slate-900").unwrap();
    let mut light_parent = SelectorEvalContext::new();
    light_parent.is_dark = Some(false);
    let mut dark_child = SelectorEvalContext::new();
    dark_child.is_dark = Some(true);

    let parent_direct = star_dark
        .as_style_ref()
        .direct_child_entries_for_ctx(&light_parent);
    assert_eq!(
        parent_direct.len(),
        1,
        "*:dark:* must not be dropped by light parent"
    );
    let child_light_res = evaluate(
        &IssStyle::EMPTY.as_style_ref(),
        &EvalCtx {
            selector_ctx: Some(&light_parent),
            is_dark: Some(false),
            direct_decls: &parent_direct,
            ..EvalCtx::default()
        },
    );
    assert_eq!(child_light_res.get_bg(), None);
    let child_dark_res = evaluate(
        &IssStyle::EMPTY.as_style_ref(),
        &EvalCtx {
            selector_ctx: Some(&dark_child),
            is_dark: Some(true),
            direct_decls: &parent_direct,
            ..EvalCtx::default()
        },
    );
    assert_eq!(child_dark_res.get_bg(), Some(palette::SLATE_900));

    // P1-7.1: evaluate_pseudo must reject non-media/non-vp atoms when selector_ctx is None,
    // and evaluate ctx.media_vp even when selector_ctx is Some
    let first_before = parse_classes("first:before:bg-red-500").unwrap();
    let vp = ViewportResolveCtx {
        width: 800.0,
        reduced_motion: true,
        ..ViewportResolveCtx::default()
    };
    let no_sctx = evaluate_pseudo(
        &first_before.as_style_ref(),
        &EvalCtx {
            pseudo: Some(PseudoElement::Before),
            media_vp: Some(&vp),
            viewport_width: Some(800.0),
            ..EvalCtx::default()
        },
    );
    assert!(
        no_sctx.is_none(),
        "first:before: must not falsely match when selector_ctx is None"
    );

    let mr_before = parse_classes("motion-reduce:before:bg-blue-500").unwrap();
    let default_sctx = SelectorEvalContext::new(); // reduced_motion == false
    let with_vp = evaluate_pseudo(
        &mr_before.as_style_ref(),
        &EvalCtx {
            pseudo: Some(PseudoElement::Before),
            selector_ctx: Some(&default_sctx),
            media_vp: Some(&vp),
            ..EvalCtx::default()
        },
    );
    assert_eq!(
        with_vp.and_then(|s| s.get_bg()),
        Some(palette::BLUE_500),
        "ctx.media_vp must be evaluated even when selector_ctx is Some"
    );

    // P1-7.2: evaluate() with drop_resolved_decls: true resolves @theme on owned pseudo_slice
    let theme = IssTheme::new()
        .color("--muted", palette::SLATE_400)
        .color("--accent", palette::INDIGO_500);
    let theme_refs = [&theme];
    let inp_style =
        parse_classes("bg-white placeholder:text-(--muted) selection:bg-(--accent)").unwrap();
    let drop_themed = evaluate(
        &inp_style.as_style_ref(),
        &EvalCtx {
            themes: Some(&theme_refs),
            drop_resolved_decls: true,
            ..EvalCtx::default()
        },
    );
    let ph = drop_themed
        .resolve_pseudo_style(PseudoElement::Placeholder, &default_sctx)
        .expect("placeholder pseudo must survive drop_resolved_decls with resolved theme");
    assert_eq!(ph.get_text_color(), Some(palette::SLATE_400));
    let sel = drop_themed
        .resolve_pseudo_style(PseudoElement::Selection, &default_sctx)
        .expect("selection pseudo must survive drop_resolved_decls with resolved theme");
    assert_eq!(sel.get_bg(), Some(palette::INDIGO_500));
}
