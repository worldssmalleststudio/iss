//! Wave 16 parity tests: CSS Color 4/5 (`color-mix()`, `oklab()`, `hwb()`, `light-dark()`,
//! `currentColor` alpha modifiers), arbitrary `vertical-align` / `text-indent`, and arbitrary
//! scroll-snap / scroll-padding / scroll-margin properties.

use crate::schema::PropId;
use crate::{
    parse_classes, IssColor, IssLength, ScrollSnapAlign, ScrollSnapStrictness, ScrollSnapType,
    VerticalAlign, ViewportResolveCtx,
};

fn close(c: IssColor, r: u8, g: u8, b: u8, a: u8) -> bool {
    c.r.abs_diff(r) <= 1 && c.g.abs_diff(g) <= 1 && c.b.abs_diff(b) <= 1 && c.a.abs_diff(a) <= 1
}

#[test]
fn wave16_color_mix_and_css_color_4_functions_resolve_statically() {
    let s = parse_classes("bg-[color-mix(in_srgb,#4f46e5_30%,#f59e0b_30%)]").expect("color-mix");
    let bg = s.as_style_ref().bg().expect("static color-mix background");
    assert!(close(bg, 162, 114, 120, 153), "alpha-normalized mix: {bg:?}");

    let s = parse_classes("bg-[color-mix(in_oklab,#10b981_40%,transparent)]").expect("transparent");
    let bg = s.as_style_ref().bg().expect("mix with transparent");
    assert!(close(bg, 0x10, 0xb9, 0x81, 102), "premultiplied transparent mix: {bg:?}");

    let s = parse_classes("bg-[hwb(205_12%_18%)]").expect("hwb");
    assert!(close(s.as_style_ref().bg().unwrap(), 31, 135, 209, 255));

    let s = parse_classes("bg-[oklab(0.62796_0.22486_0.12585)]").expect("oklab");
    assert!(close(s.as_style_ref().bg().unwrap(), 255, 0, 0, 255));

    let s = parse_classes("[background-color:color-mix(in_oklch_longer_hue,#ff0000,#0000ff)]")
        .expect("arbitrary property color-mix with hue method");
    assert!(s.as_style_ref().bg().is_some());

    let s = parse_classes("[border-color:color-mix(in_srgb,#0f172a_35%,#38bdf8)]")
        .expect("arbitrary border-color color-mix");
    assert!(s.as_style_ref().border_color().is_some());

    assert!(parse_classes("bg-[color-mix(in_srgb,#fff_0%,#000_0%)]").is_err());
    assert!(parse_classes("bg-[color-mix(in_srgb_longer_hue,#fff,#000)]").is_err());
}

#[test]
fn wave16_current_color_alpha_and_light_dark_are_deferred_color_expressions() {
    let s = parse_classes("text-emerald-600 bg-current/25 border-2 border-current/40")
        .expect("currentColor alpha modifiers");
    let r = s.as_style_ref();
    assert_eq!(r.current_color_alpha(PropId::BackgroundColor), Some(0.25));
    assert_eq!(r.current_color_alpha(PropId::BorderTopColor), Some(0.4));
    assert_eq!(r.current_color_alpha(PropId::BorderLeftColor), Some(0.4));
    assert!(r.bg_color_keyword().is_some());
    let css = s.to_inline_css();
    assert!(
        css.contains("color-mix(in oklab, currentColor 25%, transparent)"),
        "css={css}"
    );

    let s = parse_classes("bg-[light-dark(#f4f4f5,#18181b)] text-[light-dark(#18181b,#f4f4f5)]")
        .expect("light-dark");
    let r = s.as_style_ref();
    let light = IssColor::hex(0xf4f4f5);
    let dark = IssColor::hex(0x18181b);
    assert_eq!(r.light_dark_color(PropId::BackgroundColor), Some((light, dark)));
    assert_eq!(r.light_dark_color(PropId::Color), Some((dark, light)));
    assert!(s.to_inline_css().contains("light-dark(#f4f4f5, #18181b)"));

    // The used color-scheme selects the branch at compute time.
    let light_bg = parse_classes("scheme-light bg-[light-dark(#f4f4f5,#18181b)]").unwrap();
    let dark_bg = parse_classes("scheme-dark bg-[light-dark(#f4f4f5,#18181b)]").unwrap();
    assert_eq!(light_bg.compute_default().surface.background_color, Some(light));
    assert_eq!(dark_bg.compute_default().surface.background_color, Some(dark));

    let s = parse_classes("border-[light-dark(#a1a1aa,#52525b)]/50").expect("light-dark alpha");
    let (l, d) = s.as_style_ref().light_dark_color(PropId::BorderTopColor).unwrap();
    assert_eq!((l.a, d.a), (128, 128));
}

