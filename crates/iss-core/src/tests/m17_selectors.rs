//! Unit tests for Milestone 17 Core Concepts Part 1 (`group`/`peer`, named groups/peers,
//! structural `first`/`last`/`only`/`odd`/`even`/`nth-*`/`empty`, `*:*`, `**:*`, `has-*`,
//! `not-*`, `in-*`, typed builders, CSS emission, and memory-budget invariants).

use core::mem::size_of;

use crate::palette;
use crate::style::{
    AnPlusB, ChildPosition, FeatureFlags, HotStyle, IssStyle, NodeStateFlags, SelectorEvalContext,
    SimpleState, StyleFlags, TwStyle,
};
use crate::{parse_classes, VariantKey};
use super::assert_tw_eq;

#[test]
fn an_plus_b_w3c_parser_evaluator_and_css() {
    let odd = AnPlusB::parse("odd").unwrap();
    assert_eq!(odd, AnPlusB { a: 2, b: 1 });
    assert!(odd.matches_1based(1));
    assert!(!odd.matches_1based(2));
    assert!(odd.matches_1based(3));
    assert_eq!(odd.to_css(), "odd");

    let even = AnPlusB::parse("even").unwrap();
    assert_eq!(even, AnPlusB { a: 2, b: 0 });
    assert!(!even.matches_1based(1));
    assert!(even.matches_1based(2));
    assert!(even.matches_1based(4));
    assert_eq!(even.to_css(), "even");

    let step3 = AnPlusB::parse("3n+1").unwrap();
    assert!(step3.matches_1based(1));
    assert!(!step3.matches_1based(2));
    assert!(!step3.matches_1based(3));
    assert!(step3.matches_1based(4));
    assert_eq!(step3.to_css(), "3n+1");

    let first3 = AnPlusB::parse("-n+3").unwrap();
    assert!(first3.matches_1based(1));
    assert!(first3.matches_1based(2));
    assert!(first3.matches_1based(3));
    assert!(!first3.matches_1based(4));
    assert_eq!(first3.to_css(), "-n+3");

    let sub = AnPlusB::parse("2n-1").unwrap();
    assert!(sub.matches_1based(1));
    assert!(!sub.matches_1based(2));
    assert!(sub.matches_1based(3));

    let exact = AnPlusB::parse("4").unwrap();
    assert!(!exact.matches_1based(3));
    assert!(exact.matches_1based(4));
    assert!(!exact.matches_1based(5));
    assert_eq!(exact.to_css(), "4");

    assert!(AnPlusB::parse("").is_none());
    assert!(AnPlusB::parse("bogus").is_none());
    let zero = AnPlusB::parse("0").unwrap();
    assert!(!zero.matches_1based(1));
    assert!(!zero.matches_1based(2));
}

