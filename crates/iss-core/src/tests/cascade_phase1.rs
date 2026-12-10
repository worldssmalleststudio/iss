//! Phase 1 Cascade Architecture Refactor permanent regression tests:
//! 1. Exhaustive `PropertyOrder(u16)` shorthand/axis/longhand ordering (replaces `utility_cascade_tier`)
//! 2. Shadow alpha reset (`shadow-lg/50 shadow-sm`, inset/text/drop-shadow)
//! 3. Base-only `!important` preservation across `.merge()`, `.resolve()`, `StateStyle`, and CSS emission
//! 4. Canonical Tailwind CSS v4 `CascadeKey` precedence (LVFHA, stacked specificity, `dark:` < viewport < `@container` < direction < media prefs < selectors < states, `!important`)
//! 5. Unified `resolve_viewport` / `resolve_theme_and_viewport` / `resolve_with_selector_ctx` parity
//! 6. `merge_extended` key+chain preservation

use crate::{
    palette, parse_classes, AnimationPreset, BgCoord, CascadeKey, ChildPosition, GridLine,
    IssDirection, IssLength, IssOffset, IssTheme, NodeAttr, NodeStateFlags, OutlineStyle, Overflow,
    OverscrollBehavior, PropertyOrder, SelectorChain, SelectorEvalContext, ShadowPreset, StyleOp,
    VariantKey, ViewportResolveCtx,
};

