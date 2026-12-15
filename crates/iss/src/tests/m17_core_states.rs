//! Milestone 17 Core Concepts Part 1 tests: compile-time `tw!()` extended selectors,
//! native Iced `.tw(...)` ergonomics, `IssNodeState`, `IssGroupState`, and runtime propagation.

use iced::widget::{button, checkbox, container, scrollable, svg, text, text_input, Space};
use iced::Element;

use crate::*;

#[test]
fn milestone17_compile_time_tw_macro_selectors_match_parser_and_typed() {
    const TW_SEL: TwStyle = tw!(
        "group group/card peer peer/toggle \
         first:rounded-t-lg last:rounded-b-lg odd:bg-zinc-800 even:bg-zinc-950 \
         nth-2:bg-sky-600 nth-[3n+1]:bg-emerald-600 nth-last-1:bg-rose-600 empty:bg-violet-600 \
         not-first:mt-2 not-last:border-b border-zinc-700 \
         *:px-3 **:text-sky-300 \
         group-hover:bg-sky-500 group-hover/card:border-amber-400 \
         peer-checked:bg-emerald-700 peer-checked/toggle:text-white \
         has-checked:bg-sky-950 in-focus:bg-indigo-600"
    );
    const TW_PLAIN: TwStyle = tw!("p-4 bg-zinc-900 rounded-xl");

    assert_eq!(core::mem::size_of::<TwStyle>(), 8);
    assert_eq!(TW_PLAIN.into_iss().features(), FeatureFlags::NONE);
    assert!(!TW_PLAIN.into_iss().has_selector_features());
    assert!(TW_SEL.into_iss().has_selector_features());
    assert!(TW_SEL
        .into_iss()
        .features()
        .contains(FeatureFlags::HAS_SELECTOR_STATE));

    let runtime = parse_classes(
        "group group/card peer peer/toggle \
         first:rounded-t-lg last:rounded-b-lg odd:bg-zinc-800 even:bg-zinc-950 \
         nth-2:bg-sky-600 nth-[3n+1]:bg-emerald-600 nth-last-1:bg-rose-600 empty:bg-violet-600 \
         not-first:mt-2 not-last:border-b border-zinc-700 \
         *:px-3 **:text-sky-300 \
         group-hover:bg-sky-500 group-hover/card:border-amber-400 \
         peer-checked:bg-emerald-700 peer-checked/toggle:text-white \
         has-checked:bg-sky-950 in-focus:bg-indigo-600",
    )
    .unwrap();

    let typed_s = IssStyle::new()
        .group()
        .group_named("card")
        .peer()
        .peer_named("toggle")
        .first(|s| s.rounded_t_lg())
        .last(|s| s.rounded_b_lg())
        .odd(|s| s.bg(palette::ZINC_800))
        .even(|s| s.bg(palette::ZINC_950))
        .nth(2, |s| s.bg(palette::SKY_600))
        .nth_expr("3n+1", |s| s.bg(palette::EMERALD_600))
        .nth_last(1, |s| s.bg(palette::ROSE_600))
        .empty(|s| s.bg(palette::VIOLET_600))
        .not_first(|s| s.mt(2))
        .not_last(|s| s.border_b())
        .border_color(palette::ZINC_700)
        .children(|s| s.px(3))
        .descendants(|s| s.text_color(palette::SKY_300))
        .group_hover(|s| s.bg(palette::SKY_500))
        .group_hover_named("card", |s| s.border_color(palette::AMBER_400))
        .peer_checked(|s| s.bg(palette::EMERALD_700))
        .peer_checked_named("toggle", |s| s.text_color(palette::WHITE))
        .has_checked(|s| s.bg(palette::SKY_950))
        .in_focus(|s| s.bg(palette::INDIGO_600));

    assert_eq!(TW_SEL.into_iss().into_owned(), runtime);
    assert_eq!(runtime, typed_s);
}

#[test]
fn milestone17_native_tw_ergonomics_accepts_tw_typed_and_viewport() {
    #[derive(Clone)]
    enum Msg {
        Save,
        Toggle(bool),
        Input(String),
    }
    let sample = [Msg::Save, Msg::Toggle(false), Msg::Input(String::new())];
    for m in &sample {
        match m {
            Msg::Save => {}
            Msg::Toggle(v) => assert!(!*v),
            Msg::Input(s) => assert!(s.is_empty()),
        }
    }

    let vp = IssViewport::with_theme(800.0, true);

    // Native Button with tw!(), typed IssStyle, and vp.tw(...)
    let _b1: Element<'_, Msg> = button(text("Save").tw(tw!("text-sm font-semibold text-white")))
        .on_press(Msg::Save)
        .tw(tw!("px-4 py-2 bg-sky-500 hover:bg-sky-400 active:bg-sky-600 rounded-lg"));
    let _b2: Element<'_, Msg> = button(text("Typed").tw(IssStyle::new().text_xs().text_color(palette::WHITE)))
        .on_press(Msg::Save)
        .tw(IssStyle::new().px(3).py(1.5).bg(palette::ZINC_800).rounded_md());
    let _b3: Element<'_, Msg> = button(text("VP").tw(vp.tw(tw!("text-xs text-zinc-900 dark:text-white"))))
        .on_press(Msg::Save)
        .tw(vp.tw(tw!("px-3 py-1 bg-white dark:bg-zinc-900 md:px-5 rounded-lg")));

    // Native TextInput, Checkbox, Container, Scrollable, Svg, and Element
    let _ti: Element<'_, Msg> = text_input("Name", "iss")
        .on_input(Msg::Input)
        .tw(tw!("w-full px-3 py-1.5 bg-zinc-950 border border-zinc-700 rounded-lg text-xs text-white"));
    let _cb: Element<'_, Msg> = checkbox(true)
        .label("Fast path")
        .on_toggle(Msg::Toggle)
        .tw(tw!("accent-sky-500 border-zinc-600 rounded-sm text-xs text-zinc-200 gap-2 scheme-dark"));
    let _c: Element<'_, Msg> = container(Space::new().width(10).height(10))
        .tw(tw!("p-4 bg-zinc-900 border border-zinc-800 rounded-xl"));
    let _sc: Element<'_, Msg> = scrollable(Space::new().width(100).height(400))
        .tw(tw!("w-full h-40 bg-zinc-950 rounded-lg scrollbar-thin scrollbar-thumb-sky-500"));
    let handle = svg::Handle::from_memory(b"<svg viewBox=\"0 0 10 10\"></svg>".to_vec());
    let _sv: Element<'_, Msg> = svg(handle).tw(tw!("size-6 fill-sky-400"));
    let raw_el: Element<'_, Msg> = Space::new().width(8).height(8).into();
    let _el: Element<'_, Msg> = raw_el.tw(tw!("p-2 bg-zinc-900 rounded-md"));

    // Explicit deterministic state via `.tw_state(...)`
    let _st: Element<'_, Msg> = container(text("Group").tw(tw!("text-xs group-hover:text-white")))
        .tw_state(tw!("group p-2 bg-zinc-900 rounded-lg"), IssNodeState::new().hovered());
}

#[test]
fn milestone17_with_group_state_and_table_row_structural_construction() {
    let gs = IssGroupState::new()
        .with_group(IssNodeState::new().hovered())
        .with_named_group("card", IssNodeState::new().hovered().focused())
        .with_ancestor(IssNodeState::new().focused());

    let resolved = with_group_state(&gs, || {
        let s = tw!("bg-zinc-800 group-hover:bg-sky-500 group-hover/card:border-amber-400 in-focus:text-white")
            .into_iss()
            .into_owned();
        let (ctx, desc, direct) = crate::selector_ctx::snapshot_current_selector_env(
            NodeStateFlags::NONE,
            &[],
            NodeStateFlags::NONE,
            &[],
            false,
        );
        crate::selector_ctx::resolve_cascaded_style(&s, &ctx, &desc, &direct)
    });
    assert_eq!(resolved.as_style_ref().bg(), Some(palette::SKY_500));
    assert_eq!(resolved.as_style_ref().border_color(), Some(palette::AMBER_400));
    assert_eq!(resolved.as_style_ref().text_color(), Some(palette::WHITE));

    // Table rows with structural odd/even striping build cleanly
    let _tbl: Element<'_, ()> = table_tw(
        [
            table_row_tw(
                [table_cell_tw(text_tw("Row 1", tw!("text-xs text-white")), tw!("p-2"))],
                tw!("odd:bg-zinc-900 even:bg-zinc-800"),
            ),
            table_row_tw(
                [table_cell_tw(text_tw("Row 2", tw!("text-xs text-white")), tw!("p-2"))],
                tw!("odd:bg-zinc-900 even:bg-zinc-800"),
            ),
        ],
        tw!("w-full table-fixed border-collapse"),
    );
}