#[test]
fn group_and_peer_markers_and_variants_parser_equals_typed() {
    assert_tw_eq(
        "group group/card peer peer/toggle",
        IssStyle::new()
            .group()
            .group_named("card")
            .peer()
            .peer_named("toggle"),
    );

    assert_tw_eq(
        "group-hover:bg-sky-500 group-focus:border-sky-400 group-focus-within:bg-zinc-800 \
         group-focus-visible:outline-2 group-active:opacity-80 group-disabled:opacity-40 \
         group-checked:bg-emerald-600 group-open:bg-indigo-600 group-first:rounded-t-lg \
         group-last:rounded-b-lg group-odd:bg-zinc-900 group-even:bg-zinc-800 \
         group-has-checked:border-emerald-400 group-has-[input]:border-sky-500 \
         group-hover/card:text-white group-focus/sidebar:bg-zinc-700",
        IssStyle::new()
            .group_hover(|s| s.bg(palette::SKY_500))
            .group_focus(|s| s.border_color(palette::SKY_400))
            .group_focus_within(|s| s.bg(palette::ZINC_800))
            .group_focus_visible(|s| s.outline_2())
            .group_active(|s| s.opacity(80))
            .group_disabled(|s| s.opacity(40))
            .group_checked(|s| s.bg(palette::EMERALD_600))
            .group_open(|s| s.bg(palette::INDIGO_600))
            .group_first(|s| s.rounded_t_lg())
            .group_last(|s| s.rounded_b_lg())
            .group_odd(|s| s.bg(palette::ZINC_900))
            .group_even(|s| s.bg(palette::ZINC_800))
            .group_has(SimpleState::Checked, |s| s.border_color(palette::EMERALD_400))
            .group_has_arbitrary("input", |s| s.border_color(palette::SKY_500))
            .group_hover_named("card", |s| s.text_color(palette::WHITE))
            .group_focus_named("sidebar", |s| s.bg(palette::ZINC_700)),
    );

    assert_tw_eq(
        "peer-hover:bg-sky-500 peer-focus:border-sky-400 peer-active:opacity-90 \
         peer-disabled:opacity-50 peer-checked:bg-emerald-600 peer-invalid:border-rose-500 \
         peer-valid:border-emerald-500 peer-required:border-amber-400 \
         peer-placeholder-shown:text-zinc-500 peer-open:bg-zinc-800 peer-focus-within:bg-zinc-900 \
         peer-checked/toggle:bg-sky-700 peer-invalid/email:text-rose-400",
        IssStyle::new()
            .peer_hover(|s| s.bg(palette::SKY_500))
            .peer_focus(|s| s.border_color(palette::SKY_400))
            .peer_active(|s| s.opacity(90))
            .peer_disabled(|s| s.opacity(50))
            .peer_checked(|s| s.bg(palette::EMERALD_600))
            .peer_invalid(|s| s.border_color(palette::ROSE_500))
            .peer_valid(|s| s.border_color(palette::EMERALD_500))
            .peer_required(|s| s.border_color(palette::AMBER_400))
            .peer_placeholder_shown(|s| s.text_color(palette::ZINC_500))
            .peer_open(|s| s.bg(palette::ZINC_800))
            .peer_focus_within(|s| s.bg(palette::ZINC_900))
            .peer_checked_named("toggle", |s| s.bg(palette::SKY_700))
            .peer_invalid_named("email", |s| s.text_color(palette::ROSE_400)),
    );
}