#[test]
fn phase1_property_order_shorthand_before_longhand_all_families() {
    // Flex shorthand vs grow/shrink/basis
    let flex_grow = parse_classes("grow-0 flex-1").unwrap();
    assert_eq!(flex_grow.as_style_ref().flex_grow(), Some(0.0));
    assert_eq!(flex_grow.as_style_ref().flex_shrink(), Some(1.0));
    assert_eq!(flex_grow.as_style_ref().flex_basis(), Some(IssLength::Percent(0.0)));

    let flex_shrink = parse_classes("shrink-0 flex-1").unwrap();
    assert_eq!(flex_shrink.as_style_ref().flex_grow(), Some(1.0));
    assert_eq!(flex_shrink.as_style_ref().flex_shrink(), Some(0.0));

    let flex_basis = parse_classes("basis-4 flex-1").unwrap();
    assert_eq!(flex_basis.as_style_ref().flex_grow(), Some(1.0));
    assert_eq!(flex_basis.as_style_ref().flex_basis(), Some(IssLength::Px(16.0)));

    // Flex inside responsive variant
    let md_flex = parse_classes("md:grow-0 md:flex-1").unwrap().resolve(800.0, false);
    assert_eq!(md_flex.as_style_ref().flex_grow(), Some(0.0));
    assert_eq!(md_flex.as_style_ref().flex_shrink(), Some(1.0));

    // Grid col-span/row-span vs col-start/col-end/row-start/row-end
    let col = parse_classes("col-start-2 col-span-3").unwrap();
    assert_eq!(col.as_style_ref().grid_col_start(), Some(GridLine::Line(2)));
    assert_eq!(col.as_style_ref().grid_col_end(), Some(GridLine::Span(3)));

    let col_end = parse_classes("col-end-5 col-span-3").unwrap();
    assert_eq!(col_end.as_style_ref().grid_col_start(), Some(GridLine::Span(3)));
    assert_eq!(col_end.as_style_ref().grid_col_end(), Some(GridLine::Line(5)));

    let row = parse_classes("row-start-2 row-span-4").unwrap();
    assert_eq!(row.as_style_ref().grid_row_start(), Some(GridLine::Line(2)));
    assert_eq!(row.as_style_ref().grid_row_end(), Some(GridLine::Span(4)));

    // Outline shorthand vs outline-2 / outline-dashed / outline-<color>
    let ol = parse_classes("outline-2 outline-dashed outline").unwrap();
    assert_eq!(ol.as_style_ref().outline_width(), Some(2.0));
    assert_eq!(ol.as_style_ref().outline_style(), Some(OutlineStyle::Dashed));

    let hv_ol = parse_classes("hover:outline-2 hover:outline-dashed hover:outline")
        .unwrap()
        .resolve_with_states(800.0, false, VariantKey::HOVER);
    assert_eq!(hv_ol.as_style_ref().outline_width(), Some(2.0));
    assert_eq!(hv_ol.as_style_ref().outline_style(), Some(OutlineStyle::Dashed));

    // Scale & Translate axis vs -none reset
    let sc_reset = parse_classes("scale-x-50 scale-none").unwrap();
    assert!(sc_reset.as_style_ref().scale_none());
    assert_eq!(sc_reset.get_scale_x(), None);

    let sc_reapply = parse_classes("scale-none scale-x-50").unwrap();
    assert!(!sc_reapply.as_style_ref().scale_none());
    assert_eq!(sc_reapply.get_scale_x(), Some(0.5));

    // `scale-*` and `scale-x-*` share unified `SCALE_ALL` (single CSS `scale` property) so
    // `scale-x-50 scale-none scale-100` resolves in source order without a lookback hack.
    let sc_axis_after_all = parse_classes("scale-100 scale-x-50").unwrap();
    assert_eq!(sc_axis_after_all.get_scale_x(), Some(0.5));
    assert_eq!(sc_axis_after_all.get_scale_y(), Some(1.0));
    let sc_all_after_axis = parse_classes("scale-x-50 scale-100").unwrap();
    assert_eq!(sc_all_after_axis.get_scale_x(), Some(1.0));
    assert_eq!(sc_all_after_axis.get_scale_y(), Some(1.0));

    let tr_reset = parse_classes("translate-x-4 translate-none").unwrap();
    assert!(tr_reset.as_style_ref().translate_none());
    assert_eq!(tr_reset.get_translate_x(), None);

    let tr_reapply = parse_classes("translate-none translate-x-4").unwrap();
    assert!(!tr_reapply.as_style_ref().translate_none());
    assert_eq!(tr_reapply.get_translate_x(), Some(BgCoord::Px(16.0)));

    // Rotate (CSS `rotate`) vs rotate-x (CSS `transform: rotateX(...)`) stay orthogonal
    let rot1 = parse_classes("rotate-45 rotate-x-45").unwrap();
    let rot2 = parse_classes("rotate-x-45 rotate-45").unwrap();
    assert_eq!(rot1.get_rotate(), Some(45.0));
    assert_eq!(rot1.get_rotate_x(), Some(45.0));
    assert_eq!(rot2.get_rotate(), Some(45.0));
    assert_eq!(rot2.get_rotate_x(), Some(45.0));

    // Core shorthand/axis/longhand families: p, m, border, rounded, inset, size, gap, overflow, overscroll, scroll-m/p, mask
    assert_eq!(
        parse_classes("pt-1 px-2 p-4").unwrap().as_style_ref().resolved_padding(),
        [4.0, 8.0, 16.0, 8.0]
    );
    assert_eq!(
        parse_classes("mt-1 mx-2 m-4").unwrap().as_style_ref().resolved_margin(),
        [4.0, 8.0, 16.0, 8.0]
    );
    assert_eq!(
        parse_classes("border-t-4 border-x-2 border")
            .unwrap()
            .as_style_ref()
            .effective_border_widths(),
        [4.0, 2.0, 1.0, 2.0]
    );
    assert_eq!(
        parse_classes("rounded-tl-none rounded-t-xl rounded-lg")
            .unwrap()
            .as_style_ref()
            .authored_border_radius()
            .as_authored_raw(),
        [0.0, 12.0, 8.0, 8.0]
    );
    let ins = parse_classes("top-1 inset-x-2 inset-4").unwrap();
    assert_eq!(ins.as_style_ref().pos_top(), Some(IssOffset::Px(4.0)));
    assert_eq!(ins.as_style_ref().pos_left(), Some(IssOffset::Px(8.0)));
    assert_eq!(ins.as_style_ref().pos_right(), Some(IssOffset::Px(8.0)));
    assert_eq!(ins.as_style_ref().pos_bottom(), Some(IssOffset::Px(16.0)));

    let sz = parse_classes("w-8 size-4").unwrap();
    assert_eq!(sz.as_style_ref().width(), Some(IssLength::Px(32.0)));
    assert_eq!(sz.as_style_ref().height(), Some(IssLength::Px(16.0)));

    let gap = parse_classes("gap-x-2 gap-4").unwrap();
    assert_eq!(gap.as_style_ref().gap_x(), Some(8.0));
    assert_eq!(gap.as_style_ref().gap_y(), Some(16.0));

    let ov = parse_classes("overflow-x-scroll overflow-hidden").unwrap();
    assert_eq!(ov.as_style_ref().overflow_x(), Some(Overflow::Scroll));
    assert_eq!(ov.as_style_ref().overflow_y(), Some(Overflow::Hidden));

    let os = parse_classes("overscroll-x-contain overscroll-none").unwrap();
    assert_eq!(os.as_style_ref().overscroll_x(), Some(OverscrollBehavior::Contain));
    assert_eq!(os.as_style_ref().overscroll_y(), Some(OverscrollBehavior::None));

    let sm = parse_classes("scroll-mt-2 scroll-m-8").unwrap();
    assert_eq!(sm.as_style_ref().scroll_margin()[0], Some(8.0));
    assert_eq!(sm.as_style_ref().scroll_margin()[2], Some(32.0));

    let sp = parse_classes("scroll-pt-2 scroll-p-8").unwrap();
    assert_eq!(sp.as_style_ref().scroll_padding()[0], Some(8.0));
    assert_eq!(sp.as_style_ref().scroll_padding()[2], Some(32.0));

    let mask = parse_classes("mask-y-from-50% mask-t-from-10%").unwrap();
    let mask_ref = mask.as_style_ref();
    let eff = mask_ref.cold_effects().expect("mask effects");
    // layer 0 = top (overridden to 10%), layer 2 = bottom (got 50% from mask-y)
    assert_eq!(eff.mask_stop_pos[0][0], crate::MaskStops::encode_pos(10.0));
    assert_eq!(eff.mask_stop_pos[2][0], crate::MaskStops::encode_pos(50.0));

    // PropertyOrder invariants directly on StyleOp
    assert!(
        StyleOp::Pad { mask: 0b1111, px: 16.0 }.property_order()
            < StyleOp::Pad { mask: 0b1010, px: 8.0 }.property_order()
    );
    assert!(
        StyleOp::Pad { mask: 0b1010, px: 8.0 }.property_order()
            < StyleOp::Pad { mask: 0b0001, px: 4.0 }.property_order()
    );
    assert!(PropertyOrder::FLEX_SHORTHAND < StyleOp::FlexGrow(0.0).property_order());
    assert!(PropertyOrder::OUTLINE_SHORTHAND < StyleOp::OutlineWidth(2.0).property_order());
    assert!(
        PropertyOrder::GRID_COL_SHORTHAND < StyleOp::GridColStart(GridLine::Line(2)).property_order()
    );
}

