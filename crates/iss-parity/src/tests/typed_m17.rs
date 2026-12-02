//! Dual-surface bit-identity verification (`iss::typed::*` == `tw!()`) for Milestone 17 (Pages 54-56).

use iced::widget::{button, checkbox, container, text, text_input, Space};
use iss::tw;
use iss::typed::*;
use iss::{box_tw_state, col_tw_state, row_tw_state, IssNodeState, TwExt};

use crate::fixtures::*;

fn assert_rgba_bit_identical(label: &str, a: &crate::harness::RgbaImage, b: &crate::harness::RgbaImage) {
    assert_eq!(a.width, b.width, "{label}: width mismatch");
    assert_eq!(a.height, b.height, "{label}: height mismatch");
    assert_eq!(
        a.data, b.data,
        "{label}: typed builder surface must be 100.00% bit-for-bit identical to tw!() surface"
    );
}

#[test]
fn typed_rust_builder_surface_is_bit_identical_to_tw_surface_m17() {
    // -------------------------------------------------------------------------
    // Page 54: Structural, nth-*, not-*, direct-child *:*, and descendant **:*
    // -------------------------------------------------------------------------
    let p54_fixture = crate::harness::render_iced(&page_54_structural_nth_child_star());

    let p54_tw: ParityElement = grid_tw(
        vec![
            col_tw(
                vec![
                    text_tw("Striped List", tw!("text-xs font-semibold text-zinc-400")).into(),
                    col_tw(
                        vec![
                            box_tw(
                                text_tw("Alpha", tw!("text-xs font-medium text-zinc-100")),
                                tw!("w-full px-2.5 py-1 first:rounded-t-lg last:rounded-b-lg odd:bg-zinc-800 even:bg-zinc-950 not-last:border-b border-zinc-700 not-first:mt-2"),
                            ),
                            box_tw(
                                text_tw("Beta", tw!("text-xs font-medium text-zinc-100")),
                                tw!("w-full px-2.5 py-1 first:rounded-t-lg last:rounded-b-lg odd:bg-zinc-800 even:bg-zinc-950 not-last:border-b border-zinc-700 not-first:mt-2"),
                            ),
                            box_tw(
                                text_tw("Gamma", tw!("text-xs font-medium text-zinc-100")),
                                tw!("w-full px-2.5 py-1 first:rounded-t-lg last:rounded-b-lg odd:bg-zinc-800 even:bg-zinc-950 not-last:border-b border-zinc-700 not-first:mt-2"),
                            ),
                        ],
                        tw!("w-full"),
                    ),
                ],
                tw!("w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl"),
            ),
            col_tw(
                vec![
                    text_tw("Nth / Only / Empty", tw!("text-xs font-semibold text-zinc-400")).into(),
                    row_tw(
                        ["1", "2", "3", "4", "5"].into_iter().map(|lbl| {
                            box_tw(
                                text_tw(lbl, tw!("text-xs font-bold text-white")),
                                tw!("w-8 h-7 rounded-md bg-zinc-800 items-center justify-center nth-[3n+1]:bg-emerald-600 nth-2:bg-sky-600 nth-last-1:bg-rose-600"),
                            )
                        }),
                        tw!("w-full gap-1.5 items-center"),
                    ),
                    row_tw(
                        vec![
                            row_tw(
                                vec![box_tw(
                                    text_tw("Only", tw!("text-xs font-semibold text-white")),
                                    tw!("w-full px-2 py-1 rounded-md bg-zinc-800 only:bg-amber-600 items-center justify-center"),
                                )],
                                tw!("flex-1"),
                            ),
                            box_tw_state(
                                Space::new(),
                                tw!("w-12 h-6 rounded-md bg-zinc-800 empty:bg-violet-600"),
                                IssNodeState::new().empty(),
                            ),
                        ],
                        tw!("w-full gap-2 items-center"),
                    ),
                ],
                tw!("w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl"),
            ),
            col_tw(
                vec![
                    text_tw("Direct Children *:*", tw!("text-xs font-semibold text-zinc-400")).into(),
                    row_tw(
                        vec![
                            box_tw(text_tw("One", tw!("text-xs font-semibold text-zinc-100")), tw!("")),
                            box_tw(text_tw("Two", tw!("text-xs font-semibold text-white")), tw!("bg-sky-600")),
                            box_tw(text_tw("Three", tw!("text-xs font-semibold text-zinc-100")), tw!("")),
                        ],
                        tw!("w-full gap-1.5 items-center *:px-3 *:py-1.5 *:rounded-md *:bg-zinc-800"),
                    ),
                ],
                tw!("w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl"),
            ),
            col_tw(
                vec![
                    text_tw("Descendants **:*", tw!("text-xs font-semibold text-zinc-400")).into(),
                    col_tw(
                        vec![
                            box_tw(
                                text_tw("Inherited Sky", tw!("text-xs font-semibold")),
                                tw!("w-full px-2 py-1 bg-zinc-900 rounded-md"),
                            ),
                            box_tw(
                                text_tw("Local Override", tw!("text-xs font-semibold text-amber-300")),
                                tw!("w-full px-2 py-1 bg-zinc-900 rounded-md"),
                            ),
                        ],
                        tw!("w-full p-2 gap-1.5 bg-zinc-950 border border-zinc-800 rounded-lg **:text-sky-300"),
                    ),
                ],
                tw!("w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl"),
            ),
        ],
        tw!("w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch"),
    );

    let list_item_typed = || {
        style()
            .w_full()
            .px(2.5)
            .py(1)
            .first(|s| s.rounded_t_lg())
            .last(|s| s.rounded_b_lg())
            .odd(|s| s.bg(palette::ZINC_800))
            .even(|s| s.bg(palette::ZINC_950))
            .not_last(|s| s.border_b())
            .border_color(palette::ZINC_700)
            .not_first(|s| s.mt(2))
    };
    let nth_pill_typed = || {
        style()
            .w(8)
            .h(7)
            .rounded_md()
            .bg(palette::ZINC_800)
            .items_center()
            .justify_center()
            .nth_expr("3n+1", |s| s.bg(palette::EMERALD_600))
            .nth(2, |s| s.bg(palette::SKY_600))
            .nth_last(1, |s| s.bg(palette::ROSE_600))
    };
    let q_card = || {
        style()
            .w_full()
            .h_full()
            .p(2.5)
            .gap(2)
            .bg(palette::ZINC_900)
            .border()
            .border_color(palette::ZINC_800)
            .rounded_xl()
    };

    let p54_typed: ParityElement = grid_tw(
        vec![
            col_tw(
                vec![
                    text_tw("Striped List", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                    col_tw(
                        vec![
                            box_tw(text_tw("Alpha", style().text_xs().font_medium().text_color(palette::ZINC_100)), list_item_typed()),
                            box_tw(text_tw("Beta", style().text_xs().font_medium().text_color(palette::ZINC_100)), list_item_typed()),
                            box_tw(text_tw("Gamma", style().text_xs().font_medium().text_color(palette::ZINC_100)), list_item_typed()),
                        ],
                        style().w_full(),
                    ),
                ],
                style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
            ),
            col_tw(
                vec![
                    text_tw("Nth / Only / Empty", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                    row_tw(
                        ["1", "2", "3", "4", "5"].into_iter().map(|lbl| {
                            box_tw(
                                text_tw(lbl, style().text_xs().font_bold().text_color(palette::WHITE)),
                                nth_pill_typed(),
                            )
                        }),
                        style().w_full().gap(1.5).items_center(),
                    ),
                    row_tw(
                        vec![
                            row_tw(
                                vec![box_tw(
                                    text_tw("Only", style().text_xs().font_semibold().text_color(palette::WHITE)),
                                    style().w_full().px(2).py(1).rounded_md().bg(palette::ZINC_800).only(|s| s.bg(palette::AMBER_600)).items_center().justify_center(),
                                )],
                                style().flex_1(),
                            ),
                            box_tw_state(
                                Space::new(),
                                style().w(12).h(6).rounded_md().bg(palette::ZINC_800).empty(|s| s.bg(palette::VIOLET_600)),
                                IssNodeState::new().empty(),
                            ),
                        ],
                        style().w_full().gap(2).items_center(),
                    ),
                ],
                q_card(),
            ),
            col_tw(
                vec![
                    text_tw("Direct Children *:*", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                    row_tw(
                        vec![
                            box_tw(text_tw("One", style().text_xs().font_semibold().text_color(palette::ZINC_100)), style()),
                            box_tw(text_tw("Two", style().text_xs().font_semibold().text_color(palette::WHITE)), style().bg(palette::SKY_600)),
                            box_tw(text_tw("Three", style().text_xs().font_semibold().text_color(palette::ZINC_100)), style()),
                        ],
                        style().w_full().gap(1.5).items_center().children(|s| s.px(3).py(1.5).rounded_md().bg(palette::ZINC_800)),
                    ),
                ],
                q_card(),
            ),
            col_tw(
                vec![
                    text_tw("Descendants **:*", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                    col_tw(
                        vec![
                            box_tw(
                                text_tw("Inherited Sky", style().text_xs().font_semibold()),
                                style().w_full().px(2).py(1).bg(palette::ZINC_900).rounded_md(),
                            ),
                            box_tw(
                                text_tw("Local Override", style().text_xs().font_semibold().text_color(palette::AMBER_300)),
                                style().w_full().px(2).py(1).bg(palette::ZINC_900).rounded_md(),
                            ),
                        ],
                        style().w_full().p(2).gap(1.5).bg(palette::ZINC_950).border().border_color(palette::ZINC_800).rounded_lg().descendants(|s| s.text_color(palette::SKY_300)),
                    ),
                ],
                q_card(),
            ),
        ],
        style().w_full().h_full().p(3).grid_cols(2).grid_rows(2).gap(2.5).bg(palette::ZINC_950).items_stretch(),
    );

    let p54_tw_img = crate::harness::render_iced_element(p54_tw);
    let p54_typed_img = crate::harness::render_iced_element(p54_typed);
    assert_rgba_bit_identical("page_54 tw! vs fixture", &p54_tw_img, &p54_fixture);
    assert_rgba_bit_identical("page_54 typed vs tw!", &p54_typed_img, &p54_tw_img);

    // -------------------------------------------------------------------------
    // Page 55: Group / named group, peer / named peer, has-checked, in-focus
    // -------------------------------------------------------------------------
    let p55_fixture = crate::harness::render_iced(&page_55_group_peer_relational());
    let hovered = IssNodeState::new().hovered();
    let checked = IssNodeState::new().checked();
    let invalid = IssNodeState::new().invalid();
    let focused = IssNodeState::new().focused();

    let p55_typed: ParityElement = grid_tw(
        vec![
            col_tw(
                vec![
                    text_tw("Group", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                    row_tw_state(
                        vec![
                            text_tw("Hover", style().text_xs().font_semibold().text_color(palette::ZINC_400).group_hover(|s| s.text_color(palette::WHITE))).into(),
                            box_tw(
                                text_tw("ON", style().text_xs().font_bold().text_color(palette::WHITE)),
                                style().px(2).py(0.5).rounded_md().bg(palette::ZINC_800).group_hover(|s| s.bg(palette::SKY_600)),
                            ),
                        ],
                        style().group().w_full().p(2).gap(2).items_center().justify_between().bg(palette::ZINC_950).border().border_color(palette::ZINC_800).rounded_lg(),
                        hovered.clone(),
                    ),
                    row_tw(
                        vec![
                            text_tw("Idle", style().text_xs().font_semibold().text_color(palette::ZINC_400).group_hover(|s| s.text_color(palette::WHITE))).into(),
                            box_tw(
                                text_tw("OFF", style().text_xs().font_bold().text_color(palette::ZINC_300)),
                                style().px(2).py(0.5).rounded_md().bg(palette::ZINC_800).group_hover(|s| s.bg(palette::SKY_600)),
                            ),
                        ],
                        style().group().w_full().p(2).gap(2).items_center().justify_between().bg(palette::ZINC_950).border().border_color(palette::ZINC_800).rounded_lg(),
                    ),
                ],
                q_card(),
            ),
            col_tw_state(
                vec![
                    text_tw("Named Group", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                    row_tw(
                        vec![
                            text_tw("Outer", style().text_xs().font_medium().text_color(palette::ZINC_200)).into(),
                            box_tw(
                                box_tw(Space::new(), style().w(0).h(0)),
                                style().w(8).h(4).rounded_sm().bg(palette::ZINC_700).group_hover_named("card", |s| s.bg(palette::EMERALD_500)),
                            ),
                        ],
                        style().group_named("card").w_full().p(2).gap(2).items_center().justify_between().bg(palette::ZINC_950).border().border_color(palette::ZINC_800).group_hover_named("outer", |s| s.border_color(palette::AMBER_400)).rounded_lg(),
                    ),
                    row_tw_state(
                        vec![
                            text_tw("Card", style().text_xs().font_medium().text_color(palette::ZINC_200)).into(),
                            box_tw(
                                box_tw(Space::new(), style().w(0).h(0)),
                                style().w(8).h(4).rounded_sm().bg(palette::ZINC_700).group_hover_named("card", |s| s.bg(palette::EMERALD_500)),
                            ),
                        ],
                        style().group_named("card").w_full().p(2).gap(2).items_center().justify_between().bg(palette::ZINC_950).border().border_color(palette::ZINC_800).group_hover_named("outer", |s| s.border_color(palette::AMBER_400)).rounded_lg(),
                        hovered.clone(),
                    ),
                ],
                q_card().group_named("outer"),
                hovered,
            ),
            col_tw(
                vec![
                    text_tw("Peer", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                    row_tw(
                        vec![
                            box_tw_state(Space::new(), style().peer().w(4).h(4).rounded_sm().bg(palette::EMERALD_500), checked.clone().empty()),
                            box_tw(text_tw("Checked", style().text_xs().font_semibold().text_color(palette::WHITE)), style().flex_1().px(2).py(1).rounded_md().bg(palette::ZINC_800).peer_checked(|s| s.bg(palette::EMERALD_700))),
                        ],
                        style().w_full().gap(2).items_center(),
                    ),
                    row_tw(
                        vec![
                            box_tw_state(Space::new(), style().peer().w(4).h(4).rounded_sm().bg(palette::ROSE_500), invalid.empty()),
                            box_tw(text_tw("Invalid", style().text_xs().font_semibold().text_color(palette::WHITE)), style().flex_1().px(2).py(1).rounded_md().bg(palette::ZINC_800).peer_invalid(|s| s.bg(palette::ROSE_700))),
                        ],
                        style().w_full().gap(2).items_center(),
                    ),
                    row_tw(
                        vec![
                            box_tw_state(Space::new(), style().peer_named("toggle").w(4).h(4).rounded_full().bg(palette::SKY_500), checked.clone().empty()),
                            box_tw(text_tw("Toggle", style().text_xs().font_semibold().text_color(palette::WHITE)), style().flex_1().px(2).py(1).rounded_md().bg(palette::ZINC_800).peer_checked_named("toggle", |s| s.bg(palette::SKY_700))),
                        ],
                        style().w_full().gap(2).items_center(),
                    ),
                ],
                q_card(),
            ),
            col_tw(
                vec![
                    text_tw("Has / In", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                    row_tw(
                        vec![
                            box_tw_state(Space::new(), style().w(4).h(4).rounded_sm().bg(palette::SKY_500), checked.empty()),
                            text_tw("Has", style().text_xs().font_semibold().text_color(palette::SKY_200)).into(),
                        ],
                        style().w_full().p(2).gap(2).items_center().rounded_lg().border().border_color(palette::ZINC_700).bg(palette::ZINC_950).has_checked(|s| s.border_color(palette::SKY_400).bg(palette::SKY_950)),
                    ),
                    row_tw_state(
                        vec![
                            text_tw("Focus", style().text_xs().font_medium().text_color(palette::ZINC_300)).into(),
                            box_tw(
                                text_tw("IN", style().text_xs().font_bold().text_color(palette::WHITE)),
                                style().px(2).py(0.5).rounded_md().bg(palette::ZINC_800).in_focus(|s| s.bg(palette::INDIGO_600)),
                            ),
                        ],
                        style().w_full().p(2).gap(2).items_center().justify_between().bg(palette::ZINC_950).border().border_color(palette::ZINC_800).rounded_lg(),
                        focused,
                    ),
                ],
                q_card(),
            ),
        ],
        style().w_full().h_full().p(3).grid_cols(2).grid_rows(2).gap(2.5).bg(palette::ZINC_950).items_stretch(),
    );
    let p55_typed_img = crate::harness::render_iced_element(p55_typed);
    assert_rgba_bit_identical("page_55 typed vs fixture", &p55_typed_img, &p55_fixture);

    // -------------------------------------------------------------------------
    // Page 56: Native Iced .tw(...) ergonomics (`tw!()` vs typed `IssStyle`)
    // -------------------------------------------------------------------------
    let p56_fixture = crate::harness::render_iced(&page_56_native_tw_ergonomics());

    let p56_tw: ParityElement = col_tw(
        vec![
            container(row_tw(
                vec![
                    col_tw(
                        vec![
                            text("Native .tw() Panel").tw(tw!("text-base font-bold text-white")),
                            text("Direct Iced 0.13 widget styling").tw(tw!("text-xs font-medium text-zinc-400")),
                        ],
                        tw!("gap-0.5"),
                    ),
                    container(text("READY").tw(tw!("text-xs font-bold text-emerald-300")))
                        .tw(tw!("px-2.5 py-1 bg-emerald-500/20 border border-emerald-500/40 rounded-full")),
                ],
                tw!("w-full items-center justify-between"),
            ))
            .tw(tw!("w-full p-3 bg-zinc-900 border border-zinc-800 rounded-xl")),
            container(col_tw(
                vec![
                    text_input("Workspace name", "iss-engine")
                        .on_input(|_| ())
                        .tw(tw!("w-full px-3 py-1.5 bg-zinc-950 border border-zinc-700 rounded-lg text-xs text-zinc-100")),
                    row_tw(
                        vec![
                            checkbox(true).label("Zero-copy fast path")
                                .on_toggle(|_| ())
                                .tw(tw!("accent-sky-500 border-zinc-600 rounded-sm text-xs text-zinc-200 gap-2 scheme-dark")),
                            checkbox(false).label("Debug borders")
                                .on_toggle(|_| ())
                                .tw(tw!("accent-emerald-500 border-zinc-600 rounded-sm text-xs text-zinc-400 gap-2 scheme-dark")),
                        ],
                        tw!("w-full gap-4 items-center"),
                    ),
                ],
                tw!("w-full gap-2.5"),
            ))
            .tw(tw!("w-full p-3 bg-zinc-900 border border-zinc-800 rounded-xl")),
            row_tw(
                vec![
                    button(text("Cancel").tw(tw!("text-xs font-semibold text-zinc-200")))
                        .on_press(())
                        .tw(tw!("px-3.5 py-2 bg-zinc-800 hover:bg-zinc-700 border border-zinc-700 rounded-lg text-zinc-200")),
                    button(text("Save Changes").tw(tw!("text-xs font-semibold text-white")))
                        .on_press(())
                        .tw(tw!("px-4 py-2 bg-sky-500 hover:bg-sky-400 active:bg-sky-600 rounded-lg text-white")),
                ],
                tw!("w-full gap-2.5 items-center justify-end"),
            ),
        ],
        tw!("w-full h-full p-3 gap-2.5 bg-zinc-950"),
    );

    let p56_typed: ParityElement = col_tw(
        vec![
            container(row_tw(
                vec![
                    col_tw(
                        vec![
                            text("Native .tw() Panel").tw(style().text_base().font_bold().text_color(palette::WHITE)),
                            text("Direct Iced 0.13 widget styling").tw(style().text_xs().font_medium().text_color(palette::ZINC_400)),
                        ],
                        style().gap(0.5),
                    ),
                    container(text("READY").tw(style().text_xs().font_bold().text_color(palette::EMERALD_300)))
                        .tw(style().px(2.5).py(1).bg(palette::EMERALD_500.with_opacity(0.2)).border().border_color(palette::EMERALD_500.with_opacity(0.4)).rounded_full()),
                ],
                style().w_full().items_center().justify_between(),
            ))
            .tw(style().w_full().p(3).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl()),
            container(col_tw(
                vec![
                    text_input("Workspace name", "iss-engine")
                        .on_input(|_| ())
                        .tw(style().w_full().px(3).py(1.5).bg(palette::ZINC_950).border().border_color(palette::ZINC_700).rounded_lg().text_xs().text_color(palette::ZINC_100)),
                    row_tw(
                        vec![
                            checkbox(true).label("Zero-copy fast path")
                                .on_toggle(|_| ())
                                .tw(style().accent(palette::SKY_500).border_color(palette::ZINC_600).rounded_sm().text_xs().text_color(palette::ZINC_200).gap(2).scheme_dark()),
                            checkbox(false).label("Debug borders")
                                .on_toggle(|_| ())
                                .tw(style().accent(palette::EMERALD_500).border_color(palette::ZINC_600).rounded_sm().text_xs().text_color(palette::ZINC_400).gap(2).scheme_dark()),
                        ],
                        style().w_full().gap(4).items_center(),
                    ),
                ],
                style().w_full().gap(2.5),
            ))
            .tw(style().w_full().p(3).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl()),
            row_tw(
                vec![
                    button(text("Cancel").tw(style().text_xs().font_semibold().text_color(palette::ZINC_200)))
                        .on_press(())
                        .tw(style().px(3.5).py(2).bg(palette::ZINC_800).hover(|s| s.bg(palette::ZINC_700)).border().border_color(palette::ZINC_700).rounded_lg().text_color(palette::ZINC_200)),
                    button(text("Save Changes").tw(style().text_xs().font_semibold().text_color(palette::WHITE)))
                        .on_press(())
                        .tw(style().px(4).py(2).bg(palette::SKY_500).hover(|s| s.bg(palette::SKY_400)).active(|s| s.bg(palette::SKY_600)).rounded_lg().text_color(palette::WHITE)),
                ],
                style().w_full().gap(2.5).items_center().justify_end(),
            ),
        ],
        style().w_full().h_full().p(3).gap(2.5).bg(palette::ZINC_950),
    );

    let p56_tw_img = crate::harness::render_iced_element(p56_tw);
    let p56_typed_img = crate::harness::render_iced_element(p56_typed);
    assert_rgba_bit_identical("page_56 tw! vs fixture", &p56_tw_img, &p56_fixture);
    assert_rgba_bit_identical("page_56 typed vs tw!", &p56_typed_img, &p56_tw_img);
}

#[test]
fn native_tw_ergonomics_is_bit_identical_to_wrapper_helpers() {
    let vp = iss::IssViewport::with_theme(800.0, true);

    // 1. Native `button(...).tw(...)` vs `button_tw(...)`
    let native_btn: ParityElement = col_tw(
        vec![
            button(text("Unlock Vault").tw(tw!("text-sm font-semibold text-white")))
                .on_press(())
                .tw(tw!("px-4 py-2 bg-sky-500 hover:bg-sky-400 active:bg-sky-600 rounded-lg")),
            button(text("Responsive").tw(vp.tw(tw!("text-xs font-medium text-zinc-900 dark:text-white"))))
                .on_press(())
                .tw(vp.tw(tw!("px-3 py-1.5 bg-zinc-200 dark:bg-zinc-800 md:px-5 border border-zinc-700 rounded-lg"))),
        ],
        tw!("w-full h-full p-4 gap-3 bg-zinc-950"),
    );
    let helper_btn: ParityElement = col_tw(
        vec![
            button_tw(
                text_tw("Unlock Vault", tw!("text-sm font-semibold text-white")),
                tw!("px-4 py-2 bg-sky-500 hover:bg-sky-400 active:bg-sky-600 rounded-lg"),
            )
            .on_press(())
            .into(),
            button_tw(
                text_tw("Responsive", vp.tw(tw!("text-xs font-medium text-zinc-900 dark:text-white"))),
                vp.tw(tw!("px-3 py-1.5 bg-zinc-200 dark:bg-zinc-800 md:px-5 border border-zinc-700 rounded-lg")),
            )
            .on_press(())
            .into(),
        ],
        tw!("w-full h-full p-4 gap-3 bg-zinc-950"),
    );
    assert_rgba_bit_identical(
        "native button().tw() + text().tw() vs button_tw + text_tw",
        &crate::harness::render_iced_element(native_btn),
        &crate::harness::render_iced_element(helper_btn),
    );

    // 2. Native `container(...).tw(...)`, `Element::tw(...)`, `text_input(...).tw(...)`, `checkbox(...).tw(...)`
    let raw_el: ParityElement = text("Element .tw()").tw(tw!("text-xs font-semibold text-amber-300"));
    let native_misc: ParityElement = col_tw(
        vec![
            container(text("Container .tw()").tw(tw!("text-xs text-white")))
                .tw(tw!("w-full p-3 bg-zinc-900 border border-zinc-800 rounded-xl")),
            raw_el.tw(tw!("px-2.5 py-1 bg-zinc-900 border border-zinc-700 rounded-md")),
            text_input("Search", "tailwind-v4")
                .on_input(|_| ())
                .tw(tw!("w-full px-3 py-1.5 bg-zinc-950 border border-zinc-700 rounded-lg text-xs text-white")),
            checkbox(true).label("Enabled")
                .on_toggle(|_| ())
                .tw(tw!("accent-sky-500 border-zinc-600 rounded-sm text-xs text-zinc-200 gap-2 scheme-dark")),
        ],
        tw!("w-full h-full p-4 gap-3 bg-zinc-950"),
    );
    let helper_misc: ParityElement = col_tw(
        vec![
            box_tw(
                text_tw("Container .tw()", tw!("text-xs text-white")),
                tw!("w-full p-3 bg-zinc-900 border border-zinc-800 rounded-xl"),
            ),
            box_tw(
                text_tw("Element .tw()", tw!("text-xs font-semibold text-amber-300")),
                tw!("px-2.5 py-1 bg-zinc-900 border border-zinc-700 rounded-md"),
            ),
            input_tw(
                "Search",
                "tailwind-v4",
                tw!("w-full px-3 py-1.5 bg-zinc-950 border border-zinc-700 rounded-lg text-xs text-white"),
            )
            .on_input(|_| ())
            .into(),
            checkbox(true).label("Enabled")
                .on_toggle(|_| ())
                .tw(style()
                    .accent(palette::SKY_500)
                    .border_color(palette::ZINC_600)
                    .rounded_sm()
                    .text_xs()
                    .text_color(palette::ZINC_200)
                    .gap(2)
                    .scheme_dark()),
        ],
        tw!("w-full h-full p-4 gap-3 bg-zinc-950"),
    );
    assert_rgba_bit_identical(
        "native container/Element/text_input/checkbox .tw() vs box_tw/input_tw/typed",
        &crate::harness::render_iced_element(native_misc),
        &crate::harness::render_iced_element(helper_misc),
    );
}