#[test]
fn structural_child_and_relational_variants_parser_equals_typed() {
    assert_tw_eq(
        "first:rounded-t-lg last:rounded-b-lg only:bg-amber-600 odd:bg-zinc-800 even:bg-zinc-900 \
         first-of-type:mt-0 last-of-type:mb-0 only-of-type:p-4 empty:bg-violet-600 \
         nth-2:bg-sky-600 nth-[3n+1]:bg-emerald-600 nth-last-1:bg-rose-600 nth-last-[2n]:opacity-80 \
         nth-of-type-2:text-sky-300 nth-last-of-type-1:text-rose-300",
        IssStyle::new()
            .first(|s| s.rounded_t_lg())
            .last(|s| s.rounded_b_lg())
            .only(|s| s.bg(palette::AMBER_600))
            .odd(|s| s.bg(palette::ZINC_800))
            .even(|s| s.bg(palette::ZINC_900))
            .first_of_type(|s| s.mt(0))
            .last_of_type(|s| s.mb(0))
            .only_of_type(|s| s.p(4))
            .empty(|s| s.bg(palette::VIOLET_600))
            .nth(2, |s| s.bg(palette::SKY_600))
            .nth_expr("3n+1", |s| s.bg(palette::EMERALD_600))
            .nth_last(1, |s| s.bg(palette::ROSE_600))
            .nth_last_expr("2n", |s| s.opacity(80))
            .nth_of_type(2, |s| s.text_color(palette::SKY_300))
            .nth_last_of_type(1, |s| s.text_color(palette::ROSE_300)),
    );

    assert_tw_eq(
        "*:px-3 *:py-1.5 **:text-sky-300 \
         has-checked:bg-sky-950 has-focus:border-sky-400 has-hover:bg-zinc-800 \
         has-disabled:opacity-50 has-invalid:border-rose-500 has-[input:checked]:bg-emerald-950 \
         not-hover:opacity-90 not-focus:border-zinc-700 not-disabled:bg-sky-500 \
         not-checked:bg-zinc-900 not-first:mt-2 not-last:border-b not-only:px-2 \
         not-odd:bg-zinc-950 not-even:bg-zinc-800 not-empty:p-2 \
         not-supports-[display:grid]:flex not-[.active]:opacity-75 \
         in-hover:text-white in-focus:bg-indigo-600 in-checked:border-emerald-400 \
         in-disabled:opacity-50 in-dark:bg-zinc-900 in-[.open]:text-sky-300",
        IssStyle::new()
            .children(|s| s.px(3).py(1.5))
            .descendants(|s| s.text_color(palette::SKY_300))
            .has_checked(|s| s.bg(palette::SKY_950))
            .has_focus(|s| s.border_color(palette::SKY_400))
            .has_hover(|s| s.bg(palette::ZINC_800))
            .has_disabled(|s| s.opacity(50))
            .has_invalid(|s| s.border_color(palette::ROSE_500))
            .has_arbitrary("input:checked", |s| s.bg(palette::EMERALD_950))
            .not_hover(|s| s.opacity(90))
            .not_focus(|s| s.border_color(palette::ZINC_700))
            .not_disabled(|s| s.bg(palette::SKY_500))
            .not_checked(|s| s.bg(palette::ZINC_900))
            .not_first(|s| s.mt(2))
            .not_last(|s| s.border_b())
            .not_only(|s| s.px(2))
            .not_odd(|s| s.bg(palette::ZINC_950))
            .not_even(|s| s.bg(palette::ZINC_800))
            .not_empty(|s| s.p(2))
            .not_arbitrary("display:grid", |s| s.flex())
            .not_arbitrary(".active", |s| s.opacity(75))
            .in_hover(|s| s.text_color(palette::WHITE))
            .in_focus(|s| s.bg(palette::INDIGO_600))
            .in_checked(|s| s.border_color(palette::EMERALD_400))
            .in_disabled(|s| s.opacity(50))
            .in_dark(|s| s.bg(palette::ZINC_900))
            .in_arbitrary(".open", |s| s.text_color(palette::SKY_300)),
    );
}

