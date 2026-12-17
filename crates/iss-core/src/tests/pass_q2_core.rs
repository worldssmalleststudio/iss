//! Pass Q2 root-cause regression tests for `iss-core`:
//! - P1-13..P1-16: CSS Color 4/5 parsing, hue fixup, deferred `light-dark()` in tokens and SVG paint
//! - P1-17..P1-20: typed CSS4 math IR (`clamp`, division by zero, unit conflation, RPN depth),
//!   non-linear `calc()` sizing, container units, live-unit dependency detection

use crate::css_color::{parse_color_mix_body, parse_hue_deg, parse_hwb_body, split_top_level_commas};
use crate::parser::spec_ast::{parse_calc_to_length_expr, parse_css_length_expr, parse_token_expr};
use crate::style::{EvalEnv, InheritedEnv};
use crate::token::TokenExpr;
use crate::values::length::eval_resolved_rpn;
use crate::values::{
    ColorExpr, ContainerUnit, LengthExpr, ResolvedCalcOp, ResolvedLength,
};
use crate::{parse_classes, IssColor, IssLength, SelectorEvalContext};

fn rgb(c: crate::css_color::ColorF) -> [u8; 3] {
    let i = c.to_iss_color();
    [i.r, i.g, i.b]
}

// ---------------------------------------------------------------------------------------------
// P1-13 / P1-16: CSS Color 4 parsing
// ---------------------------------------------------------------------------------------------

#[test]
fn q2_longer_hue_boundary_and_hwb_hue_not_flipped() {
    // `longer` with equal hues (diff == 0) must lengthen the *second* hue (CSS Color 4 12.4):
    // 75% red + 25% red in HSL `longer` lands on hue 90, not 270.
    let mixed = parse_color_mix_body("in hsl longer hue, hsl(0 100% 50%) 75%, hsl(0 100% 50%) 25%", |s| {
        crate::color::parse_css_color_f(s)
    })
    .expect("longer hue mix");
    let [r, g, b] = rgb(mixed);
    assert!(r.abs_diff(128) <= 2 && g >= 253 && b <= 2, "hue 90 expected, got {r},{g},{b}");

    // Opposite hues (diff == -180 boundary) take the other half of the circle for `longer`.
    let opp = parse_color_mix_body("in hsl longer hue, hsl(180 100% 50%), hsl(0 100% 50%)", |s| {
        crate::color::parse_css_color_f(s)
    })
    .expect("opposite longer hue mix");
    let [r, _g, _b] = rgb(opp);
    assert!(r > 0, "mix must stay a saturated chroma, got r={r}");

    // Out-of-gamut sRGB must keep its RGB hue in HWB (HSL adds 180 degrees for negative sat).
    let wide = parse_css_color_f_for_test("color-mix(in hwb, #ff0000 50%, #ff0000 50%)");
    assert_eq!(rgb(wide), [255, 0, 0]);
}

fn parse_css_color_f_for_test(s: &str) -> crate::css_color::ColorF {
    crate::color::parse_css_color_f(s).unwrap_or_else(|| panic!("color should parse: {s}"))
}

#[test]
fn q2_color_function_parsing_is_case_insensitive_and_finite_checked() {
    // Case-insensitive `in` and angle units.
    assert!(crate::color::parse_css_color_f("color-mix(IN srgb, #ff0000, #0000ff)").is_some());
    assert_eq!(parse_hue_deg("0.5TURN"), Some(180.0));
    assert!((parse_hue_deg("200GRAD").unwrap() - 180.0).abs() < 1e-9);
    assert!((parse_hue_deg("3.14159265RAD").unwrap() - 180.0).abs() < 1e-3);
    assert_eq!(parse_hue_deg("90DEG"), Some(90.0));

    // Newlines / carriage returns separate a `color-mix()` color from its percentage.
    assert!(crate::color::parse_css_color_f("color-mix(in srgb, #ff0000\n30%, #0000ff\r\n70%)").is_some());

    // `hsl()` rejects non-finite saturation even though clamping would have hidden it.
    assert!(crate::color::parse_css_color_f("hsl(120 inf% 50%)").is_none());
    assert!(crate::color::parse_css_color_f("hsl(120 50% nan%)").is_none());
    assert!(crate::color::parse_css_color_f("hsl(120DEG 50% 50%)").is_some());

    // HWB whiteness/blackness are normalized (not clamped) when they overshoot 100%.
    let over = parse_hwb_body("0 150% 50%").expect("hwb overshoot");
    let [r, g, b] = rgb(over);
    assert_eq!((r, g, b), (191, 191, 191), "150/(150+50) gray = 0.75");
}

#[test]
fn q2_split_top_level_commas_still_respects_parentheses() {
    assert_eq!(split_top_level_commas("a, f(b, c), d"), vec!["a", "f(b, c)", "d"]);
}

