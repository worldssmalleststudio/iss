//! Dual-surface bit-identity tests for M6 and M8 (Pages 24-32).

use crate::fixtures::*;

    #[inline(never)]
    pub(super) fn assert_typed_matches_tw_page_28() {
        use iss::typed::*;
        let tw_img = crate::harness::render_iced(&page_28_sizing_spacing_logical());
        let typed_elem: crate::fixtures::ParityElement = col_tw(
            [
                row_tw(
                    [
                        col_tw(
                            [
                                text_tw("inline / block", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                                row_tw(
                                    [
                                        box_tw(
                                            text_tw("i-14", style().text_xs().font_bold().text_color(palette::WHITE)),
                                            style().inline_u(14).block_u(10).bg(palette::SKY_500).rounded_md().items_center().justify_center(),
                                        ),
                                        box_tw(
                                            text_tw("clamp", style().text_xs().font_bold().text_color(palette::WHITE)),
                                            style().min_inline_u(12).max_inline_u(14).inline_u(32).min_block_u(8).max_block_u(10).block_u(16).bg(palette::EMERALD_500).rounded_md().items_center().justify_center(),
                                        ),
                                        box_tw(
                                            text_tw("sz", style().text_xs().font_bold().text_color(IssColor::hex(0x141416))),
                                            style().size(10).bg(IssColor::hex(0xF5E027)).rounded_md().items_center().justify_center(),
                                        ),
                                    ],
                                    style().gap(1.5).items_end(),
                                ),
                            ],
                            style().flex_1().p(2.5).gap(2).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                        ),
                        col_tw(
                            [
                                text_tw("w-3xs / max-w-xs", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                                box_tw(
                                    text_tw("max-w-xs", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    style().w_full().max_w_xs().block_u(5).bg(palette::VIOLET_500).rounded_md().items_center().justify_center(),
                                ),
                                m6_empty(style().w_frac(2, 3).h(4).bg(palette::INDIGO_500).rounded_md().mx_auto()),
                            ],
                            style().w_3xs().p(2.5).gap(2).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                        ),
                    ],
                    style().w_full().gap(2.5).items_stretch(),
                ),
                row_tw(
                    [
                        col_tw(
                            [
                                text_tw("ps/pe/ms/me", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                                box_tw(
                                    box_tw(
                                        text_tw("ps-5 pe-2", style().text_xs().font_bold().text_color(palette::WHITE)),
                                        style().w_full().h(5).bg(palette::SKY_500).rounded_sm().items_center().justify_center(),
                                    ),
                                    style().w_full().ps(5).pe(2).py(1.5).bg(palette::ZINC_800).rounded_lg(),
                                ),
                                row_tw(
                                    [
                                        m6_empty(style().flex_1().h(6).bg(palette::EMERALD_500).rounded_md()),
                                        m6_empty(style().flex_1().h(6).bg(palette::TEAL_500).rounded_md()),
                                        m6_empty(style().flex_1().h(6).bg(palette::CYAN_500).rounded_md()),
                                    ],
                                    style().w_full().space_x(2),
                                ),
                                row_tw(
                                    [
                                        m6_empty(style().w(16).h(5).ms(3).me(2).bg(palette::AMBER_400).rounded_sm()),
                                        m6_empty(style().w(16).h(5).bg(palette::ROSE_500).rounded_sm()),
                                    ],
                                    style().w_full().bg(palette::ZINC_800).rounded_lg().py(1.5),
                                ),
                            ],
                            style().flex_1().p(2.5).gap(2).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                        ),
                        col_tw(
                            [
                                text_tw("negative margins", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                                col_tw(
                                    [
                                        m6_empty(style().w_full().h(6).bg(palette::SKY_500).rounded_md()),
                                        box_tw(
                                            text_tw("-mt-2 -mx-2", style().text_xs().font_bold().text_color(palette::WHITE)),
                                            style().w_full().h(6).mt(-2).mx(-2).bg(palette::ROSE_500).rounded_md().items_center().justify_center(),
                                        ),
                                    ],
                                    style().w_full().px(3).pt(2).pb(1.5).bg(palette::ZINC_800).rounded_lg(),
                                ),
                                row_tw(
                                    [
                                        m6_empty(style().size(7).bg(palette::VIOLET_500).rounded_full().border_2().border_color(palette::ZINC_900)),
                                        m6_empty(style().size(7).ml(-2).bg(palette::EMERALD_500).rounded_full().border_2().border_color(palette::ZINC_900)),
                                        m6_empty(style().size(7).ml(-2).bg(IssColor::hex(0xF5E027)).rounded_full().border_2().border_color(palette::ZINC_900)),
                                        m6_empty(style().size(7).ml(-2).bg(palette::SKY_500).rounded_full().border_2().border_color(palette::ZINC_900)),
                                    ],
                                    style().w_full().px(3).py(1.5).bg(palette::ZINC_800).rounded_lg().items_center(),
                                ),
                            ],
                            style().w(48).p(2.5).gap(2).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                        ),
                    ],
                    style().w_full().flex_1().gap(2.5).items_stretch(),
                ),
            ],
            style().w_full().h_full().p(3).gap(2.5).bg(palette::ZINC_950),
        );
        let typed_img = crate::harness::render_iced_element(typed_elem);
        assert_eq!(
            tw_img.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_28_sizing_spacing_logical"
        );
    }

    #[inline(never)]
    pub(super) fn assert_typed_matches_tw_page_29() {
        use iss::typed::*;
        let tw_img = crate::harness::render_iced(&page_29_font_style_tracking_transform());
        let typed_elem: crate::fixtures::ParityElement = grid_tw(
            [
                col_tw(
                    [
                        text_tw("Family & Style", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        text_tw("Sans", style().text_xs().font_sans().text_color(palette::ZINC_100)).into(),
                        text_tw("Serif", style().text_xs().font_serif().text_color(palette::SKY_300)).into(),
                        text_tw("Serif Italic", style().text_xs().font_serif().italic().text_color(palette::AMBER_300)).into(),
                        text_tw("Not Italic", style().text_xs().font_serif().not_italic().text_color(palette::ZINC_300)).into(),
                        text_tw("Mono Italic", style().text_xs().font_mono().italic().text_color(palette::EMERALD_300)).into(),
                    ],
                    style().w_full().h_full().p(2.5).gap(1).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Weight & Stretch", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        text_tw("Light", style().text_xs().font_light().antialiased().text_color(palette::ZINC_300)).into(),
                        text_tw("Normal", style().text_xs().font_normal().text_color(palette::ZINC_200)).into(),
                        text_tw("Medium", style().text_xs().font_medium().text_color(palette::ZINC_100)).into(),
                        text_tw("Semibold", style().text_xs().font_semibold().text_color(palette::WHITE)).into(),
                        text_tw("Bold", style().text_xs().font_bold().font_stretch_normal().text_color(IssColor::hex(0xF5E027))).into(),
                    ],
                    style().w_full().h_full().p(2.5).gap(1).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Tracking", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        text_tw("tighter", style().text_xs().tracking_tighter().text_color(palette::ZINC_200)).into(),
                        text_tw("tight", style().text_xs().tracking_tight().text_color(palette::ZINC_200)).into(),
                        text_tw("normal", style().text_xs().tracking_normal().text_color(palette::ZINC_200)).into(),
                        text_tw("wide", style().text_xs().tracking_wide().text_color(palette::SKY_300)).into(),
                        text_tw("wider", style().text_xs().tracking_wider().text_color(palette::EMERALD_300)).into(),
                        text_tw("widest", style().text_xs().tracking_widest().text_color(palette::AMBER_300)).into(),
                    ],
                    style().w_full().h_full().p(2).gap(0.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Transform & Nums", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        text_tw("upper", style().text_xs().uppercase().font_semibold().text_color(palette::SKY_400)).into(),
                        text_tw("LOWER", style().text_xs().lowercase().text_color(palette::EMERALD_400)).into(),
                        text_tw("title case", style().text_xs().capitalize().text_color(palette::VIOLET_300)).into(),
                        text_tw("Normal", style().text_xs().normal_case().text_color(palette::ZINC_300)).into(),
                        text_tw("1,111.11", style().text_xs().font_semibold().tabular_nums().text_color(IssColor::hex(0xF5E027))).into(),
                        text_tw("8,888.88", style().text_xs().font_semibold().tabular_nums().text_color(IssColor::hex(0xF5E027))).into(),
                    ],
                    style().w_full().h_full().p(2).gap(0.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
            ],
            style().w_full().h_full().p(3).grid_cols(2).grid_rows(2).gap(2.5).bg(palette::ZINC_950).items_stretch(),
        );
        let typed_img = crate::harness::render_iced_element(typed_elem);
        assert_eq!(
            tw_img.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_29_font_style_tracking_transform"
        );
    }

    #[inline(never)]
    pub(super) fn assert_typed_matches_tw_page_30() {
        use iss::typed::*;
        let tw_img = crate::harness::render_iced(&page_30_text_decoration());
        let typed_elem: crate::fixtures::ParityElement = grid_tw(
            [
                col_tw(
                    [
                        text_tw("Lines", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        text_tw("Underline", style().text_sm().underline().text_color(palette::ZINC_100)).into(),
                        text_tw("Overline", style().text_sm().overline().text_color(palette::SKY_300)).into(),
                        text_tw("Strike", style().text_sm().line_through().text_color(palette::ROSE_400)).into(),
                        text_tw("None", style().text_sm().no_underline().text_color(palette::ZINC_300)).into(),
                    ],
                    style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Colors", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        text_tw("Sky line", style().text_sm().underline().decoration_color(palette::SKY_400).decoration_2().text_color(palette::ZINC_100)).into(),
                        text_tw("Emerald", style().text_sm().underline().decoration_color(palette::EMERALD_400).decoration_2().text_color(palette::ZINC_100)).into(),
                        text_tw("Rose cut", style().text_sm().line_through().decoration_color(palette::ROSE_500).decoration_2().text_color(palette::ZINC_100)).into(),
                        text_tw("Yellow", style().text_sm().overline().decoration_color(IssColor::hex(0xF5E027)).decoration_2().text_color(palette::ZINC_100)).into(),
                    ],
                    style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Styles", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        text_tw("Solid", style().text_xs().underline().decoration_solid().decoration_color(palette::SKY_400).decoration_2().text_color(palette::ZINC_100)).into(),
                        text_tw("Double", style().text_xs().underline().decoration_double().decoration_color(palette::EMERALD_400).text_color(palette::ZINC_100)).into(),
                        text_tw("Dotted", style().text_xs().underline().decoration_dotted().decoration_color(palette::AMBER_400).decoration_2().text_color(palette::ZINC_100)).into(),
                        text_tw("Dashed", style().text_xs().underline().decoration_dashed().decoration_color(palette::VIOLET_400).decoration_2().text_color(palette::ZINC_100)).into(),
                        text_tw("Wavy", style().text_xs().underline().decoration_wavy().decoration_color(palette::ROSE_400).text_color(palette::ZINC_100)).into(),
                    ],
                    style().w_full().h_full().p(2.5).gap(1).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Thickness & Offset", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        text_tw("1px off-2", style().text_xs().underline().decoration_1().underline_offset_2().decoration_color(palette::SKY_400).text_color(palette::ZINC_100)).into(),
                        text_tw("2px off-4", style().text_xs().underline().decoration_2().underline_offset_4().decoration_color(palette::EMERALD_400).text_color(palette::ZINC_100)).into(),
                        text_tw("4px off-4", style().text_xs().underline().decoration_4().underline_offset_4().decoration_color(IssColor::hex(0xF5E027)).text_color(palette::ZINC_100)).into(),
                        text_tw("2px off-8", style().text_xs().underline().decoration_2().underline_offset_8().decoration_color(palette::ROSE_400).text_color(palette::ZINC_100)).into(),
                    ],
                    style().w_full().h_full().p(2.5).gap(2).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
            ],
            style().w_full().h_full().p(3).grid_cols(2).grid_rows(2).gap(2.5).bg(palette::ZINC_950).items_stretch(),
        );
        let typed_img = crate::harness::render_iced_element(typed_elem);
        assert_eq!(
            tw_img.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_30_text_decoration"
        );
    }

    #[inline(never)]
    pub(super) fn assert_typed_matches_tw_page_31() {
        use iss::typed::*;
        let tw_img = crate::harness::render_iced(&page_31_clamp_whitespace_wrap());
        let typed_elem: crate::fixtures::ParityElement = grid_tw(
            [
                col_tw(
                    [
                        text_tw("Line Clamp", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        text_tw(
                            "Clamp two lines of text cleanly with ellipsis overflow here.",
                            style().w(40).text_xs().leading(4).line_clamp(2).text_color(palette::ZINC_100),
                        ).into(),
                        text_tw(
                            "Clamp three lines of concise copy before adding an ellipsis mark cleanly at end.",
                            style().w(40).text_xs().leading(4).line_clamp(3).text_color(palette::SKY_300),
                        ).into(),
                    ],
                    style().w_full().h_full().p(2).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Overflow", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        box_tw(
                            text_tw("Truncate clips long single line", style().w_full().text_xs().truncate().text_color(palette::ZINC_100)),
                            style().w(32).bg(palette::ZINC_800).px(2).py(1).rounded_md(),
                        ),
                        box_tw(
                            text_tw("Ellipsis clips at the box edge", style().w_full().text_xs().overflow_hidden().whitespace_nowrap().text_ellipsis().text_color(palette::EMERALD_300)),
                            style().w(32).bg(palette::ZINC_800).px(2).py(1).rounded_md(),
                        ),
                        box_tw(
                            text_tw("Text clip cuts characters cleanly", style().w_full().text_xs().overflow_hidden().whitespace_nowrap().text_clip().text_color(palette::AMBER_300)),
                            style().w(32).bg(palette::ZINC_800).px(2).py(1).rounded_md(),
                        ),
                        text_tw("text-nowrap", style().text_xs().text_nowrap().text_color(palette::VIOLET_300)).into(),
                    ],
                    style().w_full().h_full().p(2).gap(1).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Whitespace", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        box_tw(
                            text_tw("A\tB\n  pre", style().w_full().text_xs().font_mono().leading(4).whitespace_pre().tab_size(4).text_color(palette::SKY_300)),
                            style().w(36).bg(palette::ZINC_800).px(2).py(0.5).rounded_md(),
                        ),
                        text_tw("pre   line\nnext", style().w_full().text_xs().leading(4).whitespace_pre_line().text_color(palette::EMERALD_300)).into(),
                        text_tw("pre   wrap text", style().w_full().text_xs().leading(4).whitespace_pre_wrap().text_color(palette::ZINC_200)).into(),
                    ],
                    style().w_full().h_full().p(2.5).gap(1).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Word Break", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        box_tw(
                            text_tw("breakalltoken1234567890", style().w_full().text_xs().leading(4).break_all().text_color(palette::AMBER_300)),
                            style().w(32).bg(palette::ZINC_800).px(2).py(1).rounded_md(),
                        ),
                        box_tw(
                            text_tw("Go superlongtokenname", style().w_full().text_xs().leading(4).wrap_break_word().text_color(palette::ROSE_300)),
                            style().w(32).bg(palette::ZINC_800).px(2).py(1).rounded_md(),
                        ),
                    ],
                    style().w_full().h_full().p(2).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
            ],
            style().w_full().h_full().p(3).grid_cols(2).grid_rows(2).gap(2.5).bg(palette::ZINC_950).items_stretch(),
        );
        let typed_img = crate::harness::render_iced_element(typed_elem);
        assert_eq!(
            tw_img.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_31_clamp_whitespace_wrap"
        );
    }

    #[inline(never)]
    pub(super) fn assert_typed_matches_tw_page_32() {
        use iss::typed::*;
        let tw_img = crate::harness::render_iced(&page_32_lists_indent_align());
        let typed_elem: crate::fixtures::ParityElement = grid_tw(
            [
                col_tw(
                    [
                        text_tw("Lists Outside", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        list_tw(
                            [
                                list_item_tw("Alpha", style().text_xs().text_color(palette::ZINC_100)),
                                list_item_tw("Beta", style().text_xs().text_color(palette::ZINC_100)),
                            ],
                            style().list_disc().list_outside().pl(5).gap(1).text_xs().text_color(palette::ZINC_100),
                        ),
                        list_tw(
                            [
                                list_item_tw("First", style().text_xs().text_color(palette::SKY_300)),
                                list_item_tw("Second", style().text_xs().text_color(palette::SKY_300)),
                            ],
                            style().list_decimal().list_outside().pl(5).gap(1).text_xs().text_color(palette::SKY_300),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Inside & None", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        list_tw(
                            [
                                list_item_tw("Inside A", style().text_xs().text_color(palette::EMERALD_300)),
                                list_item_tw("Inside B", style().text_xs().text_color(palette::EMERALD_300)),
                            ],
                            style().list_disc().list_inside().gap(1).text_xs().text_color(palette::EMERALD_300),
                        ),
                        list_tw(
                            [
                                list_item_tw("None A", style().text_xs().text_color(palette::ZINC_300)),
                                list_item_tw("None B", style().text_xs().text_color(palette::ZINC_300)),
                            ],
                            style().list_none().gap(1).text_xs().text_color(palette::ZINC_300),
                        ),
                    ],
                    style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Indent & Hyphens", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        text_tw("Indented first line wraps here.", style().w(36).text_xs().leading(4).indent(6).text_color(palette::ZINC_100)).into(),
                        box_tw(
                            text_tw("super\u{00AD}califragilistic", style().w_full().text_xs().leading(4).hyphens_manual().text_color(palette::AMBER_300)),
                            style().w(24).bg(palette::ZINC_800).px(1.5).py(0.5).rounded_sm(),
                        ),
                        text_tw("ignored", style().text_xs().font_semibold().content_str("ISS v8").text_color(IssColor::hex(0xF5E027))).into(),
                    ],
                    style().w_full().h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw("Vertical Align", style().text_xs().font_semibold().text_color(palette::ZINC_400)).into(),
                        row_tw(
                            [
                                m6_empty(style().w(1).h(14).inline_flex().bg(palette::ZINC_700).align_baseline().mr(1)),
                                box_tw(
                                    text_tw("T", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    style().w(6).h(5).inline_flex().bg(palette::SKY_500).rounded_sm().align_top().mr(1).items_center().justify_center(),
                                ),
                                box_tw(
                                    text_tw("M", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    style().w(6).h(5).inline_flex().bg(palette::EMERALD_500).rounded_sm().align_middle().mr(1).items_center().justify_center(),
                                ),
                                box_tw(
                                    text_tw("B", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    style().w(6).h(5).inline_flex().bg(palette::VIOLET_500).rounded_sm().align_bottom().mr(1).items_center().justify_center(),
                                ),
                                box_tw(
                                    text_tw("L", style().text_xs().font_bold().text_color(IssColor::hex(0x141416))),
                                    style().w(6).h(5).inline_flex().text_xs().bg(IssColor::hex(0xF5E027)).rounded_sm().align_baseline().mr(1).items_center().justify_center(),
                                ),
                                box_tw(
                                    text_tw("s", style().text_xs().font_bold().text_color(palette::WHITE)),
                                    style().w(6).h(5).inline_flex().text_xs().bg(palette::ROSE_500).rounded_sm().align_sub().mr(1).items_center().justify_center(),
                                ),
                                box_tw(
                                    text_tw("S", style().text_xs().font_bold().text_color(IssColor::hex(0x141416))),
                                    style().w(6).h(5).inline_flex().text_xs().bg(palette::AMBER_400).rounded_sm().align_super().items_center().justify_center(),
                                ),
                            ],
                            style().w_full().h(16).px(2).bg(palette::ZINC_800).rounded_lg().block(),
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
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_32_lists_indent_align"
        );
    }

    #[test]
    fn typed_rust_builder_surface_is_bit_identical_to_tw_surface_on_milestone6_pages_24_to_27() {
        assert_typed_matches_tw_page_24();
        assert_typed_matches_tw_page_25();
        assert_typed_matches_tw_page_26();
        assert_typed_matches_tw_page_27();
    }

    #[inline(never)]
    pub(super) fn m6_chip(label: &'static str, text_color: iss::IssColor, box_style: iss::IssStyle) -> crate::fixtures::ParityElement {
        use iss::typed::*;
        box_tw(
            text_tw(label, style().text_xs().font_bold().text_color(text_color)),
            box_style,
        )
    }

    #[inline(never)]
    pub(super) fn m6_chip_semi(label: &'static str, text_color: iss::IssColor, box_style: iss::IssStyle) -> crate::fixtures::ParityElement {
        use iss::typed::*;
        box_tw(
            text_tw(label, style().text_xs().font_semibold().text_color(text_color)),
            box_style,
        )
    }

    #[inline(never)]
    pub(super) fn m6_empty(box_style: iss::IssStyle) -> crate::fixtures::ParityElement {
        use iced::widget::Space;
        use iss::box_tw;
        box_tw(Space::new(0, 0), box_style)
    }

    #[inline(never)]
    fn build_typed_page_24_top_left() -> crate::fixtures::ParityElement {
        use iss::typed::*;
        let items = [
            m6_chip_semi("1/4", palette::WHITE, style().basis_quarter().h(7).bg(palette::SKY_500).rounded_md().items_center().justify_center()),
            m6_chip_semi("20", palette::WHITE, style().basis(20).h(7).bg(palette::EMERALD_500).rounded_md().items_center().justify_center()),
            m6_chip_semi("64", palette::WHITE, style().basis_px(64).h(7).bg(palette::VIOLET_500).rounded_md().items_center().justify_center()),
            m6_chip_semi("1/3", IssColor::hex(0x141416), style().basis_third().h(7).bg(IssColor::hex(0xF5E027)).rounded_md().items_center().justify_center()),
            m6_chip_semi("24", palette::WHITE, style().basis(24).h(7).bg(palette::ROSE_500).rounded_md().items_center().justify_center()),
        ];
        col_tw(
            [
                text_tw("wrap + basis", style().text_xs().font_medium().text_color(palette::ZINC_400)).into(),
                row_tw(items, style().w_full().flex_wrap().gap(1.5)),
            ],
            style().flex_1().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
        )
    }

    #[inline(never)]
    fn build_typed_page_24_top_right() -> crate::fixtures::ParityElement {
        use iss::typed::*;
        let items = [
            m6_chip_semi("1", palette::WHITE, style().basis(20).h(7).bg(palette::SKY_500).rounded_md().items_center().justify_center()),
            m6_chip_semi("2", palette::WHITE, style().basis(20).h(7).bg(palette::EMERALD_500).rounded_md().items_center().justify_center()),
            m6_chip_semi("3", IssColor::hex(0x141416), style().basis(20).h(7).bg(IssColor::hex(0xF5E027)).rounded_md().items_center().justify_center()),
            m6_chip_semi("4", palette::WHITE, style().basis(20).h(7).bg(palette::ROSE_500).rounded_md().items_center().justify_center()),
        ];
        col_tw(
            [
                text_tw("wrap-reverse", style().text_xs().font_medium().text_color(palette::ZINC_400)).into(),
                row_tw(items, style().w_full().flex_wrap_reverse().gap(1.5)),
            ],
            style().flex_1().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
        )
    }

    #[inline(never)]
    fn build_typed_page_24_bot_left() -> crate::fixtures::ParityElement {
        use iss::typed::*;
        let row_a = row_tw(
            [
                m6_chip_semi("A", palette::WHITE, style().w(12).h(8).bg(palette::SKY_500).rounded_md().items_center().justify_center()),
                m6_chip_semi("B", palette::WHITE, style().w(12).h(8).bg(palette::EMERALD_500).rounded_md().items_center().justify_center().order_last()),
                m6_chip_semi("C", IssColor::hex(0x141416), style().w(12).h(8).bg(IssColor::hex(0xF5E027)).rounded_md().items_center().justify_center().order_first()),
                m6_chip_semi("D", palette::WHITE, style().w(12).h(8).bg(palette::ROSE_500).rounded_md().items_center().justify_center().order(-1)),
            ],
            style().w_full().flex_row_reverse().gap(1.5),
        );
        let row_b = row_tw(
            [
                m6_chip_semi("3", palette::WHITE, style().w(12).h(8).bg(palette::INDIGO_500).rounded_md().items_center().justify_center().order(3)),
                m6_chip_semi("-1", palette::WHITE, style().w(12).h(8).bg(palette::VIOLET_500).rounded_md().items_center().justify_center().order(-1)),
                m6_chip_semi("1st", IssColor::hex(0x141416), style().w(12).h(8).bg(palette::AMBER_400).rounded_md().items_center().justify_center().order_first()),
                m6_chip_semi("end", palette::WHITE, style().w(12).h(8).bg(palette::TEAL_500).rounded_md().items_center().justify_center().order_last()),
            ],
            style().w_full().gap(1.5),
        );
        col_tw(
            [
                text_tw("row-reverse + order", style().text_xs().font_medium().text_color(palette::ZINC_400)).into(),
                row_a,
                row_b,
            ],
            style().flex_1().h_full().p(2.5).gap(2).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
        )
    }

    #[inline(never)]
    fn build_typed_page_24_bot_right() -> crate::fixtures::ParityElement {
        use iss::typed::*;
        let items = [
            m6_chip_semi("1", palette::WHITE, style().w_full().h(7).bg(palette::SKY_500).rounded_md().items_center().justify_center()),
            m6_chip_semi("2", palette::WHITE, style().w_full().h(7).bg(palette::EMERALD_500).rounded_md().items_center().justify_center()),
            m6_chip_semi("3", IssColor::hex(0x141416), style().w_full().h(7).bg(IssColor::hex(0xF5E027)).rounded_md().items_center().justify_center()),
        ];
        col_tw(
            [
                text_tw("col-reverse", style().text_xs().font_medium().text_color(palette::ZINC_400)).into(),
                col_tw(items, style().w_full().flex_1().flex_col_reverse().gap(1.5)),
            ],
            style().w(36).h_full().p(2.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
        )
    }

    #[inline(never)]
    fn build_typed_page_24() -> crate::fixtures::ParityElement {
        use iss::typed::*;
        col_tw(
            [
                row_tw([build_typed_page_24_top_left(), build_typed_page_24_top_right()], style().w_full().gap(2.5).items_stretch()),
                row_tw([build_typed_page_24_bot_left(), build_typed_page_24_bot_right()], style().w_full().flex_1().gap(2.5).items_stretch()),
            ],
            style().w_full().h_full().p(3).gap(2.5).bg(palette::ZINC_950),
        )
    }

    #[inline(never)]
    fn assert_typed_matches_tw_page_24() {
        let tw_24 = crate::harness::render_iced(&page_24_flex_wrap_order_basis());
        let typed_elem = build_typed_page_24();
        let typed_img = crate::harness::render_iced_element(typed_elem);
        assert_eq!(
            tw_24.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_24_flex_wrap_order_basis"
        );
    }

    #[inline(never)]
    fn build_typed_page_25_r1() -> crate::fixtures::ParityElement {
        use iss::typed::*;
        row_tw(
            [
                m6_chip_semi("none", palette::ZINC_200, style().flex_none().px(3).h(6).bg(palette::ZINC_700).rounded_md().items_center().justify_center()),
                m6_chip_semi("initial", palette::WHITE, style().flex_initial().px(3).h(6).bg(palette::SKY_500).rounded_md().items_center().justify_center()),
                m6_chip_semi("flex-auto", IssColor::hex(0x141416), style().flex_auto().px(3).h(6).bg(IssColor::hex(0xF5E027)).rounded_md().items_center().justify_center()),
            ],
            style().w_full().p(1.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
        )
    }

    #[inline(never)]
    fn build_typed_page_25_r2() -> crate::fixtures::ParityElement {
        use iss::typed::*;
        row_tw(
            [
                m6_chip_semi("g-0", palette::ZINC_200, style().w(16).grow_0().h(6).bg(palette::ZINC_700).rounded_md().items_center().justify_center()),
                m6_chip_semi("grow", palette::WHITE, style().w(16).grow().h(6).bg(palette::EMERALD_500).rounded_md().items_center().justify_center()),
                m6_chip_semi("grow-2", palette::WHITE, style().w(16).grow_n(2).h(6).bg(palette::VIOLET_500).rounded_md().items_center().justify_center()),
            ],
            style().w_full().p(1.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
        )
    }

    #[inline(never)]
    fn build_typed_page_25_r3() -> crate::fixtures::ParityElement {
        use iss::typed::*;
        row_tw(
            [
                m6_chip_semi("shrink-0", palette::WHITE, style().w_px(150).shrink_0().h(6).bg(palette::ROSE_500).rounded_md().items_center().justify_center()),
                m6_chip_semi("shrink", palette::WHITE, style().w_px(200).shrink().h(6).bg(palette::SKY_500).rounded_md().items_center().justify_center()),
                m6_chip_semi("shrink-2", IssColor::hex(0x141416), style().w_px(200).shrink_n(2).h(6).bg(palette::AMBER_400).rounded_md().items_center().justify_center()),
            ],
            style().w_full().p(1.5).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl(),
        )
    }

    #[inline(never)]
    fn build_typed_page_25_r4_left() -> crate::fixtures::ParityElement {
        use iss::typed::*;
        let a = row_tw(
            [
                m6_empty(style().w(12).h(6).bg(palette::SKY_500).rounded_md()),
                m6_empty(style().w(12).h(6).bg(palette::EMERALD_500).rounded_md()),
                m6_empty(style().w(12).h(6).bg(IssColor::hex(0xF5E027)).rounded_md()),
            ],
            style().w_full().p(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl().justify_around(),
        );
        let b = row_tw(
            [
                m6_empty(style().w(12).h(6).bg(palette::INDIGO_500).rounded_md()),
                m6_empty(style().w(12).h(6).bg(palette::VIOLET_500).rounded_md()),
                m6_empty(style().w(12).h(6).bg(palette::ROSE_500).rounded_md()),
            ],
            style().w_full().p(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl().justify_evenly(),
        );
        let c = row_tw(
            [
                m6_empty(style().flex_1().h(6).bg(palette::SKY_500).rounded_md().self_start()),
                m6_empty(style().flex_1().h(6).bg(palette::EMERALD_500).rounded_md().self_center()),
                m6_empty(style().flex_1().h(6).bg(IssColor::hex(0xF5E027)).rounded_md().self_end()),
                m6_empty(style().flex_1().bg(palette::VIOLET_500).rounded_md().self_stretch()),
            ],
            style().w_full().flex_1().p(2).gap(1.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl().items_start(),
        );
        col_tw([a, b, c], style().flex_1().h_full().gap(2))
    }

    #[inline(never)]
    fn build_typed_page_25_r4_right() -> crate::fixtures::ParityElement {
        use iss::typed::*;
        row_tw(
            [
                m6_empty(style().w(12).h(7).bg(palette::SKY_500).rounded_md()),
                m6_empty(style().w(12).h(7).bg(palette::EMERALD_500).rounded_md()),
                m6_empty(style().w(12).h(7).bg(IssColor::hex(0xF5E027)).rounded_md()),
                m6_empty(style().w(12).h(7).bg(palette::VIOLET_500).rounded_md()),
                m6_empty(style().w(12).h(7).bg(palette::ROSE_500).rounded_md()),
                m6_empty(style().w(12).h(7).bg(palette::AMBER_400).rounded_md()),
            ],
            style().w(44).h_full().p(2).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl().flex_wrap().gap_x(1.5).content_between(),
        )
    }

    #[inline(never)]
    fn build_typed_page_25() -> crate::fixtures::ParityElement {
        use iss::typed::*;
        col_tw(
            [
                build_typed_page_25_r1(),
                build_typed_page_25_r2(),
                build_typed_page_25_r3(),
                row_tw([build_typed_page_25_r4_left(), build_typed_page_25_r4_right()], style().w_full().flex_1().gap(2).items_stretch()),
            ],
            style().w_full().h_full().p(3).gap(2).bg(palette::ZINC_950),
        )
    }

    #[inline(never)]
    fn assert_typed_matches_tw_page_25() {
        let tw_25 = crate::harness::render_iced(&page_25_flex_grow_shrink_align());
        let typed_elem = build_typed_page_25();
        let typed_img = crate::harness::render_iced_element(typed_elem);
        assert_eq!(
            tw_25.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_25_flex_grow_shrink_align"
        );
    }

    #[inline(never)]
    fn build_typed_page_26_top() -> crate::fixtures::ParityElement {
        use iss::typed::*;
        grid_tw(
            [
                m6_chip_semi("full", IssColor::hex(0x141416), style().col_span_full().bg(IssColor::hex(0xF5E027)).rounded_lg().items_center().justify_center()),
                m6_chip_semi("r2", palette::WHITE, style().row_span(2).bg(palette::SKY_500).rounded_lg().items_center().justify_center()),
                m6_chip_semi("2..4", palette::WHITE, style().col_start(2).col_end(4).bg(palette::EMERALD_500).rounded_lg().items_center().justify_center()),
                m6_chip_semi("4", palette::WHITE, style().bg(palette::VIOLET_500).rounded_lg().items_center().justify_center()),
                m6_chip_semi("c2", palette::WHITE, style().col_span(2).bg(palette::ROSE_500).rounded_lg().items_center().justify_center()),
                m6_chip_semi("6", palette::WHITE, style().bg(palette::INDIGO_500).rounded_lg().items_center().justify_center()),
            ],
            style().w_full().h_px(146).grid_cols(4).grid_rows(3).gap(2).p(2.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_2xl().items_stretch(),
        )
    }

    #[inline(never)]
    fn build_typed_page_26_bot() -> crate::fixtures::ParityElement {
        use iss::typed::*;
        grid_tw(
            [
                m6_chip_semi("1", palette::WHITE, style().col_span(2).bg(palette::SKY_500).rounded_lg().items_center().justify_center()),
                m6_chip_semi("2", palette::WHITE, style().col_span(3).bg(palette::EMERALD_500).rounded_lg().items_center().justify_center()),
                m6_chip_semi("3", IssColor::hex(0x141416), style().bg(IssColor::hex(0xF5E027)).rounded_lg().items_center().justify_center()),
                m6_chip_semi("4", palette::WHITE, style().bg(palette::VIOLET_500).rounded_lg().items_center().justify_center()),
                m6_chip_semi("5", palette::WHITE, style().bg(palette::ROSE_500).rounded_lg().items_center().justify_center()),
            ],
            style().w_full().grid_cols(4).grid_flow_dense().auto_rows_px(48).gap(2).p(2.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_2xl().items_stretch(),
        )
    }

    #[inline(never)]
    fn build_typed_page_26() -> crate::fixtures::ParityElement {
        use iss::typed::*;
        col_tw(
            [build_typed_page_26_top(), build_typed_page_26_bot()],
            style().w_full().h_full().p(3).gap(2.5).bg(palette::ZINC_950),
        )
    }

    #[inline(never)]
    fn assert_typed_matches_tw_page_26() {
        let tw_26 = crate::harness::render_iced(&page_26_grid_spans_rows_flow());
        let typed_elem = build_typed_page_26();
        let typed_img = crate::harness::render_iced_element(typed_elem);
        assert_eq!(
            tw_26.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_26_grid_spans_rows_flow"
        );
    }

    #[inline(never)]
    fn build_typed_page_27_q1() -> crate::fixtures::ParityElement {
        use iss::typed::*;
        grid_tw(
            [
                m6_chip("center", palette::WHITE, style().w(16).h(8).bg(palette::SKY_500).rounded_md().items_center().justify_center()),
                m6_chip("j-start", palette::WHITE, style().w(16).h(8).bg(palette::EMERALD_500).rounded_md().items_center().justify_center().justify_self_start()),
                m6_chip("j-end", palette::WHITE, style().w(16).h(8).bg(palette::VIOLET_500).rounded_md().items_center().justify_center().justify_self_end()),
                m6_chip("j-stretch", IssColor::hex(0x141416), style().h(8).bg(IssColor::hex(0xF5E027)).rounded_md().items_center().justify_center().justify_self_stretch()),
            ],
            style().w_full().h_full().grid_cols(2).grid_rows(2).gap(2).p(2.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl().justify_items_center().items_center(),
        )
    }

    #[inline(never)]
    fn build_typed_page_27_q2() -> crate::fixtures::ParityElement {
        use iss::typed::*;
        grid_tw(
            [
                m6_chip("p-end", palette::WHITE, style().w(14).h(8).bg(palette::SKY_500).rounded_md().items_center().justify_center()),
                m6_chip("s-start", palette::WHITE, style().w(14).h(8).bg(palette::EMERALD_500).rounded_md().items_center().justify_center().place_self_start()),
                m6_chip("s-ctr", palette::WHITE, style().w(14).h(8).bg(palette::ROSE_500).rounded_md().items_center().justify_center().place_self_center()),
                m6_chip("s-str", palette::WHITE, style().bg(palette::VIOLET_500).rounded_md().items_center().justify_center().place_self_stretch()),
            ],
            style().w_full().h_full().grid_cols(2).grid_rows(2).gap(2).p(2.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl().place_items_end(),
        )
    }

    #[inline(never)]
    fn build_typed_page_27_q3() -> crate::fixtures::ParityElement {
        use iss::typed::*;
        grid_tw(
            [
                m6_empty(style().bg(palette::SKY_500).rounded_md()),
                m6_empty(style().bg(palette::EMERALD_500).rounded_md()),
                m6_empty(style().bg(IssColor::hex(0xF5E027)).rounded_md()),
                m6_empty(style().bg(palette::VIOLET_500).rounded_md()),
            ],
            style().w_full().h_full().grid_cols_tracks(&[GridTrack::Px(64.0), GridTrack::Px(64.0)]).grid_rows_tracks(&[GridTrack::Px(36.0), GridTrack::Px(36.0)]).gap(2).p(2.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl().place_content_center().items_stretch(),
        )
    }

    #[inline(never)]
    fn build_typed_page_27_q4() -> crate::fixtures::ParityElement {
        use iss::typed::*;
        grid_tw(
            [
                m6_empty(style().bg(palette::INDIGO_500).rounded_md()),
                m6_empty(style().bg(palette::ROSE_500).rounded_md()),
                m6_empty(style().bg(palette::AMBER_400).rounded_md()),
                m6_empty(style().bg(palette::TEAL_500).rounded_md()),
            ],
            style().w_full().h_full().grid_cols_tracks(&[GridTrack::Px(64.0), GridTrack::Px(64.0)]).grid_rows_tracks(&[GridTrack::Px(36.0), GridTrack::Px(36.0)]).p(2.5).bg(palette::ZINC_900).border().border_color(palette::ZINC_800).rounded_xl().place_content_between().items_stretch(),
        )
    }

    #[inline(never)]
    fn build_typed_page_27() -> crate::fixtures::ParityElement {
        use iss::typed::*;
        grid_tw(
            [
                build_typed_page_27_q1(),
                build_typed_page_27_q2(),
                build_typed_page_27_q3(),
                build_typed_page_27_q4(),
            ],
            style().w_full().h_full().p(3).grid_cols(2).grid_rows(2).gap(2.5).bg(palette::ZINC_950).items_stretch(),
        )
    }

    #[inline(never)]
    fn assert_typed_matches_tw_page_27() {
        let tw_27 = crate::harness::render_iced(&page_27_place_alignment());
        let typed_elem = build_typed_page_27();
        let typed_img = crate::harness::render_iced_element(typed_elem);
        assert_eq!(
            tw_27.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() on page_27_place_alignment"
        );
    }
