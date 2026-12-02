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
    #[allow(dead_code)]
    #[derive(Clone)]
    enum Msg {
        Save,
        Toggle(bool),
        Input(String),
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
    #[allow(dead_code)]
    #[derive(Clone)]
    enum Msg {
        Save,
        Toggle(bool),
        Input(String),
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