#[test]
fn wave16_arbitrary_vertical_align_and_text_indent() {
    let s = parse_classes("[vertical-align:middle] [text-indent:14px]").expect("arbitrary");
    let r = s.as_style_ref();
    assert_eq!(r.vertical_align(), Some(VerticalAlign::Middle));
    assert_eq!(r.text_indent(), Some(14.0));
    let s = parse_classes("[vertical-align:-4px] [text-indent:-0.75rem]").expect("signed");
    assert_eq!(s.as_style_ref().vertical_align(), Some(VerticalAlign::Px(-4.0)));
    assert_eq!(s.as_style_ref().text_indent(), Some(-12.0));
    assert!(parse_classes("[vertical-align:sideways]").is_err());
}

#[test]
fn wave16_arbitrary_scroll_snap_padding_and_margin() {
    let s = parse_classes(
        "[scroll-snap-type:x_mandatory] [scroll-padding-inline:16px] [scroll-snap-align:center] [scroll-margin-inline:8px]",
    )
    .expect("arbitrary scroll-snap properties");
    let resolved = s.resolve_viewport(&ViewportResolveCtx::new(520.0));
    let r = resolved.as_style_ref();
    assert_eq!(r.scroll_snap_type(), Some(ScrollSnapType::X));
    assert_eq!(r.scroll_snap_strictness(), Some(ScrollSnapStrictness::Mandatory));
    assert_eq!(r.scroll_snap_align(), Some(ScrollSnapAlign::Center));
    let pad = r.scroll_padding();
    assert_eq!((pad.left, pad.right), (Some(IssLength::Px(16.0)), Some(IssLength::Px(16.0))));
    let margin = r.scroll_margin();
    assert_eq!(
        (margin.left, margin.right),
        (Some(IssLength::Px(8.0)), Some(IssLength::Px(8.0)))
    );

    let s = parse_classes("[scroll-snap-type:block]").expect("omitted strictness");
    assert_eq!(s.as_style_ref().scroll_snap_type(), Some(ScrollSnapType::Y));
    assert_eq!(
        s.as_style_ref().scroll_snap_strictness(),
        Some(ScrollSnapStrictness::Proximity)
    );
    assert!(parse_classes("[scroll-padding:-4px]").is_err());
    assert!(parse_classes("[scroll-snap-align:start_end]").is_err());
}

#[test]
fn p0_9_non_ascii_utf8_in_math_and_round_never_panics() {
    for bad in [
        "w-[round(\u{20AC}\u{20AC},1px)]",
        "w-[round(\u{20AC})]",
        "[width:round(\u{20AC}\u{20AC}\u{20AC},2px)]",
        "w-[\u{20AC}\u{20AC})]",
        "[--x:\u{20AC}\u{20AC})]",
        "[--x:round(\u{20AC}\u{20AC})]",
        "w-[length:\u{20AC}\u{20AC})]",
        "w-[min(\u{20AC},10px)]",
    ] {
        let _ = parse_classes(bad);
    }
}

#[test]
fn p0_10_deeply_nested_color_mix_fails_closed_without_stack_overflow() {
    // 4-level nested color-mix within MAX_COLOR_PARSE_DEPTH succeeds.
    let mut ok_expr = String::from("#ff0000");
    for _ in 0..4 {
        ok_expr = format!("color-mix(in_srgb,{ok_expr}_50%,#0000ff)");
    }
    let ok_cls = format!("bg-[{ok_expr}]");
    assert!(
        parse_classes(&ok_cls).is_ok(),
        "4-level nested color-mix should succeed"
    );

    // 48-level nested color-mix exceeds MAX_COLOR_PARSE_DEPTH and fails closed cleanly.
    let mut deep_expr = String::from("#ff0000");
    for _ in 0..48 {
        deep_expr = format!("color-mix(in_srgb,{deep_expr}_50%,#0000ff)");
    }
    let deep_cls = format!("bg-[{deep_expr}]");
    assert!(
        parse_classes(&deep_cls).is_err(),
        "48-level nested color-mix must fail closed without overflowing the stack"
    );
}
