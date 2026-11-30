//! `iss-parity`: 1:1 HTML (headless Chromium) vs Iced (`iced_tiny_skia`) pixel parity harness.

pub mod fixtures;
pub mod harness;

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use crate::fixtures::{
        all_fixtures, page_01_spacing, page_02_sizing, page_03_flexbox,
        page_04_backgrounds_colors, page_05_borders_radius, page_06_card_component,
        page_07_margins, page_08_typography, page_09_overflow, page_10_grid_dividers,
        page_11_app_shell, page_12_corners_sides, page_13_responsive_narrow,
        page_13_responsive_wide, page_14_dark_mode, page_15_overlays, page_16_aspect_ratio,
        page_17_columns, page_18_column_breaks, page_19_box_decoration,
        page_20_box_display_visibility, page_21_float_clear_isolation,
        page_22_object_fit_position, page_23_overflow_position_z, page_24_flex_wrap_order_basis,
        page_25_flex_grow_shrink_align, page_26_grid_spans_rows_flow, page_27_place_alignment,
        page_28_sizing_spacing_logical, page_29_font_style_tracking_transform,
        page_30_text_decoration, page_31_clamp_whitespace_wrap, page_32_lists_indent_align,
        page_33_bg_linear_gradients, page_34_bg_radial_conic_size_pos,
        page_35_border_styles_logical, page_36_outlines, page_37_shadows_inset_rings,
        page_38_text_shadow_opacity, page_39_blend_modes, page_40_masks,
        page_41_filters_color_matrix, page_42_filters_blur_drop_shadow,
        page_43_backdrop_filters_glass, page_44_tables, page_45_transforms_2d,
        page_46_transforms_3d_zoom, page_47_animations_transitions, page_48_svg_fill_stroke,
        page_49_accessibility_sr_only, page_50_interactivity_controls,
        page_51_interactivity_scroll_snap, page_52_interactivity_cursor_pointer,
        page_53_kitchen_sink_stress, test_pattern_handle, ParityFixture,
    };
    use crate::harness::{
        format_parity_markdown, run_fixture, run_fixture_with_image, stack_images_vertical,
        write_png_rgba,
    };

    fn optional_out_dir() -> Option<PathBuf> {
        std::env::var("ISS_PARITY_OUT_DIR").ok().map(PathBuf::from)
    }

    fn assert_fixture_parity(fixture: ParityFixture) {
        let out_dir = optional_out_dir();
        let metrics = run_fixture(&fixture, out_dir.as_deref());
        println!(
            "[PARITY] {}: tol_match={:.2}% exact={:.2}% mae={:.3} (min={:.1}%)",
            metrics.fixture_id,
            metrics.tol_match_pct,
            metrics.exact_match_pct,
            metrics.mae_rgb,
            metrics.min_required_pct
        );
        assert!(
            metrics.passed,
            "Parity failed for {}: got {:.2}% (exact {:.2}%, MAE {:.3}), required >= {:.1}%",
            metrics.fixture_id,
            metrics.tol_match_pct,
            metrics.exact_match_pct,
            metrics.mae_rgb,
            metrics.min_required_pct
        );
    }

    #[test]
    fn parity_page_01_spacing() {
        assert_fixture_parity(page_01_spacing());
    }

    #[test]
    fn parity_page_02_sizing() {
        assert_fixture_parity(page_02_sizing());
    }

    #[test]
    fn parity_page_03_flexbox() {
        assert_fixture_parity(page_03_flexbox());
    }

    #[test]
    fn parity_page_04_backgrounds_colors() {
        assert_fixture_parity(page_04_backgrounds_colors());
    }

    #[test]
    fn parity_page_05_borders_radius() {
        assert_fixture_parity(page_05_borders_radius());
    }

    #[test]
    fn parity_page_06_card_component() {
        assert_fixture_parity(page_06_card_component());
    }

    #[test]
    fn parity_page_07_margins() {
        assert_fixture_parity(page_07_margins());
    }

    #[test]
    fn parity_page_08_typography() {
        assert_fixture_parity(page_08_typography());
    }

    #[test]
    fn parity_page_09_overflow() {
        assert_fixture_parity(page_09_overflow());
    }

    #[test]
    fn parity_page_10_grid_dividers() {
        assert_fixture_parity(page_10_grid_dividers());
    }

    #[test]
    fn parity_page_11_app_shell() {
        let out_dir = optional_out_dir();
        let metrics = run_fixture(&page_11_app_shell(), out_dir.as_deref());
        println!(
            "[PARITY] {}: tol_match={:.2}% exact={:.2}% mae={:.3} (min={:.1}%)",
            metrics.fixture_id,
            metrics.tol_match_pct,
            metrics.exact_match_pct,
            metrics.mae_rgb,
            metrics.min_required_pct
        );
        assert!(metrics.passed);
        assert!(
            metrics.tol_match_pct > 97.94,
            "page_11_app_shell parity ({:.2}%) must climb above Milestone 2 baseline 97.94%",
            metrics.tol_match_pct
        );
    }

    #[test]
    fn page_11_middle_pane_rounded_overflow_has_zero_corner_poke_pixels() {
        let fixture = page_11_app_shell();
        let iced_img = crate::harness::render_iced(&fixture);

        // Outer canvas `#09090B` = (9, 9, 11)
        let canvas = [9u8, 9, 11];
        // Middle list pane bounds in 480x320:
        // p-3 (12) + sidebar w-24 (96) + gap-2.5 (10) = x: 118..230, y: 12..308
        let top_left_x = 118u32;
        let top_right_x = 230u32;
        let top_y = 12u32;

        let check_points = [
            ("top_left + (1, 1)", top_left_x + 1, top_y + 1),
            ("top_right - (2, -1)", top_right_x - 2, top_y + 1),
            ("top_left + (0, 0)", top_left_x, top_y),
            ("top_right - (1, 0)", top_right_x - 1, top_y),
            ("top_left + (2, 1)", top_left_x + 2, top_y + 1),
            ("top_right - (3, -1)", top_right_x - 3, top_y + 1),
        ];

        for (label, x, y) in check_points {
            let px = iced_img.pixel(x, y);
            assert_eq!(
                [px[0], px[1], px[2]],
                canvas,
                "Rounded corner poke detected at {label} ({x}, {y}): got RGB {:?}, expected outer canvas {:?}",
                [px[0], px[1], px[2]],
                canvas
            );
        }
    }

    #[test]
    fn parity_page_12_corners_sides() {
        assert_fixture_parity(page_12_corners_sides());
    }

    #[test]
    fn parity_page_13_responsive() {
        let out_dir = optional_out_dir();
        let (m_narrow, img_narrow) = run_fixture_with_image(&page_13_responsive_narrow());
        let (m_wide, img_wide) = run_fixture_with_image(&page_13_responsive_wide());

        println!(
            "[PARITY] page_13_responsive (360px): tol_match={:.2}% exact={:.2}% mae={:.3}",
            m_narrow.tol_match_pct, m_narrow.exact_match_pct, m_narrow.mae_rgb
        );
        println!(
            "[PARITY] page_13_responsive (720px): tol_match={:.2}% exact={:.2}% mae={:.3}",
            m_wide.tol_match_pct, m_wide.exact_match_pct, m_wide.mae_rgb
        );

        if let Some(dir) = out_dir.as_deref() {
            let combined = stack_images_vertical(&img_narrow, &img_wide);
            write_png_rgba(&dir.join("page_13_responsive.png"), &combined);
        }

        assert!(
            m_narrow.passed,
            "Parity failed for page_13_responsive (360px): got {:.2}% < {:.1}%",
            m_narrow.tol_match_pct, m_narrow.min_required_pct
        );
        assert!(
            m_wide.passed,
            "Parity failed for page_13_responsive (720px): got {:.2}% < {:.1}%",
            m_wide.tol_match_pct, m_wide.min_required_pct
        );
    }

    #[test]
    fn parity_page_14_dark_mode() {
        assert_fixture_parity(page_14_dark_mode());
    }

    #[test]
    fn parity_page_15_overlays() {
        assert_fixture_parity(page_15_overlays());
    }

    #[test]
    fn parity_page_16_aspect_ratio() {
        assert_fixture_parity(page_16_aspect_ratio());
    }

    #[test]
    fn parity_page_17_columns() {
        assert_fixture_parity(page_17_columns());
    }

    #[test]
    fn parity_page_18_column_breaks() {
        assert_fixture_parity(page_18_column_breaks());
    }

    #[test]
    fn parity_page_19_box_decoration() {
        assert_fixture_parity(page_19_box_decoration());
    }

    #[test]
    fn parity_page_20_box_display_visibility() {
        assert_fixture_parity(page_20_box_display_visibility());
    }

    #[test]
    fn parity_page_21_float_clear_isolation() {
        assert_fixture_parity(page_21_float_clear_isolation());
    }

    #[test]
    fn parity_page_22_object_fit_position() {
        assert_fixture_parity(page_22_object_fit_position());
    }

    #[test]
    fn parity_page_23_overflow_position_z() {
        assert_fixture_parity(page_23_overflow_position_z());
    }

    #[test]
    fn parity_page_24_flex_wrap_order_basis() {
        assert_fixture_parity(page_24_flex_wrap_order_basis());
    }

    #[test]
    fn parity_page_25_flex_grow_shrink_align() {
        assert_fixture_parity(page_25_flex_grow_shrink_align());
    }

    #[test]
    fn parity_page_26_grid_spans_rows_flow() {
        assert_fixture_parity(page_26_grid_spans_rows_flow());
    }

    #[test]
    fn parity_page_27_place_alignment() {
        assert_fixture_parity(page_27_place_alignment());
    }

    #[test]
    fn parity_page_28_sizing_spacing_logical() {
        assert_fixture_parity(page_28_sizing_spacing_logical());
    }

    #[test]
    fn parity_page_29_font_style_tracking_transform() {
        assert_fixture_parity(page_29_font_style_tracking_transform());
    }

    #[test]
    fn parity_page_30_text_decoration() {
        assert_fixture_parity(page_30_text_decoration());
    }

    #[test]
    fn parity_page_31_clamp_whitespace_wrap() {
        assert_fixture_parity(page_31_clamp_whitespace_wrap());
    }

    #[test]
    fn parity_page_32_lists_indent_align() {
        assert_fixture_parity(page_32_lists_indent_align());
    }

    #[test]
    fn parity_page_33_bg_linear_gradients() {
        assert_fixture_parity(page_33_bg_linear_gradients());
    }

    #[test]
    fn parity_page_34_bg_radial_conic_size_pos() {
        assert_fixture_parity(page_34_bg_radial_conic_size_pos());
    }

    #[test]
    fn parity_page_35_border_styles_logical() {
        assert_fixture_parity(page_35_border_styles_logical());
    }

    #[test]
    fn parity_page_36_outlines() {
        assert_fixture_parity(page_36_outlines());
    }

    #[test]
    fn parity_page_37_shadows_inset_rings() {
        assert_fixture_parity(page_37_shadows_inset_rings());
    }

    #[test]
    fn parity_page_38_text_shadow_opacity() {
        assert_fixture_parity(page_38_text_shadow_opacity());
    }

    #[test]
    fn parity_page_39_blend_modes() {
        assert_fixture_parity(page_39_blend_modes());
    }

    #[test]
    fn parity_page_40_masks() {
        assert_fixture_parity(page_40_masks());
    }

    #[test]
    fn parity_page_41_filters_color_matrix() {
        assert_fixture_parity(page_41_filters_color_matrix());
    }

    #[test]
    fn parity_page_42_filters_blur_drop_shadow() {
        assert_fixture_parity(page_42_filters_blur_drop_shadow());
    }

    #[test]
    fn parity_page_43_backdrop_filters_glass() {
        assert_fixture_parity(page_43_backdrop_filters_glass());
    }

    #[test]
    fn parity_page_44_tables() {
        assert_fixture_parity(page_44_tables());
    }

    #[test]
    fn parity_page_45_transforms_2d() {
        assert_fixture_parity(page_45_transforms_2d());
    }

    #[test]
    fn parity_page_46_transforms_3d_zoom() {
        assert_fixture_parity(page_46_transforms_3d_zoom());
    }

    #[test]
    fn parity_page_47_animations_transitions() {
        assert_fixture_parity(page_47_animations_transitions());
    }

    #[test]
    fn parity_page_48_svg_fill_stroke() {
        assert_fixture_parity(page_48_svg_fill_stroke());
    }

    #[test]
    fn parity_page_49_accessibility_sr_only() {
        assert_fixture_parity(page_49_accessibility_sr_only());
    }

    #[test]
    fn parity_page_50_interactivity_controls() {
        assert_fixture_parity(page_50_interactivity_controls());
    }

    #[test]
    fn parity_page_51_interactivity_scroll_snap() {
        assert_fixture_parity(page_51_interactivity_scroll_snap());
    }

    #[test]
    fn parity_page_52_interactivity_cursor_pointer() {
        assert_fixture_parity(page_52_interactivity_cursor_pointer());
    }

    #[test]
    fn parity_page_53_kitchen_sink_stress() {
        assert_fixture_parity(page_53_kitchen_sink_stress());
    }

    #[test]
    fn typed_rust_builder_surface_is_bit_identical_to_tw_surface_m15() {
        use iced::widget::Space;
        use iss::{box_tw, col_tw, grid_tw, row_tw, stack_tw, svg_tw, text_tw, tw, typed::*};
        use iss::{SvgLineCap, SvgLineJoin, SvgScene};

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

    #[inline(never)]
    fn assert_typed_matches_tw_page_47() {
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
    fn assert_typed_matches_tw_page_48() {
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
    fn assert_typed_matches_tw_page_49() {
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

    #[inline(never)]
    fn assert_typed_matches_tw_page_41() {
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
    fn assert_typed_matches_tw_page_42() {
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
    fn assert_typed_matches_tw_page_43() {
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

    #[inline(never)]
    fn assert_typed_matches_tw_page_28() {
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
    fn assert_typed_matches_tw_page_29() {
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
    fn assert_typed_matches_tw_page_30() {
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
    fn assert_typed_matches_tw_page_31() {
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
    fn assert_typed_matches_tw_page_32() {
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
    fn m6_chip(label: &'static str, text_color: iss::IssColor, box_style: iss::IssStyle) -> crate::fixtures::ParityElement {
        use iss::typed::*;
        box_tw(
            text_tw(label, style().text_xs().font_bold().text_color(text_color)),
            box_style,
        )
    }

    #[inline(never)]
    fn m6_chip_semi(label: &'static str, text_color: iss::IssColor, box_style: iss::IssStyle) -> crate::fixtures::ParityElement {
        use iss::typed::*;
        box_tw(
            text_tw(label, style().text_xs().font_semibold().text_color(text_color)),
            box_style,
        )
    }

    #[inline(never)]
    fn m6_empty(box_style: iss::IssStyle) -> crate::fixtures::ParityElement {
        use iced::widget::Space;
        use iss::typed::*;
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

    #[inline(never)]
    fn assert_typed_matches_tw_page_16() {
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
    fn assert_typed_matches_tw_page_17() {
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
    fn assert_typed_matches_tw_page_18() {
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
    fn assert_typed_matches_tw_page_19() {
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

    #[test]
    fn typed_rust_builder_surface_is_bit_identical_to_tw_surface_on_page_14_dark_mode() {
        use iced::widget::Space;
        use iss::typed::*;

        let fixture = page_14_dark_mode();
        let tw_img = crate::harness::render_iced(&fixture);

        let build_typed_card = |is_dark: bool| -> crate::fixtures::ParityElement {
            let theme = IssTheme::from_dark(is_dark);

            let wrap_s = theme.resolve(
                style()
                    .flex_1()
                    .h_full()
                    .p(4)
                    .justify_center()
                    .bg(palette::ZINC_100)
                    .dark(|d| d.bg(palette::ZINC_950)),
            );
            let card_s = theme.resolve(
                style()
                    .w_full()
                    .p(4)
                    .gap(3)
                    .bg(palette::WHITE)
                    .border()
                    .border_color(palette::ZINC_200)
                    .rounded_2xl()
                    .shadow_md()
                    .dark(|d| d.bg(palette::ZINC_900).border_color(palette::ZINC_800)),
            );
            let icon_s = theme.resolve(
                style()
                    .size(7)
                    .bg(palette::ZINC_900)
                    .rounded_lg()
                    .dark(|d| d.bg(IssColor::hex(0xF5E027))),
            );
            let title_s = theme.resolve(
                style()
                    .text_sm()
                    .font_bold()
                    .text_color(palette::ZINC_900)
                    .dark(|d| d.text_color(palette::ZINC_100)),
            );
            let badge_box_s = theme.resolve(
                style()
                    .px(2)
                    .py(0.5)
                    .bg(palette::EMERALD_100)
                    .border()
                    .border_color(palette::EMERALD_300)
                    .rounded_full()
                    .dark(|d| {
                        d.bg(palette::EMERALD_500.alpha(20))
                            .border_color(palette::EMERALD_500.alpha(40))
                    }),
            );
            let badge_txt_s = theme.resolve(
                style()
                    .text_xs()
                    .font_semibold()
                    .text_color(palette::EMERALD_700)
                    .dark(|d| d.text_color(palette::EMERALD_400)),
            );
            let desc_s = theme.resolve(
                style()
                    .w_full()
                    .text_xs()
                    .text_color(palette::ZINC_600)
                    .dark(|d| d.text_color(palette::ZINC_400)),
            );
            let stat_box_s = theme.resolve(
                style()
                    .w_full()
                    .p(2.5)
                    .gap(1)
                    .bg(palette::ZINC_100)
                    .border()
                    .border_color(palette::ZINC_200)
                    .rounded_xl()
                    .dark(|d| d.bg(palette::ZINC_800).border_color(palette::ZINC_700)),
            );
            let stat_lbl_s = theme.resolve(
                style()
                    .text_xs()
                    .text_color(palette::ZINC_500)
                    .dark(|d| d.text_color(palette::ZINC_400)),
            );
            let stat_val_s = theme.resolve(
                style()
                    .text_xs()
                    .font_mono()
                    .font_bold()
                    .text_color(palette::ZINC_900)
                    .dark(|d| d.text_color(IssColor::hex(0xF5E027))),
            );
            let btn_s = theme.resolve(
                style()
                    .w_full()
                    .px(3)
                    .py(2)
                    .justify_center()
                    .bg(palette::ZINC_900)
                    .rounded_lg()
                    .dark(|d| d.bg(IssColor::hex(0xF5E027))),
            );
            let btn_txt_s = theme.resolve(
                style()
                    .text_xs()
                    .font_bold()
                    .text_color(palette::WHITE)
                    .dark(|d| d.text_color(IssColor::hex(0x141416))),
            );

            col_tw(
                [col_tw(
                    [
                        row_tw(
                            [
                                row_tw(
                                    [
                                        box_tw(Space::new(0, 0), icon_s),
                                        text_tw("Vault Key", title_s).into(),
                                    ],
                                    style().items_center().gap(2),
                                ),
                                box_tw(text_tw("SYNC", badge_txt_s), badge_box_s),
                            ],
                            style().w_full().items_center().justify_between().gap(2),
                        ),
                        text_tw("One component, zero duplicate closures.", desc_s).into(),
                        col_tw(
                            [
                                text_tw("Cipher", stat_lbl_s).into(),
                                text_tw("XChaCha20", stat_val_s).into(),
                            ],
                            stat_box_s,
                        ),
                        button_tw(text_tw("Continue", btn_txt_s), btn_s)
                            .on_press(())
                            .into(),
                    ],
                    card_s,
                )],
                wrap_s,
            )
        };

        let typed_tree = row_tw(
            [build_typed_card(false), build_typed_card(true)],
            style().w_full().h_full().bg(palette::ZINC_950),
        );

        let typed_img = crate::harness::render_iced_element(typed_tree);
        assert_eq!(
            tw_img.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() surface on page_14_dark_mode"
        );
    }

    #[test]
    fn typed_rust_builder_surface_is_bit_identical_to_tw_surface() {
        use iced::widget::Space;
        use iss::typed::*;

        let fixture = page_06_card_component();
        let tw_img = crate::harness::render_iced(&fixture);

        let typed_tree: crate::fixtures::ParityElement = col_tw(
            [col_tw(
                [
                    row_tw(
                        [
                            row_tw(
                                [
                                    box_tw(
                                        Space::new(0, 0),
                                        style().size(10).bg(IssColor::hex(0xF5E027)).rounded_xl(),
                                    ),
                                    col_tw(
                                        [
                                            text_tw(
                                                "ISS Vault",
                                                style()
                                                    .text_base()
                                                    .font_bold()
                                                    .text_color(palette::WHITE),
                                            )
                                            .into(),
                                            text_tw(
                                                "Zero-knowledge sync ready",
                                                style()
                                                    .text_xs()
                                                    .font_normal()
                                                    .text_color(palette::ZINC_400),
                                            )
                                            .into(),
                                        ],
                                        style().gap(1),
                                    ),
                                ],
                                style().items_center().gap(3),
                            ),
                            box_tw(
                                text_tw(
                                    "LOCKED",
                                    style()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(palette::EMERALD_400),
                                ),
                                style()
                                    .px(2.5)
                                    .py(1)
                                    .bg(palette::EMERALD_500.alpha(20))
                                    .border()
                                    .border_color(palette::EMERALD_500.alpha(40))
                                    .rounded_full(),
                            ),
                        ],
                        style().w_full().items_center().justify_between().gap(3),
                    ),
                    box_tw(
                        Space::new(0, 0),
                        style().w_full().h_px(1).bg(IssColor::hex(0x27272A)),
                    ),
                    row_tw(
                        [
                            col_tw(
                                [
                                    text_tw(
                                        "Items",
                                        style().text_xs().text_color(palette::ZINC_400),
                                    )
                                    .into(),
                                    text_tw(
                                        "128",
                                        style()
                                            .text_xl()
                                            .font_bold()
                                            .text_color(palette::WHITE),
                                    )
                                    .into(),
                                ],
                                style()
                                    .flex_1()
                                    .p(3)
                                    .gap(1)
                                    .bg(palette::ZINC_900)
                                    .border()
                                    .border_color(palette::ZINC_800)
                                    .rounded_xl(),
                            ),
                            col_tw(
                                [
                                    text_tw(
                                        "2FA Codes",
                                        style().text_xs().text_color(palette::ZINC_400),
                                    )
                                    .into(),
                                    text_tw(
                                        "14",
                                        style()
                                            .text_xl()
                                            .font_bold()
                                            .text_color(IssColor::hex(0xF5E027)),
                                    )
                                    .into(),
                                ],
                                style()
                                    .flex_1()
                                    .p(3)
                                    .gap(1)
                                    .bg(palette::ZINC_900)
                                    .border()
                                    .border_color(palette::ZINC_800)
                                    .rounded_xl(),
                            ),
                        ],
                        style().w_full().gap(3),
                    ),
                    row_tw(
                        [
                            button_tw(
                                text_tw(
                                    "Settings",
                                    style()
                                        .text_sm()
                                        .font_medium()
                                        .text_color(palette::ZINC_200),
                                ),
                                style()
                                    .px(4)
                                    .py(2)
                                    .bg(palette::ZINC_800)
                                    .hover(|h| h.bg(palette::ZINC_700))
                                    .border()
                                    .border_color(palette::ZINC_700)
                                    .rounded_lg(),
                            )
                            .on_press(())
                            .into(),
                            button_tw(
                                text_tw(
                                    "Unlock",
                                    style()
                                        .text_sm()
                                        .font_bold()
                                        .text_color(IssColor::hex(0x141416)),
                                ),
                                style()
                                    .px(4)
                                    .py(2)
                                    .bg(IssColor::hex(0xF5E027))
                                    .hover(|h| h.bg(palette::YELLOW_300))
                                    .rounded_lg(),
                            )
                            .on_press(())
                            .into(),
                        ],
                        style().w_full().gap(3).justify_end().items_center(),
                    ),
                ],
                style()
                    .w_full()
                    .p(5)
                    .gap(4)
                    .bg(IssColor::hex(0x141416))
                    .border()
                    .border_color(IssColor::hex(0x27272A))
                    .rounded_2xl()
                    .shadow_lg(),
            )],
            style()
                .w_full()
                .h_full()
                .p(6)
                .items_center()
                .justify_center()
                .bg(palette::ZINC_950),
        );

        let typed_img = crate::harness::render_iced_element(typed_tree);
        assert_eq!(
            tw_img.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() surface on page_06"
        );
    }

    #[inline(never)]
    fn build_typed_page_11_sidebar() -> crate::fixtures::ParityElement {
        use iced::widget::Space;
        use iss::typed::*;

        col_tw(
            [
                row_tw(
                    [
                        box_tw(
                            Space::new(0, 0),
                            style().size(6).bg(IssColor::hex(0xF5E027)).rounded_md(),
                        ),
                        text_tw(
                            "Vault",
                            style().text_sm().font_bold().text_color(palette::WHITE),
                        )
                        .into(),
                    ],
                    style().w_full().items_center().gap(2).pb(1),
                ),
                box_tw(
                    text_tw(
                        "All Items",
                        style().text_xs().font_semibold().text_color(palette::WHITE),
                    ),
                    style()
                        .w_full()
                        .px(2)
                        .py(1.5)
                        .bg(palette::ZINC_800)
                        .rounded_lg(),
                ),
                box_tw(
                    text_tw(
                        "Favorites",
                        style()
                            .text_xs()
                            .font_medium()
                            .text_color(palette::ZINC_400),
                    ),
                    style().w_full().px(2).py(1.5).rounded_lg(),
                ),
                box_tw(
                    text_tw(
                        "2FA Codes",
                        style()
                            .text_xs()
                            .font_medium()
                            .text_color(palette::ZINC_400),
                    ),
                    style().w_full().px(2).py(1.5).rounded_lg(),
                ),
                box_tw(
                    text_tw(
                        "Notes",
                        style()
                            .text_xs()
                            .font_medium()
                            .text_color(palette::ZINC_400),
                    ),
                    style().w_full().px(2).py(1.5).rounded_lg(),
                ),
            ],
            style()
                .w(24)
                .h_full()
                .p(2.5)
                .gap(2)
                .bg(IssColor::hex(0x101014))
                .border()
                .border_color(IssColor::hex(0x1F1F24))
                .rounded_2xl(),
        )
    }

    #[inline(never)]
    fn build_typed_page_11_list() -> crate::fixtures::ParityElement {
        use iss::typed::*;

        col_tw(
            [
                col_tw(
                    [
                        text_tw(
                            "GitHub",
                            style().text_xs().font_semibold().text_color(palette::WHITE),
                        )
                        .into(),
                        text_tw(
                            "dev@wss.io",
                            style().text_xs().text_color(palette::ZINC_400),
                        )
                        .into(),
                    ],
                    style()
                        .w_full()
                        .p(2.5)
                        .gap(0.5)
                        .bg(palette::ZINC_800.alpha(80)),
                ),
                col_tw(
                    [
                        text_tw(
                            "Linear",
                            style()
                                .text_xs()
                                .font_medium()
                                .text_color(palette::ZINC_200),
                        )
                        .into(),
                        text_tw(
                            "ops@wss.io",
                            style().text_xs().text_color(palette::ZINC_500),
                        )
                        .into(),
                    ],
                    style().w_full().p(2.5).gap(0.5),
                ),
                col_tw(
                    [
                        text_tw(
                            "Cloudflare",
                            style()
                                .text_xs()
                                .font_medium()
                                .text_color(palette::ZINC_200),
                        )
                        .into(),
                        text_tw(
                            "dns@wss.io",
                            style().text_xs().text_color(palette::ZINC_500),
                        )
                        .into(),
                    ],
                    style().w_full().p(2.5).gap(0.5),
                ),
            ],
            style()
                .w(28)
                .h_full()
                .bg(IssColor::hex(0x141416))
                .border()
                .border_color(IssColor::hex(0x232329))
                .rounded_2xl()
                .overflow_hidden()
                .divide_y()
                .divide_color(palette::ZINC_800),
        )
    }

    #[inline(never)]
    fn build_typed_page_11_detail_header() -> crate::fixtures::ParityElement {
        use iss::typed::*;

        row_tw(
            [
                col_tw(
                    [
                        text_tw(
                            "GitHub",
                            style()
                                .text_base()
                                .font_bold()
                                .text_color(palette::WHITE),
                        )
                        .into(),
                        text_tw(
                            "github.com",
                            style().text_xs().text_color(palette::ZINC_400),
                        )
                        .into(),
                    ],
                    style().gap(0.5),
                ),
                row_tw(
                    [
                        button_tw(
                            text_tw(
                                "Edit",
                                style()
                                    .text_xs()
                                    .font_medium()
                                    .whitespace_nowrap()
                                    .text_color(palette::ZINC_200),
                            ),
                            style()
                                .px(2.5)
                                .py(1)
                                .bg(palette::ZINC_800)
                                .hover(|h| h.bg(palette::ZINC_700))
                                .rounded_full(),
                        )
                        .on_press(())
                        .into(),
                        button_tw(
                            text_tw(
                                "Copy",
                                style()
                                    .text_xs()
                                    .font_bold()
                                    .whitespace_nowrap()
                                    .text_color(IssColor::hex(0x141416)),
                            ),
                            style()
                                .px(2.5)
                                .py(1)
                                .bg(IssColor::hex(0xF5E027))
                                .hover(|h| h.bg(palette::YELLOW_300))
                                .rounded_full(),
                        )
                        .on_press(())
                        .into(),
                    ],
                    style().gap(1.5).items_center(),
                ),
            ],
            style().w_full().items_center().justify_between().gap(2),
        )
    }

    #[inline(never)]
    fn build_typed_page_11_detail_grid() -> crate::fixtures::ParityElement {
        use iss::typed::*;

        grid_tw(
            [
                col_tw(
                    [
                        text_tw(
                            "Strength",
                            style().text_xs().text_color(palette::ZINC_400),
                        )
                        .into(),
                        text_tw(
                            "Strong",
                            style()
                                .text_sm()
                                .font_bold()
                                .text_color(palette::EMERALD_400),
                        )
                        .into(),
                    ],
                    style()
                        .w_full()
                        .p(2)
                        .bg(palette::ZINC_900)
                        .border()
                        .border_color(palette::ZINC_800)
                        .rounded_xl(),
                ),
                col_tw(
                    [
                        text_tw(
                            "TOTP",
                            style().text_xs().text_color(palette::ZINC_400),
                        )
                        .into(),
                        text_tw(
                            "482 910",
                            style()
                                .text_sm()
                                .font_mono()
                                .font_bold()
                                .text_color(IssColor::hex(0xF5E027)),
                        )
                        .into(),
                    ],
                    style()
                        .w_full()
                        .p(2)
                        .bg(palette::ZINC_900)
                        .border()
                        .border_color(palette::ZINC_800)
                        .rounded_xl(),
                ),
            ],
            style().w_full().grid_cols(2).gap(2),
        )
    }

    #[inline(never)]
    fn build_typed_page_11_detail_rows() -> crate::fixtures::ParityElement {
        use iss::typed::*;

        col_tw(
            [
                row_tw(
                    [
                        text_tw(
                            "User",
                            style().text_xs().text_color(palette::ZINC_400),
                        )
                        .into(),
                        text_tw(
                            "dev@wss.io",
                            style()
                                .text_xs()
                                .font_medium()
                                .text_color(palette::ZINC_200),
                        )
                        .into(),
                    ],
                    style()
                        .w_full()
                        .px(2.5)
                        .py(2)
                        .justify_between()
                        .items_center(),
                ),
                row_tw(
                    [
                        text_tw(
                            "Sync",
                            style().text_xs().text_color(palette::ZINC_400),
                        )
                        .into(),
                        text_tw(
                            "Encrypted",
                            style()
                                .text_xs()
                                .font_semibold()
                                .text_color(palette::EMERALD_400),
                        )
                        .into(),
                    ],
                    style()
                        .w_full()
                        .px(2.5)
                        .py(2)
                        .justify_between()
                        .items_center(),
                ),
                row_tw(
                    [
                        text_tw(
                            "Key",
                            style().text_xs().text_color(palette::ZINC_400),
                        )
                        .into(),
                        text_tw(
                            "Ed25519",
                            style()
                                .text_xs()
                                .font_mono()
                                .text_color(palette::ZINC_200),
                        )
                        .into(),
                    ],
                    style()
                        .w_full()
                        .px(2.5)
                        .py(2)
                        .justify_between()
                        .items_center(),
                ),
            ],
            style()
                .w_full()
                .bg(palette::ZINC_900)
                .border()
                .border_color(palette::ZINC_800)
                .rounded_xl()
                .divide_y()
                .divide_color(palette::ZINC_800),
        )
    }

    #[inline(never)]
    fn build_typed_page_11_app_shell() -> crate::fixtures::ParityElement {
        use iss::typed::*;

        let detail = col_tw(
            [
                build_typed_page_11_detail_header(),
                build_typed_page_11_detail_grid(),
                build_typed_page_11_detail_rows(),
            ],
            style()
                .flex_1()
                .h_full()
                .p(3)
                .gap(2.5)
                .bg(IssColor::hex(0x141416))
                .border()
                .border_color(IssColor::hex(0x232329))
                .rounded_2xl(),
        );

        row_tw(
            [
                build_typed_page_11_sidebar(),
                build_typed_page_11_list(),
                detail,
            ],
            style()
                .w_full()
                .h_full()
                .p(3)
                .gap(2.5)
                .bg(IssColor::hex(0x09090B)),
        )
    }

    #[test]
    fn typed_rust_builder_surface_is_bit_identical_to_tw_surface_on_page_11_app_shell() {
        let fixture = page_11_app_shell();
        let tw_img = crate::harness::render_iced(&fixture);
        let typed_tree = build_typed_page_11_app_shell();
        let typed_img = crate::harness::render_iced_element(typed_tree);
        assert_eq!(
            tw_img.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() surface on page_11_app_shell"
        );
    }

    #[test]
    fn differential_fast_path_container_is_bit_identical_to_forced_iss_box() {
        use iced::widget::Space;
        use iss::{
            box_tw, box_tw_force_iss_box, col_tw, col_tw_force_iss_box, row_tw,
            row_tw_force_iss_box, text_tw, tw, FeatureFlags, IntoIss,
        };

        // Verify all styles below qualify for the zero-overhead native Iced Container fast path.
        let s_root = tw!("w-full h-full p-4 gap-3 bg-zinc-950");
        let s_card = tw!("w-full p-3.5 gap-2.5 bg-zinc-900 border border-zinc-800 rounded-2xl shadow-md");
        let s_header = tw!("w-full items-center justify-between gap-2");
        let s_badge = tw!("px-2.5 py-1 bg-yellow-400/15 border border-yellow-400/40 rounded-full");
        let s_pill_tl = tw!("w-20 h-10 p-2 bg-sky-500 rounded-tl-2xl rounded-br-lg border-2 border-sky-300");
        let s_pill_mid = tw!("w-24 h-10 p-2 bg-emerald-600 rounded-xl border border-emerald-400 shadow-sm");
        let s_pill_end = tw!("flex-1 h-10 p-2 bg-violet-600/80 rounded-lg border border-violet-400/60");
        let s_footer = tw!("w-full p-3 gap-2 bg-[#141416] border border-[#27272A] rounded-xl");
        let s_bar_bg = tw!("w-full h-3 bg-zinc-800 rounded-full");
        let s_bar_fg = tw!("w-40 h-3 bg-[#F5E027] rounded-full");

        for s in [
            s_root, s_card, s_badge, s_pill_tl, s_pill_mid, s_footer, s_bar_bg, s_bar_fg,
        ] {
            assert_eq!(
                s.into_iss().features(),
                FeatureFlags::NONE,
                "Expected fast-path FeatureFlags::NONE for differential test style"
            );
        }
        assert_eq!(
            s_header
                .into_iss()
                .features()
                .without(FeatureFlags::HAS_ALIGN_SNAP),
            FeatureFlags::NONE,
            "Expected row_tw header style to take the fast path once flex alignment is consumed"
        );

        let build_scene = |force_iss_box: bool| -> crate::fixtures::ParityElement {
            let mk_box = |c: crate::fixtures::ParityElement, s: iss::TwStyle| {
                if force_iss_box {
                    box_tw_force_iss_box(c, s)
                } else {
                    box_tw(c, s)
                }
            };
            let mk_row = |cs: Vec<crate::fixtures::ParityElement>, s: iss::TwStyle| {
                if force_iss_box {
                    row_tw_force_iss_box(cs, s)
                } else {
                    row_tw(cs, s)
                }
            };
            let mk_col = |cs: Vec<crate::fixtures::ParityElement>, s: iss::TwStyle| {
                if force_iss_box {
                    col_tw_force_iss_box(cs, s)
                } else {
                    col_tw(cs, s)
                }
            };

            let header = mk_row(
                vec![
                    text_tw("Differential Check", tw!("text-base font-bold text-white")).into(),
                    mk_box(
                        text_tw("FAST PATH", tw!("text-xs font-semibold text-yellow-300")).into(),
                        s_badge,
                    ),
                ],
                s_header,
            );
            let pills = mk_row(
                vec![
                    mk_box(text_tw("A", tw!("text-xs font-bold text-white")).into(), s_pill_tl),
                    mk_box(text_tw("B", tw!("text-xs font-bold text-white")).into(), s_pill_mid),
                    mk_box(text_tw("C", tw!("text-xs font-bold text-white")).into(), s_pill_end),
                ],
                tw!("w-full gap-2.5 items-center"),
            );
            let card = mk_col(vec![header, pills], s_card);
            let footer = mk_col(
                vec![
                    text_tw(
                        "Native Container vs Unified IssBox",
                        tw!("text-xs font-medium text-zinc-400"),
                    )
                    .into(),
                    mk_box(mk_box(Space::new(0, 0).into(), s_bar_fg), s_bar_bg),
                ],
                s_footer,
            );
            mk_col(vec![card, footer], s_root)
        };

        let fast_img = crate::harness::render_iced_element(build_scene(false));
        let full_img = crate::harness::render_iced_element(build_scene(true));
        assert_eq!(
            fast_img.data, full_img.data,
            "Native Iced Container fast path and forced IssBox full path MUST render 100.00% bit-for-bit identical RGBA output"
        );
    }

    #[test]
    fn differential_fast_path_text_is_bit_identical_to_forced_extended_text() {
        use iss::{col_tw, row_tw, text_tw, text_tw_force_extended, tw};

        let s_title = tw!("w-full text-lg font-bold text-white");
        let s_center = tw!("w-full text-sm font-semibold text-center text-sky-300 leading-5");
        let s_right = tw!("w-full text-xs font-mono text-right text-emerald-400");
        let s_serif = tw!("w-full text-base font-serif italic text-amber-300 leading-6");
        let s_wrap = tw!("w-full text-xs leading-4 text-zinc-200");
        let s_nowrap = tw!("text-xs font-medium whitespace-nowrap text-violet-300");

        let build_scene = |force_ext: bool| -> crate::fixtures::ParityElement {
            let mk_text = |txt: &'static str, s: iss::TwStyle| -> crate::fixtures::ParityElement {
                let widget = if force_ext {
                    text_tw_force_extended(txt, s)
                } else {
                    text_tw(txt, s)
                };
                assert_eq!(
                    widget.is_fast_path(),
                    !force_ext,
                    "text_tw must take Fast path and text_tw_force_extended must take Extended path"
                );
                widget.into()
            };

            let card = col_tw(
                vec![
                    mk_text("Fast vs Extended Text Parity", s_title),
                    mk_text("Centered medium line height 20px", s_center),
                    mk_text("Right-aligned mono 0123456789", s_right),
                    mk_text("Serif italic typography check", s_serif),
                    mk_text(
                        "Multi-line word wrapping across a constrained container width must match bit for bit between native Iced Text and ExtendedText.",
                        s_wrap,
                    ),
                    row_tw(
                        vec![
                            mk_text("Nowrap Left", s_nowrap),
                            mk_text("Nowrap Right", s_nowrap),
                        ],
                        tw!("w-full justify-between items-center"),
                    ),
                ],
                tw!("w-full h-full p-4 gap-2.5 bg-zinc-900 border border-zinc-800 rounded-2xl"),
            );
            col_tw(vec![card], tw!("w-full h-full p-3 bg-zinc-950"))
        };

        let fast_img = crate::harness::render_iced_element(build_scene(false));
        let ext_img = crate::harness::render_iced_element(build_scene(true));
        assert_eq!(
            fast_img.data, ext_img.data,
            "Native Iced Text fast path and forced ExtendedText path MUST render 100.00% bit-for-bit identical RGBA output"
        );
    }

    #[test]
    fn generate_parity_summary_when_requested() {
        if std::env::var("ISS_WRITE_PARITY_MD").ok().as_deref() != Some("1") {
            return;
        }
        let out_dir = optional_out_dir();
        let mut results = Vec::new();
        let mut img_13_narrow = None;
        let mut img_13_wide = None;

        for f in all_fixtures() {
            let (m, img) = run_fixture_with_image(&f);
            if let Some(dir) = out_dir.as_deref() {
                if f.id == "page_13_responsive_narrow" {
                    img_13_narrow = Some(img);
                } else if f.id == "page_13_responsive_wide" {
                    img_13_wide = Some(img);
                } else {
                    write_png_rgba(&dir.join(format!("{}.png", f.id)), &img);
                }
            }
            results.push(m);
        }

        if let (Some(dir), Some(n), Some(w)) = (out_dir.as_deref(), img_13_narrow, img_13_wide) {
            let combined = stack_images_vertical(&n, &w);
            write_png_rgba(&dir.join("page_13_responsive.png"), &combined);
        }

        for m in &results {
            assert!(
                m.passed,
                "Parity failed for {}: {:.2}% < {:.1}%",
                m.fixture_id, m.tol_match_pct, m.min_required_pct
            );
        }

        let md = format_parity_markdown(&results);
        let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .expect("workspace root")
            .to_path_buf();
        std::fs::write(repo_root.join("PARITY.md"), &md).expect("write PARITY.md");

        if let Ok(extra_report) = std::env::var("ISS_PARITY_REPORT_PATH") {
            let p = PathBuf::from(extra_report);
            if let Some(parent) = p.parent() {
                std::fs::create_dir_all(parent).expect("create report parent dir");
            }
            std::fs::write(&p, &md).expect("write extra parity report");
        }
    }
}