// ---------------------------------------------------------------------------------------------
// P1-17 / P1-18: typed CSS math
// ---------------------------------------------------------------------------------------------

#[test]
fn q2_clamp_prefers_min_when_min_exceeds_max_and_division_by_zero_is_not_identity() {
    // CSS Values 4 10.4: clamp(MIN, VAL, MAX) == max(MIN, min(VAL, MAX)); MIN wins when MIN > MAX.
    let tape = [
        ResolvedCalcOp::Px(100.0),
        ResolvedCalcOp::Px(50.0),
        ResolvedCalcOp::Px(10.0),
        ResolvedCalcOp::Clamp,
    ];
    assert_eq!(eval_resolved_rpn(&tape, 0.0), 100.0);

    // `calc(100px / 0)` resolves to a non-finite value (collapsed to 0), never the dividend.
    let div0 = [ResolvedCalcOp::Px(100.0), ResolvedCalcOp::Div(0.0)];
    assert_eq!(eval_resolved_rpn(&div0, 0.0), 0.0);
    let div_bin = [
        ResolvedCalcOp::Px(100.0),
        ResolvedCalcOp::Px(0.0),
        ResolvedCalcOp::DivBinary,
    ];
    assert_eq!(eval_resolved_rpn(&div_bin, 0.0), 0.0);

    // An infinite intermediate still participates in min()/clamp() like IEEE/CSS.
    let min_inf = [
        ResolvedCalcOp::Px(100.0),
        ResolvedCalcOp::Px(1.0),
        ResolvedCalcOp::Div(0.0),
        ResolvedCalcOp::Min,
    ];
    assert_eq!(eval_resolved_rpn(&min_inf, 0.0), 100.0);

    // The folded (static) path must not return the dividend either.
    let folded = LengthExpr::<crate::storage::OwnedStorage>::Calc(std::sync::Arc::from(vec![
        crate::values::CalcOp::Px(100.0),
        crate::values::CalcOp::Div(0.0),
    ]))
    .resolve_to_length(16.0, 16.0, 24.0, 1280.0, 720.0, 1280.0, 720.0);
    assert_eq!(folded.resolve_px(0.0), 0.0);
}

#[test]
fn q2_deeply_nested_rpn_never_silently_drops_operands() {
    // 24 operands on the stack before any reduction (> the 16 inline slots).
    let mut tape = Vec::new();
    for _ in 0..24 {
        tape.push(ResolvedCalcOp::Px(1.0));
    }
    for _ in 0..23 {
        tape.push(ResolvedCalcOp::Add);
    }
    assert_eq!(eval_resolved_rpn(&tape, 0.0), 24.0);
}

#[test]
fn q2_calc_rejects_unit_conflation_and_zero_division() {
    assert!(parse_calc_to_length_expr("calc(10px * 20px)").is_none(), "length * length");
    assert!(parse_calc_to_length_expr("calc(10px / 2px)").is_none(), "length / length");
    assert!(parse_calc_to_length_expr("calc(100% - 16)").is_none(), "length - number");
    assert!(parse_calc_to_length_expr("calc(10px / 0)").is_none(), "literal / 0");
    assert!(parse_calc_to_length_expr("calc(10px * 2)").is_some());
    assert!(parse_calc_to_length_expr("calc(2 * 10px)").is_some());
    assert!(parse_calc_to_length_expr("calc(100% / 3)").is_some());
    assert!(parse_calc_to_length_expr("clamp(10px, 50%, 2rem)").is_some());
    assert!(parse_calc_to_length_expr("min(10px, 5)").is_none(), "min(length, number)");
}

// ---------------------------------------------------------------------------------------------
// P1-19 / P1-20: non-linear sizes and container units
// ---------------------------------------------------------------------------------------------

#[test]
fn q2_nonlinear_calc_sizes_are_not_linearized_and_linear_ones_survive() {
    // `min(100%, 400px)` / `clamp(200px, 50%, 600px)` are not `a% + b px`.
    for cls in ["w-[min(100%,400px)]", "w-[max(50%,200px)]", "w-[clamp(200px,50%,600px)]"] {
        let w = parse_classes(cls).unwrap().as_style_ref().width();
        assert_eq!(w, Some(IssLength::Auto), "{cls} must not be linearized: {w:?}");
    }
    // Truly linear expressions keep the compact encoding.
    let lin = parse_classes("w-[calc(100%-2rem)]").unwrap().as_style_ref().width();
    assert_eq!(lin, Some(IssLength::CalcLinear(10_000, -256)));
}