#[test]
fn milestone17_opt_native_tw_edge_cases_and_important_cascade() {
    #[derive(Clone)]
    enum Msg {
        Save,
        Toggle(bool),
        Input(String),
    }
    let sample = [Msg::Save, Msg::Toggle(false), Msg::Input(String::new())];
    for m in &sample {
        match m {
            Msg::Save => {}
            Msg::Toggle(v) => assert!(!*v),
            Msg::Input(s) => assert!(s.is_empty()),
        }
    }

    // 1. Native button with plain string + text-white + cursor/disabled/ring/shadow/hover:scale/group-hover
    let _b_plain: Element<'_, Msg> = button("Save")
        .on_press(Msg::Save)
        .tw(tw!("px-4 py-2 bg-sky-500 text-white rounded-lg cursor-pointer disabled:cursor-not-allowed disabled:opacity-50 ring-2 shadow-lg hover:scale-105 group-hover:bg-emerald-500"));

    // Verify InteractiveSnapshot preserves `text-white` and `disabled:opacity-50`
    let btn_style = tw!("px-4 py-2 bg-sky-500 text-white disabled:opacity-50").into_iss();
    let snap = crate::widgets::InteractiveSnapshot::from_style(&btn_style);
    let active_st = snap.button_style(iced::widget::button::Status::Active);
    assert_eq!(active_st.text_color, iced::Color::WHITE);
    let disabled_st = snap.button_style(iced::widget::button::Status::Disabled);
    assert!((disabled_st.text_color.a - 0.5).abs() < 0.02);

    // 2. Native text with `group-hover:text-white`, text_input with ring/focus/disabled, checkbox with cursor/disabled
    let _t_gh: Element<'_, Msg> = text("Dynamic Label")
        .tw(tw!("text-xs text-zinc-400 group-hover:text-white"));
    let _ti_edge: Element<'_, Msg> = text_input("Email", "")
        .on_input(Msg::Input)
        .tw(tw!("w-full px-3 py-1.5 bg-zinc-950 border border-zinc-700 ring-2 focus:ring-sky-400 disabled:opacity-50 cursor-text rounded-lg text-xs text-white"));
    let _cb_edge: Element<'_, Msg> = checkbox(true)
        .label("Accept")
        .on_toggle(Msg::Toggle)
        .tw(tw!("accent-sky-500 cursor-pointer disabled:cursor-not-allowed disabled:opacity-50 text-xs text-white"));

    // 3. `!important` direct-child `*:!bg-rose-600` beats non-important child `bg-sky-600`
    let parent = tw!("*:!bg-rose-600").into_iss();
    let direct_ops = parent.direct_child_entries();
    let child = tw!("bg-sky-600").into_iss().into_owned();
    let resolved = crate::selector_ctx::resolve_cascaded_style(
        &child,
        &SelectorEvalContext::new(),
        &[],
        &direct_ops,
    );
    assert_eq!(resolved.as_style_ref().bg(), Some(palette::ROSE_600));

    // 4. Compile-time `tw!()` macro supports `not-group-hover:*`, `*:hover:*`, and `md:dark:group-hover:*`
    const TW_OPT: TwStyle = tw!(
        "md:dark:group-hover:text-white *:hover:text-white not-group-hover:opacity-75 group-hover:bg-sky-500!"
    );
    assert_eq!(
        TW_OPT.into_iss().into_owned(),
        parse_classes("md:dark:group-hover:text-white *:hover:text-white not-group-hover:opacity-75 group-hover:bg-sky-500!").unwrap()
    );
}

#[test]
fn phase1_cascade_macro_and_child_important_invariants() {
    use crate::widgets::InteractiveSnapshot;
    use iced::widget::button;
    use iss_core::{AnimationPreset, NodeStateFlags};

    // 1. Real Tailwind CSS v4 `@layer utilities` emits `:is(.\*\:p-8\! > *)` AFTER `.p-4\!` at
    //    equal `(0,1,0)` `!important` specificity, so parent `*:p-8!` beats child `p-4!`, while
    //    higher-specificity child `hover:p-4!` `(0,2,0)` beats parent `*:p-8!` `(0,1,0)`.
    let parent = tw!("*:p-8!").into_iss();
    let direct_ops = parent.direct_child_entries();

    let child_plain = tw!("p-4").into_iss().into_owned();
    let r_plain = crate::selector_ctx::resolve_cascaded_style(
        &child_plain,
        &SelectorEvalContext::new(),
        &[],
        &direct_ops,
    );
    assert_eq!(r_plain.pad_top(), Some(32.0), "parent *:p-8! beats non-important child p-4");

    let child_base_imp = tw!("p-4!").into_iss().into_owned();
    let r_base_imp = crate::selector_ctx::resolve_cascaded_style(
        &child_base_imp,
        &SelectorEvalContext::new(),
        &[],
        &direct_ops,
    );
    assert_eq!(
        r_base_imp.pad_top(),
        Some(32.0),
        "Tailwind v4 parent *:p-8! (:is(& > *)) beats child p-4! at equal (0,1,0) !important"
    );

    let child_hover_imp = tw!("p-2 hover:p-4!").into_iss().into_owned();
    let r_hover_off = crate::selector_ctx::resolve_cascaded_style(
        &child_hover_imp,
        &SelectorEvalContext::new(),
        &[],
        &direct_ops,
    );
    assert_eq!(r_hover_off.pad_top(), Some(32.0), "unhovered child gets parent *:p-8!");
    let r_hover_on = crate::selector_ctx::resolve_cascaded_style(
        &child_hover_imp,
        &SelectorEvalContext::new().with_self_states(NodeStateFlags::HOVER),
        &[],
        &direct_ops,
    );
    assert_eq!(r_hover_on.pad_top(), Some(16.0), "child hover:p-4! MUST beat parent *:p-8!");

    // 2. Compile-time `tw!()` preserves base-only `!important` across CSS cascade (`concat_tw_cascade`)
    //    and distinct predicates (`merge`), while right-biased `.with()` lets caller override base `p-4!`.
    let m1 = tw!("p-4!").concat_tw_cascade(tw!("p-2"));
    assert_eq!(m1.pad_top(), Some(16.0));
    assert_eq!(m1.resolve(1024.0, false).pad_top(), Some(16.0));

    let m2 = tw!("p-4!").merge(tw!("md:p-8"));
    assert_eq!(m2.resolve(1024.0, false).pad_top(), Some(16.0));

    let m3 = tw!("p-4! md:p-8").merge(tw!("p-2!"));
    assert_eq!(m3.pad_top(), Some(8.0));
    assert_eq!(m3.resolve(1024.0, false).pad_top(), Some(8.0));

    // 3. Compile-time `tw!()` `.rodata` pre-sorted StaticExt matches canonical Tailwind v4 CascadeKey order
    //    (`rtl:` < `dark:` < `motion-reduce:` < `@container` < `sm..2xl`)
    let tw_cq = tw!("@lg:p-4 sm:p-2");
    let ctx_cq = SelectorEvalContext::new()
        .with_viewport_width(640.0)
        .with_container_width(512.0);
    assert_eq!(tw_cq.into_iss().resolve_with_selector_ctx(&ctx_cq).pad_top(), Some(8.0));

    let tw_rm = tw!("dark:animate-spin motion-reduce:animate-none");
    let ctx_rm = SelectorEvalContext::new()
        .with_dark(true)
        .with_reduced_motion(true);
    assert_eq!(
        tw_rm
            .into_iss()
            .resolve_with_selector_ctx(&ctx_rm)
            .as_style_ref()
            .get_animation(),
        Some(AnimationPreset::None)
    );

    // 4. LVFHA `active:bg-blue-500 hover:bg-red-500` lets `active:` beat `hover:` uniformly
    //    on BOTH `IssBox` (`resolve_with_selector_ctx`) AND `button_tw` (`InteractiveSnapshot`)!
    let lvfha_tw = tw!("active:bg-blue-500 hover:bg-red-500");
    let ctx_pressed = SelectorEvalContext::new()
        .with_self_states(NodeStateFlags::HOVER.union(NodeStateFlags::ACTIVE));
    assert_eq!(
        lvfha_tw
            .into_iss()
            .resolve_with_selector_ctx(&ctx_pressed)
            .get_bg(),
        Some(palette::BLUE_500)
    );
    let snap = InteractiveSnapshot::from_style(&lvfha_tw.into_iss());
    let btn_pressed = snap.button_style(button::Status::Pressed);
    assert_eq!(
        btn_pressed.background,
        Some(iced::Background::Color(crate::to_iced_color(palette::BLUE_500)))
    );
}

