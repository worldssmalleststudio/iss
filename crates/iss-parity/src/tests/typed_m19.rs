//! Dual-surface bit-identity verification (`iss::typed::*` == `tw!()`) for Milestone 19 (Pages 60-61).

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
fn typed_rust_builder_surface_is_bit_identical_to_tw_surface_m19() {
    // -------------------------------------------------------------------------
    // Page 60: Max-width, arbitrary breakpoints, ranges, & @container queries
    // -------------------------------------------------------------------------
    let p60_fixture = crate::harness::render_iced(&page_60_responsive_max_arbitrary_container());

    let vp520 = IssViewport::new(520.0);
    let vp800 = IssViewport::new(800.0);

    let vp_card_tw = |vp: &IssViewport, label: &'static str, badge: &'static str| -> ParityElement {
        col_tw(
            vec![
                text_tw(label, vp.tw(tw!("text-xs font-semibold text-zinc-200"))).into(),
                box_tw(
                    text_tw(badge, vp.tw(tw!("text-xs font-bold text-white"))),
                    vp.tw(tw!(
                        "px-2 py-0.5 rounded-md bg-zinc-700 max-sm:bg-amber-600 sm:max-lg:bg-emerald-600"
                    )),
                ),
            ],
            vp.tw(tw!(
                "w-full p-2.5 gap-1.5 rounded-xl bg-zinc-900 border border-zinc-800 \
                 min-[320px]:bg-slate-900 max-md:border-amber-500 max-[600px]:border-2 \
                 sm:max-lg:bg-emerald-950 sm:max-lg:border-emerald-500"
            )),
        )
    };
    let adaptive_tw = || -> ParityElement {
        flex_tw(
            vec![
                box_tw(
                    text_tw("A", tw!("text-xs font-bold text-white")),
                    tw!("w-full @min-[210px]:w-11 h-9 rounded-md bg-amber-600 @min-[210px]:bg-sky-600 items-center justify-center"),
                ),
                box_tw(
                    text_tw("Card", tw!("text-xs font-semibold text-zinc-100")),
                    tw!("w-full @min-[210px]:w-24 h-9 px-2 rounded-md bg-zinc-800 @3xs:bg-sky-900 items-center"),
                ),
                box_tw(
                    text_tw("OK", tw!("text-xs font-bold text-white")),
                    tw!("w-12 h-9 rounded-md bg-emerald-600 @max-[210px]:hidden items-center justify-center"),
                ),
            ],
            tw!("w-full flex-col @min-[210px]:flex-row gap-2 p-2 rounded-lg \
                 bg-zinc-900 @min-[210px]:bg-slate-900 border border-zinc-800 \
                 @3xs:border-sky-500 @max-3xs:border-amber-500"),
        )
    };
    let p60_tw: ParityElement = col_tw(
        vec![
            grid_tw(
                vec![
                    vp_card_tw(&vp520, "520px", "Narrow"),
                    vp_card_tw(&vp800, "800px", "Range"),
                ],
                tw!("w-full grid-cols-2 gap-2.5"),
            ),
            row_tw(
                vec![
                    col_tw(
                        vec![
                            text_tw("Narrow", tw!("text-xs font-semibold text-zinc-400")).into(),
                            adaptive_tw(),
                        ],
                        tw!("@container w-[168px] p-2 gap-1.5 bg-zinc-950 border border-zinc-800 rounded-xl"),
                    ),
                    col_tw(
                        vec![
                            text_tw("Wide /sidebar", tw!("text-xs font-semibold text-zinc-400")).into(),
                            adaptive_tw(),
                            grid_tw(
                                vec![
                                    box_tw(
                                        text_tw("Named 1", tw!("text-xs font-semibold text-white")),
                                        tw!("h-7 px-2 rounded-md bg-indigo-600 @min-[200px]/sidebar:bg-emerald-700 items-center"),
                                    ),
                                    box_tw(
                                        text_tw("Named 2", tw!("text-xs font-semibold text-white")),
                                        tw!("h-7 px-2 rounded-md bg-indigo-600 @min-[200px]/sidebar:bg-sky-700 items-center"),
                                    ),
                                ],
                                tw!("w-full grid-cols-1 @min-[200px]/sidebar:grid-cols-2 gap-1.5"),
                            ),
                        ],
                        tw!("@container/sidebar flex-1 p-2 gap-1.5 bg-zinc-950 border border-zinc-800 rounded-xl"),
                    ),
                ],
                tw!("w-full flex-1 gap-2.5 items-stretch"),
            ),
        ],
        tw!("w-full h-full p-3 gap-2.5 bg-zinc-950"),
    );

    let vp_card_typed = |vp: &IssViewport, label: &'static str, badge: &'static str| -> ParityElement {
        col_tw(
            vec![
                text_tw(
                    label,
                    vp.resolve(style().text_xs().font_semibold().text_color(palette::ZINC_200)),
                )
                .into(),
                box_tw(
                    text_tw(
                        badge,
                        vp.resolve(style().text_xs().font_bold().text_color(palette::WHITE)),
                    ),
                    vp.resolve(
                        style()
                            .px(2)
                            .py(0.5)
                            .rounded_md()
                            .bg(palette::ZINC_700)
                            .max_sm(|s| s.bg(palette::AMBER_600))
                            .sm(|s| s.max_lg(|s| s.bg(palette::EMERALD_600))),
                    ),
                ),
            ],
            vp.resolve(
                style()
                    .w_full()
                    .p(2.5)
                    .gap(1.5)
                    .rounded_xl()
                    .bg(palette::ZINC_900)
                    .border()
                    .border_color(palette::ZINC_800)
                    .min_w_bp(320.0, |s| s.bg(palette::SLATE_900))
                    .max_md(|s| s.border_color(palette::AMBER_500))
                    .max_w_bp(600.0, |s| s.border_2())
                    .sm(|s| {
                        s.max_lg(|s| s.bg(palette::EMERALD_950).border_color(palette::EMERALD_500))
                    }),
            ),
        )
    };
    let adaptive_typed = || -> ParityElement {
        flex_tw(
            vec![
                box_tw(
                    text_tw("A", style().text_xs().font_bold().text_color(palette::WHITE)),
                    style()
                        .w_full()
                        .cq_min_px(210.0, |s| s.w(11))
                        .h(9)
                        .rounded_md()
                        .bg(palette::AMBER_600)
                        .cq_min_px(210.0, |s| s.bg(palette::SKY_600))
                        .items_center()
                        .justify_center(),
                ),
                box_tw(
                    text_tw(
                        "Card",
                        style().text_xs().font_semibold().text_color(palette::ZINC_100),
                    ),
                    style()
                        .w_full()
                        .cq_min_px(210.0, |s| s.w(24))
                        .h(9)
                        .px(2)
                        .rounded_md()
                        .bg(palette::ZINC_800)
                        .cq_3xs(|s| s.bg(palette::SKY_900))
                        .items_center(),
                ),
                box_tw(
                    text_tw("OK", style().text_xs().font_bold().text_color(palette::WHITE)),
                    style()
                        .w(12)
                        .h(9)
                        .rounded_md()
                        .bg(palette::EMERALD_600)
                        .cq_max_px(210.0, |s| s.hidden())
                        .items_center()
                        .justify_center(),
                ),
            ],
            style()
                .w_full()
                .flex_col()
                .cq_min_px(210.0, |s| s.flex_row())
                .gap(2)
                .p(2)
                .rounded_lg()
                .bg(palette::ZINC_900)
                .cq_min_px(210.0, |s| s.bg(palette::SLATE_900))
                .border()
                .border_color(palette::ZINC_800)
                .cq_3xs(|s| s.border_color(palette::SKY_500))
                .cq_max_3xs(|s| s.border_color(palette::AMBER_500)),
        )
    };
    let p60_typed: ParityElement = col_tw(
        vec![
            grid_tw(
                vec![
                    vp_card_typed(&vp520, "520px", "Narrow"),
                    vp_card_typed(&vp800, "800px", "Range"),
                ],
                style().w_full().grid_cols(2).gap(2.5),
            ),
            row_tw(
                vec![
                    col_tw(
                        vec![
                            text_tw(
                                "Narrow",
                                style().text_xs().font_semibold().text_color(palette::ZINC_400),
                            )
                            .into(),
                            adaptive_typed(),
                        ],
                        style()
                            .container_query()
                            .w_px(168.0)
                            .p(2)
                            .gap(1.5)
                            .bg(palette::ZINC_950)
                            .border()
                            .border_color(palette::ZINC_800)
                            .rounded_xl(),
                    ),
                    col_tw(
                        vec![
                            text_tw(
                                "Wide /sidebar",
                                style().text_xs().font_semibold().text_color(palette::ZINC_400),
                            )
                            .into(),
                            adaptive_typed(),
                            grid_tw(
                                vec![
                                    box_tw(
                                        text_tw(
                                            "Named 1",
                                            style().text_xs().font_semibold().text_color(palette::WHITE),
                                        ),
                                        style()
                                            .h(7)
                                            .px(2)
                                            .rounded_md()
                                            .bg(palette::INDIGO_600)
                                            .cq_min_px_named(200.0, "sidebar", |s| {
                                                s.bg(palette::EMERALD_700)
                                            })
                                            .items_center(),
                                    ),
                                    box_tw(
                                        text_tw(
                                            "Named 2",
                                            style().text_xs().font_semibold().text_color(palette::WHITE),
                                        ),
                                        style()
                                            .h(7)
                                            .px(2)
                                            .rounded_md()
                                            .bg(palette::INDIGO_600)
                                            .cq_min_px_named(200.0, "sidebar", |s| {
                                                s.bg(palette::SKY_700)
                                            })
                                            .items_center(),
                                    ),
                                ],
                                style()
                                    .w_full()
                                    .grid_cols(1)
                                    .cq_min_px_named(200.0, "sidebar", |s| s.grid_cols(2))
                                    .gap(1.5),
                            ),
                        ],
                        style()
                            .container_named("sidebar")
                            .flex_1()
                            .p(2)
                            .gap(1.5)
                            .bg(palette::ZINC_950)
                            .border()
                            .border_color(palette::ZINC_800)
                            .rounded_xl(),
                    ),
                ],
                style().w_full().flex_1().gap(2.5).items_stretch(),
            ),
        ],
        style().w_full().h_full().p(3).gap(2.5).bg(palette::ZINC_950),
    );

    let p60_tw_img =
        crate::harness::render_iced_element(p60_tw);
    let p60_typed_img =
        crate::harness::render_iced_element(p60_typed);
    assert_rgba_bit_identical("page_60 tw! vs fixture", &p60_tw_img, &p60_fixture);
    assert_rgba_bit_identical("page_60 typed vs tw!", &p60_typed_img, &p60_tw_img);

    // -------------------------------------------------------------------------
    // Page 61: Scoped Dark Mode (Light Root -> Dark Panel -> Light Island)
    // -------------------------------------------------------------------------
    let p61_fixture = crate::harness::render_iced(&page_61_scoped_dark_mode());

    let themed_card_tw = |title: &'static str, pill: &'static str| -> ParityElement {
        row_tw(
            vec![
                text_tw(title, tw!("text-xs font-bold text-zinc-900 dark:text-zinc-100")).into(),
                box_tw(
                    text_tw(pill, tw!("text-xs font-semibold text-white")),
                    tw!("px-2.5 py-1 rounded-md bg-linear-to-r from-sky-500 to-indigo-500 \
                         dark:bg-linear-to-r dark:from-emerald-500 dark:to-teal-600"),
                ),
            ],
            tw!("relative w-full pl-4 pr-2.5 py-2 gap-2 items-center justify-between rounded-xl \
                 bg-white dark:bg-zinc-900 border border-zinc-300 dark:border-zinc-700 \
                 shadow-sm dark:shadow-lg overflow-hidden \
                 before:absolute before:inset-y-0 before:left-0 before:w-1.5 \
                 before:bg-sky-500 dark:before:bg-amber-400"),
        )
    };
    let p61_tw: ParityElement = col_tw(
        vec![
            text_tw("Light Root", tw!("text-xs font-semibold text-zinc-700")).into(),
            themed_card_tw("Root", "Light"),
            dark_scope(col_tw(
                vec![
                    text_tw(
                        "Dark Panel",
                        tw!("text-xs font-semibold text-zinc-700 dark:text-zinc-300"),
                    )
                    .into(),
                    themed_card_tw("Dark", "Dark"),
                    light_scope(col_tw(
                        vec![
                            text_tw(
                                "Light Island",
                                tw!("text-xs font-semibold text-zinc-600 dark:text-zinc-400"),
                            )
                            .into(),
                            themed_card_tw("Island", "Light"),
                        ],
                        tw!("w-full p-2 gap-1.5 rounded-lg bg-zinc-100 dark:bg-zinc-900 \
                             border border-zinc-300 dark:border-zinc-700"),
                    )),
                ],
                tw!("w-full flex-1 p-2.5 gap-2 rounded-xl bg-white dark:bg-zinc-950 \
                     border border-zinc-300 dark:border-zinc-800"),
            )),
        ],
        tw!("w-full h-full p-3 gap-2.5 bg-zinc-100"),
    );

    let themed_card_typed = |title: &'static str, pill: &'static str| -> ParityElement {
        row_tw(
            vec![
                text_tw(
                    title,
                    style()
                        .text_xs()
                        .font_bold()
                        .text_color(palette::ZINC_900)
                        .dark(|s| s.text_color(palette::ZINC_100)),
                )
                .into(),
                box_tw(
                    text_tw(
                        pill,
                        style().text_xs().font_semibold().text_color(palette::WHITE),
                    ),
                    style()
                        .px(2.5)
                        .py(1)
                        .rounded_md()
                        .bg_linear_to_r()
                        .from_color(palette::SKY_500)
                        .to_color(palette::INDIGO_500)
                        .dark(|s| {
                            s.bg_linear_to_r()
                                .from_color(palette::EMERALD_500)
                                .to_color(palette::TEAL_600)
                        }),
                ),
            ],
            style()
                .relative()
                .w_full()
                .pl(4)
                .pr(2.5)
                .py(2)
                .gap(2)
                .items_center()
                .justify_between()
                .rounded_xl()
                .bg(palette::WHITE)
                .dark(|s| s.bg(palette::ZINC_900))
                .border()
                .border_color(palette::ZINC_300)
                .dark(|s| s.border_color(palette::ZINC_700))
                .shadow_sm()
                .dark(|s| s.shadow_lg())
                .overflow_hidden()
                .before(|s| {
                    s.absolute()
                        .inset_y(0)
                        .left(0)
                        .w(1.5)
                        .bg(palette::SKY_500)
                })
                .dark(|s| s.before(|s| s.bg(palette::AMBER_400))),
        )
    };
    let p61_typed: ParityElement = col_tw(
        vec![
            text_tw(
                "Light Root",
                style().text_xs().font_semibold().text_color(palette::ZINC_700),
            )
            .into(),
            themed_card_typed("Root", "Light"),
            dark_scope(col_tw(
                vec![
                    text_tw(
                        "Dark Panel",
                        style()
                            .text_xs()
                            .font_semibold()
                            .text_color(palette::ZINC_700)
                            .dark(|s| s.text_color(palette::ZINC_300)),
                    )
                    .into(),
                    themed_card_typed("Dark", "Dark"),
                    light_scope(col_tw(
                        vec![
                            text_tw(
                                "Light Island",
                                style()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(palette::ZINC_600)
                                    .dark(|s| s.text_color(palette::ZINC_400)),
                            )
                            .into(),
                            themed_card_typed("Island", "Light"),
                        ],
                        style()
                            .w_full()
                            .p(2)
                            .gap(1.5)
                            .rounded_lg()
                            .bg(palette::ZINC_100)
                            .dark(|s| s.bg(palette::ZINC_900))
                            .border()
                            .border_color(palette::ZINC_300)
                            .dark(|s| s.border_color(palette::ZINC_700)),
                    )),
                ],
                style()
                    .w_full()
                    .flex_1()
                    .p(2.5)
                    .gap(2)
                    .rounded_xl()
                    .bg(palette::WHITE)
                    .dark(|s| s.bg(palette::ZINC_950))
                    .border()
                    .border_color(palette::ZINC_300)
                    .dark(|s| s.border_color(palette::ZINC_800)),
            )),
        ],
        style().w_full().h_full().p(3).gap(2.5).bg(palette::ZINC_100),
    );

    let p61_tw_img =
        crate::harness::render_iced_element(p61_tw);
    let p61_typed_img =
        crate::harness::render_iced_element(p61_typed);
    assert_rgba_bit_identical("page_61 tw! vs fixture", &p61_tw_img, &p61_fixture);
    assert_rgba_bit_identical("page_61 typed vs tw!", &p61_typed_img, &p61_tw_img);
}
