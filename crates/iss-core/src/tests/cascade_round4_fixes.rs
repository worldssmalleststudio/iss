//! Permanent regression tests for all Round 4 cold-audit cascade fixes (P1-1..P1-7, P2-1..P2-2).

use crate::{
    evaluate, palette, parse_classes, AnimationPreset, BgColorKeyword, BorderColorKeyword, Cursor,
    Display, EvalCtx, FontFamily, FontWeight, IssDirection, IssTheme, IssThemeMode,
    NodeStateFlags, PseudoElement, SelectorEvalContext, TextColorKeyword, ViewportResolveCtx,
};

#[test]
fn round4_p1_1_mask_none_clears_all_prior_mask_fields() {
    // 1. mask-t-from-20% mask-none mask-r-from-50% must NOT leak prior top stop (`20%`)
    let s1 = parse_classes("mask-t-from-20% mask-none mask-r-from-50%").unwrap();
    let css1 = s1.to_inline_css();
    assert!(
        !css1.contains("20%"),
        "mask-none must clear prior mask-t-from-20% stop: {css1}"
    );
    assert!(
        css1.contains("50%") || css1.contains("to right"),
        "later mask-r-from-50% must apply cleanly: {css1}"
    );

    // 2. mask-radial-circle mask-radial-closest-side mask-radial-at-top-left mask-none mask-radial
    //    must NOT leak stale circle / closest-side / top-left radial metadata!
    let s2 = parse_classes(
        "mask-radial-circle mask-radial-closest-side mask-radial-at-top-left mask-none mask-radial",
    )
    .unwrap();
    let s2_ref = s2.as_style_ref();
    let ef2 = s2_ref.cold_effects().unwrap();
    assert_eq!(ef2.mask_radial_shape(), None);
    assert_eq!(ef2.mask_radial_extent(), None);
    assert_eq!(ef2.mask_radial_at_x(), None);
    assert_eq!(ef2.mask_radial_at_y(), None);
    let css2 = s2.to_inline_css();
    assert!(
        !css2.contains("circle") && !css2.contains("closest-side"),
        "mask-none must clear prior radial shape/extent/position: {css2}"
    );

    // 3. mask-linear-45 mask-none mask-linear-from-30% must NOT leak stale 45deg angle
    let s3 = parse_classes("mask-linear-45 mask-none mask-linear-from-30%").unwrap();
    let s3_ref = s3.as_style_ref();
    let ef3 = s3_ref.cold_effects().unwrap();
    assert_eq!(ef3.mask_linear_angle(), None);

    // 4. Snapshot overlay with mask-none also clears radial shape/extent/position on dst
    let sctx = SelectorEvalContext::new();
    let drop_ctx = EvalCtx::from_selector_ctx(&sctx).with_drop_resolved_decls(true);
    let base_radial = evaluate(
        &parse_classes("mask-radial-circle mask-radial-closest-side mask-radial-at-top-left")
            .unwrap()
            .as_style_ref(),
        &drop_ctx,
    );
    let overlay_none = evaluate(
        &parse_classes("mask-none").unwrap().as_style_ref(),
        &drop_ctx,
    );
    let merged = base_radial.merge(&overlay_none);
    let merged_ref = merged.as_style_ref();
    let efm = merged_ref.cold_effects().unwrap();
    assert_eq!(efm.mask_radial_shape(), None);
    assert_eq!(efm.mask_radial_extent(), None);
    assert_eq!(efm.mask_radial_at_x(), None);
    assert_eq!(efm.mask_radial_at_y(), None);
}