#[test]
fn selector_eval_context_named_isolation_mix_and_css_emission() {
    // 1. Named group isolation: `group/outer` hovered must NOT trigger `group-hover/card:*`
    let badge = parse_classes("bg-zinc-700 group-hover/outer:border-amber-400 group-hover/card:bg-emerald-500").unwrap();
    let mut ctx_outer_only = SelectorEvalContext::default();
    ctx_outer_only.push_named_group("outer", NodeStateFlags::HOVER, NodeStateFlags::NONE);
    ctx_outer_only.push_named_group("card", NodeStateFlags::NONE, NodeStateFlags::NONE);
    let r_outer = badge.resolve_with_selector_ctx(&ctx_outer_only);
    assert_eq!(r_outer.as_style_ref().bg(), Some(palette::ZINC_700));
    assert_eq!(r_outer.as_style_ref().border_color(), Some(palette::AMBER_400));

    let mut ctx_both = SelectorEvalContext::default();
    ctx_both.push_named_group("outer", NodeStateFlags::HOVER, NodeStateFlags::NONE);
    ctx_both.push_named_group("card", NodeStateFlags::HOVER, NodeStateFlags::NONE);
    let r_both = badge.resolve_with_selector_ctx(&ctx_both);
    assert_eq!(r_both.as_style_ref().bg(), Some(palette::EMERALD_500));
    assert_eq!(r_both.as_style_ref().border_color(), Some(palette::AMBER_400));

    // 2. Peer + named peer evaluation
    let peer_target = parse_classes("bg-zinc-800 peer-checked:bg-emerald-700 peer-checked/toggle:text-sky-300").unwrap();
    let ctx_peer = SelectorEvalContext::new()
        .with_peer_states(NodeStateFlags::CHECKED)
        .with_named_peer("toggle", NodeStateFlags::NONE);
    let r_peer = peer_target.resolve_with_selector_ctx(&ctx_peer);
    assert_eq!(r_peer.as_style_ref().bg(), Some(palette::EMERALD_700));
    assert_eq!(r_peer.as_style_ref().text_color(), None);

    // 3. Structural + not-first + not-last evaluation
    let item = parse_classes("odd:bg-zinc-800 even:bg-zinc-950 not-first:mt-2 not-last:border-b border-zinc-700").unwrap();
    let mut ctx0 = SelectorEvalContext::new().with_child_pos(ChildPosition::new(0, 3));
    let r0 = item.resolve_with_selector_ctx(&ctx0);
    assert_eq!(r0.as_style_ref().bg(), Some(palette::ZINC_800));
    assert_eq!(r0.as_style_ref().margin_top(), None);
    assert_eq!(r0.as_style_ref().resolved_border_widths()[2], 1.0);

    ctx0.child_pos = Some(ChildPosition::new(1, 3));
    let r1 = item.resolve_with_selector_ctx(&ctx0);
    assert_eq!(r1.as_style_ref().bg(), Some(palette::ZINC_950));
    assert_eq!(r1.as_style_ref().margin_top(), Some(8.0));
    assert_eq!(r1.as_style_ref().resolved_border_widths()[2], 1.0);

    ctx0.child_pos = Some(ChildPosition::new(2, 3));
    let r2 = item.resolve_with_selector_ctx(&ctx0);
    assert_eq!(r2.as_style_ref().bg(), Some(palette::ZINC_800));
    assert_eq!(r2.as_style_ref().margin_top(), Some(8.0));
    assert_eq!(r2.as_style_ref().resolved_border_widths()[2], 0.0);

    // 4. `IssStyle::mix()` preserves markers and extended variants
    let a = parse_classes("group/card first:rounded-t-lg").unwrap();
    let b = parse_classes("peer/toggle last:rounded-b-lg").unwrap();
    let mixed = a.mix(b);
    assert!(mixed.selector_markers().group_names_slice().iter().any(|n| n.as_str() == "card"));
    assert!(mixed.selector_markers().peer_names_slice().iter().any(|n| n.as_str() == "toggle"));
    assert_eq!(mixed.as_style_ref().extended_variants().len(), 2);

    // 5. CSS rule emission preserves base border color and emits valid Tailwind v4 selectors
    let rules = item.to_css_rules(".n0");
    assert!(rules.iter().any(|r| r.contains(":not(:last-child)") && r.contains("#3f3f46")));
    assert!(rules.iter().any(|r| r.contains(":not(:first-child)") && r.contains("margin") && r.contains("8px")));

    let star_rules = parse_classes("*:px-3 **:text-sky-300").unwrap().to_css_rules(".n1");
    assert!(star_rules.iter().any(|r| r.starts_with(":is(.n1 > *)")));
    assert!(star_rules.iter().any(|r| r.starts_with(":is(.n1 *)")));

    // 6. Invalid syntax rejected strictly
    assert!(parse_classes("nth-0:bg-red-500").is_err());
    assert!(parse_classes("group-bogus:bg-red-500").is_err());
    assert!(parse_classes("peer-bogus:bg-red-500").is_err());
    assert!(parse_classes("group/:bg-red-500").is_err());
    assert!(parse_classes("not-bogus:bg-red-500").is_err());

    // 7. Plain styles pay 0 feature-flag overhead; selector styles set HAS_SELECTOR_STATE
    let plain = parse_classes("p-4 bg-zinc-900 rounded-xl").unwrap();
    assert_eq!(plain.as_style_ref().features(), FeatureFlags::NONE);
    assert!(!plain.has_selector_features());
    assert!(item.has_selector_features());
    assert!(item.as_style_ref().features().contains(FeatureFlags::HAS_SELECTOR_STATE));

    // 8. Responsive breakpoint + extended selector stacking
    let stacked = parse_classes("md:group-hover/card:bg-sky-500").unwrap();
    assert_eq!(stacked.resolve(400.0, false).as_style_ref().extended_variants().len(), 0);
    let at_md = stacked.resolve(800.0, false);
    assert_eq!(at_md.as_style_ref().extended_variants().len(), 1);
    assert_eq!(at_md.as_style_ref().extended_variants()[0].key, VariantKey::BASE);

    // 9. Memory budgets stay green (including M17.opt extended selector budgets)
    assert_eq!(size_of::<TwStyle>(), 8);
    assert_eq!(size_of::<StyleFlags>(), 12);
    const { assert!(StyleFlags::FREE_BITS >= 20) };
    assert!(size_of::<HotStyle>() <= 128);
    assert!(size_of::<IssStyle>() <= 192);
    assert!(size_of::<crate::style::SelectorAtom>() <= 36);
    assert!(size_of::<crate::style::SelectorChain>() <= 148);
    assert!(size_of::<crate::style::ExtendedVariantEntry>() <= 168);
}