#[test]
fn phase2_3_tw_macro_static_rodata_and_rtl_invariants() {
    // 1. Static .rodata TwStyle preserves lossless Decl stream + 8-byte Copy handle + LTR 0-ns fast path
    const TW_LOGICAL_MIX: TwStyle = tw!("ps-4 pl-2");
    const TW_INSET_START: TwStyle = tw!("inset-0 start-4");
    const TW_PR_PS: TwStyle = tw!("pr-2 ps-8");
    const TW_HOVER_LOGICAL: TwStyle = tw!("hover:border-s-4");
    const TW_INLINE_W_IMP: TwStyle = tw!("inline-4 w-8!");
    const TW_FONT_LH: TwStyle = tw!("text-sm/8 text-lg");
    const TW_VAR_PAD: TwStyle = tw!("p-(--space)");

    assert_eq!(core::mem::size_of::<TwStyle>(), 8);
    assert!(TW_LOGICAL_MIX.into_iss().features().contains(FeatureFlags::HAS_LOGICAL_PROPS));
    assert!(TW_HOVER_LOGICAL.into_iss().features().contains(FeatureFlags::HAS_LOGICAL_PROPS));

    let rtl = ViewportResolveCtx {
        width: 1024.0,
        direction: IssDirection::Rtl,
        ..ViewportResolveCtx::default()
    };
    let ltr = ViewportResolveCtx {
        width: 1024.0,
        ..ViewportResolveCtx::default()
    };

    // ps-4 pl-2: LTR -> left=8 (pl-2 wins); RTL -> right=16 (ps-4), left=8 (pl-2)
    assert_eq!(TW_LOGICAL_MIX.into_iss().pad_left(), Some(8.0));
    assert_eq!(TW_LOGICAL_MIX.into_iss().pad_right(), None);
    let rtl_mix = TW_LOGICAL_MIX.into_iss().resolve_viewport(&rtl);
    assert_eq!(rtl_mix.pad_left(), Some(8.0));
    assert_eq!(rtl_mix.pad_right(), Some(16.0));

    // inset-0 start-4: LTR -> left=16, right=0; RTL -> left=0, right=16
    let ltr_inset = TW_INSET_START.into_iss().resolve_viewport(&ltr);
    assert_eq!(ltr_inset.pos_left(), Some(IssOffset::Px(16.0)));
    assert_eq!(ltr_inset.pos_right(), Some(IssOffset::Px(0.0)));
    let rtl_inset = TW_INSET_START.into_iss().resolve_viewport(&rtl);
    assert_eq!(rtl_inset.pos_left(), Some(IssOffset::Px(0.0)));
    assert_eq!(rtl_inset.pos_right(), Some(IssOffset::Px(16.0)));

    // pr-2 ps-8: RTL -> ps-8 maps to right and beats earlier pr-2 -> right=32
    let rtl_pr_ps = TW_PR_PS.into_iss().resolve_viewport(&rtl);
    assert_eq!(rtl_pr_ps.pad_right(), Some(32.0));

    // hover:border-s-4 in RTL -> border right=4, border left=0
    let hover_rtl_ctx = SelectorEvalContext::new()
        .with_self_states(NodeStateFlags::HOVER)
        .with_direction(IssDirection::Rtl);
    let hover_rtl = TW_HOVER_LOGICAL.into_iss().resolve_with_selector_ctx(&hover_rtl_ctx);
    assert_eq!(
        hover_rtl.as_style_ref().resolved_border_widths(),
        [0.0, 4.0, 0.0, 0.0]
    );

    // inline-4 w-8!: unified width slot -> 32px wins
    assert_eq!(TW_INLINE_W_IMP.into_iss().width(), Some(IssLength::Px(32.0)));

    // text-sm/8 text-lg: text-lg paired line-height (28px) replaces text-sm/8 (32px)
    assert_eq!(TW_FONT_LH.into_iss().font_size(), Some(18.0));
    assert_eq!(
        TW_FONT_LH.into_iss().resolved_line_height(),
        Some(LineHeight::Absolute(28.0))
    );

    // Theme var shorthand p-(--space) merged with px-2
    let theme = IssTheme::new().var("--space", 16.0);
    let merged_var = TW_VAR_PAD.merge(tw!("px-2")).resolve_theme(&theme);
    assert_eq!(merged_var.pad_top(), Some(16.0));
    assert_eq!(merged_var.pad_bottom(), Some(16.0));
    assert_eq!(merged_var.pad_left(), Some(8.0));
    assert_eq!(merged_var.pad_right(), Some(8.0));

    // Strict associativity on static TwStyle merges
    let a = tw!("p-4 ps-6 hover:bg-red-500");
    let b = tw!("px-2! hover:bg-blue-500");
    let c = tw!("pl-1 hover:bg-green-500");
    let lhs = a.merge(b).merge(c);
    let rhs = a.merge(b.merge(c));
    assert_eq!(lhs, rhs);
    assert_eq!(lhs.resolve_viewport(&rtl), rhs.resolve_viewport(&rtl));
}

#[test]
fn phase4_evaluate_backed_controls_combined_states_and_zero_whitelist() {
    use crate::widgets::InteractiveSnapshot;
    // 1. Combined `hover:active:bg-red-500` resolves identically on BOTH `button_tw` (InteractiveSnapshot)
    //    AND `IssBox` (`resolve_with_selector_ctx`) via `evaluate()`!
    const TW_HA: TwStyle = tw!("bg-zinc-900 hover:bg-green-500 active:bg-blue-500 hover:active:bg-red-500");
    let snap_ha = InteractiveSnapshot::from_style(&TW_HA.into_iss());
    let ctx_hover = SelectorEvalContext::new().with_self_states(NodeStateFlags::HOVER);
    let ctx_pressed = SelectorEvalContext::new()
        .with_self_states(NodeStateFlags::HOVER.union(NodeStateFlags::ACTIVE));
    assert_eq!(
        snap_ha.button_style(button::Status::Hovered).background,
        Some(iced::Background::Color(crate::to_iced_color(palette::GREEN_500)))
    );
    assert_eq!(
        snap_ha.button_style(button::Status::Pressed).background,
        Some(iced::Background::Color(crate::to_iced_color(palette::RED_500)))
    );
    assert_eq!(
        TW_HA.into_iss().resolve_with_selector_ctx(&ctx_hover).get_bg(),
        Some(palette::GREEN_500)
    );
    assert_eq!(
        TW_HA.into_iss().resolve_with_selector_ctx(&ctx_pressed).get_bg(),
        Some(palette::RED_500)
    );

    // 2. Combined `hover:focus:border-blue-500` resolves identically on BOTH `input_tw`
    //    (`Focused { is_hovered: true }` vs `false`) AND `IssBox`!
    const TW_HF: TwStyle = tw!("border-2 border-zinc-700 focus:border-zinc-400 hover:focus:border-blue-500");
    let snap_hf = InteractiveSnapshot::from_style(&TW_HF.into_iss());
    assert_eq!(
        snap_hf
            .input_style(text_input::Status::Focused { is_hovered: false })
            .border
            .color,
        crate::to_iced_color(palette::ZINC_400)
    );
    assert_eq!(
        snap_hf
            .input_style(text_input::Status::Focused { is_hovered: true })
            .border
            .color,
        crate::to_iced_color(palette::BLUE_500)
    );
    let ctx_focus_hover = SelectorEvalContext::new()
        .with_self_states(NodeStateFlags::FOCUS.union(NodeStateFlags::HOVER));
    assert_eq!(
        TW_HF
            .into_iss()
            .resolve_with_selector_ctx(&ctx_focus_hover)
            .get_border_color(),
        Some(palette::BLUE_500)
    );

    // 3. `dark:hover:bg-zinc-800` resolves identically on BOTH `InteractiveSnapshot` AND `IssBox`!
    const TW_DH: TwStyle = tw!("bg-white hover:bg-zinc-200 dark:hover:bg-zinc-800");
    let dark_ctx = SelectorEvalContext::new().with_dark(true);
    let snap_dh_dark = InteractiveSnapshot::from_style_with_ctx(&TW_DH.into_iss(), &dark_ctx);
    assert_eq!(
        snap_dh_dark.button_style(button::Status::Hovered).background,
        Some(iced::Background::Color(crate::to_iced_color(palette::ZINC_800)))
    );
    assert_eq!(
        TW_DH
            .into_iss()
            .resolve_with_selector_ctx(&dark_ctx.clone().with_self_states(NodeStateFlags::HOVER))
            .get_bg(),
        Some(palette::ZINC_800)
    );

    // 4. LVFHA `active:bg-blue-500 hover:bg-red-500` agrees 100% between button_tw and IssBox
    const TW_LVFHA: TwStyle = tw!("active:bg-blue-500 hover:bg-red-500");
    let snap_lvfha = InteractiveSnapshot::from_style(&TW_LVFHA.into_iss());
    assert_eq!(
        snap_lvfha.button_style(button::Status::Pressed).background,
        Some(iced::Background::Color(crate::to_iced_color(palette::BLUE_500)))
    );
    assert_eq!(
        TW_LVFHA
            .into_iss()
            .resolve_with_selector_ctx(&ctx_pressed)
            .get_bg(),
        Some(palette::BLUE_500)
    );

    // 5. RTL `hover:border-s-4` evaluates to right border `[0, 4, 0, 0]` on BOTH `ControlVisuals`
    //    and `IssBox`, and non-StateStyle utilities (`hover:p-4`, `hover:gap-4`) work without whitelist drops!
    const TW_HOVER_ARB: TwStyle = tw!("p-2 gap-2 hover:p-4 hover:gap-4 hover:border-s-4");
    let rtl_ctx = SelectorEvalContext::new().with_direction(IssDirection::Rtl);
    let snap_rtl = InteractiveSnapshot::from_style_with_ctx(&TW_HOVER_ARB.into_iss(), &rtl_ctx);
    assert_eq!(
        snap_rtl.visuals_for_button(button::Status::Hovered).border_widths,
        [0.0, 4.0, 0.0, 0.0]
    );
    let box_rtl = TW_HOVER_ARB
        .into_iss()
        .resolve_with_selector_ctx(&rtl_ctx.with_self_states(NodeStateFlags::HOVER));
    assert_eq!(box_rtl.as_style_ref().resolved_padding(), [16.0; 4]);
    assert_eq!(box_rtl.get_gap_x(), Some(16.0));
    assert_eq!(box_rtl.as_style_ref().resolved_border_widths(), [0.0, 4.0, 0.0, 0.0]);

    // Ensure dynamic box routing constructs cleanly for hover:p-4 + hover:gap-4 + hover:border-s-4
    let _dyn_box: Element<'_, (), iced::Theme, iced::Renderer> =
        box_tw(Space::new().width(10).height(10), TW_HOVER_ARB);
    assert_eq!(core::mem::size_of::<TwStyle>(), 8);
    assert!(core::mem::size_of::<crate::IssStyle>() <= 16);
}