#[test]
fn round4_p1_2_and_p2_1_theme_var_css_dedupe_logical_order_and_quoted_important_split() {
    // 1. Two ThemeVars for the same property: only the later winner emits!
    let css_dup = parse_classes("bg-(--a) bg-(--b)").unwrap().to_inline_css();
    assert!(
        !css_dup.contains("var(--a)"),
        "earlier bg-(--a) must be suppressed by bg-(--b): {css_dup}"
    );
    assert!(
        css_dup.contains("background-color: var(--b)"),
        "later bg-(--b) must emit: {css_dup}"
    );

    // 2. Physical shorthand ThemeVar followed by concrete logical longhand:
    //    shorthand ThemeVar MUST emit BEFORE the logical longhand!
    let css_pad = parse_classes("p-(--gap) ps-4").unwrap().to_inline_css();
    let idx_p = css_pad
        .find("padding: var(--gap)")
        .unwrap_or_else(|| panic!("expected `padding: var(--gap)` in: {css_pad}"));
    let idx_ps = css_pad
        .find("padding-inline-start: 16px")
        .unwrap_or_else(|| panic!("expected `padding-inline-start: 16px` in: {css_pad}"));
    assert!(
        idx_p < idx_ps,
        "padding: var(--gap) MUST precede padding-inline-start: 16px: {css_pad}"
    );

    let css_m = parse_classes("m-(--g) ms-4").unwrap().to_inline_css();
    let idx_m = css_m
        .find("margin: var(--g)")
        .unwrap_or_else(|| panic!("expected `margin: var(--g)` in: {css_m}"));
    let idx_ms = css_m
        .find("margin-inline-start: 16px")
        .unwrap_or_else(|| panic!("expected `margin-inline-start: 16px` in: {css_m}"));
    assert!(
        idx_m < idx_ms,
        "margin: var(--g) MUST precede margin-inline-start: 16px: {css_m}"
    );

    let css_bw = parse_classes("border-(length:--w) border-s-4")
        .unwrap()
        .to_inline_css();
    let idx_bw = css_bw
        .find("border-width: var(--w)")
        .unwrap_or_else(|| panic!("expected `border-width: var(--w)` in: {css_bw}"));
    let idx_bsw = css_bw
        .find("border-inline-start-width: 4px")
        .unwrap_or_else(|| panic!("expected `border-inline-start-width: 4px` in: {css_bw}"));
    assert!(
        idx_bw < idx_bsw,
        "border-width: var(--w) MUST precede border-inline-start-width: 4px: {css_bw}"
    );

    let css_rad = parse_classes("rounded-(--r) rounded-ss-lg")
        .unwrap()
        .to_inline_css();
    let idx_r = css_rad
        .find("border-radius: var(--r)")
        .unwrap_or_else(|| panic!("expected `border-radius: var(--r)` in: {css_rad}"));
    let idx_rs = css_rad
        .find("border-start-start-radius: 8px")
        .unwrap_or_else(|| panic!("expected `border-start-start-radius: 8px` in: {css_rad}"));
    assert!(
        idx_r < idx_rs,
        "border-radius: var(--r) MUST precede border-start-start-radius: 8px: {css_rad}"
    );

    let css_bc = parse_classes("border-(--c) border-s-red-500")
        .unwrap()
        .to_inline_css();
    let idx_bc = css_bc
        .find("border-color: var(--c)")
        .unwrap_or_else(|| panic!("expected `border-color: var(--c)` in: {css_bc}"));
    let idx_bsc = css_bc
        .find("border-inline-start-color: #fb2c36")
        .unwrap_or_else(|| panic!("expected `border-inline-start-color: #fb2c36` in: {css_bc}"));
    assert!(
        idx_bc < idx_bsc,
        "border-color: var(--c) MUST precede border-inline-start-color: #fb2c36: {css_bc}"
    );

    // 3. P2-1: `!important` declaration splitting MUST NOT split quoted `; ` inside `content`!
    let rules = parse_classes("before:content-['a;_b']!")
        .unwrap()
        .to_css_rules(".x")
        .join("\n");
    assert!(
        rules.contains("content: 'a; b' !important"),
        "quoted `; ` inside before:content-['a;_b']! must stay intact: {rules}"
    );
    assert!(
        !rules.contains("'a !important"),
        "quoted `; ` must not be corrupted by !important split: {rules}"
    );
}

