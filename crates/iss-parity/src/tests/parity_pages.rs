//! All 54 headless-Chromium vs `iced_tiny_skia` pixel-parity tests (Pages 1-53).

use crate::fixtures::*;
use crate::harness::{
    run_fixture_dual, run_fixture_dual_with_images, stack_images_vertical, write_png_rgba,
};
use super::{assert_fixture_parity, optional_out_dir};

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_01_spacing() {
        assert_fixture_parity(page_01_spacing());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_02_sizing() {
        assert_fixture_parity(page_02_sizing());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_03_flexbox() {
        assert_fixture_parity(page_03_flexbox());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_04_backgrounds_colors() {
        assert_fixture_parity(page_04_backgrounds_colors());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_05_borders_radius() {
        assert_fixture_parity(page_05_borders_radius());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_06_card_component() {
        assert_fixture_parity(page_06_card_component());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_07_margins() {
        assert_fixture_parity(page_07_margins());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_08_typography() {
        assert_fixture_parity(page_08_typography());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_09_overflow() {
        assert_fixture_parity(page_09_overflow());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_10_grid_dividers() {
        assert_fixture_parity(page_10_grid_dividers());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_11_app_shell() {
        let out_dir = optional_out_dir();
        let (skia, wgpu) = run_fixture_dual(&page_11_app_shell(), out_dir.as_deref());
        println!(
            "[PARITY][tiny-skia] {}: tol_match={:.2}% exact={:.2}% mae={:.3} (min={:.1}%)",
            skia.fixture_id,
            skia.tol_match_pct,
            skia.exact_match_pct,
            skia.mae_rgb,
            skia.min_required_pct
        );
        println!(
            "[PARITY][wgpu]      {}: tol_match={:.2}% exact={:.2}% mae={:.3} (min={:.1}%)",
            wgpu.fixture_id,
            wgpu.tol_match_pct,
            wgpu.exact_match_pct,
            wgpu.mae_rgb,
            wgpu.min_required_pct
        );
        assert!(skia.passed, "tiny-skia page_11 failed: {:.2}%", skia.tol_match_pct);
        assert!(wgpu.passed, "wgpu page_11 failed: {:.2}%", wgpu.tol_match_pct);
        assert!(
            skia.tol_match_pct > 97.94,
            "page_11_app_shell tiny-skia parity ({:.2}%) must climb above Milestone 2 baseline 97.94%",
            skia.tol_match_pct
        );
        assert!(
            wgpu.tol_match_pct > 97.94,
            "page_11_app_shell wgpu parity ({:.2}%) must climb above Milestone 2 baseline 97.94%",
            wgpu.tol_match_pct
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
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_12_corners_sides() {
        assert_fixture_parity(page_12_corners_sides());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_13_responsive() {
        let out_dir = optional_out_dir();
        let ((s_narrow, img_narrow), (w_narrow, img_narrow_w)) =
            run_fixture_dual_with_images(&page_13_responsive_narrow());
        let ((s_wide, img_wide), (w_wide, img_wide_w)) =
            run_fixture_dual_with_images(&page_13_responsive_wide());

        println!(
            "[PARITY][tiny-skia] page_13_responsive (360px): tol_match={:.2}% exact={:.2}% mae={:.3}",
            s_narrow.tol_match_pct, s_narrow.exact_match_pct, s_narrow.mae_rgb
        );
        println!(
            "[PARITY][wgpu]      page_13_responsive (360px): tol_match={:.2}% exact={:.2}% mae={:.3}",
            w_narrow.tol_match_pct, w_narrow.exact_match_pct, w_narrow.mae_rgb
        );
        println!(
            "[PARITY][tiny-skia] page_13_responsive (720px): tol_match={:.2}% exact={:.2}% mae={:.3}",
            s_wide.tol_match_pct, s_wide.exact_match_pct, s_wide.mae_rgb
        );
        println!(
            "[PARITY][wgpu]      page_13_responsive (720px): tol_match={:.2}% exact={:.2}% mae={:.3}",
            w_wide.tol_match_pct, w_wide.exact_match_pct, w_wide.mae_rgb
        );

        if let Some(dir) = out_dir.as_deref() {
            let combined = stack_images_vertical(&img_narrow, &img_wide);
            write_png_rgba(&dir.join("page_13_responsive.png"), &combined);
            let combined_w = stack_images_vertical(&img_narrow_w, &img_wide_w);
            write_png_rgba(&dir.join("page_13_responsive_wgpu.png"), &combined_w);
        }

        assert!(
            s_narrow.passed,
            "tiny-skia parity failed for page_13_responsive (360px): got {:.2}% < {:.1}%",
            s_narrow.tol_match_pct, s_narrow.min_required_pct
        );
        assert!(
            w_narrow.passed,
            "wgpu parity failed for page_13_responsive (360px): got {:.2}% < {:.1}%",
            w_narrow.tol_match_pct, w_narrow.min_required_pct
        );
        assert!(
            s_wide.passed,
            "tiny-skia parity failed for page_13_responsive (720px): got {:.2}% < {:.1}%",
            s_wide.tol_match_pct, s_wide.min_required_pct
        );
        assert!(
            w_wide.passed,
            "wgpu parity failed for page_13_responsive (720px): got {:.2}% < {:.1}%",
            w_wide.tol_match_pct, w_wide.min_required_pct
        );
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_14_dark_mode() {
        assert_fixture_parity(page_14_dark_mode());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_15_overlays() {
        assert_fixture_parity(page_15_overlays());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_16_aspect_ratio() {
        assert_fixture_parity(page_16_aspect_ratio());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_17_columns() {
        assert_fixture_parity(page_17_columns());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_18_column_breaks() {
        assert_fixture_parity(page_18_column_breaks());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_19_box_decoration() {
        assert_fixture_parity(page_19_box_decoration());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_20_box_display_visibility() {
        assert_fixture_parity(page_20_box_display_visibility());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_21_float_clear_isolation() {
        assert_fixture_parity(page_21_float_clear_isolation());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_22_object_fit_position() {
        assert_fixture_parity(page_22_object_fit_position());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_23_overflow_position_z() {
        assert_fixture_parity(page_23_overflow_position_z());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_24_flex_wrap_order_basis() {
        assert_fixture_parity(page_24_flex_wrap_order_basis());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_25_flex_grow_shrink_align() {
        assert_fixture_parity(page_25_flex_grow_shrink_align());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_26_grid_spans_rows_flow() {
        assert_fixture_parity(page_26_grid_spans_rows_flow());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_27_place_alignment() {
        assert_fixture_parity(page_27_place_alignment());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_28_sizing_spacing_logical() {
        assert_fixture_parity(page_28_sizing_spacing_logical());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_29_font_style_tracking_transform() {
        assert_fixture_parity(page_29_font_style_tracking_transform());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_30_text_decoration() {
        assert_fixture_parity(page_30_text_decoration());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_31_clamp_whitespace_wrap() {
        assert_fixture_parity(page_31_clamp_whitespace_wrap());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_32_lists_indent_align() {
        assert_fixture_parity(page_32_lists_indent_align());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_33_bg_linear_gradients() {
        assert_fixture_parity(page_33_bg_linear_gradients());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_34_bg_radial_conic_size_pos() {
        assert_fixture_parity(page_34_bg_radial_conic_size_pos());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_35_border_styles_logical() {
        assert_fixture_parity(page_35_border_styles_logical());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_36_outlines() {
        assert_fixture_parity(page_36_outlines());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_37_shadows_inset_rings() {
        assert_fixture_parity(page_37_shadows_inset_rings());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_38_text_shadow_opacity() {
        assert_fixture_parity(page_38_text_shadow_opacity());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_39_blend_modes() {
        assert_fixture_parity(page_39_blend_modes());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_40_masks() {
        assert_fixture_parity(page_40_masks());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_41_filters_color_matrix() {
        assert_fixture_parity(page_41_filters_color_matrix());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_42_filters_blur_drop_shadow() {
        assert_fixture_parity(page_42_filters_blur_drop_shadow());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_43_backdrop_filters_glass() {
        assert_fixture_parity(page_43_backdrop_filters_glass());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_44_tables() {
        assert_fixture_parity(page_44_tables());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_45_transforms_2d() {
        assert_fixture_parity(page_45_transforms_2d());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_46_transforms_3d_zoom() {
        assert_fixture_parity(page_46_transforms_3d_zoom());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_47_animations_transitions() {
        assert_fixture_parity(page_47_animations_transitions());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_48_svg_fill_stroke() {
        assert_fixture_parity(page_48_svg_fill_stroke());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_49_accessibility_sr_only() {
        assert_fixture_parity(page_49_accessibility_sr_only());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_50_interactivity_controls() {
        assert_fixture_parity(page_50_interactivity_controls());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_51_interactivity_scroll_snap() {
        assert_fixture_parity(page_51_interactivity_scroll_snap());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_52_interactivity_cursor_pointer() {
        assert_fixture_parity(page_52_interactivity_cursor_pointer());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_53_kitchen_sink_stress() {
        assert_fixture_parity(page_53_kitchen_sink_stress());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_54_structural_nth_child_star() {
        assert_fixture_parity(page_54_structural_nth_child_star());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_55_group_peer_relational() {
        assert_fixture_parity(page_55_group_peer_relational());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_56_native_tw_ergonomics() {
        assert_fixture_parity(page_56_native_tw_ergonomics());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_57_pseudo_elements() {
        assert_fixture_parity(page_57_pseudo_elements());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_58_aria_data_form_states() {
        assert_fixture_parity(page_58_aria_data_form_states());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_59_rtl_ltr_media_prefs() {
        assert_fixture_parity(page_59_rtl_ltr_media_prefs());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_60_responsive_max_arbitrary_container() {
        assert_fixture_parity(page_60_responsive_max_arbitrary_container());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_61_scoped_dark_mode() {
        assert_fixture_parity(page_61_scoped_dark_mode());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_page_62_theme_variables() {
        assert_fixture_parity(page_62_theme_variables());
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_phase1_regressions() {
        use crate::harness::{
            compare_images, compose_labeled_diff_x4, render_html, render_iced, render_iced_wgpu,
        };
        if !cfg!(feature = "web-colors") {
            panic!(
                "parity_phase1_regressions compares headless wgpu against sRGB Chromium and requires `web-colors`; run: cargo test -p iss-parity --features web-colors --lib parity_phase1_regressions -- --ignored --nocapture --test-threads=1"
            );
        }
        let out_dir = std::env::var_os("ISS_PHASE1_DIFF_DIR")
            .map(std::path::PathBuf::from)
            .or_else(optional_out_dir);
        let fixtures = [
            phase1_a_clip_path(),
            phase1_b_backdrop_filter(),
            phase1_c_bg_and_mask(),
            phase1_d_typography(),
        ];
        for fx in &fixtures {
            let html = render_html(fx);
            let wgpu = render_iced_wgpu(fx);
            let skia = render_iced(fx);
            let (wgpu_m, _) = compare_images(fx, &html, &wgpu, 8);
            let (skia_m, _) = compare_images(fx, &html, &skia, 8);
            println!(
                "[PHASE1][wgpu]      {}: tol_match={:.2}% exact={:.2}% mae={:.3} max_diff={}",
                fx.id, wgpu_m.tol_match_pct, wgpu_m.exact_match_pct, wgpu_m.mae_rgb, wgpu_m.max_channel_diff
            );
            println!(
                "[PHASE1][tiny-skia] {}: tol_match={:.2}% exact={:.2}% mae={:.3} max_diff={}",
                fx.id, skia_m.tol_match_pct, skia_m.exact_match_pct, skia_m.mae_rgb, skia_m.max_channel_diff
            );
            if let Some(ref dir) = out_dir {
                let wgpu_panel = compose_labeled_diff_x4(&html, &wgpu, "ISS (WGPU)", &wgpu_m);
                let skia_panel = compose_labeled_diff_x4(&html, &skia, "ISS (TINY-SKIA)", &skia_m);
                write_png_rgba(&dir.join(format!("{}_wgpu_diff.png", fx.id)), &wgpu_panel);
                write_png_rgba(&dir.join(format!("{}_skia_diff.png", fx.id)), &skia_panel);
            }
            assert!(
                wgpu_m.passed,
                "Phase 1 wgpu parity failed for {}: {:.2}% < {:.1}%",
                fx.id, wgpu_m.tol_match_pct, wgpu_m.min_required_pct
            );
            assert!(
                skia_m.passed,
                "Phase 1 tiny-skia parity failed for {}: {:.2}% < {:.1}%",
                fx.id, skia_m.tol_match_pct, skia_m.min_required_pct
            );
        }
    }

    #[test]
    fn landing_showcase_all_5_looks_render_distinct_frames() {
        use crate::harness::{render_iced, render_iced_wgpu_scaled};

        for look_idx in 0..5 {
            let look = LandingLook::from_index(look_idx);
            let fixtures = [
                landing_soft_static_with_look(look),
                landing_notif_deck_with_look(look),
                landing_glass_pass_with_look(look),
                landing_releases_panel_with_look(look),
                landing_kibby_review_with_look(look),
            ];
            for fx in &fixtures {
                let img = render_iced(fx);
                assert_eq!((img.width, img.height), (fx.width, fx.height));
            }
        }

        // Also smoke-test all 5 components on wgpu at @2x.
        for fx in &landing_showcase_fixtures() {
            let img = render_iced_wgpu_scaled(fx, 2.0);
            assert_eq!((img.width, img.height), (fx.width * 2, fx.height * 2));
        }

        // Verify switching look across all 5 looks changes rendered pixels.
        let mut prev = render_iced(&landing_kibby_review_with_look(LandingLook::Daylight)).data;
        for look in &LandingLook::ALL[1..] {
            let next = render_iced(&landing_kibby_review_with_look(*look)).data;
            assert_ne!(
                prev, next,
                "switching landing look to {} must produce distinct rendered pixels",
                look.id()
            );
            prev = next;
        }
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_landing_showcase() {
        use crate::harness::{
            compare_images, compose_labeled_diff_x4, render_html_scaled, render_iced_scaled,
            render_iced_wgpu_scaled, stack_rows_vertical,
        };
        if !cfg!(feature = "web-colors") {
            panic!(
                "parity_landing_showcase compares headless wgpu against sRGB Chromium and requires `web-colors`; run: cargo test -p iss-parity --features web-colors --lib parity_landing_showcase -- --ignored --nocapture --test-threads=1"
            );
        }
        let scale: f32 = std::env::var("ISS_LANDING_SCALE")
            .ok()
            .and_then(|s| s.parse::<f32>().ok())
            .unwrap_or(2.0);
        let sheet_path = std::env::var_os("ISS_LANDING_SHEET_PATH").map(std::path::PathBuf::from);
        let out_dir = optional_out_dir();

        let fixtures = landing_showcase_fixtures();
        let mut wgpu_rows = Vec::with_capacity(fixtures.len());
        let mut failures = Vec::new();

        for fx in &fixtures {
            let html = render_html_scaled(fx, scale);
            let wgpu = render_iced_wgpu_scaled(fx, scale);
            let skia = render_iced_scaled(fx, scale);
            let (wgpu_m, _) = compare_images(fx, &html, &wgpu, 8);
            let (skia_m, _) = compare_images(fx, &html, &skia, 8);
            println!(
                "[LANDING@{scale:.0}X][wgpu]      {}: tol_match={:.2}% exact={:.2}% mae={:.3} max_diff={}",
                fx.id, wgpu_m.tol_match_pct, wgpu_m.exact_match_pct, wgpu_m.mae_rgb, wgpu_m.max_channel_diff
            );
            println!(
                "[LANDING@{scale:.0}X][tiny-skia] {}: tol_match={:.2}% exact={:.2}% mae={:.3} max_diff={}",
                fx.id, skia_m.tol_match_pct, skia_m.exact_match_pct, skia_m.mae_rgb, skia_m.max_channel_diff
            );

            let label = format!("ISS WGPU @{scale:.0}X - {}", fx.id.to_ascii_uppercase());
            let wgpu_panel = compose_labeled_diff_x4(&html, &wgpu, &label, &wgpu_m);
            if let Some(ref dir) = out_dir {
                let skia_label =
                    format!("ISS SKIA @{scale:.0}X - {}", fx.id.to_ascii_uppercase());
                let skia_panel = compose_labeled_diff_x4(&html, &skia, &skia_label, &skia_m);
                write_png_rgba(&dir.join(format!("{}_wgpu_diff.png", fx.id)), &wgpu_panel);
                write_png_rgba(&dir.join(format!("{}_skia_diff.png", fx.id)), &skia_panel);
            }
            wgpu_rows.push(wgpu_panel);

            if !wgpu_m.passed {
                failures.push(format!(
                    "wgpu {}: {:.2}% < {:.1}% (mae={:.3})",
                    fx.id, wgpu_m.tol_match_pct, wgpu_m.min_required_pct, wgpu_m.mae_rgb
                ));
            }
            if !skia_m.passed {
                failures.push(format!(
                    "tiny-skia {}: {:.2}% < {:.1}% (mae={:.3})",
                    fx.id, skia_m.tol_match_pct, skia_m.min_required_pct, skia_m.mae_rgb
                ));
            }
        }

        if let Some(path) = sheet_path {
            let sheet = stack_rows_vertical(&wgpu_rows);
            write_png_rgba(&path, &sheet);
            println!("[LANDING@{scale:.0}X] wrote 5-row parity contact sheet to {}", path.display());
        }

        assert!(
            failures.is_empty(),
            "Landing showcase parity failures at @{scale:.0}x:\n{}",
            failures.join("\n")
        );
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_light_canvas_rounded_overflow_backdrop_blur() {
        use crate::fixtures::{ParityFixture, ParityNode};
        use crate::harness::{
            compare_images, render_html_scaled_with_bg, render_iced_scaled_opts,
            render_iced_wgpu_scaled_opts,
        };
        if !cfg!(feature = "web-colors") {
            panic!(
                "parity_light_canvas_rounded_overflow_backdrop_blur requires `web-colors`; run: cargo test -p iss-parity --features web-colors --lib parity_light_canvas_rounded_overflow_backdrop_blur -- --ignored --nocapture --test-threads=1"
            );
        }

        let white = iss::IssColor::from_hex_u32(0xFFFFFF);
        let fx = ParityFixture {
            id: "stage_h4_light_canvas_rounded_backdrop_blur",
            title: "Light Canvas (#FFFFFF) Rounded Overflow-Hidden Backdrop Blur",
            width: 320,
            height: 220,
            is_dark: false,
            min_match_pct: 97.5,
            root: ParityNode::box_with(
                "w-[320px] h-[220px] bg-white flex items-center justify-center p-6",
                ParityNode::box_with(
                    "w-[240px] h-[148px] rounded-3xl overflow-hidden bg-white border border-stone-200 flex items-center justify-center p-4",
                    ParityNode::box_with(
                        "w-full h-full rounded-2xl backdrop-blur-md bg-white/60 border border-stone-200/80 flex items-center justify-center",
                        ParityNode::text("PURE WHITE GLASS", "text-xs font-semibold tracking-wider text-stone-800"),
                    ),
                ),
            ),
        };

        let html = render_html_scaled_with_bg(&fx, 1.0, white);
        let skia = render_iced_scaled_opts(&fx, 1.0, white, false);
        let wgpu = render_iced_wgpu_scaled_opts(&fx, 1.0, white, false);

        for (label, img) in [("tiny-skia", &skia), ("wgpu", &wgpu)] {
            let (m, _) = compare_images(&fx, &html, img, 8);
            println!(
                "[LIGHT-CANVAS][{label}] match={:.2}% exact={:.2}% mae={:.3} max_diff={}",
                m.tol_match_pct, m.exact_match_pct, m.mae_rgb, m.max_channel_diff
            );
            assert!(
                m.passed,
                "{label}: light-canvas rounded backdrop-blur parity failed: {:.2}% < {:.1}%",
                m.tol_match_pct, m.min_required_pct
            );
            // Explicitly assert zero opaque-black corner bleed and opaque alpha around the outer
            // rounded corners of the 240x148 card (sitting at x=40..280, y=36..184).
            for &(cx, cy) in &[(42u32, 38u32), (277, 38), (42, 181), (277, 181)] {
                let px = img.pixel(cx, cy);
                assert!(
                    px[3] >= 254 && px[0] >= 220 && px[1] >= 220 && px[2] >= 220,
                    "{label}: light-canvas corner ({cx},{cy}) must stay bright white with full alpha, got RGBA={px:?}"
                );
            }
        }
    }

    #[test]
    #[ignore = "requires local Chromium + tailwindcss@4"]
    fn parity_auto_hidpi_2x_without_scale_scope() {
        use crate::fixtures::{ParityFixture, ParityNode};
        use crate::harness::{
            compare_images, render_html_scaled_with_bg, render_iced_scaled_opts,
            render_iced_wgpu_scaled_opts,
        };
        if !cfg!(feature = "web-colors") {
            panic!(
                "parity_auto_hidpi_2x_without_scale_scope requires `web-colors`; run: cargo test -p iss-parity --features web-colors --lib parity_auto_hidpi_2x_without_scale_scope -- --ignored --nocapture --test-threads=1"
            );
        }

        let canvas = iss::IssColor::from_hex_u32(0xF7F6F3);
        let fx = ParityFixture {
            id: "stage_h4_auto_hidpi_2x",
            title: "Un-wrapped Automatic @2x HiDPI Render",
            width: 400,
            height: 260,
            is_dark: false,
            min_match_pct: 96.5,
            root: ParityNode::box_with(
                "w-[400px] h-[260px] bg-[#f7f6f3] flex items-center justify-center p-6",
                ParityNode::col(
                    "w-[296px] rounded-2xl bg-white border border-stone-200 shadow-md p-5 gap-3",
                    vec![
                        ParityNode::row(
                            "w-full items-center justify-between",
                            vec![
                                ParityNode::text("AUTO @2X", "text-[11px] leading-4 font-bold tracking-wider text-stone-500"),
                                ParityNode::box_with(
                                    "px-2.5 py-0.5 rounded-full bg-amber-100 border border-amber-300",
                                    ParityNode::text("HIDPI", "text-[10px] leading-4 font-semibold text-amber-900"),
                                ),
                            ],
                        ),
                        ParityNode::text("Crisp Retina Scale", "text-[16px] leading-5 font-semibold text-stone-900"),
                        ParityNode::box_with(
                            "w-full h-9 rounded-xl overflow-hidden bg-stone-100 border border-stone-200 flex items-center px-3",
                            ParityNode::text("No manual scale_scope", "text-[12px] leading-4 font-medium text-stone-700"),
                        ),
                    ],
                ),
            ),
        };

        let html = render_html_scaled_with_bg(&fx, 2.0, canvas);
        // `use_explicit_scale_scope = false` verifies automatic HiDPI without `iss::with_render_scale`.
        let skia = render_iced_scaled_opts(&fx, 2.0, canvas, false);
        let wgpu = render_iced_wgpu_scaled_opts(&fx, 2.0, canvas, false);

        if let Some(dir) = optional_out_dir() {
            let (skia_m, _) = compare_images(&fx, &html, &skia, 8);
            let (wgpu_m, _) = compare_images(&fx, &html, &wgpu, 8);
            write_png_rgba(
                &dir.join("auto_2x_skia.png"),
                &crate::harness::compose_labeled_diff_x4(&html, &skia, "ISS SKIA AUTO @2X", &skia_m),
            );
            write_png_rgba(
                &dir.join("auto_2x_wgpu.png"),
                &crate::harness::compose_labeled_diff_x4(&html, &wgpu, "ISS WGPU AUTO @2X", &wgpu_m),
            );
        }

        for (label, img) in [("tiny-skia", &skia), ("wgpu", &wgpu)] {
            assert_eq!((img.width, img.height), (800, 520), "{label} must render at @2x physical size");
            let (m, _) = compare_images(&fx, &html, img, 8);
            println!(
                "[AUTO-@2X][{label}] match={:.2}% exact={:.2}% mae={:.3} max_diff={}",
                m.tol_match_pct, m.exact_match_pct, m.mae_rgb, m.max_channel_diff
            );
            assert!(
                m.passed,
                "{label}: un-wrapped automatic @2x HiDPI parity failed: {:.2}% < {:.1}%",
                m.tol_match_pct, m.min_required_pct
            );
        }
    }
