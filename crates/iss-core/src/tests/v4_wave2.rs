//! Tailwind CSS v4 Wave 2 parity tests:
//! - Mixed-unit linear `calc()` (`w-[calc(100%-2rem)]`, `w-[calc(50%+12px)]`, `calc((100%-32px)/2)`)
//! - Compile-time memory budgets (`IssLength == 8 B`, `Option<IssLength> == 8 B`, `HotStyle <= 128 B`,
//!   `CascadeKey <= 16 B`, `Decl <= 48 B`, `IssStyle <= 192 B`)
//! - `sr-only` / `focus:not-sr-only` cascade evaluation
//! - `divide-x/y-reverse`, `space-x/y-reverse`, and `contents` (`Display::Contents`)

use core::mem::{needs_drop, size_of};

use crate::{
    evaluate, parse_classes, Display, EvalCtx, IssLength, IssStyle, StaticStyleSpec, TwStyle,
    VariantKey,
};

#[test]
fn wave2_mixed_unit_calc_parsing_evaluation_css_and_budgets() {
    assert_eq!(size_of::<TwStyle>(), 8);
    assert_eq!(size_of::<IssLength>(), 8);
    assert_eq!(size_of::<Option<IssLength>>(), 8);
    assert!(!needs_drop::<StaticStyleSpec>());
    assert!(size_of::<IssStyle>() <= 192);

    let s1 = parse_classes("w-[calc(100%-2rem)]").expect("calc(100%-2rem)");
    assert_eq!(s1.width(), Some(IssLength::CalcLinear(10_000, -256)));
    assert!((IssLength::eval_calc_linear(10_000, -256, 400.0) - 368.0).abs() < 1e-3);
    assert!(
        s1.to_inline_css().contains("width: calc(100% - 32px)"),
        "css={}",
        s1.to_inline_css()
    );

    let s2 = parse_classes("w-[calc(50%+12px)] h-[calc(100%_-_1.5rem)]").expect("spaced/unspaced calc");
    assert_eq!(s2.width(), Some(IssLength::CalcLinear(5_000, 96)));
    assert_eq!(s2.height(), Some(IssLength::CalcLinear(10_000, -192)));
    assert!((IssLength::eval_calc_linear(5_000, 96, 400.0) - 212.0).abs() < 1e-3);
    assert!((IssLength::eval_calc_linear(10_000, -192, 200.0) - 176.0).abs() < 1e-3);
    assert!(
        s2.to_inline_css().contains("width: calc(50% + 12px)"),
        "css={}",
        s2.to_inline_css()
    );

    let s3 = parse_classes("w-[calc((100%-32px)/2)]").expect("grouped linear calc");
    assert_eq!(s3.width(), Some(IssLength::CalcLinear(5_000, -128)));
    assert!((IssLength::eval_calc_linear(5_000, -128, 400.0) - 184.0).abs() < 1e-3);

    // Degenerate linear expressions reduce cleanly to pure Px / Percent.
    let pure_px = parse_classes("w-[calc(0%+48px)]").expect("pure px calc");
    assert_eq!(pure_px.width(), Some(IssLength::Px(48.0)));
    let pure_pct = parse_classes("w-[calc(75%-0px)]").expect("pure pct calc");
    assert_eq!(pure_pct.width(), Some(IssLength::Percent(75.0)));

    // Invalid nonlinear / divide-by-zero calc expressions fail closed.
    assert!(parse_classes("w-[calc(100%*2px)]").is_err());
    assert!(parse_classes("w-[calc(100%/0)]").is_err());
}

#[test]
fn wave2_sr_only_focus_not_sr_only_and_reverse_and_contents() {
    let skip = parse_classes("sr-only focus:not-sr-only focus:px-4 focus:py-2")
        .expect("sr-only focus:not-sr-only");
    let unfocused = evaluate(&skip.as_style_ref(), &EvalCtx::default());
    assert!(unfocused.is_sr_only());

    let focus_ctx = EvalCtx {
        active_states: VariantKey::FOCUS,
        ..EvalCtx::default()
    };
    let focused = evaluate(&skip.as_style_ref(), &focus_ctx);
    assert!(!focused.is_sr_only());
    assert_eq!(focused.resolved_padding(), [8.0, 16.0, 8.0, 16.0]);

    let rev = parse_classes("divide-x-2 divide-x-reverse divide-y-2 divide-y-reverse space-x-4 space-x-reverse space-y-2 space-y-reverse")
        .expect("reverse utilities");
    let rref = rev.as_style_ref();
    assert!(rref.divide_x_reverse());
    assert!(rref.divide_y_reverse());
    assert!(rref.space_x_reverse());
    assert!(rref.space_y_reverse());

    let contents = parse_classes("contents").expect("display contents");
    assert_eq!(contents.display(), Some(Display::Contents));
}

