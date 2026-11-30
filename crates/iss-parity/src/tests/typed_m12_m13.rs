//! Dual-surface bit-identity tests for M12 and M13 (Pages 44-49).

use super::typed_m9_m11::{assert_typed_matches_tw_page_41, assert_typed_matches_tw_page_42, assert_typed_matches_tw_page_43};
use crate::fixtures::*;
use super::typed_m6_m8::m6_empty;

    #[inline(never)]
    pub(super) fn assert_typed_matches_tw_page_47() {
        use iced::widget::Space;
        use iss::typed::*;

        let tw_img = crate::harness::render_iced(&page_47_animations_transitions());
        let card = || {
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
        let ctx_spin_1 = IssContext::new(480.0).with_animation_time(0.125);
        let ctx_spin_2 = IssContext::new(480.0).with_animation_time(0.25);
        let ctx_pulse = IssContext::new(480.0).with_animation_time(1.0);
        let ctx_ping = IssContext::new(480.0).with_animation_time(0.5);
        let ctx_bounce = IssContext::new(480.0).with_animation_time(0.25);

        let tr1 = interpolate_styles(
            style()
                .w(16)
                .h(8)
                .bg(palette::SKY_500)
                .rounded_sm()
                .opacity(100)
                .transition_all()
                .duration(400)
                .ease_in_out(),
            style()
                .w(44)
                .h(8)
                .bg(palette::EMERALD_500)
                .rounded_xl()
                .opacity(75)
                .transition_all()
                .duration(400)
                .ease_in_out(),
            200.0,
        );
        let tr2 = interpolate_styles(
            style()
                .w(20)
                .h(8)
                .bg(palette::ROSE_500)
                .rounded_md()
                .transition_all()
                .duration(400)
                .ease_out(),
            style()
                .w(44)
                .h(8)
                .bg(palette::AMBER_400)
                .rounded_2xl()
                .transition_all()
                .duration(400)
                .ease_out(),
            200.0,
        );

        let typed_elem = grid_tw(
            [
                col_tw(
                    [
                        text_tw(
                            "animate-spin (0.125s / 0.25s)",
                            style().text_xs().font_semibold().text_color(palette::ZINC_400),
                        )
                        .into(),
                        row_tw(
                            [
                                box_tw(
                                    text_tw("45", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    ctx_spin_1.resolve(
                                        style()
                                            .w(12)
                                            .h(12)
                                            .bg(palette::SKY_500)
                                            .border_t_4()
                                            .border_color(palette::WHITE)
                                            .rounded_lg()
                                            .items_center()
                                            .justify_center()
                                            .animate_spin(),
                                    ),
                                ),
                                box_tw(
                                    text_tw("90", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    ctx_spin_2.resolve(
                                        style()
                                            .w(12)
                                            .h(12)
                                            .bg(palette::VIOLET_500)
                                            .border_t_4()
                                            .border_color(palette::AMBER_300)
                                            .rounded_lg()
                                            .items_center()
                                            .justify_center()
                                            .animate_spin(),
                                    ),
                                ),
                            ],
                            style().w_full().flex_1().gap(6).px(2).items_center().justify_around(),
                        ),
                    ],
                    card(),
                ),
                col_tw(
                    [
                        text_tw(
                            "animate-pulse & animate-ping",
                            style().text_xs().font_semibold().text_color(palette::ZINC_400),
                        )
                        .into(),
                        row_tw(
                            [
                                box_tw(
                                    text_tw("50%", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    ctx_pulse.resolve(
                                        style()
                                            .w(16)
                                            .h(12)
                                            .bg(palette::EMERALD_500)
                                            .rounded_lg()
                                            .items_center()
                                            .justify_center()
                                            .animate_pulse(),
                                    ),
                                ),
                                box_tw(
                                    Space::new(0, 0),
                                    ctx_ping.resolve(
                                        style()
                                            .w(10)
                                            .h(10)
                                            .bg(palette::SKY_400)
                                            .rounded_full()
                                            .animate_ping(),
                                    ),
                                ),
                            ],
                            style().w_full().flex_1().gap(4).px(2).items_center().justify_around(),
                        ),
                    ],
                    card(),
                ),
                col_tw(
                    [
                        text_tw(
                            "animate-bounce (0.25s)",
                            style().text_xs().font_semibold().text_color(palette::ZINC_400),
                        )
                        .into(),
                        row_tw(
                            [
                                box_tw(
                                    text_tw("REF", style().text_xs().font_bold().text_color(palette::ZINC_400)),
                                    style()
                                        .w(12)
                                        .h(12)
                                        .bg(palette::ZINC_800)
                                        .border()
                                        .border_color(palette::ZINC_700)
                                        .rounded_lg()
                                        .items_center()
                                        .justify_center()
                                        .animate_none(),
                                ),
                                box_tw(
                                    text_tw("BNC", style().text_xs().font_bold().text_color(palette::ZINC_950)),
                                    ctx_bounce.resolve(
                                        style()
                                            .w(12)
                                            .h(12)
                                            .bg(palette::AMBER_500)
                                            .rounded_lg()
                                            .items_center()
                                            .justify_center()
                                            .animate_bounce(),
                                    ),
                                ),
                            ],
                            style().w_full().flex_1().gap(5).px(2).items_center().justify_around(),
                        ),
                    ],
                    card(),
                ),
                col_tw(
                    [
                        text_tw(
                            "transition-all (200ms / 400ms)",
                            style().text_xs().font_semibold().text_color(palette::ZINC_400),
                        )
                        .into(),
                        col_tw(
                            [
                                box_tw(Space::new(0, 0), tr1),
                                box_tw(Space::new(0, 0), tr2),
                            ],
                            style().w_full().flex_1().gap(2).justify_center(),
                        ),
                    ],
                    card(),
                ),
            ],
            style()
                .w_full()
                .h_full()
                .p(3)
                .grid_cols(2)
                .grid_rows(2)
                .gap(2.5)
                .bg(palette::ZINC_950)
                .items_stretch(),
        );
        let typed_img = crate::harness::render_iced_element(typed_elem);
        assert_eq!(
            tw_img.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_47_animations_transitions"
        );
    }

    #[inline(never)]
    pub(super) fn assert_typed_matches_tw_page_48() {
        use iss::typed::*;

        let tw_img = crate::harness::render_iced(&page_48_svg_fill_stroke());
        let circle_scene = SvgScene::new(24.0, 24.0).circle(12.0, 12.0, 9.0);
        let rrect_scene = SvgScene::new(24.0, 24.0).rounded_rect(3.0, 4.0, 18.0, 16.0, 3.0, 3.0);
        let star_scene = SvgScene::new(24.0, 24.0).polygon(vec![
            (12.0, 2.0),
            (15.0, 9.0),
            (22.0, 9.0),
            (16.5, 13.5),
            (18.5, 21.0),
            (12.0, 16.5),
            (5.5, 21.0),
            (7.5, 13.5),
            (2.0, 9.0),
            (9.0, 9.0),
        ]);
        let check_path = SvgScene::new(24.0, 24.0)
            .line_cap(SvgLineCap::Round)
            .line_join(SvgLineJoin::Round)
            .path("M4 12 L10 18 L20 6");
        let wave_path = SvgScene::new(24.0, 24.0)
            .line_cap(SvgLineCap::Round)
            .path("M3 16 C7 4, 11 4, 12 12 Q16 20, 21 8");
        let diamond_scene = SvgScene::new(24.0, 24.0)
            .line_join(SvgLineJoin::Miter)
            .polygon(vec![(12.0, 3.0), (21.0, 12.0), (12.0, 21.0), (3.0, 12.0)]);
        let shield_path = SvgScene::new(24.0, 24.0)
            .line_join(SvgLineJoin::Round)
            .path("M12 3 L20 6 V12 C20 16.8 16.4 20.2 12 21.5 C7.6 20.2 4 16.8 4 12 V6 Z");
        let tri_scene = SvgScene::new(24.0, 24.0)
            .line_join(SvgLineJoin::Round)
            .polygon(vec![(12.0, 3.0), (21.0, 19.0), (3.0, 19.0)]);
        let spark_scene = SvgScene::new(24.0, 24.0)
            .line_cap(SvgLineCap::Round)
            .line_join(SvgLineJoin::Round)
            .polyline(vec![
                (2.0, 18.0),
                (7.0, 11.0),
                (12.0, 15.0),
                (17.0, 6.0),
                (22.0, 9.0),
            ]);
        let ring_path = SvgScene::new(24.0, 24.0)
            .fill_rule(SvgFillRule::EvenOdd)
            .circle(12.0, 12.0, 9.0)
            .line(7.0, 12.0, 17.0, 12.0);
        let moon_arc_path = SvgScene::new(24.0, 24.0)
            .line_cap(SvgLineCap::Round)
            .line_join(SvgLineJoin::Round)
            .path("M21 12.79A9 9 0 1111.21 3 7 7 0 0021 12.79z");
        let card = || {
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

        let typed_elem = grid_tw(
            [
                col_tw(
                    [
                        text_tw(
                            "SVG Fill & Alpha",
                            style().text_xs().font_semibold().text_color(palette::ZINC_400),
                        )
                        .into(),
                        row_tw(
                            [
                                svg_tw(
                                    circle_scene.clone(),
                                    style().w(12).h(12).fill(palette::SKY_500).stroke_none(),
                                ),
                                svg_tw(
                                    rrect_scene.clone(),
                                    style()
                                        .w(12)
                                        .h(12)
                                        .fill(palette::AMBER_400.alpha(70))
                                        .stroke(palette::SLATE_900)
                                        .stroke_2(),
                                ),
                                svg_tw(
                                    star_scene,
                                    style()
                                        .w(12)
                                        .h(12)
                                        .text_color(palette::ROSE_400)
                                        .fill_current()
                                        .stroke_none(),
                                ),
                            ],
                            style().w_full().flex_1().gap(3).px(1).items_center().justify_around(),
                        ),
                    ],
                    card(),
                ),
                col_tw(
                    [
                        text_tw(
                            "Stroke Widths (1 / 2 / 3px)",
                            style().text_xs().font_semibold().text_color(palette::ZINC_400),
                        )
                        .into(),
                        row_tw(
                            [
                                svg_tw(
                                    check_path,
                                    style().w(12).h(12).fill_none().stroke(palette::EMERALD_500).stroke_1(),
                                ),
                                svg_tw(
                                    wave_path,
                                    style().w(12).h(12).fill_none().stroke(palette::SKY_400).stroke_2(),
                                ),
                                svg_tw(
                                    diamond_scene,
                                    style()
                                        .w(12)
                                        .h(12)
                                        .fill_none()
                                        .stroke(palette::AMBER_400)
                                        .stroke_width_px(3),
                                ),
                            ],
                            style().w_full().flex_1().gap(3).px(1).items_center().justify_around(),
                        ),
                    ],
                    card(),
                ),
                col_tw(
                    [
                        text_tw(
                            "Combined Fill + Stroke",
                            style().text_xs().font_semibold().text_color(palette::ZINC_400),
                        )
                        .into(),
                        row_tw(
                            [
                                svg_tw(
                                    shield_path,
                                    style()
                                        .w(12)
                                        .h(12)
                                        .fill(palette::VIOLET_500)
                                        .stroke(palette::WHITE)
                                        .stroke_2(),
                                ),
                                svg_tw(
                                    tri_scene,
                                    style()
                                        .w(12)
                                        .h(12)
                                        .fill(palette::EMERALD_500.alpha(80))
                                        .stroke(palette::SLATE_900)
                                        .stroke_width_px(3),
                                ),
                                svg_tw(
                                    spark_scene,
                                    style().w(12).h(12).fill_none().stroke(palette::ROSE_400).stroke_2(),
                                ),
                            ],
                            style().w_full().flex_1().gap(3).px(1).items_center().justify_around(),
                        ),
                    ],
                    card(),
                ),
                col_tw(
                    [
                        text_tw(
                            "Current, Transparent & Hex",
                            style().text_xs().font_semibold().text_color(palette::ZINC_400),
                        )
                        .into(),
                        row_tw(
                            [
                                svg_tw(
                                    ring_path,
                                    style()
                                        .w(12)
                                        .h(12)
                                        .fill_current()
                                        .stroke(palette::SLATE_900)
                                        .stroke_1(),
                                ),
                                svg_tw(
                                    moon_arc_path,
                                    style()
                                        .w(12)
                                        .h(12)
                                        .fill_transparent()
                                        .stroke(palette::INDIGO_400)
                                        .stroke_2(),
                                ),
                                svg_tw(
                                    rrect_scene,
                                    style()
                                        .w(12)
                                        .h(12)
                                        .fill(IssColor::hex(0xf59e0b))
                                        .stroke(IssColor::hex(0x0f172a))
                                        .stroke_2(),
                                ),
                            ],
                            style()
                                .w_full()
                                .flex_1()
                                .gap(3)
                                .px(1)
                                .items_center()
                                .justify_around()
                                .text_color(palette::CYAN_400),
                        ),
                    ],
                    card(),
                ),
            ],
            style()
                .w_full()
                .h_full()
                .p(3)
                .grid_cols(2)
                .grid_rows(2)
                .gap(2.5)
                .bg(palette::ZINC_950)
                .items_stretch(),
        );
        let typed_img = crate::harness::render_iced_element(typed_elem);
        assert_eq!(
            tw_img.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_48_svg_fill_stroke"
        );
    }

    #[inline(never)]
    pub(super) fn assert_typed_matches_tw_page_49() {
        use iss::typed::*;

        let tw_img = crate::harness::render_iced(&page_49_accessibility_sr_only());
        let card = || {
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
        let resp_narrow = IssViewport::new(480.0);
        let resp_wide = IssViewport::new(720.0);

        let typed_elem = grid_tw(
            [
                col_tw(
                    [
                        text_tw(
                            "sr-only Zero Footprint",
                            style().text_xs().font_semibold().text_color(palette::ZINC_400),
                        )
                        .into(),
                        row_tw(
                            [
                                box_tw(
                                    text_tw("Left", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    style().px(3).py(1.5).bg(palette::SKY_500).rounded_md(),
                                ),
                                text_tw("Hidden screen reader label", style().sr_only()).into(),
                                box_tw(
                                    text_tw("Secret", style().text_xs().text_color(palette::WHITE)),
                                    style().w(20).h(10).bg(palette::ROSE_500).sr_only(),
                                ),
                                box_tw(
                                    text_tw("Right", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    style().px(3).py(1.5).bg(palette::EMERALD_500).rounded_md(),
                                ),
                            ],
                            style().w_full().flex_1().gap(2).items_center(),
                        ),
                    ],
                    card(),
                ),
                col_tw(
                    [
                        text_tw(
                            "not-sr-only Restored",
                            style().text_xs().font_semibold().text_color(palette::ZINC_400),
                        )
                        .into(),
                        row_tw(
                            [
                                box_tw(
                                    text_tw("Shown", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    style()
                                        .sr_only()
                                        .not_sr_only()
                                        .px(3)
                                        .py(1.5)
                                        .bg(palette::VIOLET_500)
                                        .rounded_md(),
                                ),
                                text_tw(
                                    "Visible Text",
                                    style()
                                        .sr_only()
                                        .not_sr_only()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(palette::SKY_300),
                                )
                                .into(),
                            ],
                            style().w_full().flex_1().gap(2).items_center(),
                        ),
                    ],
                    card(),
                ),
                col_tw(
                    [
                        text_tw(
                            "sr-only sm:not-sr-only",
                            style().text_xs().font_semibold().text_color(palette::ZINC_400),
                        )
                        .into(),
                        col_tw(
                            [
                                row_tw(
                                    [
                                        box_tw(
                                            text_tw("Base", style().text_xs().font_semibold().text_color(palette::ZINC_300)),
                                            style()
                                                .px(2)
                                                .py(1)
                                                .bg(palette::ZINC_800)
                                                .border()
                                                .border_color(palette::ZINC_700)
                                                .rounded_md(),
                                        ),
                                        text_tw(
                                            "Settings",
                                            resp_narrow.resolve(
                                                style()
                                                    .sr_only()
                                                    .sm(|s| s.not_sr_only())
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(palette::AMBER_300),
                                            ),
                                        )
                                        .into(),
                                        box_tw(
                                            text_tw("", style().text_xs()),
                                            style().w(3).h(3).bg(palette::SKY_400).rounded_full(),
                                        ),
                                    ],
                                    style().w_full().gap(2).items_center(),
                                ),
                                row_tw(
                                    [
                                        box_tw(
                                            text_tw("SM+", style().text_xs().font_semibold().text_color(palette::ZINC_300)),
                                            style()
                                                .px(2)
                                                .py(1)
                                                .bg(palette::ZINC_800)
                                                .border()
                                                .border_color(palette::ZINC_700)
                                                .rounded_md(),
                                        ),
                                        text_tw(
                                            "Settings",
                                            resp_wide.resolve(
                                                style()
                                                    .sr_only()
                                                    .sm(|s| s.not_sr_only())
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(palette::EMERALD_400),
                                            ),
                                        )
                                        .into(),
                                        box_tw(
                                            text_tw("", style().text_xs()),
                                            style().w(3).h(3).bg(palette::EMERALD_400).rounded_full(),
                                        ),
                                    ],
                                    style().w_full().gap(2).items_center(),
                                ),
                            ],
                            style().w_full().flex_1().gap(2).justify_center(),
                        ),
                    ],
                    card(),
                ),
                col_tw(
                    [
                        text_tw(
                            "forced-color-adjust",
                            style().text_xs().font_semibold().text_color(palette::ZINC_400),
                        )
                        .into(),
                        row_tw(
                            [
                                box_tw(
                                    text_tw("None", style().text_xs().font_bold().text_color(palette::ZINC_950)),
                                    style()
                                        .px(3)
                                        .py(2)
                                        .bg(palette::AMBER_500)
                                        .border_2()
                                        .border_color(palette::AMBER_300)
                                        .rounded_lg()
                                        .forced_color_adjust_none(),
                                ),
                                box_tw(
                                    text_tw("Auto", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    style()
                                        .px(3)
                                        .py(2)
                                        .bg(palette::INDIGO_500)
                                        .border_2()
                                        .border_color(palette::INDIGO_300)
                                        .rounded_lg()
                                        .forced_color_adjust_auto(),
                                ),
                            ],
                            style().w_full().flex_1().gap(2.5).items_center().justify_around(),
                        ),
                    ],
                    card(),
                ),
            ],
            style()
                .w_full()
                .h_full()
                .p(3)
                .grid_cols(2)
                .grid_rows(2)
                .gap(2.5)
                .bg(palette::ZINC_950)
                .items_stretch(),
        );
        let typed_img = crate::harness::render_iced_element(typed_elem);
        assert_eq!(
            tw_img.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_49_accessibility_sr_only"
        );
    }

    #[test]
    fn typed_rust_builder_surface_is_bit_identical_to_tw_surface_m12() {
        assert_typed_matches_tw_page_44();
        assert_typed_matches_tw_page_45();
        assert_typed_matches_tw_page_46();
    }

    #[inline(never)]
    fn assert_typed_matches_tw_page_44() {
        use iss::typed::*;
        let tw_img = crate::harness::render_iced(&page_44_tables());
        let card = || style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl();
        let hdr_c = || style().border().border_color(palette::ZINC_600).p(1.5).text_left();
        let cell_c = || style().border().border_color(palette::ZINC_600).p(1).text_left();
        let td_t = |s: &'static str, c: IssColor| text_tw(s, style().text_xs().text_color(c));
        let bar = |w: i32, c: IssColor| m6_empty(style().w(w).h(2.5).bg(c).rounded_sm());
        let fbar = |c: IssColor| m6_empty(style().w_full().h(3).bg(c.with_opacity(0.4)).rounded_sm());

        let typed_elem: crate::fixtures::ParityElement = grid_tw(
            [
                col_tw(
                    [table_with_caption_tw(
                        table_caption_tw(
                            text_tw("Fixed Top", style().text_xs().font_semibold().text_color(palette::SKY_400)),
                            style().caption_top().pb(1.5).text_left(),
                        ),
                        [
                            table_row_tw(
                                [
                                    table_header_cell_tw(bar(8, palette::SKY_400), hdr_c()),
                                    table_header_cell_tw(bar(8, palette::INDIGO_400), hdr_c()),
                                    table_header_cell_tw(bar(8, palette::VIOLET_400), hdr_c()),
                                ],
                                style().bg(palette::ZINC_800),
                            ),
                            table_row_tw(
                                [
                                    table_cell_tw(td_t("A1", palette::ZINC_200), cell_c()),
                                    table_cell_tw(td_t("B1", palette::ZINC_200), cell_c()),
                                    table_cell_tw(td_t("C1", palette::ZINC_200), cell_c()),
                                ],
                                style().bg(palette::ZINC_900),
                            ),
                            table_row_tw(
                                [
                                    table_cell_tw(td_t("A2", palette::ZINC_300), cell_c()),
                                    table_cell_tw(td_t("B2", palette::ZINC_300), cell_c()),
                                    table_cell_tw(td_t("C2", palette::ZINC_300), cell_c()),
                                ],
                                style().bg(palette::ZINC_950),
                            ),
                        ],
                        style().w_full().table_fixed().border_collapse().caption_top(),
                    )],
                    card(),
                ),
                col_tw(
                    [table_with_caption_tw(
                        table_caption_tw(
                            text_tw("Auto Bottom", style().text_xs().font_semibold().text_color(palette::EMERALD_400)),
                            style().caption_bottom().pt(1.5).text_left(),
                        ),
                        [
                            table_row_tw(
                                [
                                    table_header_cell_tw(bar(4, palette::EMERALD_400), hdr_c()),
                                    table_header_cell_tw(bar(20, palette::TEAL_400), hdr_c()),
                                    table_header_cell_tw(bar(5, palette::CYAN_400), hdr_c()),
                                ],
                                style().bg(palette::ZINC_800),
                            ),
                            table_row_tw(
                                [
                                    table_cell_tw(td_t("1", palette::ZINC_200), cell_c()),
                                    table_cell_tw(td_t("Auto Wide", palette::ZINC_200), cell_c()),
                                    table_cell_tw(td_t("Y", palette::EMERALD_300), cell_c()),
                                ],
                                style().bg(palette::ZINC_900),
                            ),
                            table_row_tw(
                                [
                                    table_cell_tw(td_t("2", palette::ZINC_300), cell_c()),
                                    table_cell_tw(td_t("Measured", palette::ZINC_300), cell_c()),
                                    table_cell_tw(td_t("Y", palette::EMERALD_300), cell_c()),
                                ],
                                style().bg(palette::ZINC_950),
                            ),
                        ],
                        style().w_full().table_auto().border_collapse().caption_bottom(),
                    )],
                    card(),
                ),
                col_tw(
                    [
                        text_tw("Spacing-2", style().text_xs().font_semibold().text_color(palette::AMBER_400)).into(),
                        table_tw(
                            [
                                table_row_tw(
                                    [
                                        table_cell_tw(fbar(palette::SKY_300), style().bg(palette::SKY_600).border().border_color(palette::SKY_400).p(1.5)),
                                        table_cell_tw(fbar(palette::INDIGO_300), style().bg(palette::INDIGO_600).border().border_color(palette::INDIGO_400).p(1.5)),
                                    ],
                                    style(),
                                ),
                                table_row_tw(
                                    [
                                        table_cell_tw(fbar(palette::EMERALD_300), style().bg(palette::EMERALD_600).border().border_color(palette::EMERALD_400).p(1.5)),
                                        table_cell_tw(fbar(palette::VIOLET_300), style().bg(palette::VIOLET_600).border().border_color(palette::VIOLET_400).p(1.5)),
                                    ],
                                    style(),
                                ),
                            ],
                            style().w_full().table_fixed().border_separate().border_spacing(2).bg(palette::ZINC_950).border().border_color(palette::ZINC_700),
                        ),
                    ],
                    card(),
                ),
                col_tw(
                    [
                        text_tw("Spacing X-3 Y-1", style().text_xs().font_semibold().text_color(palette::ROSE_400)).into(),
                        table_tw(
                            [
                                table_row_tw(
                                    [
                                        table_cell_tw(fbar(palette::ROSE_300), style().bg(palette::ROSE_600).border().border_color(palette::ROSE_400).p(1.5)),
                                        table_cell_tw(fbar(palette::AMBER_300), style().bg(palette::AMBER_600).border().border_color(palette::AMBER_400).p(1.5)),
                                    ],
                                    style(),
                                ),
                                table_row_tw(
                                    [
                                        table_cell_tw(fbar(palette::TEAL_300), style().bg(palette::TEAL_600).border().border_color(palette::TEAL_400).p(1.5)),
                                        table_cell_tw(fbar(palette::CYAN_300), style().bg(palette::CYAN_600).border().border_color(palette::CYAN_400).p(1.5)),
                                    ],
                                    style(),
                                ),
                            ],
                            style().w_full().table_fixed().border_separate().border_spacing_x(3).border_spacing_y(1).bg(palette::ZINC_950).border().border_color(palette::ZINC_700),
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
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_44_tables"
        );
    }

    #[inline(never)]
    fn assert_typed_matches_tw_page_45() {
        use iss::typed::*;
        let tw_img = crate::harness::render_iced(&page_45_transforms_2d());
        let card = || style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl();
        let hdr = |t: &'static str| text_tw(t, style().text_xs().font_semibold().text_color(palette::ZINC_400)).into();

        let typed_elem: crate::fixtures::ParityElement = grid_tw(
            [
                col_tw(
                    [
                        hdr("Translate"),
                        row_tw(
                            [
                                box_tw(m6_empty(style().w(10).h(10).bg(palette::SKY_500).rounded_md().translate_x(4)), style().w(10).h(10).bg(palette::ZINC_800).rounded_md()),
                                box_tw(m6_empty(style().w(10).h(10).bg(palette::EMERALD_500).rounded_md().translate_y(-2)), style().w(10).h(10).bg(palette::ZINC_800).rounded_md()),
                                box_tw(m6_empty(style().w(10).h(10).bg(palette::AMBER_400).rounded_md().translate_frac(1, 2)), style().w(10).h(10).bg(palette::ZINC_800).rounded_md()),
                            ],
                            style().w_full().flex_1().gap(4).px(2).items_center().justify_around(),
                        ),
                    ],
                    card(),
                ),
                col_tw(
                    [
                        hdr("Rotate & Origin"),
                        row_tw(
                            [
                                m6_empty(style().w(9).h(9).bg(palette::SKY_500).rounded_md().rotate(12).origin_center()),
                                m6_empty(style().w(9).h(9).bg(palette::ROSE_500).rounded_md().rotate(-45).origin_center()),
                                m6_empty(style().w(9).h(9).bg(palette::EMERALD_500).rounded_md().rotate(12).origin_top_left()),
                                m6_empty(style().w(9).h(9).bg(palette::VIOLET_500).rounded_md().rotate(-12).origin_bottom_right()),
                            ],
                            style().w_full().flex_1().gap(3).px(2).items_center().justify_around(),
                        ),
                    ],
                    card(),
                ),
                col_tw(
                    [
                        hdr("Scale"),
                        row_tw(
                            [
                                m6_empty(style().w(10).h(10).bg(palette::SKY_500).rounded_lg().scale(75)),
                                m6_empty(style().w(10).h(10).bg(palette::EMERALD_500).rounded_lg().scale(110)),
                                m6_empty(style().w(10).h(10).bg(palette::AMBER_400).rounded_lg().scale_x(125)),
                            ],
                            style().w_full().flex_1().gap(4).px(2).items_center().justify_around(),
                        ),
                    ],
                    card(),
                ),
                col_tw(
                    [
                        hdr("Skew & Combined"),
                        row_tw(
                            [
                                m6_empty(style().w(10).h(10).bg(palette::FUCHSIA_500).rounded_md().skew_x(12)),
                                m6_empty(style().w(10).h(10).bg(palette::CYAN_500).rounded_md().skew_y(-6)),
                                m6_empty(style().w(10).h(10).bg(palette::INDIGO_500).rounded_md().translate_x(2).rotate(6).scale(95)),
                            ],
                            style().w_full().flex_1().gap(4).px(2).items_center().justify_around(),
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
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_45_transforms_2d"
        );
    }

    #[inline(never)]
    fn assert_typed_matches_tw_page_46() {
        use iss::typed::*;
        let tw_img = crate::harness::render_iced(&page_46_transforms_3d_zoom());
        let card = || style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl();
        let hdr = |t: &'static str| text_tw(t, style().text_xs().font_semibold().text_color(palette::ZINC_400)).into();

        let typed_elem: crate::fixtures::ParityElement = grid_tw(
            [
                col_tw(
                    [
                        hdr("3D Perspective Center"),
                        row_tw(
                            [
                                box_tw(
                                    text_tw("RX", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    style().w(14).h(12).bg(palette::SKY_500).border_2().border_color(palette::SKY_300).rounded_lg().items_center().justify_center().transform_3d().rotate_x(30),
                                ),
                                box_tw(
                                    text_tw("RY", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    style().w(14).h(12).bg(palette::EMERALD_500).border_2().border_color(palette::EMERALD_300).rounded_lg().items_center().justify_center().transform_3d().rotate_y(35),
                                ),
                            ],
                            style().w_full().flex_1().gap(4).px(2).items_center().justify_around().perspective_near().perspective_origin_center(),
                        ),
                    ],
                    card(),
                ),
                col_tw(
                    [
                        hdr("Perspective Top-Left"),
                        row_tw(
                            [
                                box_tw(
                                    text_tw("TL", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    style().w(14).h(12).bg(palette::VIOLET_500).border_2().border_color(palette::VIOLET_300).rounded_lg().items_center().justify_center().transform_3d().rotate_y(35),
                                ),
                                box_tw(
                                    text_tw("-X", style().text_xs().font_bold().text_color(palette::ZINC_950)),
                                    style().w(14).h(12).bg(palette::AMBER_500).border_2().border_color(palette::AMBER_300).rounded_lg().items_center().justify_center().transform_3d().rotate_x(-30),
                                ),
                            ],
                            style().w_full().flex_1().gap(4).px(2).items_center().justify_around().perspective_normal().perspective_origin_top_left(),
                        ),
                    ],
                    card(),
                ),
                col_tw(
                    [
                        hdr("Backface Visibility"),
                        row_tw(
                            [
                                box_tw(
                                    box_tw(
                                        text_tw("VIS", style().text_xs().font_bold().text_color(palette::WHITE)),
                                        style().w(14).h(10).bg(palette::ROSE_500).rounded_md().items_center().justify_center().rotate_y(180).backface_visible(),
                                    ),
                                    style().w(16).h(12).bg(palette::ZINC_800).border().border_color(palette::ZINC_700).rounded_lg().items_center().justify_center(),
                                ),
                                box_tw(
                                    box_tw(
                                        text_tw("HID", style().text_xs().font_bold().text_color(palette::WHITE)),
                                        style().w(14).h(10).bg(palette::SKY_500).rounded_md().items_center().justify_center().rotate_y(180).backface_hidden(),
                                    ),
                                    style().w(16).h(12).bg(palette::ZINC_800).border().border_color(palette::ZINC_700).rounded_lg().items_center().justify_center(),
                                ),
                            ],
                            style().w_full().flex_1().gap(4).px(2).items_center().justify_around().perspective_normal(),
                        ),
                    ],
                    card(),
                ),
                col_tw(
                    [
                        hdr("CSS Zoom"),
                        row_tw(
                            [
                                box_tw(
                                    text_tw("75", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    style().w(12).h(10).bg(palette::SKY_500).rounded_md().items_center().justify_center().zoom(75),
                                ),
                                box_tw(
                                    text_tw("100", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    style().w(12).h(10).bg(palette::EMERALD_500).rounded_md().items_center().justify_center().zoom_normal(),
                                ),
                                box_tw(
                                    text_tw("125", style().text_xs().font_bold().text_color(palette::ZINC_950)),
                                    style().w(12).h(10).bg(palette::AMBER_500).rounded_md().items_center().justify_center().zoom(125),
                                ),
                            ],
                            style().w_full().flex_1().gap(2).px(1).items_center().justify_around(),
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
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_46_transforms_3d_zoom"
        );
    }

    #[test]
    fn typed_rust_builder_surface_is_bit_identical_to_tw_surface_m11() {
        assert_typed_matches_tw_page_41();
        assert_typed_matches_tw_page_42();
        assert_typed_matches_tw_page_43();
    }
