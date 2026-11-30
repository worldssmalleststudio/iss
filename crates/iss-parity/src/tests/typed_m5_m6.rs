//! Dual-surface bit-identity tests for M5 (Pages 20-23).

use crate::fixtures::*;
use super::typed_m4::{
    assert_typed_matches_tw_page_16, assert_typed_matches_tw_page_17,
    assert_typed_matches_tw_page_18, assert_typed_matches_tw_page_19,
};

    #[inline(never)]
    fn build_typed_page_20() -> crate::fixtures::ParityElement {
        use iced::widget::Space;
        use iss::typed::*;

        col_tw(
            [
                row_tw(
                    [
                        col_tw(
                            [
                                text_tw(
                                    "box-border",
                                    style().text_xs().font_semibold().text_color(palette::ZINC_400),
                                )
                                .into(),
                                box_tw(
                                    box_tw(
                                        Space::new(0, 0),
                                        style().w_full().h_full().bg(palette::SKY_400).rounded_sm(),
                                    ),
                                    style()
                                        .box_border()
                                        .w(24)
                                        .h(16)
                                        .p(3)
                                        .border_4()
                                        .border_color(palette::SKY_400)
                                        .bg(palette::SKY_500.alpha(25))
                                        .rounded_lg(),
                                ),
                            ],
                            style()
                                .p(3)
                                .gap(2)
                                .bg(palette::ZINC_900)
                                .border()
                                .border_color(palette::ZINC_800)
                                .rounded_xl(),
                        ),
                        col_tw(
                            [
                                text_tw(
                                    "box-content",
                                    style().text_xs().font_semibold().text_color(palette::ZINC_400),
                                )
                                .into(),
                                box_tw(
                                    box_tw(
                                        Space::new(0, 0),
                                        style()
                                            .w_full()
                                            .h_full()
                                            .bg(IssColor::hex(0xF5E027))
                                            .rounded_sm(),
                                    ),
                                    style()
                                        .box_content()
                                        .w(24)
                                        .h(16)
                                        .p(3)
                                        .border_4()
                                        .border_color(IssColor::hex(0xF5E027))
                                        .bg(palette::AMBER_500.alpha(20))
                                        .rounded_lg(),
                                ),
                            ],
                            style()
                                .p(3)
                                .gap(2)
                                .bg(palette::ZINC_900)
                                .border()
                                .border_color(palette::ZINC_800)
                                .rounded_xl(),
                        ),
                        col_tw(
                            [
                                text_tw(
                                    "display",
                                    style().text_xs().font_semibold().text_color(palette::ZINC_400),
                                )
                                .into(),
                                flow_tw(
                                    [
                                        box_tw(
                                            Space::new(0, 0),
                                            style()
                                                .block()
                                                .h(6)
                                                .mb(2)
                                                .bg(palette::EMERALD_500)
                                                .rounded_md(),
                                        ),
                                        box_tw(
                                            text_tw(
                                                "inline-block",
                                                style().text_xs().font_bold().text_color(palette::WHITE),
                                            ),
                                            style()
                                                .inline_block()
                                                .px(2.5)
                                                .py(1)
                                                .bg(palette::VIOLET_500)
                                                .rounded_md(),
                                        ),
                                    ],
                                    style().w_full(),
                                ),
                            ],
                            style()
                                .flex_1()
                                .p(3)
                                .gap(2)
                                .bg(palette::ZINC_900)
                                .border()
                                .border_color(palette::ZINC_800)
                                .rounded_xl(),
                        ),
                    ],
                    style().w_full().gap(3).items_start(),
                ),
                row_tw(
                    [
                        col_tw(
                            [
                                text_tw(
                                    "hidden (collapses)",
                                    style().text_xs().font_semibold().text_color(palette::ZINC_400),
                                )
                                .into(),
                                row_tw(
                                    [
                                        box_tw(
                                            Space::new(0, 0),
                                            style().w(14).h(12).bg(palette::SKY_500).rounded_lg(),
                                        ),
                                        box_tw(
                                            Space::new(0, 0),
                                            style()
                                                .hidden()
                                                .w(14)
                                                .h(12)
                                                .bg(palette::ROSE_500)
                                                .rounded_lg(),
                                        ),
                                        box_tw(
                                            Space::new(0, 0),
                                            style()
                                                .w(14)
                                                .h(12)
                                                .bg(palette::EMERALD_500)
                                                .rounded_lg(),
                                        ),
                                    ],
                                    style().w_full().gap(3),
                                ),
                            ],
                            style()
                                .flex_1()
                                .p(3)
                                .gap(2)
                                .bg(palette::ZINC_900)
                                .border()
                                .border_color(palette::ZINC_800)
                                .rounded_xl(),
                        ),
                        col_tw(
                            [
                                text_tw(
                                    "invisible (keeps slot)",
                                    style().text_xs().font_semibold().text_color(palette::ZINC_400),
                                )
                                .into(),
                                row_tw(
                                    [
                                        box_tw(
                                            Space::new(0, 0),
                                            style().w(14).h(12).bg(palette::SKY_500).rounded_lg(),
                                        ),
                                        box_tw(
                                            Space::new(0, 0),
                                            style()
                                                .invisible()
                                                .w(14)
                                                .h(12)
                                                .bg(palette::ROSE_500)
                                                .rounded_lg(),
                                        ),
                                        box_tw(
                                            Space::new(0, 0),
                                            style()
                                                .w(14)
                                                .h(12)
                                                .bg(palette::EMERALD_500)
                                                .rounded_lg(),
                                        ),
                                    ],
                                    style().w_full().gap(3),
                                ),
                            ],
                            style()
                                .flex_1()
                                .p(3)
                                .gap(2)
                                .bg(palette::ZINC_900)
                                .border()
                                .border_color(palette::ZINC_800)
                                .rounded_xl(),
                        ),
                    ],
                    style().w_full().gap(3),
                ),
            ],
            style().w_full().h_full().p(3.5).gap(3).bg(palette::ZINC_950),
        )
    }

    #[inline(never)]
    fn assert_typed_matches_tw_page_20() {
        let tw_20 = crate::harness::render_iced(&page_20_box_display_visibility());
        let typed_20 = build_typed_page_20();
        assert_eq!(
            tw_20.data,
            crate::harness::render_iced_element(typed_20).data,
            "Typed Rust builder surface must be 100% bit-identical to tw!() on page_20_box_display_visibility"
        );
    }

    #[inline(never)]
    fn build_typed_page_21() -> crate::fixtures::ParityElement {
        use iss::typed::*;

        col_tw(
            [
                flow_tw(
                    [
                        box_tw(
                            text_tw(
                                "float-left",
                                style().text_xs().font_bold().text_color(palette::WHITE),
                            ),
                            style()
                                .float_left()
                                .w(24)
                                .h(14)
                                .mr(3)
                                .mb(2)
                                .items_center()
                                .justify_center()
                                .bg(palette::SKY_500)
                                .rounded_xl(),
                        ),
                        box_tw(
                            text_tw(
                                "float-right",
                                style()
                                    .text_xs()
                                    .font_bold()
                                    .text_color(IssColor::hex(0x141416)),
                            ),
                            style()
                                .float_right()
                                .w(24)
                                .h(16)
                                .ml(3)
                                .mb(2)
                                .items_center()
                                .justify_center()
                                .bg(IssColor::hex(0xF5E027))
                                .rounded_xl(),
                        ),
                        box_tw(
                            text_tw(
                                "Adjacent flow block",
                                style()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(palette::ZINC_200),
                            ),
                            style()
                                .block()
                                .h(12)
                                .p(2.5)
                                .mb(2)
                                .bg(palette::ZINC_800)
                                .border()
                                .border_color(palette::ZINC_700)
                                .rounded_xl()
                                .overflow_hidden(),
                        ),
                        box_tw(
                            text_tw(
                                "clear-both footer clears both floats",
                                style()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(palette::EMERALD_300),
                            ),
                            style()
                                .clear_both()
                                .block()
                                .w_full()
                                .px(3)
                                .py(2)
                                .bg(palette::EMERALD_500.alpha(20))
                                .border()
                                .border_color(palette::EMERALD_400.alpha(50))
                                .rounded_xl(),
                        ),
                    ],
                    style()
                        .w_full()
                        .p(3)
                        .bg(palette::ZINC_900)
                        .border()
                        .border_color(palette::ZINC_800)
                        .rounded_2xl(),
                ),
                row_tw(
                    [
                        col_tw(
                            [
                                text_tw(
                                    "isolate (traps z-50)",
                                    style().text_xs().font_semibold().text_color(palette::ZINC_400),
                                )
                                .into(),
                                stack_tw(
                                    [
                                        stack_tw(
                                            [box_tw(
                                                text_tw(
                                                    "z-50",
                                                    style()
                                                        .text_xs()
                                                        .font_bold()
                                                        .text_color(palette::WHITE),
                                                ),
                                                style()
                                                    .absolute()
                                                    .top(2.5)
                                                    .left(5)
                                                    .w(24)
                                                    .h(12)
                                                    .items_center()
                                                    .justify_center()
                                                    .bg(palette::SKY_500)
                                                    .rounded_lg()
                                                    .z_50(),
                                            )],
                                            style()
                                                .relative()
                                                .isolate()
                                                .w(28)
                                                .h(20)
                                                .bg(palette::ZINC_800)
                                                .border()
                                                .border_color(palette::ZINC_700)
                                                .rounded_xl(),
                                        ),
                                        box_tw(
                                            text_tw(
                                                "z-10",
                                                style()
                                                    .text_xs()
                                                    .font_bold()
                                                    .text_color(IssColor::hex(0x141416)),
                                            ),
                                            style()
                                                .absolute()
                                                .top(6)
                                                .left(14)
                                                .w(24)
                                                .h(12)
                                                .items_center()
                                                .justify_center()
                                                .bg(IssColor::hex(0xF5E027))
                                                .border_2()
                                                .border_color(palette::ZINC_950)
                                                .rounded_lg()
                                                .z_10(),
                                        ),
                                    ],
                                    style().relative().isolate().w_full().flex_1(),
                                ),
                            ],
                            style()
                                .flex_1()
                                .h_full()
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
                                    "isolation-auto (escapes)",
                                    style().text_xs().font_semibold().text_color(palette::ZINC_400),
                                )
                                .into(),
                                stack_tw(
                                    [
                                        stack_tw(
                                            [box_tw(
                                                text_tw(
                                                    "z-50",
                                                    style()
                                                        .text_xs()
                                                        .font_bold()
                                                        .text_color(palette::WHITE),
                                                ),
                                                style()
                                                    .absolute()
                                                    .top(2.5)
                                                    .left(5)
                                                    .w(24)
                                                    .h(12)
                                                    .items_center()
                                                    .justify_center()
                                                    .bg(palette::SKY_500)
                                                    .rounded_lg()
                                                    .z_50(),
                                            )],
                                            style()
                                                .relative()
                                                .isolation_auto()
                                                .w(28)
                                                .h(20)
                                                .bg(palette::ZINC_800)
                                                .border()
                                                .border_color(palette::ZINC_700)
                                                .rounded_xl(),
                                        ),
                                        box_tw(
                                            text_tw(
                                                "z-10",
                                                style()
                                                    .text_xs()
                                                    .font_bold()
                                                    .text_color(IssColor::hex(0x141416)),
                                            ),
                                            style()
                                                .absolute()
                                                .top(6)
                                                .left(14)
                                                .w(24)
                                                .h(12)
                                                .items_center()
                                                .justify_center()
                                                .bg(IssColor::hex(0xF5E027))
                                                .border_2()
                                                .border_color(palette::ZINC_950)
                                                .rounded_lg()
                                                .z_10(),
                                        ),
                                    ],
                                    style().relative().isolate().w_full().flex_1(),
                                ),
                            ],
                            style()
                                .flex_1()
                                .h_full()
                                .p(3)
                                .gap(2)
                                .bg(palette::ZINC_900)
                                .border()
                                .border_color(palette::ZINC_800)
                                .rounded_2xl(),
                        ),
                    ],
                    style().w_full().flex_1().gap(3),
                ),
            ],
            style().w_full().h_full().p(3).gap(3).bg(palette::ZINC_950),
        )
    }

    #[inline(never)]
    fn assert_typed_matches_tw_page_21() {
        let tw_21 = crate::harness::render_iced(&page_21_float_clear_isolation());
        let typed_21 = build_typed_page_21();
        assert_eq!(
            tw_21.data,
            crate::harness::render_iced_element(typed_21).data,
            "Typed Rust builder surface must be 100% bit-identical to tw!() on page_21_float_clear_isolation"
        );
    }

    #[inline(never)]
    fn build_typed_page_22() -> crate::fixtures::ParityElement {
        use iced::widget::Space;
        use iss::typed::*;

        let handle = test_pattern_handle();
        col_tw(
            [
                row_tw(
                    [
                        col_tw(
                            [
                                image_tw(
                                    handle.clone(),
                                    style().w_px(72).h_px(72).bg(palette::ZINC_900).object_contain(),
                                ),
                                text_tw("contain", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                            ],
                            style().w_px(72).gap(1.5).items_center(),
                        ),
                        col_tw(
                            [
                                image_tw(
                                    handle.clone(),
                                    style().w_px(72).h_px(72).bg(palette::ZINC_900).object_cover(),
                                ),
                                text_tw("cover", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                            ],
                            style().w_px(72).gap(1.5).items_center(),
                        ),
                        col_tw(
                            [
                                image_tw(
                                    handle.clone(),
                                    style().w_px(72).h_px(72).bg(palette::ZINC_900).object_fill(),
                                ),
                                text_tw("fill", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                            ],
                            style().w_px(72).gap(1.5).items_center(),
                        ),
                        col_tw(
                            [
                                image_tw(
                                    handle.clone(),
                                    style().w_px(72).h_px(72).bg(palette::ZINC_900).object_none(),
                                ),
                                text_tw("none", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                            ],
                            style().w_px(72).gap(1.5).items_center(),
                        ),
                        col_tw(
                            [
                                image_tw(
                                    handle.clone(),
                                    style()
                                        .w_px(72)
                                        .h_px(72)
                                        .bg(palette::ZINC_900)
                                        .object_scale_down(),
                                ),
                                text_tw("scale-down", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                            ],
                            style().w_px(72).gap(1.5).items_center(),
                        ),
                    ],
                    style().w_full().gap(6),
                ),
                box_tw(Space::new(0, 0), style().w_full().h_px(2).bg(palette::ZINC_800)),
                row_tw(
                    [
                        col_tw(
                            [
                                image_tw(
                                    handle.clone(),
                                    style()
                                        .w_px(144)
                                        .h_px(72)
                                        .bg(palette::ZINC_900)
                                        .object_cover()
                                        .object_top_left(),
                                ),
                                text_tw("object-top-left", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                            ],
                            style().w_px(144).gap(1.5).items_center(),
                        ),
                        col_tw(
                            [
                                image_tw(
                                    handle.clone(),
                                    style()
                                        .w_px(144)
                                        .h_px(72)
                                        .bg(palette::ZINC_900)
                                        .object_cover()
                                        .object_center(),
                                ),
                                text_tw("object-center", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                            ],
                            style().w_px(144).gap(1.5).items_center(),
                        ),
                        col_tw(
                            [
                                image_tw(
                                    handle,
                                    style()
                                        .w_px(144)
                                        .h_px(72)
                                        .bg(palette::ZINC_900)
                                        .object_cover()
                                        .object_bottom_right(),
                                ),
                                text_tw("object-bottom-right", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                            ],
                            style().w_px(144).gap(1.5).items_center(),
                        ),
                    ],
                    style().w_full().gap(3),
                ),
            ],
            style().w_full().h_full().p(3).gap(3).bg(palette::ZINC_950),
        )
    }

    #[inline(never)]
    fn assert_typed_matches_tw_page_22() {
        let tw_22 = crate::harness::render_iced(&page_22_object_fit_position());
        let typed_22 = build_typed_page_22();
        assert_eq!(
            tw_22.data,
            crate::harness::render_iced_element(typed_22).data,
            "Typed Rust builder surface must be 100% bit-identical to tw!() on page_22_object_fit_position"
        );
    }

    #[inline(never)]
    fn build_typed_page_23() -> crate::fixtures::ParityElement {
        use iced::widget::Space;
        use iss::typed::*;

        col_tw(
            [
                row_tw(
                    [
                        col_tw(
                            [
                                text_tw("overflow-visible", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                                box_tw(
                                    box_tw(
                                        text_tw("overflows", style().text_xs().font_bold().text_color(palette::WHITE)),
                                        style().w(36).shrink_0().h(10).px(2).items_center().bg(palette::SKY_500).rounded_lg(),
                                    ),
                                    style()
                                        .overflow_visible()
                                        .w(28)
                                        .h(16)
                                        .p(2)
                                        .bg(palette::ZINC_900)
                                        .border()
                                        .border_color(palette::ZINC_700)
                                        .rounded_xl(),
                                ),
                            ],
                            style().w(28).gap(1.5).mr(8),
                        ),
                        col_tw(
                            [
                                text_tw("overflow-clip", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                                box_tw(
                                    box_tw(Space::new(0, 0), style().w(36).shrink_0().h(24).bg(IssColor::hex(0xF5E027)).rounded_lg()),
                                    style()
                                        .overflow_clip()
                                        .w(28)
                                        .h(16)
                                        .p(2)
                                        .bg(palette::ZINC_900)
                                        .border()
                                        .border_color(palette::ZINC_700)
                                        .rounded_xl(),
                                ),
                            ],
                            style().w(28).gap(1.5),
                        ),
                        col_tw(
                            [
                                text_tw("overflow-x-hidden", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                                box_tw(
                                    box_tw(Space::new(0, 0), style().w(36).shrink_0().h(10).bg(palette::EMERALD_500).rounded_lg()),
                                    style()
                                        .overflow_x_hidden()
                                        .w(28)
                                        .h(16)
                                        .p(2)
                                        .bg(palette::ZINC_900)
                                        .border()
                                        .border_color(palette::ZINC_700)
                                        .rounded_xl(),
                                ),
                            ],
                            style().w(28).gap(1.5),
                        ),
                    ],
                    style().w_full().gap(4).items_start(),
                ),
                row_tw(
                    [
                        stack_tw(
                            [
                                box_tw(
                                    text_tw("top-1/2 left-1/2", style().text_xs().font_semibold().text_color(palette::ZINC_300)),
                                    style().absolute().top(3).left(3).px(2).py(0.5).bg(palette::ZINC_800).rounded_md(),
                                ),
                                box_tw(
                                    text_tw("50%, 50%", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    style()
                                        .absolute()
                                        .top_half()
                                        .left_half()
                                        .w(20)
                                        .h(7)
                                        .items_center()
                                        .justify_center()
                                        .bg(palette::SKY_500)
                                        .rounded_lg()
                                        .z_10(),
                                ),
                                box_tw(
                                    text_tw("inset-x-4 bottom-3", style().text_xs().font_bold().text_color(IssColor::hex(0x141416))),
                                    style()
                                        .absolute()
                                        .inset_x(4)
                                        .bottom(3)
                                        .h(7)
                                        .items_center()
                                        .justify_center()
                                        .bg(IssColor::hex(0xF5E027))
                                        .rounded_lg()
                                        .z_20(),
                                ),
                            ],
                            style()
                                .relative()
                                .isolate()
                                .flex_1()
                                .h_full()
                                .bg(palette::ZINC_900)
                                .border()
                                .border_color(palette::ZINC_800)
                                .rounded_2xl(),
                        ),
                        stack_tw(
                            [
                                box_tw(
                                    text_tw("-z-10", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    style().absolute().top(4).left(4).w(24).h(14).p(2).bg(palette::ROSE_500).rounded_xl().neg_z_10(),
                                ),
                                box_tw(
                                    text_tw("z-0", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    style()
                                        .absolute()
                                        .top(10)
                                        .left(12)
                                        .w(24)
                                        .h(14)
                                        .p(2)
                                        .bg(palette::ZINC_700)
                                        .border()
                                        .border_color(palette::ZINC_500)
                                        .rounded_xl()
                                        .z_0(),
                                ),
                                box_tw(
                                    text_tw("z-10", style().text_xs().font_bold().text_color(IssColor::hex(0x141416))),
                                    style()
                                        .absolute()
                                        .top(16)
                                        .left(20)
                                        .w(24)
                                        .h(14)
                                        .p(2)
                                        .bg(IssColor::hex(0xF5E027))
                                        .rounded_xl()
                                        .z_10(),
                                ),
                            ],
                            style()
                                .relative()
                                .isolate()
                                .flex_1()
                                .h_full()
                                .bg(palette::ZINC_900)
                                .border()
                                .border_color(palette::ZINC_800)
                                .rounded_2xl(),
                        ),
                    ],
                    style().w_full().flex_1().gap(3),
                ),
            ],
            style().w_full().h_full().p(3).gap(3).bg(palette::ZINC_950),
        )
    }

    #[inline(never)]
    fn assert_typed_matches_tw_page_23() {
        let tw_23 = crate::harness::render_iced(&page_23_overflow_position_z());
        let typed_23 = build_typed_page_23();
        assert_eq!(
            tw_23.data,
            crate::harness::render_iced_element(typed_23).data,
            "Typed Rust builder surface must be 100% bit-identical to tw!() on page_23_overflow_position_z"
        );
    }

    #[test]
    fn typed_rust_builder_surface_is_bit_identical_to_tw_surface_on_milestone5_pages() {
        assert_typed_matches_tw_page_20();
        assert_typed_matches_tw_page_21();
        assert_typed_matches_tw_page_22();
        assert_typed_matches_tw_page_23();
    }

    #[test]
    fn typed_rust_builder_surface_is_bit_identical_to_tw_surface_on_milestone4_pages() {
        assert_typed_matches_tw_page_16();
        assert_typed_matches_tw_page_17();
        assert_typed_matches_tw_page_18();
        assert_typed_matches_tw_page_19();
    }