#[test]
fn milestone17_opt_stacked_variants_important_and_w3c_an_plus_b_edge_cases() {
    // 1. Stacked responsive + dark + group/peer/structural combinations
    let stacked = parse_classes(
        "md:dark:group-hover:text-white sm:peer-checked/toggle:bg-sky-500 \
         first:hover:bg-zinc-800 *:hover:text-white hover:*:bg-zinc-900 \
         **:dark:text-zinc-200 not-last:border-b group-has-checked:bg-sky-500 \
         not-group-hover:opacity-75 not-group-hover/card:bg-zinc-900 \
         not-peer-checked:opacity-50 not-in-focus:text-zinc-500 \
         group-hover:bg-sky-500! first:!mt-0 *:!px-4",
    )
    .unwrap();

    // `md:dark:group-hover:text-white` resolves cleanly only at md + dark + group-hover
    // (when ancestor is focused so `not-in-focus:text-zinc-500` does not override it)
    let md_dark = stacked.resolve(800.0, true);
    let md_light = stacked.resolve(800.0, false);
    let ctx_gh = SelectorEvalContext::new()
        .with_group_states(NodeStateFlags::HOVER)
        .with_ancestor_states(NodeStateFlags::FOCUS);
    assert_eq!(md_dark.resolve_with_selector_ctx(&ctx_gh).as_style_ref().text_color(), Some(palette::WHITE));
    assert_ne!(md_light.resolve_with_selector_ctx(&ctx_gh).as_style_ref().text_color(), Some(palette::WHITE));
    // Without ancestor focus, `md:dark:group-hover:text-white` (specificity +1 from `:hover`)
    // beats `not-in-focus:text-zinc-500` (specificity 0 via `:not(:where(:focus) *)`), while on
    // unhovered group `not-in-focus:text-zinc-500` applies cleanly!
    let ctx_gh_unfocused = SelectorEvalContext::new().with_group_states(NodeStateFlags::HOVER);
    assert_eq!(
        md_dark.resolve_with_selector_ctx(&ctx_gh_unfocused).as_style_ref().text_color(),
        Some(palette::WHITE)
    );
    let ctx_unhovered_unfocused = SelectorEvalContext::new();
    assert_eq!(
        md_dark.resolve_with_selector_ctx(&ctx_unhovered_unfocused).as_style_ref().text_color(),
        Some(palette::ZINC_500)
    );

    // `sm:peer-checked/toggle:bg-sky-500` resolves cleanly at sm + peer/toggle checked
    let ctx_pt = SelectorEvalContext::new()
        .with_named_peer("toggle", NodeStateFlags::CHECKED)
        .with_named_group("card", NodeStateFlags::HOVER);
    assert_eq!(
        stacked.resolve(640.0, false).resolve_with_selector_ctx(&ctx_pt).as_style_ref().bg(),
        Some(palette::SKY_500)
    );
    assert_eq!(
        stacked.resolve(480.0, false).resolve_with_selector_ctx(&ctx_pt).as_style_ref().bg(),
        None
    );

    // `first:hover:bg-zinc-800` requires BOTH first AND hover
    let fh = parse_classes("first:hover:bg-zinc-800").unwrap();
    let ctx_first_only = SelectorEvalContext::new().with_child_pos(ChildPosition::new(0, 3));
    assert_eq!(fh.resolve_with_selector_ctx(&ctx_first_only).as_style_ref().bg(), None);
    let ctx_first_hover = ctx_first_only.with_self_states(NodeStateFlags::HOVER);
    assert_eq!(
        fh.resolve_with_selector_ctx(&ctx_first_hover).as_style_ref().bg(),
        Some(palette::ZINC_800)
    );

    // `*:hover:text-white` targets hovered child (`:is(.n0 > *):is(:hover, .iss-hover)`),
    // whereas `hover:*:bg-zinc-900` targets children of hovered parent (`:is(.n0:is(:hover, .iss-hover) > *)`)!
    let child_hover_rules = parse_classes("*:hover:text-white").unwrap().to_css_rules(".n0");
    assert_eq!(child_hover_rules.len(), 1);
    assert!(
        child_hover_rules[0].starts_with(":is(.n0 > *):is(:hover, .iss-hover)"),
        "unexpected *:hover CSS: {}",
        child_hover_rules[0]
    );
    let parent_hover_rules = parse_classes("hover:*:bg-zinc-900").unwrap().to_css_rules(".n0");
    assert_eq!(parent_hover_rules.len(), 1);
    assert!(
        parent_hover_rules[0].starts_with(":is(.n0:is(:hover, .iss-hover) > *)"),
        "unexpected hover:* CSS: {}",
        parent_hover_rules[0]
    );

    // `**:dark:text-zinc-200` only emits descendant entry in dark mode
    let dd = parse_classes("**:dark:text-zinc-200").unwrap();
    assert!(dd.resolve(800.0, false).as_style_ref().descendant_entries().is_empty());
    assert_eq!(dd.resolve(800.0, true).as_style_ref().descendant_entries().len(), 1);

    // `not-group-hover:opacity-75` matches when group is NOT hovered (or absent), fails when group IS hovered
    let ngh = parse_classes("not-group-hover:opacity-75").unwrap();
    assert_eq!(
        ngh,
        IssStyle::new().not_group_hover(|s| s.opacity(75))
    );
    assert_eq!(
        ngh.resolve_with_selector_ctx(&SelectorEvalContext::new()).as_style_ref().opacity(),
        Some(0.75)
    );
    assert_eq!(
        ngh.resolve_with_selector_ctx(&ctx_gh).as_style_ref().opacity(),
        None
    );

    // `group-has-checked:bg-sky-500` matches when unnamed group has checked descendant
    let ghc = parse_classes("group-has-checked:bg-sky-500").unwrap();
    let mut ctx_ghc = SelectorEvalContext::new();
    ctx_ghc.group_descendant_states = NodeStateFlags::CHECKED;
    assert_eq!(
        ghc.resolve_with_selector_ctx(&ctx_ghc).as_style_ref().bg(),
        Some(palette::SKY_500)
    );

    // 2. W3C Selectors Level 4 An+B edge cases
    for (expr, expected_matches) in [
        ("2n+1", vec![1usize, 3, 5]),
        ("2n-1", vec![1, 3, 5]),
        ("-n+3", vec![1, 2, 3]),
        ("n+2", vec![2, 3, 4, 5]),
        ("3n", vec![3]),
        ("odd", vec![1, 3, 5]),
        ("even", vec![2, 4]),
        ("1", vec![1]),
        ("0n+3", vec![3]),
        ("2n_+_1", vec![1, 3, 5]),
    ] {
        let ab = AnPlusB::parse(expr).unwrap_or_else(|| panic!("failed An+B parse: {expr}"));
        let got: Vec<usize> = (1..=5).filter(|&i| ab.matches_1based(i)).collect();
        assert_eq!(got, expected_matches, "An+B mismatch for '{expr}'");
    }

    // `nth-of-type-[2n+1]`, `nth-last-of-type-[2n]`, `not-nth-of-type-2`, `not-nth-last-of-type-1`
    let ot = parse_classes(
        "nth-of-type-[2n+1]:bg-sky-500 nth-last-of-type-[2n]:opacity-80 \
         not-nth-of-type-2:px-2 not-nth-last-of-type-1:border-b",
    )
    .unwrap();
    assert_eq!(ot.as_style_ref().extended_variants().len(), 4);
}

