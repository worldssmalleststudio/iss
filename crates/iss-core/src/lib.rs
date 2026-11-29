//! `iss-core` — Zero-dependency Tailwind CSS v4 utility parser, color palette, and CSS emitter.

pub mod color;
pub mod css;
pub mod parser;
pub mod style;

pub use color::IssColor;
pub use parser::{parse_classes, ParseError};
pub use style::{
    AlignItems, FlexDirection, FontWeight, IssLength, IssStyle, JustifyContent, ShadowPreset,
    StateStyle, TextAlign,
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
    fn parses_full_palette_opacity_and_arbitrary_hex() {
        let s = parse_classes("bg-zinc-900/50 text-[#141416] border-[#27272A] opacity-75").unwrap();
        assert_eq!(s.bg, Some(IssColor::rgba(0x18, 0x18, 0x1b, 128)));
        assert_eq!(s.text_color, Some(IssColor::rgba(0x14, 0x14, 0x16, 255)));
        assert_eq!(s.border_color, Some(IssColor::rgba(0x27, 0x27, 0x2a, 255)));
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
        assert_eq!(s.hover.bg, Some(IssColor::from_hex_u32(0x27272a)));
        assert_eq!(s.hover.border_color, Some(IssColor::from_hex_u32(0xfacc15)));
        assert_eq!(s.active.bg, Some(IssColor::from_hex_u32(0x3f3f46)));
        assert_eq!(s.focus.border_color, Some(IssColor::from_hex_u32(0xf5e027)));
        assert_eq!(s.disabled.opacity, Some(0.5));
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
