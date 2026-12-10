//! Phase 2 + Phase 3 Cascade Architecture Refactor permanent regression tests:
//! 1. Lossless RTL direction-aware `apply_op_dir` across all logical/physical mixtures
//!    (`ps-4 pl-2`, `pl-2 ps-4`, `inset-0 start-4`, `pr-2 ps-8`, `ps-4.merge(pl-2)`,
//!    `dark:ps-4 pl-2`, `hover:border-s-4`, and zero `RTL_FLIPPED_BIT` poisoning on `.merge()`).
//! 2. Unified `inline-*`/`block-*` sizing vs `w-*`/`h-*` cascade order (including `!important`).
//! 3. Unified `FontSize` paired line-height vs explicit `leading-*` cascade order (`text-sm/8 text-lg`,
//!    `leading-8 text-lg!`, `leading-8 md:text-lg`, `text-lg leading-8`, `leading-8 text-[20px]`).
//! 4. Unified `Decl` stream with inline `ThemeVarPayload` (`p-(--space).merge(px-2)` partial override).
//! 5. Strict `.merge()` associativity: `(a.merge(b)).merge(c) == a.merge(b.merge(c))` across base,
//!    logical, variants, extended selectors, and theme vars, plus `merge_css_cascade`.
//! 6. Hard memory-budget assertions (`HotStyle <= 128 B`, `TwStyle == 8 B`, `DeclStorage == 16 B`,
//!    `IssStyle <= 192 B`, `ColdLayout <= 208 B`).

use core::mem::size_of;

use crate::{
    palette, parse_classes, ColdLayout, Decl, DeclStorage, FeatureFlags, HotStyle, IssDirection,
    IssLength, IssOffset, IssStyle, IssTheme, LineHeight, NodeStateFlags, SelectorEvalContext,
    TwStyle, VariantKey, ViewportResolveCtx,
};

