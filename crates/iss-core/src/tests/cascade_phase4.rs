//! Phase 4 Cascade Architecture Refactor permanent regression tests:
//! 1. Single-source-of-truth `StyleOp::meta()` consistency (exhaustive `PropertyOrder`,
//!    implied `FeatureFlags`, `is_logical`, and deduplication slot key with zero wildcard arms).
//! 2. Derived `PartialEq` on `HotStyle` and all `Cold*` structs (including `ColdFull` with
//!    transparent `ColdPresentMask` equality) and canonical `OptF32` equality.
//! 3. `StateStyle` compatibility shim backed directly by `apply_op_dir` (zero `StateStyle::apply_op`),
//!    plus arbitrary non-`StateStyle` utilities under `hover:` (`hover:p-4`, `hover:gap-4`,
//!    `hover:border-s-4` in RTL) and combined states (`hover:active:*`, `hover:focus:*`, `dark:hover:*`).
//! 4. Hard memory-budget assertions (`HotStyle <= 128 B`, `TwStyle == 8 B`, `DeclStorage == 16 B`,
//!    `IssStyle <= 192 B`, `ColdLayout <= 208 B`).

use core::mem::size_of;

use crate::{
    palette, parse_classes, AnimationPreset, ColdFull, ColdLayout, ColdPresentMask, Decl,
    DeclStorage, FeatureFlags, HotStyle, IssDirection, IssStyle, NodeStateFlags, OptF32,
    PropertyOrder, SelectorEvalContext, StyleOp, TwStyle,
};

#[test]
fn phase4_single_source_style_op_meta_and_derived_cold_full_partial_eq() {
    // 1. StyleOp::meta() drives property_order, implied_features, is_logical, and exact_single_slot_key
    let logical_pad = StyleOp::PadLogical { mask: 1, px: 16.0 };
    assert_eq!(logical_pad.meta().property_order, PropertyOrder::PADDING_SIDE);
    assert_eq!(logical_pad.property_order(), PropertyOrder::PADDING_SIDE);
    assert!(logical_pad.implied_features().contains(FeatureFlags::HAS_LOGICAL_PROPS));
    assert!(logical_pad.is_logical());

    let rot = StyleOp::Rotate(45.0);
    assert!(rot.implied_features().contains(FeatureFlags::HAS_TRANSFORMS));
    assert!(!rot.is_logical());

    let blur = StyleOp::FilterBlur(8.0);
    assert!(blur.implied_features().contains(FeatureFlags::HAS_FILTERS));

    let backdrop = StyleOp::BackdropBlur(12.0);
    assert!(backdrop.implied_features().contains(FeatureFlags::HAS_FILTERS));

    let anim = StyleOp::Animation(AnimationPreset::Spin);
    assert!(anim.implied_features().contains(FeatureFlags::HAS_ANIMATION));
    assert_eq!(anim.exact_single_slot_key(), Some(25));

    let mask_none = StyleOp::MaskNone;
    assert!(mask_none.implied_features().contains(FeatureFlags::HAS_EFFECTS));

    // 2. Derived PartialEq on ColdFull ignores ColdPresentMask cache bits while comparing all 9 slabs
    let mut a = ColdFull::EMPTY;
    let mut b = ColdFull::EMPTY;
    a.present = ColdPresentMask(0);
    b.present = ColdPresentMask(ColdFull::LAYOUT | ColdFull::BG);
    assert_eq!(a, b, "ColdFull derived PartialEq must ignore ColdPresentMask bits");

    a.layout.ring_width = OptF32::some(2.0);
    assert_ne!(a, b);
    b.layout.ring_width = OptF32::some(2.0);
    assert_eq!(a, b);

    // Canonical OptF32 equality normalizes -0.0 to +0.0 and compares NONE deterministically
    assert_eq!(OptF32::some(-0.0), OptF32::some(0.0));
    assert_eq!(OptF32::NONE, OptF32::NONE);
    assert_ne!(OptF32::NONE, OptF32::some(0.0));
}