#[test]
fn phase1_shadow_alpha_does_not_leak_across_presets() {
    // Single-string: plain `shadow-sm` resets alpha from `shadow-lg/50`
    let s = parse_classes("shadow-lg/50 shadow-sm").unwrap();
    assert_eq!(s.as_style_ref().shadow(), Some(ShadowPreset::Sm));
    assert_eq!(s.as_style_ref().shadow_alpha(), None);

    // Merge: plain `shadow-sm` merged onto `shadow-lg/50` resets alpha
    let m = parse_classes("shadow-lg/50")
        .unwrap()
        .merge(parse_classes("shadow-sm").unwrap());
    assert_eq!(m.as_style_ref().shadow(), Some(ShadowPreset::Sm));
    assert_eq!(m.as_style_ref().shadow_alpha(), None);

    // Reverse: `shadow-sm shadow-lg/50` keeps 50% alpha
    let rev = parse_classes("shadow-sm shadow-lg/50").unwrap();
    assert_eq!(rev.as_style_ref().shadow(), Some(ShadowPreset::Lg));
    assert!(rev.as_style_ref().shadow_alpha().is_some_and(|a| (a - 0.5).abs() < 0.02));

    // Inset shadow, text shadow, and drop shadow also reset alpha on plain preset
    let ins = parse_classes("inset-shadow-sm/50 inset-shadow-xs").unwrap();
    assert_eq!(ins.as_style_ref().inset_shadow_alpha(), None);

    let ts = parse_classes("text-shadow-lg/50 text-shadow-sm").unwrap();
    assert_eq!(ts.as_style_ref().text_shadow_alpha(), None);

    let ds = parse_classes("drop-shadow-lg/50 drop-shadow-sm").unwrap();
    assert_eq!(ds.as_style_ref().cold_filters().and_then(|f| f.drop_shadow_alpha()), None);
}

