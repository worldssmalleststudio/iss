//! Dual-surface bit-identity tests for M4 (Pages 16-19).

use crate::fixtures::*;

    #[inline(never)]
    pub(super) fn assert_typed_matches_tw_page_16() {
        use iced::widget::Space;
        use iss::typed::*;

        // Page 16: aspect-ratio
        let tw_16 = crate::harness::render_iced(&page_16_aspect_ratio());
        let typed_16: crate::fixtures::ParityElement = col_tw(
            [
                row_tw(
                    [
                        box_tw(
                            Space::new(0, 0),
                            style()
                                .w(24)
                                .aspect_square()
                                .bg(palette::SKY_500)
                                .border_2()
                                .border_color(palette::SKY_300)
                                .rounded_xl()
                                .overflow_hidden(),
                        ),
                        box_tw(
                            Space::new(0, 0),
                            style()
                                .w(40)
                                .aspect_video()
                                .bg(IssColor::hex(0xF5E027))
                                .border_2()
                                .border_color(palette::AMBER_200)
                                .rounded_xl(),
                        ),
                        box_tw(
                            Space::new(0, 0),
                            style()
                                .w(32)
                                .aspect_ratio(4, 3)
                                .bg(palette::EMERALD_500)
                                .border_2()
                                .border_color(palette::EMERALD_300)
                                .rounded_xl(),
                        ),
                    ],
                    style().w_full().gap(3).items_start(),
                ),
                row_tw(
                    [
                        box_tw(
                            Space::new(0, 0),
                            style()
                                .h(20)
                                .aspect_ratio(3, 2)
                                .bg(palette::VIOLET_500)
                                .border_2()
                                .border_color(palette::VIOLET_300)
                                .rounded_xl(),
                        ),
                        box_tw(
                            text_tw(
                                "aspect-auto",
                                style().text_xs().font_mono().text_color(palette::ZINC_200),
                            ),
                            style()
                                .w(28)
                                .aspect_auto()
                                .p(3)
                                .bg(palette::ZINC_800)
                                .border()
                                .border_color(palette::ZINC_700)
                                .rounded_xl(),
                        ),
                        box_tw(
                            Space::new(0, 0),
                            style()
                                .w_px(168)
                                .aspect_ratio(21, 9)
                                .bg(palette::ROSE_500)
                                .border_2()
                                .border_color(palette::ROSE_300)
                                .rounded_xl(),
                        ),
                    ],
                    style().w_full().gap(3).items_start(),
                ),
                grid_tw(
                    [
                        box_tw(
                            Space::new(0, 0),
                            style()
                                .w_full()
                                .aspect_video()
                                .bg(palette::INDIGO_500)
                                .border()
                                .border_color(palette::INDIGO_300)
                                .rounded_xl()
                                .overflow_hidden(),
                        ),
                        box_tw(
                            Space::new(0, 0),
                            style()
                                .w_full()
                                .aspect_video()
                                .bg(palette::TEAL_500)
                                .border()
                                .border_color(palette::TEAL_300)
                                .rounded_xl()
                                .overflow_hidden(),
                        ),
                        box_tw(
                            Space::new(0, 0),
                            style()
                                .w_full()
                                .aspect_video()
                                .bg(palette::AMBER_500)
                                .border()
                                .border_color(palette::AMBER_300)
                                .rounded_xl()
                                .overflow_hidden(),
                        ),
                    ],
                    style().w_full().grid_cols(3).gap(2),
                ),
            ],
            style().w_full().h_full().p(4).gap(3).bg(palette::ZINC_950),
        );
        assert_eq!(
            tw_16.data,
            crate::harness::render_iced_element(typed_16).data,
            "Typed Rust builder surface must be 100% bit-identical to tw!() on page_16_aspect_ratio"
        );
    }

    #[inline(never)]
    pub(super) fn assert_typed_matches_tw_page_17() {
        use iced::widget::Space;
        use iss::typed::*;

        // Page 17: columns
        let tw_17 = crate::harness::render_iced(&page_17_columns());
        let typed_17: crate::fixtures::ParityElement = col_tw(
            [
                columns_tw(
                    [
                        box_tw(
                            Space::new(0, 0),
                            style()
                                .w_full()
                                .aspect_video()
                                .mb(2.5)
                                .bg(palette::SKY_500)
                                .border()
                                .border_color(palette::SKY_300)
                                .rounded_xl()
                                .break_inside_avoid(),
                        ),
                        box_tw(
                            Space::new(0, 0),
                            style()
                                .w_full()
                                .h(16)
                                .mb(2.5)
                                .bg(palette::ZINC_800)
                                .border()
                                .border_color(palette::ZINC_700)
                                .rounded_xl()
                                .break_inside_avoid(),
                        ),
                        box_tw(
                            Space::new(0, 0),
                            style()
                                .w_full()
                                .h(14)
                                .mb(2.5)
                                .bg(IssColor::hex(0xF5E027))
                                .rounded_xl()
                                .break_inside_avoid(),
                        ),
                        box_tw(
                            Space::new(0, 0),
                            style()
                                .w_full()
                                .aspect_ratio(16, 10)
                                .mb(2.5)
                                .bg(palette::EMERALD_500)
                                .border()
                                .border_color(palette::EMERALD_300)
                                .rounded_xl()
                                .break_inside_avoid(),
                        ),
                        box_tw(
                            Space::new(0, 0),
                            style()
                                .w_full()
                                .h(24)
                                .mb(2.5)
                                .bg(palette::VIOLET_500)
                                .border()
                                .border_color(palette::VIOLET_300)
                                .rounded_xl()
                                .break_inside_avoid(),
                        ),
                        box_tw(
                            Space::new(0, 0),
                            style()
                                .w_full()
                                .h(12)
                                .mb(2.5)
                                .bg(palette::ROSE_500)
                                .border()
                                .border_color(palette::ROSE_300)
                                .rounded_xl()
                                .break_inside_avoid(),
                        ),
                    ],
                    style().w_full().columns(3).gap(3),
                ),
                box_tw(
                    Space::new(0, 0),
                    style().w_full().h_px(1).bg(palette::ZINC_800),
                ),
                columns_tw(
                    [
                        box_tw(
                            Space::new(0, 0),
                            style()
                                .w_full()
                                .h(10)
                                .mb(2)
                                .bg(palette::INDIGO_500)
                                .rounded_lg()
                                .break_inside_avoid(),
                        ),
                        box_tw(
                            Space::new(0, 0),
                            style()
                                .w_full()
                                .h(12)
                                .mb(2)
                                .bg(palette::CYAN_500)
                                .rounded_lg()
                                .break_inside_avoid(),
                        ),
                        box_tw(
                            Space::new(0, 0),
                            style()
                                .w_full()
                                .h(12)
                                .mb(2)
                                .bg(palette::AMBER_400)
                                .rounded_lg()
                                .break_inside_avoid(),
                        ),
                        box_tw(
                            Space::new(0, 0),
                            style()
                                .w_full()
                                .h(10)
                                .mb(2)
                                .bg(palette::TEAL_500)
                                .rounded_lg()
                                .break_inside_avoid(),
                        ),
                        box_tw(
                            Space::new(0, 0),
                            style()
                                .w_full()
                                .h(10)
                                .mb(2)
                                .bg(palette::FUCHSIA_500)
                                .rounded_lg()
                                .break_inside_avoid(),
                        ),
                        box_tw(
                            Space::new(0, 0),
                            style()
                                .w_full()
                                .h(12)
                                .mb(2)
                                .bg(palette::LIME_500)
                                .rounded_lg()
                                .break_inside_avoid(),
                        ),
                    ],
                    style().w_full().columns_width(140).gap(2),
                ),
            ],
            style().w_full().h_full().p(3).gap(3).bg(palette::ZINC_950),
        );
        assert_eq!(
            tw_17.data,
            crate::harness::render_iced_element(typed_17).data,
            "Typed Rust builder surface must be 100% bit-identical to tw!() on page_17_columns"
        );
    }

    #[inline(never)]
    pub(super) fn assert_typed_matches_tw_page_18() {
        use iced::widget::Space;
        use iss::typed::*;

        // Page 18: column breaks
        let tw_18 = crate::harness::render_iced(&page_18_column_breaks());
        let typed_18: crate::fixtures::ParityElement = col_tw(
            [columns_tw(
                [
                    col_tw(
                        [
                            text_tw(
                                "Col 1 Stop",
                                style().text_xs().font_bold().text_color(palette::SKY_300),
                            )
                            .into(),
                            text_tw(
                                "break-after",
                                style().text_xs().font_mono().text_color(palette::ZINC_300),
                            )
                            .into(),
                            box_tw(
                                Space::new(0, 0),
                                style().w_full().h(8).bg(palette::SKY_500).rounded_lg(),
                            ),
                        ],
                        style()
                            .w_full()
                            .p(2.5)
                            .mb(2.5)
                            .gap(1)
                            .bg(palette::SKY_500.alpha(20))
                            .border()
                            .border_color(palette::SKY_400.alpha(50))
                            .rounded_xl()
                            .break_inside_avoid_column()
                            .break_after_column(),
                    ),
                    col_tw(
                        [
                            text_tw(
                                "Auth Keys",
                                style().text_xs().font_bold().text_color(palette::WHITE),
                            )
                            .into(),
                            box_tw(
                                Space::new(0, 0),
                                style().w_full().h(6).bg(palette::ZINC_800).rounded_md(),
                            ),
                            box_tw(
                                Space::new(0, 0),
                                style().w_full().h(6).bg(palette::ZINC_800).rounded_md(),
                            ),
                        ],
                        style()
                            .w_full()
                            .p(2.5)
                            .mb(2.5)
                            .gap(1.5)
                            .bg(palette::ZINC_900)
                            .border()
                            .border_color(palette::ZINC_800)
                            .rounded_xl()
                            .break_inside_avoid_column(),
                    ),
                    col_tw(
                        [
                            text_tw(
                                "Audit Log",
                                style().text_xs().font_bold().text_color(palette::WHITE),
                            )
                            .into(),
                            box_tw(
                                Space::new(0, 0),
                                style()
                                    .w_full()
                                    .h(6)
                                    .bg(palette::EMERALD_500.alpha(40))
                                    .rounded_md(),
                            ),
                            box_tw(
                                Space::new(0, 0),
                                style().w_full().h(6).bg(palette::ZINC_800).rounded_md(),
                            ),
                        ],
                        style()
                            .w_full()
                            .p(2.5)
                            .mb(2.5)
                            .gap(1.5)
                            .bg(palette::ZINC_900)
                            .border()
                            .border_color(palette::ZINC_800)
                            .rounded_xl()
                            .break_inside_avoid_column(),
                    ),
                    col_tw(
                        [
                            text_tw(
                                "Col 3 Start",
                                style()
                                    .text_xs()
                                    .font_bold()
                                    .text_color(IssColor::hex(0x141416)),
                            )
                            .into(),
                            text_tw(
                                "break-before",
                                style()
                                    .text_xs()
                                    .font_mono()
                                    .text_color(IssColor::hex(0x141416)),
                            )
                            .into(),
                        ],
                        style()
                            .w_full()
                            .p(2.5)
                            .mb(2.5)
                            .gap(0.5)
                            .bg(IssColor::hex(0xF5E027))
                            .rounded_xl()
                            .break_before_column()
                            .break_inside_avoid_column(),
                    ),
                    col_tw(
                        [
                            text_tw(
                                "Intact Block",
                                style()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(palette::EMERALD_300),
                            )
                            .into(),
                            box_tw(
                                Space::new(0, 0),
                                style()
                                    .w_full()
                                    .h(10)
                                    .bg(palette::EMERALD_500.alpha(30))
                                    .rounded_lg(),
                            ),
                            box_tw(
                                Space::new(0, 0),
                                style()
                                    .w_full()
                                    .h(10)
                                    .bg(palette::VIOLET_500.alpha(40))
                                    .rounded_lg(),
                            ),
                        ],
                        style()
                            .w_full()
                            .p(2.5)
                            .mb(2.5)
                            .gap(1.5)
                            .bg(palette::ZINC_900)
                            .border()
                            .border_color(palette::EMERALD_500.alpha(40))
                            .rounded_xl()
                            .break_inside_avoid_column(),
                    ),
                ],
                style().w_full().columns(3).gap(3),
            )],
            style().w_full().h_full().p(3).gap(2.5).bg(palette::ZINC_950),
        );
        assert_eq!(
            tw_18.data,
            crate::harness::render_iced_element(typed_18).data,
            "Typed Rust builder surface must be 100% bit-identical to tw!() on page_18_column_breaks"
        );
    }

    #[inline(never)]
    pub(super) fn assert_typed_matches_tw_page_19() {
        use iss::typed::*;

        // Page 19: box-decoration-break
        let tw_19 = crate::harness::render_iced(&page_19_box_decoration());
        let typed_19: crate::fixtures::ParityElement = col_tw(
            [
                row_tw(
                    [
                        col_tw(
                            [
                                text_tw(
                                    "box-decoration-clone",
                                    style()
                                        .text_xs()
                                        .font_mono()
                                        .font_bold()
                                        .text_color(palette::ZINC_400),
                                )
                                .into(),
                                inline_box_tw(
                                    "Hello\nWorld",
                                    style()
                                        .box_decoration_clone()
                                        .px(2)
                                        .py(0.5)
                                        .bg(IssColor::hex(0xF5E027))
                                        .text_color(IssColor::hex(0x141416))
                                        .text_xl()
                                        .leading(9)
                                        .font_bold()
                                        .rounded_md(),
                                ),
                                inline_box_tw(
                                    "Cloned\nBorder",
                                    style()
                                        .box_decoration_clone()
                                        .px(2.5)
                                        .py(0.5)
                                        .bg(palette::SKY_500.alpha(20))
                                        .border()
                                        .border_color(palette::SKY_400)
                                        .text_color(palette::SKY_200)
                                        .text_sm()
                                        .leading(7)
                                        .font_semibold()
                                        .rounded_lg(),
                                ),
                            ],
                            style()
                                .flex_1()
                                .p(3)
                                .gap(2)
                                .bg(palette::ZINC_900)
                                .border()
                                .border_color(palette::ZINC_800)
                                .rounded_2xl(),
                        ),
                        col_tw(
                            [
                                text_tw(
                                    "box-decoration-slice",
                                    style()
                                        .text_xs()
                                        .font_mono()
                                        .font_bold()
                                        .text_color(palette::ZINC_400),
                                )
                                .into(),
                                inline_box_tw(
                                    "Hello\nWorld",
                                    style()
                                        .box_decoration_slice()
                                        .px(2)
                                        .py(0.5)
                                        .bg(IssColor::hex(0xF5E027))
                                        .text_color(IssColor::hex(0x141416))
                                        .text_xl()
                                        .leading(9)
                                        .font_bold()
                                        .rounded_md(),
                                ),
                                inline_box_tw(
                                    "Sliced\nBorder",
                                    style()
                                        .box_decoration_slice()
                                        .px(2.5)
                                        .py(0.5)
                                        .bg(palette::SKY_500.alpha(20))
                                        .border()
                                        .border_color(palette::SKY_400)
                                        .text_color(palette::SKY_200)
                                        .text_sm()
                                        .leading(7)
                                        .font_semibold()
                                        .rounded_lg(),
                                ),
                            ],
                            style()
                                .flex_1()
                                .p(3)
                                .gap(2)
                                .bg(palette::ZINC_900)
                                .border()
                                .border_color(palette::ZINC_800)
                                .rounded_2xl(),
                        ),
                    ],
                    style().w_full().gap(3),
                ),
                row_tw(
                    [
                        col_tw(
                            [inline_box_tw(
                                "First line\nMiddle row\nFinal line",
                                style()
                                    .box_decoration_clone()
                                    .px(2)
                                    .py(0.5)
                                    .bg(palette::EMERALD_500.alpha(25))
                                    .border()
                                    .border_color(palette::EMERALD_400)
                                    .text_color(palette::EMERALD_200)
                                    .text_xs()
                                    .leading(6)
                                    .font_semibold()
                                    .rounded_md(),
                            )],
                            style().flex_1().gap(1),
                        ),
                        col_tw(
                            [inline_box_tw(
                                "First line\nMiddle row\nFinal line",
                                style()
                                    .box_decoration_slice()
                                    .px(2)
                                    .py(0.5)
                                    .bg(palette::EMERALD_500.alpha(25))
                                    .border()
                                    .border_color(palette::EMERALD_400)
                                    .text_color(palette::EMERALD_200)
                                    .text_xs()
                                    .leading(6)
                                    .font_semibold()
                                    .rounded_md(),
                            )],
                            style().flex_1().gap(1),
                        ),
                    ],
                    style()
                        .w_full()
                        .p(3)
                        .gap(4)
                        .bg(palette::ZINC_900)
                        .border()
                        .border_color(palette::ZINC_800)
                        .rounded_2xl(),
                ),
            ],
            style().w_full().h_full().p(3).gap(2.5).bg(palette::ZINC_950),
        );
        assert_eq!(
            tw_19.data,
            crate::harness::render_iced_element(typed_19).data,
            "Typed Rust builder surface must be 100% bit-identical to tw!() on page_19_box_decoration"
        );
    }
