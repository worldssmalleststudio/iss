//! Dual-surface bit-identity tests (`iss::typed::*` == `tw!()`) for M14 and M15 (Pages 50-53).

use super::typed_m12_m13::{assert_typed_matches_tw_page_47, assert_typed_matches_tw_page_48, assert_typed_matches_tw_page_49};
use crate::fixtures::*;
use iss::tw;
use iss::typed::*;

    #[test]
    fn typed_rust_builder_surface_is_bit_identical_to_tw_surface_m15() {
        use iced::widget::Space;
                
        let fixture_img = crate::harness::render_iced(&page_53_kitchen_sink_stress());
        let moon_arc_icon = || {
            SvgScene::new(24.0, 24.0)
                .line_cap(SvgLineCap::Round)
                .line_join(SvgLineJoin::Round)
                .path("M21 12.79A9 9 0 1111.21 3 7 7 0 0021 12.79z")
        };

        // 1. Compile-time `tw!()` macro surface
        let tw_elem: crate::fixtures::ParityElement = col_tw(
            vec![col_tw(
                vec![
                    row_tw(
                        vec![
                            row_tw(
                                vec![
                                    svg_tw(
                                        moon_arc_icon(),
                                        tw!("w-5 h-5 fill-amber-300 stroke-white stroke-1"),
                                    ),
                                    text_tw(
                                        "ISS Dashboard",
                                        tw!("text-sm font-bold tracking-wide underline decoration-sky-200 text-white"),
                                    )
                                    .into(),
                                    text_tw("Screen reader summary", tw!("sr-only")).into(),
                                ],
                                tw!("gap-2 items-center"),
                            ),
                            box_tw(
                                text_tw("LIVE", tw!("text-xs font-bold text-emerald-300")),
                                tw!("px-2.5 py-0.5 bg-zinc-950/60 rounded-full outline-2 outline-offset-2 outline-white/70 cursor-pointer"),
                            ),
                        ],
                        tw!("w-full ps-3 pe-3 py-2 gap-2.5 items-center justify-between bg-linear-to-r from-indigo-600 via-sky-600 to-emerald-500 rounded-xl inset-shadow-sm cursor-pointer"),
                    ),
                    grid_tw(
                        vec![
                            stack_tw(
                                vec![
                                    box_tw(
                                        Space::new(0, 0),
                                        tw!("absolute top-3 left-3 w-12 h-20 bg-indigo-700 rounded-lg"),
                                    ),
                                    box_tw(
                                        Space::new(0, 0),
                                        tw!("absolute bottom-3 right-4 w-16 h-16 bg-emerald-500 rounded-full"),
                                    ),
                                    col_tw(
                                        vec![
                                            row_tw(
                                                vec![
                                                    text_tw(
                                                        "Glass",
                                                        tw!("text-xs font-semibold text-zinc-200"),
                                                    )
                                                    .into(),
                                                    box_tw(
                                                        box_tw(
                                                            Space::new(0, 0),
                                                            tw!("w-3 h-3 bg-white/80 rounded-xs"),
                                                        ),
                                                        tw!("w-7 h-7 bg-sky-500 rounded-md rotate-6 scale-105 opacity-90 items-center justify-center"),
                                                    ),
                                                ],
                                                tw!("w-full justify-between items-center"),
                                            ),
                                            text_tw(
                                                "Frosted glass with arc SVG and logical sizing clamped cleanly here.",
                                                tw!("w-28 text-xs leading-4 line-clamp-2 text-zinc-300"),
                                            )
                                            .into(),
                                        ],
                                        tw!("absolute inset-0 p-2.5 gap-2 items-start justify-between bg-zinc-950/35 backdrop-blur-sm"),
                                    ),
                                ],
                                tw!("w-full h-full isolate rounded-xl overflow-hidden bg-linear-to-br from-rose-500 via-amber-400 to-sky-500"),
                            ),
                            col_tw(
                                vec![
                                    text_tw(
                                        "Matrix",
                                        tw!("text-xs font-semibold tracking-wider text-sky-300"),
                                    )
                                    .into(),
                                    row_tw(
                                        vec![
                                            box_tw(
                                                box_tw(
                                                    Space::new(0, 0),
                                                    tw!("w-4 h-4 bg-emerald-200/75 rounded-sm"),
                                                ),
                                                tw!("flex-1 block-10 bg-emerald-600/80 rounded-lg inset-shadow-sm items-center justify-center"),
                                            ),
                                            box_tw(
                                                box_tw(
                                                    Space::new(0, 0),
                                                    tw!("w-4 h-4 bg-violet-200/75 rounded-full"),
                                                ),
                                                tw!("flex-1 block-10 bg-violet-600/80 rounded-lg shadow-md opacity-80 items-center justify-center"),
                                            ),
                                            box_tw(
                                                box_tw(
                                                    Space::new(0, 0),
                                                    tw!("w-4 h-4 bg-zinc-950/70 rounded-sm"),
                                                ),
                                                tw!("flex-1 block-10 bg-amber-500/85 rounded-lg items-center justify-center"),
                                            ),
                                        ],
                                        tw!("w-full gap-1.5 items-stretch"),
                                    ),
                                    row_tw(
                                        vec![
                                            text_tw(
                                                "184 / 184",
                                                tw!("text-xs font-medium text-zinc-300"),
                                            )
                                            .into(),
                                            box_tw(
                                                Space::new(0, 0),
                                                tw!("inline-12 block-4 bg-linear-to-r from-emerald-500 to-sky-500 rounded-full"),
                                            ),
                                        ],
                                        tw!("w-full ps-2 pe-2 py-2 bg-zinc-900 border-2 border-dashed border-sky-500/70 rounded-lg justify-between items-center"),
                                    ),
                                ],
                                tw!("inline-full block-full p-2.5 gap-2 bg-zinc-950 border border-zinc-800 rounded-xl overflow-y-auto scrollbar-thin scrollbar-thumb-sky-500 scrollbar-track-zinc-800 cursor-pointer"),
                            ),
                        ],
                        tw!("w-full flex-1 grid-cols-2 gap-2.5 items-stretch"),
                    ),
                ],
                tw!("w-full h-full p-3 gap-2.5 bg-zinc-900! border border-zinc-800 rounded-2xl shadow-lg"),
            )],
            tw!("w-full h-full p-3 bg-zinc-950"),
        );

        // 2. Typed Rust builder surface (`iss::typed::*`)
        let typed_elem: crate::fixtures::ParityElement = col_tw(
            vec![col_tw(
                vec![
                    row_tw(
                        vec![
                            row_tw(
                                vec![
                                    svg_tw(
                                        moon_arc_icon(),
                                        style()
                                            .w(5)
                                            .h(5)
                                            .fill(palette::AMBER_300)
                                            .stroke(palette::WHITE)
                                            .stroke_1(),
                                    ),
                                    text_tw(
                                        "ISS Dashboard",
                                        style()
                                            .text_sm()
                                            .font_bold()
                                            .tracking_wide()
                                            .underline()
                                            .decoration_color(palette::SKY_200)
                                            .text_color(palette::WHITE),
                                    )
                                    .into(),
                                    text_tw("Screen reader summary", style().sr_only()).into(),
                                ],
                                style().gap(2).items_center(),
                            ),
                            box_tw(
                                text_tw(
                                    "LIVE",
                                    style().text_xs().font_bold().text_color(palette::EMERALD_300),
                                ),
                                style()
                                    .px(2.5)
                                    .py(0.5)
                                    .bg(palette::ZINC_950.with_opacity(0.6))
                                    .rounded_full()
                                    .outline_w(2)
                                    .outline_offset(2)
                                    .outline_color(palette::WHITE.with_opacity(0.7))
                                    .cursor_pointer(),
                            ),
                        ],
                        style()
                            .w_full()
                            .ps(3)
                            .pe(3)
                            .py(2)
                            .gap(2.5)
                            .items_center()
                            .justify_between()
                            .bg_linear_to_r()
                            .from_color(palette::INDIGO_600)
                            .via_color(palette::SKY_600)
                            .to_color(palette::EMERALD_500)
                            .rounded_xl()
                            .inset_shadow_sm()
                            .cursor_pointer(),
                    ),
                    grid_tw(
                        vec![
                            stack_tw(
                                vec![
                                    box_tw(
                                        Space::new(0, 0),
                                        style()
                                            .absolute()
                                            .top(3)
                                            .left(3)
                                            .w(12)
                                            .h(20)
                                            .bg(palette::INDIGO_700)
                                            .rounded_lg(),
                                    ),
                                    box_tw(
                                        Space::new(0, 0),
                                        style()
                                            .absolute()
                                            .bottom(3)
                                            .right(4)
                                            .w(16)
                                            .h(16)
                                            .bg(palette::EMERALD_500)
                                            .rounded_full(),
                                    ),
                                    col_tw(
                                        vec![
                                            row_tw(
                                                vec![
                                                    text_tw(
                                                        "Glass",
                                                        style()
                                                            .text_xs()
                                                            .font_semibold()
                                                            .text_color(palette::ZINC_200),
                                                    )
                                                    .into(),
                                                    box_tw(
                                                        box_tw(
                                                            Space::new(0, 0),
                                                            style()
                                                                .w(3)
                                                                .h(3)
                                                                .bg(palette::WHITE.with_opacity(0.8))
                                                                .rounded_xs(),
                                                        ),
                                                        style()
                                                            .w(7)
                                                            .h(7)
                                                            .bg(palette::SKY_500)
                                                            .rounded_md()
                                                            .rotate(6)
                                                            .scale(105)
                                                            .opacity(90)
                                                            .items_center()
                                                            .justify_center(),
                                                    ),
                                                ],
                                                style().w_full().justify_between().items_center(),
                                            ),
                                            text_tw(
                                                "Frosted glass with arc SVG and logical sizing clamped cleanly here.",
                                                style()
                                                    .w(28)
                                                    .text_xs()
                                                    .leading(4)
                                                    .line_clamp(2)
                                                    .text_color(palette::ZINC_300),
                                            )
                                            .into(),
                                        ],
                                        style()
                                            .absolute()
                                            .inset(0)
                                            .p(2.5)
                                            .gap(2)
                                            .items_start()
                                            .justify_between()
                                            .bg(palette::ZINC_950.with_opacity(0.35))
                                            .backdrop_blur_sm(),
                                    ),
                                ],
                                style()
                                    .w_full()
                                    .h_full()
                                    .isolate()
                                    .rounded_xl()
                                    .overflow_hidden()
                                    .bg_linear_to_br()
                                    .from_color(palette::ROSE_500)
                                    .via_color(palette::AMBER_400)
                                    .to_color(palette::SKY_500),
                            ),
                            col_tw(
                                vec![
                                    text_tw(
                                        "Matrix",
                                        style()
                                            .text_xs()
                                            .font_semibold()
                                            .tracking_wider()
                                            .text_color(palette::SKY_300),
                                    )
                                    .into(),
                                    row_tw(
                                        vec![
                                            box_tw(
                                                box_tw(
                                                    Space::new(0, 0),
                                                    style()
                                                        .w(4)
                                                        .h(4)
                                                        .bg(palette::EMERALD_200.with_opacity(0.75))
                                                        .rounded_sm(),
                                                ),
                                                style()
                                                    .flex_1()
                                                    .block_u(10)
                                                    .bg(palette::EMERALD_600.with_opacity(0.8))
                                                    .rounded_lg()
                                                    .inset_shadow_sm()
                                                    .items_center()
                                                    .justify_center(),
                                            ),
                                            box_tw(
                                                box_tw(
                                                    Space::new(0, 0),
                                                    style()
                                                        .w(4)
                                                        .h(4)
                                                        .bg(palette::VIOLET_200.with_opacity(0.75))
                                                        .rounded_full(),
                                                ),
                                                style()
                                                    .flex_1()
                                                    .block_u(10)
                                                    .bg(palette::VIOLET_600.with_opacity(0.8))
                                                    .rounded_lg()
                                                    .shadow_md()
                                                    .opacity(80)
                                                    .items_center()
                                                    .justify_center(),
                                            ),
                                            box_tw(
                                                box_tw(
                                                    Space::new(0, 0),
                                                    style()
                                                        .w(4)
                                                        .h(4)
                                                        .bg(palette::ZINC_950.with_opacity(0.7))
                                                        .rounded_sm(),
                                                ),
                                                style()
                                                    .flex_1()
                                                    .block_u(10)
                                                    .bg(palette::AMBER_500.with_opacity(0.85))
                                                    .rounded_lg()
                                                    .items_center()
                                                    .justify_center(),
                                            ),
                                        ],
                                        style().w_full().gap(1.5).items_stretch(),
                                    ),
                                    row_tw(
                                        vec![
                                            text_tw(
                                                "184 / 184",
                                                style()
                                                    .text_xs()
                                                    .font_medium()
                                                    .text_color(palette::ZINC_300),
                                            )
                                            .into(),
                                            box_tw(
                                                Space::new(0, 0),
                                                style()
                                                    .inline_u(12)
                                                    .block_u(4)
                                                    .bg_linear_to_r()
                                                    .from_color(palette::EMERALD_500)
                                                    .to_color(palette::SKY_500)
                                                    .rounded_full(),
                                            ),
                                        ],
                                        style()
                                            .w_full()
                                            .ps(2)
                                            .pe(2)
                                            .py(2)
                                            .bg(palette::ZINC_900)
                                            .border_w(2)
                                            .border_dashed()
                                            .border_color(palette::SKY_500.with_opacity(0.7))
                                            .rounded_lg()
                                            .justify_between()
                                            .items_center(),
                                    ),
                                ],
                                style()
                                    .inline_full()
                                    .block_full()
                                    .p(2.5)
                                    .gap(2)
                                    .bg(palette::ZINC_950)
                                    .border()
                                    .border_color(palette::ZINC_800)
                                    .rounded_xl()
                                    .overflow_y_auto()
                                    .scrollbar_thin()
                                    .scrollbar_thumb(palette::SKY_500)
                                    .scrollbar_track(palette::ZINC_800)
                                    .cursor_pointer(),
                            ),
                        ],
                        style().w_full().flex_1().grid_cols(2).gap(2.5).items_stretch(),
                    ),
                ],
                style()
                    .w_full()
                    .h_full()
                    .p(3)
                    .gap(2.5)
                    .important(|s| s.bg(palette::ZINC_900))
                    .border()
                    .border_color(palette::ZINC_800)
                    .rounded_2xl()
                    .shadow_lg(),
            )],
            style().w_full().h_full().p(3).bg(palette::ZINC_950),
        );

        let tw_img = crate::harness::render_iced_element(tw_elem);
        let typed_img = crate::harness::render_iced_element(typed_elem);
        assert_eq!(
            fixture_img.data, tw_img.data,
            "page_53 fixture parse_classes and compile-time tw!() MUST be 100.00% bit-identical"
        );
        assert_eq!(
            tw_img.data, typed_img.data,
            "page_53 compile-time tw!() and typed Rust builders MUST be 100.00% bit-identical"
        );
    }

    #[test]
    fn typed_rust_builder_surface_is_bit_identical_to_tw_surface_m14() {
        assert_typed_matches_tw_page_50();
        assert_typed_matches_tw_page_51();
        assert_typed_matches_tw_page_52();
    }

    #[inline(never)]
    fn assert_typed_matches_tw_page_50() {
        use iced::widget::Space;
        use iss::typed::*;

        let tw_img = crate::harness::render_iced(&page_50_interactivity_controls());
        let check_icon = SvgScene::new(16.0, 16.0).path("M3.5 8.5L6.5 11.5L12.5 4.5");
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
        let typed_elem = grid_tw(
            [
                col_tw(
                    [
                        text_tw("Accent", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        col_tw(
                            [
                                row_tw(
                                    [
                                        box_tw(
                                            svg_tw(check_icon, style().w(3.5).h(3.5).fill_none().stroke(palette::WHITE).stroke_2()),
                                            style().w(5).h(5).bg(palette::SKY_500).rounded_sm().items_center().justify_center().accent(palette::SKY_500).appearance_none(),
                                        ),
                                        text_tw("Sky", style().text_xs().font_medium().text_color(palette::ZINC_200).select_none()).into(),
                                    ],
                                    style().w_full().gap(2.5).items_center(),
                                ),
                                row_tw(
                                    [
                                        box_tw(
                                            box_tw(Space::new(0, 0), style().w(2).h(2).bg(palette::WHITE).rounded_full()),
                                            style().w(5).h(5).bg(palette::EMERALD_500).rounded_full().items_center().justify_center().accent(palette::EMERALD_500).appearance_none(),
                                        ),
                                        text_tw("Emerald", style().text_xs().font_medium().text_color(palette::ZINC_200).select_none()).into(),
                                    ],
                                    style().w_full().gap(2.5).items_center(),
                                ),
                            ],
                            style().w_full().flex_1().gap(2.5).justify_center(),
                        ),
                    ],
                    card(),
                ),
                col_tw(
                    [
                        text_tw("Caret & Field", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        col_tw(
                            [
                                row_tw(
                                    [
                                        text_tw("Rose", style().text_xs().font_mono().text_color(palette::ZINC_100).select_text()).into(),
                                        box_tw(Space::new(0, 0), style().w(0.5).h(3.5).bg(palette::ROSE_500)),
                                    ],
                                    style().w_full().px(2.5).py(1.5).bg(palette::ZINC_950).border().border_color(palette::ROSE_500.with_opacity(0.7)).rounded_md().items_center().gap(1).caret(palette::ROSE_500).field_sizing_fixed().appearance_none(),
                                ),
                                row_tw(
                                    [
                                        text_tw("Content", style().text_xs().font_medium().text_color(palette::AMBER_300).select_all()).into(),
                                    ],
                                    style().px(2.5).py(1.5).bg(palette::ZINC_800).border().border_color(palette::ZINC_700).rounded_md().items_center().caret(palette::AMBER_400).field_sizing_content(),
                                ),
                            ],
                            style().w_full().flex_1().gap(2).justify_center(),
                        ),
                    ],
                    card(),
                ),
                col_tw(
                    [
                        text_tw("Color Scheme", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        row_tw(
                            [
                                col_tw(
                                    [
                                        text_tw("Dark", style().text_xs().font_bold().text_color(palette::WHITE)).into(),
                                        box_tw(Space::new(0, 0), style().w_full().h(2).bg(palette::SKY_500).rounded_sm()),
                                    ],
                                    style().flex_1().p(2.5).gap(1.5).bg(palette::ZINC_950).border().border_color(palette::ZINC_700).rounded_lg().scheme_dark(),
                                ),
                                col_tw(
                                    [
                                        text_tw("Light", style().text_xs().font_bold().text_color(palette::ZINC_900)).into(),
                                        box_tw(Space::new(0, 0), style().w_full().h(2).bg(palette::EMERALD_500).rounded_sm()),
                                    ],
                                    style().flex_1().p(2.5).gap(1.5).bg(palette::ZINC_100).border().border_color(palette::ZINC_300).rounded_lg().scheme_light(),
                                ),
                            ],
                            style().w_full().flex_1().gap(2).items_center(),
                        ),
                    ],
                    card(),
                ),
                col_tw(
                    [
                        text_tw("Resize & Select", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        grid_tw(
                            [
                                box_tw(
                                    text_tw("None", style().text_xs().font_medium().text_color(palette::ZINC_300)),
                                    style().w_full().h_full().px(2).py(1).bg(palette::ZINC_800).border().border_color(palette::ZINC_700).rounded_md().items_center().justify_center().resize_none().select_none(),
                                ),
                                box_tw(
                                    text_tw("Text", style().text_xs().font_medium().text_color(palette::SKY_300)),
                                    style().w_full().h_full().px(2).py(1).bg(palette::ZINC_800).border().border_color(palette::SKY_500.with_opacity(0.4)).rounded_md().items_center().justify_center().resize_y().select_text(),
                                ),
                                box_tw(
                                    text_tw("All", style().text_xs().font_medium().text_color(palette::EMERALD_300)),
                                    style().w_full().h_full().px(2).py(1).bg(palette::ZINC_800).border().border_color(palette::EMERALD_500.with_opacity(0.4)).rounded_md().items_center().justify_center().resize_x().select_all(),
                                ),
                                box_tw(
                                    text_tw("Both", style().text_xs().font_medium().text_color(palette::VIOLET_300)),
                                    style().w_full().h_full().px(2).py(1).bg(palette::ZINC_800).border().border_color(palette::VIOLET_500.with_opacity(0.4)).rounded_md().items_center().justify_center().resize().select_auto(),
                                ),
                            ],
                            style().w_full().flex_1().grid_cols(2).grid_rows(2).gap(1.5).items_stretch(),
                        ),
                    ],
                    card(),
                ),
            ],
            style().w_full().h_full().p(3).grid_cols(2).grid_rows(2).gap(2).bg(palette::ZINC_950).items_stretch(),
        );
        let typed_img = crate::harness::render_iced_element(typed_elem);
        assert_eq!(
            tw_img.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_50_interactivity_controls"
        );
    }

    #[inline(never)]
    fn assert_typed_matches_tw_page_51() {
        use iss::typed::*;

        let tw_img = crate::harness::render_iced(&page_51_interactivity_scroll_snap());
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
        let typed_elem = grid_tw(
            [
                col_tw(
                    [
                        text_tw("Snap-X", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        row_tw(
                            [
                                box_tw(
                                    text_tw("A", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    style().w(20).h(14).bg(palette::SKY_500).rounded_md().shrink_0().items_center().justify_center().snap_start().snap_always().scroll_m(1),
                                ),
                                box_tw(
                                    text_tw("B", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    style().w(20).h(14).bg(palette::INDIGO_500).rounded_md().shrink_0().items_center().justify_center().snap_center().snap_normal().scroll_m(1),
                                ),
                                box_tw(
                                    text_tw("C", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    style().w(20).h(14).bg(palette::VIOLET_500).rounded_md().shrink_0().items_center().justify_center().snap_end().scroll_m(1),
                                ),
                            ],
                            style().w_full().flex_1().gap(2).p(1.5).bg(palette::ZINC_950).border().border_color(palette::ZINC_800).rounded_lg().overflow_x_auto().scroll_smooth().scrollbar_none().snap_x().snap_mandatory().scroll_px(2).items_center(),
                        ),
                    ],
                    card(),
                ),
                col_tw(
                    [
                        text_tw("Scrollbar", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        col_tw(
                            [
                                box_tw(
                                    text_tw("Thumb", style().text_xs().text_color(palette::SKY_300)),
                                    style().w_full().h(6).shrink_0().px(2).bg(palette::ZINC_800).rounded_md().items_center().snap_start().scroll_mt(2),
                                ),
                                box_tw(
                                    text_tw("Track", style().text_xs().text_color(palette::ZINC_300)),
                                    style().w_full().h(6).shrink_0().px(2).bg(palette::ZINC_800).rounded_md().items_center().snap_start().scroll_mt(2),
                                ),
                                box_tw(
                                    text_tw("Thin", style().text_xs().text_color(palette::ZINC_400)),
                                    style().w_full().h(6).shrink_0().px(2).bg(palette::ZINC_800).rounded_md().items_center().snap_start().scroll_mt(2),
                                ),
                            ],
                            style().w_full().flex_1().gap(1.5).p(1.5).bg(palette::ZINC_950).border().border_color(palette::ZINC_800).rounded_lg().overflow_y_auto().scrollbar_thin().scrollbar_thumb(palette::SKY_500).scrollbar_track(palette::ZINC_800).scroll_p(2),
                        ),
                    ],
                    card(),
                ),
                col_tw(
                    [
                        text_tw("Gutter", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        col_tw(
                            [
                                box_tw(
                                    text_tw("Stable", style().text_xs().font_medium().text_color(palette::EMERALD_300)),
                                    style().w_full().px(2.5).py(2).bg(palette::ZINC_800).border().border_color(palette::EMERALD_500.with_opacity(0.4)).rounded_md().overflow_hidden().scrollbar_gutter_stable().scrollbar_none(),
                                ),
                                box_tw(
                                    text_tw("Both", style().text_xs().font_medium().text_color(palette::AMBER_300)),
                                    style().w_full().px(2.5).py(2).bg(palette::ZINC_800).border().border_color(palette::AMBER_500.with_opacity(0.4)).rounded_md().overflow_hidden().scrollbar_gutter_both().scrollbar_none(),
                                ),
                            ],
                            style().w_full().flex_1().gap(2).justify_center(),
                        ),
                    ],
                    card(),
                ),
                col_tw(
                    [
                        text_tw("Snap-Y", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        col_tw(
                            [
                                box_tw(
                                    text_tw("Center", style().text_xs().font_semibold().text_color(palette::WHITE)),
                                    style().w_full().px(2.5).py(1.5).bg(palette::EMERALD_600).rounded_md().snap_center().snap_always().scroll_m(-1),
                                ),
                                box_tw(
                                    text_tw("None", style().text_xs().text_color(palette::ZINC_300)),
                                    style().w_full().px(2.5).py(1.5).bg(palette::ZINC_800).rounded_md().snap_align_none().scroll_ms(2).scroll_me(2),
                                ),
                            ],
                            style().w_full().flex_1().gap(2).p(1.5).bg(palette::ZINC_950).border().border_color(palette::ZINC_800).rounded_lg().overflow_hidden().snap_y().snap_proximity().scroll_auto().scroll_py(2).scroll_ps(2).scroll_pe(2),
                        ),
                    ],
                    card(),
                ),
            ],
            style().w_full().h_full().p(3).grid_cols(2).grid_rows(2).gap(2).bg(palette::ZINC_950).items_stretch(),
        );
        let typed_img = crate::harness::render_iced_element(typed_elem);
        assert_eq!(
            tw_img.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_51_interactivity_scroll_snap"
        );
    }

    #[inline(never)]
    fn assert_typed_matches_tw_page_52() {
        use iss::typed::*;

        let tw_img = crate::harness::render_iced(&page_52_interactivity_cursor_pointer());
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
        let typed_elem = grid_tw(
            [
                col_tw(
                    [
                        text_tw("Cursors", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        grid_tw(
                            [
                                box_tw(
                                    text_tw("Pointer", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    style().w_full().h_full().px(2).py(1).bg(palette::SKY_600).rounded_md().items_center().justify_center().cursor_pointer(),
                                ),
                                box_tw(
                                    text_tw("Deny", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    style().w_full().h_full().px(2).py(1).bg(palette::ROSE_600).rounded_md().items_center().justify_center().cursor_not_allowed(),
                                ),
                                box_tw(
                                    text_tw("Grab", style().text_xs().font_bold().text_color(palette::ZINC_950)),
                                    style().w_full().h_full().px(2).py(1).bg(palette::AMBER_500).rounded_md().items_center().justify_center().cursor_grab(),
                                ),
                                box_tw(
                                    text_tw("Zoom", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    style().w_full().h_full().px(2).py(1).bg(palette::EMERALD_600).rounded_md().items_center().justify_center().cursor_zoom_in(),
                                ),
                            ],
                            style().w_full().flex_1().grid_cols(2).grid_rows(2).gap(1.5).items_stretch(),
                        ),
                    ],
                    card(),
                ),
                col_tw(
                    [
                        text_tw("Pointer", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        stack_tw(
                            [
                                box_tw(
                                    box_tw(iced::widget::Space::new(0, 0), style().w(8).h(3).bg(palette::ZINC_800).rounded_sm()),
                                    style().w_full().h_full().p(2).items_start().justify_start(),
                                ),
                                box_tw(
                                    box_tw(
                                        text_tw("Auto", style().text_xs().font_bold().text_color(palette::WHITE)),
                                        style().px(3).py(1.5).bg(palette::INDIGO_500).border().border_color(palette::INDIGO_300).rounded_lg().pointer_events_auto().cursor_pointer(),
                                    ),
                                    style().absolute().inset_0().bg(palette::INDIGO_500.with_opacity(0.25)).pointer_events_none().items_center().justify_center(),
                                ),
                            ],
                            style().relative().w_full().flex_1().bg(palette::ZINC_950).border().border_color(palette::ZINC_800).rounded_lg().overflow_hidden(),
                        ),
                    ],
                    card(),
                ),
                col_tw(
                    [
                        text_tw("Touch", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        grid_tw(
                            [
                                box_tw(
                                    text_tw("None", style().text_xs().font_medium().text_color(palette::ROSE_300)),
                                    style().w_full().h_full().px(2).py(1).bg(palette::ZINC_800).border().border_color(palette::ZINC_700).rounded_md().items_center().justify_center().touch_none().cursor_crosshair(),
                                ),
                                box_tw(
                                    text_tw("X", style().text_xs().font_medium().text_color(palette::SKY_300)),
                                    style().w_full().h_full().px(2).py(1).bg(palette::ZINC_800).border().border_color(palette::ZINC_700).rounded_md().items_center().justify_center().touch_pan_x().cursor_ew_resize(),
                                ),
                                box_tw(
                                    text_tw("Y", style().text_xs().font_medium().text_color(palette::EMERALD_300)),
                                    style().w_full().h_full().px(2).py(1).bg(palette::ZINC_800).border().border_color(palette::ZINC_700).rounded_md().items_center().justify_center().touch_pan_y().cursor_ns_resize(),
                                ),
                                box_tw(
                                    text_tw("Tap", style().text_xs().font_medium().text_color(palette::AMBER_300)),
                                    style().w_full().h_full().px(2).py(1).bg(palette::ZINC_800).border().border_color(palette::ZINC_700).rounded_md().items_center().justify_center().touch_manipulation(),
                                ),
                            ],
                            style().w_full().flex_1().grid_cols(2).grid_rows(2).gap(1.5).items_stretch(),
                        ),
                    ],
                    card(),
                ),
                col_tw(
                    [
                        text_tw("Will Change", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        row_tw(
                            [
                                box_tw(
                                    text_tw("GPU", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    style().px(3).py(2).bg(palette::VIOLET_600).rounded_lg().will_change_transform().cursor_move(),
                                ),
                                box_tw(
                                    text_tw("Scroll", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    style().px(3).py(2).bg(palette::CYAN_600).rounded_lg().will_change_scroll().cursor_all_scroll(),
                                ),
                            ],
                            style().w_full().flex_1().gap(2).items_center().justify_around(),
                        ),
                    ],
                    card(),
                ),
            ],
            style().w_full().h_full().p(3).grid_cols(2).grid_rows(2).gap(2).bg(palette::ZINC_950).items_stretch(),
        );
        let typed_img = crate::harness::render_iced_element(typed_elem);
        assert_eq!(
            tw_img.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_52_interactivity_cursor_pointer"
        );
    }

    #[test]
    fn typed_rust_builder_surface_is_bit_identical_to_tw_surface_m13() {
        assert_typed_matches_tw_page_47();
        assert_typed_matches_tw_page_48();
        assert_typed_matches_tw_page_49();
    }