#[test]
fn round4_p1_3_partial_evaluate_strict_associativity() {
    // 1. dark:bg-red-500 md:bg-blue-500 -> single-pass vs width-then-dark vs viewport-then-selector
    let s = parse_classes("dark:bg-red-500 md:bg-blue-500").unwrap();
    let single = s.resolve(800.0, true);
    let staged = s.resolve_for_width(800.0).resolve_dark(true);
    let vp_staged = s
        .resolve_viewport(&ViewportResolveCtx {
            width: 800.0,
            ..ViewportResolveCtx::default()
        })
        .resolve_with_selector_ctx(&SelectorEvalContext::new().with_dark(true));
    assert_eq!(single.get_bg(), Some(palette::BLUE_500));
    assert_eq!(
        staged.get_bg(),
        Some(palette::BLUE_500),
        "resolve_for_width(800).resolve_dark(true) must match resolve(800, true)"
    );
    assert_eq!(
        vp_staged.get_bg(),
        Some(palette::BLUE_500),
        "resolve_viewport(800) then dark selector must match resolve(800, true)"
    );

    // Once all deferred variants are resolved, a later `.merge(bg-green-500)` still overrides!
    let overridden = staged.merge(parse_classes("bg-green-500").unwrap());
    assert_eq!(overridden.get_bg(), Some(palette::GREEN_500));

    // 2. @md:bg-red-500 md:bg-blue-500 -> width-then-container matches single-pass
    let cq = parse_classes("@md:bg-red-500 md:bg-blue-500").unwrap();
    let cq_single = cq.resolve_with_selector_ctx(
        &SelectorEvalContext::new()
            .with_viewport_width(800.0)
            .with_container_width(500.0),
    );
    let cq_staged = cq
        .resolve_viewport(&ViewportResolveCtx {
            width: 800.0,
            ..ViewportResolveCtx::default()
        })
        .resolve_with_selector_ctx(&SelectorEvalContext::new().with_container_width(500.0));
    assert_eq!(cq_single.get_bg(), Some(palette::BLUE_500));
    assert_eq!(
        cq_staged.get_bg(),
        Some(palette::BLUE_500),
        "md: must stay above deferred @md: after resolve_viewport(800)"
    );

    // 3. in-hover:bg-red-500 md:bg-blue-500 -> width-then-in-hover matches single-pass
    let inh = parse_classes("in-hover:bg-red-500 md:bg-blue-500").unwrap();
    let inh_ctx = SelectorEvalContext::new().with_ancestor_states(NodeStateFlags::HOVER);
    let inh_staged = inh
        .resolve_for_width(800.0)
        .resolve_with_selector_ctx(&inh_ctx);
    assert_eq!(
        inh_staged.get_bg(),
        Some(palette::BLUE_500),
        "md: must stay above deferred in-hover: after resolve_for_width(800)"
    );

    // 4. Higher-specificity hover: still beats stripped md:
    let hv = parse_classes("md:bg-blue-500 hover:bg-red-500").unwrap();
    let hv_staged = hv
        .resolve_for_width(800.0)
        .resolve_with_selector_ctx(&SelectorEvalContext::new().with_self_states(NodeStateFlags::HOVER));
    assert_eq!(hv_staged.get_bg(), Some(palette::RED_500));
}