#[test]
fn phase1_base_important_never_dropped_across_merge_resolve_and_css() {
    // 1. Base-only `p-4!` merged with `p-2` yields 16px on BOTH direct read and resolve
    let m1 = parse_classes("p-4!")
        .unwrap()
        .merge(parse_classes("p-2").unwrap());
    assert_eq!(m1.pad_top(), Some(16.0));
    assert_eq!(m1.resolve(1024.0, false).pad_top(), Some(16.0));

    // 2. Base-only `p-4!` merged with `md:p-8` yields 16px at md
    let m2 = parse_classes("p-4!")
        .unwrap()
        .merge(parse_classes("md:p-8").unwrap());
    assert_eq!(m2.pad_top(), Some(16.0));
    assert_eq!(m2.resolve(1024.0, false).pad_top(), Some(16.0));

    // 3. `p-4! md:p-8` merged with `p-2!` yields 8px with zero split-brain
    let m3 = parse_classes("p-4! md:p-8")
        .unwrap()
        .merge(parse_classes("p-2!").unwrap());
    assert_eq!(m3.pad_top(), Some(8.0));
    assert_eq!(m3.resolve(1024.0, false).pad_top(), Some(8.0));

    // 4. `p-4! md:p-8` merged with non-important `p-2` keeps 16px with zero split-brain
    let m4 = parse_classes("p-4! md:p-8")
        .unwrap()
        .merge(parse_classes("p-2").unwrap());
    assert_eq!(m4.pad_top(), Some(16.0));
    assert_eq!(m4.resolve(1024.0, false).pad_top(), Some(16.0));

    // 5. `to_inline_css()` respects `!important` on base-only styles
    let imp_css = parse_classes("p-4!").unwrap().to_inline_css();
    assert_eq!(imp_css, "padding: 16px !important");

    let mixed_css = parse_classes("p-4! bg-red-500").unwrap().to_inline_css();
    assert!(mixed_css.contains("padding: 16px !important"), "got: {mixed_css}");
    assert!(mixed_css.contains("background-color: #fb2c36"), "got: {mixed_css}");
    assert!(!mixed_css.contains("background-color: #fb2c36 !important"), "got: {mixed_css}");

    // 6. Base `!important` overrides non-important hover in StateStyle too; hover `!important` wins over base `!important`
    let hv_base_imp = parse_classes("bg-blue-500! hover:bg-red-500").unwrap();
    assert_eq!(hv_base_imp.hover_state().bg, Some(palette::BLUE_500));
    assert_eq!(
        hv_base_imp
            .resolve_with_states(800.0, false, VariantKey::HOVER)
            .get_bg(),
        Some(palette::BLUE_500)
    );

    let hv_both_imp = parse_classes("bg-blue-500! hover:bg-red-500!").unwrap();
    assert_eq!(hv_both_imp.hover_state().bg, Some(palette::RED_500));
    assert_eq!(
        hv_both_imp
            .resolve_with_states(800.0, false, VariantKey::HOVER)
            .get_bg(),
        Some(palette::RED_500)
    );

    // Base-only `bg-blue-500!` must NOT create a bogus non-empty `hover_state()`
    assert!(parse_classes("bg-blue-500!").unwrap().hover_state().is_empty());
}