#[test]
fn phase2_3_lossless_rtl_logical_and_physical_counterexamples() {
    let rtl_vp = ViewportResolveCtx {
        width: 800.0,
        direction: IssDirection::Rtl,
        ..ViewportResolveCtx::default()
    };
    let rtl_dark_vp = ViewportResolveCtx {
        width: 800.0,
        is_dark: true,
        direction: IssDirection::Rtl,
        ..ViewportResolveCtx::default()
    };

    // 1. `ps-4 pl-2` AND `pl-2 ps-4`: in LTR they write the same left edge, in RTL they write
    //    OPPOSITE edges (`ps-4` -> right=16, `pl-2` -> left=8), so NEITHER is ever lost!
    let ps_pl = parse_classes("ps-4 pl-2").unwrap();
    assert_eq!(ps_pl.as_style_ref().resolved_padding(), [0.0, 0.0, 0.0, 8.0]);
    assert_eq!(
        ps_pl.resolve_viewport(&rtl_vp).as_style_ref().resolved_padding(),
        [0.0, 16.0, 0.0, 8.0]
    );

    let pl_ps = parse_classes("pl-2 ps-4").unwrap();
    assert_eq!(pl_ps.as_style_ref().resolved_padding(), [0.0, 0.0, 0.0, 16.0]);
    assert_eq!(
        pl_ps.resolve_viewport(&rtl_vp).as_style_ref().resolved_padding(),
        [0.0, 16.0, 0.0, 8.0]
    );

    // 2. `inset-0 start-4` in RTL: `inset-0` sets all 4 edges to 0px, then `start-4` sets right=16px;
    //    left MUST remain 0px (never cleared to None!).
    let inset_start = parse_classes("inset-0 start-4").unwrap();
    let inset_rtl = inset_start.resolve_viewport(&rtl_vp);
    assert_eq!(inset_rtl.as_style_ref().pos_top(), Some(IssOffset::Px(0.0)));
    assert_eq!(inset_rtl.as_style_ref().pos_bottom(), Some(IssOffset::Px(0.0)));
    assert_eq!(inset_rtl.as_style_ref().pos_left(), Some(IssOffset::Px(0.0)));
    assert_eq!(inset_rtl.as_style_ref().pos_right(), Some(IssOffset::Px(16.0)));

    let inset_end = parse_classes("inset-0 end-4").unwrap().resolve_viewport(&rtl_vp);
    assert_eq!(inset_end.as_style_ref().pos_left(), Some(IssOffset::Px(16.0)));
    assert_eq!(inset_end.as_style_ref().pos_right(), Some(IssOffset::Px(0.0)));

    // 3. `pr-2 ps-8` vs `ps-8 pr-2` in RTL: exact source-order cascade on the right edge!
    let pr_then_ps = parse_classes("pr-2 ps-8").unwrap();
    let ps_then_pr = parse_classes("ps-8 pr-2").unwrap();
    assert_eq!(
        pr_then_ps.resolve_viewport(&rtl_vp).as_style_ref().resolved_padding(),
        [0.0, 32.0, 0.0, 0.0]
    );
    assert_eq!(
        ps_then_pr.resolve_viewport(&rtl_vp).as_style_ref().resolved_padding(),
        [0.0, 8.0, 0.0, 0.0]
    );
    // Semantic PartialEq distinguishes them because their RTL evaluation differs.
    assert_ne!(pr_then_ps, ps_then_pr);

    // 4. `ps-4.merge(pl-2)` in LTR and RTL: lossless Decl merge preserves `ps-4` for RTL!
    let merged_ps_pl = parse_classes("ps-4")
        .unwrap()
        .merge(parse_classes("pl-2").unwrap());
    assert_eq!(merged_ps_pl.as_style_ref().resolved_padding(), [0.0, 0.0, 0.0, 8.0]);
    assert_eq!(
        merged_ps_pl.resolve_viewport(&rtl_vp).as_style_ref().resolved_padding(),
        [0.0, 16.0, 0.0, 8.0]
    );

    // Merging onto an RTL-resolved style preserves RTL directionality and stays idempotent.
    let rtl_resolved = parse_classes("ps-4").unwrap().resolve_viewport(&rtl_vp);
    let merged_after_rtl = rtl_resolved.merge(parse_classes("pe-2").unwrap());
    assert!(merged_after_rtl.as_style_ref().rtl_flipped());
    assert_eq!(
        merged_after_rtl.as_style_ref().resolved_padding(),
        [0.0, 16.0, 0.0, 8.0]
    );
    assert_eq!(
        merged_after_rtl.resolve_viewport(&rtl_vp).as_style_ref().resolved_padding(),
        [0.0, 16.0, 0.0, 8.0]
    );

    // 5. `dark:ps-4 pl-2` in dark + RTL -> `[0, 16, 0, 8]`!
    let dark_ps_pl = parse_classes("dark:ps-4 pl-2").unwrap();
    assert!(dark_ps_pl.as_style_ref().features().contains(FeatureFlags::HAS_LOGICAL_PROPS));
    assert_eq!(
        dark_ps_pl
            .resolve_viewport(&rtl_dark_vp)
            .as_style_ref()
            .resolved_padding(),
        [0.0, 16.0, 0.0, 8.0]
    );
    let dark_ps_pr = parse_classes("dark:ps-4 pr-2").unwrap();
    assert_eq!(
        dark_ps_pr
            .resolve_viewport(&rtl_dark_vp)
            .as_style_ref()
            .resolved_padding(),
        [0.0, 16.0, 0.0, 0.0]
    );

    // 6. `hover:border-s-4` sets `HAS_LOGICAL_PROPS` across variant decls and maps to right border in RTL!
    let hover_bs = parse_classes("hover:border-s-4").unwrap();
    assert!(
        hover_bs.as_style_ref().features().contains(FeatureFlags::HAS_LOGICAL_PROPS),
        "variant-only logical utility must set FeatureFlags::HAS_LOGICAL_PROPS"
    );
    let hover_ltr = SelectorEvalContext::new().with_self_states(NodeStateFlags::HOVER);
    let hover_rtl = hover_ltr.clone().with_direction(IssDirection::Rtl);
    assert_eq!(
        hover_bs
            .resolve_with_selector_ctx(&hover_ltr)
            .as_style_ref()
            .resolved_border_widths(),
        [0.0, 0.0, 0.0, 4.0]
    );
    assert_eq!(
        hover_bs
            .resolve_with_selector_ctx(&hover_rtl)
            .as_style_ref()
            .resolved_border_widths(),
        [0.0, 4.0, 0.0, 0.0]
    );
}