#[test]
fn round4_p1_4_and_p1_5_snapshot_merge_rtl_important_coupled_fields_and_merge_css_cascade() {
    let sctx_ltr = SelectorEvalContext::new();
    let sctx_rtl = SelectorEvalContext::new().with_direction(IssDirection::Rtl);
    let drop_ltr = EvalCtx::from_selector_ctx(&sctx_ltr).with_drop_resolved_decls(true);
    let drop_rtl = EvalCtx::from_selector_ctx(&sctx_rtl).with_drop_resolved_decls(true);

    // 1. RTL replay order bug: `tw!("ps-8").merge(&dropped_rtl_bg)` must flip `ps-8` to `pad_right = 32`!
    let dropped_rtl_bg = evaluate(
        &parse_classes("bg-blue-500").unwrap().as_style_ref(),
        &drop_rtl,
    );
    let rtl_merged = parse_classes("ps-8").unwrap().merge(&dropped_rtl_bg);
    assert_eq!(rtl_merged.as_style_ref().resolved_padding(), [0.0, 32.0, 0.0, 0.0]);
    assert_eq!(rtl_merged.get_bg(), Some(palette::BLUE_500));

    // 2. Base `!important` survives snapshot-only merges in BOTH directions
    let dropped_p2 = evaluate(&parse_classes("p-2 bg-blue-500").unwrap().as_style_ref(), &drop_ltr);
    let imp_left = parse_classes("p-4! bg-red-500!").unwrap().merge(&dropped_p2);
    assert_eq!(imp_left.as_style_ref().resolved_padding(), [16.0; 4]);
    assert_eq!(imp_left.get_bg(), Some(palette::RED_500));

    let imp_chain = dropped_p2
        .clone()
        .merge(parse_classes("p-4!").unwrap())
        .merge(parse_classes("p-2").unwrap());
    assert_eq!(imp_chain.as_style_ref().resolved_padding(), [16.0; 4]);

    // 3. Coupled-field bug 1: FontWeight::Custom (code 10) survives snapshot overlay!
    let dropped_fw = evaluate(&parse_classes("font-[550]").unwrap().as_style_ref(), &drop_ltr);
    let fw_m = parse_classes("font-bold").unwrap().merge(&dropped_fw);
    assert_eq!(fw_m.as_style_ref().font_weight(), Some(FontWeight::Custom(550)));
    let dropped_bold = evaluate(&parse_classes("font-bold").unwrap().as_style_ref(), &drop_ltr);
    let fw_m2 = dropped_fw.merge(&dropped_bold);
    assert_eq!(fw_m2.as_style_ref().font_weight(), Some(FontWeight::Bold));

    // 4. Coupled-field bug 2: Color keywords vs concrete colors clear stale counterparts!
    let dropped_bg_cur = evaluate(&parse_classes("bg-current").unwrap().as_style_ref(), &drop_ltr);
    let dropped_bg_red = evaluate(&parse_classes("bg-red-500").unwrap().as_style_ref(), &drop_ltr);
    let c1 = dropped_bg_cur.clone().merge(&dropped_bg_red);
    assert_eq!(c1.get_bg(), Some(palette::RED_500));
    assert_eq!(c1.as_style_ref().bg_color_keyword(), None);
    let c2 = dropped_bg_red.merge(&dropped_bg_cur);
    assert_eq!(c2.get_bg(), None);
    assert_eq!(c2.as_style_ref().bg_color_keyword(), Some(BgColorKeyword::Current));

    let dropped_tc_cur = evaluate(&parse_classes("text-current").unwrap().as_style_ref(), &drop_ltr);
    let dropped_tc_red = evaluate(&parse_classes("text-red-500").unwrap().as_style_ref(), &drop_ltr);
    let tc1 = dropped_tc_cur.clone().merge(&dropped_tc_red);
    assert_eq!(tc1.get_text_color(), Some(palette::RED_500));
    assert_eq!(tc1.as_style_ref().text_color_keyword(), None);
    let tc2 = dropped_tc_red.merge(&dropped_tc_cur);
    assert_eq!(tc2.get_text_color(), None);
    assert_eq!(tc2.as_style_ref().text_color_keyword(), Some(TextColorKeyword::Current));

    let dropped_bc_cur = evaluate(&parse_classes("border-current").unwrap().as_style_ref(), &drop_ltr);
    let dropped_bc_red = evaluate(&parse_classes("border-red-500").unwrap().as_style_ref(), &drop_ltr);
    let bc1 = dropped_bc_cur.clone().merge(&dropped_bc_red);
    assert_eq!(bc1.as_style_ref().border_color(), Some(palette::RED_500));
    assert_eq!(bc1.as_style_ref().border_color_keyword(), None);
    let bc2 = dropped_bc_red.merge(&dropped_bc_cur);
    assert_eq!(bc2.as_style_ref().border_color(), None);
    assert_eq!(bc2.as_style_ref().border_color_keyword(), Some(BorderColorKeyword::Current));

    // 5. Coupled-field bug 3: `display` change clears stale `display_flex` / `display_grid`
    let dropped_flex = evaluate(&parse_classes("flex").unwrap().as_style_ref(), &drop_ltr);
    let dropped_block = evaluate(&parse_classes("block").unwrap().as_style_ref(), &drop_ltr);
    let disp_m = dropped_flex.merge(&dropped_block);
    assert_eq!(disp_m.as_style_ref().display(), Some(Display::Block));
    assert!(!disp_m.hot.flags.display_flex());
    assert!(!disp_m.hot.flags.display_grid());

    // 6. Coupled-field bug 4: `margin` vs `margin_auto_mask` clear each other
    let dropped_mx_auto = evaluate(&parse_classes("mx-auto").unwrap().as_style_ref(), &drop_ltr);
    let dropped_ml_4 = evaluate(&parse_classes("ml-4").unwrap().as_style_ref(), &drop_ltr);
    let m1 = dropped_mx_auto.clone().merge(&dropped_ml_4);
    assert_eq!(m1.hot.margin[3].get(), Some(16.0));
    assert_eq!(m1.hot.flags.margin_auto_mask() & 0b1000, 0);
    assert_ne!(m1.hot.flags.margin_auto_mask() & 0b0010, 0);
    let m2 = dropped_ml_4.merge(&dropped_mx_auto);
    assert_eq!(m2.hot.margin[3].get(), None);
    assert_ne!(m2.hot.flags.margin_auto_mask() & 0b1000, 0);

    // 7. Coupled-field bug 5: `font_size` paired line-height vs explicit `leading-*`
    let dropped_text_lg = evaluate(&parse_classes("text-lg").unwrap().as_style_ref(), &drop_ltr);
    let dropped_lead_8 = evaluate(&parse_classes("leading-8").unwrap().as_style_ref(), &drop_ltr);
    let lh1 = dropped_text_lg.clone().merge(&dropped_lead_8);
    assert_eq!(lh1.hot.line_height.get(), Some(32.0));
    assert_eq!(lh1.hot.flags.paired_line_height_idx(), 0);
    let lh2 = dropped_lead_8.merge(&dropped_text_lg);
    assert_eq!(lh2.hot.line_height.get(), None);
    assert_ne!(lh2.hot.flags.paired_line_height_idx(), 0);

    // 8. Coupled-field bug 6: ColdTextStrings preset resets (`font-sans`, `cursor-pointer`, `animate-spin`)
    let dropped_custom_strs = evaluate(
        &parse_classes("font-['Inter'] cursor-[grab] animate-[pulse_1s_linear]")
            .unwrap()
            .as_style_ref(),
        &drop_ltr,
    );
    let dropped_presets = evaluate(
        &parse_classes("font-sans cursor-pointer animate-spin")
            .unwrap()
            .as_style_ref(),
        &drop_ltr,
    );
    let str_m = dropped_custom_strs.merge(&dropped_presets);
    assert_eq!(str_m.as_style_ref().font_family(), Some(FontFamily::Sans));
    assert_eq!(str_m.as_style_ref().font_family_custom(), None);
    assert_eq!(str_m.as_style_ref().cursor(), Some(Cursor::Pointer));
    assert_eq!(str_m.as_style_ref().cursor_custom(), None);
    assert_eq!(str_m.as_style_ref().animation(), Some(AnimationPreset::Spin));
    assert_eq!(str_m.as_style_ref().animation_custom(), None);

    // 9. P1-5: `merge_css_cascade` onto a `.merge()`-layered style shifts incoming base to `self.max_layer`!
    let layered_css = parse_classes("bg-red-500")
        .unwrap()
        .merge(parse_classes("bg-green-500").unwrap())
        .merge_css_cascade(parse_classes("bg-blue-500").unwrap());
    assert_eq!(
        layered_css.get_bg(),
        Some(palette::BLUE_500),
        "merge_css_cascade onto a merged style must let incoming bg-blue-500 beat bg-green-500"
    );

    // Pure CSS cascade at layer 0 still preserves shorthand < axis < longhand!
    let pure_css = parse_classes("px-4")
        .unwrap()
        .merge_css_cascade(parse_classes("p-6").unwrap());
    assert_eq!(pure_css.as_style_ref().resolved_padding(), [24.0, 16.0, 24.0, 16.0]);
}