#[test]
fn phase1_canonical_cascade_key_lvfha_specificity_dark_container_media_and_rtl() {
    // 1. LVFHA ordering: focus-within < hover < focus < focus-visible < active < disabled
    let lvfha = parse_classes(
        "disabled:bg-zinc-500 active:bg-blue-500 focus-visible:bg-amber-500 \
         focus:bg-emerald-500 hover:bg-red-500 focus-within:bg-purple-500",
    )
    .unwrap();
    let ctx_fw = SelectorEvalContext::new().with_self_states(NodeStateFlags::FOCUS_WITHIN);
    assert_eq!(
        lvfha.resolve_with_selector_ctx(&ctx_fw).get_bg(),
        Some(palette::PURPLE_500)
    );

    let ctx_h = ctx_fw.with_self_states(NodeStateFlags::FOCUS_WITHIN.union(NodeStateFlags::HOVER));
    assert_eq!(lvfha.resolve_with_selector_ctx(&ctx_h).get_bg(), Some(palette::RED_500));

    let ctx_f = ctx_h.with_self_states(
        NodeStateFlags::FOCUS_WITHIN
            .union(NodeStateFlags::HOVER)
            .union(NodeStateFlags::FOCUS),
    );
    assert_eq!(
        lvfha.resolve_with_selector_ctx(&ctx_f).get_bg(),
        Some(palette::EMERALD_500)
    );

    let ctx_fv = ctx_f.with_self_states(
        NodeStateFlags::HOVER
            .union(NodeStateFlags::FOCUS)
            .union(NodeStateFlags::FOCUS_VISIBLE),
    );
    assert_eq!(
        lvfha.resolve_with_selector_ctx(&ctx_fv).get_bg(),
        Some(palette::AMBER_500)
    );

    let ctx_act = SelectorEvalContext::new()
        .with_self_states(NodeStateFlags::HOVER.union(NodeStateFlags::ACTIVE));
    assert_eq!(
        lvfha.resolve_with_selector_ctx(&ctx_act).get_bg(),
        Some(palette::BLUE_500)
    );

    let ctx_dis = SelectorEvalContext::new().with_self_states(
        NodeStateFlags::HOVER
            .union(NodeStateFlags::ACTIVE)
            .union(NodeStateFlags::DISABLED),
    );
    assert_eq!(
        lvfha.resolve_with_selector_ctx(&ctx_dis).get_bg(),
        Some(palette::ZINC_500)
    );

    // Specifically verify `active:bg-blue-500 hover:bg-red-500` in both `resolve_with_states` and `resolve_with_selector_ctx`
    let act_hov = parse_classes("active:bg-blue-500 hover:bg-red-500").unwrap();
    assert_eq!(
        act_hov
            .resolve_with_states(800.0, false, VariantKey::HOVER.union(VariantKey::ACTIVE))
            .get_bg(),
        Some(palette::BLUE_500)
    );
    assert_eq!(
        act_hov.resolve_with_selector_ctx(&ctx_act).get_bg(),
        Some(palette::BLUE_500)
    );

    // 2. Stacked selector specificity: `hover:focus:` beats `hover:` AND `focus:`; `group-hover:dark:` beats `dark:`
    let stacked_hf =
        parse_classes("hover:focus:bg-red-500 hover:bg-blue-500 focus:bg-green-500").unwrap();
    let ctx_hf = SelectorEvalContext::new()
        .with_self_states(NodeStateFlags::HOVER.union(NodeStateFlags::FOCUS));
    assert_eq!(
        stacked_hf.resolve_with_selector_ctx(&ctx_hf).get_bg(),
        Some(palette::RED_500)
    );
    assert_eq!(
        stacked_hf
            .resolve_with_states(800.0, false, VariantKey::HOVER.union(VariantKey::FOCUS))
            .get_bg(),
        Some(palette::RED_500)
    );

    let ghd = parse_classes("group-hover:dark:bg-red-500 dark:bg-blue-500").unwrap();
    let ctx_ghd = SelectorEvalContext::new()
        .with_dark(true)
        .with_group_states(NodeStateFlags::HOVER);
    assert_eq!(
        ghd.resolve_with_selector_ctx(&ctx_ghd).get_bg(),
        Some(palette::RED_500)
    );

    // 3. Tailwind CSS v4: `dark:` sorts BEFORE responsive viewport breakpoints (`dark:p-2 lg:p-4` -> `lg:p-4` wins on dark desktop)
    let dark_lg = parse_classes("dark:p-2 lg:p-4").unwrap();
    assert_eq!(dark_lg.resolve(1024.0, true).pad_top(), Some(16.0));
    assert_eq!(dark_lg.resolve(1024.0, false).pad_top(), Some(16.0));
    assert_eq!(dark_lg.resolve(800.0, true).pad_top(), Some(8.0));
    let vp_dark_lg = ViewportResolveCtx {
        width: 1024.0,
        is_dark: true,
        ..ViewportResolveCtx::default()
    };
    assert_eq!(dark_lg.resolve_viewport(&vp_dark_lg).pad_top(), Some(16.0));
    let sel_dark_lg = SelectorEvalContext::new()
        .with_viewport_width(1024.0)
        .with_dark(true);
    assert_eq!(
        dark_lg.resolve_with_selector_ctx(&sel_dark_lg).pad_top(),
        Some(16.0)
    );
    // And `sm:dark:p-4` still beats `sm:p-2` and `dark:p-1` at sm + dark
    let sm_dark = parse_classes("dark:p-1 sm:dark:p-4 sm:p-2").unwrap();
    assert_eq!(sm_dark.resolve(640.0, true).pad_top(), Some(16.0));

    // 4. Tailwind CSS v4: `@container` queries sit in their own band BEFORE viewport queries (`sm:` beats `@lg:`)
    let cq_vs_vp = parse_classes("@lg:p-4 sm:p-2").unwrap();
    let ctx_cq = SelectorEvalContext::new()
        .with_viewport_width(640.0)
        .with_container_width(512.0);
    assert_eq!(cq_vs_vp.resolve_with_selector_ctx(&ctx_cq).pad_top(), Some(8.0));

    // 5. Extended selector variants get real bands + specificity and beat `sm:` / `dark:`
    let ext_vs_sm = parse_classes(
        "checked:bg-blue-500 data-[selected]:border-amber-500 first:text-emerald-500 \
         sm:bg-red-500 sm:border-red-500 dark:text-red-500",
    )
    .unwrap();
    let ctx_ext = SelectorEvalContext::new()
        .with_viewport_width(800.0)
        .with_dark(true)
        .with_self_states(NodeStateFlags::CHECKED)
        .with_child_pos(ChildPosition::new(0, 3))
        .with_self_attr(NodeAttr::data_flag("selected"));
    let r_ext = ext_vs_sm.resolve_with_selector_ctx(&ctx_ext);
    assert_eq!(r_ext.get_bg(), Some(palette::BLUE_500));
    assert_eq!(r_ext.get_border_color(), Some(palette::AMBER_500));
    assert_eq!(r_ext.get_text_color(), Some(palette::EMERALD_500));

    // 6. Tailwind CSS v4: responsive `sm:` sits AFTER `motion-reduce:` (same specificity 0),
    //    while `motion-reduce:` beats `dark:` and `rtl:`.
    let a11y = parse_classes("dark:animate-spin motion-reduce:animate-none").unwrap();
    let vp_rm = ViewportResolveCtx {
        width: 800.0,
        is_dark: true,
        reduced_motion: true,
        ..ViewportResolveCtx::default()
    };
    let sel_rm = SelectorEvalContext::new()
        .with_viewport_width(800.0)
        .with_dark(true)
        .with_reduced_motion(true);
    assert_eq!(
        a11y.resolve_viewport(&vp_rm).as_style_ref().animation(),
        Some(AnimationPreset::None)
    );
    assert_eq!(
        a11y.resolve_with_selector_ctx(&sel_rm)
            .as_style_ref()
            .animation(),
        Some(AnimationPreset::None)
    );

    // 7. `resolve_viewport`, `resolve_theme_and_viewport`, and `resolve_with_selector_ctx` agree on `rtl:` vs `p-4!` and `rtl:` vs `sm:`
    let rtl_imp = parse_classes("p-4! rtl:p-2").unwrap();
    let vp_rtl = ViewportResolveCtx {
        width: 800.0,
        direction: IssDirection::Rtl,
        ..ViewportResolveCtx::default()
    };
    let sel_rtl = SelectorEvalContext::new()
        .with_viewport_width(800.0)
        .with_direction(IssDirection::Rtl);
    assert_eq!(rtl_imp.resolve_viewport(&vp_rtl).pad_top(), Some(16.0));
    assert_eq!(rtl_imp.resolve_with_selector_ctx(&sel_rtl).pad_top(), Some(16.0));

    let rtl_sm = parse_classes("sm:p-2 rtl:p-4").unwrap();
    assert_eq!(rtl_sm.resolve_viewport(&vp_rtl).pad_top(), Some(8.0));
    assert_eq!(rtl_sm.resolve_with_selector_ctx(&sel_rtl).pad_top(), Some(8.0));

    // Theme + viewport agreement (`dark:bg-(--a) lg:bg-(--b)` -> `lg:` wins on dark desktop)
    let theme = IssTheme::new()
        .color("--a", palette::RED_500)
        .color("--b", palette::BLUE_500);
    let themed_dark_lg = parse_classes("dark:bg-(--a) lg:bg-(--b)").unwrap();
    let r_tv = themed_dark_lg
        .as_style_ref()
        .resolve_theme_and_viewport(&[&theme], &vp_dark_lg);
    assert_eq!(r_tv.get_bg(), Some(palette::BLUE_500));

    // Direct CascadeKey ordering invariants (Tailwind CSS v4: `rtl:` < `dark:` < `sm..2xl` < states)
    let k_dark = CascadeKey::for_selector_group(VariantKey::DARK, &SelectorChain::EMPTY);
    let k_lg = CascadeKey::for_selector_group(VariantKey::LG, &SelectorChain::EMPTY);
    let k_imp = CascadeKey::for_selector_group(VariantKey::IMPORTANT, &SelectorChain::EMPTY);
    let k_hover = CascadeKey::for_selector_group(VariantKey::HOVER, &SelectorChain::EMPTY);
    let k_active = CascadeKey::for_selector_group(VariantKey::ACTIVE, &SelectorChain::EMPTY);
    let k_hf = CascadeKey::for_selector_group(
        VariantKey::HOVER.union(VariantKey::FOCUS),
        &SelectorChain::EMPTY,
    );
    assert!(k_dark < k_lg);
    assert!(k_hover < k_hf);
    assert!(k_active < k_hf);
    assert!(k_hover < k_active);
    assert!(k_active < k_imp);
}