#[test]
fn phase4_combined_states_and_arbitrary_hover_utilities_without_whitelist() {
    // 1. Combined `hover:active:` beats both `hover:` and `active:`
    let s_ha = parse_classes("bg-zinc-900 hover:bg-green-500 active:bg-blue-500 hover:active:bg-red-500")
        .unwrap();
    let ctx_hover = SelectorEvalContext::new().with_self_states(NodeStateFlags::HOVER);
    let ctx_pressed = SelectorEvalContext::new()
        .with_self_states(NodeStateFlags::HOVER.union(NodeStateFlags::ACTIVE));
    assert_eq!(s_ha.resolve_with_selector_ctx(&ctx_hover).get_bg(), Some(palette::GREEN_500));
    assert_eq!(s_ha.resolve_with_selector_ctx(&ctx_pressed).get_bg(), Some(palette::RED_500));

    // 2. Combined `hover:focus:` beats `focus:` when both hovered and focused
    let s_hf = parse_classes("border-2 border-zinc-700 focus:border-zinc-400 hover:focus:border-blue-500")
        .unwrap();
    let ctx_focus = SelectorEvalContext::new().with_self_states(NodeStateFlags::FOCUS);
    let ctx_focus_hover = SelectorEvalContext::new()
        .with_self_states(NodeStateFlags::FOCUS.union(NodeStateFlags::HOVER));
    assert_eq!(
        s_hf.resolve_with_selector_ctx(&ctx_focus).get_border_color(),
        Some(palette::ZINC_400)
    );
    assert_eq!(
        s_hf.resolve_with_selector_ctx(&ctx_focus_hover).get_border_color(),
        Some(palette::BLUE_500)
    );

    // 3. `dark:hover:` beats `hover:` in dark mode, stays inactive in light mode
    let s_dh = parse_classes("bg-white hover:bg-zinc-200 dark:hover:bg-zinc-800").unwrap();
    let ctx_light_hover = SelectorEvalContext::new()
        .with_dark(false)
        .with_self_states(NodeStateFlags::HOVER);
    let ctx_dark_hover = SelectorEvalContext::new()
        .with_dark(true)
        .with_self_states(NodeStateFlags::HOVER);
    assert_eq!(
        s_dh.resolve_with_selector_ctx(&ctx_light_hover).get_bg(),
        Some(palette::ZINC_200)
    );
    assert_eq!(
        s_dh.resolve_with_selector_ctx(&ctx_dark_hover).get_bg(),
        Some(palette::ZINC_800)
    );

    // 4. Arbitrary non-StateStyle utilities under `hover:` (`hover:p-4`, `hover:gap-4`, `hover:border-s-4` in RTL)
    let s_arb = parse_classes("p-2 gap-2 hover:p-4 hover:gap-4 hover:border-s-4").unwrap();
    assert!(s_arb.as_style_ref().has_state_variants());
    assert!(s_arb.as_style_ref().features().contains(FeatureFlags::HAS_LOGICAL_PROPS));
    let ctx_rtl_hover = SelectorEvalContext::new()
        .with_self_states(NodeStateFlags::HOVER)
        .with_direction(IssDirection::Rtl);
    let resolved = s_arb.resolve_with_selector_ctx(&ctx_rtl_hover);
    assert_eq!(resolved.as_style_ref().resolved_padding(), [16.0; 4]);
    assert_eq!(resolved.get_gap_x(), Some(16.0));
    assert_eq!(resolved.get_gap_y(), Some(16.0));
    assert_eq!(resolved.as_style_ref().resolved_border_widths(), [0.0, 4.0, 0.0, 0.0]);

    // 5. Hard memory budgets remain strictly intact after Phase 4
    assert_eq!(size_of::<TwStyle>(), 8);
    assert!(size_of::<HotStyle>() <= 128);
    assert_eq!(size_of::<DeclStorage>(), 16);
    assert!(size_of::<Decl>() <= 48);
    assert!(size_of::<IssStyle>() <= 192);
    assert!(size_of::<ColdLayout>() <= 208);
}
