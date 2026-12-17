//! Pass Q2 root-cause regression tests for `iss-core` parser, cascade, monoid, and CSS emission
//! (P1-21): `border-style` shorthand arbitration, multi-value scroll shorthands, grid line
//! shorthand end reset, `auto-cols-[...]` underscores, `will-change` emission, radial slots,
//! `background-*` modifier strip, and removal of silent fallback leaks.

use crate::style::{EvalEnv, InheritedEnv};
use crate::{parse_classes, IssLength, SelectorEvalContext};

#[test]
fn q2_higher_ranked_border_style_shorthand_overrides_lower_ranked_side_longhand() {
    let spec = parse_classes("[border-top-style:dashed] hover:border-solid").unwrap();
    let hover = SelectorEvalContext::new().with_self_states(crate::NodeStateFlags::HOVER);
    let c = spec.compute_with_ctx(&InheritedEnv::default(), &EvalEnv::default(), &hover);
    assert_eq!(c.surface.border_styles.side(0), crate::style::BorderStyle::Solid);
    let idle = SelectorEvalContext::new();
    let c = spec.compute_with_ctx(&InheritedEnv::default(), &EvalEnv::default(), &idle);
    assert_eq!(c.surface.border_styles.side(0), crate::style::BorderStyle::Dashed);
}

#[test]
fn q2_multi_value_scroll_margin_shorthand_ranks_below_axis_utilities() {
    for classes in ["[scroll-margin:1px_2px] scroll-mx-8", "scroll-mx-8 [scroll-margin:1px_2px]"] {
        let m = parse_classes(classes).unwrap().as_style_ref().scroll_margin();
        assert_eq!(m.left, Some(IssLength::Px(32.0)), "{classes}: axis utility wins");
        assert_eq!(m.top, Some(IssLength::Px(1.0)), "{classes}: shorthand keeps vertical");
    }
}

#[test]
fn q2_grid_line_shorthand_resets_end_and_auto_tracks_accept_tailwind_underscores() {
    let s = parse_classes("[grid-column:2]").unwrap();
    assert_eq!(s.as_style_ref().grid_col_end(), Some(crate::GridLine::Auto));
    assert_eq!(s.as_style_ref().grid_col_start(), Some(crate::GridLine::Line(2)));
    assert!(parse_classes("auto-cols-[minmax(0,_1fr)]").is_ok());
    assert!(parse_classes("auto-rows-[minmax(2rem,_auto)]").is_ok());
}

#[test]
fn q2_silent_fallbacks_are_rejected() {
    assert!(parse_classes("list-image-[invalid]").is_err());
    assert!(parse_classes("list-image-[none]").is_ok());
    assert!(parse_classes("list-image-[url(/x.png)]").is_ok());
    assert!(parse_classes("transition-[bogus]").is_err());
    assert!(parse_classes("transition-[opacity]").is_ok());
    assert!(parse_classes("transition-[--wp-accent,--wp-signal]").is_ok(), "custom properties stay valid");
    assert!(parse_classes("transition-(--foo)").is_err());
    assert!(parse_classes("ease-(--foo)").is_err());
    assert!(parse_classes("[transition-property:bogus]").is_err());
    for bad in ["[mask-mode:alpha,bogus]", "[mask-clip:border-box,bogus]", "[mask-repeat:repeat,bogus]"] {
        assert!(parse_classes(bad).is_err(), "{bad} must reject invalid tail items");
    }
}

#[test]
fn q2_will_change_opacity_and_filter_reach_css_emission() {
    let css = parse_classes("will-change-[opacity,filter]").unwrap().to_inline_css();
    assert!(css.contains("will-change: opacity, filter"), "got {css}");
}

#[test]
fn q2_radial_slots_override_authored_shape_and_extent() {
    use crate::values::{GradientKind, PaintImage, RadialSizeSpec};
    use crate::{RadialExtent, RadialShape};
    let s = parse_classes("bg-radial-[at_25%_25%] from-white to-indigo-900")
        .unwrap()
        .bg_radial_circle()
        .bg_radial_extent(RadialExtent::ClosestSide);
    let c = s.compute(&InheritedEnv::default(), &EvalEnv::default());
    let layer = c.surface.background_layers.iter().next().expect("one gradient layer");
    let PaintImage::Gradient(g) = &layer.source else {
        panic!("expected gradient layer");
    };
    let spec = g.tile_spec.as_ref().expect("exact tile spec");
    match &spec.kind {
        GradientKind::Radial { shape, size, .. } => {
            assert_eq!(*shape, RadialShape::Circle);
            assert!(matches!(size, RadialSizeSpec::Extent(RadialExtent::ClosestSide)));
        }
        other => panic!("expected radial kind, got {other:?}"),
    }
}

#[test]
fn q2_bg_modifier_lists_do_not_resurrect_after_override() {
    let base = parse_classes("[background-size:10px,20px] [background-image:linear-gradient(red,blue)]")
        .unwrap();
    let over = parse_classes("bg-auto").unwrap();
    let merged = base.mix(over);
    let c = merged.as_style_ref().compute_default();
    assert!(
        c.surface.background_layers.iter().all(|l| l.size == crate::BgSize::Auto),
        "stale size_list must not survive an override"
    );
}
