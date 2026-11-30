//! Dual-surface bit-identity tests for M9, M10, and M11 (Pages 33-43).

use super::typed_m6_m8::{assert_typed_matches_tw_page_28, assert_typed_matches_tw_page_29, assert_typed_matches_tw_page_30, assert_typed_matches_tw_page_31, assert_typed_matches_tw_page_32};
use crate::fixtures::*;
use super::typed_m6_m8::m6_empty;

    #[inline(never)]
    pub(super) fn assert_typed_matches_tw_page_41() {
        use iss::typed::*;
        let tw_img = crate::harness::render_iced(&page_41_filters_color_matrix());
        let card = || style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl();
        let hdr = |t: &'static str| text_tw(t, style().text_xs().font_semibold().text_color(palette::ZINC_400)).into();
        let sw1 = || style().flex_1().h_full().bg_linear_to_br().from_color(palette::SKY_500).to_color(palette::ROSE_500).rounded_lg();
        let sw2 = || style().flex_1().h_full().bg_linear_to_r().from_color(palette::EMERALD_500).via_color(palette::SKY_500).to_color(palette::ROSE_500).rounded_lg();
        let sw3 = || style().flex_1().h_full().bg_linear_to_br().from_color(palette::AMBER_400).via_color(palette::ROSE_500).to_color(palette::INDIGO_600).rounded_lg();
        let sw4 = || style().flex_1().h_full().bg_linear_to_br().from_color(palette::TEAL_400).via_color(palette::SKY_500).to_color(palette::ROSE_500).rounded_lg();

        let typed_elem: crate::fixtures::ParityElement = grid_tw(
            [
                col_tw(
                    [
                        hdr("Brightness & Contrast"),
                        row_tw(
                            [
                                m6_empty(sw1().brightness(50)),
                                m6_empty(sw1().brightness(150)),
                                m6_empty(sw1().contrast(50)),
                                m6_empty(sw1().contrast(150)),
                            ],
                            style().w_full().flex_1().gap(1.5).items_stretch(),
                        ),
                    ],
                    card(),
                ),
                col_tw(
                    [
                        hdr("Grayscale & Sepia"),
                        row_tw(
                            [
                                m6_empty(sw2().grayscale()),
                                m6_empty(sw2().grayscale_pct(50.0)),
                                m6_empty(sw2().sepia()),
                            ],
                            style().w_full().flex_1().gap(1.5).items_stretch(),
                        ),
                    ],
                    card(),
                ),
                col_tw(
                    [
                        hdr("Hue Rotate & Invert"),
                        row_tw(
                            [
                                m6_empty(sw3().hue_rotate(90.0)),
                                m6_empty(sw3().hue_rotate(-60.0)),
                                m6_empty(sw3().invert()),
                            ],
                            style().w_full().flex_1().gap(1.5).items_stretch(),
                        ),
                    ],
                    card(),
                ),
                col_tw(
                    [
                        hdr("Saturate & Chained"),
                        row_tw(
                            [
                                m6_empty(sw4().saturate(0)),
                                m6_empty(sw4().saturate(200)),
                                m6_empty(sw4().brightness(110).contrast(125).saturate(150)),
                            ],
                            style().w_full().flex_1().gap(1.5).items_stretch(),
                        ),
                    ],
                    card(),
                ),
            ],
            style().w_full().h_full().p(3).grid_cols(2).grid_rows(2).gap(2.5).bg(palette::ZINC_950).items_stretch(),
        );
        let typed_img = crate::harness::render_iced_element(typed_elem);
        assert_eq!(
            tw_img.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_41_filters_color_matrix"
        );
    }

    #[inline(never)]
    pub(super) fn assert_typed_matches_tw_page_42() {
        use iss::typed::*;
        let tw_img = crate::harness::render_iced(&page_42_filters_blur_drop_shadow());
        let dark_card = || style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl();
        let light_card = || style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_100).border().border_color(palette::ZINC_300).rounded_xl();

        let typed_elem: crate::fixtures::ParityElement = grid_tw(
            [
                col_tw(
                    [
                        text_tw("Blur Scale", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        row_tw(
                            [
                                m6_empty(style().w(8).h(12).bg(palette::SKY_500).rounded_md().blur_none()),
                                m6_empty(style().w(8).h(12).bg(palette::EMERALD_500).rounded_md().blur_xs()),
                                m6_empty(style().w(8).h(12).bg(palette::AMBER_400).rounded_md().blur_sm()),
                                m6_empty(style().w(8).h(12).bg(palette::ROSE_500).rounded_md().blur_md()),
                            ],
                            style().w_full().flex_1().gap(3).px(1).items_center().justify_around(),
                        ),
                    ],
                    dark_card(),
                ),
                col_tw(
                    [
                        text_tw("Drop Shadow Scale", style().text_xs().font_semibold().text_color(palette::ZINC_700)).into(),
                        row_tw(
                            [
                                m6_empty(style().w(10).h(11).bg(palette::WHITE).rounded_lg().drop_shadow_sm()),
                                m6_empty(style().w(10).h(11).bg(palette::WHITE).rounded_lg().drop_shadow_md()),
                                m6_empty(style().w(10).h(11).bg(palette::WHITE).rounded_lg().drop_shadow_lg()),
                            ],
                            style().w_full().flex_1().gap(3).px(1).items_center().justify_around(),
                        ),
                    ],
                    light_card(),
                ),
                col_tw(
                    [
                        text_tw("Colored Drop Shadow", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        row_tw(
                            [
                                m6_empty(
                                    style().w(12).h(11).bg(palette::SKY_500).rounded_full()
                                        .drop_shadow_md().drop_shadow_color(palette::SKY_500.with_opacity(0.60)),
                                ),
                                m6_empty(
                                    style().w(14).h(11).bg(palette::ROSE_500).rounded_xl()
                                        .drop_shadow_lg().drop_shadow_color(palette::ROSE_500.with_opacity(0.70)),
                                ),
                            ],
                            style().w_full().flex_1().gap(4).px(2).items_center().justify_around(),
                        ),
                    ],
                    dark_card(),
                ),
                col_tw(
                    [
                        text_tw("Alpha Silhouette", style().text_xs().font_semibold().text_color(palette::ZINC_700)).into(),
                        row_tw(
                            [
                                box_tw(
                                    m6_empty(style().w(11).h(11).bg(palette::INDIGO_500).rounded_full()),
                                    style().p(1).drop_shadow_lg().drop_shadow_color(palette::INDIGO_600.with_opacity(0.70)),
                                ),
                                box_tw(
                                    text_tw("ISS", style().text_lg().font_bold().text_color(palette::ZINC_900)),
                                    style().p(1).drop_shadow_md().drop_shadow_color(palette::SKY_500.with_opacity(0.60)),
                                ),
                            ],
                            style().w_full().flex_1().gap(3).px(2).items_center().justify_around(),
                        ),
                    ],
                    light_card(),
                ),
            ],
            style().w_full().h_full().p(3).grid_cols(2).grid_rows(2).gap(2.5).bg(palette::ZINC_950).items_stretch(),
        );
        let typed_img = crate::harness::render_iced_element(typed_elem);
        assert_eq!(
            tw_img.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_42_filters_blur_drop_shadow"
        );
    }

    #[inline(never)]
    pub(super) fn assert_typed_matches_tw_page_43() {
        use iss::typed::*;
        let tw_img = crate::harness::render_iced(&page_43_backdrop_filters_glass());
        let w20 = palette::WHITE.with_opacity(0.20);
        let w30 = palette::WHITE.with_opacity(0.30);
        let w10 = palette::WHITE.with_opacity(0.10);
        let w90 = palette::WHITE.with_opacity(0.90);

        let typed_elem: crate::fixtures::ParityElement = grid_tw(
            [
                stack_tw(
                    [
                        m6_empty(style().absolute().top(3).left(4).w(10).h(24).bg(palette::INDIGO_700).rounded_md()),
                        m6_empty(style().absolute().top(4).right(5).w(12).h(22).bg(palette::EMERALD_500).rounded_full()),
                        row_tw(
                            [
                                m6_empty(style().flex_1().h_full().bg(w20).border().border_color(w30).rounded_lg().backdrop_blur_xs()),
                                m6_empty(style().flex_1().h_full().bg(w20).border().border_color(w30).rounded_lg().backdrop_blur_sm()),
                                m6_empty(style().flex_1().h_full().bg(w20).border().border_color(w30).rounded_lg().backdrop_blur_md()),
                            ],
                            style().absolute().inset(0).p(2.5).gap(1.5).items_stretch(),
                        ),
                    ],
                    style().w_full().h_full().isolate().rounded_xl().overflow_hidden()
                        .bg_linear_to_r().from_color(palette::ROSE_500).via_color(palette::AMBER_400).to_color(palette::SKY_500),
                ),
                stack_tw(
                    [
                        m6_empty(style().absolute().top(3).left(6).w(28).h(8).bg(palette::AMBER_300).rounded_md()),
                        m6_empty(style().absolute().bottom(3).right(4).w(24).h(8).bg(palette::ROSE_500).rounded_md()),
                        row_tw(
                            [
                                m6_empty(style().flex_1().h_full().border().border_color(w30).rounded_lg().backdrop_brightness(75)),
                                m6_empty(style().flex_1().h_full().border().border_color(w30).rounded_lg().backdrop_brightness(125)),
                                m6_empty(style().flex_1().h_full().border().border_color(w30).rounded_lg().backdrop_contrast(125)),
                            ],
                            style().absolute().inset(0).p(2.5).gap(1.5).items_stretch(),
                        ),
                    ],
                    style().w_full().h_full().isolate().rounded_xl().overflow_hidden()
                        .bg_linear_to_br().from_color(palette::EMERALD_500).via_color(palette::SKY_500).to_color(palette::VIOLET_600),
                ),
                stack_tw(
                    [
                        m6_empty(style().absolute().top(4).left(3).w(44).h(6).bg(palette::EMERALD_400).rounded_full()),
                        row_tw(
                            [
                                m6_empty(style().flex_1().h_full().border().border_color(w30).rounded_md().backdrop_grayscale()),
                                m6_empty(style().flex_1().h_full().border().border_color(w30).rounded_md().backdrop_hue_rotate(90.0)),
                                m6_empty(style().flex_1().h_full().border().border_color(w30).rounded_md().backdrop_invert()),
                                m6_empty(style().flex_1().h_full().border().border_color(w30).rounded_md().backdrop_invert().backdrop_opacity(50)),
                            ],
                            style().absolute().inset(0).p(2).gap(1.5).items_stretch(),
                        ),
                    ],
                    style().w_full().h_full().isolate().rounded_xl().overflow_hidden()
                        .bg_linear_to_r().from_color(palette::AMBER_400).via_color(palette::ROSE_500).to_color(palette::INDIGO_600),
                ),
                stack_tw(
                    [
                        m6_empty(style().absolute().top(2).left(3).w(16).h(16).bg(palette::EMERALD_400).rounded_full()),
                        m6_empty(style().absolute().bottom(2).right(3).w(16).h(16).bg(palette::INDIGO_700).rounded_lg()),
                        row_tw(
                            [
                                col_tw(
                                    [
                                        text_tw("Glass", style().text_sm().font_bold().text_color(palette::WHITE)).into(),
                                        text_tw("Blur + Sat", style().text_xs().text_color(w90)).into(),
                                    ],
                                    style().flex_1().h_full().p(2).gap(1).bg(w20)
                                        .backdrop_blur_md().backdrop_saturate(150)
                                        .border().border_color(w30).rounded_xl().justify_center(),
                                ),
                                m6_empty(
                                    style().w(14).h_full().bg(w10).backdrop_sepia().border().border_color(w30).rounded_xl(),
                                ),
                            ],
                            style().absolute().inset(0).p(2.5).gap(2).items_stretch(),
                        ),
                    ],
                    style().w_full().h_full().isolate().rounded_xl().overflow_hidden()
                        .bg_linear_to_br().from_color(palette::SKY_500).via_color(palette::FUCHSIA_500).to_color(palette::AMBER_400),
                ),
            ],
            style().w_full().h_full().p(3).grid_cols(2).grid_rows(2).gap(2.5).bg(palette::ZINC_950).items_stretch(),
        );
        let typed_img = crate::harness::render_iced_element(typed_elem);
        assert_eq!(
            tw_img.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_43_backdrop_filters_glass"
        );
    }

    #[test]
    fn typed_rust_builder_surface_is_bit_identical_to_tw_surface_m10() {
        assert_typed_matches_tw_page_37();
        assert_typed_matches_tw_page_38();
        assert_typed_matches_tw_page_39();
        assert_typed_matches_tw_page_40();
    }

    #[inline(never)]
    fn assert_typed_matches_tw_page_37() {
        use iss::typed::*;
        let tw_img = crate::harness::render_iced(&page_37_shadows_inset_rings());
        let typed_elem: crate::fixtures::ParityElement = grid_tw(
            [
                col_tw(
                    [
                        text_tw("Shadow Scale", style().text_xs().font_semibold().text_color(palette::ZINC_700)).into(),
                        row_tw(
                            [
                                m6_empty(style().w(7).h(10).bg(palette::WHITE).rounded_md().shadow_2xs()),
                                m6_empty(style().w(7).h(10).bg(palette::WHITE).rounded_md().shadow_sm()),
                                m6_empty(style().w(7).h(10).bg(palette::WHITE).rounded_md().shadow_md()),
                                m6_empty(style().w(7).h(10).bg(palette::WHITE).rounded_md().shadow_lg()),
                                m6_empty(style().w(7).h(10).bg(palette::WHITE).rounded_md().shadow_xl()),
                            ],
                            style().w_full().flex_1().gap(2).px(1).items_center().justify_around(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(2).bg(palette::ZINC_100).border().border_color(palette::ZINC_300).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Colored Shadows", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        row_tw(
                            [
                                m6_empty(style().w(11).h(11).bg(palette::SKY_500).rounded_xl().shadow_lg().shadow_color(palette::SKY_500.with_opacity(0.5))),
                                m6_empty(style().w(11).h(11).bg(palette::ROSE_500).rounded_xl().shadow_lg().shadow_color(palette::ROSE_500.with_opacity(0.5))),
                                m6_empty(style().w(11).h(11).bg(palette::AMBER_400).rounded_xl().shadow_md().shadow_color(palette::AMBER_400.with_opacity(0.5))),
                            ],
                            style().w_full().flex_1().gap(3).px(1).items_center().justify_around(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(2).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Inset Shadows", style().text_xs().font_semibold().text_color(palette::ZINC_700)).into(),
                        row_tw(
                            [
                                m6_empty(style().w(12).h(11).bg(palette::WHITE).rounded_xl().inset_shadow_sm()),
                                m6_empty(style().w(12).h(11).bg(palette::INDIGO_50).rounded_xl().inset_shadow_sm().inset_shadow_color(palette::INDIGO_500.with_opacity(0.4))),
                                m6_empty(style().w(12).h(11).bg(palette::AMBER_50).rounded_xl().inset_shadow_sm().inset_shadow_color(palette::AMBER_500.with_opacity(0.5))),
                            ],
                            style().w_full().flex_1().gap(2.5).px(1).items_center().justify_around(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(2).bg(palette::ZINC_100).border().border_color(palette::ZINC_300).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Inset Rings & Stacked", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        row_tw(
                            [
                                m6_empty(style().w(12).h(11).bg(palette::ZINC_800).rounded_xl().inset_ring_2().inset_ring_color(palette::AMBER_400)),
                                m6_empty(style().w(12).h(11).bg(palette::ZINC_800).rounded_xl().shadow_lg().shadow_color(palette::SKY_500.with_opacity(0.4)).inset_shadow_sm().inset_shadow_color(palette::WHITE.with_opacity(0.25)).inset_ring_2().inset_ring_color(palette::SKY_400)),
                                m6_empty(style().w(12).h(11).bg(palette::ZINC_800).rounded_xl().shadow_md().shadow_color(palette::VIOLET_500.with_opacity(0.4)).ring_2().ring_color(palette::VIOLET_400).inset_shadow_sm()),
                            ],
                            style().w_full().flex_1().gap(2.5).px(1).items_center().justify_around(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(2).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
            ],
            style().w_full().h_full().p(3).grid_cols(2).grid_rows(2).gap(2.5).bg(palette::ZINC_950).items_stretch(),
        );
        let typed_img = crate::harness::render_iced_element(typed_elem);
        assert_eq!(
            tw_img.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_37_shadows_inset_rings"
        );
    }

    #[inline(never)]
    fn assert_typed_matches_tw_page_38() {
        use iss::typed::*;
        let tw_img = crate::harness::render_iced(&page_38_text_shadow_opacity());
        let typed_elem: crate::fixtures::ParityElement = grid_tw(
            [
                col_tw(
                    [
                        text_tw("Text Shadow Scale", style().text_xs().font_semibold().text_color(palette::ZINC_600)).into(),
                        text_tw("2xs shadow", style().text_sm().font_bold().text_color(palette::ZINC_900).text_shadow_2xs()).into(),
                        text_tw("sm shadow", style().text_sm().font_bold().text_color(palette::ZINC_900).text_shadow_sm()).into(),
                        text_tw("md shadow", style().text_sm().font_bold().text_color(palette::ZINC_900).text_shadow_md()).into(),
                        text_tw("lg shadow", style().text_sm().font_bold().text_color(palette::ZINC_900).text_shadow_lg()).into(),
                    ],
                    style().w_full().h_full().p(2.5).gap(1).bg(palette::ZINC_100).border().border_color(palette::ZINC_300).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Colored Text Shadow", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        text_tw("Sky Glow", style().text_base().font_bold().text_color(palette::WHITE).text_shadow_md().text_shadow_color(palette::SKY_500.with_opacity(0.5))).into(),
                        text_tw("Rose Glow", style().text_base().font_bold().text_color(palette::WHITE).text_shadow_lg().text_shadow_color(palette::ROSE_500.with_opacity(0.6))).into(),
                        text_tw("No Shadow", style().text_sm().font_semibold().text_color(palette::AMBER_300).text_shadow_lg().text_shadow_none()).into(),
                    ],
                    style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Opacity 100 / 75 / 50", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        row_tw(
                            [
                                col_tw(
                                    [
                                        m6_empty(style().w(6).h(3).bg(palette::AMBER_300).rounded_sm()),
                                        text_tw("100", style().text_xs().font_bold().text_color(palette::WHITE)).into(),
                                    ],
                                    style().flex_1().h_full().p(1.5).gap(1).bg(palette::SKY_500).border_2().border_color(palette::WHITE).rounded_lg().opacity(100).items_center().justify_center(),
                                ),
                                col_tw(
                                    [
                                        m6_empty(style().w(6).h(3).bg(palette::AMBER_300).rounded_sm()),
                                        text_tw("75", style().text_xs().font_bold().text_color(palette::WHITE)).into(),
                                    ],
                                    style().flex_1().h_full().p(1.5).gap(1).bg(palette::SKY_500).border_2().border_color(palette::WHITE).rounded_lg().opacity(75).items_center().justify_center(),
                                ),
                                col_tw(
                                    [
                                        m6_empty(style().w(6).h(3).bg(palette::AMBER_300).rounded_sm()),
                                        text_tw("50", style().text_xs().font_bold().text_color(palette::WHITE)).into(),
                                    ],
                                    style().flex_1().h_full().p(1.5).gap(1).bg(palette::SKY_500).border_2().border_color(palette::WHITE).rounded_lg().opacity(50).items_center().justify_center(),
                                ),
                            ],
                            style().w_full().flex_1().gap(1.5).items_stretch(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Opacity 25 / 10 / 0", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        row_tw(
                            [
                                col_tw(
                                    [
                                        m6_empty(style().w(6).h(3).bg(palette::ROSE_400).rounded_sm()),
                                        text_tw("25", style().text_xs().font_bold().text_color(palette::WHITE)).into(),
                                    ],
                                    style().flex_1().h_full().p(1.5).gap(1).bg(palette::EMERALD_500).border_2().border_color(palette::WHITE).rounded_lg().opacity(25).items_center().justify_center(),
                                ),
                                col_tw(
                                    [
                                        m6_empty(style().w(6).h(3).bg(palette::ROSE_400).rounded_sm()),
                                        text_tw("10", style().text_xs().font_bold().text_color(palette::WHITE)).into(),
                                    ],
                                    style().flex_1().h_full().p(1.5).gap(1).bg(palette::EMERALD_500).border_2().border_color(palette::WHITE).rounded_lg().opacity(10).items_center().justify_center(),
                                ),
                                col_tw(
                                    [
                                        m6_empty(style().w(6).h(3).bg(palette::ROSE_400).rounded_sm()),
                                        text_tw("0", style().text_xs().font_bold().text_color(palette::WHITE)).into(),
                                    ],
                                    style().flex_1().h_full().p(1.5).gap(1).bg(palette::EMERALD_500).border_2().border_color(palette::WHITE).rounded_lg().opacity(0).items_center().justify_center(),
                                ),
                            ],
                            style().w_full().flex_1().gap(1.5).items_stretch(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
            ],
            style().w_full().h_full().p(3).grid_cols(2).grid_rows(2).gap(2.5).bg(palette::ZINC_950).items_stretch(),
        );
        let typed_img = crate::harness::render_iced_element(typed_elem);
        assert_eq!(
            tw_img.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_38_text_shadow_opacity"
        );
    }

    #[inline(never)]
    fn assert_typed_matches_tw_page_39() {
        use iss::typed::*;
        let tw_img = crate::harness::render_iced(&page_39_blend_modes());
        let typed_elem: crate::fixtures::ParityElement = grid_tw(
            [
                col_tw(
                    [
                        text_tw("BG Blend A", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        row_tw(
                            [
                                m6_empty(style().flex_1().h_full().bg(palette::ROSE_500).bg_linear_to_br().from_color(palette::SKY_400).to_color(palette::AMBER_300).bg_blend_multiply().rounded_lg()),
                                m6_empty(style().flex_1().h_full().bg(palette::INDIGO_600).bg_linear_to_br().from_color(palette::EMERALD_400).to_color(palette::ROSE_400).bg_blend_screen().rounded_lg()),
                                m6_empty(style().flex_1().h_full().bg(palette::AMBER_500).bg_linear_to_br().from_color(palette::SKY_500).to_color(palette::VIOLET_600).bg_blend_overlay().rounded_lg()),
                            ],
                            style().w_full().flex_1().gap(1.5).items_stretch(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("BG Blend B", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        row_tw(
                            [
                                m6_empty(style().flex_1().h_full().bg(palette::AMBER_400).bg_linear_to_r().from_color(palette::SKY_500).to_color(palette::ROSE_500).bg_blend_darken().rounded_lg()),
                                m6_empty(style().flex_1().h_full().bg(palette::VIOLET_700).bg_linear_to_r().from_color(palette::EMERALD_400).to_color(palette::AMBER_300).bg_blend_lighten().rounded_lg()),
                                m6_empty(style().flex_1().h_full().bg(palette::SKY_500).bg_linear_to_br().from_color(palette::AMBER_300).to_color(palette::ROSE_500).bg_blend_difference().rounded_lg()),
                            ],
                            style().w_full().flex_1().gap(1.5).items_stretch(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Mix Blend A", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        row_tw(
                            [
                                stack_tw(
                                    [
                                        m6_empty(style().absolute().top(2).left(2).w(8).h(8).bg(palette::SKY_500).rounded_full()),
                                        m6_empty(style().absolute().top(4).left(5).w(8).h(8).bg(palette::ROSE_500).rounded_full().mix_blend_multiply()),
                                    ],
                                    style().flex_1().h_full().isolate().bg(palette::ZINC_200).rounded_lg(),
                                ),
                                stack_tw(
                                    [
                                        m6_empty(style().absolute().top(2).left(2).w(8).h(8).bg(palette::SKY_500).rounded_full()),
                                        m6_empty(style().absolute().top(4).left(5).w(8).h(8).bg(palette::ROSE_500).rounded_full().mix_blend_screen()),
                                    ],
                                    style().flex_1().h_full().isolate().bg(palette::ZINC_950).rounded_lg(),
                                ),
                                stack_tw(
                                    [
                                        m6_empty(style().absolute().top(2).left(2).w(8).h(8).bg(palette::AMBER_400).rounded_full()),
                                        m6_empty(style().absolute().top(4).left(5).w(8).h(8).bg(palette::INDIGO_500).rounded_full().mix_blend_overlay()),
                                    ],
                                    style().flex_1().h_full().isolate().bg(palette::ZINC_500).rounded_lg(),
                                ),
                            ],
                            style().w_full().flex_1().gap(1.5).items_stretch(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Mix Blend B", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        row_tw(
                            [
                                stack_tw(
                                    [
                                        m6_empty(style().absolute().top(2).left(3).w(11).h(10).bg(palette::AMBER_300).rounded_md()),
                                        m6_empty(style().absolute().top(4).left(8).w(11).h(10).bg(palette::SKY_500).rounded_md().mix_blend_difference()),
                                    ],
                                    style().flex_1().h_full().isolate().bg(palette::ZINC_800).rounded_lg(),
                                ),
                                stack_tw(
                                    [
                                        m6_empty(style().absolute().top(2).left(3).w(11).h(10).bg(palette::EMERALD_400).rounded_md()),
                                        m6_empty(style().absolute().top(4).left(8).w(11).h(10).bg(palette::ROSE_500).rounded_md().mix_blend_exclusion()),
                                    ],
                                    style().flex_1().h_full().isolate().bg(palette::ZINC_800).rounded_lg(),
                                ),
                            ],
                            style().w_full().flex_1().gap(2).items_stretch(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
            ],
            style().w_full().h_full().p(3).grid_cols(2).grid_rows(2).gap(2.5).bg(palette::ZINC_950).items_stretch(),
        );
        let typed_img = crate::harness::render_iced_element(typed_elem);
        assert_eq!(
            tw_img.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_39_blend_modes"
        );
    }

    #[inline(never)]
    fn assert_typed_matches_tw_page_40() {
        use iss::typed::*;
        let tw_img = crate::harness::render_iced(&page_40_masks());
        let typed_elem: crate::fixtures::ParityElement = grid_tw(
            [
                col_tw(
                    [
                        text_tw("Edge Fades", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        grid_tw(
                            [
                                m6_empty(style().w_full().h_full().bg_linear_to_br().from_color(palette::SKY_400).to_color(palette::INDIGO_600).rounded_lg().mask_b_from_pct(50.0)),
                                m6_empty(style().w_full().h_full().bg_linear_to_br().from_color(palette::EMERALD_400).to_color(palette::TEAL_600).rounded_lg().mask_r_from_pct(40.0)),
                                m6_empty(style().w_full().h_full().bg_linear_to_r().from_color(palette::AMBER_400).to_color(palette::ROSE_500).rounded_lg().mask_x_from_pct(70.0)),
                                m6_empty(style().w_full().h_full().bg_linear_to_b().from_color(palette::VIOLET_400).to_color(palette::FUCHSIA_600).rounded_lg().mask_y_from_pct(60.0)),
                            ],
                            style().w_full().flex_1().grid_cols(2).grid_rows(2).gap(1.5).items_stretch(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Linear / Radial / Conic", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        row_tw(
                            [
                                m6_empty(style().flex_1().h_full().bg_linear_to_r().from_color(palette::SKY_400).to_color(palette::AMBER_300).rounded_lg().mask_linear_deg(45.0).mask_linear_from_pct(40.0).mask_linear_to_pct(90.0)),
                                m6_empty(style().flex_1().h_full().bg_linear_to_br().from_color(palette::ROSE_500).to_color(palette::VIOLET_500).rounded_lg().mask_radial_from_pct(50.0)),
                                m6_empty(style().flex_1().h_full().bg_linear_to_br().from_color(palette::EMERALD_400).to_color(palette::SKY_500).rounded_lg().mask_conic_from_pct(50.0)),
                            ],
                            style().w_full().flex_1().gap(1.5).items_stretch(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Luminance & Clip", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        row_tw(
                            [
                                m6_empty(style().flex_1().h_full().bg_linear_to_r().from_color(palette::AMBER_400).to_color(palette::ROSE_500).rounded_lg().mask_luminance().mask_b_from_color(palette::WHITE).mask_b_from_pct(30.0).mask_b_to_color(palette::BLACK)),
                                m6_empty(style().flex_1().h_full().p(2).border_4().border_color(palette::AMBER_400).bg(palette::SKY_500).rounded_lg().mask_clip_padding().mask_r_from_pct(50.0)),
                            ],
                            style().w_full().flex_1().gap(2).items_stretch(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Size, Pos & Repeat", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        row_tw(
                            [
                                m6_empty(style().flex_1().h_full().bg_linear_to_br().from_color(palette::EMERALD_400).to_color(palette::CYAN_500).rounded_lg().mask_radial_from_pct(60.0).mask_size_px(48, 48).mask_no_repeat().mask_center()),
                                m6_empty(style().flex_1().h_full().bg_linear_to_br().from_color(palette::VIOLET_400).to_color(palette::AMBER_300).rounded_lg().mask_radial_from_pct(55.0).mask_size_px(28, 28).mask_repeat().mask_top_left()),
                            ],
                            style().w_full().flex_1().gap(2).items_stretch(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
            ],
            style().w_full().h_full().p(3).grid_cols(2).grid_rows(2).gap(2.5).bg(palette::ZINC_950).items_stretch(),
        );
        let typed_img = crate::harness::render_iced_element(typed_elem);
        assert_eq!(
            tw_img.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_40_masks"
        );
    }

    #[test]
    fn typed_rust_builder_surface_is_bit_identical_to_tw_surface_m9() {
        assert_typed_matches_tw_page_33();
        assert_typed_matches_tw_page_34();
        assert_typed_matches_tw_page_35();
        assert_typed_matches_tw_page_36();
    }

    #[inline(never)]
    fn assert_typed_matches_tw_page_33() {
        use iss::typed::*;
        let tw_img = crate::harness::render_iced(&page_33_bg_linear_gradients());
        let typed_elem: crate::fixtures::ParityElement = grid_tw(
            [
                col_tw(
                    [
                        text_tw("Linear Directions", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        grid_tw(
                            [
                                m6_empty(style().w_full().h_full().bg_linear_to_r().from_color(palette::INDIGO_500).to_color(palette::EMERALD_500).rounded_lg()),
                                m6_empty(style().w_full().h_full().bg_linear_to_b().from_color(palette::SKY_500).to_color(palette::VIOLET_600).rounded_lg()),
                                m6_empty(style().w_full().h_full().bg_linear_to_br().from_color(palette::ROSE_500).to_color(palette::AMBER_400).rounded_lg()),
                                m6_empty(style().w_full().h_full().bg_linear_to_tr().from_color(palette::CYAN_400).to_color(palette::FUCHSIA_500).rounded_lg()),
                            ],
                            style().w_full().flex_1().grid_cols(2).grid_rows(2).gap(1.5).items_stretch(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Angles & Interp", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        grid_tw(
                            [
                                m6_empty(style().w_full().h_full().bg_linear_deg(45.0).from_color(palette::SKY_500).to_color(palette::ROSE_500).rounded_lg()),
                                m6_empty(style().w_full().h_full().bg_linear_deg(135.0).bg_interp(GradientInterp::Srgb).from_color(palette::INDIGO_500).to_color(palette::EMERALD_400).rounded_lg()),
                                m6_empty(style().w_full().h_full().bg_linear_to_r().bg_interp(GradientInterp::Oklab).from_color(palette::BLUE_500).to_color(palette::AMBER_400).rounded_lg()),
                                m6_empty(style().w_full().h_full().bg_linear_to_r().bg_interp(GradientInterp::Oklch).from_color(palette::ROSE_500).to_color(palette::CYAN_400).rounded_lg()),
                            ],
                            style().w_full().flex_1().grid_cols(2).grid_rows(2).gap(1.5).items_stretch(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Color Stops", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        m6_empty(style().w_full().flex_1().bg_linear_to_r().from_color(palette::INDIGO_500).via_color(palette::SKY_500).to_color(palette::EMERALD_500).rounded_lg()),
                        m6_empty(style().w_full().flex_1().bg_linear_to_r().from_color(palette::ROSE_500).from_pct(20.0).via_color(palette::AMBER_400).via_pct(55.0).to_color(palette::TEAL_400).to_pct(90.0).rounded_lg()),
                        m6_empty(style().w_full().flex_1().bg_linear_to_br().from_color(IssColor::hex(0xF5E027)).via_color(palette::ORANGE_500).to_color(palette::ROSE_600).rounded_2xl()),
                    ],
                    style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Background Clip", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        row_tw(
                            [
                                box_tw(
                                    text_tw("B", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    style().flex_1().h_full().p(2).border_4().border_dashed().border_color(palette::WHITE.with_opacity(0.6)).bg(palette::SKY_500).bg_clip_border().rounded_lg().items_center().justify_center(),
                                ),
                                box_tw(
                                    text_tw("P", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    style().flex_1().h_full().p(2).border_4().border_dashed().border_color(palette::WHITE.with_opacity(0.6)).bg(palette::EMERALD_500).bg_clip_padding().rounded_lg().items_center().justify_center(),
                                ),
                                box_tw(
                                    text_tw("C", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    style().flex_1().h_full().p(2).border_4().border_dashed().border_color(palette::WHITE.with_opacity(0.6)).bg(palette::VIOLET_500).bg_clip_content().rounded_lg().items_center().justify_center(),
                                ),
                            ],
                            style().w_full().flex_1().gap(2).items_stretch(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
            ],
            style().w_full().h_full().p(3).grid_cols(2).grid_rows(2).gap(2.5).bg(palette::ZINC_950).items_stretch(),
        );
        let typed_img = crate::harness::render_iced_element(typed_elem);
        assert_eq!(
            tw_img.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_33_bg_linear_gradients"
        );
    }

    #[inline(never)]
    fn assert_typed_matches_tw_page_34() {
        use iss::typed::*;
        let tw_img = crate::harness::render_iced(&page_34_bg_radial_conic_size_pos());
        let typed_elem: crate::fixtures::ParityElement = grid_tw(
            [
                col_tw(
                    [
                        text_tw("Radial Gradients", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        row_tw(
                            [
                                m6_empty(style().flex_1().h_full().bg_radial().from_color(palette::SKY_400).via_color(palette::INDIGO_600).to_color(palette::ZINC_900).rounded_xl()),
                                m6_empty(style().flex_1().h_full().bg_radial().bg_radial_at(BgCoord::Percent(25.0), BgCoord::Percent(25.0)).from_color(palette::AMBER_300).via_color(palette::ROSE_500).to_color(palette::ZINC_900).rounded_xl()),
                                m6_empty(style().flex_1().h_full().bg_radial().bg_radial_circle().bg_radial_at(BgCoord::Percent(75.0), BgCoord::Percent(50.0)).from_color(palette::EMERALD_400).to_color(palette::ZINC_900).rounded_xl()),
                            ],
                            style().w_full().flex_1().gap(1.5).items_stretch(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Conic Gradients", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        row_tw(
                            [
                                m6_empty(style().flex_1().h_full().bg_conic().from_color(palette::SKY_500).via_color(palette::VIOLET_500).to_color(palette::SKY_500).rounded_xl()),
                                m6_empty(style().flex_1().h_full().bg_conic_deg(180.0).from_color(palette::AMBER_400).via_color(palette::ROSE_500).to_color(palette::AMBER_400).rounded_xl()),
                                m6_empty(style().flex_1().h_full().bg_conic_deg(90.0).bg_conic_at(BgCoord::Percent(50.0), BgCoord::Percent(50.0)).from_color(palette::EMERALD_400).via_color(palette::CYAN_400).to_color(palette::EMERALD_400).rounded_full()),
                            ],
                            style().w_full().flex_1().gap(1.5).items_stretch(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Size & Position", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        row_tw(
                            [
                                m6_empty(style().flex_1().h_full().bg(palette::ZINC_800).bg_radial().from_color(IssColor::hex(0xF5E027)).to_color(palette::ROSE_500).bg_size_px(28, 28).bg_no_repeat().bg_top_left().rounded_lg()),
                                m6_empty(style().flex_1().h_full().bg(palette::ZINC_800).bg_radial().from_color(palette::SKY_400).to_color(palette::INDIGO_600).bg_size_px(28, 28).bg_no_repeat().bg_center().rounded_lg()),
                                m6_empty(style().flex_1().h_full().bg(palette::ZINC_800).bg_radial().from_color(palette::EMERALD_400).to_color(palette::TEAL_700).bg_size_px(28, 28).bg_no_repeat().bg_bottom_right().rounded_lg()),
                            ],
                            style().w_full().flex_1().gap(1.5).items_stretch(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Repeat & Origin", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        grid_tw(
                            [
                                m6_empty(style().w_full().h_full().bg(palette::ZINC_800).bg_linear_to_br().from_color(palette::SKY_500).to_color(palette::INDIGO_600).bg_size_px(20, 20).bg_repeat().rounded_md()),
                                m6_empty(style().w_full().h_full().bg(palette::ZINC_800).bg_linear_to_r().from_color(palette::AMBER_400).to_color(palette::ROSE_500).bg_size_px(24, 20).bg_repeat_x().bg_top().rounded_md()),
                                m6_empty(style().w_full().h_full().bg(palette::ZINC_800).bg_linear_to_b().from_color(palette::EMERALD_400).to_color(palette::CYAN_500).bg_size_px(24, 16).bg_repeat_y().bg_left().rounded_md()),
                                m6_empty(style().w_full().h_full().border_4().border_color(palette::WHITE.with_opacity(0.3)).p(2).bg_linear_to_r().from_color(palette::VIOLET_500).to_color(palette::FUCHSIA_500).bg_origin_content().bg_clip_content().rounded_md()),
                            ],
                            style().w_full().flex_1().grid_cols(2).grid_rows(2).gap(1.5).items_stretch(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
            ],
            style().w_full().h_full().p(3).grid_cols(2).grid_rows(2).gap(2.5).bg(palette::ZINC_950).items_stretch(),
        );
        let typed_img = crate::harness::render_iced_element(typed_elem);
        assert_eq!(
            tw_img.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_34_bg_radial_conic_size_pos"
        );
    }

    #[inline(never)]
    fn assert_typed_matches_tw_page_35() {
        use iss::typed::*;
        let tw_img = crate::harness::render_iced(&page_35_border_styles_logical());
        let typed_elem: crate::fixtures::ParityElement = grid_tw(
            [
                col_tw(
                    [
                        text_tw("Border Styles", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        grid_tw(
                            [
                                m6_empty(style().w_full().h_full().border_2().border_solid().border_color(palette::SKY_400).bg(palette::ZINC_800).rounded_md()),
                                m6_empty(style().w_full().h_full().border_2().border_dashed().border_color(palette::EMERALD_400).bg(palette::ZINC_800).rounded_md()),
                                m6_empty(style().w_full().h_full().border_2().border_dotted().border_color(palette::AMBER_400).bg(palette::ZINC_800).rounded_md()),
                                m6_empty(style().w_full().h_full().border_4().border_double().border_color(palette::ROSE_400).bg(palette::ZINC_800).rounded_md()),
                            ],
                            style().w_full().flex_1().grid_cols(2).grid_rows(2).gap(1.5).items_stretch(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Per-Side Colors", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        row_tw(
                            [
                                m6_empty(style().flex_1().h_full().border_4().border_t_color(palette::ROSE_500).border_r_color(palette::SKY_500).border_b_color(palette::EMERALD_500).border_l_color(palette::AMBER_400).bg(palette::ZINC_800)),
                                m6_empty(style().flex_1().h_full().border_4().border_t_color(palette::VIOLET_400).border_r_color(palette::CYAN_400).border_b_color(IssColor::hex(0xF5E027)).border_l_color(palette::ROSE_400).bg(palette::ZINC_800).rounded_xl()),
                                m6_empty(style().flex_1().h_full().border_4().border_x_color(palette::SKY_400).border_y_color(palette::EMERALD_400).bg(palette::ZINC_800).rounded_lg()),
                            ],
                            style().w_full().flex_1().gap(2).items_stretch(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Logical & 4xl", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        row_tw(
                            [
                                m6_empty(style().flex_1().h_full().border_s_4().border_e_2().border_color(palette::SKY_400).bg(palette::ZINC_800).rounded_s_xl().rounded_e_sm()),
                                m6_empty(style().flex_1().h_full().border_2().border_color(palette::EMERALD_400).bg(palette::ZINC_800).rounded_ss_2xl().rounded_ee_2xl()),
                                m6_empty(style().flex_1().h_full().border_4().border_none().bg(palette::VIOLET_600).rounded_4xl()),
                            ],
                            style().w_full().flex_1().gap(2).items_stretch(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Divide Styles", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        row_tw(
                            [
                                col_tw(
                                    [
                                        m6_empty(style().w_full().flex_1()),
                                        m6_empty(style().w_full().flex_1()),
                                        m6_empty(style().w_full().flex_1()),
                                    ],
                                    style().flex_1().h_full().bg(palette::ZINC_800).rounded_lg().divide_y_2().divide_dashed().divide_color(palette::SKY_400),
                                ),
                                col_tw(
                                    [
                                        m6_empty(style().w_full().flex_1()),
                                        m6_empty(style().w_full().flex_1()),
                                        m6_empty(style().w_full().flex_1()),
                                    ],
                                    style().flex_1().h_full().bg(palette::ZINC_800).rounded_lg().divide_y_2().divide_dotted().divide_color(palette::AMBER_400),
                                ),
                                col_tw(
                                    [
                                        m6_empty(style().w_full().flex_1()),
                                        m6_empty(style().w_full().flex_1()),
                                    ],
                                    style().flex_1().h_full().bg(palette::ZINC_800).rounded_lg().divide_y_4().divide_double().divide_color(palette::ROSE_400),
                                ),
                            ],
                            style().w_full().flex_1().gap(1.5).items_stretch(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
            ],
            style().w_full().h_full().p(3).grid_cols(2).grid_rows(2).gap(2.5).bg(palette::ZINC_950).items_stretch(),
        );
        let typed_img = crate::harness::render_iced_element(typed_elem);
        assert_eq!(
            tw_img.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_35_border_styles_logical"
        );
    }

    #[inline(never)]
    fn assert_typed_matches_tw_page_36() {
        use iss::typed::*;
        let tw_img = crate::harness::render_iced(&page_36_outlines());
        let typed_elem: crate::fixtures::ParityElement = grid_tw(
            [
                col_tw(
                    [
                        text_tw("Outline Widths", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        grid_tw(
                            [
                                m6_empty(style().w_full().h_full().bg(palette::ZINC_800).rounded_md().outline().outline_color(palette::SKY_400)),
                                m6_empty(style().w_full().h_full().bg(palette::ZINC_800).rounded_md().outline_2().outline_color(palette::EMERALD_400)),
                                m6_empty(style().w_full().h_full().bg(palette::ZINC_800).rounded_md().outline_4().outline_color(IssColor::hex(0xF5E027))),
                                m6_empty(style().w_full().h_full().bg(palette::ZINC_800).rounded_md().outline_4().outline_none().outline_color(palette::ROSE_400)),
                            ],
                            style().w_full().flex_1().grid_cols(2).grid_rows(2).gap(3).p(1).items_stretch(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(2).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Outline Styles", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        grid_tw(
                            [
                                m6_empty(style().w_full().h_full().bg(palette::ZINC_800).rounded_md().outline_2().outline_solid().outline_color(palette::SKY_400)),
                                m6_empty(style().w_full().h_full().bg(palette::ZINC_800).rounded_md().outline_2().outline_dashed().outline_color(palette::EMERALD_400)),
                                m6_empty(style().w_full().h_full().bg(palette::ZINC_800).rounded_md().outline_2().outline_dotted().outline_color(palette::AMBER_400)),
                                m6_empty(style().w_full().h_full().bg(palette::ZINC_800).rounded_md().outline_4().outline_double().outline_color(palette::ROSE_400)),
                            ],
                            style().w_full().flex_1().grid_cols(2).grid_rows(2).gap(3).p(1).items_stretch(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(2).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Outline Offsets", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        grid_tw(
                            [
                                m6_empty(style().w_full().h_full().bg(palette::ZINC_800).rounded_lg().outline_2().outline_color(palette::SKY_400).outline_offset_0()),
                                m6_empty(style().w_full().h_full().bg(palette::ZINC_800).rounded_lg().outline_2().outline_color(palette::EMERALD_400).outline_offset_2()),
                                m6_empty(style().w_full().h_full().bg(palette::ZINC_800).rounded_lg().outline_2().outline_color(palette::AMBER_400).outline_offset_4()),
                                m6_empty(style().w_full().h_full().bg(palette::ZINC_800).rounded_lg().outline_2().outline_color(palette::ROSE_400).outline_offset(-2.0)),
                            ],
                            style().w_full().flex_1().grid_cols(2).grid_rows(2).gap(3.5).p(1.5).items_stretch(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(2).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Zero Layout Shift", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        row_tw(
                            [
                                m6_empty(style().w(10).h(10).bg(palette::SKY_500).rounded_lg()),
                                m6_empty(style().w(10).h(10).bg(palette::EMERALD_500).rounded_xl().outline_4().outline_color(IssColor::hex(0xF5E027)).outline_offset_2()),
                                m6_empty(style().w(10).h(10).bg(palette::VIOLET_500).rounded_full().outline_2().outline_color(palette::CYAN_400).outline_offset_2()),
                            ],
                            style().w_full().flex_1().gap(3).p(2).items_center().justify_center(),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(2).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
            ],
            style().w_full().h_full().p(3).grid_cols(2).grid_rows(2).gap(2.5).bg(palette::ZINC_950).items_stretch(),
        );
        let typed_img = crate::harness::render_iced_element(typed_elem);
        assert_eq!(
            tw_img.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_36_outlines"
        );
    }

    #[test]
    fn typed_rust_builder_surface_is_bit_identical_to_tw_surface_m8() {
        assert_typed_matches_tw_page_28();
        assert_typed_matches_tw_page_29();
        assert_typed_matches_tw_page_30();
        assert_typed_matches_tw_page_31();
        assert_typed_matches_tw_page_32();
    }