#[test]
fn g1_named_attr_extended_capacity_and_aria_invalid_shorthand() {
    use crate::{FlexDirection, NodeAttr};

    // Gap 3: Named group/peer data/aria predicates >= 24 B expr while keeping SelectorAtom <= 36 B
    let tabs = parse_classes("group-data-[orientation=horizontal]/tabs:flex-row").unwrap();
    let mut ctx_tabs = SelectorEvalContext::new();
    ctx_tabs.push_named_group_attrs("tabs", &[NodeAttr::data("orientation", "horizontal")]);
    assert_eq!(
        tabs.resolve_with_selector_ctx(&ctx_tabs)
            .as_style_ref()
            .flex_direction(),
        Some(FlexDirection::Row)
    );
    let mut ctx_other = SelectorEvalContext::new();
    ctx_other.push_named_group_attrs("other", &[NodeAttr::data("orientation", "horizontal")]);
    assert_eq!(
        tabs.resolve_with_selector_ctx(&ctx_other)
            .as_style_ref()
            .flex_direction(),
        None
    );

    let peer_row = parse_classes("peer-data-[state=indeterminate]/row:bg-zinc-800").unwrap();
    let mut ctx_peer = SelectorEvalContext::new();
    ctx_peer.push_named_peer_attrs("row", &[NodeAttr::data("state", "indeterminate")]);
    assert_eq!(
        peer_row
            .resolve_with_selector_ctx(&ctx_peer)
            .as_style_ref()
            .bg(),
        Some(palette::ZINC_800)
    );

    // 24-byte expr + 9-byte name (= 33 B shared budget)
    let long_named =
        parse_classes("group-data-[orientation=horizontal-x]/accordion:bg-sky-500").unwrap();
    let mut ctx_long = SelectorEvalContext::new();
    ctx_long.push_named_group_attrs(
        "accordion",
        &[NodeAttr::data("orientation", "horizontal-x")],
    );
    assert_eq!(
        long_named
            .resolve_with_selector_ctx(&ctx_long)
            .as_style_ref()
            .bg(),
        Some(palette::SKY_500)
    );

    // Gap 12: `aria-invalid:*` boolean shorthand + group/peer/not/has forms
    let invalid = parse_classes(
        "aria-invalid:border-rose-500 group-aria-invalid/field:text-rose-400 \
         not-aria-invalid:border-zinc-700",
    )
    .unwrap();
    let mut ctx_inv = SelectorEvalContext::new();
    ctx_inv.self_attrs.push(NodeAttr::aria("invalid", "true"));
    ctx_inv.push_named_group_attrs("field", &[NodeAttr::aria("invalid", "true")]);
    let res_inv = invalid.resolve_with_selector_ctx(&ctx_inv);
    assert_eq!(res_inv.as_style_ref().border_color(), Some(palette::ROSE_500));
    assert_eq!(res_inv.as_style_ref().text_color(), Some(palette::ROSE_400));

    let ctx_ok = SelectorEvalContext::new();
    let res_ok = invalid.resolve_with_selector_ctx(&ctx_ok);
    assert_eq!(res_ok.as_style_ref().border_color(), Some(palette::ZINC_700));
    assert_eq!(res_ok.as_style_ref().text_color(), None);

    // Verify all size budgets remain green
    assert_eq!(size_of::<TwStyle>(), 8);
    assert!(size_of::<HotStyle>() <= 128);
    assert!(size_of::<IssStyle>() <= 192);
    assert!(size_of::<crate::style::SelectorAtom>() <= 36);
    assert!(size_of::<crate::style::SelectorChain>() <= 148);
    assert!(size_of::<crate::style::ExtendedVariantEntry>() <= 168);
}