#[test]
fn parser_rejects_deep_calc_unary_chains_and_handles_i32_min_z_index_without_panicking() {
    // Deep unary chains in both linear calc (`w-[calc(...)]`) and scalar calc (`p-[calc(...)]`)
    // must fail closed via depth limit (never overflow depth: u8 or stack!).
    let plus_chain = format!("w-[calc({}1px)]", "+".repeat(300));
    assert!(parse_classes(&plus_chain).is_err());

    let minus_chain = format!("p-[calc({}1px)]", "-".repeat(300));
    assert!(parse_classes(&minus_chain).is_err());

    // `-z-[-2147483648]` negates i32::MIN safely via saturating_neg() and clamps to i16::MAX.
    let z = parse_classes("-z-[-2147483648]").expect("-z-[-2147483648]");
    assert_eq!(z.as_style_ref().z_index(), Some(crate::ZIndex::Value(i16::MAX)));
}

#[test]
fn authored_and_resolved_corners_enforce_type_invariants() {
    use crate::{AuthoredCorners, ResolvedCorners};

    assert_eq!(core::mem::size_of::<AuthoredCorners>(), 16);
    assert_eq!(core::mem::size_of::<ResolvedCorners>(), 16);

    // Negative and non-finite inputs sanitize cleanly in `ResolvedCorners` and `from_px`.
    let sanitized = ResolvedCorners::from_px([-50.0, f32::NAN, f32::INFINITY, 12.0]);
    assert_eq!(sanitized.to_array(), [0.0, 0.0, 0.0, 12.0]);
    assert_eq!(sanitized.max_radius(), 12.0);
    assert_eq!(ResolvedCorners::uniform(-10.0), ResolvedCorners::ZERO);
    assert_eq!(ResolvedCorners::uniform(f32::NAN), ResolvedCorners::ZERO);

    let px_authored = AuthoredCorners::from_px([-50.0, f32::NAN, 8.0, 4.0]);
    assert!(!px_authored.has_percent());
    assert_eq!(px_authored.as_authored_raw(), [0.0, 0.0, 8.0, 4.0]);

    // Mixed percentage + pixel corners resolve against min(w, h) cleanly without leaking negatives.
    let mixed = parse_classes("rounded-tl-[25%] rounded-br-lg").unwrap();
    let authored = mixed.as_style_ref().authored_border_radius();
    assert!(authored.has_percent());
    assert_eq!(authored.as_authored_raw(), [-25.0, 0.0, 8.0, 0.0]);
    assert_eq!(authored.resolve(100.0, 60.0).to_array(), [15.0, 0.0, 8.0, 0.0]);
    assert_eq!(authored.resolve(f32::NAN, 60.0).to_array(), [0.0, 0.0, 8.0, 0.0]);
    assert_eq!(authored.resolve_px_only().to_array(), [0.0, 0.0, 8.0, 0.0]);

    // Scale, inset, inset_edges, outset preserve finite non-negative invariant.
    let r = ResolvedCorners::from_px([16.0, 12.0, 8.0, 4.0]);
    assert_eq!(r.scale(2.0).to_array(), [32.0, 24.0, 16.0, 8.0]);
    assert_eq!(r.scale(-1.0), ResolvedCorners::ZERO);
    assert_eq!(r.scale(f32::NAN), ResolvedCorners::ZERO);
    assert_eq!(r.inset(6.0).to_array(), [10.0, 6.0, 2.0, 0.0]);
    assert_eq!(r.inset_edges(2.0, 4.0, 6.0, 8.0).to_array(), [8.0, 8.0, 2.0, 0.0]);

    // Interpolation preserves percentage encoding without clamping negatives to 0.
    let a = AuthoredCorners::from_raw_authored([-20.0, 0.0, 8.0, -50.0]);
    let b = AuthoredCorners::from_raw_authored([-40.0, -50.0, 16.0, 0.0]);
    let mid = a.interpolate(b, 0.5);
    assert!(mid.has_percent());
    assert_eq!(mid.as_authored_raw(), [-30.0, -25.0, 12.0, -25.0]);
    assert_eq!(mid.resolve(100.0, 100.0).to_array(), [30.0, 25.0, 12.0, 25.0]);
}