#[test]
fn phase2_3_unified_inline_block_sizing_and_font_size_line_height() {
    // 1. Unified `inline-*`/`block-*` vs `w-*`/`h-*` (no separate priority shadow fields!)
    let iw = parse_classes("inline-4 w-8").unwrap();
    assert_eq!(iw.effective_width(), Some(IssLength::Px(32.0)));
    assert_eq!(iw.width(), Some(IssLength::Px(32.0)));
    assert_eq!(iw.get_inline_size(), None);
    assert!(iw.to_inline_css().contains("width: 32px"));
    assert!(!iw.to_inline_css().contains("inline-size:"));

    let wi = parse_classes("w-8 inline-4").unwrap();
    assert_eq!(wi.effective_width(), Some(IssLength::Px(16.0)));
    assert_eq!(wi.get_inline_size(), Some(IssLength::Px(16.0)));
    assert!(wi.to_inline_css().contains("inline-size: 16px"));
    assert!(!wi.to_inline_css().contains("width: 16px"));

    let iw_imp = parse_classes("inline-4 w-8!").unwrap();
    assert_eq!(iw_imp.effective_width(), Some(IssLength::Px(32.0)));

    let wi_imp = parse_classes("w-8 inline-4!").unwrap();
    assert_eq!(wi_imp.effective_width(), Some(IssLength::Px(16.0)));

    let bh = parse_classes("block-4 h-8").unwrap();
    assert_eq!(bh.effective_height(), Some(IssLength::Px(32.0)));
    assert_eq!(bh.get_block_size(), None);

    let hb = parse_classes("h-8 block-4").unwrap();
    assert_eq!(hb.effective_height(), Some(IssLength::Px(16.0)));
    assert_eq!(hb.get_block_size(), Some(IssLength::Px(16.0)));

    let min_iw = parse_classes("min-inline-4 min-w-8").unwrap();
    assert_eq!(min_iw.as_style_ref().effective_min_width(), Some(IssLength::Px(32.0)));

    // 2. Unified `FontSize` paired line-height vs `leading-*`
    let sm8_lg = parse_classes("text-sm/8 text-lg").unwrap();
    assert_eq!(sm8_lg.as_style_ref().font_size(), Some(18.0));
    assert_eq!(
        sm8_lg.as_style_ref().resolved_line_height(),
        Some(LineHeight::Absolute(28.0)),
        "text-lg paired line-height (28px) must replace text-sm/8 (32px)"
    );

    let lead_imp = parse_classes("leading-8 text-lg!").unwrap();
    assert_eq!(lead_imp.as_style_ref().font_size(), Some(18.0));
    assert_eq!(
        lead_imp.as_style_ref().resolved_line_height(),
        Some(LineHeight::Absolute(28.0)),
        "text-lg! paired line-height must beat non-important leading-8"
    );

    let lead_md = parse_classes("leading-8 md:text-lg").unwrap();
    assert_eq!(
        lead_md.resolve(400.0, false).as_style_ref().resolved_line_height(),
        Some(LineHeight::Absolute(32.0))
    );
    assert_eq!(
        lead_md.resolve(800.0, false).as_style_ref().resolved_line_height(),
        Some(LineHeight::Absolute(28.0)),
        "md:text-lg paired line-height must beat base leading-8 at md"
    );

    // Explicit `leading-8` still beats `text-lg` in the same band
    let lg_lead = parse_classes("text-lg leading-8").unwrap();
    assert_eq!(
        lg_lead.as_style_ref().resolved_line_height(),
        Some(LineHeight::Absolute(32.0))
    );

    // Arbitrary `text-[20px]` has no paired line-height, so `leading-8` is preserved
    let lead_arb = parse_classes("leading-8 text-[20px]").unwrap();
    assert_eq!(
        lead_arb.as_style_ref().resolved_line_height(),
        Some(LineHeight::Absolute(32.0))
    );
}

#[test]
fn phase2_3_theme_var_partial_override_and_lossless_merge() {
    let theme = IssTheme::new()
        .var("--space", 24.0)
        .var("--brand", palette::EMERALD_500);

    // `p-(--space).merge(px-2)` -> top/bottom=24 from `--space`, left/right=8 from `px-2`!
    let partial = parse_classes("p-(--space)")
        .unwrap()
        .merge(parse_classes("px-2").unwrap())
        .resolve_theme(&theme);
    assert_eq!(
        partial.as_style_ref().resolved_padding(),
        [24.0, 8.0, 24.0, 8.0]
    );

    // Reverse `px-2.merge(p-(--space))` -> all 4 sides = 24!
    let full = parse_classes("px-2")
        .unwrap()
        .merge(parse_classes("p-(--space)").unwrap())
        .resolve_theme(&theme);
    assert_eq!(full.as_style_ref().resolved_padding(), [24.0; 4]);

    // Theme var + logical merge in RTL
    let rtl_vp = ViewportResolveCtx {
        width: 800.0,
        direction: IssDirection::Rtl,
        ..ViewportResolveCtx::default()
    };
    let theme_rtl = parse_classes("p-(--space)")
        .unwrap()
        .merge(parse_classes("ps-2").unwrap())
        .as_style_ref()
        .resolve_theme_and_viewport(&[&theme], &rtl_vp);
    assert_eq!(
        theme_rtl.as_style_ref().resolved_padding(),
        [24.0, 8.0, 24.0, 24.0]
    );

    // Concrete vs theme ordering in single string
    assert_eq!(
        parse_classes("bg-(--brand) bg-red-500")
            .unwrap()
            .resolve_theme(&theme)
            .get_bg(),
        Some(palette::RED_500)
    );
    assert_eq!(
        parse_classes("bg-red-500 bg-(--brand)")
            .unwrap()
            .resolve_theme(&theme)
            .get_bg(),
        Some(palette::EMERALD_500)
    );
}

