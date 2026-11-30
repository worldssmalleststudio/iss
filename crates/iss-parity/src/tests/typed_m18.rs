//! Dual-surface bit-identity verification (`iss::typed::*` == `tw!()`) for Milestone 18 (Pages 57-59).

use iced::widget::{text_input, Space};
use iss::tw;
use iss::typed::*;

use crate::fixtures::*;

fn assert_rgba_bit_identical(
    label: &str,
    a: &crate::harness::RgbaImage,
    b: &crate::harness::RgbaImage,
) {
    assert_eq!(a.width, b.width, "{label}: width mismatch");
    assert_eq!(a.height, b.height, "{label}: height mismatch");
    assert_eq!(
        a.data, b.data,
        "{label}: typed builder surface must be 100.00% bit-for-bit identical to tw!() surface"
    );
}

#[test]
fn typed_rust_builder_surface_is_bit_identical_to_tw_surface_m18() {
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

    // -------------------------------------------------------------------------
    // Page 57: Pseudo-elements (before/after, placeholder, marker, selection, first-line/letter)
    // -------------------------------------------------------------------------
    let p57_fixture = crate::harness::render_iced(&page_57_pseudo_elements());

    let p57_tw: ParityElement = grid_tw(
        vec![
            col_tw(
                vec![
                    text_tw("Before / After", tw!("text-xs font-semibold text-zinc-400")).into(),
                    box_tw(
                        text_tw("Accent Bar", tw!("text-xs font-semibold text-zinc-100")),
                        tw!("relative w-full pl-3.5 pr-2.5 py-1.5 bg-zinc-950 border border-zinc-800 rounded-lg overflow-hidden before:content-[''] before:absolute before:inset-y-0 before:left-0 before:w-1 before:bg-sky-500 before:rounded-l-lg"),
                    ),
                    box_tw(
                        text_tw("Featured", tw!("text-xs font-semibold text-white")),
                        tw!("w-full px-2.5 py-1.5 bg-zinc-950 border border-zinc-800 rounded-lg items-center gap-2 before:content-['+'] before:text-amber-400 before:text-xs before:font-bold after:content-['NEW'] after:text-xs after:font-bold after:text-emerald-400"),
                    ),
                ],
                tw!("w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl"),
            ),
            col_tw(
                vec![
                    text_tw("Placeholder", tw!("text-xs font-semibold text-zinc-400")).into(),
                    text_input("Search...", "")
                        .on_input(|_| ())
                        .tw_state(
                            tw!("w-full px-2.5 py-1.5 bg-zinc-950 border border-zinc-700 rounded-lg text-xs text-white placeholder:text-sky-400 selection:bg-fuchsia-500"),
                            IssNodeState::new().placeholder_shown(),
                        ),
                    text_input("Email...", "")
                        .on_input(|_| ())
                        .tw_state(
                            tw!("w-full px-2.5 py-1.5 bg-zinc-950 border border-zinc-700 rounded-lg text-xs text-white placeholder:text-amber-300"),
                            IssNodeState::new().placeholder_shown(),
                        ),
                ],
                tw!("w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl"),
            ),
            col_tw(
                vec![
                    text_tw("Markers", tw!("text-xs font-semibold text-zinc-400")).into(),
                    list_tw(
                        vec![
                            list_item_tw("Alpha", tw!("text-xs text-zinc-200")),
                            list_item_tw("Beta", tw!("text-xs text-zinc-200")),
                        ],
                        tw!("list-disc pl-5 gap-1 text-xs text-zinc-200 marker:text-sky-400"),
                    ),
                    list_tw(
                        vec![
                            list_item_tw("First", tw!("text-xs text-zinc-200")),
                            list_item_tw("Second", tw!("text-xs text-zinc-200")),
                        ],
                        tw!("list-decimal pl-5 gap-1 text-xs text-zinc-200 marker:text-emerald-400 marker:font-bold"),
                    ),
                ],
                tw!("w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl"),
            ),
            col_tw(
                vec![
                    text_tw("Drop Cap", tw!("text-xs font-semibold text-zinc-400")).into(),
                    text_tw(
                        "Editorial lead wraps around the drop cap cleanly.",
                        tw!("w-full text-xs leading-4 text-zinc-300 first-line:uppercase first-line:text-white first-letter:text-3xl first-letter:leading-none first-letter:font-bold first-letter:text-sky-400 first-letter:mr-2 first-letter:float-left"),
                    )
                    .into(),
                ],
                tw!("w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl"),
            ),
        ],
        tw!("w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch"),
    );

    let p57_typed: ParityElement = grid_tw(
        vec![
            col_tw(
                vec![
                    text_tw("Before / After", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                    box_tw(
                        text_tw("Accent Bar", style().text_xs().font_semibold().text_color(palette::ZINC_100)),
                        style()
                            .relative()
                            .w_full()
                            .pl(3.5)
                            .pr(2.5)
                            .py(1.5)
                            .bg(palette::ZINC_950)
                            .border()
                            .border_color(palette::ZINC_800)
                            .rounded_lg()
                            .overflow_hidden()
                            .before(|s| s.content("").absolute().inset_y(0).left(0).w(1).bg(palette::SKY_500).rounded_l_lg()),
                    ),
                    box_tw(
                        text_tw("Featured", style().text_xs().font_semibold().text_color(palette::WHITE)),
                        style()
                            .w_full()
                            .px(2.5)
                            .py(1.5)
                            .bg(palette::ZINC_950)
                            .border()
                            .border_color(palette::ZINC_800)
                            .rounded_lg()
                            .items_center()
                            .gap(2)
                            .before(|s| s.content("+").text_color(palette::AMBER_400).text_xs().font_bold())
                            .after(|s| s.content("NEW").text_xs().font_bold().text_color(palette::EMERALD_400)),
                    ),
                ],
                q_card(),
            ),
            col_tw(
                vec![
                    text_tw("Placeholder", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                    text_input("Search...", "")
                        .on_input(|_| ())
                        .tw_state(
                            style()
                                .w_full()
                                .px(2.5)
                                .py(1.5)
                                .bg(palette::ZINC_950)
                                .border()
                                .border_color(palette::ZINC_700)
                                .rounded_lg()
                                .text_xs()
                                .text_color(palette::WHITE)
                                .placeholder(|s| s.text_color(palette::SKY_400))
                                .selection(|s| s.bg(palette::FUCHSIA_500)),
                            IssNodeState::new().placeholder_shown(),
                        ),
                    text_input("Email...", "")
                        .on_input(|_| ())
                        .tw_state(
                            style()
                                .w_full()
                                .px(2.5)
                                .py(1.5)
                                .bg(palette::ZINC_950)
                                .border()
                                .border_color(palette::ZINC_700)
                                .rounded_lg()
                                .text_xs()
                                .text_color(palette::WHITE)
                                .placeholder(|s| s.text_color(palette::AMBER_300)),
                            IssNodeState::new().placeholder_shown(),
                        ),
                ],
                q_card(),
            ),
            col_tw(
                vec![
                    text_tw("Markers", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                    list_tw(
                        vec![
                            list_item_tw("Alpha", style().text_xs().text_color(palette::ZINC_200)),
                            list_item_tw("Beta", style().text_xs().text_color(palette::ZINC_200)),
                        ],
                        style()
                            .list_disc()
                            .pl(5)
                            .gap(1)
                            .text_xs()
                            .text_color(palette::ZINC_200)
                            .marker(|s| s.text_color(palette::SKY_400)),
                    ),
                    list_tw(
                        vec![
                            list_item_tw("First", style().text_xs().text_color(palette::ZINC_200)),
                            list_item_tw("Second", style().text_xs().text_color(palette::ZINC_200)),
                        ],
                        style()
                            .list_decimal()
                            .pl(5)
                            .gap(1)
                            .text_xs()
                            .text_color(palette::ZINC_200)
                            .marker(|s| s.text_color(palette::EMERALD_400).font_bold()),
                    ),
                ],
                style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
            ),
            col_tw(
                vec![
                    text_tw("Drop Cap", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                    text_tw(
                        "Editorial lead wraps around the drop cap cleanly.",
                        style()
                            .w_full()
                            .text_xs()
                            .leading(4)
                            .text_color(palette::ZINC_300)
                            .first_line(|s| s.uppercase().text_color(palette::WHITE))
                            .first_letter(|s| s.text_3xl().leading_none().font_bold().text_color(palette::SKY_400).mr(2).float_left()),
                    )
                    .into(),
                ],
                style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
            ),
        ],
        style().w_full().h_full().p(3).grid_cols(2).grid_rows(2).gap(2.5).bg(palette::ZINC_950).items_stretch(),
    );

    let p57_tw_img = crate::harness::render_iced_element(p57_tw);
    let p57_typed_img = crate::harness::render_iced_element(p57_typed);
    assert_rgba_bit_identical("page_57 tw! vs fixture", &p57_tw_img, &p57_fixture);
    assert_rgba_bit_identical("page_57 typed vs tw!", &p57_typed_img, &p57_tw_img);

    // -------------------------------------------------------------------------
    // Page 58: ARIA, Data attributes, group/peer combinators & form states
    // -------------------------------------------------------------------------
    let p58_fixture = crate::harness::render_iced(&page_58_aria_data_form_states());
    let q_tight = || {
        style()
            .w_full()
            .h_full()
            .p(2.5)
            .gap(1.5)
            .bg(palette::ZINC_900)
            .border()
            .border_color(palette::ZINC_800)
            .rounded_xl()
    };
    let pill_base = || {
        style()
            .w_full()
            .px(2.5)
            .py(1)
            .rounded_md()
            .bg(palette::ZINC_800)
            .border()
            .border_color(palette::ZINC_700)
    };

    let p58_typed: ParityElement = grid_tw(
        vec![
            col_tw(
                vec![
                    text_tw("ARIA", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                    box_tw_state(
                        text_tw("Expand", style().text_xs().font_semibold().text_color(palette::WHITE)),
                        pill_base().aria_expanded(|s| s.bg(palette::SKY_700).border_color(palette::SKY_400)),
                        IssNodeState::new().aria_expanded(),
                    ),
                    box_tw_state(
                        text_tw("Select", style().text_xs().font_semibold().text_color(palette::WHITE)),
                        pill_base().aria_selected(|s| s.bg(palette::EMERALD_700).border_color(palette::EMERALD_400)),
                        IssNodeState::new().aria_selected(),
                    ),
                    box_tw_state(
                        text_tw("Sort", style().text_xs().font_semibold().text_color(palette::WHITE)),
                        pill_base().aria("sort=ascending", |s| s.bg(palette::INDIGO_700).border_color(palette::INDIGO_400)),
                        IssNodeState::new().with_aria("sort", "ascending"),
                    ),
                ],
                q_tight(),
            ),
            col_tw(
                vec![
                    text_tw("Data", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                    box_tw_state(
                        text_tw("Active", style().text_xs().font_semibold().text_color(palette::WHITE)),
                        pill_base().data("active", |s| s.bg(palette::EMERALD_700).border_color(palette::EMERALD_400)),
                        IssNodeState::new().with_data_flag("active"),
                    ),
                    box_tw_state(
                        text_tw("Open", style().text_xs().font_semibold().text_color(palette::WHITE)),
                        pill_base().data("state=open", |s| s.bg(palette::SKY_700).border_color(palette::SKY_400)),
                        IssNodeState::new().with_data("state", "open"),
                    ),
                    box_tw_state(
                        text_tw("Large", style().text_xs().font_semibold().text_color(palette::WHITE)),
                        pill_base().data("size=\"lg\"", |s| s.bg(palette::AMBER_700).border_color(palette::AMBER_400)),
                        IssNodeState::new().with_data("size", "lg"),
                    ),
                ],
                q_tight(),
            ),
            col_tw(
                vec![
                    text_tw("Group", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                    row_tw_state(
                        vec![
                            text_tw("Menu", style().text_xs().font_semibold().text_color(palette::ZINC_400).group_aria("expanded=true", |s| s.text_color(palette::WHITE))).into(),
                            box_tw(
                                text_tw("OPEN", style().text_xs().font_bold().text_color(palette::WHITE)),
                                style().px(2).py(0.5).rounded_md().bg(palette::ZINC_800).group_data("active", |s| s.bg(palette::SKY_600)),
                            ),
                        ],
                        style().group().w_full().p(2).gap(2).items_center().justify_between().bg(palette::ZINC_950).border().border_color(palette::ZINC_800).rounded_lg(),
                        IssNodeState::new().with_data_flag("active").aria_expanded(),
                    ),
                    row_tw(
                        vec![
                            box_tw_state(Space::new(0, 0), style().peer().w(4).h(4).rounded_sm().bg(palette::ROSE_500), IssNodeState::new().with_data_flag("error").empty()),
                            box_tw(
                                text_tw("Error", style().text_xs().font_semibold().text_color(palette::WHITE)),
                                style().flex_1().px(2).py(1).rounded_md().bg(palette::ZINC_800).peer_data("error", |s| s.bg(palette::ROSE_700)),
                            ),
                        ],
                        style().w_full().gap(2).items_center(),
                    ),
                ],
                q_card(),
            ),
            col_tw(
                vec![
                    text_tw("Forms", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                    row_tw(
                        vec![
                            box_tw_state(
                                text_tw("Checked", style().text_xs().font_semibold().text_color(palette::WHITE)),
                                style().flex_1().px(2).py(1).rounded_md().bg(palette::ZINC_800).border().border_color(palette::ZINC_700).checked(|s| s.bg(palette::EMERALD_700).border_color(palette::EMERALD_400)),
                                IssNodeState::new().checked(),
                            ),
                            box_tw_state(
                                text_tw("Invalid", style().text_xs().font_semibold().text_color(palette::WHITE)),
                                style().flex_1().px(2).py(1).rounded_md().bg(palette::ZINC_800).border().border_color(palette::ZINC_700).invalid(|s| s.bg(palette::ROSE_900).border_color(palette::ROSE_500)),
                                IssNodeState::new().invalid(),
                            ),
                        ],
                        style().w_full().gap(1.5),
                    ),
                    row_tw(
                        vec![
                            box_tw_state(
                                text_tw("Req", style().text_xs().font_semibold().text_color(palette::WHITE)),
                                style().flex_1().px(2).py(1).rounded_md().bg(palette::ZINC_800).border().border_color(palette::ZINC_700).required(|s| s.border_color(palette::AMBER_400)).focus_within(|s| s.bg(palette::SKY_900)),
                                IssNodeState::new().required().focus_within(),
                            ),
                            box_tw_state(
                                text_tw("Open", style().text_xs().font_semibold().text_color(palette::WHITE)),
                                style().flex_1().px(2).py(1).rounded_md().bg(palette::ZINC_800).border().border_color(palette::ZINC_700).open(|s| s.bg(palette::INDIGO_800).border_color(palette::INDIGO_400)),
                                IssNodeState::new().open(),
                            ),
                        ],
                        style().w_full().gap(1.5),
                    ),
                    box_tw_state(
                        text_tw("Read-Only", style().text_xs().font_medium().text_color(palette::ZINC_300)),
                        style().w_full().px(2).py(1).rounded_md().bg(palette::ZINC_950).border().border_color(palette::ZINC_700).read_only(|s| s.bg(palette::ZINC_800).border_color(palette::ZINC_500)),
                        IssNodeState::new().read_only(),
                    ),
                ],
                q_tight(),
            ),
        ],
        style().w_full().h_full().p(3).grid_cols(2).grid_rows(2).gap(3).bg(palette::ZINC_950).items_stretch(),
    );

    let p58_typed_img = crate::harness::render_iced_element(p58_typed);
    assert_rgba_bit_identical("page_58 typed vs fixture", &p58_typed_img, &p58_fixture);

    // -------------------------------------------------------------------------
    // Page 59: RTL/LTR directionality, logical flipping & media preferences
    // -------------------------------------------------------------------------
    let p59_fixture = crate::harness::render_iced(&page_59_rtl_ltr_media_prefs());

    let logical_card_typed = |label: &'static str| -> ParityElement {
        col_tw(
            vec![
                text_tw(label, style().w_full().text_xs().font_semibold().text_color(palette::ZINC_400).text_start()).into(),
                box_tw(
                    text_tw("Start", style().w_full().text_xs().font_semibold().text_color(palette::WHITE).text_start()),
                    style().w_full().ps(6).pe(2).py(1.5).border_s_4().border_s_color(palette::SKY_500).rounded_s_lg().ltr(|s| s.bg(palette::ZINC_800)).rtl(|s| s.bg(palette::INDIGO_800)),
                ),
                row_tw(
                    vec![
                        box_tw(text_tw("1", style().text_xs().font_bold().text_color(palette::WHITE)), style().px(2).py(1).rounded_md().bg(palette::SKY_600)),
                        box_tw(text_tw("2", style().text_xs().font_bold().text_color(palette::WHITE)), style().px(2).py(1).rounded_md().bg(palette::EMERALD_600).ms(4)),
                        box_tw(text_tw("3", style().text_xs().font_bold().text_color(palette::WHITE)), style().px(2).py(1).rounded_md().bg(palette::AMBER_600)),
                    ],
                    style().w_full().flex_row().gap(1.5).items_center(),
                ),
                text_tw("End", style().w_full().text_xs().font_medium().text_color(palette::SKY_300).text_end()).into(),
            ],
            q_card(),
        )
    };

    let vp_port = IssViewport::with_size(360.0, 640.0)
        .with_reduced_motion(true)
        .with_contrast(IssContrast::More);
    let vp_land = IssViewport::with_size(640.0, 360.0).with_forced_colors(true);
    let anim_style = || style().w(6).h(6).rounded_md().bg(palette::SKY_500).animate_pulse().motion_reduce(|s| s.animate_none());
    let orient_badge = || style().px(2).py(1).rounded_md().bg(palette::ZINC_800).portrait(|s| s.bg(palette::VIOLET_700)).landscape(|s| s.bg(palette::EMERALD_700));

    let p59_typed: ParityElement = col_tw(
        vec![
            grid_tw(
                vec![
                    dir_ltr(logical_card_typed("LTR Flow")),
                    dir_rtl(logical_card_typed("RTL Flipped")),
                ],
                style().w_full().flex_1().grid_cols(2).gap(2.5).items_stretch(),
            ),
            grid_tw(
                vec![
                    col_tw(
                        vec![
                            text_tw("Motion + Contrast", style().text_xs().font_semibold().text_color(palette::WHITE)).into(),
                            row_tw(
                                vec![
                                    box_tw(Space::new(0, 0), vp_port.with_animation_time(1.0).resolve(anim_style())),
                                    box_tw(text_tw("Portrait", style().text_xs().font_bold().text_color(palette::WHITE)), vp_port.resolve(orient_badge())),
                                ],
                                style().w_full().gap(2).items_center(),
                            ),
                        ],
                        vp_port.resolve(style().w_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_700).contrast_more(|s| s.border_2().border_color(palette::WHITE)).rounded_xl()),
                    ),
                    col_tw(
                        vec![
                            text_tw("Forced Colors", style().text_xs().font_semibold().text_color(palette::WHITE)).into(),
                            row_tw(
                                vec![
                                    box_tw(Space::new(0, 0), vp_land.with_animation_time(1.0).resolve(anim_style())),
                                    box_tw(text_tw("Landscape", style().text_xs().font_bold().text_color(palette::WHITE)), vp_land.resolve(orient_badge())),
                                ],
                                style().w_full().gap(2).items_center(),
                            ),
                        ],
                        vp_land.resolve(style().w_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_700).forced_colors(|s| s.border_color(palette::SKY_400)).rounded_xl()),
                    ),
                ],
                style().w_full().grid_cols(2).gap(2.5).items_stretch(),
            ),
        ],
        style().w_full().h_full().p(3).gap(2.5).bg(palette::ZINC_950),
    );

    let p59_typed_img = crate::harness::render_iced_element(p59_typed);
    assert_rgba_bit_identical("page_59 typed vs fixture", &p59_typed_img, &p59_fixture);
}