#[test]
fn pseudo_fast_path_under_drop_resolved_decls() {
    use crate::{IssDirection, PseudoElement, SelectorEvalContext, ViewportResolveCtx};

    // 1. `dark:before:content-['Hi']` under `is_dark = Some(true)` and `Some(false)`.
    let owned_dark_before =
        parse_classes("bg-white dark:before:content-['Hi']").expect("dark:before:content");

    for dark in [true, false] {
        let ctx = EvalCtx {
            is_dark: Some(dark),
            drop_resolved_decls: true,
            ..EvalCtx::default()
        };
        let eval_owned = evaluate(&owned_dark_before.as_style_ref(), &ctx);
        let p_owned =
            eval_owned.resolve_pseudo_style(PseudoElement::Before, &SelectorEvalContext::new());
        if dark {
            let content = p_owned.as_ref().and_then(|s| s.as_style_ref().content_str().map(str::to_owned));
            assert_eq!(content.as_deref(), Some("Hi"));
        } else {
            assert!(p_owned.is_none());
            assert!(!eval_owned.as_style_ref().has_pseudo_element(PseudoElement::Before));
        }
    }

    // 2. `md:before:text-red-500` under `viewport_width = Some(800.0)` and `Some(500.0)`.
    let owned_md_before =
        parse_classes("bg-white md:before:text-red-500").expect("md:before:text-red-500");

    for (width, should_match) in [(800.0_f32, true), (500.0_f32, false)] {
        let ctx = EvalCtx {
            viewport_width: Some(width),
            drop_resolved_decls: true,
            ..EvalCtx::default()
        };
        let eval_owned = evaluate(&owned_md_before.as_style_ref(), &ctx);
        let p_owned =
            eval_owned.resolve_pseudo_style(PseudoElement::Before, &SelectorEvalContext::new());
        if should_match {
            assert!(
                p_owned.as_ref().and_then(|s| s.as_style_ref().text_color()).is_some(),
                "expected md:before text color at width={width}"
            );
        } else {
            assert!(p_owned.is_none());
            assert!(!eval_owned.as_style_ref().has_pseudo_element(PseudoElement::Before));
        }
    }

    // 3. `dark:marker:text-red-500` under `is_dark = Some(true)` and `Some(false)`.
    let owned_dark_marker =
        parse_classes("list-disc dark:marker:text-red-500").expect("dark:marker:text-red-500");

    for dark in [true, false] {
        let ctx = EvalCtx {
            is_dark: Some(dark),
            drop_resolved_decls: true,
            ..EvalCtx::default()
        };
        let eval_owned = evaluate(&owned_dark_marker.as_style_ref(), &ctx);
        let p_owned =
            eval_owned.resolve_pseudo_style(PseudoElement::Marker, &SelectorEvalContext::new());
        if dark {
            assert!(
                p_owned.as_ref().and_then(|s| s.as_style_ref().text_color()).is_some(),
                "expected dark:marker text color for dark=true"
            );
        } else {
            assert!(p_owned.is_none());
            assert!(!eval_owned.as_style_ref().has_pseudo_element(PseudoElement::Marker));
        }
    }

    // 4. `rtl:before:content-['RTL']` under `media_vp` with RTL vs LTR direction.
    let owned_rtl_before =
        parse_classes("bg-white rtl:before:content-['RTL']").expect("rtl:before:content");

    for (dir, should_match) in [(IssDirection::Rtl, true), (IssDirection::Ltr, false)] {
        let mut vp = ViewportResolveCtx::new(800.0);
        vp.direction = dir;
        let ctx = EvalCtx::from_viewport(&vp).with_drop_resolved_decls(true);
        let eval_owned = evaluate(&owned_rtl_before.as_style_ref(), &ctx);
        let p_owned =
            eval_owned.resolve_pseudo_style(PseudoElement::Before, &SelectorEvalContext::new());
        if should_match {
            let content = p_owned.as_ref().and_then(|s| s.as_style_ref().content_str().map(str::to_owned));
            assert_eq!(content.as_deref(), Some("RTL"));
        } else {
            assert!(p_owned.is_none());
        }
    }
}
