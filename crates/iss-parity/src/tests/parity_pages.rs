//! All 54 headless-Chromium vs `iced_tiny_skia` pixel-parity tests (Pages 1-53).

use crate::fixtures::*;
use crate::harness::{run_fixture, run_fixture_with_image, stack_images_vertical, write_png_rgba};
use super::{assert_fixture_parity, optional_out_dir};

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
    fn parity_page_54_structural_nth_child_star() {
        assert_fixture_parity(page_54_structural_nth_child_star());
    }

    #[test]
    fn parity_page_55_group_peer_relational() {
        assert_fixture_parity(page_55_group_peer_relational());
    }

    #[test]
    fn parity_page_56_native_tw_ergonomics() {
        assert_fixture_parity(page_56_native_tw_ergonomics());
    }

    #[test]
    fn parity_page_57_pseudo_elements() {
        assert_fixture_parity(page_57_pseudo_elements());
    }

    #[test]
    fn parity_page_58_aria_data_form_states() {
        assert_fixture_parity(page_58_aria_data_form_states());
    }

    #[test]
    fn parity_page_59_rtl_ltr_media_prefs() {
        assert_fixture_parity(page_59_rtl_ltr_media_prefs());
    }

    #[test]
    fn parity_page_60_responsive_max_arbitrary_container() {
        assert_fixture_parity(page_60_responsive_max_arbitrary_container());
    }

    #[test]
    fn parity_page_61_scoped_dark_mode() {
        assert_fixture_parity(page_61_scoped_dark_mode());
    }

    #[test]
    fn parity_page_62_theme_variables() {
        assert_fixture_parity(page_62_theme_variables());
    }