#[test]
fn cold_f04_f08_f09_runtime_inherited_ltr_fast_path_and_control_rtl() {
    use crate::{
        box_tw, button_tw, checkbox_tw, input_tw, resolve_style_in_scope, with_direction,
        with_iss_theme, IssDirection, IssNodeState, IssTheme,
    };
    use iced::advanced::widget::tree::{self, Tree};
    use iced::widget::Space;
    use std::sync::Arc;

    // F-04 runtime: `*:bg-(--brand)` + `**:text-(--fg)` resolve against active `with_iss_theme`,
    // and `dark:*:` / `md:*:` respect light/dark + viewport in `resolve_cascaded_style`.
    let theme = Arc::new(
        IssTheme::new()
            .color("--brand", palette::SKY_500)
            .color("--fg", palette::AMBER_300),
    );
    let parent = tw!("*:bg-(--brand) **:text-(--fg) dark:*:border-emerald-500 md:*:p-4").into_iss();
    let direct = parent.direct_child_entries();
    let desc = parent.descendant_entries();
    let resolved = with_iss_theme(Arc::clone(&theme), || {
        let ctx_lm = SelectorEvalContext::new()
            .with_dark(false)
            .with_viewport_width(320.0);
        let r_lm = crate::selector_ctx::resolve_cascaded_style(
            &iss_core::IssStyle::EMPTY,
            &ctx_lm,
            &desc,
            &direct,
        );
        assert_eq!(r_lm.get_bg(), Some(palette::SKY_500));
        assert_eq!(r_lm.get_text_color(), Some(palette::AMBER_300));
        assert_eq!(r_lm.get_border_color(), None);
        assert_eq!(r_lm.pad_top(), None);

        let ctx_dd = SelectorEvalContext::new()
            .with_dark(true)
            .with_viewport_width(800.0);
        crate::selector_ctx::resolve_cascaded_style(
            &iss_core::IssStyle::EMPTY,
            &ctx_dd,
            &desc,
            &direct,
        )
    });
    assert_eq!(resolved.get_bg(), Some(palette::SKY_500));
    assert_eq!(resolved.get_border_color(), Some(palette::EMERALD_500));
    assert_eq!(resolved.pad_top(), Some(16.0));

    // F-03 runtime: `resolve_style_in_scope(...).merge(...)` never wipes the resolved snapshot
    let scoped = resolve_style_in_scope(tw!("bg-red-500 p-4"), &IssNodeState::NONE);
    let merged = scoped.merge(tw!("text-white"));
    assert_eq!(merged.get_bg(), Some(palette::RED_500));
    assert_eq!(merged.pad_top(), Some(16.0));
    assert_eq!(merged.get_text_color(), Some(palette::WHITE));

    // F-01 runtime: `box_tw(child, tw!("ps-4"))` uses `StaticLogical` (NOT `IssDynamicBoxTag`),
    // keeping 0-alloc per-frame in LTR while flipping live inside BOTH `dir_rtl(...)` and `with_direction(Rtl, ...)`!
    let ltr_box: Element<'_, (), iced::Theme, iced::Renderer> =
        box_tw(Space::new().width(10).height(10), tw!("ps-4 rounded-s-lg"));
    let ltr_tree = Tree::new(&ltr_box);
    assert_ne!(
        ltr_tree.tag,
        tree::Tag::of::<crate::iss_box::IssDynamicBoxTag>(),
        "LTR box_tw with ps-4 must NOT allocate dynamic IssBox"
    );

    let rtl_box: Element<'_, (), iced::Theme, iced::Renderer> = with_direction(IssDirection::Rtl, || {
        box_tw(Space::new().width(10).height(10), tw!("ps-4"))
    });
    let rtl_tree = Tree::new(&rtl_box);
    assert_ne!(
        rtl_tree.tag,
        tree::Tag::of::<crate::iss_box::IssDynamicBoxTag>(),
        "StaticLogical box_tw avoids dynamic IssBox allocation while still flipping live in RTL"
    );

    // F-01 / F-03 / F-08 live layout + tiny-skia pixel verification
    #[cfg(feature = "tiny-skia")]
    {
        use crate::{
            box_tw_state, dark_scope, dir_rtl, surface, theme_provider, with_media_prefs,
            IssViewport, TwExt,
        };
        use iced::advanced::layout::Node;
        use iced::advanced::widget::tree::Tree as WTree;
        use iced::widget::{button, container, text_input};
        use iced::{mouse, Point, Rectangle, Size};
        use iced_tiny_skia::graphics as iced_graphics;

        fn leaf_bounds(node: &Node, offset: iced::Vector) -> Rectangle {
            let b = node.bounds();
            let abs = Rectangle {
                x: b.x + offset.x,
                y: b.y + offset.y,
                width: b.width,
                height: b.height,
            };
            if node.children().is_empty() {
                abs
            } else {
                leaf_bounds(&node.children()[0], iced::Vector::new(abs.x, abs.y))
            }
        }

        fn render_skia(
            mut el: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer>,
            w: u32,
            h: u32,
            cursor: mouse::Cursor,
        ) -> (Vec<u8>, Rectangle) {
            let mut renderer =
                iced_tiny_skia::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0));
            let mut tree = WTree::new(&el);
            let limits = iced::advanced::layout::Limits::new(
                Size::ZERO,
                Size::new(w as f32, h as f32),
            );
            let node = el.as_widget_mut().layout(&mut tree, &renderer, &limits);
            let bounds = node.bounds();
            let viewport = Rectangle::with_size(Size::new(w as f32, h as f32));
            let layout = iced::advanced::Layout::new(&node);
            el.as_widget().draw(
                &tree,
                &mut renderer,
                &iced::Theme::Dark,
                &iced::advanced::renderer::Style::default(),
                layout,
                cursor,
                &viewport,
            );
            let mut pixmap = tiny_skia::Pixmap::new(w, h).expect("pixmap");
            let mut clip_mask = tiny_skia::Mask::new(w, h).expect("mask");
            renderer.draw(
                &mut pixmap.as_mut(),
                &mut clip_mask,
                &iced_graphics::Viewport::with_physical_size(Size::new(w, h), 1.0),
                &[viewport],
                iced::Color::from_rgb8(0x10, 0x10, 0x10),
            );
            (pixmap.data().to_vec(), bounds)
        }

        fn px_at(bgra: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
            let i = ((y * w + x) * 4) as usize;
            [bgra[i + 2], bgra[i + 1], bgra[i], bgra[i + 3]]
        }

        let renderer = iced_tiny_skia::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0));
        let limits =
            iced::advanced::layout::Limits::new(Size::ZERO, Size::new(240.0, 120.0));

        // F-01.1: `dir_rtl(box_tw(..., tw!("ps-8 pe-2 bg-zinc-900")))` flips live!
        let mut ltr_b: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> =
            box_tw(Space::new().width(20).height(10), tw!("ps-8 pe-2 bg-zinc-900"));
        let mut t = WTree::new(&ltr_b);
        let n_ltr = ltr_b.as_widget_mut().layout(&mut t, &renderer, &limits);
        assert!((leaf_bounds(&n_ltr, iced::Vector::ZERO).x - 32.0).abs() < 0.5);

        let mut rtl_b: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> =
            dir_rtl(box_tw(Space::new().width(20).height(10), tw!("ps-8 pe-2 bg-zinc-900")));
        let mut t = WTree::new(&rtl_b);
        let n_rtl = rtl_b.as_widget_mut().layout(&mut t, &renderer, &limits);
        assert!(
            (leaf_bounds(&n_rtl, iced::Vector::ZERO).x - 8.0).abs() < 0.5,
            "dir_rtl(box_tw(ps-8 pe-2)) must flip left pad to 8px, got {:?}",
            leaf_bounds(&n_rtl, iced::Vector::ZERO)
        );

        // F-01.2: `dir_rtl(surface::box_tw(..., tw!("ps-8 pe-2")))` flips live!
        let mut rtl_surf: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> =
            dir_rtl(surface::surface_tw(Space::new().width(20).height(10), tw!("ps-8 pe-2")));
        let mut t = WTree::new(&rtl_surf);
        let n_surf = rtl_surf.as_widget_mut().layout(&mut t, &renderer, &limits);
        assert!(
            (leaf_bounds(&n_surf, iced::Vector::ZERO).x - 8.0).abs() < 0.5,
            "dir_rtl(surface_tw(ps-8 pe-2)) must flip left pad to 8px, got {:?}",
            leaf_bounds(&n_surf, iced::Vector::ZERO)
        );

        // F-01.3: `dir_rtl(button_tw(..., tw!("ps-8 pe-2")))` flips live!
        let mut rtl_btw: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> =
            dir_rtl(button_tw(Space::new().width(20).height(10), tw!("ps-8 pe-2")).on_press(()));
        let mut t = WTree::new(&rtl_btw);
        let n_btw = rtl_btw.as_widget_mut().layout(&mut t, &renderer, &limits);
        assert!(
            (leaf_bounds(&n_btw, iced::Vector::ZERO).x - 8.0).abs() < 0.5,
            "dir_rtl(button_tw(ps-8 pe-2)) must flip left pad to 8px, got {:?}",
            leaf_bounds(&n_btw, iced::Vector::ZERO)
        );

        // F-01.4: `dir_rtl(Container::new(...).tw(tw!("ps-8 pe-2")))` and `with_direction(Rtl, ...)` flip live!
        let mut rtl_ctw: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> = dir_rtl(
            container(Space::new().width(20).height(10)).tw(tw!("ps-8 pe-2")),
        );
        let mut t = WTree::new(&rtl_ctw);
        let n_ctw = rtl_ctw.as_widget_mut().layout(&mut t, &renderer, &limits);
        assert!(
            (leaf_bounds(&n_ctw, iced::Vector::ZERO).x - 8.0).abs() < 0.5,
            "dir_rtl(Container::tw(ps-8 pe-2)) must flip left pad to 8px, got {:?}",
            leaf_bounds(&n_ctw, iced::Vector::ZERO)
        );
        let mut wd_ctw: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> =
            with_direction(IssDirection::Rtl, || {
                container(Space::new().width(20).height(10)).tw(tw!("ps-8 pe-2"))
            });
        let mut t = WTree::new(&wd_ctw);
        let n_wd_ctw = with_direction(IssDirection::Rtl, || {
            wd_ctw.as_widget_mut().layout(&mut t, &renderer, &limits)
        });
        assert!((leaf_bounds(&n_wd_ctw, iced::Vector::ZERO).x - 8.0).abs() < 0.5);

        // F-01.5: `dir_rtl(text_input("", "").tw(tw!("w-[120px] ps-8 pe-2")))` lays out cleanly in RTL
        let mut rtl_ti: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> =
            dir_rtl(text_input("hi", "").tw(tw!("w-[120px] ps-8 pe-2")));
        let mut t = WTree::new(&rtl_ti);
        let n_ti = rtl_ti.as_widget_mut().layout(&mut t, &renderer, &limits);
        assert!((n_ti.bounds().width - 120.0).abs() < 0.5);

        // F-01.6: `dir_rtl(box_tw(..., tw!("w-[60px] h-[40px] rounded-s-xl bg-red-500")))` rounds RIGHT corners in RTL!
        let (buf_rad_rtl, _) = render_skia(
            dir_rtl(box_tw(
                Space::new().width(60).height(40),
                tw!("w-[60px] h-[40px] rounded-s-xl bg-red-500"),
            )),
            80,
            60,
            mouse::Cursor::Unavailable,
        );
        // Top-left (1, 1) must be solid red (square corner in RTL); top-right (58, 1) must be canvas (rounded in RTL)!
        assert!(
            px_at(&buf_rad_rtl, 80, 1, 1)[0] > 180,
            "RTL rounded-s-xl top-left must be square red, got {:?}",
            px_at(&buf_rad_rtl, 80, 1, 1)
        );
        assert!(
            px_at(&buf_rad_rtl, 80, 58, 1)[0] < 40,
            "RTL rounded-s-xl top-right must be rounded (canvas), got {:?}",
            px_at(&buf_rad_rtl, 80, 58, 1)
        );

        // F-03 runtime: `*:bg-red-500! *:p-8` over static native `tw!("p-4 bg-blue-500")`
        // must NOT double-pad and MUST let `*:bg-red-500!` beat `bg-blue-500`!
        let (buf_imp_child, b_imp) = render_skia(
            box_tw(
                box_tw(Space::new().width(20).height(10), tw!("p-4 bg-blue-500")),
                tw!("*:p-8 *:bg-red-500!"),
            ),
            120,
            80,
            mouse::Cursor::Unavailable,
        );
        assert!(
            (b_imp.width - 52.0).abs() < 1.0,
            "*:p-8 over p-4 child must NOT double-pad (expected 52px), got {:?}",
            b_imp
        );
        let center_imp = px_at(&buf_imp_child, 120, 26, 21);
        assert!(
            center_imp[0] > 200 && center_imp[2] < 80,
            "*:bg-red-500! must beat static native child bg-blue-500, got {:?}",
            center_imp
        );

        // F-03 runtime: parent `focus:*:bg-red-500` styles unfocused child ONLY when parent is focused
        let (buf_pfoc, _) = render_skia(
            box_tw_state(
                box_tw(Space::new().width(40).height(20), tw!("w-[40px] h-[20px]")),
                tw!("focus:*:bg-red-500"),
                IssNodeState::new().focused(),
            ),
            60,
            40,
            mouse::Cursor::Unavailable,
        );
        let px_pfoc = px_at(&buf_pfoc, 60, 20, 10);
        assert!(
            px_pfoc[0] > 200 && px_pfoc[2] < 80,
            "focused parent focus:*:bg-red-500 must style unfocused child, got {:?}",
            px_pfoc
        );

        // F-08.1: `Button::tw(tw!("bg-zinc-900 hover:border-s-4 hover:border-s-red-500"))`
        // paints red ONLY on left edge in LTR and ONLY on right edge in RTL (never 4-sided smear!)
        let (buf_btn_ltr, b_bltr) = render_skia(
            button(Space::new().width(40).height(20))
                .on_press(())
                .tw(tw!("w-[60px] h-[30px] bg-zinc-900 hover:border-s-4 hover:border-s-red-500")),
            80,
            50,
            mouse::Cursor::Available(Point::new(30.0, 15.0)),
        );
        assert!((b_bltr.width - 60.0).abs() < 1.0);
        let left_px = px_at(&buf_btn_ltr, 80, 1, 15);
        let right_px = px_at(&buf_btn_ltr, 80, 58, 15);
        let top_px = px_at(&buf_btn_ltr, 80, 30, 1);
        assert!(
            left_px[0] > 200 && left_px[2] < 80,
            "LTR hover:border-s-4 hover:border-s-red-500 must paint red on left edge, got {:?}",
            left_px
        );
        assert!(
            right_px[0] < 80 && top_px[0] < 80,
            "LTR hover:border-s-4 must NOT smear onto right/top edges, got right={:?} top={:?}",
            right_px,
            top_px
        );

        let (buf_btn_rtl, _) = render_skia(
            dir_rtl(
                button(Space::new().width(40).height(20))
                    .on_press(())
                    .tw(tw!("w-[60px] h-[30px] bg-zinc-900 hover:border-s-4 hover:border-s-red-500")),
            ),
            80,
            50,
            mouse::Cursor::Available(Point::new(30.0, 15.0)),
        );
        let r_left = px_at(&buf_btn_rtl, 80, 1, 15);
        let r_right = px_at(&buf_btn_rtl, 80, 58, 15);
        assert!(
            r_right[0] > 200 && r_right[2] < 80,
            "RTL hover:border-s-4 hover:border-s-red-500 must paint red on right edge, got {:?}",
            r_right
        );
        assert!(
            r_left[0] < 80,
            "RTL hover:border-s-4 must NOT paint red on left edge, got {:?}",
            r_left
        );

        // F-08.2: `Button::tw` fast dark path honors `with_media_prefs(IssViewport::with_theme(..., true))`!
        let dark_vp = IssViewport::with_theme(800.0, true);
        let (buf_sys_dark, _) = with_media_prefs(&dark_vp, || {
            render_skia(
                button(Space::new().width(40).height(20))
                    .on_press(())
                    .tw(tw!("w-[60px] h-[30px] bg-white dark:bg-zinc-900")),
                80,
                50,
                mouse::Cursor::Unavailable,
            )
        });
        let px_sd = px_at(&buf_sys_dark, 80, 30, 15);
        assert!(
            px_sd[0] < 50 && px_sd[1] < 50 && px_sd[2] < 55,
            "Button::tw fast dark path must honor System dark mode from with_media_prefs, got {:?}",
            px_sd
        );

        // F-08.3: `dir_rtl(dark_scope(Button::tw(tw!("ps-2 dark:ps-8 pe-1"))))` and `ps-(--sp)`
        let mut rtl_dark_btn: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> = dir_rtl(
            dark_scope(
                button(Space::new().width(20).height(10))
                    .on_press(())
                    .tw(tw!("ps-2 dark:ps-8 pe-1")),
            ),
        );
        let mut t = WTree::new(&rtl_dark_btn);
        let n_rdb = rtl_dark_btn.as_widget_mut().layout(&mut t, &renderer, &limits);
        assert!(
            (n_rdb.bounds().width - 56.0).abs() < 0.5,
            "dir_rtl(dark_scope(Button::tw(ps-2 dark:ps-8 pe-1))) expected width 56px (20+32+4), got {:?}",
            n_rdb.bounds()
        );
        assert!(
            (leaf_bounds(&n_rdb, iced::Vector::ZERO).x - 4.0).abs() < 0.5,
            "dir_rtl dark button leaf x must be pe-1 (4px), got {:?}",
            leaf_bounds(&n_rdb, iced::Vector::ZERO)
        );

        let sp_theme = Arc::new(IssTheme::new().spacing("--sp", 32.0));
        let mut rtl_tv_btn: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> = dir_rtl(
            theme_provider(
                sp_theme,
                button(Space::new().width(20).height(10))
                    .on_press(())
                    .tw(tw!("ps-(--sp) pe-1")),
            ),
        );
        let mut t = WTree::new(&rtl_tv_btn);
        let n_rtb = rtl_tv_btn.as_widget_mut().layout(&mut t, &renderer, &limits);
        assert!(
            (n_rtb.bounds().width - 56.0).abs() < 0.5,
            "dir_rtl(theme_provider(Button::tw(ps-(--sp) pe-1))) expected width 56px, got {:?}",
            n_rtb.bounds()
        );

        // Existing RTL button layout check (with leaf_bounds helper)
        let mut rtl_btn: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> = dir_rtl(
            button(Space::new().width(20).height(10))
                .on_press(())
                .tw(tw!("w-[100px] h-[30px] ps-6 pe-2 hover:border-s-4")),
        );
        let mut btn_tree = WTree::new(&rtl_btn);
        let node = rtl_btn.as_widget_mut().layout(&mut btn_tree, &renderer, &limits);
        let leaf = leaf_bounds(&node, iced::Vector::ZERO);
        assert!(
            (leaf.x - 8.0).abs() < 0.5,
            "dir_rtl(Button::tw(ps-6 pe-2)) must flip left padding to 8px in RTL; got {:?}",
            leaf
        );
    }

    // Smoke-check RTL construction for `button_tw`, `input_tw`, and `checkbox_tw`
    with_direction(IssDirection::Rtl, || {
        let _b: Element<'_, (), iced::Theme, iced::Renderer> =
            button_tw("Go", tw!("ps-4 hover:border-s-4")).into();
        let _i: Element<'_, (), iced::Theme, iced::Renderer> =
            input_tw("hint", "", tw!("ps-4 focus:border-s-4")).into();
        let _c: Element<'_, (), iced::Theme, iced::Renderer> =
            checkbox_tw("Ok", true, tw!("rounded-s-lg hover:border-s-4")).into();
    });
}