#[test]
fn q2_container_units_clamp_dims_and_follow_writing_mode() {
    let cqi = LengthExpr::<crate::storage::OwnedStorage>::Container(ContainerUnit::Cqi, 50.0);
    let cqb = LengthExpr::<crate::storage::OwnedStorage>::Container(ContainerUnit::Cqb, 50.0);
    let px = |e: &LengthExpr<crate::storage::OwnedStorage>, w: f32, h: f32, vertical: bool| {
        e.resolve_with_container_axes(16.0, 16.0, 24.0, 1280.0, 720.0, w, h, vertical, |_| None)
            .resolve_px(0.0)
    };
    // Horizontal writing mode: inline == width, block == height.
    assert_eq!(px(&cqi, 200.0, 100.0, false), 100.0);
    assert_eq!(px(&cqb, 200.0, 100.0, false), 50.0);
    // Vertical writing mode swaps the logical axes.
    assert_eq!(px(&cqi, 200.0, 100.0, true), 50.0);
    assert_eq!(px(&cqb, 200.0, 100.0, true), 100.0);
    // Negative / NaN container dimensions resolve as zero rather than negative or NaN lengths.
    assert_eq!(px(&cqi, -40.0, 100.0, false), 0.0);
    assert_eq!(px(&cqi, f32::NAN, 100.0, false), 0.0);

    // `from_selector_ctx` must use the container height, not the viewport height.
    let mut ctx = SelectorEvalContext::new().with_viewport_width(1000.0);
    ctx.viewport_height = Some(800.0);
    ctx.container_width = Some(300.0);
    ctx.container_height = Some(120.0);
    let env = EvalEnv::from_selector_ctx(&ctx);
    assert_eq!(env.container_h_px, 120.0);
    ctx.container_height = None;
    assert_eq!(EvalEnv::from_selector_ctx(&ctx).container_h_px, 800.0);
}

#[test]
fn q2_live_unit_deps_cover_transform_and_filter() {
    for cls in [
        "[transform:translateX(10vw)]",
        "[filter:blur(2vw)]",
    ] {
        let s = parse_classes(cls).unwrap_or_else(|e| panic!("{cls}: {e:?}"));
        assert!(s.as_style_ref().has_live_unit_deps(), "{cls} must report live unit deps");
    }
    for cls in ["[transform:translateX(10px)]", "[filter:blur(2px)]"] {
        let s = parse_classes(cls).unwrap();
        assert!(!s.as_style_ref().has_live_unit_deps(), "{cls} has no live units");
    }
}

// ---------------------------------------------------------------------------------------------
// P1-15: deferred colors through tokens, `used_scheme` before Phase 0, SVG paint
// ---------------------------------------------------------------------------------------------

#[test]
fn q2_light_dark_token_follows_the_elements_own_color_scheme() {
    let spec = parse_classes("scheme-dark [--c:light-dark(#ffffff,#000000)] bg-[var(--c)]").unwrap();
    // `[--c:light-dark(...)]` must be a typed color token (not a font stack).
    match parse_token_expr("light-dark(#ffffff, #000000)") {
        TokenExpr::Color(ColorExpr::LightDark { light, dark }) => {
            assert_eq!(light, IssColor::hex(0xffffff));
            assert_eq!(dark, IssColor::hex(0x000000));
        }
        other => panic!("light-dark token must be a color, got {other:?}"),
    }
    // Light environment, element opts into `scheme-dark`: Phase 0 sees the element's own scheme.
    let computed = spec
        .compute(&InheritedEnv::default(), &EvalEnv::default().with_dark(false));
    assert_eq!(computed.surface.background_color, Some(IssColor::hex(0x000000)));
    let light = parse_classes("scheme-light [--c:light-dark(#ffffff,#000000)] bg-[var(--c)]").unwrap();
    let computed = light
        .compute(&InheritedEnv::default(), &EvalEnv::default().with_dark(true));
    assert_eq!(computed.surface.background_color, Some(IssColor::hex(0xffffff)));
}

#[test]
fn q2_chained_var_fallback_keeps_every_intermediate_token() {
    match parse_token_expr("var(--a, var(--b, #ff0000))") {
        TokenExpr::Color(ColorExpr::TokenChain { tokens, fallback, .. }) => {
            assert_eq!(tokens.len(), 2, "both --a and --b must survive");
            assert_eq!(fallback, Some(IssColor::hex(0xff0000)));
        }
        other => panic!("expected typed token chain, got {other:?}"),
    }
    match parse_css_length_expr("var(--a, var(--b, 4px))") {
        Some(LengthExpr::Calc(ops)) => {
            let r = LengthExpr::<crate::storage::OwnedStorage>::Calc(ops).resolve_with_tokens(
                16.0,
                16.0,
                24.0,
                1280.0,
                720.0,
                1280.0,
                720.0,
                |_| None,
            );
            assert_eq!(r, ResolvedLength::Px(4.0), "unbound chain resolves to its px fallback");
        }
        other => panic!("expected nested fallback tape, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------------------------
// P1-21: cascade, shorthands, silent fallback leaks
// ---------------------------------------------------------------------------------------------
