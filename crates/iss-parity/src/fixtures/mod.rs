//! 1:1 HTML-vs-Iced parity fixture AST, test pattern helpers, and all 60 Tailwind CSS v4 page fixtures.

mod core_layout;
mod core_states;
mod core_states_p2;
mod effects_filters;
mod landing_showcase;
mod layout_flex_grid;
mod media_html;
mod node;
mod node_html;
mod phase1_regressions;
mod responsive_dark;
mod tables_motion_interactivity;
mod typography_bg_border;

pub use core_layout::*;
pub use core_states::*;
pub use core_states_p2::*;
pub use effects_filters::*;
pub use landing_showcase::*;
pub use layout_flex_grid::*;
pub use node::{
    studio_pattern_data_url, studio_pattern_handle, test_pattern_data_url, test_pattern_handle,
    ParityElement, ParityFixture, ParityNode, ParityTableCell, ParityTableRow, ParityWgpuElement,
    CANVAS_BG, TEST_PATTERN_H, TEST_PATTERN_W, VIEWPORT_HEIGHT, VIEWPORT_WIDTH,
};
pub use phase1_regressions::*;
pub use responsive_dark::*;
pub use tables_motion_interactivity::*;
pub use typography_bg_border::*;

/// Returns all 63 Tailwind CSS v4 Docs parity fixture runs (Pages 1-62, with Page 13 tested at both 360px and 720px).
pub fn all_fixtures() -> Vec<ParityFixture> {
    vec![
        page_01_spacing(),
        page_02_sizing(),
        page_03_flexbox(),
        page_04_backgrounds_colors(),
        page_05_borders_radius(),
        page_06_card_component(),
        page_07_margins(),
        page_08_typography(),
        page_09_overflow(),
        page_10_grid_dividers(),
        page_11_app_shell(),
        page_12_corners_sides(),
        page_13_responsive_narrow(),
        page_13_responsive_wide(),
        page_14_dark_mode(),
        page_15_overlays(),
        page_16_aspect_ratio(),
        page_17_columns(),
        page_18_column_breaks(),
        page_19_box_decoration(),
        page_20_box_display_visibility(),
        page_21_float_clear_isolation(),
        page_22_object_fit_position(),
        page_23_overflow_position_z(),
        page_24_flex_wrap_order_basis(),
        page_25_flex_grow_shrink_align(),
        page_26_grid_spans_rows_flow(),
        page_27_place_alignment(),
        page_28_sizing_spacing_logical(),
        page_29_font_style_tracking_transform(),
        page_30_text_decoration(),
        page_31_clamp_whitespace_wrap(),
        page_32_lists_indent_align(),
        page_33_bg_linear_gradients(),
        page_34_bg_radial_conic_size_pos(),
        page_35_border_styles_logical(),
        page_36_outlines(),
        page_37_shadows_inset_rings(),
        page_38_text_shadow_opacity(),
        page_39_blend_modes(),
        page_40_masks(),
        page_41_filters_color_matrix(),
        page_42_filters_blur_drop_shadow(),
        page_43_backdrop_filters_glass(),
        page_44_tables(),
        page_45_transforms_2d(),
        page_46_transforms_3d_zoom(),
        page_47_animations_transitions(),
        page_48_svg_fill_stroke(),
        page_49_accessibility_sr_only(),
        page_50_interactivity_controls(),
        page_51_interactivity_scroll_snap(),
        page_52_interactivity_cursor_pointer(),
        page_53_kitchen_sink_stress(),
        page_54_structural_nth_child_star(),
        page_55_group_peer_relational(),
        page_56_native_tw_ergonomics(),
        page_57_pseudo_elements(),
        page_58_aria_data_form_states(),
        page_59_rtl_ltr_media_prefs(),
        page_60_responsive_max_arbitrary_container(),
        page_61_scoped_dark_mode(),
        page_62_theme_variables(),
    ]
}