#[test]
fn round3_runtime_animations_nested_pseudo_and_rtl_controls() {
    // P0-5.1: interpolate_styles preserves interpolated midpoint across `.merge()` and `.evaluate()`
    let mid = interpolate_styles(
        tw!("bg-red-500 transition-colors duration-300"),
        tw!("bg-blue-500"),
        150.0,
    );
    let mid_bg = mid.get_bg().expect("midpoint bg");
    assert_ne!(mid_bg, palette::RED_500);
    assert_ne!(mid_bg, palette::BLUE_500);

    let mid_merged = mid.clone().merge(tw!("p-4"));
    assert_eq!(
        mid_merged.get_bg(),
        Some(mid_bg),
        "merge after interpolate_styles must NOT wipe interpolated bg back to target decl"
    );
    assert_eq!(mid_merged.as_style_ref().resolved_padding(), [16.0; 4]);

    let mid_eval = iss_core::evaluate(&mid_merged.as_style_ref(), &iss_core::EvalCtx::default());
    assert_eq!(
        mid_eval.get_bg(),
        Some(mid_bg),
        "evaluate after interpolate_styles must NOT wipe interpolated bg"
    );

    // P0-5.2: eval_animation preserves animated transform across `.merge()` and `.evaluate()`
    let extract_rot = |spec: &IssStyle| -> Option<f32> {
        spec.compute_default().effects.as_ref().and_then(|e| {
            e.transforms.iter().find_map(|op| match *op {
                iss_core::values::TransformOp::Rotate3d(_, _, z, deg) if z.abs() > 0.5 => Some(deg),
                _ => None,
            })
        })
    };
    let spun = eval_animation(tw!("animate-spin"), 0.5);
    let rot_half = extract_rot(&spun).expect("animated spin rotate");
    assert!((rot_half - 180.0).abs() < 1.0, "got {rot_half}");

    let spun_merged = spun.merge(tw!("p-4"));
    assert!(
        (extract_rot(&spun_merged).unwrap_or(0.0) - 180.0).abs() < 1.0,
        "merge after eval_animation must preserve animated rotate, got {:?}",
        extract_rot(&spun_merged)
    );
    let spun_eval = iss_core::evaluate(&spun_merged.as_style_ref(), &iss_core::EvalCtx::default());
    assert!(
        (extract_rot(&spun_eval).unwrap_or(0.0) - 180.0).abs() < 1.0,
        "evaluate after eval_animation must preserve animated rotate, got {:?}",
        extract_rot(&spun_eval)
    );

    #[cfg(feature = "tiny-skia")]
    {
        use iced::advanced::layout::Limits;
        use iced::advanced::widget::Tree as WTree;
        use iced::widget::{text, text_input, Space};
        use iced::{mouse, Pixels, Rectangle, Size};
        use std::sync::Arc;

        fn render_skia_r3<'a>(
            mut elem: Element<'a, (), iced::Theme, iced_tiny_skia::Renderer>,
            w: u32,
            h: u32,
            cursor: mouse::Cursor,
        ) -> (Vec<u8>, Rectangle) {
            let mut renderer =
                iced_tiny_skia::Renderer::new(iced::Font::DEFAULT, Pixels(16.0));
            let viewport = Rectangle::with_size(Size::new(w as f32, h as f32));
            let limits = Limits::new(Size::ZERO, Size::new(w as f32, h as f32));
            let mut tree = WTree::new(&elem);
            let node = elem.as_widget_mut().layout(&mut tree, &renderer, &limits);
            let bounds = node.bounds();
            let layout = iced::advanced::Layout::new(&node);
            elem.as_widget().draw(
                &tree,
                &mut renderer,
                &iced::Theme::Dark,
                &iced::advanced::renderer::Style {
                    text_color: iced::Color::WHITE,
                },
                layout,
                cursor,
                &viewport,
            );
            let mut pixmap = tiny_skia::Pixmap::new(w, h).expect("pixmap");
            let mut clip_mask = tiny_skia::Mask::new(w, h).expect("mask");
            renderer.draw(
                &mut pixmap.as_mut(),
                &mut clip_mask,
                &iced_graphics::Viewport::with_physical_size(Size::new(w, h), 1.0),
                &[viewport],
                iced::Color::from_rgb8(0x10, 0x10, 0x10),
            );
            (pixmap.data().to_vec(), bounds)
        }

        fn px_at(bgra: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
            let i = ((y * w + x) * 4) as usize;
            [bgra[i + 2], bgra[i + 1], bgra[i], bgra[i + 3]]
        }

        fn leaf_bounds(node: &iced::advanced::layout::Node, offset: iced::Vector) -> Rectangle {
            let b = node.bounds() + offset;
            if let Some(first) = node.children().first() {
                leaf_bounds(first, iced::Vector::new(b.x, b.y))
            } else {
                b
            }
        }

        let renderer = iced_tiny_skia::Renderer::new(iced::Font::DEFAULT, Pixels(16.0));
        let limits = Limits::new(Size::ZERO, Size::new(200.0, 120.0));

        // P1-6.1 runtime: `**:*:bg-red-500` styles direct children of descendants (grandchildren)
        let (buf_nested, _) = render_skia_r3(
            box_tw(
                box_tw(
                    box_tw(
                        Space::new().width(20).height(20),
                        tw!("w-[20px] h-[20px] group"),
                    ),
                    tw!("w-[40px] h-[40px] group"),
                ),
                tw!("**:*:bg-red-500"),
            ),
            60,
            60,
            mouse::Cursor::Unavailable,
        );
        let px_grandchild = px_at(&buf_nested, 60, 10, 10);
        assert!(
            px_grandchild[0] > 200 && px_grandchild[2] < 80,
            "**:*:bg-red-500 must style grandchild red, got {:?}",
            px_grandchild
        );

        // P1-6.2 runtime: light parent `*:dark:bg-red-500` styles `dark_scope` child red
        let (buf_star_dark, _) = render_skia_r3(
            light_scope(box_tw(
                dark_scope(box_tw(
                    Space::new().width(20).height(20),
                    tw!("w-[20px] h-[20px]"),
                )),
                tw!("*:dark:bg-red-500"),
            )),
            60,
            60,
            mouse::Cursor::Unavailable,
        );
        let px_sd = px_at(&buf_star_dark, 60, 10, 10);
        assert!(
            px_sd[0] > 200 && px_sd[2] < 80,
            "light parent *:dark:bg-red-500 must style dark_scope child red, got {:?}",
            px_sd
        );

        // P1-7.3 runtime: `dark_scope(list_tw(..., tw!("marker:text-blue-500 dark:marker:text-red-500")))`
        let (buf_list, _) = render_skia_r3(
            dark_scope(list_tw(
                vec![box_tw(Space::new().width(20).height(20), tw!("w-[20px] h-[20px]"))],
                tw!("w-[80px] h-[40px] pl-8 list-disc marker:text-blue-500 dark:marker:text-red-500"),
            )),
            80,
            40,
            mouse::Cursor::Unavailable,
        );
        let has_red_marker = (0..40u32).any(|y| {
            (0..32u32).any(|x| {
                let p = px_at(&buf_list, 80, x, y);
                p[3] > 100 && p[0] > 180 && p[2] < 100
            })
        });
        assert!(
            has_red_marker,
            "dark_scope(list_tw) must evaluate dark:marker:text-red-500 live"
        );

        // P1-8.2 runtime: `dir_rtl(text_input(...).tw(tw!("w-[120px] h-[36px] bg-zinc-900 ps-4 rtl:ps-8 border-s-4 border-red-500")))`
        // paints per-side red border ONLY on right edge in RTL (not 4-sided!)
        let (buf_ti_rtl, _) = render_skia_r3(
            dir_rtl(
                text_input("", "")
                    .tw(tw!("w-[120px] h-[36px] bg-zinc-900 ps-4 rtl:ps-8 border-s-4 border-red-500")),
            ),
            140,
            50,
            mouse::Cursor::Unavailable,
        );
        let ti_right = px_at(&buf_ti_rtl, 140, 118, 18);
        let ti_left = px_at(&buf_ti_rtl, 140, 1, 18);
        let ti_top = px_at(&buf_ti_rtl, 140, 60, 1);
        assert!(
            ti_right[0] > 200 && ti_right[2] < 80,
            "RTL TextInput::tw border-s-4 must paint red on right edge, got {:?}",
            ti_right
        );
        assert!(
            ti_left[0] < 80 && ti_top[0] < 80,
            "RTL TextInput::tw border-s-4 must NOT smear onto left/top edges, got left={:?} top={:?}",
            ti_left,
            ti_top
        );

        // P1-8.3 runtime: `dir_rtl(button_tw(..., tw!("w-[80px] h-[30px] bg-zinc-900 ps-8 pe-2 border-s-4 border-red-500")))`
        let (buf_btw_rtl, _) = render_skia_r3(
            dir_rtl(
                button_tw(
                    Space::new().width(20).height(10),
                    tw!("w-[80px] h-[30px] bg-zinc-900 ps-8 pe-2 border-s-4 border-red-500"),
                )
                .on_press(()),
            ),
            100,
            40,
            mouse::Cursor::Unavailable,
        );
        let btw_right = px_at(&buf_btw_rtl, 100, 78, 15);
        let btw_left = px_at(&buf_btw_rtl, 100, 1, 15);
        let btw_top = px_at(&buf_btw_rtl, 100, 40, 1);
        assert!(
            btw_right[0] > 200 && btw_right[2] < 80,
            "RTL button_tw border-s-4 must paint red on right edge, got {:?}",
            btw_right
        );
        assert!(
            btw_left[0] < 80 && btw_top[0] < 80,
            "RTL button_tw border-s-4 must NOT smear onto left/top edges, got left={:?} top={:?}",
            btw_left,
            btw_top
        );

        // P1-8.4 runtime: `dir_rtl(text("Hi").tw(tw!("text-start")))` right-aligns in RTL
        let mut rtl_text: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> =
            dir_rtl(text("Hi").tw(tw!("text-start")));
        let mut tt = WTree::new(&rtl_text);
        let n_rt = rtl_text
            .as_widget_mut()
            .layout(&mut tt, &renderer, &Limits::new(Size::ZERO, Size::new(120.0, 40.0)));
        assert!(
            (n_rt.bounds().width - 120.0).abs() < 1.0,
            "dir_rtl(text().tw(text-start)) must expand to right-align across container width, got {:?}",
            n_rt.bounds()
        );

        // P1-8.5 runtime: `dir_rtl(box_tw(content, tw!("w-[100px] h-[40px] ps-8 pe-2 overflow-auto")))`
        // flips scrollable padding live (`left = 8px` from `pe-2`, NOT `32px` from `ps-8`)
        let mut rtl_scroll: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> = dir_rtl(
            box_tw(
                Space::new().width(20).height(10),
                tw!("w-[100px] h-[40px] ps-8 pe-2 overflow-auto"),
            ),
        );
        let mut st = WTree::new(&rtl_scroll);
        let n_rs = rtl_scroll.as_widget_mut().layout(&mut st, &renderer, &limits);
        let scroll_leaf = leaf_bounds(&n_rs, iced::Vector::ZERO);
        assert!(
            (scroll_leaf.x - 8.0).abs() < 1.0,
            "dir_rtl scrollable StaticLogical box_tw(ps-8 pe-2) must flip left padding to 8px, got {:?}",
            scroll_leaf
        );

        // Also smoke-verify theme_provider + input_tw placeholder theme var
        let ph_theme = Arc::new(
            IssTheme::new()
                .color("--muted", palette::RED_500)
                .color("--accent", palette::BLUE_500),
        );
        let _themed_inp: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> = theme_provider(
            ph_theme,
            input_tw(
                "Name",
                "",
                tw!("w-[100px] h-[32px] bg-white placeholder:text-(--muted) selection:bg-(--accent)"),
            ),
        );

        // =====================================================================
        // Round 4 runtime + tiny-skia regression suite (P1-3, P1-6, P1-7)
        // =====================================================================
        let vp800 = crate::IssViewport::new(800.0);

        // 1. P1-3 runtime: `vp.tw(tw!("dark:bg-red-500 md:bg-blue-500"))` inside `dark_scope`
        //    and `vp.tw(tw!("@md:bg-red-500 md:bg-blue-500"))` inside `@container` both render BLUE!
        let dark_md_style =
            vp800.tw(tw!("w-[40px] h-[40px] dark:bg-red-500 md:bg-blue-500"));
        let (buf_dmd, _) = render_skia_r3(
            dark_scope(box_tw(Space::new().width(40).height(40), dark_md_style)),
            60,
            60,
            mouse::Cursor::Unavailable,
        );
        let px_dmd = px_at(&buf_dmd, 60, 20, 20);
        assert!(
            px_dmd[2] > 200 && px_dmd[0] < 80,
            "vp(800) + dark_scope on `dark:bg-red-500 md:bg-blue-500` must render blue, got {:?}",
            px_dmd
        );

        let cq_md_style =
            vp800.tw(tw!("w-[40px] h-[40px] @md:bg-red-500 md:bg-blue-500"));
        let (buf_cqmd, _) = render_skia_r3(
            box_tw(
                box_tw(Space::new().width(40).height(40), cq_md_style),
                tw!("@container w-[500px] h-[60px]"),
            ),
            520,
            60,
            mouse::Cursor::Unavailable,
        );
        let px_cqmd = px_at(&buf_cqmd, 520, 20, 20);
        assert!(
            px_cqmd[2] > 200 && px_cqmd[0] < 80,
            "vp(800) + @container(500) on `@md:bg-red-500 md:bg-blue-500` must render blue, got {:?}",
            px_cqmd
        );

        // 2. P1-6 runtime: `**:*:bg-red-500` forwards through a PLAIN STATIC intermediate `p-4` box!
        let (buf_static_fwd, _) = render_skia_r3(
            box_tw(
                box_tw(
                    box_tw(
                        Space::new().width(20).height(20),
                        tw!("w-[20px] h-[20px] p-1"),
                    ),
                    tw!("p-4"),
                ),
                tw!("**:*:bg-red-500"),
            ),
            80,
            80,
            mouse::Cursor::Unavailable,
        );
        let px_sf = px_at(&buf_static_fwd, 80, 22, 22);
        assert!(
            px_sf[0] > 200 && px_sf[2] < 80,
            "**:*:bg-red-500 must forward across plain static p-4 intermediate box to grandchild, got {:?}",
            px_sf
        );

        // In real Tailwind CSS v4 (`@media (width >= 48rem) { :is(.md\:\*\:bg-red-500 > *) }`),
        // parent `md:*:bg-red-500` beats child unprefixed `bg-blue-500`, while child `md:bg-blue-500`
        // beats plain parent `*:bg-red-500`!
        let vp_md = crate::IssViewport::new(800.0);
        let (buf_spec, _) = crate::with_media_prefs(&vp_md, || {
            render_skia_r3(
                box_tw(
                    box_tw(
                        Space::new().width(30).height(30),
                        tw!("w-[30px] h-[30px] bg-blue-500"),
                    ),
                    tw!("md:*:bg-red-500"),
                ),
                60,
                60,
                mouse::Cursor::Unavailable,
            )
        });
        let px_sp = px_at(&buf_spec, 60, 15, 15);
        assert!(
            px_sp[0] > 200 && px_sp[2] < 80,
            "Tailwind v4 parent md:*:bg-red-500 must beat child unprefixed bg-blue-500, got {:?}",
            px_sp
        );
        let (buf_spec2, _) = crate::with_media_prefs(&vp_md, || {
            render_skia_r3(
                box_tw(
                    box_tw(
                        Space::new().width(30).height(30),
                        tw!("w-[30px] h-[30px] md:bg-blue-500"),
                    ),
                    tw!("*:bg-red-500"),
                ),
                60,
                60,
                mouse::Cursor::Unavailable,
            )
        });
        let px_sp2 = px_at(&buf_spec2, 60, 15, 15);
        assert!(
            px_sp2[2] > 200 && px_sp2[0] < 80,
            "Tailwind v4 child md:bg-blue-500 must beat plain parent *:bg-red-500, got {:?}",
            px_sp2
        );

        // 3. P1-7.1: Scrollable dynamic `box_tw` with `rtl:px-8` and `dark:p-8` updates padding live!
        let mut rtl_dyn_scroll: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> = dir_rtl(
            box_tw(
                Space::new().width(20).height(10),
                tw!("w-[120px] h-[40px] px-2 rtl:px-8 overflow-y-auto"),
            ),
        );
        let mut t_rs = WTree::new(&rtl_dyn_scroll);
        let n_rs = rtl_dyn_scroll
            .as_widget_mut()
            .layout(&mut t_rs, &renderer, &limits);
        let b_rs = leaf_bounds(&n_rs, iced::Vector::ZERO);
        assert!(
            (b_rs.x - 32.0).abs() < 1.0,
            "dir_rtl scrollable dynamic box_tw(px-2 rtl:px-8) must resolve left pad 32px, got {:?}",
            b_rs
        );

        let mut dark_dyn_scroll: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> =
            dark_scope(box_tw(
                Space::new().width(20).height(10),
                tw!("w-[120px] h-[80px] p-2 dark:p-8 overflow-y-auto"),
            ));
        let mut t_ds = WTree::new(&dark_dyn_scroll);
        let n_ds = dark_dyn_scroll
            .as_widget_mut()
            .layout(&mut t_ds, &renderer, &limits);
        let b_ds = leaf_bounds(&n_ds, iced::Vector::ZERO);
        assert!(
            (b_ds.x - 32.0).abs() < 1.0 && (b_ds.y - 32.0).abs() < 1.0,
            "dark_scope scrollable dynamic box_tw(p-2 dark:p-8) must resolve pad 32px, got {:?}",
            b_ds
        );

        // 4. P1-7.2: `dir_rtl(button_tw(..., tw!("px-2 rtl:px-8")))` flips padding live!
        let mut rtl_dyn_btn: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> = dir_rtl(
            button_tw(Space::new().width(20).height(10), tw!("px-2 rtl:px-8")).on_press(()),
        );
        let mut t_rb = WTree::new(&rtl_dyn_btn);
        let n_rb = rtl_dyn_btn
            .as_widget_mut()
            .layout(&mut t_rb, &renderer, &limits);
        let b_rb = leaf_bounds(&n_rb, iced::Vector::ZERO);
        assert!(
            (b_rb.x - 32.0).abs() < 1.0 && (n_rb.bounds().width - 84.0).abs() < 1.0,
            "dir_rtl(button_tw(px-2 rtl:px-8)) must resolve left pad 32px and width 84px, got leaf={:?} btn={:?}",
            b_rb,
            n_rb.bounds()
        );

        // 5. P1-7.3: `Text::tw` with `text-start bg-sky-100 w-40` right-aligns in `dir_rtl`,
        //    and `text-blue-500 text-(--brand)` resolves theme color instead of hardcoded blue!
        let mut rtl_box_text: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> =
            dir_rtl(text("Hi").tw(tw!("text-start bg-sky-100 w-40")));
        let mut t_rbt = WTree::new(&rtl_box_text);
        let n_rbt = rtl_box_text
            .as_widget_mut()
            .layout(&mut t_rbt, &renderer, &limits);
        let b_rbt = leaf_bounds(&n_rbt, iced::Vector::ZERO);
        assert!(
            (b_rbt.width - 160.0).abs() < 1.0,
            "dir_rtl(text().tw(text-start bg-sky-100 w-40)) inner Text must fill 160px to right-align, got {:?}",
            b_rbt
        );

        let brand_theme = Arc::new(IssTheme::new().color("--brand", palette::RED_500));
        let (buf_tv_txt, _) = render_skia_r3(
            theme_provider(
                brand_theme,
                box_tw(
                    text("MMMM").tw(tw!("text-2xl text-blue-500 text-(--brand)")),
                    tw!("bg-white p-2"),
                ),
            ),
            120,
            50,
            mouse::Cursor::Unavailable,
        );
        // `tiny_skia::Pixmap::data()` stores BGRA bytes: p[2]=R, p[1]=G, p[0]=B.
        let has_red_glyph = buf_tv_txt
            .chunks_exact(4)
            .any(|p| p[2] > 180 && p[0] < 100);
        let has_blue_glyph = buf_tv_txt
            .chunks_exact(4)
            .any(|p| p[0] > 180 && p[2] < 100);
        assert!(
            has_red_glyph && !has_blue_glyph,
            "text-blue-500 text-(--brand) must render red theme color, not hardcoded blue"
        );

        // 6. P1-7.4: StaticLogical `box_tw` and `surface_tw` with `w-40 text-start` right-align child in `dir_rtl`!
        let mut rtl_sl_box: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> =
            dir_rtl(box_tw(Space::new().width(20).height(10), tw!("w-40 text-start")));
        let mut t_slb = WTree::new(&rtl_sl_box);
        let n_slb = rtl_sl_box
            .as_widget_mut()
            .layout(&mut t_slb, &renderer, &limits);
        let b_slb = leaf_bounds(&n_slb, iced::Vector::ZERO);
        assert!(
            (b_slb.x - 140.0).abs() < 1.0,
            "dir_rtl(box_tw(w-40 text-start)) must align 20px child to right edge x=140, got {:?}",
            b_slb
        );

        let mut rtl_sl_surf: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> =
            dir_rtl(surface::surface_tw(
                Space::new().width(20).height(10),
                tw!("w-40 text-start"),
            ));
        let mut t_sls = WTree::new(&rtl_sl_surf);
        let n_sls = rtl_sl_surf
            .as_widget_mut()
            .layout(&mut t_sls, &renderer, &limits);
        let b_sls = leaf_bounds(&n_sls, iced::Vector::ZERO);
        assert!(
            (b_sls.x - 140.0).abs() < 1.0,
            "dir_rtl(surface_tw(w-40 text-start)) must align 20px child to right edge x=140, got {:?}",
            b_sls
        );
    }
}
