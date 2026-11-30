//! `iss-core`: Zero-dependency Tailwind CSS v4 utility parser, typed Rust builders,
//! official color palette, and CSS emitter over ONE compact unified [`IssStyle`] IR.

pub mod builder;
pub mod color;
pub mod css;
pub mod palette;
pub mod parser;
pub mod style;

pub use builder::{Px, TwUnit, VariantBuilder};
pub use color::{parse_alpha_modifier_value, parse_arbitrary_color, IssColor};
pub use parser::{parse_classes, ParseError};
pub use style::{
    compute_features, compute_features_all, compute_features_full, AccentColor, AlignContent,
    AlignItems, AlignSelf, AnimationPreset, Appearance, AspectRatio, BackfaceVisibility,
    BgAttachment, BgBlendMode, BgClip, BgColorKeyword, BgCoord, BgImageKind, BgOrigin,
    BgPositionPreset, BgRepeat, BgSize, BgSizeDim, BgSizePreset, BorderCollapse,
    BorderColorKeyword, BorderStyle, BoxDecorationBreak, BoxSizing, BreakEdge, BreakInside,
    Breakpoint, CaptionSide, CaretColor, Clear, ColdBackground, ColdBorderOutline, ColdEffects,
    ColdFilters, ColdFull, ColdGrid, ColdInteractivity, ColdLayout, ColdMotionSvg, ColdStorage,
    ColdTextStrings, ColdTransforms, ColdTypoStorage, ColdTypoWithStrings, ColdTypography,
    ColorScheme, Columns, CompactGridTrack, CompactShadow, CompiledStyle, ContentValue, Cursor,
    DecorationColor, Display, DropShadowPreset, FeatureFlags, FieldSizing, FlexDirection, FlexWrap,
    Float, FontFamily, FontSmoothing, FontStretch, FontStyle, FontVariantNumeric, FontWeight,
    ForcedColorAdjust, GradientDirection, GradientInterp, GridAutoFlow, GridLine, GridTemplate,
    GridTrack, GridTrackBound, HotStyle, Hyphens, InlineStr, InsetShadowPreset, Isolation,
    IssLength, IssOffset, IssStyle, IssTheme, JustifyContent, JustifyItems, JustifySelf,
    LetterSpacing, LineClamp, LineHeight, ListStyleImage, ListStylePosition, ListStyleType,
    MaskClip, MaskComposite, MaskMode, MaskOrigin, MaskRepeat, MaskStops, MaskType, MixBlendMode,
    ObjectFit, ObjectPosition, OptF32, OutlineColor, OutlineStyle, Overflow, OverflowWrap,
    OverscrollBehavior, PointerEvents, Position, RadialExtent, RadialShape, Resize, ResolvedStyle,
    ScrollBehavior, ScrollSnapAlign, ScrollSnapStop, ScrollSnapStrictness, ScrollSnapType,
    ScrollbarColorPart, ScrollbarGutter, ScrollbarWidth, ShadowColor, ShadowPreset, StateStyle,
    StaticCold, StaticTypo, StepPosition, StyleFlags, StyleOp, StyleRef, SvgPaint, TableLayout,
    TextAlign, TextColorKeyword, TextDecorationLine, TextDecorationStyle, TextDecorationThickness,
    TextOverflow, TextShadowPreset, TextStrSlot, TextTransform, TextUnderlineOffset, TextWrap,
    TouchAction, TransformStyle, TransitionBehavior, TransitionProperty, TransitionTiming, TwStyle,
    UserSelect, VariantEntry, VariantKey, VariantStorage, VerticalAlign, Visibility, WhiteSpace,
    WillChange, WordBreak, ZIndex, DEFAULT_BORDER_COLOR, DEFAULT_RING_COLOR, MAX_GRID_TRACKS,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_budgets_and_opt_f32_invariants() {
        const {
            assert!(core::mem::size_of::<TwStyle>() == 8);
            assert!(core::mem::size_of::<OptF32>() == 4);
            assert!(core::mem::size_of::<StyleFlags>() == 12);
            assert!(StyleFlags::FREE_BITS >= 20);
            assert!(core::mem::size_of::<FeatureFlags>() == 4);
            assert!(core::mem::size_of::<IssLength>() == 8);
            assert!(core::mem::size_of::<StyleOp>() <= 16);
            assert!(core::mem::size_of::<HotStyle>() <= 128);
            assert!(core::mem::size_of::<IssStyle>() <= 192);
            assert!(core::mem::size_of::<ColdLayout>() <= 256);
            assert!(core::mem::size_of::<ColdGrid>() <= 208);
            assert!(core::mem::size_of::<ColdBackground>() <= 72);
            assert!(core::mem::size_of::<ColdBorderOutline>() <= 40);
            assert!(core::mem::size_of::<ColdEffects>() <= 128);
            assert!(core::mem::size_of::<ColdFilters>() <= 64);
            assert!(core::mem::size_of::<ColdTransforms>() <= 64);
            assert!(core::mem::size_of::<ColdMotionSvg>() <= 40);
            assert!(core::mem::size_of::<ColdInteractivity>() <= 40);
            assert!(core::mem::size_of::<ColdTextStrings>() <= 160);
            assert!(core::mem::size_of::<ColdTypography>() <= 96);
            assert!(core::mem::size_of::<ColdTypoStorage>() == 16);
        }
        println!(
            "sizes: TwStyle={} HotStyle={} IssStyle={} StyleFlags={} (free={}b) ColdLayout={} ColdBackground={} ColdBorderOutline={} ColdEffects={} ColdFilters={} ColdTransforms={} ColdMotionSvg={} ColdInteractivity={} ColdTypography={} ColdTextStrings={} CompiledStyle={}",
            core::mem::size_of::<TwStyle>(),
            core::mem::size_of::<HotStyle>(),
            core::mem::size_of::<IssStyle>(),
            core::mem::size_of::<StyleFlags>(),
            StyleFlags::FREE_BITS,
            core::mem::size_of::<ColdLayout>(),
            core::mem::size_of::<ColdBackground>(),
            core::mem::size_of::<ColdBorderOutline>(),
            core::mem::size_of::<ColdEffects>(),
            core::mem::size_of::<ColdFilters>(),
            core::mem::size_of::<ColdTransforms>(),
            core::mem::size_of::<ColdMotionSvg>(),
            core::mem::size_of::<ColdInteractivity>(),
            core::mem::size_of::<ColdTypography>(),
            core::mem::size_of::<ColdTextStrings>(),
            core::mem::size_of::<CompiledStyle>(),
        );

        assert!(OptF32::NONE.is_none());
        assert!(!OptF32::NONE.is_some());
        assert_eq!(OptF32::NONE.get(), None);
        assert_eq!(OptF32::NONE.unwrap_or(42.0), 42.0);
        assert_eq!(OptF32::some(0.0), OptF32::some(-0.0));
        assert_eq!(OptF32::some(16.5).get(), Some(16.5));
        assert_eq!(OptF32::some(-6.0).get(), Some(-6.0));
    }

    #[test]
    fn parses_spacing_scale_and_arbitrary() {
        let s = parse_classes("p-4 px-6 pt-2 pb-[18px] gap-4 gap-x-[6px]").unwrap();
        assert_eq!(s.pad_top(), Some(8.0));
        assert_eq!(s.pad_right(), Some(24.0));
        assert_eq!(s.pad_bottom(), Some(18.0));
        assert_eq!(s.pad_left(), Some(24.0));
        assert_eq!(s.get_gap_x(), Some(6.0));
        assert_eq!(s.get_gap_y(), Some(16.0));
    }

    #[test]
    fn parses_margins_and_mx_auto() {
        let s = parse_classes("m-4 mx-6 mt-2 mb-[12px]").unwrap();
        assert_eq!(s.margin_top(), Some(8.0));
        assert_eq!(s.margin_right(), Some(24.0));
        assert_eq!(s.margin_bottom(), Some(12.0));
        assert_eq!(s.margin_left(), Some(24.0));
        assert!(!s.margin_x_auto());

        let auto = parse_classes("my-3 mx-auto").unwrap();
        assert_eq!(auto.margin_top(), Some(12.0));
        assert_eq!(auto.margin_bottom(), Some(12.0));
        assert!(auto.margin_x_auto());
        let css = auto.to_inline_css();
        assert!(css.contains("margin-left: auto"));
        assert!(css.contains("margin-right: auto"));
        assert!(css.contains("margin-top: 12px"));
    }

    #[test]
    fn parses_sizing_fractions_and_minmax() {
        let s = parse_classes("w-1/2 h-[44px] min-w-16 max-w-md min-h-8 max-h-full").unwrap();
        assert_eq!(s.width(), Some(IssLength::Fraction(1, 2)));
        assert_eq!(s.height(), Some(IssLength::Px(44.0)));
        assert_eq!(s.min_width(), Some(IssLength::Px(64.0)));
        assert_eq!(s.max_width(), Some(IssLength::Px(448.0)));
        assert_eq!(s.min_height(), Some(IssLength::Px(32.0)));
        assert_eq!(s.max_height(), Some(IssLength::Full));

        let sq = parse_classes("size-20").unwrap();
        assert_eq!(sq.width(), Some(IssLength::Px(80.0)));
        assert_eq!(sq.height(), Some(IssLength::Px(80.0)));
    }

    #[test]
    fn parses_flexbox_and_alignment() {
        let s = parse_classes("flex flex-row items-center justify-between flex-1 shrink-0").unwrap();
        assert!(s.display_flex());
        assert_eq!(s.flex_direction(), Some(FlexDirection::Row));
        assert_eq!(s.align_items(), Some(AlignItems::Center));
        assert_eq!(s.justify_content(), Some(JustifyContent::Between));
        assert_eq!(s.flex_grow(), Some(1.0));
        assert_eq!(s.flex_shrink(), Some(0.0));
        assert_eq!(s.flex_basis(), Some(IssLength::Percent(0.0)));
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
            assert_eq!(s.font_size(), Some(sz), "{cls}");
            assert_eq!(
                s.resolved_line_height(),
                Some(LineHeight::Absolute(lh)),
                "{cls}"
            );
            assert!(matches!(s.cold, ColdStorage::None), "{cls} must not allocate ColdLayout");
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
        assert_eq!(mono.font_family(), Some(FontFamily::Mono));
        assert!(mono.is_whitespace_nowrap());
        assert!(mono.is_truncate());
    }

    #[test]
    fn parses_per_corner_radii_and_per_side_borders() {
        let r = parse_classes("rounded-t-2xl rounded-br-lg rounded-bl-[10px]").unwrap();
        assert_eq!(r.border_radius(), Some([16.0, 16.0, 8.0, 10.0]));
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
        assert!(b.hot.features.contains(FeatureFlags::HAS_PER_SIDE_BORDER));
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
        assert_eq!(narrow.width(), Some(IssLength::Full));
        assert_eq!(narrow.pad_top(), Some(12.0));
        assert_eq!(narrow.flex_direction(), Some(FlexDirection::Col));

        let sm = s.resolve_for_width(640.0);
        assert_eq!(sm.width(), Some(IssLength::Full));
        assert_eq!(sm.pad_top(), Some(16.0));
        assert_eq!(sm.flex_direction(), Some(FlexDirection::Row));

        let md = s.resolve_for_width(768.0);
        assert_eq!(md.width(), Some(IssLength::Px(280.0)));
        assert_eq!(md.pad_top(), Some(20.0));
        assert_eq!(md.flex_direction(), Some(FlexDirection::Row));

        let lg = s.resolve_for_width(1024.0);
        assert_eq!(lg.width(), Some(IssLength::Px(320.0)));
        assert_eq!(lg.pad_top(), Some(20.0));

        let xl_dark = s.resolve(1280.0, true);
        assert_eq!(xl_dark.width(), Some(IssLength::Px(320.0)));
        assert_eq!(xl_dark.pad_top(), Some(24.0));
        assert_eq!(xl_dark.get_bg(), Some(palette::ZINC_900));
        assert_eq!(xl_dark.get_text_color(), Some(palette::ZINC_100));
        assert_eq!(xl_dark.get_border_color(), Some(palette::ZINC_800));
        assert_eq!(xl_dark.hover_state().bg, Some(palette::ZINC_800));

        let light = IssTheme::LIGHT.resolve(&s);
        assert_eq!(light.bg(), Some(palette::WHITE));
        let dark = IssTheme::DARK.resolve(&s);
        assert_eq!(dark.bg(), Some(palette::ZINC_900));

        // Combined sm:dark:* variant support
        let combo = parse_classes("bg-white sm:dark:bg-zinc-900").unwrap();
        assert_eq!(combo.resolve(360.0, true).get_bg(), Some(palette::WHITE));
        assert_eq!(combo.resolve(700.0, false).get_bg(), Some(palette::WHITE));
        assert_eq!(combo.resolve(700.0, true).get_bg(), Some(palette::ZINC_900));
    }

    #[test]
    fn parses_positioning_offsets_and_z_index() {
        let s = parse_classes("absolute -top-1.5 -right-1 bottom-4 left-[6px] z-20").unwrap();
        assert_eq!(s.position(), Some(Position::Absolute));
        assert_eq!(s.pos_top(), Some(IssOffset::Px(-6.0)));
        assert_eq!(s.pos_right(), Some(IssOffset::Px(-4.0)));
        assert_eq!(s.pos_bottom(), Some(IssOffset::Px(16.0)));
        assert_eq!(s.pos_left(), Some(IssOffset::Px(6.0)));
        assert_eq!(s.z_index(), Some(ZIndex::Value(20)));

        let typed = IssStyle::new()
            .absolute()
            .top(-1.5)
            .right(-1)
            .bottom(4)
            .left_px(6)
            .z_20();
        assert_eq!(s, typed);

        let inset = parse_classes("relative inset-0 z-[15]").unwrap();
        assert_eq!(inset.position(), Some(Position::Relative));
        assert_eq!(inset.pos_top(), Some(IssOffset::Px(0.0)));
        assert_eq!(inset.pos_right(), Some(IssOffset::Px(0.0)));
        assert_eq!(inset.pos_bottom(), Some(IssOffset::Px(0.0)));
        assert_eq!(inset.pos_left(), Some(IssOffset::Px(0.0)));
        assert_eq!(inset.z_index(), Some(ZIndex::Value(15)));
        assert_eq!(inset, IssStyle::new().relative().inset_0().z(15));
    }

    #[test]
    fn parses_overflow_grid_ring_and_divide() {
        let ov = parse_classes("overflow-hidden").unwrap();
        assert_eq!(ov.overflow_x(), Some(Overflow::Hidden));
        assert_eq!(ov.overflow_y(), Some(Overflow::Hidden));
        assert!(ov.is_clipped());
        assert!(!ov.is_scrollable());

        let sc = parse_classes("overflow-y-auto").unwrap();
        assert_eq!(sc.overflow_y(), Some(Overflow::Auto));
        assert!(sc.is_scrollable());

        let gr = parse_classes("grid grid-cols-3 gap-x-4 gap-y-2").unwrap();
        assert!(gr.display_grid());
        assert_eq!(gr.grid_template_columns(), Some(GridTemplate::RepeatEqual(3)));
        assert!(gr
            .to_inline_css()
            .contains("grid-template-columns: repeat(3, minmax(0, 1fr))"));

        let rd = parse_classes(
            "ring-2 ring-amber-400 divide-y divide-zinc-800 focus:ring-2 focus:ring-[#F5E027]",
        )
        .unwrap();
        assert_eq!(rd.ring_width(), Some(2.0));
        assert_eq!(rd.get_ring_color(), Some(palette::AMBER_400));
        assert_eq!(rd.get_divide_y(), Some(1.0));
        assert_eq!(rd.get_divide_color(), Some(palette::ZINC_800));
        assert_eq!(rd.focus_state().ring_width, Some(2.0));
        assert_eq!(rd.focus_state().ring_color, Some(IssColor::hex(0xF5E027)));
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
        assert_eq!(s.get_bg(), Some(palette::ZINC_900.alpha(50)));
        assert_eq!(s.get_text_color(), Some(IssColor::hex(0x141416)));
        assert_eq!(s.get_border_color(), Some(IssColor::hex(0x27272a)));
        assert_eq!(s.get_opacity(), Some(0.75));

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
        assert_eq!(s.border_radius(), Some([10.0; 4]));
        assert_eq!(s.font_size(), Some(13.5));
        assert_eq!(s.font_weight(), Some(FontWeight::Semibold));
        assert_eq!(s.text_align(), Some(TextAlign::Center));
        assert_eq!(s.shadow(), Some(ShadowPreset::Lg));
        assert_eq!(s.hover_state().bg, Some(palette::ZINC_800));
        assert_eq!(s.hover_state().border_color, Some(palette::YELLOW_400));
        assert_eq!(s.active_state().bg, Some(palette::ZINC_700));
        assert_eq!(s.focus_state().border_color, Some(IssColor::hex(0xf5e027)));
        assert_eq!(s.disabled_state().opacity, Some(0.5));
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
        assert_eq!(parse_classes("aspect-square").unwrap(), IssStyle::new().aspect_square());
        assert_eq!(parse_classes("aspect-video").unwrap(), IssStyle::new().aspect_video());
        assert_eq!(parse_classes("aspect-auto").unwrap(), IssStyle::new().aspect_auto());
        assert_eq!(parse_classes("aspect-4/3").unwrap(), IssStyle::new().aspect_ratio(4, 3));
        assert_eq!(parse_classes("aspect-[4/3]").unwrap(), IssStyle::new().aspect_ratio(4, 3));
        assert_eq!(parse_classes("aspect-[1.5]").unwrap(), IssStyle::new().aspect_ratio(1.5, 1));
        assert_eq!(parse_classes("aspect-21/9").unwrap().to_inline_css(), "aspect-ratio: 21 / 9");
        assert!(parse_classes("aspect-0/1").is_err());
        assert!(parse_classes("aspect-1/0").is_err());
        assert!(parse_classes("aspect-banana").is_err());

        assert_eq!(parse_classes("columns-3").unwrap(), IssStyle::new().columns(3));
        assert_eq!(parse_classes("columns-[4]").unwrap(), IssStyle::new().columns(4));
        assert_eq!(parse_classes("columns-[140px]").unwrap(), IssStyle::new().columns_width(140));
        assert_eq!(parse_classes("columns-auto").unwrap(), IssStyle::new().columns_auto());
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
            assert_eq!(parsed.get_columns(), Some(Columns::Width(px)), "{cls}");
        }
        assert!(parse_classes("columns-0").is_err());
        assert!(parse_classes("columns-[0px]").is_err());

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

        let bdc = parse_classes("box-decoration-clone").unwrap();
        assert_eq!(bdc, IssStyle::new().box_decoration_clone());
        assert!(bdc.to_inline_css().contains("box-decoration-break: clone"));
        assert!(bdc.to_inline_css().contains("-webkit-box-decoration-break: clone"));

        let bds = parse_classes("box-decoration-slice").unwrap();
        assert_eq!(bds, IssStyle::new().box_decoration_slice());
        assert!(bds.to_inline_css().contains("box-decoration-break: slice"));

        let resp = parse_classes("columns-1 sm:columns-3 md:aspect-video").unwrap();
        let resolved = resp.resolve_for_width(800.0);
        assert_eq!(resolved.get_columns(), Some(Columns::Count(3)));
        assert_eq!(resolved.get_aspect_ratio(), Some(AspectRatio::Ratio(16.0, 9.0)));
    }

    #[test]
    fn parses_milestone5_layout_complete_utilities_and_matches_typed_builders() {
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

        let resp = parse_classes("hidden sm:block md:box-content lg:isolate dark:invisible").unwrap();
        let r = resp.resolve(1024.0, true);
        assert_eq!(r.display(), Some(Display::Block));
        assert_eq!(r.box_sizing(), Some(BoxSizing::Content));
        assert_eq!(r.isolation(), Some(Isolation::Isolate));
        assert_eq!(r.visibility(), Some(Visibility::Hidden));
    }

    #[inline(never)]
    fn assert_tw_eq(cls: &str, typed: IssStyle) {
        let parsed = parse_classes(cls).unwrap_or_else(|e| panic!("failed to parse '{cls}': {e}"));
        assert_eq!(parsed, typed, "{cls}");
        assert_eq!(parsed.to_inline_css(), typed.to_inline_css(), "css: {cls}");
    }

    #[test]
    fn parses_milestone6_flexbox_and_grid_complete_and_matches_typed_builders() {
        assert_tw_eq(
            "flex-row-reverse flex-wrap-reverse basis-1/3 flex-auto grow-2 shrink-0 order-first",
            IssStyle::new()
                .flex_row_reverse()
                .flex_wrap_reverse()
                .basis_third()
                .flex_auto()
                .grow_n(2)
                .shrink_0()
                .order_first(),
        );
        assert_tw_eq("flex-col-reverse", IssStyle::new().flex_col_reverse());
        assert_tw_eq("flex-wrap", IssStyle::new().flex_wrap());
        assert_tw_eq("flex-nowrap", IssStyle::new().flex_nowrap());
        assert_tw_eq("flex-initial", IssStyle::new().flex_initial());
        assert_tw_eq("flex-none", IssStyle::new().flex_none());
        assert_tw_eq("flex-2", IssStyle::new().flex_num(2));
        assert_tw_eq(
            "flex-[2_0_120px]",
            IssStyle::new().flex_shorthand(2, 0, IssLength::Px(120.0)),
        );
        assert_tw_eq("grow", IssStyle::new().grow());
        assert_tw_eq("grow-0", IssStyle::new().grow_0());
        assert_tw_eq("grow-[2.5]", IssStyle::new().grow_n(2.5));
        assert_tw_eq("shrink", IssStyle::new().shrink());
        assert_tw_eq("shrink-2", IssStyle::new().shrink_n(2));
        assert_tw_eq("shrink-[0.5]", IssStyle::new().shrink_n(0.5));
        assert_tw_eq("basis-24", IssStyle::new().basis(24));
        assert_tw_eq("basis-auto", IssStyle::new().basis_auto());
        assert_tw_eq("basis-full", IssStyle::new().basis_full());
        assert_tw_eq("basis-2/3", IssStyle::new().basis_two_thirds());
        assert_tw_eq("basis-xs", IssStyle::new().basis_xs());
        assert_tw_eq("basis-7xl", IssStyle::new().basis_7xl());
        assert_tw_eq("basis-[140px]", IssStyle::new().basis_px(140));
        assert_tw_eq("basis-[40%]", IssStyle::new().basis_percent(40));
        assert_tw_eq("order-3", IssStyle::new().order(3));
        assert_tw_eq("-order-2", IssStyle::new().order(-2));
        assert_tw_eq("order-last", IssStyle::new().order_last());
        assert_tw_eq("order-none", IssStyle::new().order_none());
        assert_tw_eq("order-[42]", IssStyle::new().order(42));

        assert_tw_eq("grid-cols-12", IssStyle::new().grid_cols(12));
        assert_tw_eq("grid-cols-none", IssStyle::new().grid_cols_none());
        assert_tw_eq("grid-rows-4", IssStyle::new().grid_rows(4));
        assert_tw_eq("grid-rows-none", IssStyle::new().grid_rows_none());
        assert_tw_eq(
            "grid-cols-[80px_minmax(60px,1fr)_auto]",
            IssStyle::new().grid_cols_tracks(&[
                GridTrack::Px(80.0),
                GridTrack::MinMax(GridTrackBound::Px(60.0), GridTrackBound::Fr(1.0)),
                GridTrack::Auto,
            ]),
        );
        assert!(parse_classes("grid-cols-[80px_minmax(60px,1fr)_auto]")
            .unwrap()
            .to_inline_css()
            .contains("grid-template-columns: 80px minmax(60px, 1fr) auto"));
        assert_tw_eq(
            "grid-rows-[repeat(3,48px)]",
            IssStyle::new().grid_rows_tracks(&[
                GridTrack::Px(48.0),
                GridTrack::Px(48.0),
                GridTrack::Px(48.0),
            ]),
        );
        assert_tw_eq("col-auto", IssStyle::new().col_auto());
        assert_tw_eq("col-span-2", IssStyle::new().col_span(2));
        assert_tw_eq("col-span-full", IssStyle::new().col_span_full());
        assert_tw_eq("col-start-2 col-end-4", IssStyle::new().col_start(2).col_end(4));
        assert_tw_eq(
            "col-[2_/_span_2]",
            IssStyle::new().col_lines(GridLine::Line(2), GridLine::Span(2)),
        );
        assert_tw_eq("row-auto", IssStyle::new().row_auto());
        assert_tw_eq("row-span-2", IssStyle::new().row_span(2));
        assert_tw_eq("row-span-full", IssStyle::new().row_span_full());
        assert_tw_eq("row-start-1 row-end-3", IssStyle::new().row_start(1).row_end(3));
        assert_tw_eq("grid-flow-row", IssStyle::new().grid_flow_row());
        assert_tw_eq("grid-flow-col", IssStyle::new().grid_flow_col());
        assert_tw_eq("grid-flow-dense", IssStyle::new().grid_flow_dense());
        assert_tw_eq("grid-flow-row-dense", IssStyle::new().grid_flow_row_dense());
        assert_tw_eq("grid-flow-col-dense", IssStyle::new().grid_flow_col_dense());
        assert_tw_eq("auto-cols-auto", IssStyle::new().auto_cols_auto());
        assert_tw_eq("auto-cols-min", IssStyle::new().auto_cols_min());
        assert_tw_eq("auto-cols-max", IssStyle::new().auto_cols_max());
        assert_tw_eq("auto-cols-fr", IssStyle::new().auto_cols_fr());
        assert_tw_eq("auto-cols-[64px]", IssStyle::new().auto_cols_px(64));
        assert_tw_eq("auto-rows-auto", IssStyle::new().auto_rows_auto());
        assert_tw_eq("auto-rows-min", IssStyle::new().auto_rows_min());
        assert_tw_eq("auto-rows-max", IssStyle::new().auto_rows_max());
        assert_tw_eq("auto-rows-fr", IssStyle::new().auto_rows_fr());
        assert_tw_eq("auto-rows-[48px]", IssStyle::new().auto_rows_px(48));

        assert_tw_eq("justify-normal", IssStyle::new().justify_normal());
        assert_tw_eq("justify-start", IssStyle::new().justify_start());
        assert_tw_eq("justify-end", IssStyle::new().justify_end());
        assert_tw_eq("justify-center", IssStyle::new().justify_center());
        assert_tw_eq("justify-between", IssStyle::new().justify_between());
        assert_tw_eq("justify-around", IssStyle::new().justify_around());
        assert_tw_eq("justify-evenly", IssStyle::new().justify_evenly());
        assert_tw_eq("justify-stretch", IssStyle::new().justify_stretch());
        assert_tw_eq("justify-items-start", IssStyle::new().justify_items_start());
        assert_tw_eq("justify-items-end", IssStyle::new().justify_items_end());
        assert_tw_eq("justify-items-center", IssStyle::new().justify_items_center());
        assert_tw_eq("justify-items-stretch", IssStyle::new().justify_items_stretch());
        assert_tw_eq("justify-items-normal", IssStyle::new().justify_items_normal());
        assert_tw_eq("justify-self-auto", IssStyle::new().justify_self_auto());
        assert_tw_eq("justify-self-start", IssStyle::new().justify_self_start());
        assert_tw_eq("justify-self-end", IssStyle::new().justify_self_end());
        assert_tw_eq("justify-self-center", IssStyle::new().justify_self_center());
        assert_tw_eq("justify-self-stretch", IssStyle::new().justify_self_stretch());
        assert_tw_eq("content-normal", IssStyle::new().content_normal());
        assert_tw_eq("content-center", IssStyle::new().content_center());
        assert_tw_eq("content-start", IssStyle::new().content_start());
        assert_tw_eq("content-end", IssStyle::new().content_end());
        assert_tw_eq("content-between", IssStyle::new().content_between());
        assert_tw_eq("content-around", IssStyle::new().content_around());
        assert_tw_eq("content-evenly", IssStyle::new().content_evenly());
        assert_tw_eq("content-stretch", IssStyle::new().content_stretch());
        assert_tw_eq("items-baseline", IssStyle::new().items_baseline());
        assert_tw_eq("items-stretch", IssStyle::new().items_stretch());
        assert_tw_eq("self-auto", IssStyle::new().self_auto());
        assert_tw_eq("self-start", IssStyle::new().self_start());
        assert_tw_eq("self-end", IssStyle::new().self_end());
        assert_tw_eq("self-center", IssStyle::new().self_center());
        assert_tw_eq("self-stretch", IssStyle::new().self_stretch());
        assert_tw_eq("self-baseline", IssStyle::new().self_baseline());
        assert_tw_eq("place-content-center", IssStyle::new().place_content_center());
        assert_tw_eq("place-content-between", IssStyle::new().place_content_between());
        assert_tw_eq("place-content-evenly", IssStyle::new().place_content_evenly());
        assert_tw_eq("place-items-center", IssStyle::new().place_items_center());
        assert_tw_eq("place-items-end", IssStyle::new().place_items_end());
        assert_tw_eq("place-items-stretch", IssStyle::new().place_items_stretch());
        assert_tw_eq("place-self-auto", IssStyle::new().place_self_auto());
        assert_tw_eq("place-self-start", IssStyle::new().place_self_start());
        assert_tw_eq("place-self-end", IssStyle::new().place_self_end());
        assert_tw_eq("place-self-center", IssStyle::new().place_self_center());
        assert_tw_eq("place-self-stretch", IssStyle::new().place_self_stretch());

        let resp = parse_classes("grid-cols-1 sm:grid-cols-4 md:grid-flow-dense lg:place-items-center").unwrap();
        let resolved = resp.resolve_for_width(1024.0);
        assert_eq!(resolved.grid_template_columns(), Some(GridTemplate::RepeatEqual(4)));
        assert_eq!(resolved.as_style_ref().grid_auto_flow(), Some(GridAutoFlow::Dense));
        assert_eq!(resolved.align_items(), Some(AlignItems::Center));
        assert_eq!(resolved.as_style_ref().justify_items(), Some(JustifyItems::Center));
    }

    #[test]
    fn mix_and_merge_compose_styles_cleanly() {
        let base = parse_classes("p-4 bg-zinc-900 rounded-xl").unwrap();
        let overlay = IssStyle::new().bg(palette::AMBER_400).border().border_color(palette::ZINC_700);
        let merged = base.mix(&overlay);
        assert_eq!(merged.pad_top(), Some(16.0));
        assert_eq!(merged.get_bg(), Some(palette::AMBER_400));
        assert_eq!(merged.uniform_border_width(), Some(1.0));
        assert_eq!(merged.get_border_color(), Some(palette::ZINC_700));
        assert_eq!(merged.border_radius(), Some([12.0; 4]));
    }

    #[test]
    fn parses_milestone8_spacing_sizing_and_typography_and_matches_typed_builders() {
        // Section 3: Spacing audit (#44..#45)
        assert_tw_eq("ps-4 pe-2 ps-[10px] pe-[6px]", IssStyle::new().ps(4).pe(2).ps_px(10).pe_px(6));
        assert_tw_eq("ms-3 me-2 -mt-2 -ml-4 -mx-1 -m-[6px]", IssStyle::new().ms(3).me(2).mt(-2).ml(-4).mx(-1).m_px(-6));
        assert_tw_eq("m-auto", IssStyle::new().m_auto());
        assert_tw_eq("my-auto", IssStyle::new().my_auto());
        assert_tw_eq("ms-auto me-auto", IssStyle::new().ms_auto().me_auto());
        assert_tw_eq("space-x-3 -space-y-2 space-x-reverse", IssStyle::new().space_x(3).space_y(-2).space_x_reverse());

        // Section 4: Sizing complete (#46..#57)
        assert_tw_eq("w-3xs max-w-prose w-fit h-min w-5/12", IssStyle::new().w_3xs().max_w_prose().w_fit().h_min().w_frac(5, 12));
        assert_tw_eq("inline-32 min-inline-16 max-inline-full", IssStyle::new().inline_u(32).min_inline_u(16).max_inline_full());
        assert_tw_eq("block-12 min-block-8 max-block-24", IssStyle::new().block_u(12).min_block_u(8).max_block_u(24));
        let logical_css = parse_classes("inline-32 min-inline-16 max-inline-48 block-12 min-block-8 max-block-24")
            .unwrap()
            .to_inline_css();
        assert!(logical_css.contains("inline-size: 128px"));
        assert!(logical_css.contains("min-inline-size: 64px"));
        assert!(logical_css.contains("max-inline-size: 192px"));
        assert!(logical_css.contains("block-size: 48px"));
        assert!(logical_css.contains("min-block-size: 32px"));
        assert!(logical_css.contains("max-block-size: 96px"));

        // Section 5: Typography complete (#58..#89)
        assert_tw_eq("font-serif", IssStyle::new().font_serif());
        assert_tw_eq("font-['Georgia']", IssStyle::new().font_family_custom("Georgia"));
        assert_tw_eq("text-4xl", IssStyle::new().text_4xl());
        assert_tw_eq("text-5xl", IssStyle::new().text_5xl());
        assert_tw_eq("text-sm/6", IssStyle::new().text_sm().leading(6));
        assert_tw_eq("text-base/[22px]", IssStyle::new().text_base().leading_px(22));
        assert_tw_eq("text-[15px]/7", IssStyle::new().text_px(15).leading(7));
        assert_tw_eq("antialiased", IssStyle::new().antialiased());
        assert_tw_eq("subpixel-antialiased", IssStyle::new().subpixel_antialiased());
        assert_tw_eq("italic", IssStyle::new().italic());
        assert_tw_eq("not-italic", IssStyle::new().not_italic());
        assert_tw_eq("font-thin", IssStyle::new().font_thin());
        assert_tw_eq("font-extralight", IssStyle::new().font_extralight());
        assert_tw_eq("font-light", IssStyle::new().font_light());
        assert_tw_eq("font-extrabold", IssStyle::new().font_extrabold());
        assert_tw_eq("font-black", IssStyle::new().font_black());
        assert_tw_eq("font-[550]", IssStyle::new().font_weight_num(550));
        assert_tw_eq("font-stretch-condensed", IssStyle::new().font_stretch_condensed());
        assert_tw_eq("font-stretch-125%", IssStyle::new().font_stretch_pct(125));
        assert_tw_eq("tabular-nums slashed-zero", IssStyle::new().tabular_nums().slashed_zero());
        assert_tw_eq("font-features-[\"tnum\"]", IssStyle::new().font_feature_settings("\"tnum\""));
        assert_tw_eq("tracking-tighter", IssStyle::new().tracking_tighter());
        assert_tw_eq("tracking-widest", IssStyle::new().tracking_widest());
        assert_tw_eq("-tracking-wide", IssStyle::new().tracking_em(-0.025));
        assert_tw_eq("tracking-[2px]", IssStyle::new().tracking_px(2));
        assert_tw_eq("line-clamp-3", IssStyle::new().line_clamp_3());
        assert_tw_eq("line-clamp-none", IssStyle::new().line_clamp_none());
        assert_tw_eq("list-disc list-inside list-image-none", IssStyle::new().list_disc().list_inside().list_image_none());
        assert_tw_eq("list-decimal list-outside", IssStyle::new().list_decimal().list_outside());
        assert_tw_eq("list-[square]", IssStyle::new().list_type_custom("square"));
        assert_tw_eq("text-justify", IssStyle::new().text_justify());
        assert_tw_eq("text-start", IssStyle::new().text_start());
        assert_tw_eq("text-end", IssStyle::new().text_end());
        assert_tw_eq("text-inherit", IssStyle::new().text_inherit());
        assert_tw_eq("text-current", IssStyle::new().text_current());
        assert_tw_eq(
            "underline decoration-sky-400 decoration-wavy decoration-2 underline-offset-4",
            IssStyle::new()
                .underline()
                .decoration_color(palette::SKY_400)
                .decoration_wavy()
                .decoration_2()
                .underline_offset_4(),
        );
        assert_tw_eq("overline decoration-dashed decoration-[3px]", IssStyle::new().overline().decoration_dashed().decoration_thickness_px(3));
        assert_tw_eq("line-through decoration-double -underline-offset-2", IssStyle::new().line_through().decoration_double().underline_offset_px(-2));
        assert_tw_eq("no-underline", IssStyle::new().no_underline());
        assert_tw_eq("uppercase", IssStyle::new().uppercase());
        assert_tw_eq("lowercase", IssStyle::new().lowercase());
        assert_tw_eq("capitalize", IssStyle::new().capitalize());
        assert_tw_eq("normal-case", IssStyle::new().normal_case());
        assert_tw_eq("text-ellipsis", IssStyle::new().text_ellipsis());
        assert_tw_eq("text-clip", IssStyle::new().text_clip());
        assert_tw_eq("text-wrap", IssStyle::new().text_wrap());
        assert_tw_eq("text-nowrap", IssStyle::new().text_nowrap());
        assert_tw_eq("text-balance", IssStyle::new().text_balance());
        assert_tw_eq("text-pretty", IssStyle::new().text_pretty());
        assert_tw_eq("indent-4", IssStyle::new().indent(4));
        assert_tw_eq("-indent-2", IssStyle::new().indent(-2));
        assert_tw_eq("tab-size-4", IssStyle::new().tab_size_4());
        assert_tw_eq("align-middle", IssStyle::new().align_middle());
        assert_tw_eq("align-sub", IssStyle::new().align_sub());
        assert_tw_eq("align-super", IssStyle::new().align_super());
        assert_tw_eq("align-[3px]", IssStyle::new().align_px(3));
        assert_tw_eq("whitespace-pre-wrap", IssStyle::new().whitespace_pre_wrap());
        assert_tw_eq("whitespace-pre-line", IssStyle::new().whitespace_pre_line());
        assert_tw_eq("whitespace-break-spaces", IssStyle::new().whitespace_break_spaces());
        assert_tw_eq("break-all wrap-break-word", IssStyle::new().break_all().wrap_break_word());
        assert_tw_eq("hyphens-manual", IssStyle::new().hyphens_manual());
        assert_tw_eq("content-none", IssStyle::new().content_none());
        assert_tw_eq("content-['Hi_ISS']", IssStyle::new().content_str("Hi ISS"));
        assert_tw_eq("tab-4", IssStyle::new().tab(4));
        assert_tw_eq("tab-[6]", IssStyle::new().tab_size(6));
        assert_tw_eq("font-stretch-62.5%", IssStyle::new().font_stretch_extra_condensed());
        assert_tw_eq("font-stretch-87.5%", IssStyle::new().font_stretch_semi_condensed());
        assert_tw_eq("font-stretch-112.5%", IssStyle::new().font_stretch_semi_expanded());
        assert_tw_eq("font-stretch-[62.5%]", IssStyle::new().font_stretch_extra_condensed());
        assert_tw_eq("decoration-3", IssStyle::new().decoration_thickness_px(3));
        assert_tw_eq("decoration-[0.25rem]", IssStyle::new().decoration_thickness_px(4));
        assert_tw_eq("underline-offset-3", IssStyle::new().underline_offset_px(3));
        assert_tw_eq("-underline-offset-6", IssStyle::new().underline_offset_px(-6));
        assert_tw_eq("text-truncate", IssStyle::new().text_truncate());
        assert_tw_eq("inline-md max-inline-prose block-screen", IssStyle::new().inline_md().max_inline_prose().block_screen());
        assert_tw_eq("w-svw h-dvh inline-lvw block-svh", IssStyle::new().w_svw().h_dvh().inline_lvw().block_svh());
    }

    #[test]
    fn milestone8_opt_variant_overrides_resets_and_cold_storage_isolation() {
        // 1. StyleFlags headroom (`>= 20` free bits) and three-tier cold storage isolation
        const {
            assert!(StyleFlags::FREE_BITS >= 20);
        }

        // Simple hot-only widget allocates neither ColdLayout nor ColdTypography
        let hot_only = parse_classes("flex flex-row items-center justify-between p-4 bg-slate-800 rounded-lg text-sm font-bold text-white").unwrap();
        assert!(matches!(hot_only.cold, ColdStorage::None));
        assert!(matches!(hot_only.typo, ColdTypoStorage::None));

        // Layout-only cold widget allocates ColdLayout ONLY (0 bytes ColdTypography)
        let layout_cold = parse_classes("flex-1 min-w-0 z-10 aspect-video box-content").unwrap();
        assert!(matches!(layout_cold.cold, ColdStorage::Owned(_)));
        assert!(matches!(layout_cold.typo, ColdTypoStorage::None));

        // Everyday typography allocates ColdTypography ONLY (0 bytes ColdLayout, 0 bytes ColdTextStrings)
        let typo_cold = parse_classes("underline tracking-wide line-clamp-2 uppercase tabular-nums").unwrap();
        assert!(matches!(typo_cold.cold, ColdStorage::None));
        assert!(matches!(typo_cold.typo, ColdTypoStorage::Owned(_)));
        assert!(typo_cold.typo.strings_ref().is_none());

        // Custom string typography allocates ColdTypoWithStrings ONLY (0 bytes ColdLayout)
        let typo_str = parse_classes("content-['Hello_World'] font-['Liberation_Mono']").unwrap();
        assert!(matches!(typo_str.cold, ColdStorage::None));
        assert!(matches!(typo_str.typo, ColdTypoStorage::OwnedWithStrings(_)));
        assert_eq!(typo_str.get_content_str(), Some("Hello World"));
        assert_eq!(typo_str.get_font_family_custom(), Some("Liberation Mono"));

        // 2. Responsive (`sm:`, `md:`, `lg:`), `dark:`, and combined (`md:dark:`) overrides on M8 sizing + typography
        let responsive = parse_classes(
            "inline-16 sm:inline-24 md:inline-32 lg:inline-48 block-8 md:block-12 \
             underline dark:no-underline \
             tabular-nums slashed-zero dark:normal-nums \
             line-clamp-2 md:line-clamp-none \
             uppercase dark:normal-case \
             truncate md:text-clip \
             tab-2 md:tab-4 \
             tracking-tight md:dark:tracking-widest",
        )
        .unwrap();

        let base_res = responsive.resolve(320.0, false);
        assert_eq!(base_res.get_inline_size(), Some(IssLength::Px(64.0)));
        assert_eq!(base_res.get_block_size(), Some(IssLength::Px(32.0)));
        assert!(base_res.get_decoration_line().contains(TextDecorationLine::UNDERLINE));
        assert!(base_res.get_font_variant_numeric().contains(FontVariantNumeric::TABULAR_NUMS));
        assert!(base_res.get_font_variant_numeric().contains(FontVariantNumeric::SLASHED_ZERO));
        assert_eq!(base_res.get_line_clamp(), Some(LineClamp::Lines(2)));
        assert_eq!(base_res.get_text_transform(), Some(TextTransform::Uppercase));
        assert!(base_res.is_truncate());
        assert_eq!(base_res.get_tab_size(), Some(2));
        assert_eq!(base_res.get_letter_spacing(), Some(LetterSpacing::Em(-0.025)));

        let md_dark = responsive.resolve(800.0, true);
        assert_eq!(md_dark.get_inline_size(), Some(IssLength::Px(128.0)));
        assert_eq!(md_dark.get_block_size(), Some(IssLength::Px(48.0)));
        assert!(!md_dark.get_decoration_line().has_any_line());
        assert!(md_dark.get_decoration_line().contains(TextDecorationLine::NONE));
        assert!(md_dark.get_font_variant_numeric().contains(FontVariantNumeric::NORMAL));
        assert!(!md_dark.get_font_variant_numeric().contains(FontVariantNumeric::TABULAR_NUMS));
        assert_eq!(md_dark.get_line_clamp(), Some(LineClamp::None));
        assert_eq!(md_dark.get_text_transform(), Some(TextTransform::None));
        assert!(!md_dark.is_truncate(), "md:text-clip must clear truncate");
        assert_eq!(md_dark.get_text_overflow(), Some(TextOverflow::Clip));
        assert_eq!(md_dark.get_tab_size(), Some(4));
        assert_eq!(md_dark.get_letter_spacing(), Some(LetterSpacing::Em(0.1)));

        let lg_light = responsive.resolve(1100.0, false);
        assert_eq!(lg_light.get_inline_size(), Some(IssLength::Px(192.0)));
        assert_eq!(lg_light.get_letter_spacing(), Some(LetterSpacing::Em(-0.025)));

        // 3. Truncate reset via whitespace-normal variant
        let tr_ws = parse_classes("truncate md:whitespace-normal").unwrap();
        assert!(tr_ws.resolve(400.0, false).is_truncate());
        let tr_ws_md = tr_ws.resolve(800.0, false);
        assert!(!tr_ws_md.is_truncate());
        assert_eq!(tr_ws_md.get_white_space(), Some(WhiteSpace::Normal));

        // 4. String-backed cold fields under variants (`dark:content-['...']`, `md:font-['...']`, `sm:list-['->']`)
        let str_variants = parse_classes(
            "content-['Day'] dark:content-['Night'] md:dark:content-none \
             font-sans md:font-['Liberation_Mono'] \
             list-disc sm:list-['->']",
        )
        .unwrap();
        let sv_base = str_variants.resolve(400.0, false);
        assert_eq!(sv_base.get_content_value(), Some(ContentValue::Text));
        assert_eq!(sv_base.get_content_str(), Some("Day"));
        assert_eq!(sv_base.font_family(), Some(FontFamily::Sans));
        assert_eq!(sv_base.get_font_family_custom(), None);
        assert_eq!(sv_base.get_list_style_type(), Some(ListStyleType::Disc));

        let sv_sm_dark = str_variants.resolve(660.0, true);
        assert_eq!(sv_sm_dark.get_content_value(), Some(ContentValue::Text));
        assert_eq!(sv_sm_dark.get_content_str(), Some("Night"));
        assert_eq!(sv_sm_dark.get_list_style_type(), Some(ListStyleType::Custom));
        assert_eq!(sv_sm_dark.get_list_style_type_custom(), Some("'->'"));

        let sv_md_dark = str_variants.resolve(800.0, true);
        assert_eq!(sv_md_dark.get_content_value(), Some(ContentValue::None));
        assert_eq!(sv_md_dark.get_content_str(), None);
        assert!(sv_md_dark.to_inline_css().contains("content: none"));
        assert_eq!(sv_md_dark.get_font_family_custom(), Some("Liberation Mono"));
        assert_eq!(sv_md_dark.font_family(), None);
    }

    #[test]
    fn milestone9_backgrounds_borders_outlines_and_variants() {
        // Section 6: linear, radial, conic gradients, interp, stops, clip/origin/pos/repeat/size
        let g = parse_classes(
            "bg-linear-45/oklch from-rose-500 from-15% via-amber-400 via-55% to-sky-500 to-95% \
             bg-clip-content bg-origin-border bg-top-left bg-repeat-x bg-size-[32px_32px] bg-local",
        )
        .unwrap();
        let gref = g.as_style_ref();
        let cb = gref.cold_bg().expect("cold_bg must be allocated");
        assert_eq!(cb.image_kind, Some(BgImageKind::LinearAngle));
        assert_eq!(cb.angle_deg.get(), Some(45.0));
        assert_eq!(cb.interp, Some(GradientInterp::Oklch));
        assert_eq!(cb.from_color(), Some(palette::ROSE_500));
        assert_eq!(cb.from_pos.get(), Some(15.0));
        assert_eq!(cb.via_color(), Some(palette::AMBER_400));
        assert_eq!(cb.via_pos.get(), Some(55.0));
        assert_eq!(cb.to_color(), Some(palette::SKY_500));
        assert_eq!(cb.to_pos.get(), Some(95.0));
        assert_eq!(cb.clip, Some(BgClip::Content));
        assert_eq!(cb.origin, Some(BgOrigin::Border));
        assert_eq!(cb.repeat, Some(BgRepeat::RepeatX));
        assert_eq!(cb.attachment, Some(BgAttachment::Local));
        assert_eq!(
            cb.size(),
            Some(BgSize::Custom(BgSizeDim::Px(32.0), BgSizeDim::Px(32.0)))
        );
        let g_css = g.to_inline_css();
        assert!(g_css.contains("linear-gradient(45deg in oklch"));
        assert!(g_css.contains("background-clip: content-box"));
        assert!(g_css.contains("background-origin: border-box"));
        assert!(g_css.contains("background-size: 32px 32px"));
        assert!(g_css.contains("background-repeat: repeat-x"));
        assert!(g_css.contains("background-attachment: local"));

        // Radial & conic + negative angles + via-none variant
        let rad = parse_classes("bg-radial-[at_25%_25%] from-white to-indigo-900").unwrap();
        assert!(rad.to_inline_css().contains("radial-gradient("));
        assert!(rad.to_inline_css().contains("at 25% 25%"));

        let conic = parse_classes("-bg-conic-90 from-emerald-400 via-sky-500 to-emerald-400 dark:via-none").unwrap();
        assert_eq!(conic.as_style_ref().cold_bg().unwrap().angle_deg.get(), Some(-90.0));
        assert!(conic.resolve(800.0, false).as_style_ref().cold_bg().unwrap().via_color().is_some());
        assert!(conic.resolve(800.0, true).as_style_ref().cold_bg().unwrap().via_color().is_none());

        // Section 7: logical radii/widths, per-side border colors, border styles, outlines
        let b = parse_classes(
            "rounded-4xl rounded-s-lg border-s-4 border-e-2 border-t-rose-500 border-b-sky-500 \
             border-double outline-2 outline-dashed outline-amber-400 -outline-offset-2 \
             divide-y-2 divide-dotted divide-zinc-700",
        )
        .unwrap();
        let bref = b.as_style_ref();
        assert_eq!(bref.resolved_border_radius(), [8.0, 32.0, 32.0, 8.0]);
        assert_eq!(bref.effective_border_widths(), [0.0, 2.0, 0.0, 4.0]);
        assert_eq!(bref.border_style(), Some(BorderStyle::Double));
        assert_eq!(bref.divide_style(), Some(BorderStyle::Dotted));
        let (ow, ost, ocol, ooff) = bref.resolved_outline().expect("outline must resolve");
        assert_eq!(ow, 2.0);
        assert_eq!(ost, OutlineStyle::Dashed);
        assert_eq!(ocol, palette::AMBER_400);
        assert_eq!(ooff, -2.0);
        let b_css = b.to_inline_css();
        assert!(b_css.contains("border-style: double"));
        assert!(b_css.contains("outline-width: 2px"));
        assert!(b_css.contains("outline-style: dashed"));
        assert!(b_css.contains("outline-offset: -2px"));

        // border-none and border-hidden collapse effective border widths to 0
        let bnone = parse_classes("border-4 border-none").unwrap();
        assert_eq!(bnone.as_style_ref().effective_border_widths(), [0.0; 4]);
        let bhidden = parse_classes("border-4 border-hidden").unwrap();
        assert_eq!(bhidden.as_style_ref().effective_border_widths(), [0.0; 4]);

        // Zero cold overhead for plain styles
        let plain = parse_classes("p-4 bg-zinc-900 border border-zinc-700 rounded-xl").unwrap();
        assert!(matches!(plain.cold, ColdStorage::None));
        assert_eq!(plain.as_style_ref().features(), FeatureFlags::NONE);
    }

    #[test]
    fn milestone9_opt_tailwind_v4_discrepancy_audit_and_memory_budgets() {
        // Hard cold struct size budgets
        const {
            assert!(core::mem::size_of::<ColdBackground>() <= 72);
            assert!(core::mem::size_of::<ColdBorderOutline>() <= 40);
            assert!(core::mem::size_of::<ColdStorage>() == 16);
            assert!(StyleFlags::FREE_BITS >= 20);
        }

        // 1. `from-*` without `to-*` fades to transparent (Tailwind CSS v4)
        let from_only = parse_classes("bg-linear-to-r from-indigo-500").unwrap();
        let from_only_css = from_only.to_inline_css();
        let expected_from_only = format!(
            "linear-gradient(to right in oklab, {}, {})",
            palette::INDIGO_500.to_css(),
            IssColor::TRANSPARENT.to_css()
        );
        assert!(
            from_only_css.contains(&expected_from_only),
            "unexpected from-only CSS: {from_only_css}"
        );

        // 2. Polar hue interpolation modifiers: /increasing, /decreasing, /longer, /shorter
        let conic_dec = parse_classes("bg-conic/decreasing from-violet-700 via-lime-300 to-violet-700").unwrap();
        assert_eq!(conic_dec.as_style_ref().cold_bg().unwrap().interp, Some(GradientInterp::OklchDecreasing));
        assert!(conic_dec.to_inline_css().contains("in oklch decreasing hue"));
        let lin_inc = parse_classes("bg-linear-to-r/increasing from-blue-500 to-yellow-400").unwrap();
        assert_eq!(lin_inc.as_style_ref().cold_bg().unwrap().interp, Some(GradientInterp::OklchIncreasing));
        assert!(lin_inc.to_inline_css().contains("in oklch increasing hue"));
        let typed_inc = IssStyle::new().bg_linear_to_r().bg_interp_increasing().from_color(palette::BLUE_500).to_color(palette::YELLOW_400);
        assert_eq!(lin_inc, typed_inc);

        // 3. `bg-[position:...]` and `bg-position-[...]`, `bg-[length:...]` and `bg-size-[...]`
        let pos_typed = parse_classes("bg-[position:12px_24px]").unwrap();
        let pos_v4 = parse_classes("bg-position-[12px_24px]").unwrap();
        assert_eq!(pos_typed, pos_v4);
        assert_eq!(pos_typed.as_style_ref().bg_position(), Some((BgCoord::Px(12.0), BgCoord::Px(24.0))));
        assert!(pos_typed.to_inline_css().contains("background-position: 12px 24px"));
        let len_typed = parse_classes("bg-[length:24px_16px]").unwrap();
        let len_v4 = parse_classes("bg-size-[24px_16px]").unwrap();
        assert_eq!(len_typed, len_v4);
        assert!(len_typed.to_inline_css().contains("background-size: 24px 16px"));
        let https_url = parse_classes("bg-[url('https://example.com/bg.png')]").unwrap();
        assert_eq!(https_url.as_style_ref().bg_arbitrary_image(), Some("url('https://example.com/bg.png')"));

        // 4. `outline-hidden` vs `outline-none` (Tailwind v4: outline-style: none, preserving explicit offset)
        let oh = parse_classes("outline-hidden outline-offset-4").unwrap();
        let oh_css = oh.to_inline_css();
        assert!(oh_css.contains("outline-style: none"));
        assert!(oh_css.contains("outline-offset: 4px"));
        assert!(oh.as_style_ref().resolved_outline().is_none());

        // 5. `bg-clip-text` sets both HAS_BG_EFFECTS and HAS_EXTENDED_TYPOGRAPHY
        let clip_text = parse_classes("bg-linear-to-r from-pink-500 to-violet-500 bg-clip-text text-transparent").unwrap();
        assert!(clip_text.as_style_ref().features().contains(FeatureFlags::HAS_BG_EFFECTS));
        assert!(clip_text.as_style_ref().features().contains(FeatureFlags::HAS_EXTENDED_TYPOGRAPHY));
        assert!(clip_text.to_inline_css().contains("background-clip: text"));

        // 6. Arbitrary `bg-[url(...)]` stored in ColdTextStrings without bloating ColdBackground
        let bg_url = parse_classes("bg-[url('/img/hero.png')] dark:bg-none").unwrap();
        assert_eq!(bg_url.as_style_ref().bg_arbitrary_image(), Some("url('/img/hero.png')"));
        assert!(bg_url.to_inline_css().contains("background-image: url('/img/hero.png')"));
        let bg_url_dark = bg_url.resolve(800.0, true);
        assert_eq!(bg_url_dark.as_style_ref().bg_arbitrary_image(), None);
        assert!(bg_url_dark.to_inline_css().contains("background-image: none"));

        // 7. `mix()` preserves `via-none` clearing and uniform border-color clearing per-side colors
        let base_grad = parse_classes("bg-linear-to-r from-rose-500 via-amber-400 to-sky-500").unwrap();
        let cleared = base_grad.mix(IssStyle::new().via_none());
        assert_eq!(cleared.as_style_ref().cold_bg().unwrap().via_color(), None);
        let side_border = parse_classes("border-2 border-t-rose-500 border-b-sky-500").unwrap();
        let uniform_override = side_border.mix(IssStyle::new().border_color(palette::EMERALD_500));
        assert_eq!(uniform_override.as_style_ref().border_color(), Some(palette::EMERALD_500));
        assert_eq!(uniform_override.as_style_ref().border_side_colors(), [None; 4]);

        // 8. Responsive + dark variant overlays & resets across #90..#105
        let var_style = parse_classes(
            "bg-linear-to-r from-indigo-500 via-sky-500 to-emerald-500 \
             dark:bg-none sm:bg-linear-to-b md:via-none \
             border-2 border-dashed border-t-rose-500 dark:border-solid dark:border-emerald-400 \
             outline-2 outline-sky-500 dark:outline-none",
        )
        .unwrap();
        let light_base = var_style.resolve(400.0, false);
        assert_eq!(light_base.as_style_ref().bg_image_kind(), Some(BgImageKind::LinearDir));
        assert_eq!(light_base.as_style_ref().border_style(), Some(BorderStyle::Dashed));
        assert!(light_base.as_style_ref().resolved_outline().is_some());

        let light_md = var_style.resolve(800.0, false);
        assert_eq!(light_md.as_style_ref().cold_bg().unwrap().linear_dir, Some(GradientDirection::ToB));
        assert_eq!(light_md.as_style_ref().cold_bg().unwrap().via_color(), None);

        let dark_base = var_style.resolve(400.0, true);
        assert_eq!(dark_base.as_style_ref().bg_image_kind(), Some(BgImageKind::None));
        assert_eq!(dark_base.as_style_ref().border_style(), Some(BorderStyle::Solid));
        assert_eq!(dark_base.as_style_ref().border_color(), Some(palette::EMERALD_400));
        assert_eq!(dark_base.as_style_ref().border_side_colors(), [None; 4]);
        assert!(dark_base.as_style_ref().resolved_outline().is_none());
    }

    #[test]
    fn milestone10_effects_complete_and_matches_typed_builders() {
        // Hard const memory budgets for Milestone 10
        const {
            assert!(core::mem::size_of::<TwStyle>() == 8);
            assert!(core::mem::size_of::<OptF32>() == 4);
            assert!(core::mem::size_of::<StyleFlags>() == 12);
            assert!(StyleFlags::FREE_BITS >= 20);
            assert!(core::mem::size_of::<FeatureFlags>() == 4);
            assert!(core::mem::size_of::<IssLength>() == 8);
            assert!(core::mem::size_of::<StyleOp>() <= 16);
            assert!(core::mem::size_of::<HotStyle>() <= 128);
            assert!(core::mem::size_of::<IssStyle>() <= 192);
            assert!(core::mem::size_of::<ColdEffects>() <= 128);
        }

        // 1. Plain black shadow stays hot-only (zero ColdEffects allocation)
        let plain_shadow = parse_classes("p-4 bg-zinc-900 rounded-xl shadow-md").unwrap();
        assert!(matches!(plain_shadow.cold, ColdStorage::None));
        assert_eq!(plain_shadow.as_style_ref().features(), FeatureFlags::NONE);
        assert_eq!(plain_shadow.as_style_ref().shadow(), Some(ShadowPreset::Md));

        // 2. Effects-only style allocates compact ColdEffects only (0 bytes ColdLayout/ColdBackground)
        let fx_only = parse_classes(
            "shadow-lg shadow-sky-500/50 inset-shadow-sm inset-shadow-indigo-500/40 \
             inset-ring-2 inset-ring-amber-400",
        )
        .unwrap();
        assert!(matches!(fx_only.cold, ColdStorage::OwnedEffects(_)));
        assert!(fx_only.as_style_ref().features().contains(FeatureFlags::HAS_EFFECTS));
        let fx_typed = IssStyle::new()
            .shadow_lg()
            .shadow_color(palette::SKY_500.with_opacity(0.5))
            .inset_shadow_sm()
            .inset_shadow_color(palette::INDIGO_500.with_opacity(0.4))
            .inset_ring_2()
            .inset_ring_color(palette::AMBER_400);
        assert_eq!(fx_only, fx_typed);

        // Combined with ring-2 ring-inset upgrades cleanly to ColdFull
        let fx_ring = parse_classes(
            "shadow-lg shadow-sky-500/50 inset-shadow-sm inset-shadow-indigo-500/40 \
             inset-ring-2 inset-ring-amber-400 ring-2 ring-inset ring-rose-500/60",
        )
        .unwrap();
        let fx_ring_typed = fx_typed
            .ring_2()
            .ring_inset()
            .ring_color(palette::ROSE_500.with_opacity(0.6));
        assert_eq!(fx_ring, fx_ring_typed);
        let fx_css = fx_ring.to_inline_css();
        assert!(fx_css.contains("box-shadow:"));
        assert!(fx_css.contains("inset 0px 2px 4px"));
        assert!(fx_css.contains("inset 0 0 0 2px"));

        // 3. Prefix disambiguation: inset-shadow/inset-ring vs inset-*, text-shadow vs text-*, bg-blend vs bg-*
        let disambig = parse_classes(
            "inset-4 inset-shadow-xs inset-ring-2 text-sm text-white text-shadow-md text-shadow-sky-500/50 \
             bg-zinc-900 bg-blend-multiply mix-blend-difference opacity-75",
        )
        .unwrap();
        assert_eq!(disambig.as_style_ref().pos_top(), Some(IssOffset::Px(16.0)));
        assert_eq!(disambig.as_style_ref().font_size(), Some(14.0));
        assert_eq!(disambig.as_style_ref().text_color(), Some(palette::WHITE));
        assert_eq!(disambig.as_style_ref().bg(), Some(palette::ZINC_900));
        assert_eq!(disambig.as_style_ref().opacity(), Some(0.75));
        let dref = disambig.as_style_ref();
        let ce = dref.cold_effects().expect("ColdEffects expected");
        assert_eq!(ce.inset_shadow(), Some(InsetShadowPreset::Xs));
        assert_eq!(ce.inset_ring_width(), Some(2.0));
        assert_eq!(ce.text_shadow(), Some(TextShadowPreset::Md));
        assert_eq!(ce.bg_blend_mode(), Some(BgBlendMode::Multiply));
        assert_eq!(ce.mix_blend_mode(), Some(MixBlendMode::Difference));
        assert!(disambig.as_style_ref().features().contains(FeatureFlags::HAS_EXTENDED_TYPOGRAPHY));
        let d_css = disambig.to_inline_css();
        assert!(d_css.contains("text-shadow:"));
        assert!(d_css.contains("background-blend-mode: multiply"));
        assert!(d_css.contains("mix-blend-mode: difference"));
        assert!(d_css.contains("opacity: 0.75"));

        // 4. All 9 mask-* pages (#111..#119) parse == typed builder == CSS serialization
        let masked = parse_classes(
            "mask-x-from-70% mask-b-from-40% mask-b-to-95% mask-clip-padding mask-origin-content \
             mask-luminance mask-intersect mask-center mask-no-repeat mask-size-[48px_32px] mask-type-luminance",
        )
        .unwrap();
        let masked_typed = IssStyle::new()
            .mask_x_from_pct(70.0)
            .mask_b_from_pct(40.0)
            .mask_b_to_pct(95.0)
            .mask_clip_padding()
            .mask_origin_content()
            .mask_luminance()
            .mask_intersect()
            .mask_center()
            .mask_no_repeat()
            .mask_size_px(48, 32)
            .mask_type_luminance();
        assert_eq!(masked, masked_typed);
        let m_css = masked.to_inline_css();
        assert!(m_css.contains("mask-image:"));
        assert!(m_css.contains("mask-composite: intersect"));
        assert!(m_css.contains("mask-clip: padding-box"));
        assert!(m_css.contains("mask-origin: content-box"));
        assert!(m_css.contains("mask-mode: luminance"));
        assert!(m_css.contains("mask-position: 50% 50%"));
        assert!(m_css.contains("mask-repeat: no-repeat"));
        assert!(m_css.contains("mask-size: 48px 32px"));
        assert!(m_css.contains("mask-type: luminance"));

        // 5. Angled linear, radial, and conic masks + signed negative angles
        let lin_mask = parse_classes("-mask-linear-45 mask-linear-from-25% mask-linear-to-80%").unwrap();
        assert_eq!(lin_mask, IssStyle::new().mask_linear_deg(-45.0).mask_linear_from_pct(25.0).mask_linear_to_pct(80.0));
        assert!(lin_mask.to_inline_css().contains("linear-gradient(-45deg"));

        let rad_mask = parse_classes("mask-radial-from-50% mask-radial-circle mask-radial-closest-side mask-radial-at-top-left").unwrap();
        assert_eq!(
            rad_mask,
            IssStyle::new()
                .mask_radial_from_pct(50.0)
                .mask_radial_circle()
                .mask_radial_closest_side()
                .mask_radial_at_top_left()
        );
        assert!(rad_mask.to_inline_css().contains("radial-gradient(circle closest-side at 0% 0%"));

        let conic_mask = parse_classes("-mask-conic-90 mask-conic-from-50%").unwrap();
        assert_eq!(conic_mask, IssStyle::new().mask_conic_deg(-90.0).mask_conic_from_pct(50.0));
        assert!(conic_mask.to_inline_css().contains("conic-gradient(from -90deg"));

        // 6. Responsive & dark variant overlays for Section 8 utilities
        let vars = parse_classes(
            "shadow-sm dark:shadow-lg dark:shadow-sky-500/40 \
             text-shadow-sm md:text-shadow-none \
             mix-blend-multiply dark:mix-blend-screen \
             bg-blend-overlay md:bg-blend-difference \
             mask-b-from-50% dark:mask-none opacity-67 md:opacity-[0.9]",
        )
        .unwrap();
        let base = vars.resolve(400.0, false);
        assert_eq!(base.as_style_ref().shadow(), Some(ShadowPreset::Sm));
        assert_eq!(base.as_style_ref().cold_effects().unwrap().mix_blend_mode(), Some(MixBlendMode::Multiply));
        assert_eq!(base.as_style_ref().cold_effects().unwrap().bg_blend_mode(), Some(BgBlendMode::Overlay));
        assert!((base.as_style_ref().opacity().unwrap() - 0.67).abs() < 1e-4);

        let md_dark = vars.resolve(800.0, true);
        assert_eq!(md_dark.as_style_ref().shadow(), Some(ShadowPreset::Lg));
        let md_ref = md_dark.as_style_ref();
        let md_ce = md_ref.cold_effects().unwrap();
        assert_eq!(md_ce.text_shadow(), Some(TextShadowPreset::None));
        assert_eq!(md_ce.mix_blend_mode(), Some(MixBlendMode::Screen));
        assert_eq!(md_ce.bg_blend_mode(), Some(BgBlendMode::Difference));
        assert_ne!(md_ce.mask_flags & ColdEffects::MASK_NONE, 0);
        assert!((md_dark.as_style_ref().opacity().unwrap() - 0.9).abs() < 1e-4);
    }

    #[test]
    fn milestone10_opt_variants_resets_mix_and_compaction() {
        // 1. Hard compacted ColdEffects size budget (<= 128 B, down from 184 B)
        const {
            assert!(core::mem::size_of::<ColdEffects>() <= 128);
            assert!(core::mem::size_of::<ColdStorage>() == 16);
            assert!(core::mem::size_of::<IssStyle>() <= 192);
        }

        // 2. ColdTextStrings stays unallocated for non-string M10 effects
        let non_str_fx = parse_classes(
            "shadow-xl shadow-sky-500/50 inset-shadow-sm inset-ring-2 text-shadow-md \
             opacity-80 mix-blend-multiply bg-blend-overlay mask-b-from-40%",
        )
        .unwrap();
        assert!(non_str_fx.as_style_ref().text_strings().is_none());

        // 3. New Tailwind v4.1 mask utilities: bare mask-linear/mask-conic, mask-radial-[...],
        //    arbitrary mask-linear-[...]/mask-conic-[...], and mask-radial-from-0
        let bare_lin = parse_classes("mask-linear mask-linear-from-50%").unwrap();
        assert_eq!(bare_lin, IssStyle::new().mask_linear().mask_linear_from_pct(50.0));
        assert!(bare_lin.to_inline_css().contains("linear-gradient(0deg"));

        let bare_conic = parse_classes("mask-conic mask-conic-from-25%").unwrap();
        assert_eq!(bare_conic, IssStyle::new().mask_conic().mask_conic_from_pct(25.0));
        assert!(bare_conic.to_inline_css().contains("conic-gradient(from 0deg"));

        let rad_arb = parse_classes("mask-radial-[circle_closest-side_at_30%_40%] mask-radial-from-0 mask-radial-to-80%").unwrap();
        let rad_arb_css = rad_arb.to_inline_css();
        assert!(
            rad_arb_css.contains("radial-gradient(circle closest-side at 30% 40%,")
                && rad_arb_css.contains(" 0px,")
                && rad_arb_css.contains(" 80%)"),
            "unexpected rad_arb CSS: {rad_arb_css}"
        );

        let rad_sz = parse_classes("mask-radial-[100%_100%] mask-radial-from-50%").unwrap();
        assert_eq!(
            rad_sz.as_style_ref().mask_size(),
            Some(BgSize::Custom(BgSizeDim::Percent(100.0), BgSizeDim::Percent(100.0)))
        );

        let lin_arb_grad = parse_classes("mask-linear-[70deg,transparent_10%,black,transparent_80%]").unwrap();
        assert_eq!(
            lin_arb_grad.as_style_ref().mask_arbitrary_image(),
            Some("linear-gradient(70deg,transparent 10%,black,transparent 80%)")
        );
        assert!(lin_arb_grad.to_inline_css().contains("mask-image: linear-gradient(70deg,transparent 10%,black,transparent 80%)"));

        // 4. All Section 8 resets across dark:/sm:/md:/md:dark: variants
        let resets = parse_classes(
            "shadow-xl shadow-sky-500/50 dark:shadow-none \
             inset-shadow-sm inset-shadow-indigo-500/40 dark:inset-shadow-none \
             inset-ring-2 inset-ring-amber-400 dark:inset-ring-0 \
             text-shadow-lg text-shadow-rose-500/60 dark:text-shadow-none \
             opacity-50 dark:opacity-100 \
             mix-blend-multiply dark:mix-blend-normal \
             bg-blend-overlay dark:bg-blend-normal \
             mask-[linear-gradient(to_bottom,black,transparent)] sm:mask-b-from-50% md:dark:mask-none",
        )
        .unwrap();
        let light_base = resets.resolve(400.0, false);
        assert_eq!(light_base.as_style_ref().shadow(), Some(ShadowPreset::Xl));
        assert_eq!(light_base.as_style_ref().inset_shadow(), Some(InsetShadowPreset::Sm));
        assert_eq!(light_base.as_style_ref().inset_ring_width(), Some(2.0));
        assert_eq!(light_base.as_style_ref().text_shadow(), Some(TextShadowPreset::Lg));
        assert_eq!(light_base.as_style_ref().opacity(), Some(0.5));
        assert_eq!(light_base.as_style_ref().mix_blend_mode(), Some(MixBlendMode::Multiply));
        assert_eq!(light_base.as_style_ref().bg_blend_mode(), Some(BgBlendMode::Overlay));
        assert!(light_base.as_style_ref().mask_arbitrary_image().is_some());

        let light_sm = resets.resolve(700.0, false);
        // Switching to gradient mask clears custom arbitrary mask string
        assert_eq!(light_sm.as_style_ref().mask_arbitrary_image(), None);
        assert!(light_sm.as_style_ref().cold_effects().unwrap().has_active_mask());

        let md_dark = resets.resolve(900.0, true);
        assert_eq!(md_dark.as_style_ref().shadow(), Some(ShadowPreset::None));
        assert_eq!(md_dark.as_style_ref().inset_shadow(), Some(InsetShadowPreset::None));
        assert_eq!(md_dark.as_style_ref().inset_ring_width(), Some(0.0));
        assert_eq!(md_dark.as_style_ref().text_shadow(), Some(TextShadowPreset::None));
        assert_eq!(md_dark.as_style_ref().opacity(), Some(1.0));
        assert_eq!(md_dark.as_style_ref().mix_blend_mode(), Some(MixBlendMode::Normal));
        assert_eq!(md_dark.as_style_ref().bg_blend_mode(), Some(BgBlendMode::Normal));
        assert!(!md_dark.as_style_ref().cold_effects().unwrap().has_active_mask());
        assert_eq!(md_dark.as_style_ref().mask_arbitrary_image(), None);
        assert!(md_dark.to_inline_css().contains("mask-image: none"));

        // 5. IssStyle::mix() overrides clear arbitrary mask strings on mask-none and gradient switch
        let arb_masked = parse_classes("mask-[linear-gradient(to_right,black,transparent)]").unwrap();
        let cleared_mix = arb_masked.clone().mix(IssStyle::new().mask_none());
        assert_eq!(cleared_mix.as_style_ref().mask_arbitrary_image(), None);
        assert!(!cleared_mix.as_style_ref().cold_effects().unwrap().has_active_mask());
        let switched_mix = arb_masked.mix(IssStyle::new().mask_b_from_pct(50.0));
        assert_eq!(switched_mix.as_style_ref().mask_arbitrary_image(), None);
        assert!(switched_mix.as_style_ref().cold_effects().unwrap().has_active_mask());
    }

    #[test]
    fn parses_section9_filters_and_backdrop_filters_with_css_variants_and_builders() {
        // 1. Hard const memory budget for compact ColdFilters (<= 96 B) + zero impact on HotStyle/IssStyle
        const {
            assert!(core::mem::size_of::<ColdFilters>() <= 96);
            assert!(core::mem::size_of::<ColdEffects>() <= 128);
            assert!(core::mem::size_of::<ColdStorage>() == 16);
            assert!(core::mem::size_of::<HotStyle>() <= 128);
            assert!(core::mem::size_of::<IssStyle>() <= 192);
            assert!(core::mem::size_of::<StyleOp>() <= 16);
            assert!(core::mem::size_of::<StyleFlags>() == 12);
            assert!(StyleFlags::FREE_BITS >= 20);
        }

        // 2. Simple widget without filters keeps FeatureFlags::NONE and ColdFilters unallocated
        let plain = parse_classes("p-4 bg-zinc-900 rounded-xl").unwrap();
        assert_eq!(plain.hot.features, FeatureFlags::NONE);
        assert!(plain.as_style_ref().cold_filters().is_none());

        // 3. All 10 Element Filters (#120..#129): scale, dynamic numeric stops, arbitrary, colored drop-shadow
        let elem = parse_classes(
            "blur-md brightness-110 contrast-125 grayscale-50 -hue-rotate-60 invert-25 \
             saturate-150 sepia-50 drop-shadow-lg drop-shadow-sky-500/60",
        )
        .unwrap();
        assert!(elem.hot.features.contains(FeatureFlags::HAS_FILTERS));
        assert!(elem.as_style_ref().text_strings().is_none());
        let typed_elem = IssStyle::new()
            .blur_md()
            .brightness(110)
            .contrast(125)
            .grayscale_pct(50.0)
            .hue_rotate(-60.0)
            .invert_pct(25.0)
            .saturate(150)
            .sepia_pct(50.0)
            .drop_shadow_lg()
            .drop_shadow_color(palette::SKY_500.with_opacity(0.60));
        assert_eq!(elem, typed_elem);
        let elem_css = elem.to_inline_css();
        assert!(
            elem_css.contains("filter: blur(12px) brightness(110%) contrast(125%) grayscale(50%) hue-rotate(-60deg) invert(25%) saturate(150%) sepia(50%) drop-shadow(0px 4px 4px "),
            "unexpected element filter CSS: {elem_css}"
        );

        // Verify v4 blur scale exact px values
        for (cls, expected) in [
            ("blur-xs", 4.0),
            ("blur-sm", 8.0),
            ("blur-md", 12.0),
            ("blur-lg", 16.0),
            ("blur-xl", 24.0),
            ("blur-2xl", 40.0),
            ("blur-3xl", 64.0),
            ("blur-[5px]", 5.0),
        ] {
            let s = parse_classes(cls).unwrap();
            assert_eq!(s.as_style_ref().filter_blur(), Some(expected), "class {cls}");
        }

        // Verify bare keywords (grayscale, invert, sepia = 100%) and arbitrary values
        let bare = parse_classes("grayscale invert sepia brightness-[1.75] contrast-[80%] hue-rotate-[0.5turn]").unwrap();
        assert_eq!(bare.as_style_ref().filter_grayscale(), Some(1.0));
        assert_eq!(bare.as_style_ref().filter_invert(), Some(1.0));
        assert_eq!(bare.as_style_ref().filter_sepia(), Some(1.0));
        assert_eq!(bare.as_style_ref().filter_brightness(), Some(1.75));
        assert_eq!(bare.as_style_ref().filter_contrast(), Some(0.8));
        assert_eq!(bare.as_style_ref().filter_hue_rotate(), Some(180.0));

        // Verify drop-shadow keywords & arbitrary
        let ds_kw = parse_classes("drop-shadow-md drop-shadow-current drop-shadow-initial drop-shadow-inherit drop-shadow-transparent").unwrap();
        assert_eq!(ds_kw.as_style_ref().filter_drop_shadow(), Some(DropShadowPreset::Md));
        assert_eq!(ds_kw.as_style_ref().filter_drop_shadow_color(), Some(ShadowColor::Color(IssColor::TRANSPARENT)));
        let ds_arb = parse_classes("drop-shadow-[0_10px_8px_rgba(14,165,233,0.5)]").unwrap();
        assert_eq!(ds_arb.as_style_ref().filter_drop_shadow(), Some(DropShadowPreset::Custom));
        assert!(ds_arb.to_inline_css().contains("drop-shadow(0px 10px 8px rgba(14, 165, 233,"));

        // Verify arbitrary `filter-[...]` structured parsing and raw fallback
        let arb_struct = parse_classes("filter-[blur(6px)_brightness(120%)_saturate(1.5)]").unwrap();
        assert_eq!(arb_struct.as_style_ref().filter_blur(), Some(6.0));
        assert_eq!(arb_struct.as_style_ref().filter_brightness(), Some(1.2));
        assert_eq!(arb_struct.as_style_ref().filter_saturate(), Some(1.5));
        let arb_url = parse_classes("filter-[url(#custom-glow)]").unwrap();
        assert_eq!(arb_url.as_style_ref().filter_arbitrary(), Some("url(#custom-glow)"));
        assert!(arb_url.to_inline_css().contains("filter: url(#custom-glow)"));

        // 4. All 10 Backdrop Filters (#130..#139)
        let bd = parse_classes(
            "backdrop-blur-md backdrop-brightness-125 backdrop-contrast-110 backdrop-grayscale \
             -backdrop-hue-rotate-45 backdrop-invert-50 backdrop-opacity-75 backdrop-saturate-150 backdrop-sepia-50",
        )
        .unwrap();
        assert!(bd.hot.features.contains(FeatureFlags::HAS_FILTERS));
        let typed_bd = IssStyle::new()
            .backdrop_blur_md()
            .backdrop_brightness(125)
            .backdrop_contrast(110)
            .backdrop_grayscale()
            .backdrop_hue_rotate(-45.0)
            .backdrop_invert_pct(50.0)
            .backdrop_opacity(75)
            .backdrop_saturate(150)
            .backdrop_sepia_pct(50.0);
        assert_eq!(bd, typed_bd);
        let bd_css = bd.to_inline_css();
        assert!(
            bd_css.contains("backdrop-filter: blur(12px) brightness(125%) contrast(110%) grayscale(100%) hue-rotate(-45deg) invert(50%) opacity(75%) saturate(150%) sepia(50%)"),
            "unexpected backdrop-filter CSS: {bd_css}"
        );

        // 5. Responsive/dark resets (`dark:filter-none`, `dark:backdrop-filter-none`, `md:blur-none`, `dark:grayscale-0`)
        let resets = parse_classes(
            "blur-md grayscale brightness-125 backdrop-blur-lg backdrop-saturate-150 \
             md:blur-none dark:grayscale-0 dark:filter-none dark:backdrop-filter-none hover:brightness-150",
        )
        .unwrap();
        let base_r = resets.resolve(400.0, false);
        assert_eq!(base_r.as_style_ref().filter_blur(), Some(12.0));
        assert_eq!(base_r.as_style_ref().filter_grayscale(), Some(1.0));
        assert_eq!(base_r.as_style_ref().backdrop_blur(), Some(16.0));
        assert!(base_r.hot.features.contains(FeatureFlags::HAS_FILTERS));

        let md_light = resets.resolve(800.0, false);
        assert_eq!(md_light.as_style_ref().filter_blur(), None);
        assert_eq!(md_light.as_style_ref().filter_grayscale(), Some(1.0));

        let dark_r = resets.resolve(800.0, true);
        assert!(dark_r.as_style_ref().filter_none());
        assert!(dark_r.as_style_ref().backdrop_filter_none());
        assert!(!dark_r.hot.features.contains(FeatureFlags::HAS_FILTERS));
        let dark_css = dark_r.to_inline_css();
        assert!(dark_css.contains("filter: none"));
        assert!(dark_css.contains("backdrop-filter: none"));
    }

    #[test]
    fn milestone11_opt_discrepancies_resets_reapply_mix_and_cold_text_strings() {
        // 1. Verify exact Tailwind v4 drop-shadow scale presets & alpha/color overrides
        assert_eq!(DropShadowPreset::Xs.layer(), Some((0.0, 1.0, 1.0, 0.05)));
        assert_eq!(DropShadowPreset::Sm.layer(), Some((0.0, 1.0, 2.0, 0.15)));
        assert_eq!(DropShadowPreset::Md.layer(), Some((0.0, 3.0, 3.0, 0.12)));
        assert_eq!(DropShadowPreset::Lg.layer(), Some((0.0, 4.0, 4.0, 0.15)));
        assert_eq!(DropShadowPreset::Xl.layer(), Some((0.0, 9.0, 7.0, 0.10)));
        assert_eq!(DropShadowPreset::TwoXl.layer(), Some((0.0, 25.0, 25.0, 0.15)));

        // Switching drop-shadow preset in a variant clears stale `/<alpha>` modifier
        let ds_alpha = parse_classes("drop-shadow-md/50 dark:drop-shadow-lg").unwrap();
        assert_eq!(ds_alpha.resolve(800.0, false).as_style_ref().filter_drop_shadow_alpha(), Some(0.5));
        let ds_dark = ds_alpha.resolve(800.0, true);
        assert_eq!(ds_dark.as_style_ref().filter_drop_shadow(), Some(DropShadowPreset::Lg));
        assert_eq!(ds_dark.as_style_ref().filter_drop_shadow_alpha(), None);

        // Arbitrary `[color:...]/<alpha>` + negative turn/rad/grad + decimal/percentage factors
        let arb = parse_classes(
            "drop-shadow-md drop-shadow-[color:#0ea5e9]/60 -hue-rotate-[0.25turn] \
             brightness-[1.15] contrast-[0.8] backdrop-opacity-[0.65] -backdrop-hue-rotate-[100grad]",
        )
        .unwrap();
        assert_eq!(arb.as_style_ref().filter_hue_rotate(), Some(-90.0));
        assert!((arb.as_style_ref().filter_brightness().unwrap() - 1.15).abs() < 1e-3);
        assert!((arb.as_style_ref().filter_contrast().unwrap() - 0.8).abs() < 1e-3);
        assert!((arb.as_style_ref().backdrop_opacity().unwrap() - 0.65).abs() < 1e-3);
        assert_eq!(arb.as_style_ref().backdrop_hue_rotate(), Some(-90.0));
        assert_eq!(
            arb.as_style_ref().filter_drop_shadow_color(),
            Some(ShadowColor::Color(IssColor::hex(0x0ea5e9).with_opacity(0.6)))
        );

        // 2. Re-applying a filter AFTER `filter-none` / `backdrop-filter-none` in variants & `mix()`
        let reapply = parse_classes(
            "filter-none backdrop-filter-none dark:blur-sm dark:backdrop-blur-md md:dark:drop-shadow-lg",
        )
        .unwrap();
        let base_none = reapply.resolve(400.0, false);
        assert!(base_none.as_style_ref().filter_none());
        assert!(base_none.as_style_ref().backdrop_filter_none());
        assert!(!base_none.hot.features.contains(FeatureFlags::HAS_FILTERS));

        let sm_dark = reapply.resolve(400.0, true);
        assert!(!sm_dark.as_style_ref().filter_none());
        assert_eq!(sm_dark.as_style_ref().filter_blur(), Some(8.0));
        assert!(!sm_dark.as_style_ref().backdrop_filter_none());
        assert_eq!(sm_dark.as_style_ref().backdrop_blur(), Some(12.0));
        assert!(sm_dark.hot.features.contains(FeatureFlags::HAS_FILTERS));

        let md_dark = reapply.resolve(800.0, true);
        assert_eq!(md_dark.as_style_ref().filter_blur(), Some(8.0));
        assert_eq!(md_dark.as_style_ref().filter_drop_shadow(), Some(DropShadowPreset::Lg));

        // 3. `filter-[...]` in a variant REPLACES prior individual filters (CSS shorthand semantics)
        let replace_arb = parse_classes("blur-sm brightness-150 dark:filter-[contrast(125%)]").unwrap();
        let rep_dark = replace_arb.resolve(800.0, true);
        assert_eq!(rep_dark.as_style_ref().filter_blur(), None);
        assert_eq!(rep_dark.as_style_ref().filter_brightness(), None);
        assert_eq!(rep_dark.as_style_ref().filter_contrast(), Some(1.25));
        assert!(rep_dark.to_inline_css().contains("filter: contrast(125%)"));

        // 4. `IssStyle::mix()` reset + re-apply + typed builder parity
        let base = parse_classes("blur-md brightness-125 drop-shadow-md drop-shadow-sky-500/60 backdrop-blur-sm backdrop-saturate-150").unwrap();
        let cleared = base.clone().mix(IssStyle::new().filter_none().backdrop_filter_none());
        assert!(cleared.as_style_ref().filter_none());
        assert!(cleared.as_style_ref().backdrop_filter_none());
        assert_eq!(cleared.as_style_ref().filter_blur(), None);
        assert_eq!(cleared.as_style_ref().filter_drop_shadow(), None);
        assert_eq!(cleared.as_style_ref().backdrop_blur(), None);

        let reapplied = cleared.mix(IssStyle::new().blur_xs().backdrop_blur_lg().backdrop_opacity(80));
        assert!(!reapplied.as_style_ref().filter_none());
        assert_eq!(reapplied.as_style_ref().filter_blur(), Some(4.0));
        assert!(!reapplied.as_style_ref().backdrop_filter_none());
        assert_eq!(reapplied.as_style_ref().backdrop_blur(), Some(16.0));
        assert_eq!(reapplied.as_style_ref().backdrop_opacity(), Some(0.8));

        // Typed VariantBuilder parity for resets & re-apply
        let typed_v = IssStyle::new()
            .filter_none()
            .backdrop_filter_none()
            .dark(|d| d.blur_sm().backdrop_blur_md())
            .variant(VariantKey::MD.union(VariantKey::DARK), |md| md.drop_shadow_lg());
        assert_eq!(reapply, typed_v);

        // 5. Identity filters take 0-work fast skip (`HAS_FILTERS` stays false!)
        let ident = parse_classes(
            "blur-0 brightness-100 contrast-100 grayscale-0 hue-rotate-0 invert-0 saturate-100 sepia-0 \
             backdrop-blur-0 backdrop-brightness-100 backdrop-contrast-100 backdrop-grayscale-0 \
             backdrop-hue-rotate-0 backdrop-invert-0 backdrop-opacity-100 backdrop-saturate-100 backdrop-sepia-0",
        )
        .unwrap();
        assert!(!ident.hot.features.contains(FeatureFlags::HAS_FILTERS));

        // 6. Compact `ColdTextStrings` (<= 160 B, actual 24 B) supports > 96-byte strings with zero truncation
        let long_url = "url(#very-long-svg-filter-identifier-exceeding-the-old-96-byte-inline-buffer-cap-for-milestone11-opt-verification)";
        assert!(long_url.len() > 96);
        let long_s = parse_classes(&format!("filter-[{long_url}]")).unwrap();
        assert_eq!(long_s.as_style_ref().filter_arbitrary(), Some(long_url));
        assert!(core::mem::size_of::<ColdTextStrings>() <= 160);
    }

    #[test]
    fn parses_m12_tables_and_transforms_with_typed_css_and_variant_resets() {
        // Section 10: Tables (#140..#143)
        let tbl = parse_classes(
            "table-fixed border-separate border-spacing-x-3 border-spacing-y-1 caption-bottom",
        )
        .unwrap();
        let typed_tbl = IssStyle::new()
            .table_fixed()
            .border_separate()
            .border_spacing_x(3)
            .border_spacing_y(1)
            .caption_bottom();
        assert_eq!(tbl, typed_tbl);
        let tcss = tbl.to_inline_css();
        assert!(tcss.contains("table-layout: fixed"), "{tcss}");
        assert!(tcss.contains("border-collapse: separate"), "{tcss}");
        assert!(tcss.contains("border-spacing: 12px 4px"), "{tcss}");
        assert!(tcss.contains("caption-side: bottom"), "{tcss}");
        // Table-only utilities stay off the HAS_TRANSFORMS path
        assert!(!tbl.hot.features.contains(FeatureFlags::HAS_TRANSFORMS));

        let tbl_col = parse_classes("table-auto border-collapse border-spacing-[6px] caption-top").unwrap();
        assert_eq!(tbl_col.get_table_layout(), Some(TableLayout::Auto));
        assert_eq!(tbl_col.get_border_collapse(), Some(BorderCollapse::Collapse));
        assert_eq!(tbl_col.get_border_spacing_x(), Some(6.0));
        assert_eq!(tbl_col.get_border_spacing_y(), Some(6.0));
        assert_eq!(tbl_col.get_caption_side(), Some(CaptionSide::Top));

        // Section 12: 2D & 3D Transforms + Zoom (#150..#160)
        let tr2d = parse_classes(
            "translate-x-4 -translate-y-2 rotate-12 scale-110 skew-x-6 -skew-y-3 origin-top-left",
        )
        .unwrap();
        let typed_tr2d = IssStyle::new()
            .translate_x(4)
            .translate_y(-2)
            .rotate(12)
            .scale(110)
            .skew_x(6)
            .skew_y(-3)
            .origin_top_left();
        assert_eq!(tr2d, typed_tr2d);
        assert!(tr2d.hot.features.contains(FeatureFlags::HAS_TRANSFORMS));
        let css2d = tr2d.to_inline_css();
        assert!(css2d.contains("translate: 16px -8px"), "{css2d}");
        assert!(css2d.contains("rotate: 12deg"), "{css2d}");
        assert!(css2d.contains("scale: 110% 110%"), "{css2d}");
        assert!(css2d.contains("transform: skewX(6deg) skewY(-3deg)"), "{css2d}");
        assert!(css2d.contains("transform-origin: 0% 0%"), "{css2d}");

        // Fractions, 3D transforms, perspective, backface, zoom
        let tr3d = parse_classes(
            "perspective-near perspective-origin-top-left transform-3d backface-hidden \
             rotate-x-30 -rotate-y-45 rotate-z-15 translate-1/2 translate-z-8 scale-z-125 zoom-125",
        )
        .unwrap();
        let typed_tr3d = IssStyle::new()
            .perspective_near()
            .perspective_origin_top_left()
            .transform_3d()
            .backface_hidden()
            .rotate_x(30)
            .rotate_y(-45)
            .rotate_z(15)
            .translate_frac(1, 2)
            .translate_z(8)
            .scale_z(125)
            .zoom(125);
        assert_eq!(tr3d, typed_tr3d);
        let css3d = tr3d.to_inline_css();
        assert!(css3d.contains("perspective: 300px"), "{css3d}");
        assert!(css3d.contains("perspective-origin: 0% 0%"), "{css3d}");
        assert!(css3d.contains("transform-style: preserve-3d"), "{css3d}");
        assert!(css3d.contains("backface-visibility: hidden"), "{css3d}");
        assert!(css3d.contains("translate: 50% 50% 32px"), "{css3d}");
        assert!(css3d.contains("scale: 100% 100% 125%"), "{css3d}");
        assert!(css3d.contains("transform: rotateX(30deg) rotateY(-45deg) rotateZ(15deg)"), "{css3d}");
        assert!(css3d.contains("zoom: 125%"), "{css3d}");

        // Responsive + dark resets (`dark:rotate-none`, `md:scale-none`, `dark:translate-none`, `md:transform-none`, `dark:border-collapse`, `dark:zoom-normal`)
        let v = parse_classes(
            "border-separate translate-x-4 rotate-12 scale-110 skew-x-6 zoom-125 \
             dark:border-collapse dark:rotate-none dark:translate-none dark:zoom-normal \
             md:scale-none md:transform-none",
        )
        .unwrap();
        let resolved = v.resolve(800.0, true);
        assert_eq!(resolved.get_border_collapse(), Some(BorderCollapse::Collapse));
        assert!(resolved.as_style_ref().rotate_none());
        assert!(resolved.as_style_ref().scale_none());
        assert!(resolved.as_style_ref().translate_none());
        assert!(resolved.as_style_ref().transform_none());
        assert!(resolved.as_style_ref().zoom_normal());
        assert!(!resolved.hot.features.contains(FeatureFlags::HAS_TRANSFORMS));

        // Arbitrary values + mix()
        let arb = parse_classes("perspective-[750px] origin-[33%_75%] transform-[rotate(15deg)_scale(1.1)] zoom-[1.1]").unwrap();
        assert_eq!(arb.get_perspective(), Some(750.0));
        assert_eq!(arb.as_style_ref().transform_arbitrary(), Some("rotate(15deg) scale(1.1)"));
        assert!((arb.get_zoom().unwrap() - 1.1).abs() < 0.002);
        let mixed = arb.mix(IssStyle::new().transform_none().zoom_normal());
        assert!(mixed.as_style_ref().transform_none());
        assert_eq!(mixed.as_style_ref().transform_arbitrary(), None);
        assert!(mixed.as_style_ref().zoom_normal());
    }

    #[test]
    fn milestone12_opt_discrepancies_resets_reapply_mix_and_budgets() {
        // 1. Tightened ColdTransforms single-cache-line memory budget (64 B == 64 B)
        const {
            assert!(core::mem::size_of::<ColdTransforms>() == 64);
            assert!(core::mem::size_of::<TwStyle>() == 8);
            assert!(core::mem::size_of::<OptF32>() == 4);
            assert!(core::mem::size_of::<StyleFlags>() == 12);
            assert!(StyleFlags::FREE_BITS >= 20);
            assert!(core::mem::size_of::<FeatureFlags>() == 4);
            assert!(core::mem::size_of::<IssLength>() == 8);
            assert!(core::mem::size_of::<StyleOp>() <= 16);
            assert!(core::mem::size_of::<HotStyle>() <= 128);
            assert!(core::mem::size_of::<IssStyle>() <= 192);
            assert!(core::mem::size_of::<ColdTextStrings>() <= 160);
        }

        // 2. Combining independent `rotate-12` + `transform: rotateX(30deg)` (`rotate-x-30`)
        let combo = parse_classes("rotate-12 rotate-x-30 -scale-x-100 backface-hidden").unwrap();
        let combo_typed = IssStyle::new()
            .rotate(12)
            .rotate_x(30)
            .scale_x(-100)
            .backface_hidden();
        assert_eq!(combo, combo_typed);
        let combo_css = combo.to_inline_css();
        assert!(combo_css.contains("rotate: 12deg"), "{combo_css}");
        assert!(combo_css.contains("transform: rotateX(30deg)"), "{combo_css}");
        assert!(combo_css.contains("scale: -100% 100%"), "{combo_css}");
        assert!(combo_css.contains("backface-visibility: hidden"), "{combo_css}");

        // 3. Negative scales (`-scale-x-100`, `-scale-y-100`, `-scale-100`)
        let neg_sc = parse_classes("-scale-100").unwrap();
        assert_eq!(neg_sc.get_scale_x(), Some(-1.0));
        assert_eq!(neg_sc.get_scale_y(), Some(-1.0));
        assert!(neg_sc.to_inline_css().contains("scale: -100% -100%"));
        let neg_sy = parse_classes("-scale-y-100").unwrap();
        assert_eq!(neg_sy.get_scale_x(), None);
        assert_eq!(neg_sy.get_scale_y(), Some(-1.0));
        assert!(neg_sy.to_inline_css().contains("scale: 100% -100%"));

        // 4. Arbitrary angle units (deg, rad, grad, turn) + negative + malformed rejection
        let ang = parse_classes(
            "-rotate-[0.25turn] -skew-x-[10grad] rotate-y-[1.5707963rad] skew-y-[15deg]",
        )
        .unwrap();
        assert!((ang.get_rotate().unwrap() + 90.0).abs() < 0.1);
        assert!((ang.get_skew_x().unwrap() + 9.0).abs() < 0.1);
        assert!((ang.get_rotate_y().unwrap() - 90.0).abs() < 0.2);
        assert!((ang.get_skew_y().unwrap() - 15.0).abs() < 0.1);
        assert!(parse_classes("rotate--12").is_err(), "double-negative bare angle must error");
        assert!(parse_classes("skew-x--6").is_err(), "double-negative bare skew must error");

        // 5. Origin 2-value and 3-value arbitrary values + Z-reset on 2D override
        let orig3d = parse_classes("origin-[10px_20px_5px] perspective-origin-[25%_50%]").unwrap();
        assert_eq!(orig3d.as_style_ref().origin_x(), Some(BgCoord::Px(10.0)));
        assert_eq!(orig3d.as_style_ref().origin_y(), Some(BgCoord::Px(20.0)));
        assert_eq!(orig3d.as_style_ref().origin_z(), Some(5.0));
        assert_eq!(orig3d.as_style_ref().perspective_origin_x(), Some(BgCoord::Percent(25.0)));
        assert_eq!(orig3d.as_style_ref().perspective_origin_y(), Some(BgCoord::Percent(50.0)));
        assert!(orig3d.to_inline_css().contains("transform-origin: 10px 20px 5px"));
        assert!(orig3d.to_inline_css().contains("perspective-origin: 25% 50%"));

        let orig_override = parse_classes("origin-[10px_20px_5px] md:origin-[33%_75%] dark:origin-center").unwrap();
        let orig_md = orig_override.resolve(800.0, false);
        assert_eq!(orig_md.as_style_ref().origin_x(), Some(BgCoord::Percent(33.0)));
        assert_eq!(orig_md.as_style_ref().origin_y(), Some(BgCoord::Percent(75.0)));
        assert_eq!(orig_md.as_style_ref().origin_z(), None, "2-value origin must clear prior Z");
        let orig_dark = orig_override.resolve(800.0, true);
        assert_eq!(orig_dark.as_style_ref().origin_x(), Some(BgCoord::Percent(50.0)));
        assert_eq!(orig_dark.as_style_ref().origin_z(), None, "preset origin must clear prior Z");
        let orig_mixed = orig3d.mix(IssStyle::new().origin(BgCoord::Percent(33.0), BgCoord::Percent(75.0)));
        assert_eq!(orig_mixed.as_style_ref().origin_z(), None, "mix 2D origin must clear prior Z");

        // 6. Tailwind v4.3 zoom utilities
        let z_pct = parse_classes("zoom-[150%]").unwrap();
        assert!((z_pct.get_zoom().unwrap() - 1.5).abs() < 0.002);
        assert!(z_pct.to_inline_css().contains("zoom: 150%"));
        let z_num = parse_classes("zoom-[1.1]").unwrap();
        assert!((z_num.get_zoom().unwrap() - 1.1).abs() < 0.002);
        let z_norm = parse_classes("zoom-125 md:zoom-normal").unwrap().resolve(800.0, false);
        assert!(z_norm.as_style_ref().zoom_normal());
        assert_eq!(z_norm.get_zoom(), None);
        assert!(z_norm.to_inline_css().contains("zoom: normal"));

        // 7. Tables: border-spacing-x-0, border-spacing-y-0, border-spacing-[10px], dark:border-separate
        let tbl_sp = parse_classes("border-collapse border-spacing-[10px] border-spacing-x-0 dark:border-separate md:border-spacing-y-0").unwrap();
        let tbl_sp_md_dark = tbl_sp.resolve(800.0, true);
        assert_eq!(tbl_sp_md_dark.get_border_collapse(), Some(BorderCollapse::Separate));
        assert_eq!(tbl_sp_md_dark.get_border_spacing_x(), Some(0.0));
        assert_eq!(tbl_sp_md_dark.get_border_spacing_y(), Some(0.0));
        assert!(tbl_sp_md_dark.to_inline_css().contains("border-spacing: 0px 0px"));

        // 8. Resets AND re-applying after `*-none` across sm:/md:/dark:/md:dark: on BOTH parser & typed builders
        let reapply_tw = parse_classes(
            "rotate-none scale-none translate-none transform-none perspective-none zoom-normal \
             sm:rotate-12 sm:scale-x-75 md:translate-y-2 md:rotate-y-45 \
             dark:perspective-near dark:zoom-125 md:dark:rotate-none",
        )
        .unwrap();
        let reapply_typed = IssStyle::new()
            .rotate_none()
            .scale_none()
            .translate_none()
            .transform_none()
            .perspective_none()
            .zoom_normal()
            .sm(|s| s.rotate(12).scale_x(75))
            .md(|s| s.translate_y(2).rotate_y(45))
            .dark(|s| s.perspective_near().zoom(125))
            .variant(VariantKey::MD.union(VariantKey::DARK), |s| s.rotate_none());
        assert_eq!(reapply_tw, reapply_typed);

        let r_sm = reapply_tw.resolve(680.0, false);
        assert_eq!(r_sm.get_rotate(), Some(12.0));
        assert!(!r_sm.as_style_ref().rotate_none());
        assert_eq!(r_sm.get_scale_x(), Some(0.75));
        assert!(!r_sm.as_style_ref().scale_none());
        assert!(r_sm.as_style_ref().translate_none());
        assert!(r_sm.as_style_ref().transform_none());

        let r_md_light = reapply_tw.resolve(800.0, false);
        assert_eq!(r_md_light.get_rotate(), Some(12.0));
        assert_eq!(r_md_light.get_translate_y(), Some(BgCoord::Px(8.0)));
        assert!(!r_md_light.as_style_ref().translate_none());
        assert_eq!(r_md_light.get_rotate_y(), Some(45.0));
        assert!(!r_md_light.as_style_ref().transform_none());

        let r_md_dark = reapply_tw.resolve(800.0, true);
        assert!(r_md_dark.as_style_ref().rotate_none());
        assert_eq!(r_md_dark.get_rotate(), None);
        assert_eq!(r_md_dark.get_perspective(), Some(300.0));
        assert!(!r_md_dark.as_style_ref().perspective_none());
        assert!((r_md_dark.get_zoom().unwrap() - 1.25).abs() < 0.002);
        assert!(!r_md_dark.as_style_ref().zoom_normal());

        // 9. `IssStyle::mix()` re-apply after `*-none` and arbitrary transform clearing
        let base_none = parse_classes("rotate-none scale-none translate-none perspective-none transform-none zoom-normal").unwrap();
        let mixed_active = base_none.mix(
            IssStyle::new()
                .rotate(15)
                .scale(110)
                .translate_x(3)
                .perspective_normal()
                .skew_x(12)
                .zoom(75),
        );
        assert_eq!(mixed_active.get_rotate(), Some(15.0));
        assert!(!mixed_active.as_style_ref().rotate_none());
        assert_eq!(mixed_active.get_scale_x(), Some(1.1));
        assert!(!mixed_active.as_style_ref().scale_none());
        assert_eq!(mixed_active.get_translate_x(), Some(BgCoord::Px(12.0)));
        assert!(!mixed_active.as_style_ref().translate_none());
        assert_eq!(mixed_active.get_perspective(), Some(500.0));
        assert!(!mixed_active.as_style_ref().perspective_none());
        assert_eq!(mixed_active.get_skew_x(), Some(12.0));
        assert!(!mixed_active.as_style_ref().transform_none());
        assert!((mixed_active.get_zoom().unwrap() - 0.75).abs() < 0.002);
        assert!(!mixed_active.as_style_ref().zoom_normal());
    }

    #[test]
    fn milestone13_transitions_animation_svg_and_accessibility_full_coverage() {
        // 1. Section 11 Transitions & Animation (#144..#149): parser == typed builders + CSS
        let tr = parse_classes(
            "transition-all transition-discrete duration-300 ease-in-out delay-150 animate-spin",
        )
        .unwrap();
        let tr_typed = IssStyle::new()
            .transition_all()
            .transition_discrete()
            .duration_300()
            .ease_in_out()
            .delay_150()
            .animate_spin();
        assert_eq!(tr, tr_typed);
        assert_eq!(tr.get_transition_property(), Some(TransitionProperty::All));
        assert_eq!(tr.get_transition_behavior(), Some(TransitionBehavior::Discrete));
        assert_eq!(tr.get_transition_duration_ms(), Some(300.0));
        assert_eq!(tr.get_transition_timing(), Some(TransitionTiming::InOut));
        assert_eq!(tr.get_transition_delay_ms(), Some(150.0));
        assert_eq!(tr.get_animation(), Some(AnimationPreset::Spin));
        let tr_css = tr.to_inline_css();
        assert!(tr_css.contains("transition-property: all"));
        assert!(tr_css.contains("transition-behavior: allow-discrete"));
        assert!(tr_css.contains("transition-duration: 300ms"));
        assert!(tr_css.contains("transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1)"));
        assert!(tr_css.contains("transition-delay: 150ms"));
        assert!(tr_css.contains("animation: spin 1s linear infinite"));

        // Dynamic ms, duration-initial, ease-initial, cubic-bezier, steps, arbitrary values
        let dyn_tr = parse_classes(
            "transition-[color,transform] duration-[0.45s] delay-[250ms] \
             ease-[cubic-bezier(0.95,0.05,0.795,0.035)] animate-[wiggle_1s_ease-in-out_infinite]",
        )
        .unwrap();
        let dyn_typed = IssStyle::new()
            .transition_property_custom("color,transform")
            .duration(450)
            .delay(250)
            .ease_cubic_bezier(0.95, 0.05, 0.795, 0.035)
            .animate_custom("wiggle 1s ease-in-out infinite");
        assert_eq!(dyn_tr, dyn_typed);
        let dyn_css = dyn_tr.to_inline_css();
        assert!(dyn_css.contains("transition-property: color,transform"));
        assert!(dyn_css.contains("transition-duration: 450ms"));
        assert!(dyn_css.contains("transition-delay: 250ms"));
        assert!(dyn_css.contains("cubic-bezier(0.95, 0.05, 0.795, 0.035)"));
        assert!(dyn_css.contains("animation: wiggle 1s ease-in-out infinite"));

        let steps = parse_classes("transition duration-400 ease-[steps(4,jump-start)]").unwrap();
        assert_eq!(steps.get_transition_steps(), Some((4, StepPosition::JumpStart)));
        assert!(steps.to_inline_css().contains("steps(4, jump-start)"));
        assert_eq!(
            steps,
            IssStyle::new()
                .transition()
                .duration(400)
                .ease_steps(4, StepPosition::JumpStart)
        );

        let initials = parse_classes("transition-colors duration-initial ease-initial").unwrap();
        assert!(initials.as_style_ref().transition_duration_initial());
        assert_eq!(initials.get_transition_timing(), Some(TransitionTiming::Initial));
        let init_css = initials.to_inline_css();
        assert!(init_css.contains("transition-duration: initial"));
        assert!(init_css.contains("transition-timing-function: initial"));

        // Default `transition` emits default 150ms & ease-in-out in CSS
        let def_tr = parse_classes("transition").unwrap();
        let def_css = def_tr.to_inline_css();
        assert!(def_css.contains("transition-duration: 150ms"));
        assert!(def_css.contains("transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1)"));
        assert!(def_css.contains("outline-color"));
        assert!(def_css.contains("translate, scale, rotate"));

        // All 4 built-in animation keyframes CSS
        assert!(parse_classes("animate-ping").unwrap().to_inline_css().contains("ping 1s cubic-bezier(0, 0, 0.2, 1) infinite"));
        assert!(parse_classes("animate-pulse").unwrap().to_inline_css().contains("pulse 2s cubic-bezier(0.4, 0, 0.6, 1) infinite"));
        assert!(parse_classes("animate-bounce").unwrap().to_inline_css().contains("bounce 1s infinite"));
        assert!(parse_classes("animate-none").unwrap().to_inline_css().contains("animation: none"));

        // 2. Section 14 SVG (#181..#183): fill, stroke, stroke-width
        let svg_s = parse_classes("fill-amber-400/70 stroke-emerald-500 stroke-[3px]").unwrap();
        let svg_typed = IssStyle::new()
            .fill(palette::AMBER_400.alpha(70))
            .stroke(palette::EMERALD_500)
            .stroke_width_px(3);
        assert_eq!(svg_s, svg_typed);
        let svg_css = svg_s.to_inline_css();
        assert!(svg_css.contains("fill: rgba("));
        assert!(svg_css.contains("stroke: #10b981"));
        assert!(svg_css.contains("stroke-width: 3px"));

        let svg_kw = parse_classes("fill-current stroke-none stroke-2").unwrap();
        assert_eq!(svg_kw.get_svg_fill(), Some(SvgPaint::Current));
        assert_eq!(svg_kw.get_svg_stroke(), Some(SvgPaint::None));
        assert_eq!(svg_kw.get_svg_stroke_width(), Some(2.0));
        let kw_css = svg_kw.to_inline_css();
        assert!(kw_css.contains("fill: currentColor"));
        assert!(kw_css.contains("stroke: none"));
        assert!(kw_css.contains("stroke-width: 2"));

        let svg_dyn = parse_classes("fill-[#123456] stroke-inherit stroke-4").unwrap();
        assert_eq!(svg_dyn.get_svg_fill(), Some(SvgPaint::Color(IssColor::hex(0x123456))));
        assert_eq!(svg_dyn.get_svg_stroke(), Some(SvgPaint::Inherit));
        assert_eq!(svg_dyn.get_svg_stroke_width(), Some(4.0));

        // 3. Section 15 Accessibility (#184 + sr-only / not-sr-only)
        let a11y = parse_classes("forced-color-adjust-none sr-only sm:not-sr-only dark:forced-color-adjust-auto").unwrap();
        let a11y_typed = IssStyle::new()
            .forced_color_adjust_none()
            .sr_only()
            .sm(|s| s.not_sr_only())
            .dark(|s| s.forced_color_adjust_auto());
        assert_eq!(a11y, a11y_typed);
        assert!(a11y.is_sr_only());
        assert!(a11y.hot.features.contains(FeatureFlags::HAS_VISIBILITY_OR_HIDDEN));
        let sr_css = a11y.to_inline_css();
        assert!(sr_css.contains("forced-color-adjust: none"));
        assert!(sr_css.contains("clip-path: inset(50%)"));
        assert!(sr_css.contains("margin: -1px"));

        let a11y_wide_dark = a11y.resolve(720.0, true);
        assert!(!a11y_wide_dark.is_sr_only());
        assert!(a11y_wide_dark.is_not_sr_only());
        assert_eq!(a11y_wide_dark.get_forced_color_adjust(), Some(ForcedColorAdjust::Auto));
        assert!(!a11y_wide_dark.hot.features.contains(FeatureFlags::HAS_VISIBILITY_OR_HIDDEN));
        let nsr_css = a11y_wide_dark.to_inline_css();
        assert!(nsr_css.contains("forced-color-adjust: auto"));
        assert!(nsr_css.contains("clip-path: none"));
        assert!(nsr_css.contains("position: static"));

        // 4. Variant resets & IssStyle::mix() parity
        let resets = parse_classes(
            "animate-spin transition-all duration-500 ease-in fill-sky-500 stroke-emerald-500 \
             dark:animate-none md:transition-none dark:fill-none dark:stroke-none md:duration-initial md:ease-initial",
        )
        .unwrap();
        let resolved = resets.resolve(800.0, true);
        assert_eq!(resolved.get_animation(), Some(AnimationPreset::None));
        assert_eq!(resolved.get_transition_property(), Some(TransitionProperty::None));
        assert_eq!(resolved.get_svg_fill(), Some(SvgPaint::None));
        assert_eq!(resolved.get_svg_stroke(), Some(SvgPaint::None));
        assert!(resolved.as_style_ref().transition_duration_initial());
        assert_eq!(resolved.get_transition_timing(), Some(TransitionTiming::Initial));
        assert!(!resolved.hot.features.contains(FeatureFlags::HAS_ANIMATION));

        let mixed = parse_classes("animate-bounce fill-sky-500 stroke-rose-500 sr-only")
            .unwrap()
            .mix(IssStyle::new().animate_none().fill_none().stroke_none().not_sr_only());
        assert_eq!(mixed.get_animation(), Some(AnimationPreset::None));
        assert_eq!(mixed.get_svg_fill(), Some(SvgPaint::None));
        assert_eq!(mixed.get_svg_stroke(), Some(SvgPaint::None));
        assert!(!mixed.is_sr_only());
        assert!(mixed.is_not_sr_only());

        // Malformed inputs rejected cleanly
        assert!(parse_classes("duration--100").is_err());
        assert!(parse_classes("duration-abc").is_err());
        assert!(parse_classes("delay-abc").is_err());
        assert!(parse_classes("fill-banana-500").is_err());
        assert!(parse_classes("stroke-banana-500").is_err());
    }

    #[test]
    fn milestone13_opt_defaults_variants_mix_and_custom_props() {
        // 1. Tailwind CSS v4 default 150ms duration + cubic-bezier(0.4, 0, 0.2, 1) implied by every active transition-*
        for cls in [
            "transition",
            "transition-all",
            "transition-colors",
            "transition-opacity",
            "transition-shadow",
            "transition-transform",
            "transition-[width,opacity]",
        ] {
            let css = parse_classes(cls).unwrap().to_inline_css();
            assert!(
                css.contains("transition-duration: 150ms"),
                "{cls} must imply default 150ms duration, got: {css}"
            );
            assert!(
                css.contains("transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1)"),
                "{cls} must imply default cubic-bezier(0.4, 0, 0.2, 1) timing, got: {css}"
            );
        }

        // `transition-none` must NOT emit default duration/timing; `duration-initial`/`ease-initial` must override defaults
        let t_none_css = parse_classes("transition-none").unwrap().to_inline_css();
        assert_eq!(t_none_css, "transition-property: none");

        let t_init_css = parse_classes("transition duration-initial ease-initial")
            .unwrap()
            .to_inline_css();
        assert!(t_init_css.contains("transition-duration: initial"));
        assert!(t_init_css.contains("transition-timing-function: initial"));
        assert!(!t_init_css.contains("150ms"));
        assert!(!t_init_css.contains("cubic-bezier(0.4, 0, 0.2, 1)"));

        // 2. Duration/delay edge cases: 0, fractional seconds, negative delay, steps()
        let timing_s = parse_classes(
            "duration-0 delay-0 duration-[0.25s] delay-[150ms] ease-[steps(4,jump-end)]",
        )
        .unwrap();
        assert_eq!(timing_s.get_transition_duration_ms(), Some(250.0));
        assert_eq!(timing_s.get_transition_delay_ms(), Some(150.0));
        assert_eq!(
            timing_s.get_transition_steps(),
            Some((4, StepPosition::JumpEnd))
        );
        let step_start = parse_classes("ease-[steps(4,start)]").unwrap();
        assert_eq!(
            step_start.get_transition_steps(),
            Some((4, StepPosition::JumpStart))
        );
        let step_end = parse_classes("ease-[steps(4,end)]").unwrap();
        assert_eq!(
            step_end.get_transition_steps(),
            Some((4, StepPosition::JumpEnd))
        );
        let neg_delay = parse_classes("delay-[-150ms]").unwrap();
        assert_eq!(neg_delay.get_transition_delay_ms(), Some(-150.0));

        // 3. Tailwind v4 CSS custom-property shorthands `(--my-var)`
        let vars_s = parse_classes(
            "transition-(--my-prop) duration-(--my-dur) ease-(--my-ease) delay-(--my-delay) animate-(--my-anim)",
        )
        .unwrap();
        let vars_css = vars_s.to_inline_css();
        assert!(vars_css.contains("transition-property: var(--my-prop)"));
        assert!(vars_css.contains("transition-duration: var(--my-dur)"));
        assert!(vars_css.contains("transition-timing-function: var(--my-ease)"));
        assert!(vars_css.contains("transition-delay: var(--my-delay)"));
        assert!(vars_css.contains("animation: var(--my-anim)"));

        // 4. Variant reset & re-apply matrix (`animate-none dark:animate-spin`, `sr-only dark:not-sr-only`, `md:stroke-2`)
        let reapply = parse_classes(
            "animate-none dark:animate-spin sr-only dark:not-sr-only fill-none dark:fill-current \
             stroke-none dark:stroke-current stroke-1 md:stroke-2",
        )
        .unwrap();
        let base_r = reapply.resolve(480.0, false);
        assert_eq!(base_r.get_animation(), Some(AnimationPreset::None));
        assert!(!base_r.hot.features.contains(FeatureFlags::HAS_ANIMATION));
        assert!(base_r.is_sr_only());
        assert_eq!(base_r.get_svg_fill(), Some(SvgPaint::None));
        assert_eq!(base_r.get_svg_stroke(), Some(SvgPaint::None));
        assert_eq!(base_r.get_svg_stroke_width(), Some(1.0));

        let md_dark = reapply.resolve(800.0, true);
        assert_eq!(md_dark.get_animation(), Some(AnimationPreset::Spin));
        assert!(md_dark.hot.features.contains(FeatureFlags::HAS_ANIMATION));
        assert!(!md_dark.is_sr_only());
        assert!(md_dark.is_not_sr_only());
        assert_eq!(md_dark.get_svg_fill(), Some(SvgPaint::Current));
        assert_eq!(md_dark.get_svg_stroke(), Some(SvgPaint::Current));
        assert_eq!(md_dark.get_svg_stroke_width(), Some(2.0));

        // 5. `mix()` clearing custom slots when overridden by concrete presets
        let custom_then_preset = parse_classes("duration-(--my-dur) ease-(--my-ease) animate-(--my-anim)")
            .unwrap()
            .mix(parse_classes("duration-300 ease-out animate-pulse").unwrap());
        assert_eq!(custom_then_preset.get_transition_duration_ms(), Some(300.0));
        assert_eq!(custom_then_preset.as_style_ref().transition_duration_custom(), None);
        assert_eq!(custom_then_preset.get_transition_timing(), Some(TransitionTiming::Out));
        assert_eq!(custom_then_preset.as_style_ref().transition_timing_custom(), None);
        assert_eq!(custom_then_preset.get_animation(), Some(AnimationPreset::Pulse));
        assert_eq!(custom_then_preset.as_style_ref().animation_custom(), None);
    }

    #[test]
    fn milestone14_opt_discrepancy_audit_and_compaction() {
        // 1. Compact ColdInteractivity memory budget (56 B -> 40 B via Q2 fixed-point scroll offsets)
        assert_eq!(core::mem::size_of::<ColdInteractivity>(), 40);
        assert!(core::mem::size_of::<ColdInteractivity>() <= 40);

        // 2. CSS Scrollbars Level 1 `scrollbar-color` valid single-side, inherit, auto, pair & reset semantics
        let thumb_only = parse_classes("scrollbar-thumb-sky-500").unwrap().to_inline_css();
        assert_eq!(thumb_only, "scrollbar-color: #0ea5e9 transparent");

        let track_only = parse_classes("scrollbar-track-zinc-800").unwrap().to_inline_css();
        assert_eq!(track_only, "scrollbar-color: currentColor #27272a");

        // `inherit` / `auto` must NEVER emit invalid 2-token `inherit transparent` or `auto <color>`!
        let thumb_inherit = parse_classes("scrollbar-thumb-inherit").unwrap().to_inline_css();
        assert_eq!(thumb_inherit, "scrollbar-color: inherit");

        let track_inherit = parse_classes("scrollbar-track-inherit").unwrap().to_inline_css();
        assert_eq!(track_inherit, "scrollbar-color: inherit");

        let color_auto = parse_classes("scrollbar-color-auto").unwrap().to_inline_css();
        assert_eq!(color_auto, "scrollbar-color: auto");

        let color_pair = parse_classes("scrollbar-color-[#0ea5e9_#18181b]")
            .unwrap()
            .to_inline_css();
        assert_eq!(color_pair, "scrollbar-color: #0ea5e9 #18181b");

        let sb_reset = parse_classes(
            "scrollbar-thumb-sky-500 scrollbar-track-zinc-800 dark:scrollbar-color-auto",
        )
        .unwrap();
        assert_eq!(
            sb_reset.resolve(800.0, false).to_inline_css(),
            "scrollbar-color: #0ea5e9 #27272a"
        );
        assert_eq!(
            sb_reset.resolve(800.0, true).to_inline_css(),
            "scrollbar-color: auto"
        );

        let sb_mixed = parse_classes("scrollbar-thumb-sky-500 scrollbar-track-zinc-800")
            .unwrap()
            .mix(parse_classes("scrollbar-color-auto").unwrap());
        assert_eq!(sb_mixed.to_inline_css(), "scrollbar-color: auto");

        // 3. CSS Scrollbar Gutter valid spec values (`both` -> `stable both-edges`, never bare `both-edges`)
        assert_eq!(
            parse_classes("scrollbar-gutter-auto").unwrap().to_inline_css(),
            "scrollbar-gutter: auto"
        );
        assert_eq!(
            parse_classes("scrollbar-gutter-stable").unwrap().to_inline_css(),
            "scrollbar-gutter: stable"
        );
        assert_eq!(
            parse_classes("scrollbar-gutter-both").unwrap().to_inline_css(),
            "scrollbar-gutter: stable both-edges"
        );

        // 4. CSS Scroll Snap Type default proximity, order independence & `snap-none` variant resets
        assert_eq!(
            parse_classes("snap-x").unwrap().to_inline_css(),
            "scroll-snap-type: x proximity"
        );
        assert_eq!(
            parse_classes("snap-y").unwrap().to_inline_css(),
            "scroll-snap-type: y proximity"
        );
        assert_eq!(
            parse_classes("snap-both").unwrap().to_inline_css(),
            "scroll-snap-type: both proximity"
        );
        assert_eq!(
            parse_classes("snap-mandatory snap-x").unwrap(),
            parse_classes("snap-x snap-mandatory").unwrap()
        );
        let snap_var = parse_classes("snap-x snap-mandatory md:snap-none").unwrap();
        assert_eq!(
            snap_var.resolve(480.0, false).to_inline_css(),
            "scroll-snap-type: x mandatory"
        );
        assert_eq!(
            snap_var.resolve(800.0, false).to_inline_css(),
            "scroll-snap-type: none"
        );
        let snap_reenable = parse_classes("snap-none md:snap-y").unwrap();
        assert_eq!(
            snap_reenable.resolve(800.0, false).to_inline_css(),
            "scroll-snap-type: y proximity"
        );

        // 5. Scroll Margin & Scroll Padding logical edges, negative, fractional Q2 precision & 0 resets
        let sm = parse_classes(
            "scroll-m-2.5 -scroll-mt-2 scroll-ms-3 scroll-me-4 scroll-mbs-[18.5px] scroll-mbe-0",
        )
        .unwrap();
        assert_eq!(sm.as_style_ref().scroll_margin(), [Some(18.5), Some(16.0), Some(0.0), Some(12.0)]);
        let sm_neg = parse_classes("-scroll-m-2.5 scroll-mx-0").unwrap();
        assert_eq!(
            sm_neg.as_style_ref().scroll_margin(),
            [Some(-10.0), Some(0.0), Some(-10.0), Some(0.0)]
        );
        let sp = parse_classes("scroll-p-1.5 scroll-ps-[12.25px] scroll-pe-0 scroll-pbs-2 scroll-pbe-3")
            .unwrap();
        assert_eq!(
            sp.as_style_ref().scroll_padding(),
            [Some(8.0), Some(0.0), Some(12.0), Some(12.25)]
        );

        // 6. All 36 named Tailwind v4 cursors + arbitrary URL + CSS custom property
        let all_cursors = [
            ("cursor-auto", "cursor: auto"),
            ("cursor-default", "cursor: default"),
            ("cursor-pointer", "cursor: pointer"),
            ("cursor-wait", "cursor: wait"),
            ("cursor-text", "cursor: text"),
            ("cursor-move", "cursor: move"),
            ("cursor-help", "cursor: help"),
            ("cursor-not-allowed", "cursor: not-allowed"),
            ("cursor-none", "cursor: none"),
            ("cursor-context-menu", "cursor: context-menu"),
            ("cursor-progress", "cursor: progress"),
            ("cursor-cell", "cursor: cell"),
            ("cursor-crosshair", "cursor: crosshair"),
            ("cursor-vertical-text", "cursor: vertical-text"),
            ("cursor-alias", "cursor: alias"),
            ("cursor-copy", "cursor: copy"),
            ("cursor-no-drop", "cursor: no-drop"),
            ("cursor-grab", "cursor: grab"),
            ("cursor-grabbing", "cursor: grabbing"),
            ("cursor-all-scroll", "cursor: all-scroll"),
            ("cursor-col-resize", "cursor: col-resize"),
            ("cursor-row-resize", "cursor: row-resize"),
            ("cursor-n-resize", "cursor: n-resize"),
            ("cursor-e-resize", "cursor: e-resize"),
            ("cursor-s-resize", "cursor: s-resize"),
            ("cursor-w-resize", "cursor: w-resize"),
            ("cursor-ne-resize", "cursor: ne-resize"),
            ("cursor-nw-resize", "cursor: nw-resize"),
            ("cursor-se-resize", "cursor: se-resize"),
            ("cursor-sw-resize", "cursor: sw-resize"),
            ("cursor-ew-resize", "cursor: ew-resize"),
            ("cursor-ns-resize", "cursor: ns-resize"),
            ("cursor-nesw-resize", "cursor: nesw-resize"),
            ("cursor-nwse-resize", "cursor: nwse-resize"),
            ("cursor-zoom-in", "cursor: zoom-in"),
            ("cursor-zoom-out", "cursor: zoom-out"),
        ];
        for (cls, css_expected) in all_cursors {
            let s = parse_classes(cls).unwrap();
            assert_eq!(s.to_inline_css(), css_expected, "cursor class {cls}");
        }
        assert_eq!(
            parse_classes("cursor-[url(hand.cur),_grab]").unwrap().to_inline_css(),
            "cursor: url(hand.cur), grab"
        );
        assert_eq!(
            parse_classes("cursor-(--my-cur)").unwrap().to_inline_css(),
            "cursor: var(--my-cur)"
        );

        // 7. Touch-action composable flags vs exclusive resets in base, variants & mix()
        let ta_comp = parse_classes("touch-pan-x touch-pan-y touch-pinch-zoom").unwrap();
        assert_eq!(
            ta_comp.to_inline_css(),
            "touch-action: pan-x pan-y pinch-zoom"
        );
        let ta_var = parse_classes("touch-none md:touch-pan-x dark:touch-manipulation").unwrap();
        assert_eq!(ta_var.resolve(480.0, false).to_inline_css(), "touch-action: none");
        assert_eq!(ta_var.resolve(800.0, false).to_inline_css(), "touch-action: pan-x");
        assert_eq!(
            ta_var.resolve(800.0, true).to_inline_css(),
            "touch-action: manipulation"
        );
        let ta_mix = parse_classes("touch-pan-x touch-pinch-zoom")
            .unwrap()
            .mix(parse_classes("touch-none").unwrap());
        assert_eq!(ta_mix.to_inline_css(), "touch-action: none");
        let ta_mix2 = parse_classes("touch-none")
            .unwrap()
            .mix(parse_classes("touch-pan-y").unwrap());
        assert_eq!(ta_mix2.to_inline_css(), "touch-action: pan-y");
    }

    #[test]
    fn milestone15_uniform_color_alpha_and_arbitrary_matrix() {
        // 1. Uniform `/alpha` (0..100, `/[0.37]`, `/[37%]`), arbitrary `#rgb`, `#rgba`, `#rrggbb`,
        //    `#rrggbbaa`, `rgb(...)`, `hsl(...)`, `oklch(...)`, `[color:...]`, `transparent`,
        //    `current`, `inherit` across all 22 color utilities.
        let alpha_37_u8 = (0.37_f32 * 255.0).round() as u8;
        let expected_sky_37 = palette::SKY_500.with_opacity(0.37);
        assert_eq!(expected_sky_37.a, alpha_37_u8);
        assert_eq!(
            parse_classes("bg-sky-500/[0.37]").unwrap().get_bg(),
            Some(expected_sky_37)
        );
        assert_eq!(
            parse_classes("bg-sky-500/[37%]").unwrap().get_bg(),
            Some(expected_sky_37)
        );
        assert_eq!(
            parse_classes("bg-[#0f88]").unwrap().get_bg(),
            Some(IssColor::rgba(0x00, 0xff, 0x88, 0x88))
        );
        assert_eq!(
            parse_classes("bg-[#141416cc]").unwrap().get_bg(),
            Some(IssColor::rgba(0x14, 0x14, 0x16, 0xcc))
        );
        assert_eq!(
            parse_classes("bg-[rgb(14_165_233_/_0.5)]").unwrap().get_bg(),
            Some(IssColor::rgba(14, 165, 233, 128))
        );
        assert_eq!(
            parse_classes("bg-[hsl(210_100%_50%_/_0.5)]").unwrap().get_bg(),
            Some(IssColor::rgba(0, 128, 255, 128))
        );
        // W3C CSS Color 4 oklch(0.623 0.214 259.815) ~ Tailwind blue-500 (#2b7fff / #3b82f6)
        let oklch_c = parse_classes("bg-[oklch(0.623_0.214_259.815)]")
            .unwrap()
            .get_bg()
            .unwrap();
        assert!(oklch_c.b > 220 && oklch_c.r < 90 && oklch_c.a == 255);
        let oklch_half = parse_classes("bg-[oklch(0.623_0.214_259.815)]/50")
            .unwrap()
            .get_bg()
            .unwrap();
        assert_eq!(oklch_half.a, 128);
        assert_eq!(
            parse_classes("text-[rgb(14_165_233_/_0.5)]").unwrap().get_text_color(),
            Some(IssColor::rgba(14, 165, 233, 128))
        );
        assert_eq!(
            parse_classes("bg-[color:#0ea5e9]/[37%]").unwrap().get_bg(),
            Some(IssColor::rgba(0x0e, 0xa5, 0xe9, alpha_37_u8))
        );

        let all_22_prefixes = [
            "bg",
            "text",
            "border",
            "border-t",
            "border-r",
            "border-b",
            "border-l",
            "border-x",
            "border-y",
            "border-s",
            "border-e",
            "divide",
            "ring",
            "inset-ring",
            "outline",
            "decoration",
            "from",
            "via",
            "to",
            "shadow",
            "inset-shadow",
            "text-shadow",
            "drop-shadow",
            "fill",
            "stroke",
            "accent",
            "caret",
            "scrollbar-thumb",
            "scrollbar-track",
        ];
        for p in all_22_prefixes {
            for suffix in [
                "sky-500/50",
                "sky-500/[0.37]",
                "sky-500/[37%]",
                "[#0af]",
                "[#0af8]",
                "[#0ea5e9]",
                "[#0ea5e980]",
                "[rgb(14_165_233_/_0.5)]",
                "[oklch(0.623_0.214_259.815)]",
                "[color:#0ea5e9]/50",
                "transparent",
                "current",
                "inherit",
            ] {
                let cls = format!("{p}-{suffix}");
                let parsed = parse_classes(&cls);
                assert!(parsed.is_ok(), "color matrix failed on '{cls}': {parsed:?}");
            }
        }

        // Verify per-side border current/inherit & gradient stop current/inherit CSS emission & typed parity.
        let bs_kw = parse_classes("border border-t-current border-b-inherit").unwrap();
        assert_eq!(
            bs_kw,
            IssStyle::new().border().border_t_current().border_b_inherit()
        );
        let bs_css = bs_kw.to_inline_css();
        assert!(bs_css.contains("border-top-color: currentColor"));
        assert!(bs_css.contains("border-bottom-color: inherit"));

        let grad_kw = parse_classes("bg-linear-to-r from-current via-inherit to-sky-500/[37%]").unwrap();
        assert_eq!(
            grad_kw,
            IssStyle::new()
                .bg_linear_to_r()
                .from_current()
                .via_inherit()
                .to_color(expected_sky_37)
        );
        let grad_css = grad_kw.to_inline_css();
        assert!(grad_css.contains("currentColor, inherit,"));
    }

    #[test]
    fn milestone15_important_modifier_v4_and_v3_precedence() {
        // Tailwind v4 trailing `!` and v3 leading `!` both override later non-important utilities.
        let s1 = parse_classes("bg-red-500! bg-blue-500").unwrap();
        assert_eq!(s1.get_bg(), Some(palette::RED_500));
        assert!(s1.variants.is_empty(), "standalone base important must stay 0-variant static");

        let s2 = parse_classes("!bg-red-500 bg-blue-500").unwrap();
        assert_eq!(s2.get_bg(), Some(palette::RED_500));
        assert_eq!(s1, s2);

        // Two important classes: later important wins.
        let s3 = parse_classes("bg-red-500! bg-emerald-500! bg-blue-500").unwrap();
        assert_eq!(s3.get_bg(), Some(palette::EMERALD_500));

        // Base `!important` beats non-important responsive/dark overrides.
        let s4 = parse_classes("p-4! md:p-8 dark:p-10").unwrap();
        let r4 = s4.resolve(1024.0, true);
        assert_eq!(r4.pad_top(), Some(16.0));
        assert!(r4.variants.is_empty());

        // Responsive `!important` beats larger non-important breakpoint; larger `!important` beats smaller `!important`.
        let s5 = parse_classes("p-2 md:p-4! lg:p-8").unwrap();
        assert_eq!(s5.resolve(480.0, false).pad_top(), Some(8.0));
        assert_eq!(s5.resolve(1200.0, false).pad_top(), Some(16.0));

        let s6 = parse_classes("p-2 md:!p-4 lg:p-8!").unwrap();
        assert_eq!(s6.resolve(800.0, false).pad_top(), Some(16.0));
        assert_eq!(s6.resolve(1200.0, false).pad_top(), Some(32.0));

        // Hover `!important` overrides non-important hover.
        let s7 = parse_classes("hover:bg-sky-500! hover:bg-zinc-800").unwrap();
        assert_eq!(s7.hover_state().bg, Some(palette::SKY_500));

        // Reject malformed double bangs.
        assert!(parse_classes("!!p-4").is_err());
        assert!(parse_classes("p-4!!").is_err());
        assert!(parse_classes("!p-4!").is_err());
        assert!(parse_classes("!").is_err());
    }

    #[test]
    fn milestone15_bracket_safe_calc_vars_and_negative_arbitrary() {
        // Bracket-safe calc() expressions for spacing, sizing, offsets, transforms.
        assert_eq!(parse_classes("p-[calc(1rem+4px)]").unwrap().pad_top(), Some(20.0));
        assert_eq!(parse_classes("w-[calc(100px+2rem)]").unwrap().width(), Some(IssLength::Px(132.0)));
        assert_eq!(parse_classes("w-[calc(50%+25%)]").unwrap().width(), Some(IssLength::Percent(75.0)));
        assert_eq!(parse_classes("-m-[calc(8px+4px)]").unwrap().margin_top(), Some(-12.0));
        assert_eq!(parse_classes("rotate-[calc(45deg*2)]").unwrap().get_rotate(), Some(90.0));
        assert_eq!(parse_classes("-rotate-[15deg]").unwrap().get_rotate(), Some(-15.0));

        // Negative arbitrary offsets including % and rem!
        assert_eq!(parse_classes("-m-[12px]").unwrap().margin_top(), Some(-12.0));
        assert_eq!(parse_classes("-top-[50%]").unwrap().pos_top(), Some(IssOffset::Fraction(-1, 2)));
        assert_eq!(parse_classes("-top-[1rem]").unwrap().pos_top(), Some(IssOffset::Px(-16.0)));
        assert_eq!(
            parse_classes("-translate-x-[50%]").unwrap().get_translate_x(),
            Some(BgCoord::Percent(-50.0))
        );

        // Colons inside brackets / parens do not split as variant prefixes.
        let colon_safe = parse_classes("md:bg-[color:#0ea5e9]/50 dark:bg-[url(https://example.com/a.png)]").unwrap();
        let resolved = colon_safe.resolve(800.0, true);
        assert_eq!(resolved.get_bg(), Some(IssColor::rgba(0x0e, 0xa5, 0xe9, 128)));
        assert_eq!(
            resolved.as_style_ref().bg_arbitrary_image(),
            Some("url(https://example.com/a.png)")
        );

        // CSS variable shorthand `(--my-var)` with variants.
        let var_s = parse_classes("dark:cursor-(--my-cur) md:accent-(--brand)").unwrap();
        let var_r = var_s.resolve(800.0, true);
        assert_eq!(var_r.as_style_ref().cursor_custom(), Some("var(--my-cur)"));
        assert_eq!(var_r.as_style_ref().accent_color_custom(), Some("var(--brand)"));
    }

    #[test]
    fn milestone15_cross_section_variant_stress_all_15_sections() {
        // Exercises all 15 Tailwind v4 sections across sm/md/lg/xl/2xl, dark, hover, focus,
        // focus-visible, active, disabled, and stacked combinations.
        let cls = "\
            p-2 sm:p-3 md:p-4 lg:p-5 xl:p-6 2xl:p-8 \
            grid-cols-1 md:grid-cols-2 2xl:grid-cols-4 \
            flex-col lg:flex-row \
            w-full xl:max-w-4xl \
            text-sm hover:underline focus:tracking-wide \
            bg-white dark:bg-zinc-950 sm:dark:hover:bg-sky-500 \
            border border-zinc-200 dark:border-zinc-800 hover:border-dashed \
            dark:focus-visible:outline-2 dark:focus-visible:outline-sky-400 \
            shadow-sm hover:shadow-lg \
            blur-none hover:blur-xs \
            table-auto md:table-fixed \
            transition duration-150 hover:duration-300 \
            scale-100 hover:scale-105 active:translate-y-0.5 \
            cursor-default hover:cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed \
            fill-zinc-400 hover:fill-sky-400 \
            sr-only md:not-sr-only";

        let s = parse_classes(cls).unwrap();

        // Breakpoints including 2xl (1536px)
        assert_eq!(s.resolve(480.0, false).pad_top(), Some(8.0));
        assert_eq!(s.resolve(640.0, false).pad_top(), Some(12.0));
        assert_eq!(s.resolve(768.0, false).pad_top(), Some(16.0));
        assert_eq!(s.resolve(1024.0, false).pad_top(), Some(20.0));
        assert_eq!(s.resolve(1280.0, false).pad_top(), Some(24.0));
        assert_eq!(s.resolve(1536.0, false).pad_top(), Some(32.0));
        assert_eq!(
            s.resolve(1536.0, false).grid_template_columns(),
            Some(GridTemplate::RepeatEqual(4))
        );

        // Stacked sm:dark:hover + hover across all sections via resolve_with_states
        let hovered = s.resolve_with_states(800.0, true, VariantKey::HOVER);
        assert_eq!(hovered.get_bg(), Some(palette::SKY_500));
        assert_eq!(hovered.get_decoration_line(), TextDecorationLine::UNDERLINE);
        assert_eq!(hovered.as_style_ref().border_style(), Some(BorderStyle::Dashed));
        assert_eq!(hovered.shadow(), Some(ShadowPreset::Lg));
        assert_eq!(hovered.as_style_ref().filter_blur(), Some(4.0));
        assert_eq!(hovered.get_scale_x(), Some(1.05));
        assert_eq!(hovered.get_transition_duration_ms(), Some(300.0));
        assert_eq!(hovered.get_cursor(), Some(Cursor::Pointer));
        assert_eq!(hovered.get_svg_fill(), Some(SvgPaint::Color(palette::SKY_400)));
        assert!(hovered.is_not_sr_only());

        // dark:focus-visible
        let fv_dark = s.resolve_with_states(800.0, true, VariantKey::FOCUS_VISIBLE);
        assert_eq!(fv_dark.as_style_ref().outline_width(), Some(2.0));
        assert_eq!(
            fv_dark.as_style_ref().outline_color(),
            Some(OutlineColor::Color(palette::SKY_400))
        );
        assert_eq!(
            s.resolve(800.0, true).focus_visible_state().outline_width,
            Some(2.0)
        );

        // active & disabled
        let act = s.resolve_with_states(800.0, false, VariantKey::ACTIVE);
        assert_eq!(act.get_translate_y(), Some(BgCoord::Px(2.0)));
        let dis = s.resolve_with_states(800.0, false, VariantKey::DISABLED);
        assert_eq!(dis.get_opacity(), Some(0.5));
        assert_eq!(dis.get_cursor(), Some(Cursor::NotAllowed));

        // Typed composable stacked variants match tw parser bit-identically!
        let stacked_parsed = parse_classes("sm:dark:hover:bg-sky-500 2xl:p-8 dark:focus-visible:outline-2").unwrap();
        let stacked_typed = IssStyle::new()
            .sm(|s| s.dark(|s| s.hover(|s| s.bg(palette::SKY_500))))
            .xxl(|s| s.p(8))
            .dark_focus_visible(|s| s.outline_2());
        assert_eq!(stacked_parsed, stacked_typed);

        // mix() preserves ColdGrid and variants
        let mixed = parse_classes("grid-cols-2 gap-4")
            .unwrap()
            .mix(parse_classes("grid-rows-3 2xl:grid-cols-4").unwrap());
        assert_eq!(mixed.grid_template_columns(), Some(GridTemplate::RepeatEqual(2)));
        assert_eq!(
            mixed.as_style_ref().grid_template_rows(),
            Some(GridTemplate::RepeatEqual(3))
        );
        assert_eq!(
            mixed.resolve(1536.0, false).grid_template_columns(),
            Some(GridTemplate::RepeatEqual(4))
        );
    }

    #[test]
    fn milestone15_helpful_parse_error_diagnostics_and_typo_suggestions() {
        let e1 = parse_classes("p-4 bg-blu-500").unwrap_err();
        assert_eq!(e1.token, "bg-blu-500");
        assert!(e1.diagnostic().contains("bg-blu-500"));
        assert!(e1.diagnostic().contains("bg-blue-500"), "got: {}", e1.diagnostic());

        let e2 = parse_classes("hovr:p-4").unwrap_err();
        assert_eq!(e2.token, "hovr:p-4");
        assert!(e2.diagnostic().contains("hover:p-4"), "got: {}", e2.diagnostic());

        let e3 = parse_classes("bg-opacity-50").unwrap_err();
        assert!(e3.diagnostic().contains("bg-<color>/50"), "got: {}", e3.diagnostic());

        let e4 = parse_classes("flex-cl").unwrap_err();
        assert!(e4.diagnostic().contains("flex-col"), "got: {}", e4.diagnostic());

        let e5 = parse_classes("unknown-cls").unwrap_err();
        assert_eq!(e5.token, "unknown-cls");
        assert!(e5.diagnostic().contains("unknown-cls"));
        assert!(e5.diagnostic().contains("hint:"), "got: {}", e5.diagnostic());
    }
}