#[test]
fn phase2_3_merge_strict_associativity_and_css_cascade_mode() {
    let cases: [(&str, &str, &str); 5] = [
        // 1. Base shorthand/axis/longhand
        ("p-4 bg-zinc-900", "px-2 rounded-xl", "pl-6 p-8"),
        // 2. Logical + physical across LTR and RTL
        ("ps-4 border-s-2", "pl-2 pr-6", "ps-8 border-r-4"),
        // 3. Variants + `!important`
        (
            "p-2! hover:bg-red-500 dark:p-4",
            "p-6 hover:bg-blue-500 md:p-8",
            "hover:bg-green-500 p-10!",
        ),
        // 4. Extended selectors + pseudo-elements + markers
        (
            "group group-hover:bg-red-500 first:p-2",
            "dark:group-hover:bg-blue-500 before:content-['*']",
            "group-hover:text-white first:px-4",
        ),
        // 5. Live theme vars mixed with concrete overrides
        (
            "p-(--space) bg-(--brand)",
            "px-2 dark:bg-(--brand)",
            "bg-sky-500 pt-1",
        ),
    ];

    let rtl_vp = ViewportResolveCtx {
        width: 1024.0,
        is_dark: true,
        direction: IssDirection::Rtl,
        ..ViewportResolveCtx::default()
    };
    let sctx = SelectorEvalContext::new()
        .with_viewport_width(1024.0)
        .with_dark(true)
        .with_direction(IssDirection::Rtl)
        .with_self_states(NodeStateFlags::HOVER)
        .with_group_states(NodeStateFlags::HOVER);
    let theme = IssTheme::new()
        .var("--space", 20.0)
        .var("--brand", palette::VIOLET_500);

    for (sa, sb, sc) in cases {
        let a = parse_classes(sa).unwrap();
        let b = parse_classes(sb).unwrap();
        let c = parse_classes(sc).unwrap();

        let left_assoc = (a.clone().merge(&b)).merge(&c);
        let right_assoc = a.clone().merge(b.clone().merge(&c));

        assert_eq!(left_assoc, right_assoc, "associativity failed for ({sa} | {sb} | {sc})");
        assert_eq!(
            left_assoc.as_style_ref().resolve_theme_and_viewport(&[&theme], &rtl_vp),
            right_assoc.as_style_ref().resolve_theme_and_viewport(&[&theme], &rtl_vp),
            "RTL+theme associativity failed for ({sa} | {sb} | {sc})"
        );
        assert_eq!(
            left_assoc.resolve_theme(&theme).resolve_with_selector_ctx(&sctx),
            right_assoc.resolve_theme(&theme).resolve_with_selector_ctx(&sctx),
            "selector associativity failed for ({sa} | {sb} | {sc})"
        );
    }

    // Two-sided identity with `IssStyle::EMPTY`
    let sample = parse_classes("ps-4 pl-2 hover:bg-sky-500").unwrap();
    assert_eq!(IssStyle::EMPTY.merge(&sample), sample);
    assert_eq!(sample.clone().merge(IssStyle::EMPTY), sample);

    // Pure CSS cascade merge (`merge_css_cascade`) matches single-string Tailwind v4 cascade
    let css_merged = parse_classes("px-4")
        .unwrap()
        .merge_css_cascade(parse_classes("p-6").unwrap());
    assert_eq!(css_merged, parse_classes("px-4 p-6").unwrap());
    assert_eq!(
        css_merged.as_style_ref().resolved_padding(),
        [24.0, 16.0, 24.0, 16.0]
    );

    // Default `.merge()` preserves `tailwind-merge` caller-override semantics
    let tw_merged = parse_classes("px-4")
        .unwrap()
        .merge(parse_classes("p-6").unwrap());
    assert_eq!(tw_merged.as_style_ref().resolved_padding(), [24.0; 4]);
    assert_eq!(
        tw_merged.resolve_with_states(800.0, false, VariantKey::BASE).as_style_ref().resolved_padding(),
        [24.0; 4]
    );
}

#[test]
fn phase2_3_memory_budgets_preserved() {
    assert_eq!(size_of::<TwStyle>(), 8, "TwStyle must remain 8 B Copy handle");
    assert!(size_of::<HotStyle>() <= 128, "HotStyle must remain <= 128 B");
    assert_eq!(size_of::<DeclStorage>(), 16, "DeclStorage must be 16 B");
    assert!(size_of::<Decl>() <= 48, "Decl must remain compact");
    assert!(size_of::<IssStyle>() <= 192, "IssStyle must remain <= 192 B");
    assert!(
        size_of::<ColdLayout>() <= 208,
        "ColdLayout shrank after deleting 6 inline/block size fields and phys_side_mask (got {} B)",
        size_of::<ColdLayout>()
    );
}
