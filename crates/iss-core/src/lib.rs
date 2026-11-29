//! `iss-core`: Zero-dependency Tailwind CSS v4 utility parser, typed Rust builders,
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
    AlignItems, AspectRatio, BoxDecorationBreak, BoxSizing, BreakEdge, BreakInside, Breakpoint,
    Clear, Columns, Display, FlexDirection, Float, FontFamily, FontWeight, Isolation, IssLength,
    IssOffset, IssStyle, IssTheme, JustifyContent, LineHeight, ObjectFit, ObjectPosition, Overflow,
    OverscrollBehavior, Position, ResolvedStyle, ShadowPreset, StateStyle, StylePatch, TextAlign,
    Visibility, ZIndex, DEFAULT_BORDER_COLOR, DEFAULT_RING_COLOR,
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
            assert_eq!(
                s.resolved_line_height(),
                Some(LineHeight::Absolute(lh)),
                "{cls}"
            );
        }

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
    fn parses_per_corner_radii_and_per_side_borders() {
        let r = parse_classes("rounded-t-2xl rounded-br-lg rounded-bl-[10px]").unwrap();
        assert_eq!(r.border_radius, Some([16.0, 16.0, 8.0, 10.0]));
        let css = r.to_inline_css();
        assert!(css.contains("border-top-left-radius: 16px"));
        assert!(css.contains("border-top-right-radius: 16px"));
        assert!(css.contains("border-bottom-right-radius: 8px"));
        assert!(css.contains("border-bottom-left-radius: 10px"));

        let typed_r = IssStyle::new()
            .rounded_t_2xl()
            .rounded_br_lg()
            .rounded_bl_px(10);
        assert_eq!(r, typed_r);

        let b = parse_classes("border border-b-0 border-l-2 border-amber-400").unwrap();
        assert_eq!(b.resolved_border_widths(), [1.0, 1.0, 0.0, 2.0]);
        assert_eq!(b.uniform_border_width(), None);
        let bcss = b.to_inline_css();
        assert!(bcss.contains("border-top-width: 1px"));
        assert!(bcss.contains("border-right-width: 1px"));
        assert!(bcss.contains("border-bottom-width: 0px"));
        assert!(bcss.contains("border-left-width: 2px"));

        let typed_b = IssStyle::new()
            .border()
            .border_b_0()
            .border_l_2()
            .border_color(palette::AMBER_400);
        assert_eq!(b, typed_b);
    }

    #[test]
    fn parses_and_resolves_responsive_breakpoints_and_dark_mode() {
        let s = parse_classes(
            "w-full p-3 flex-col bg-white text-zinc-900 border-zinc-200 \
             sm:flex-row sm:p-4 md:w-[280px] md:p-5 lg:w-[320px] xl:p-6 \
             dark:bg-zinc-900 dark:text-zinc-100 dark:border-zinc-800 dark:hover:bg-zinc-800",
        )
        .unwrap();

        let typed = IssStyle::new()
            .w_full()
            .p(3)
            .flex_col()
            .bg(palette::WHITE)
            .text_color(palette::ZINC_900)
            .border_color(palette::ZINC_200)
            .sm(|p| p.flex_row().p(4))
            .md(|p| p.w_px(280).p(5))
            .lg(|p| p.w_px(320))
            .xl(|p| p.p(6))
            .dark(|p| {
                p.bg(palette::ZINC_900)
                    .text_color(palette::ZINC_100)
                    .border_color(palette::ZINC_800)
            })
            .dark_hover(|h| h.bg(palette::ZINC_800));
        assert_eq!(s, typed);

        let narrow = s.resolve_for_width(360.0);
        assert_eq!(narrow.width, Some(IssLength::Full));
        assert_eq!(narrow.pad_top, Some(12.0));
        assert_eq!(narrow.flex_direction, Some(FlexDirection::Col));

        let sm = s.resolve_for_width(640.0);
        assert_eq!(sm.width, Some(IssLength::Full));
        assert_eq!(sm.pad_top, Some(16.0));
        assert_eq!(sm.flex_direction, Some(FlexDirection::Row));

        let md = s.resolve_for_width(768.0);
        assert_eq!(md.width, Some(IssLength::Px(280.0)));
        assert_eq!(md.pad_top, Some(20.0));
        assert_eq!(md.flex_direction, Some(FlexDirection::Row));

        let lg = s.resolve_for_width(1024.0);
        assert_eq!(lg.width, Some(IssLength::Px(320.0)));
        assert_eq!(lg.pad_top, Some(20.0));

        let xl_dark = s.resolve(1280.0, true);
        assert_eq!(xl_dark.width, Some(IssLength::Px(320.0)));
        assert_eq!(xl_dark.pad_top, Some(24.0));
        assert_eq!(xl_dark.bg, Some(palette::ZINC_900));
        assert_eq!(xl_dark.text_color, Some(palette::ZINC_100));
        assert_eq!(xl_dark.border_color, Some(palette::ZINC_800));
        assert_eq!(xl_dark.hover.bg, Some(palette::ZINC_800));

        let light = IssTheme::LIGHT.resolve(s);
        assert_eq!(light.bg, Some(palette::WHITE));
        let dark = IssTheme::DARK.resolve(s);
        assert_eq!(dark.bg, Some(palette::ZINC_900));
    }

    #[test]
    fn parses_positioning_offsets_and_z_index() {
        let s = parse_classes("absolute -top-1.5 -right-1 bottom-4 left-[6px] z-20").unwrap();
        assert_eq!(s.position, Some(Position::Absolute));
        assert_eq!(s.pos_top, Some(IssOffset::Px(-6.0)));
        assert_eq!(s.pos_right, Some(IssOffset::Px(-4.0)));
        assert_eq!(s.pos_bottom, Some(IssOffset::Px(16.0)));
        assert_eq!(s.pos_left, Some(IssOffset::Px(6.0)));
        assert_eq!(s.z_index, Some(ZIndex::Value(20)));

        let typed = IssStyle::new()
            .absolute()
            .top(-1.5)
            .right(-1)
            .bottom(4)
            .left_px(6)
            .z_20();
        assert_eq!(s, typed);

        let inset = parse_classes("relative inset-0 z-[15]").unwrap();
        assert_eq!(inset.position, Some(Position::Relative));
        assert_eq!(inset.pos_top, Some(IssOffset::Px(0.0)));
        assert_eq!(inset.pos_right, Some(IssOffset::Px(0.0)));
        assert_eq!(inset.pos_bottom, Some(IssOffset::Px(0.0)));
        assert_eq!(inset.pos_left, Some(IssOffset::Px(0.0)));
        assert_eq!(inset.z_index, Some(ZIndex::Value(15)));
        assert_eq!(inset, IssStyle::new().relative().inset_0().z(15));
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
        assert!(gr
            .to_inline_css()
            .contains("grid-template-columns: repeat(3, minmax(0, 1fr))"));

        let rd = parse_classes(
            "ring-2 ring-amber-400 divide-y divide-zinc-800 focus:ring-2 focus:ring-[#F5E027]",
        )
        .unwrap();
        assert_eq!(rd.ring_width, Some(2.0));
        assert_eq!(rd.ring_color, Some(palette::AMBER_400));
        assert_eq!(rd.divide_y, Some(1.0));
        assert_eq!(rd.divide_color, Some(palette::ZINC_800));
        assert_eq!(rd.focus.ring_width, Some(2.0));
        assert_eq!(rd.focus.ring_color, Some(IssColor::hex(0xF5E027)));
    }

    #[test]
    fn wgpu_linear_srgb_alpha_calibration_and_glass_presets() {
        assert!((IssColor::srgb_alpha_to_wgpu_linear(0.0) - 0.0).abs() < 1e-6);
        assert!((IssColor::srgb_alpha_to_wgpu_linear(1.0) - 1.0).abs() < 1e-6);
        let lin_50 = IssColor::srgb_alpha_to_wgpu_linear(0.5);
        assert!((lin_50 - 0.21404).abs() < 0.002, "expected ~0.214, got {lin_50}");
        let lin_20 = IssColor::rgba(255, 255, 255, 51).to_wgpu_linear_alpha();
        assert!((lin_20 - 0.0331).abs() < 0.002, "expected ~0.033, got {lin_20}");

        let calibrated = IssColor::rgba(255, 255, 255, 51).to_wgpu_linear();
        assert_eq!(calibrated.a, 8);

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
        assert_eq!(s.uniform_border_width(), Some(1.5));
        assert_eq!(s.border_radius, Some([10.0; 4]));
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
             border-[1.5px] border-b-0 border-zinc-700 rounded-xl rounded-b-none ring-2 ring-amber-400 \
             divide-y divide-zinc-800 text-sm leading-snug font-mono font-semibold text-white text-center \
             truncate shadow-lg relative top-2 right-4 z-10 \
             hover:bg-zinc-800 hover:border-yellow-400 active:bg-zinc-700 focus:border-[#F5E027] \
             focus:ring-2 focus:ring-yellow-400 disabled:opacity-50 \
             sm:p-5 md:w-[280px] dark:bg-zinc-950 dark:text-zinc-100",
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
            .border_b_0()
            .border_color(palette::ZINC_700)
            .rounded_xl()
            .rounded_b_none()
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
            .relative()
            .top(2)
            .right(4)
            .z_10()
            .hover(|s| s.bg(palette::ZINC_800).border_color(palette::YELLOW_400))
            .active(|s| s.bg(palette::ZINC_700))
            .focus(|s| {
                s.border_color(IssColor::hex(0xF5E027))
                    .ring_2()
                    .ring_color(palette::YELLOW_400)
            })
            .disabled(|s| s.opacity(50))
            .sm(|s| s.p(5))
            .md(|s| s.w_px(280))
            .dark(|s| s.bg(palette::ZINC_950).text_color(palette::ZINC_100));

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
        let s = parse_classes(
            "flex-row items-center justify-between gap-3 p-4 bg-[#F5E027] rounded-xl",
        )
        .unwrap();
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

    #[test]
    fn parses_milestone4_layout_utilities_and_matches_typed_builders() {
        // 1. aspect-ratio
        assert_eq!(
            parse_classes("aspect-square").unwrap(),
            IssStyle::new().aspect_square()
        );
        assert_eq!(
            parse_classes("aspect-video").unwrap(),
            IssStyle::new().aspect_video()
        );
        assert_eq!(
            parse_classes("aspect-auto").unwrap(),
            IssStyle::new().aspect_auto()
        );
        assert_eq!(
            parse_classes("aspect-4/3").unwrap(),
            IssStyle::new().aspect_ratio(4, 3)
        );
        assert_eq!(
            parse_classes("aspect-[4/3]").unwrap(),
            IssStyle::new().aspect_ratio(4, 3)
        );
        assert_eq!(
            parse_classes("aspect-[1.5]").unwrap(),
            IssStyle::new().aspect_ratio(1.5, 1)
        );
        assert_eq!(
            parse_classes("aspect-21/9").unwrap().to_inline_css(),
            "aspect-ratio: 21 / 9"
        );
        assert!(parse_classes("aspect-0/1").is_err());
        assert!(parse_classes("aspect-1/0").is_err());
        assert!(parse_classes("aspect-banana").is_err());

        // 2. columns
        assert_eq!(
            parse_classes("columns-3").unwrap(),
            IssStyle::new().columns(3)
        );
        assert_eq!(
            parse_classes("columns-[4]").unwrap(),
            IssStyle::new().columns(4)
        );
        assert_eq!(
            parse_classes("columns-[140px]").unwrap(),
            IssStyle::new().columns_width(140)
        );
        assert_eq!(
            parse_classes("columns-auto").unwrap(),
            IssStyle::new().columns_auto()
        );
        let col_stops = [
            ("columns-3xs", IssStyle::new().columns_3xs(), 256.0),
            ("columns-2xs", IssStyle::new().columns_2xs(), 288.0),
            ("columns-xs", IssStyle::new().columns_xs(), 320.0),
            ("columns-sm", IssStyle::new().columns_sm(), 384.0),
            ("columns-md", IssStyle::new().columns_md(), 448.0),
            ("columns-lg", IssStyle::new().columns_lg(), 512.0),
            ("columns-xl", IssStyle::new().columns_xl(), 576.0),
            ("columns-2xl", IssStyle::new().columns_2xl(), 672.0),
            ("columns-3xl", IssStyle::new().columns_3xl(), 768.0),
            ("columns-4xl", IssStyle::new().columns_4xl(), 896.0),
            ("columns-5xl", IssStyle::new().columns_5xl(), 1024.0),
            ("columns-6xl", IssStyle::new().columns_6xl(), 1152.0),
            ("columns-7xl", IssStyle::new().columns_7xl(), 1280.0),
        ];
        for (cls, typed, px) in col_stops {
            let parsed = parse_classes(cls).unwrap();
            assert_eq!(parsed, typed, "{cls}");
            assert_eq!(parsed.columns, Some(Columns::Width(px)), "{cls}");
        }
        assert!(parse_classes("columns-0").is_err());
        assert!(parse_classes("columns-[0px]").is_err());

        // 3. break-after / break-before / break-inside
        let breaks = parse_classes("break-before-column break-after-avoid break-inside-avoid-column").unwrap();
        let typed_breaks = IssStyle::new()
            .break_before_column()
            .break_after_avoid()
            .break_inside_avoid_column();
        assert_eq!(breaks, typed_breaks);
        let bcss = breaks.to_inline_css();
        assert!(bcss.contains("break-before: column"));
        assert!(bcss.contains("break-after: avoid"));
        assert!(bcss.contains("break-inside: avoid-column"));

        for edge in ["auto", "avoid", "all", "avoid-page", "page", "left", "right", "column"] {
            assert!(parse_classes(&format!("break-after-{edge}")).is_ok());
            assert!(parse_classes(&format!("break-before-{edge}")).is_ok());
        }
        for inside in ["auto", "avoid", "avoid-page", "avoid-column"] {
            assert!(parse_classes(&format!("break-inside-{inside}")).is_ok());
        }

        // 4. box-decoration-break
        let bdc = parse_classes("box-decoration-clone").unwrap();
        assert_eq!(bdc, IssStyle::new().box_decoration_clone());
        assert!(bdc.to_inline_css().contains("box-decoration-break: clone"));
        assert!(bdc
            .to_inline_css()
            .contains("-webkit-box-decoration-break: clone"));

        let bds = parse_classes("box-decoration-slice").unwrap();
        assert_eq!(bds, IssStyle::new().box_decoration_slice());
        assert!(bds.to_inline_css().contains("box-decoration-break: slice"));

        // 5. Responsive resolution works for all Milestone 4 fields
        let resp = parse_classes("columns-1 sm:columns-3 md:aspect-video").unwrap();
        let resolved = resp.resolve_for_width(800.0);
        assert_eq!(resolved.columns, Some(Columns::Count(3)));
        assert_eq!(resolved.aspect_ratio, Some(AspectRatio::Ratio(16.0, 9.0)));
    }

    #[test]
    fn parses_milestone5_layout_complete_utilities_and_matches_typed_builders() {
        // 1. box-sizing, display, visibility
        assert_eq!(parse_classes("box-border").unwrap(), IssStyle::new().box_border());
        assert_eq!(parse_classes("box-content").unwrap(), IssStyle::new().box_content());
        assert_eq!(parse_classes("box-content").unwrap().to_inline_css(), "box-sizing: content-box");

        assert_eq!(parse_classes("block").unwrap(), IssStyle::new().block());
        assert_eq!(parse_classes("inline-block").unwrap(), IssStyle::new().inline_block());
        assert_eq!(parse_classes("inline").unwrap(), IssStyle::new().inline());
        assert_eq!(parse_classes("flex").unwrap(), IssStyle::new().flex());
        assert_eq!(parse_classes("inline-flex").unwrap(), IssStyle::new().inline_flex());
        assert_eq!(parse_classes("grid").unwrap(), IssStyle::new().grid());
        assert_eq!(parse_classes("inline-grid").unwrap(), IssStyle::new().inline_grid());
        assert_eq!(parse_classes("contents").unwrap(), IssStyle::new().contents());
        assert_eq!(parse_classes("hidden").unwrap(), IssStyle::new().hidden());
        assert!(parse_classes("hidden").unwrap().is_hidden());
        assert_eq!(parse_classes("hidden").unwrap().to_inline_css(), "display: none");

        assert_eq!(parse_classes("visible").unwrap(), IssStyle::new().visible());
        assert_eq!(parse_classes("invisible").unwrap(), IssStyle::new().invisible());
        assert_eq!(parse_classes("collapse").unwrap(), IssStyle::new().collapse());
        assert_eq!(parse_classes("invisible").unwrap().to_inline_css(), "visibility: hidden");

        // 2. float, clear, isolation
        assert_eq!(parse_classes("float-left").unwrap(), IssStyle::new().float_left());
        assert_eq!(parse_classes("float-right").unwrap(), IssStyle::new().float_right());
        assert_eq!(parse_classes("float-start").unwrap(), IssStyle::new().float_start());
        assert_eq!(parse_classes("float-end").unwrap(), IssStyle::new().float_end());
        assert_eq!(parse_classes("float-none").unwrap(), IssStyle::new().float_none());

        assert_eq!(parse_classes("clear-left").unwrap(), IssStyle::new().clear_left());
        assert_eq!(parse_classes("clear-right").unwrap(), IssStyle::new().clear_right());
        assert_eq!(parse_classes("clear-both").unwrap(), IssStyle::new().clear_both());
        assert_eq!(parse_classes("clear-start").unwrap(), IssStyle::new().clear_start());
        assert_eq!(parse_classes("clear-end").unwrap(), IssStyle::new().clear_end());
        assert_eq!(parse_classes("clear-none").unwrap(), IssStyle::new().clear_none());

        assert_eq!(parse_classes("isolate").unwrap(), IssStyle::new().isolate());
        assert_eq!(parse_classes("isolation-auto").unwrap(), IssStyle::new().isolation_auto());

        // 3. object-fit & object-position (including legacy aliases)
        assert_eq!(parse_classes("object-contain").unwrap(), IssStyle::new().object_contain());
        assert_eq!(parse_classes("object-cover").unwrap(), IssStyle::new().object_cover());
        assert_eq!(parse_classes("object-fill").unwrap(), IssStyle::new().object_fill());
        assert_eq!(parse_classes("object-none").unwrap(), IssStyle::new().object_none());
        assert_eq!(parse_classes("object-scale-down").unwrap(), IssStyle::new().object_scale_down());

        assert_eq!(parse_classes("object-center").unwrap(), IssStyle::new().object_center());
        assert_eq!(parse_classes("object-top").unwrap(), IssStyle::new().object_top());
        assert_eq!(parse_classes("object-bottom").unwrap(), IssStyle::new().object_bottom());
        assert_eq!(parse_classes("object-left").unwrap(), IssStyle::new().object_left());
        assert_eq!(parse_classes("object-right").unwrap(), IssStyle::new().object_right());
        assert_eq!(parse_classes("object-top-left").unwrap(), IssStyle::new().object_top_left());
        assert_eq!(parse_classes("object-left-top").unwrap(), IssStyle::new().object_top_left());
        assert_eq!(parse_classes("object-top-right").unwrap(), IssStyle::new().object_top_right());
        assert_eq!(parse_classes("object-right-top").unwrap(), IssStyle::new().object_top_right());
        assert_eq!(parse_classes("object-bottom-left").unwrap(), IssStyle::new().object_bottom_left());
        assert_eq!(parse_classes("object-left-bottom").unwrap(), IssStyle::new().object_bottom_left());
        assert_eq!(parse_classes("object-bottom-right").unwrap(), IssStyle::new().object_bottom_right());
        assert_eq!(parse_classes("object-right-bottom").unwrap(), IssStyle::new().object_bottom_right());

        // 4. overflow, overscroll-behavior, position, fractional offsets, negative z-index
        assert_eq!(parse_classes("overflow-clip").unwrap(), IssStyle::new().overflow_clip());
        assert_eq!(parse_classes("overflow-scroll").unwrap(), IssStyle::new().overflow_scroll());
        assert_eq!(
            parse_classes("overflow-x-clip overflow-y-visible").unwrap(),
            IssStyle::new().overflow_x_clip().overflow_y_visible()
        );
        assert_eq!(
            parse_classes("overflow-x-scroll overflow-y-hidden").unwrap(),
            IssStyle::new().overflow_x_scroll().overflow_y_hidden()
        );
        assert_eq!(
            parse_classes("overscroll-contain").unwrap(),
            IssStyle::new().overscroll_contain()
        );
        assert_eq!(
            parse_classes("overscroll-x-none overscroll-y-auto").unwrap(),
            IssStyle::new().overscroll_x_none().overscroll_y_auto()
        );

        assert_eq!(parse_classes("static").unwrap(), IssStyle::new().pos_static());
        assert_eq!(parse_classes("fixed").unwrap(), IssStyle::new().fixed());
        assert_eq!(parse_classes("sticky").unwrap(), IssStyle::new().sticky());

        let frac = parse_classes("absolute top-1/2 left-1/3 right-3/4 -bottom-1/4 -z-10").unwrap();
        let typed_frac = IssStyle::new()
            .absolute()
            .top_half()
            .left_frac(1, 3)
            .right_frac(3, 4)
            .bottom_frac(-1, 4)
            .neg_z_10();
        assert_eq!(frac, typed_frac);
        let fcss = frac.to_inline_css();
        assert!(fcss.contains("top: 50%"));
        assert!(fcss.contains("right: 75%"));
        assert!(fcss.contains("bottom: -25%"));
        assert!(fcss.contains("z-index: -10"));

        assert_eq!(parse_classes("inset-auto z-auto").unwrap(), IssStyle::new().inset_auto().z_auto());
        assert_eq!(parse_classes("inset-1/2 z-[99]").unwrap(), IssStyle::new().inset_half().z(99));
        assert_eq!(parse_classes("start-4 end-2").unwrap(), IssStyle::new().start(4).end(2));

        // 5. Responsive & dark resolution preserves all Milestone 5 fields
        let resp = parse_classes("hidden sm:block md:box-content lg:isolate dark:invisible").unwrap();
        let r = resp.resolve(1024.0, true);
        assert_eq!(r.display, Some(Display::Block));
        assert_eq!(r.box_sizing, Some(BoxSizing::Content));
        assert_eq!(r.isolation, Some(Isolation::Isolate));
        assert_eq!(r.visibility, Some(Visibility::Hidden));
    }
}