#[test]
fn phase1_merge_extended_preserves_distinct_variant_keys() {
    // 1. `dark:group-hover:bg-red-500` + `group-hover:bg-blue-500`
    let m1 = parse_classes("dark:group-hover:bg-red-500")
        .unwrap()
        .merge(parse_classes("group-hover:bg-blue-500").unwrap());
    let ctx_light = SelectorEvalContext::new()
        .with_dark(false)
        .with_group_states(NodeStateFlags::HOVER);
    let ctx_dark = SelectorEvalContext::new()
        .with_dark(true)
        .with_group_states(NodeStateFlags::HOVER);
    assert_eq!(
        m1.resolve_with_selector_ctx(&ctx_light).get_bg(),
        Some(palette::BLUE_500)
    );
    assert_eq!(
        m1.resolve_with_selector_ctx(&ctx_dark).get_bg(),
        Some(palette::RED_500)
    );

    // 2. `sm:first:p-4` + `lg:first:p-2`
    let m2 = parse_classes("sm:first:p-4")
        .unwrap()
        .merge(parse_classes("lg:first:p-2").unwrap());
    let ctx_sm_first = SelectorEvalContext::new()
        .with_viewport_width(640.0)
        .with_child_pos(ChildPosition::new(0, 3));
    let ctx_lg_first = SelectorEvalContext::new()
        .with_viewport_width(1024.0)
        .with_child_pos(ChildPosition::new(0, 3));
    assert_eq!(
        m2.resolve_with_selector_ctx(&ctx_sm_first).pad_top(),
        Some(16.0)
    );
    assert_eq!(
        m2.resolve_with_selector_ctx(&ctx_lg_first).pad_top(),
        Some(8.0)
    );

    // 3. `hover:checked:bg-red-500` + `checked:bg-blue-500`
    let m3 = parse_classes("hover:checked:bg-red-500")
        .unwrap()
        .merge(parse_classes("checked:bg-blue-500").unwrap());
    let ctx_chk = SelectorEvalContext::new().with_self_states(NodeStateFlags::CHECKED);
    let ctx_hv_chk = SelectorEvalContext::new()
        .with_self_states(NodeStateFlags::CHECKED.union(NodeStateFlags::HOVER));
    assert_eq!(
        m3.resolve_with_selector_ctx(&ctx_chk).get_bg(),
        Some(palette::BLUE_500)
    );
    assert_eq!(
        m3.resolve_with_selector_ctx(&ctx_hv_chk).get_bg(),
        Some(palette::RED_500)
    );

    // 4. `group-hover:p-4!` + `group-hover:p-2`
    let m4 = parse_classes("group-hover:p-4!")
        .unwrap()
        .merge(parse_classes("group-hover:p-2").unwrap());
    assert_eq!(
        m4.resolve_with_selector_ctx(&ctx_light).pad_top(),
        Some(16.0)
    );
}
