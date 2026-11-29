//! `iss-core` — Zero-dependency Tailwind CSS v4 utility parser, typed Rust builders,
//! official color palette, and CSS emitter over ONE unified [`IssStyle`] IR.

pub mod builder;
pub mod color;
pub mod css;
pub mod palette;
pub mod parser;
pub mod style;

pub use builder::{Px, TwUnit};
pub use color::IssColor;
pub use parser::{parse_classes, ParseError};
pub use style::{
    AlignItems, FlexDirection, FontFamily, FontWeight, IssLength, IssStyle, JustifyContent,
    LineHeight, Overflow, ShadowPreset, StateStyle, TextAlign, DEFAULT_BORDER_COLOR,
    DEFAULT_RING_COLOR,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_spacing_scale_and_arbitrary() {
        let s = parse_classes("p-4 px-6 pt-2 pb-[18px] gap-4 gap-x-[6px]").unwrap();
        assert_eq!(s.pad_top, Some(8.0));
        assert_eq!(s.pad_right, Some(24.0));
        assert_eq!(s.pad_bottom, Some(18.0));
        assert_eq!(s.pad_left, Some(24.0));
        assert_eq!(s.gap_x, Some(6.0));
        assert_eq!(s.gap_y, Some(16.0));
    }

    #[test]
    fn parses_margins_and_mx_auto() {
        let s = parse_classes("m-4 mx-6 mt-2 mb-[12px]").unwrap();
        assert_eq!(s.margin_top, Some(8.0));
        assert_eq!(s.margin_right, Some(24.0));
        assert_eq!(s.margin_bottom, Some(12.0));
        assert_eq!(s.margin_left, Some(24.0));
        assert!(!s.margin_x_auto);

        let auto = parse_classes("my-3 mx-auto").unwrap();
        assert_eq!(auto.margin_top, Some(12.0));
        assert_eq!(auto.margin_bottom, Some(12.0));
        assert!(auto.margin_x_auto);
        let css = auto.to_inline_css();
        assert!(css.contains("margin-left: auto"));
        assert!(css.contains("margin-right: auto"));
        assert!(css.contains("margin-top: 12px"));
    }

    #[test]
    fn parses_sizing_fractions_and_minmax() {
        let s = parse_classes("w-1/2 h-[44px] min-w-16 max-w-md min-h-8 max-h-full").unwrap();
        assert_eq!(s.width, Some(IssLength::Fraction(1, 2)));
        assert_eq!(s.height, Some(IssLength::Px(44.0)));
        assert_eq!(s.min_width, Some(IssLength::Px(64.0)));
        assert_eq!(s.max_width, Some(IssLength::Px(448.0)));
        assert_eq!(s.min_height, Some(IssLength::Px(32.0)));
        assert_eq!(s.max_height, Some(IssLength::Full));

        let sq = parse_classes("size-20").unwrap();
        assert_eq!(sq.width, Some(IssLength::Px(80.0)));
        assert_eq!(sq.height, Some(IssLength::Px(80.0)));
    }

    #[test]
    fn parses_flexbox_and_alignment() {
        let s = parse_classes("flex flex-row items-center justify-between flex-1 shrink-0").unwrap();
        assert!(s.display_flex);
        assert_eq!(s.flex_direction, Some(FlexDirection::Row));
        assert_eq!(s.align_items, Some(AlignItems::Center));
        assert_eq!(s.justify_content, Some(JustifyContent::Between));
        assert!(s.flex_grow);
        assert!(s.flex_shrink_zero);
    }

    #[test]
    fn parses_paired_line_height_and_leading_overrides() {
        let cases = [
            ("text-xs", 12.0, 16.0),
            ("text-sm", 14.0, 20.0),
            ("text-base", 16.0, 24.0),
            ("text-lg", 18.0, 28.0),
            ("text-xl", 20.0, 28.0),
            ("text-2xl", 24.0, 32.0),
            ("text-3xl", 30.0, 36.0),
        ];
        for (cls, sz, lh) in cases {
            let s = parse_classes(cls).unwrap();
            assert_eq!(s.font_size, Some(sz), "{cls}");
            assert_eq!(s.resolved_line_height(), Some(LineHeight::Absolute(lh)), "{cls}");
        }

        // Explicit leading overrides paired line-height regardless of order
        let a = parse_classes("text-sm leading-tight").unwrap();
        let b = parse_classes("leading-tight text-sm").unwrap();
        assert_eq!(a.resolved_line_height(), Some(LineHeight::Relative(1.25)));
        assert_eq!(b.resolved_line_height(), Some(LineHeight::Relative(1.25)));
        assert_eq!(a, b);

        let abs = parse_classes("text-base leading-6").unwrap();
        assert_eq!(abs.resolved_line_height(), Some(LineHeight::Absolute(24.0)));

        let arb = parse_classes("text-base leading-[20px]").unwrap();
        assert_eq!(arb.resolved_line_height(), Some(LineHeight::Absolute(20.0)));

        let mono = parse_classes("font-mono whitespace-nowrap truncate").unwrap();
        assert_eq!(mono.font_family, Some(FontFamily::Mono));
        assert!(mono.whitespace_nowrap);
        assert!(mono.truncate);
    }

    #[test]
    fn parses_overflow_grid_ring_and_divide() {
        let ov = parse_classes("overflow-hidden").unwrap();
        assert_eq!(ov.overflow_x, Some(Overflow::Hidden));
        assert_eq!(ov.overflow_y, Some(Overflow::Hidden));
        assert!(ov.is_clipped());
        assert!(!ov.is_scrollable());

        let sc = parse_classes("overflow-y-auto").unwrap();
        assert_eq!(sc.overflow_y, Some(Overflow::Auto));
        assert!(sc.is_scrollable());

        let gr = parse_classes("grid grid-cols-3 gap-x-4 gap-y-2").unwrap();
        assert!(gr.display_grid);
        assert_eq!(gr.grid_cols, Some(3));
        assert!(gr.to_inline_css().contains("grid-template-columns: repeat(3, minmax(0, 1fr))"));

        let rd = parse_classes("ring-2 ring-amber-400 divide-y divide-zinc-800 focus:ring-2 focus:ring-[#F5E027]").unwrap();
        assert_eq!(rd.ring_width, Some(2.0));
        assert_eq!(rd.ring_color, Some(palette::AMBER_400));
        assert_eq!(rd.divide_y, Some(1.0));
        assert_eq!(rd.divide_color, Some(palette::ZINC_800));
        assert_eq!(rd.focus.ring_width, Some(2.0));
        assert_eq!(rd.focus.ring_color, Some(IssColor::hex(0xF5E027)));
    }

    #[test]
    fn wgpu_linear_srgb_alpha_calibration_and_glass_presets() {
        // Endpoints stay exact
        assert!((IssColor::srgb_alpha_to_wgpu_linear(0.0) - 0.0).abs() < 1e-6);
        assert!((IssColor::srgb_alpha_to_wgpu_linear(1.0) - 1.0).abs() < 1e-6);
        // Perceptual mid-tones compress cleanly to avoid wgpu milky blowout
        let lin_50 = IssColor::srgb_alpha_to_wgpu_linear(0.5);
        assert!((lin_50 - 0.21404).abs() < 0.002, "expected ~0.214, got {lin_50}");
        let lin_20 = IssColor::rgba(255, 255, 255, 51).to_wgpu_linear_alpha();
        assert!((lin_20 - 0.0331).abs() < 0.002, "expected ~0.033, got {lin_20}");

        let calibrated = IssColor::rgba(255, 255, 255, 51).to_wgpu_linear();
        assert_eq!(calibrated.a, 8);

        // Verify all 9 desktop glass presets match identically between tw string & typed builders
        assert_eq!(parse_classes("glass-sheet-dark").unwrap(), IssStyle::new().glass_sheet_dark());
        assert_eq!(parse_classes("glass-sheet-light").unwrap(), IssStyle::new().glass_sheet_light());
        assert_eq!(parse_classes("glass-sidebar").unwrap(), IssStyle::new().glass_sidebar());
        assert_eq!(parse_classes("glass-pane-dark").unwrap(), IssStyle::new().glass_pane_dark());
        assert_eq!(parse_classes("glass-pane-light").unwrap(), IssStyle::new().glass_pane_light());
        assert_eq!(parse_classes("glass-card-dark").unwrap(), IssStyle::new().glass_card_dark());
        assert_eq!(parse_classes("glass-card-light").unwrap(), IssStyle::new().glass_card_light());
        assert_eq!(parse_classes("glass-input-dark").unwrap(), IssStyle::new().glass_input_dark());
        assert_eq!(parse_classes("glass-input-light").unwrap(), IssStyle::new().glass_input_light());
    }

    #[test]
    fn parses_full_palette_opacity_and_arbitrary_hex() {
        let s = parse_classes("bg-zinc-900/50 text-[#141416] border-[#27272A] opacity-75").unwrap();
        assert_eq!(s.bg, Some(palette::ZINC_900.alpha(50)));
        assert_eq!(s.text_color, Some(IssColor::hex(0x141416)));
        assert_eq!(s.border_color, Some(IssColor::hex(0x27272a)));
        assert_eq!(s.opacity, Some(0.75));

        let families = [
            "slate", "gray", "zinc", "neutral", "stone", "red", "orange", "amber", "yellow",
            "lime", "green", "emerald", "teal", "cyan", "sky", "blue", "indigo", "violet",
            "purple", "fuchsia", "pink", "rose",
        ];
        let shades = [
            "50", "100", "200", "300", "400", "500", "600", "700", "800", "900", "950",
        ];
        for fam in families {
            for sh in shades {
                let cls = format!("bg-{fam}-{sh}");
                assert!(parse_classes(&cls).is_ok(), "failed to parse {cls}");
            }
        }
    }

    #[test]
    fn parses_borders_radius_typography_shadows_and_states() {
        let s = parse_classes(
            "border-[1.5px] border-zinc-700 rounded-[10px] text-[13.5px] font-semibold \
             text-center shadow-lg hover:bg-zinc-800 hover:border-yellow-400 \
             active:bg-zinc-700 focus:border-[#F5E027] disabled:opacity-50",
        )
        .unwrap();
        assert_eq!(s.border_width, Some(1.5));
        assert_eq!(s.border_radius, Some(10.0));
        assert_eq!(s.font_size, Some(13.5));
        assert_eq!(s.font_weight, Some(FontWeight::Semibold));
        assert_eq!(s.text_align, Some(TextAlign::Center));
        assert_eq!(s.shadow, Some(ShadowPreset::Lg));
        assert_eq!(s.hover.bg, Some(palette::ZINC_800));
        assert_eq!(s.hover.border_color, Some(palette::YELLOW_400));
        assert_eq!(s.active.bg, Some(palette::ZINC_700));
        assert_eq!(s.focus.border_color, Some(IssColor::hex(0xf5e027)));
        assert_eq!(s.disabled.opacity, Some(0.5));
    }

    #[test]
    fn typed_builder_matches_tailwind_parser_identically() {
        let from_tw = parse_classes(
            "p-4 px-6 pt-2 pb-[18px] m-3 mx-auto gap-4 gap-x-[6px] w-1/2 h-[44px] min-w-16 max-w-[448px] \
             flex-row items-center justify-between flex-1 shrink-0 overflow-hidden bg-zinc-900/50 opacity-75 \
             border-[1.5px] border-zinc-700 rounded-xl ring-2 ring-amber-400 divide-y divide-zinc-800 \
             text-sm leading-snug font-mono font-semibold text-white text-center truncate shadow-lg \
             hover:bg-zinc-800 hover:border-yellow-400 active:bg-zinc-700 focus:border-[#F5E027] \
             focus:ring-2 focus:ring-yellow-400 disabled:opacity-50",
        )
        .unwrap();

        let from_typed = IssStyle::new()
            .p(4)
            .px(6)
            .pt(2)
            .pb_px(18)
            .m(3)
            .mx_auto()
            .gap(4)
            .gap_x_px(6)
            .w_half()
            .h_px(44)
            .min_w(16)
            .max_w_px(448)
            .flex_row()
            .items_center()
            .justify_between()
            .flex_1()
            .shrink_0()
            .overflow_hidden()
            .bg(palette::ZINC_900.alpha(50))
            .opacity(75)
            .border_w(1.5)
            .border_color(palette::ZINC_700)
            .rounded_xl()
            .ring_2()
            .ring_color(palette::AMBER_400)
            .divide_y()
            .divide_color(palette::ZINC_800)
            .text_sm()
            .leading_snug()
            .font_mono()
            .font_semibold()
            .text_color(palette::WHITE)
            .text_center()
            .truncate()
            .shadow_lg()
            .hover(|s| s.bg(palette::ZINC_800).border_color(palette::YELLOW_400))
            .active(|s| s.bg(palette::ZINC_700))
            .focus(|s| {
                s.border_color(IssColor::hex(0xF5E027))
                    .ring_2()
                    .ring_color(palette::YELLOW_400)
            })
            .disabled(|s| s.opacity(50));

        assert_eq!(from_tw, from_typed);
        assert_eq!(from_tw.to_inline_css(), from_typed.to_inline_css());
    }

    #[test]
    fn rejects_unknown_classes_with_clear_error() {
        let err = parse_classes("p-4 bg-banana-500 rounded-lg").unwrap_err();
        assert_eq!(err.token, "bg-banana-500");
        assert_eq!(err.to_string(), "unknown Tailwind class 'bg-banana-500'");
    }

    #[test]
    fn emits_exact_inline_css() {
        let s = parse_classes("flex-row items-center justify-between gap-3 p-4 bg-[#F5E027] rounded-xl").unwrap();
        let css = s.to_inline_css();
        assert!(css.contains("display: flex"));
        assert!(css.contains("flex-direction: row"));
        assert!(css.contains("align-items: center"));
        assert!(css.contains("justify-content: space-between"));
        assert!(css.contains("padding: 16px"));
        assert!(css.contains("gap: 12px"));
        assert!(css.contains("background-color: #f5e027"));
        assert!(css.contains("border-radius: 12px"));
    }
}