#[test]
fn round4_p1_6_and_p2_2_inherited_specificity_parity_and_pseudo_self_dark() {
    // 1. Tailwind CSS v4 specificity parity: `*:` emits `:is(& > *)` with (0,1,0) class specificity
    //    (verified directly against official tailwindcss@4.3.5 output).
    let dark_star = parse_classes("dark:*:bg-red-500").unwrap();
    let css_sys = dark_star
        .to_css_rules_with_theme_mode(".parent", IssThemeMode::System)
        .join("\n");
    let css_cls = dark_star
        .to_css_rules_with_theme_mode(".parent", IssThemeMode::Class)
        .join("\n");
    assert!(
        css_sys.contains(":is(.parent > *)"),
        "System mode dark:*: must emit Tailwind v4 :is(.parent > *): {css_sys}"
    );
    assert!(
        css_cls.contains(":is(.parent:where(.dark"),
        "Class mode dark:*: must emit Tailwind v4 :is(.parent:where(.dark ...)): {css_cls}"
    );

    let rtl_star = parse_classes("rtl:*:bg-red-500").unwrap();
    let css_rtl = rtl_star.to_css_rules(".parent").join("\n");
    assert!(
        css_rtl.contains(":is(.parent:where(:dir(rtl)"),
        "rtl:*: must emit Tailwind v4 :is(.parent:where(:dir(rtl)...)): {css_rtl}"
    );

    // `hover:*:` emits `:is(.parent:is(:hover, .iss-hover) > *)` with (0,2,0) specificity.
    let hover_star = parse_classes("hover:*:bg-red-500").unwrap();
    let css_hv = hover_star.to_css_rules(".parent").join("\n");
    assert!(
        css_hv.contains(":is(.parent:is(:hover"),
        "hover:*: must emit Tailwind v4 :is(.parent:is(:hover...)): {css_hv}"
    );

    // 2. Runtime parity with real Tailwind CSS v4 `@layer utilities`:
    //    Parent `md:*:` / `dark:*:` / `rtl:*:` ((0,1,0), variant section) beat child's unprefixed
    //    `bg-blue-500` ((0,1,0), base section), while higher-specificity child `first:bg-blue-500`
    //    ((0,2,0)) beats plain parent `*:bg-red-500` ((0,1,0)), and child `dark:bg-blue-500` beats
    //    plain parent `*:bg-red-500`!
    let p_ctx = SelectorEvalContext::new()
        .with_viewport_width(800.0)
        .with_dark(true)
        .with_direction(IssDirection::Rtl)
        .with_child_pos(crate::ChildPosition::new(0, 2));
    for parent_cls in ["*:bg-red-500", "md:*:bg-red-500", "dark:*:bg-red-500", "rtl:*:bg-red-500"] {
        let parent = parse_classes(parent_cls).unwrap();
        let direct = parent.as_style_ref().direct_child_entries_for_ctx(&p_ctx);
        let child = parse_classes("bg-blue-500").unwrap();
        let res = evaluate(
            &child.as_style_ref(),
            &EvalCtx::from_selector_ctx(&p_ctx).with_inherited(&[], &direct),
        );
        assert_eq!(
            res.get_bg(),
            Some(palette::RED_500),
            "Tailwind v4 parent `{parent_cls}` must beat child unprefixed bg-blue-500"
        );
    }
    let plain_star = parse_classes("*:bg-red-500").unwrap();
    let plain_direct = plain_star.as_style_ref().direct_child_entries_for_ctx(&p_ctx);
    for child_cls in ["first:bg-blue-500", "dark:bg-blue-500", "md:bg-blue-500", "rtl:bg-blue-500"] {
        let res = evaluate(
            &parse_classes(child_cls).unwrap().as_style_ref(),
            &EvalCtx::from_selector_ctx(&p_ctx).with_inherited(&[], &plain_direct),
        );
        assert_eq!(
            res.get_bg(),
            Some(palette::BLUE_500),
            "Tailwind v4 child `{child_cls}` must beat plain parent *:bg-red-500"
        );
    }

    // Parent `hover:*:bg-red-500` ((0,2,0)) beats child base `bg-blue-500` ((0,1,0)) AND beats
    // child `hover:bg-blue-500` ((0,2,0), emitted before `hover:*:` in Tailwind v4 `@layer utilities`).
    let h_ctx = SelectorEvalContext::new().with_self_states(NodeStateFlags::HOVER);
    let h_direct = hover_star.as_style_ref().direct_child_entries_for_ctx(&h_ctx);
    let r_base_child = evaluate(
        &parse_classes("bg-blue-500").unwrap().as_style_ref(),
        &EvalCtx::from_selector_ctx(&h_ctx).with_inherited(&[], &h_direct),
    );
    assert_eq!(r_base_child.get_bg(), Some(palette::RED_500));
    let r_hover_child = evaluate(
        &parse_classes("hover:bg-blue-500").unwrap().as_style_ref(),
        &EvalCtx::from_selector_ctx(&h_ctx).with_inherited(&[], &h_direct),
    );
    assert_eq!(r_hover_child.get_bg(), Some(palette::RED_500));

    // Parent `*:bg-red-500!` (`!important`) STILL beats child non-important `bg-blue-500`!
    let imp_parent = parse_classes("*:bg-red-500!").unwrap();
    let imp_direct = imp_parent.as_style_ref().direct_child_entries_for_ctx(&p_ctx);
    let r_imp = evaluate(
        &parse_classes("bg-blue-500").unwrap().as_style_ref(),
        &EvalCtx::from_selector_ctx(&p_ctx).with_inherited(&[], &imp_direct),
    );
    assert_eq!(r_imp.get_bg(), Some(palette::RED_500));

    // 3. P2-2: `retain_pseudo_decls_into_set` filters/strips `SelfState(Dark)` on `before:dark:`!
    let empty_ctx = SelectorEvalContext::new();
    let pseudo_dark = parse_classes("before:dark:bg-red-500").unwrap();
    let light_res = pseudo_dark.resolve_dark(false);
    assert_eq!(
        light_res
            .as_style_ref()
            .resolve_pseudo_style(PseudoElement::Before, &empty_ctx),
        None,
        "before:dark:bg-red-500 must be filtered out on resolve_dark(false)"
    );
    let dark_res = pseudo_dark.resolve_dark(true);
    let before_st = dark_res
        .as_style_ref()
        .resolve_pseudo_style(PseudoElement::Before, &empty_ctx)
        .expect("before:dark:bg-red-500 must survive resolve_dark(true)");
    assert_eq!(before_st.get_bg(), Some(palette::RED_500));

    // Theme var inside `before:dark:bg-(--brand)` also resolves cleanly
    let th = IssTheme::new().color("--brand", palette::EMERALD_500);
    let p_tv = parse_classes("before:dark:bg-(--brand)").unwrap();
    let themes = [&th];
    let p_tv_res = evaluate(
        &p_tv.as_style_ref(),
        &EvalCtx {
            is_dark: Some(true),
            themes: Some(&themes),
            ..EvalCtx::default()
        },
    );
    assert_eq!(
        p_tv_res
            .as_style_ref()
            .resolve_pseudo_style(PseudoElement::Before, &empty_ctx)
            .and_then(|s| s.get_bg()),
        Some(palette::EMERALD_500)
    );
}
