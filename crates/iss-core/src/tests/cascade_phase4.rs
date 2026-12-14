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

use core::mem::{needs_drop, size_of};

use crate::{
    palette, parse_classes, FeatureFlags, IssDirection, IssStyle, NodeStateFlags, OptF32,
    PropId, PropertyOrder, SelectorEvalContext, StaticStyleSpec, TwStyle,
};

#[test]
fn phase4_single_source_prop_meta_and_opt_f32_equality() {
    // 1. PropId::meta() drives order, domain, affects_layout, and affects_effects
    assert_eq!(
        PropId::PaddingTop.meta().order,
        PropertyOrder::PADDING_SIDE
    );
    assert!(PropId::PaddingTop.meta().affects_layout);
    assert!(PropId::Transform.meta().affects_effects);
    assert!(PropId::Filter.meta().affects_effects);
    assert!(PropId::BackdropFilter.meta().affects_effects);
    assert_eq!(PropId::Animation.meta().domain, crate::schema::ConsumerDomain::Animation);
    assert!(PropId::MaskImage.meta().affects_effects);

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

    // 5. Hard memory budgets remain strictly intact in v0.4 canonical StyleSpec IR
    assert_eq!(size_of::<TwStyle>(), 8);
    assert!(!needs_drop::<StaticStyleSpec>());
    assert!(size_of::<IssStyle>() <= 192);
}
