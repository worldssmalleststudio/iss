//! Typed builder methods for typography, tables, transforms, transitions, animations, SVG, a11y, and interactivity.

use std::sync::Arc;

use super::{
    apply_glass_preset_builder as apply_glass_preset_sink, bg_coord_to_len, bg_pos_preset_to_lens,
    Px, SpecBuilderSink, TwUnit, VariantBuilder,
};
use crate::color::IssColor;
use crate::schema::PropValue;
use crate::style::*;
use crate::values::{
    AnimationSpec, ColorExpr,
    ColorOrAuto, CompositorHint, ContentSpec, CursorSpec, DropShadowOp, EasingSpec, FilterChainSpec,
    FilterDecl, FontFamilyEntrySpec, GradientKind, GradientStopSpec, LengthExpr, LetterSpacingExpr,
    LineHeightExpr, LinearDirection, ListStyleTypeSpec, RadialSizeSpec, RingDecl,
    ScrollbarColorsSpec, TransformDecl, TransitionTargetSpec,
};

macro_rules! impl_typography_motion_builders {
    ($target:ty) => {
        impl $target {
            // Typography presets with paired default line-height (Tailwind CSS v4)
            #[inline] pub fn text_xs(mut self) -> Self { self.push_prop(PropValue::FontSize(LengthExpr::Px(12.0))); self.push_prop(PropValue::LineHeight(LineHeightExpr::Length(LengthExpr::Px(16.0)))); self }
            #[inline] pub fn text_sm(mut self) -> Self { self.push_prop(PropValue::FontSize(LengthExpr::Px(14.0))); self.push_prop(PropValue::LineHeight(LineHeightExpr::Length(LengthExpr::Px(20.0)))); self }
            #[inline] pub fn text_base(mut self) -> Self { self.push_prop(PropValue::FontSize(LengthExpr::Px(16.0))); self.push_prop(PropValue::LineHeight(LineHeightExpr::Length(LengthExpr::Px(24.0)))); self }
            #[inline] pub fn text_lg(mut self) -> Self { self.push_prop(PropValue::FontSize(LengthExpr::Px(18.0))); self.push_prop(PropValue::LineHeight(LineHeightExpr::Length(LengthExpr::Px(28.0)))); self }
            #[inline] pub fn text_xl(mut self) -> Self { self.push_prop(PropValue::FontSize(LengthExpr::Px(20.0))); self.push_prop(PropValue::LineHeight(LineHeightExpr::Length(LengthExpr::Px(28.0)))); self }
            #[inline] pub fn text_2xl(mut self) -> Self { self.push_prop(PropValue::FontSize(LengthExpr::Px(24.0))); self.push_prop(PropValue::LineHeight(LineHeightExpr::Length(LengthExpr::Px(32.0)))); self }
            #[inline] pub fn text_3xl(mut self) -> Self { self.push_prop(PropValue::FontSize(LengthExpr::Px(30.0))); self.push_prop(PropValue::LineHeight(LineHeightExpr::Length(LengthExpr::Px(36.0)))); self }
            #[inline] pub fn text_4xl(mut self) -> Self { self.push_prop(PropValue::FontSize(LengthExpr::Px(36.0))); self.push_prop(PropValue::LineHeight(LineHeightExpr::Length(LengthExpr::Px(40.0)))); self }
            #[inline] pub fn text_5xl(mut self) -> Self { self.push_prop(PropValue::FontSize(LengthExpr::Px(48.0))); self.push_prop(PropValue::LineHeight(LineHeightExpr::Relative(1.0))); self }
            #[inline] pub fn text_6xl(mut self) -> Self { self.push_prop(PropValue::FontSize(LengthExpr::Px(60.0))); self.push_prop(PropValue::LineHeight(LineHeightExpr::Relative(1.0))); self }
            #[inline] pub fn text_7xl(mut self) -> Self { self.push_prop(PropValue::FontSize(LengthExpr::Px(72.0))); self.push_prop(PropValue::LineHeight(LineHeightExpr::Relative(1.0))); self }
            #[inline] pub fn text_8xl(mut self) -> Self { self.push_prop(PropValue::FontSize(LengthExpr::Px(96.0))); self.push_prop(PropValue::LineHeight(LineHeightExpr::Relative(1.0))); self }
            #[inline] pub fn text_9xl(mut self) -> Self { self.push_prop(PropValue::FontSize(LengthExpr::Px(128.0))); self.push_prop(PropValue::LineHeight(LineHeightExpr::Relative(1.0))); self }

            prop_fns! {
                leading_none => PropValue::LineHeight(LineHeightExpr::Relative(1.0));
                leading_tight => PropValue::LineHeight(LineHeightExpr::Relative(1.25));
                leading_snug => PropValue::LineHeight(LineHeightExpr::Relative(1.375));
                leading_normal => PropValue::LineHeight(LineHeightExpr::Relative(1.5));
                leading_relaxed => PropValue::LineHeight(LineHeightExpr::Relative(1.625));
                leading_loose => PropValue::LineHeight(LineHeightExpr::Relative(2.0));
                font_thin => PropValue::FontWeight(FontWeight::Thin);
                font_extralight => PropValue::FontWeight(FontWeight::ExtraLight);
                font_light => PropValue::FontWeight(FontWeight::Light);
                font_normal => PropValue::FontWeight(FontWeight::Normal);
                font_medium => PropValue::FontWeight(FontWeight::Medium);
                font_semibold => PropValue::FontWeight(FontWeight::Semibold);
                font_bold => PropValue::FontWeight(FontWeight::Bold);
                font_extrabold => PropValue::FontWeight(FontWeight::ExtraBold);
                font_black => PropValue::FontWeight(FontWeight::Black);
                font_sans => PropValue::FontFamily(crate::values::FontFamilyStackSpec(Arc::from([FontFamilyEntrySpec::Sans])));
                font_serif => PropValue::FontFamily(crate::values::FontFamilyStackSpec(Arc::from([FontFamilyEntrySpec::Serif])));
                font_mono => PropValue::FontFamily(crate::values::FontFamilyStackSpec(Arc::from([FontFamilyEntrySpec::Mono])));
                antialiased => PropValue::FontSmoothing(Some(FontSmoothing::Antialiased));
                subpixel_antialiased => PropValue::FontSmoothing(Some(FontSmoothing::Subpixel));
                italic => PropValue::FontStyle(FontStyle::Italic);
                not_italic => PropValue::FontStyle(FontStyle::Normal);
                font_stretch_ultra_condensed => PropValue::FontStretch(FontStretch::UltraCondensed);
                font_stretch_extra_condensed => PropValue::FontStretch(FontStretch::ExtraCondensed);
                font_stretch_condensed => PropValue::FontStretch(FontStretch::Condensed);
                font_stretch_semi_condensed => PropValue::FontStretch(FontStretch::SemiCondensed);
                font_stretch_normal => PropValue::FontStretch(FontStretch::Normal);
                font_stretch_semi_expanded => PropValue::FontStretch(FontStretch::SemiExpanded);
                font_stretch_expanded => PropValue::FontStretch(FontStretch::Expanded);
                font_stretch_extra_expanded => PropValue::FontStretch(FontStretch::ExtraExpanded);
                font_stretch_ultra_expanded => PropValue::FontStretch(FontStretch::UltraExpanded);
                normal_nums => PropValue::FontVariantNumeric(FontVariantNumeric::NORMAL);
                ordinal => PropValue::FontVariantNumeric(FontVariantNumeric::ORDINAL);
                slashed_zero => PropValue::FontVariantNumeric(FontVariantNumeric::SLASHED_ZERO);
                lining_nums => PropValue::FontVariantNumeric(FontVariantNumeric::LINING_NUMS);
                oldstyle_nums => PropValue::FontVariantNumeric(FontVariantNumeric::OLDSTYLE_NUMS);
                proportional_nums => PropValue::FontVariantNumeric(FontVariantNumeric::PROPORTIONAL_NUMS);
                tabular_nums => PropValue::FontVariantNumeric(FontVariantNumeric::TABULAR_NUMS);
                diagonal_fractions => PropValue::FontVariantNumeric(FontVariantNumeric::DIAGONAL_FRACTIONS);
                stacked_fractions => PropValue::FontVariantNumeric(FontVariantNumeric::STACKED_FRACTIONS);
                tracking_tighter => PropValue::LetterSpacing(LetterSpacingExpr::Length(LengthExpr::Em(-0.05)));
                tracking_tight => PropValue::LetterSpacing(LetterSpacingExpr::Length(LengthExpr::Em(-0.025)));
                tracking_normal => PropValue::LetterSpacing(LetterSpacingExpr::Length(LengthExpr::Em(0.0)));
                tracking_wide => PropValue::LetterSpacing(LetterSpacingExpr::Length(LengthExpr::Em(0.025)));
                tracking_wider => PropValue::LetterSpacing(LetterSpacingExpr::Length(LengthExpr::Em(0.05)));
                tracking_widest => PropValue::LetterSpacing(LetterSpacingExpr::Length(LengthExpr::Em(0.1)));
                line_clamp_1 => PropValue::LineClamp(LineClamp::Lines(1));
                line_clamp_2 => PropValue::LineClamp(LineClamp::Lines(2));
                line_clamp_3 => PropValue::LineClamp(LineClamp::Lines(3));
                line_clamp_4 => PropValue::LineClamp(LineClamp::Lines(4));
                line_clamp_5 => PropValue::LineClamp(LineClamp::Lines(5));
                line_clamp_6 => PropValue::LineClamp(LineClamp::Lines(6));
                line_clamp_none => PropValue::LineClamp(LineClamp::None);
                list_none => PropValue::ListStyleType(ListStyleTypeSpec::None);
                list_disc => PropValue::ListStyleType(ListStyleTypeSpec::Disc);
                list_decimal => PropValue::ListStyleType(ListStyleTypeSpec::Decimal);
                list_inside => PropValue::ListStylePosition(ListStylePosition::Inside);
                list_outside => PropValue::ListStylePosition(ListStylePosition::Outside);
                list_image_none => PropValue::ListStyleImage(None);
                text_left => PropValue::TextAlign(TextAlign::Left);
                text_center => PropValue::TextAlign(TextAlign::Center);
                text_right => PropValue::TextAlign(TextAlign::Right);
                text_justify => PropValue::TextAlign(TextAlign::Justify);
                text_start => PropValue::TextAlign(TextAlign::Start);
                text_end => PropValue::TextAlign(TextAlign::End);
                text_inherit => PropValue::Color(ColorExpr::Inherit);
                text_current => PropValue::Color(ColorExpr::CurrentColor { alpha: None });
                text_transparent => PropValue::Color(ColorExpr::Solid(IssColor::TRANSPARENT));
                underline => PropValue::TextDecorationLine(TextDecorationLine::UNDERLINE);
                overline => PropValue::TextDecorationLine(TextDecorationLine::OVERLINE);
                line_through => PropValue::TextDecorationLine(TextDecorationLine::LINE_THROUGH);
                no_underline => PropValue::TextDecorationLine(TextDecorationLine::NONE);
                decoration_inherit => PropValue::TextDecorationColor(ColorExpr::Inherit);
                decoration_current => PropValue::TextDecorationColor(ColorExpr::CurrentColor { alpha: None });
                decoration_transparent => PropValue::TextDecorationColor(ColorExpr::Solid(IssColor::TRANSPARENT));
                decoration_solid => PropValue::TextDecorationStyle(TextDecorationStyle::Solid);
                decoration_double => PropValue::TextDecorationStyle(TextDecorationStyle::Double);
                decoration_dotted => PropValue::TextDecorationStyle(TextDecorationStyle::Dotted);
                decoration_dashed => PropValue::TextDecorationStyle(TextDecorationStyle::Dashed);
                decoration_wavy => PropValue::TextDecorationStyle(TextDecorationStyle::Wavy);
                decoration_auto => PropValue::TextDecorationThickness(TextDecorationThickness::Auto);
                decoration_from_font => PropValue::TextDecorationThickness(TextDecorationThickness::FromFont);
                decoration_0 => PropValue::TextDecorationThickness(TextDecorationThickness::Px(0.0));
                decoration_1 => PropValue::TextDecorationThickness(TextDecorationThickness::Px(1.0));
                decoration_2 => PropValue::TextDecorationThickness(TextDecorationThickness::Px(2.0));
                decoration_4 => PropValue::TextDecorationThickness(TextDecorationThickness::Px(4.0));
                decoration_8 => PropValue::TextDecorationThickness(TextDecorationThickness::Px(8.0));
                underline_offset_auto => PropValue::TextUnderlineOffset(TextUnderlineOffset::Auto);
                underline_offset_0 => PropValue::TextUnderlineOffset(TextUnderlineOffset::Px(0.0));
                underline_offset_1 => PropValue::TextUnderlineOffset(TextUnderlineOffset::Px(1.0));
                underline_offset_2 => PropValue::TextUnderlineOffset(TextUnderlineOffset::Px(2.0));
                underline_offset_4 => PropValue::TextUnderlineOffset(TextUnderlineOffset::Px(4.0));
                underline_offset_8 => PropValue::TextUnderlineOffset(TextUnderlineOffset::Px(8.0));
                uppercase => PropValue::TextTransform(TextTransform::Uppercase);
                lowercase => PropValue::TextTransform(TextTransform::Lowercase);
                capitalize => PropValue::TextTransform(TextTransform::Capitalize);
                normal_case => PropValue::TextTransform(TextTransform::None);
                text_ellipsis => PropValue::TextOverflow(TextOverflow::Ellipsis);
                text_clip => PropValue::TextOverflow(TextOverflow::Clip);
                text_wrap => PropValue::TextWrap(TextWrap::Wrap);
                text_nowrap => PropValue::TextWrap(TextWrap::Nowrap);
                text_balance => PropValue::TextWrap(TextWrap::Balance);
                text_pretty => PropValue::TextWrap(TextWrap::Pretty);
                tab_size_0 => PropValue::TabSize(0);
                tab_size_2 => PropValue::TabSize(2);
                tab_size_4 => PropValue::TabSize(4);
                tab_size_8 => PropValue::TabSize(8);
                align_baseline => PropValue::VerticalAlign(VerticalAlign::Baseline);
                align_top => PropValue::VerticalAlign(VerticalAlign::Top);
                align_middle => PropValue::VerticalAlign(VerticalAlign::Middle);
                align_bottom => PropValue::VerticalAlign(VerticalAlign::Bottom);
                align_text_top => PropValue::VerticalAlign(VerticalAlign::TextTop);
                align_text_bottom => PropValue::VerticalAlign(VerticalAlign::TextBottom);
                align_sub => PropValue::VerticalAlign(VerticalAlign::Sub);
                align_super => PropValue::VerticalAlign(VerticalAlign::Super);
                whitespace_normal => PropValue::WhiteSpace(WhiteSpace::Normal);
                whitespace_nowrap => PropValue::WhiteSpace(WhiteSpace::Nowrap);
                whitespace_pre => PropValue::WhiteSpace(WhiteSpace::Pre);
                whitespace_pre_line => PropValue::WhiteSpace(WhiteSpace::PreLine);
                whitespace_pre_wrap => PropValue::WhiteSpace(WhiteSpace::PreWrap);
                whitespace_break_spaces => PropValue::WhiteSpace(WhiteSpace::BreakSpaces);
                break_normal => PropValue::WordBreak(WordBreak::Normal);
                break_all => PropValue::WordBreak(WordBreak::All);
                break_keep => PropValue::WordBreak(WordBreak::Keep);
                wrap_normal => PropValue::OverflowWrap(OverflowWrap::Normal);
                wrap_break_word => PropValue::OverflowWrap(OverflowWrap::BreakWord);
                break_words => PropValue::OverflowWrap(OverflowWrap::BreakWord);
                wrap_anywhere => PropValue::OverflowWrap(OverflowWrap::Anywhere);
                hyphens_none => PropValue::Hyphens(Hyphens::None);
                hyphens_manual => PropValue::Hyphens(Hyphens::Manual);
                hyphens_auto => PropValue::Hyphens(Hyphens::Auto);
                content_none => PropValue::Content(ContentSpec::None);

                // Tables
                border_collapse => PropValue::BorderCollapse(BorderCollapse::Collapse);
                border_separate => PropValue::BorderCollapse(BorderCollapse::Separate);
                table_auto => PropValue::TableLayout(TableLayout::Auto);
                table_fixed => PropValue::TableLayout(TableLayout::Fixed);
                caption_top => PropValue::CaptionSide(CaptionSide::Top);
                caption_bottom => PropValue::CaptionSide(CaptionSide::Bottom);

                // Transforms & Zoom
                backface_visible => PropValue::BackfaceVisibility(BackfaceVisibility::Visible);
                backface_hidden => PropValue::BackfaceVisibility(BackfaceVisibility::Hidden);
                perspective_dramatic => PropValue::Perspective(Some(LengthExpr::Px(100.0)));
                perspective_near => PropValue::Perspective(Some(LengthExpr::Px(300.0)));
                perspective_normal => PropValue::Perspective(Some(LengthExpr::Px(500.0)));
                perspective_midrange => PropValue::Perspective(Some(LengthExpr::Px(800.0)));
                perspective_distant => PropValue::Perspective(Some(LengthExpr::Px(1200.0)));
                perspective_none => PropValue::Perspective(None);
                transform_none => PropValue::Transform(TransformDecl::None);
                transform_3d => PropValue::TransformStyle(TransformStyle::Preserve3d);
                transform_flat => PropValue::TransformStyle(TransformStyle::Flat);
                zoom_normal => PropValue::Zoom(1.0);
            }

            #[inline] pub fn rotate_none(mut self) -> Self { self.push_transform_slot(|s| s.rotate_resets_prior = true); self }
            #[inline] pub fn scale_none(mut self) -> Self { self.push_transform_slot(|s| s.scale_resets_prior = true); self }
            #[inline] pub fn translate_none(mut self) -> Self { self.push_transform_slot(|s| s.translate_resets_prior = true); self }
            #[inline] pub fn scale_3d(self) -> Self { self }
            #[inline] pub fn transform_gpu(self) -> Self { self }
            #[inline] pub fn transform_cpu(self) -> Self { self }
            #[inline] pub fn translate_3d(self) -> Self { self }

            #[inline] pub fn perspective_origin_center(self) -> Self { let (x, y) = bg_pos_preset_to_lens(BgPositionPreset::Center); self.perspective_origin_lens(x, y) }
            #[inline] pub fn perspective_origin_top(self) -> Self { let (x, y) = bg_pos_preset_to_lens(BgPositionPreset::Top); self.perspective_origin_lens(x, y) }
            #[inline] pub fn perspective_origin_top_right(self) -> Self { let (x, y) = bg_pos_preset_to_lens(BgPositionPreset::TopRight); self.perspective_origin_lens(x, y) }
            #[inline] pub fn perspective_origin_right(self) -> Self { let (x, y) = bg_pos_preset_to_lens(BgPositionPreset::Right); self.perspective_origin_lens(x, y) }
            #[inline] pub fn perspective_origin_bottom_right(self) -> Self { let (x, y) = bg_pos_preset_to_lens(BgPositionPreset::BottomRight); self.perspective_origin_lens(x, y) }
            #[inline] pub fn perspective_origin_bottom(self) -> Self { let (x, y) = bg_pos_preset_to_lens(BgPositionPreset::Bottom); self.perspective_origin_lens(x, y) }
            #[inline] pub fn perspective_origin_bottom_left(self) -> Self { let (x, y) = bg_pos_preset_to_lens(BgPositionPreset::BottomLeft); self.perspective_origin_lens(x, y) }
            #[inline] pub fn perspective_origin_left(self) -> Self { let (x, y) = bg_pos_preset_to_lens(BgPositionPreset::Left); self.perspective_origin_lens(x, y) }
            #[inline] pub fn perspective_origin_top_left(self) -> Self { let (x, y) = bg_pos_preset_to_lens(BgPositionPreset::TopLeft); self.perspective_origin_lens(x, y) }
            #[inline] fn perspective_origin_lens(mut self, x: LengthExpr<crate::storage::OwnedStorage>, y: LengthExpr<crate::storage::OwnedStorage>) -> Self { self.push_prop(PropValue::PerspectiveOrigin(crate::storage::RefSpec::new([x, y]))); self }

            #[inline] pub fn origin_center(self) -> Self { let (x, y) = bg_pos_preset_to_lens(BgPositionPreset::Center); self.origin_lens(x, y) }
            #[inline] pub fn origin_top(self) -> Self { let (x, y) = bg_pos_preset_to_lens(BgPositionPreset::Top); self.origin_lens(x, y) }
            #[inline] pub fn origin_top_right(self) -> Self { let (x, y) = bg_pos_preset_to_lens(BgPositionPreset::TopRight); self.origin_lens(x, y) }
            #[inline] pub fn origin_right(self) -> Self { let (x, y) = bg_pos_preset_to_lens(BgPositionPreset::Right); self.origin_lens(x, y) }
            #[inline] pub fn origin_bottom_right(self) -> Self { let (x, y) = bg_pos_preset_to_lens(BgPositionPreset::BottomRight); self.origin_lens(x, y) }
            #[inline] pub fn origin_bottom(self) -> Self { let (x, y) = bg_pos_preset_to_lens(BgPositionPreset::Bottom); self.origin_lens(x, y) }
            #[inline] pub fn origin_bottom_left(self) -> Self { let (x, y) = bg_pos_preset_to_lens(BgPositionPreset::BottomLeft); self.origin_lens(x, y) }
            #[inline] pub fn origin_left(self) -> Self { let (x, y) = bg_pos_preset_to_lens(BgPositionPreset::Left); self.origin_lens(x, y) }
            #[inline] pub fn origin_top_left(self) -> Self { let (x, y) = bg_pos_preset_to_lens(BgPositionPreset::TopLeft); self.origin_lens(x, y) }
            #[inline] fn origin_lens(mut self, x: LengthExpr<crate::storage::OwnedStorage>, y: LengthExpr<crate::storage::OwnedStorage>) -> Self { self.push_prop(PropValue::TransformOrigin(crate::storage::RefSpec::new([x, y, LengthExpr::Px(0.0)]))); self }

            #[inline] pub fn translate_full(self) -> Self { self.translate_pct(100.0) }
            #[inline] pub fn translate_x_full(self) -> Self { self.translate_x_pct(100.0) }
            #[inline] pub fn translate_y_full(self) -> Self { self.translate_y_pct(100.0) }
            #[inline] pub fn translate_px(self) -> Self { self.translate_px_val(1.0) }
            #[inline] pub fn translate_x_px_1(self) -> Self { self.translate_x_px(1.0) }
            #[inline] pub fn translate_y_px_1(self) -> Self { self.translate_y_px(1.0) }

            #[inline]
            pub fn outline(mut self) -> Self {
                self.push_prop(PropValue::OutlineStyle(OutlineStyle::Solid));
                self.push_prop(PropValue::OutlineWidth(LengthExpr::Px(1.0)));
                self
            }
            #[inline] pub fn outline_w(mut self, px: impl Px) -> Self { self.push_prop(PropValue::OutlineWidth(LengthExpr::Px(px.to_px_raw()))); self }
            #[inline] pub fn outline_color(mut self, c: IssColor) -> Self { self.push_prop(PropValue::OutlineColor(ColorExpr::Solid(c))); self }
            #[inline] pub fn outline_offset(mut self, px: impl Px) -> Self { self.push_prop(PropValue::OutlineOffset(LengthExpr::Px(px.to_px_raw()))); self }
            #[inline] pub fn outline_offset_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::OutlineOffset(LengthExpr::Px(px.to_px_raw()))); self }

            // Filters & Backdrop Filters
            #[inline] pub fn filter_none(mut self) -> Self { self.push_prop(PropValue::Filter(FilterDecl::Explicit(FilterChainSpec::Concrete(Arc::from([]))))); self }
            #[inline] pub fn blur_none(mut self) -> Self { self.push_filter_slot(false, |s| s.blur = Some(LengthExpr::Px(0.0))); self }
            #[inline] pub fn blur_xs(self) -> Self { self.blur_px(4.0) }
            #[inline] pub fn blur_sm(self) -> Self { self.blur_px(8.0) }
            #[inline] pub fn blur_md(self) -> Self { self.blur_px(12.0) }
            #[inline] pub fn blur_lg(self) -> Self { self.blur_px(16.0) }
            #[inline] pub fn blur_xl(self) -> Self { self.blur_px(24.0) }
            #[inline] pub fn blur_2xl(self) -> Self { self.blur_px(40.0) }
            #[inline] pub fn blur_3xl(self) -> Self { self.blur_px(64.0) }
            #[inline] pub fn drop_shadow_none(mut self) -> Self { self.push_filter_slot(false, |s| s.drop_shadow_preset = Some(DropShadowPreset::None)); self }
            #[inline] pub fn drop_shadow_xs(mut self) -> Self { self.push_filter_slot(false, |s| s.drop_shadow_preset = Some(DropShadowPreset::Xs)); self }
            #[inline] pub fn drop_shadow_sm(mut self) -> Self { self.push_filter_slot(false, |s| s.drop_shadow_preset = Some(DropShadowPreset::Sm)); self }
            #[inline] pub fn drop_shadow_md(mut self) -> Self { self.push_filter_slot(false, |s| s.drop_shadow_preset = Some(DropShadowPreset::Md)); self }
            #[inline] pub fn drop_shadow_lg(mut self) -> Self { self.push_filter_slot(false, |s| s.drop_shadow_preset = Some(DropShadowPreset::Lg)); self }
            #[inline] pub fn drop_shadow_xl(mut self) -> Self { self.push_filter_slot(false, |s| s.drop_shadow_preset = Some(DropShadowPreset::Xl)); self }
            #[inline] pub fn drop_shadow_2xl(mut self) -> Self { self.push_filter_slot(false, |s| s.drop_shadow_preset = Some(DropShadowPreset::TwoXl)); self }
            #[inline] pub fn drop_shadow_initial(mut self) -> Self { self.push_filter_slot(false, |s| s.drop_shadow_color = None); self }
            #[inline] pub fn drop_shadow_inherit(mut self) -> Self { self.push_filter_slot(false, |s| s.drop_shadow_color = Some(ColorExpr::Inherit)); self }
            #[inline] pub fn drop_shadow_current(mut self) -> Self { self.push_filter_slot(false, |s| s.drop_shadow_color = Some(ColorExpr::CurrentColor { alpha: None })); self }
            #[inline] pub fn drop_shadow_transparent(mut self) -> Self { self.push_filter_slot(false, |s| s.drop_shadow_color = Some(ColorExpr::Solid(IssColor::TRANSPARENT))); self }
            #[inline] pub fn grayscale(self) -> Self { self.grayscale_pct(100.0) }
            #[inline] pub fn grayscale_0(self) -> Self { self.grayscale_pct(0.0) }
            #[inline] pub fn invert(self) -> Self { self.invert_pct(100.0) }
            #[inline] pub fn invert_0(self) -> Self { self.invert_pct(0.0) }
            #[inline] pub fn sepia(self) -> Self { self.sepia_pct(100.0) }
            #[inline] pub fn sepia_0(self) -> Self { self.sepia_pct(0.0) }
            #[inline] pub fn backdrop_filter_none(mut self) -> Self { self.push_prop(PropValue::BackdropFilter(FilterDecl::Explicit(FilterChainSpec::Concrete(Arc::from([]))))); self }
            #[inline] pub fn backdrop_blur_none(mut self) -> Self { self.push_filter_slot(true, |s| s.blur = Some(LengthExpr::Px(0.0))); self }
            #[inline] pub fn backdrop_blur_xs(self) -> Self { self.backdrop_blur_px(4.0) }
            #[inline] pub fn backdrop_blur_sm(self) -> Self { self.backdrop_blur_px(8.0) }
            #[inline] pub fn backdrop_blur_md(self) -> Self { self.backdrop_blur_px(12.0) }
            #[inline] pub fn backdrop_blur_lg(self) -> Self { self.backdrop_blur_px(16.0) }
            #[inline] pub fn backdrop_blur_xl(self) -> Self { self.backdrop_blur_px(24.0) }
            #[inline] pub fn backdrop_blur_2xl(self) -> Self { self.backdrop_blur_px(40.0) }
            #[inline] pub fn backdrop_blur_3xl(self) -> Self { self.backdrop_blur_px(64.0) }
            #[inline] pub fn backdrop_grayscale(self) -> Self { self.backdrop_grayscale_pct(100.0) }
            #[inline] pub fn backdrop_grayscale_0(self) -> Self { self.backdrop_grayscale_pct(0.0) }
            #[inline] pub fn backdrop_invert(self) -> Self { self.backdrop_invert_pct(100.0) }
            #[inline] pub fn backdrop_invert_0(self) -> Self { self.backdrop_invert_pct(0.0) }
            #[inline] pub fn backdrop_sepia(self) -> Self { self.backdrop_sepia_pct(100.0) }
            #[inline] pub fn backdrop_sepia_0(self) -> Self { self.backdrop_sepia_pct(0.0) }

            #[inline] pub fn filter_raw(mut self, raw: &str) -> Self {
                if let Some(chain) = crate::parser::spec_ast::parse_filter_decl_str(raw, false) {
                    self.push_prop(PropValue::Filter(chain));
                }
                self
            }
            #[inline] pub fn blur_px(mut self, px: impl Px) -> Self { self.push_filter_slot(false, |s| s.blur = Some(LengthExpr::Px(px.to_px_raw()))); self }
            #[inline] pub fn brightness(mut self, pct: u16) -> Self { self.push_filter_slot(false, |s| s.brightness = Some(f32::from(pct) / 100.0)); self }
            #[inline] pub fn brightness_factor(mut self, factor: f32) -> Self { self.push_filter_slot(false, |s| s.brightness = Some(factor.max(0.0))); self }
            #[inline] pub fn contrast(mut self, pct: u16) -> Self { self.push_filter_slot(false, |s| s.contrast = Some(f32::from(pct) / 100.0)); self }
            #[inline] pub fn contrast_factor(mut self, factor: f32) -> Self { self.push_filter_slot(false, |s| s.contrast = Some(factor.max(0.0))); self }
            #[inline] pub fn drop_shadow_color(mut self, c: IssColor) -> Self { self.push_filter_slot(false, |s| s.drop_shadow_color = Some(ColorExpr::Solid(c))); self }
            #[inline] pub fn drop_shadow_alpha(mut self, pct: f32) -> Self { self.push_filter_slot(false, |s| s.drop_shadow_alpha = Some((pct / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn drop_shadow_custom(mut self, dx: f32, dy: f32, blur: f32, color: IssColor) -> Self {
                self.push_filter_slot(false, |s| s.drop_shadow = Some(DropShadowOp { offset_x: dx, offset_y: dy, blur_sigma: blur, color }));
                self
            }
            #[inline] pub fn grayscale_pct(mut self, pct: f32) -> Self { self.push_filter_slot(false, |s| s.grayscale = Some((pct / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn hue_rotate(mut self, deg: f32) -> Self { self.push_filter_slot(false, |s| s.hue_rotate_deg = Some(deg)); self }
            #[inline] pub fn invert_pct(mut self, pct: f32) -> Self { self.push_filter_slot(false, |s| s.invert = Some((pct / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn saturate(mut self, pct: u16) -> Self { self.push_filter_slot(false, |s| s.saturate = Some(f32::from(pct) / 100.0)); self }
            #[inline] pub fn saturate_factor(mut self, factor: f32) -> Self { self.push_filter_slot(false, |s| s.saturate = Some(factor.max(0.0))); self }
            #[inline] pub fn sepia_pct(mut self, pct: f32) -> Self { self.push_filter_slot(false, |s| s.sepia = Some((pct / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn backdrop_filter_raw(mut self, raw: &str) -> Self {
                if let Some(chain) = crate::parser::spec_ast::parse_filter_decl_str(raw, false) {
                    self.push_prop(PropValue::BackdropFilter(chain));
                }
                self
            }
            #[inline] pub fn backdrop_blur_px(mut self, px: impl Px) -> Self { self.push_filter_slot(true, |s| s.blur = Some(LengthExpr::Px(px.to_px_raw()))); self }
            #[inline] pub fn backdrop_brightness(mut self, pct: u16) -> Self { self.push_filter_slot(true, |s| s.brightness = Some(f32::from(pct) / 100.0)); self }
            #[inline] pub fn backdrop_brightness_factor(mut self, factor: f32) -> Self { self.push_filter_slot(true, |s| s.brightness = Some(factor.max(0.0))); self }
            #[inline] pub fn backdrop_contrast(mut self, pct: u16) -> Self { self.push_filter_slot(true, |s| s.contrast = Some(f32::from(pct) / 100.0)); self }
            #[inline] pub fn backdrop_contrast_factor(mut self, factor: f32) -> Self { self.push_filter_slot(true, |s| s.contrast = Some(factor.max(0.0))); self }
            #[inline] pub fn backdrop_grayscale_pct(mut self, pct: f32) -> Self { self.push_filter_slot(true, |s| s.grayscale = Some((pct / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn backdrop_hue_rotate(mut self, deg: f32) -> Self { self.push_filter_slot(true, |s| s.hue_rotate_deg = Some(deg)); self }
            #[inline] pub fn backdrop_invert_pct(mut self, pct: f32) -> Self { self.push_filter_slot(true, |s| s.invert = Some((pct / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn backdrop_opacity(mut self, pct: u16) -> Self { self.push_filter_slot(true, |s| s.opacity = Some((f32::from(pct) / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn backdrop_opacity_factor(mut self, factor: f32) -> Self { self.push_filter_slot(true, |s| s.opacity = Some(factor.clamp(0.0, 1.0))); self }
            #[inline] pub fn backdrop_saturate(mut self, pct: u16) -> Self { self.push_filter_slot(true, |s| s.saturate = Some(f32::from(pct) / 100.0)); self }
            #[inline] pub fn backdrop_saturate_factor(mut self, factor: f32) -> Self { self.push_filter_slot(true, |s| s.saturate = Some(factor.max(0.0))); self }
            #[inline] pub fn backdrop_sepia_pct(mut self, pct: f32) -> Self { self.push_filter_slot(true, |s| s.sepia = Some((pct / 100.0).clamp(0.0, 1.0))); self }

            impl_border_side_group!(border, border_0, border_2, border_4, border_8, border_w, 0b1111);
            impl_border_side_group!(border_t, border_t_0, border_t_2, border_t_4, border_t_8, border_t_w, 0b0001);
            impl_border_side_group!(border_r, border_r_0, border_r_2, border_r_4, border_r_8, border_r_w, 0b0010);
            impl_border_side_group!(border_b, border_b_0, border_b_2, border_b_4, border_b_8, border_b_w, 0b0100);
            impl_border_side_group!(border_l, border_l_0, border_l_2, border_l_4, border_l_8, border_l_w, 0b1000);
            impl_border_side_group!(border_x, border_x_0, border_x_2, border_x_4, border_x_8, border_x_w, 0b1010);
            impl_border_side_group!(border_y, border_y_0, border_y_2, border_y_4, border_y_8, border_y_w, 0b0101);
            impl_border_logical_group!(border_s, border_s_0, border_s_2, border_s_4, border_s_8, border_s_w, 0b0001);
            impl_border_logical_group!(border_e, border_e_0, border_e_2, border_e_4, border_e_8, border_e_w, 0b0010);

            #[inline] pub fn border_color(mut self, c: IssColor) -> Self { self.push_border_color(0b1111, ColorExpr::Solid(c)); self }
            #[inline] pub fn border_t_color(mut self, c: IssColor) -> Self { self.push_border_color(0b0001, ColorExpr::Solid(c)); self }
            #[inline] pub fn border_r_color(mut self, c: IssColor) -> Self { self.push_border_color(0b0010, ColorExpr::Solid(c)); self }
            #[inline] pub fn border_b_color(mut self, c: IssColor) -> Self { self.push_border_color(0b0100, ColorExpr::Solid(c)); self }
            #[inline] pub fn border_l_color(mut self, c: IssColor) -> Self { self.push_border_color(0b1000, ColorExpr::Solid(c)); self }
            #[inline] pub fn border_x_color(mut self, c: IssColor) -> Self { self.push_border_color(0b1010, ColorExpr::Solid(c)); self }
            #[inline] pub fn border_y_color(mut self, c: IssColor) -> Self { self.push_border_color(0b0101, ColorExpr::Solid(c)); self }
            #[inline] pub fn border_s_color(mut self, c: IssColor) -> Self { self.push_border_color_logical(0b0001, ColorExpr::Solid(c)); self }
            #[inline] pub fn border_e_color(mut self, c: IssColor) -> Self { self.push_border_color_logical(0b0010, ColorExpr::Solid(c)); self }

            impl_corner_radius_group!(rounded, rounded_none, rounded_xs, rounded_sm, rounded_md, rounded_lg, rounded_xl, rounded_2xl, rounded_3xl, rounded_4xl, rounded_full, rounded_px, 0b1111);
            impl_corner_radius_group!(rounded_t, rounded_t_none, rounded_t_xs, rounded_t_sm, rounded_t_md, rounded_t_lg, rounded_t_xl, rounded_t_2xl, rounded_t_3xl, rounded_t_4xl, rounded_t_full, rounded_t_px, 0b0011);
            impl_corner_radius_group!(rounded_r, rounded_r_none, rounded_r_xs, rounded_r_sm, rounded_r_md, rounded_r_lg, rounded_r_xl, rounded_r_2xl, rounded_r_3xl, rounded_r_4xl, rounded_r_full, rounded_r_px, 0b0110);
            impl_corner_radius_group!(rounded_b, rounded_b_none, rounded_b_xs, rounded_b_sm, rounded_b_md, rounded_b_lg, rounded_b_xl, rounded_b_2xl, rounded_b_3xl, rounded_b_4xl, rounded_b_full, rounded_b_px, 0b1100);
            impl_corner_radius_group!(rounded_l, rounded_l_none, rounded_l_xs, rounded_l_sm, rounded_l_md, rounded_l_lg, rounded_l_xl, rounded_l_2xl, rounded_l_3xl, rounded_l_4xl, rounded_l_full, rounded_l_px, 0b1001);
            impl_corner_radius_group!(rounded_tl, rounded_tl_none, rounded_tl_xs, rounded_tl_sm, rounded_tl_md, rounded_tl_lg, rounded_tl_xl, rounded_tl_2xl, rounded_tl_3xl, rounded_tl_4xl, rounded_tl_full, rounded_tl_px, 0b0001);
            impl_corner_radius_group!(rounded_tr, rounded_tr_none, rounded_tr_xs, rounded_tr_sm, rounded_tr_md, rounded_tr_lg, rounded_tr_xl, rounded_tr_2xl, rounded_tr_3xl, rounded_tr_4xl, rounded_tr_full, rounded_tr_px, 0b0010);
            impl_corner_radius_group!(rounded_br, rounded_br_none, rounded_br_xs, rounded_br_sm, rounded_br_md, rounded_br_lg, rounded_br_xl, rounded_br_2xl, rounded_br_3xl, rounded_br_4xl, rounded_br_full, rounded_br_px, 0b0100);
            impl_corner_radius_group!(rounded_bl, rounded_bl_none, rounded_bl_xs, rounded_bl_sm, rounded_bl_md, rounded_bl_lg, rounded_bl_xl, rounded_bl_2xl, rounded_bl_3xl, rounded_bl_4xl, rounded_bl_full, rounded_bl_px, 0b1000);
            impl_corner_radius_logical_group!(rounded_s, rounded_s_none, rounded_s_xs, rounded_s_sm, rounded_s_md, rounded_s_lg, rounded_s_xl, rounded_s_2xl, rounded_s_3xl, rounded_s_4xl, rounded_s_full, rounded_s_px, 0b1001);
            impl_corner_radius_logical_group!(rounded_e, rounded_e_none, rounded_e_xs, rounded_e_sm, rounded_e_md, rounded_e_lg, rounded_e_xl, rounded_e_2xl, rounded_e_3xl, rounded_e_4xl, rounded_e_full, rounded_e_px, 0b0110);
            impl_corner_radius_logical_group!(rounded_ss, rounded_ss_none, rounded_ss_xs, rounded_ss_sm, rounded_ss_md, rounded_ss_lg, rounded_ss_xl, rounded_ss_2xl, rounded_ss_3xl, rounded_ss_4xl, rounded_ss_full, rounded_ss_px, 0b0001);
            impl_corner_radius_logical_group!(rounded_se, rounded_se_none, rounded_se_xs, rounded_se_sm, rounded_se_md, rounded_se_lg, rounded_se_xl, rounded_se_2xl, rounded_se_3xl, rounded_se_4xl, rounded_se_full, rounded_se_px, 0b0010);
            impl_corner_radius_logical_group!(rounded_ee, rounded_ee_none, rounded_ee_xs, rounded_ee_sm, rounded_ee_md, rounded_ee_lg, rounded_ee_xl, rounded_ee_2xl, rounded_ee_3xl, rounded_ee_4xl, rounded_ee_full, rounded_ee_px, 0b0100);
            impl_corner_radius_logical_group!(rounded_es, rounded_es_none, rounded_es_xs, rounded_es_sm, rounded_es_md, rounded_es_lg, rounded_es_xl, rounded_es_2xl, rounded_es_3xl, rounded_es_4xl, rounded_es_full, rounded_es_px, 0b1000);

            #[inline] pub fn ring_w(mut self, px: impl Px) -> Self { self.push_ring(RingDecl { width: Some(LengthExpr::Px(px.to_px_raw())), ..RingDecl::empty() }); self }
            #[inline] pub fn ring_color(mut self, c: IssColor) -> Self { self.push_ring(RingDecl { color: Some(ColorExpr::Solid(c)), ..RingDecl::empty() }); self }
            #[inline] pub fn inset_ring_w(mut self, px: impl Px) -> Self { self.push_ring(RingDecl { inset_width: Some(LengthExpr::Px(px.to_px_raw())), ..RingDecl::empty() }); self }
            #[inline] pub fn inset_ring_color(mut self, c: IssColor) -> Self { self.push_ring(RingDecl { inset_color: Some(ColorExpr::Solid(c)), ..RingDecl::empty() }); self }
            #[inline] pub fn shadow_color(mut self, c: IssColor) -> Self { self.push_shadow_slot(|s| s.outer_color = Some(ColorExpr::Solid(c))); self }
            #[inline] pub fn shadow_alpha(mut self, pct: f32) -> Self { self.push_shadow_slot(|s| s.outer_alpha = Some((pct / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn shadow_custom(mut self, dx: f32, dy: f32, blur: f32, spread: f32, color: IssColor) -> Self {
                self.push_prop(PropValue::BoxShadow(crate::values::BoxShadowDecl::Explicit(Arc::from([crate::values::BoxShadowItemSpec { inset: false, offset_x: LengthExpr::Px(dx), offset_y: LengthExpr::Px(dy), blur: LengthExpr::Px(blur), spread: LengthExpr::Px(spread), color: ColorExpr::Solid(color) }]))));
                self
            }
            #[inline] pub fn inset_shadow_color(mut self, c: IssColor) -> Self { self.push_shadow_slot(|s| s.inset_color = Some(ColorExpr::Solid(c))); self }
            #[inline] pub fn inset_shadow_alpha(mut self, pct: f32) -> Self { self.push_shadow_slot(|s| s.inset_alpha = Some((pct / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn inset_shadow_custom(mut self, dx: f32, dy: f32, blur: f32, spread: f32, color: IssColor) -> Self {
                self.push_prop(PropValue::BoxShadow(crate::values::BoxShadowDecl::Explicit(Arc::from([crate::values::BoxShadowItemSpec { inset: true, offset_x: LengthExpr::Px(dx), offset_y: LengthExpr::Px(dy), blur: LengthExpr::Px(blur), spread: LengthExpr::Px(spread), color: ColorExpr::Solid(color) }]))));
                self
            }
            #[inline] pub fn text_shadow_color(mut self, c: IssColor) -> Self { self.push_prop(PropValue::TextShadow(crate::values::BoxShadowDecl::Slots { slots: Arc::new(crate::values::BoxShadowSlots { outer_color: Some(ColorExpr::Solid(c)), ..crate::values::BoxShadowSlots::empty() }), resets_prior: false })); self }
            #[inline] pub fn text_shadow_alpha(self, _pct: f32) -> Self { self }
            #[inline] pub fn text_shadow_custom(mut self, dx: f32, dy: f32, blur: f32, color: IssColor) -> Self {
                self.push_prop(PropValue::TextShadow(crate::values::BoxShadowDecl::Explicit(Arc::from([crate::values::BoxShadowItemSpec { inset: false, offset_x: LengthExpr::Px(dx), offset_y: LengthExpr::Px(dy), blur: LengthExpr::Px(blur), spread: LengthExpr::Px(0.0), color: ColorExpr::Solid(color) }]))));
                self
            }
            #[inline] pub fn mask_position(mut self, x: BgCoord, y: BgCoord) -> Self { self.push_mask_mod(|m| m.position = Some((bg_coord_to_len(x), bg_coord_to_len(y)))); self }
            #[inline] pub fn mask_size(mut self, w: BgSizeDim, h: BgSizeDim) -> Self { self.push_mask_mod(|m| m.size = Some(BgSize::Custom(w, h))); self }
            #[inline] pub fn mask_size_px(mut self, w: impl Px, h: impl Px) -> Self { self.push_mask_mod(|m| m.size = Some(BgSize::Custom(BgSizeDim::Px(w.to_px_raw()), BgSizeDim::Px(h.to_px_raw())))); self }
            #[inline] pub fn mask_linear_deg(mut self, deg: f32) -> Self { self.push_mask_slot(|s| s.kind = Some(GradientKind::Linear { direction: LinearDirection::AngleDeg(deg) })); self }
            #[inline] pub fn mask_conic_deg(mut self, deg: f32) -> Self { self.push_mask_slot(|s| s.kind = Some(GradientKind::Conic { from_angle_deg: deg, center: (LengthExpr::Percent(50.0), LengthExpr::Percent(50.0)) })); self }
            #[inline] pub fn mask_radial_at(mut self, x: BgCoord, y: BgCoord) -> Self { self.push_mask_slot(|s| s.radial_at = Some((bg_coord_to_len(x), bg_coord_to_len(y)))); self }
            #[inline] pub fn mask_radial_at_top_left(self) -> Self { self.mask_radial_at(BgCoord::Percent(0.0), BgCoord::Percent(0.0)) }
            #[inline] pub fn mask_radial_at_top(self) -> Self { self.mask_radial_at(BgCoord::Percent(50.0), BgCoord::Percent(0.0)) }
            #[inline] pub fn mask_radial_at_top_right(self) -> Self { self.mask_radial_at(BgCoord::Percent(100.0), BgCoord::Percent(0.0)) }
            #[inline] pub fn mask_radial_at_left(self) -> Self { self.mask_radial_at(BgCoord::Percent(0.0), BgCoord::Percent(50.0)) }
            #[inline] pub fn mask_radial_at_center(self) -> Self { self.mask_radial_at(BgCoord::Percent(50.0), BgCoord::Percent(50.0)) }
            #[inline] pub fn mask_radial_at_right(self) -> Self { self.mask_radial_at(BgCoord::Percent(100.0), BgCoord::Percent(50.0)) }
            #[inline] pub fn mask_radial_at_bottom_left(self) -> Self { self.mask_radial_at(BgCoord::Percent(0.0), BgCoord::Percent(100.0)) }
            #[inline] pub fn mask_radial_at_bottom(self) -> Self { self.mask_radial_at(BgCoord::Percent(50.0), BgCoord::Percent(100.0)) }
            #[inline] pub fn mask_radial_at_bottom_right(self) -> Self { self.mask_radial_at(BgCoord::Percent(100.0), BgCoord::Percent(100.0)) }
            #[inline] pub fn mask_image_raw(mut self, raw: &str) -> Self {
                if let Some(decl) = crate::parser::spec_ast::parse_mask_image_decl_str(raw) {
                    self.push_prop(PropValue::MaskImage(decl));
                }
                self
            }
            #[inline] pub fn mask_t_from_pct(mut self, pct: f32) -> Self { self.push_mask_edge_stop(1 << 0, |e| e.from_pos = Some(LengthExpr::Percent(pct))); self }
            #[inline] pub fn mask_t_to_pct(mut self, pct: f32) -> Self { self.push_mask_edge_stop(1 << 0, |e| e.to_pos = Some(LengthExpr::Percent(pct))); self }
            #[inline] pub fn mask_t_from_px(mut self, px: impl Px) -> Self { let v = px.to_px_raw(); self.push_mask_edge_stop(1 << 0, |e| e.from_pos = Some(LengthExpr::Px(v))); self }
            #[inline] pub fn mask_t_to_px(mut self, px: impl Px) -> Self { let v = px.to_px_raw(); self.push_mask_edge_stop(1 << 0, |e| e.to_pos = Some(LengthExpr::Px(v))); self }
            #[inline] pub fn mask_t_from_color(mut self, c: IssColor) -> Self { self.push_mask_edge_stop(1 << 0, |e| e.from_color = Some(ColorExpr::Solid(c))); self }
            #[inline] pub fn mask_t_to_color(mut self, c: IssColor) -> Self { self.push_mask_edge_stop(1 << 0, |e| e.to_color = Some(ColorExpr::Solid(c))); self }
            #[inline] pub fn mask_r_from_pct(mut self, pct: f32) -> Self { self.push_mask_edge_stop(1 << 1, |e| e.from_pos = Some(LengthExpr::Percent(pct))); self }
            #[inline] pub fn mask_r_to_pct(mut self, pct: f32) -> Self { self.push_mask_edge_stop(1 << 1, |e| e.to_pos = Some(LengthExpr::Percent(pct))); self }
            #[inline] pub fn mask_r_from_px(mut self, px: impl Px) -> Self { let v = px.to_px_raw(); self.push_mask_edge_stop(1 << 1, |e| e.from_pos = Some(LengthExpr::Px(v))); self }
            #[inline] pub fn mask_r_to_px(mut self, px: impl Px) -> Self { let v = px.to_px_raw(); self.push_mask_edge_stop(1 << 1, |e| e.to_pos = Some(LengthExpr::Px(v))); self }
            #[inline] pub fn mask_r_from_color(mut self, c: IssColor) -> Self { self.push_mask_edge_stop(1 << 1, |e| e.from_color = Some(ColorExpr::Solid(c))); self }
            #[inline] pub fn mask_r_to_color(mut self, c: IssColor) -> Self { self.push_mask_edge_stop(1 << 1, |e| e.to_color = Some(ColorExpr::Solid(c))); self }
            #[inline] pub fn mask_b_from_pct(mut self, pct: f32) -> Self { self.push_mask_edge_stop(1 << 2, |e| e.from_pos = Some(LengthExpr::Percent(pct))); self }
            #[inline] pub fn mask_b_to_pct(mut self, pct: f32) -> Self { self.push_mask_edge_stop(1 << 2, |e| e.to_pos = Some(LengthExpr::Percent(pct))); self }
            #[inline] pub fn mask_b_from_px(mut self, px: impl Px) -> Self { let v = px.to_px_raw(); self.push_mask_edge_stop(1 << 2, |e| e.from_pos = Some(LengthExpr::Px(v))); self }
            #[inline] pub fn mask_b_to_px(mut self, px: impl Px) -> Self { let v = px.to_px_raw(); self.push_mask_edge_stop(1 << 2, |e| e.to_pos = Some(LengthExpr::Px(v))); self }
            #[inline] pub fn mask_b_from_color(mut self, c: IssColor) -> Self { self.push_mask_edge_stop(1 << 2, |e| e.from_color = Some(ColorExpr::Solid(c))); self }
            #[inline] pub fn mask_b_to_color(mut self, c: IssColor) -> Self { self.push_mask_edge_stop(1 << 2, |e| e.to_color = Some(ColorExpr::Solid(c))); self }
            #[inline] pub fn mask_l_from_pct(mut self, pct: f32) -> Self { self.push_mask_edge_stop(1 << 3, |e| e.from_pos = Some(LengthExpr::Percent(pct))); self }
            #[inline] pub fn mask_l_to_pct(mut self, pct: f32) -> Self { self.push_mask_edge_stop(1 << 3, |e| e.to_pos = Some(LengthExpr::Percent(pct))); self }
            #[inline] pub fn mask_l_from_px(mut self, px: impl Px) -> Self { let v = px.to_px_raw(); self.push_mask_edge_stop(1 << 3, |e| e.from_pos = Some(LengthExpr::Px(v))); self }
            #[inline] pub fn mask_l_to_px(mut self, px: impl Px) -> Self { let v = px.to_px_raw(); self.push_mask_edge_stop(1 << 3, |e| e.to_pos = Some(LengthExpr::Px(v))); self }
            #[inline] pub fn mask_l_from_color(mut self, c: IssColor) -> Self { self.push_mask_edge_stop(1 << 3, |e| e.from_color = Some(ColorExpr::Solid(c))); self }
            #[inline] pub fn mask_l_to_color(mut self, c: IssColor) -> Self { self.push_mask_edge_stop(1 << 3, |e| e.to_color = Some(ColorExpr::Solid(c))); self }
            #[inline] pub fn mask_x_from_pct(mut self, pct: f32) -> Self { self.push_mask_edge_stop((1 << 1) | (1 << 3), |e| e.from_pos = Some(LengthExpr::Percent(pct))); self }
            #[inline] pub fn mask_x_to_pct(mut self, pct: f32) -> Self { self.push_mask_edge_stop((1 << 1) | (1 << 3), |e| e.to_pos = Some(LengthExpr::Percent(pct))); self }
            #[inline] pub fn mask_x_from_px(mut self, px: impl Px) -> Self { let v = px.to_px_raw(); self.push_mask_edge_stop((1 << 1) | (1 << 3), |e| e.from_pos = Some(LengthExpr::Px(v))); self }
            #[inline] pub fn mask_x_to_px(mut self, px: impl Px) -> Self { let v = px.to_px_raw(); self.push_mask_edge_stop((1 << 1) | (1 << 3), |e| e.to_pos = Some(LengthExpr::Px(v))); self }
            #[inline] pub fn mask_x_from_color(mut self, c: IssColor) -> Self { self.push_mask_edge_stop((1 << 1) | (1 << 3), |e| e.from_color = Some(ColorExpr::Solid(c))); self }
            #[inline] pub fn mask_x_to_color(mut self, c: IssColor) -> Self { self.push_mask_edge_stop((1 << 1) | (1 << 3), |e| e.to_color = Some(ColorExpr::Solid(c))); self }
            #[inline] pub fn mask_y_from_pct(mut self, pct: f32) -> Self { self.push_mask_edge_stop((1 << 0) | (1 << 2), |e| e.from_pos = Some(LengthExpr::Percent(pct))); self }
            #[inline] pub fn mask_y_to_pct(mut self, pct: f32) -> Self { self.push_mask_edge_stop((1 << 0) | (1 << 2), |e| e.to_pos = Some(LengthExpr::Percent(pct))); self }
            #[inline] pub fn mask_y_from_px(mut self, px: impl Px) -> Self { let v = px.to_px_raw(); self.push_mask_edge_stop((1 << 0) | (1 << 2), |e| e.from_pos = Some(LengthExpr::Px(v))); self }
            #[inline] pub fn mask_y_to_px(mut self, px: impl Px) -> Self { let v = px.to_px_raw(); self.push_mask_edge_stop((1 << 0) | (1 << 2), |e| e.to_pos = Some(LengthExpr::Px(v))); self }
            #[inline] pub fn mask_y_from_color(mut self, c: IssColor) -> Self { self.push_mask_edge_stop((1 << 0) | (1 << 2), |e| e.from_color = Some(ColorExpr::Solid(c))); self }
            #[inline] pub fn mask_y_to_color(mut self, c: IssColor) -> Self { self.push_mask_edge_stop((1 << 0) | (1 << 2), |e| e.to_color = Some(ColorExpr::Solid(c))); self }
            #[inline] pub fn mask_linear_from_pct(mut self, pct: f32) -> Self { self.push_mask_slot(|s| s.from_pos = Some(LengthExpr::Percent(pct))); self }
            #[inline] pub fn mask_linear_to_pct(mut self, pct: f32) -> Self { self.push_mask_slot(|s| s.to_pos = Some(LengthExpr::Percent(pct))); self }
            #[inline] pub fn mask_linear_from_px(mut self, px: impl Px) -> Self { self.push_mask_slot(|s| s.from_pos = Some(LengthExpr::Px(px.to_px_raw()))); self }
            #[inline] pub fn mask_linear_to_px(mut self, px: impl Px) -> Self { self.push_mask_slot(|s| s.to_pos = Some(LengthExpr::Px(px.to_px_raw()))); self }
            #[inline] pub fn mask_linear_from_color(mut self, c: IssColor) -> Self { self.push_mask_slot(|s| s.from = Some(GradientStopSpec { color: ColorExpr::Solid(c), position: None, position_end: None, hint: None })); self }
            #[inline] pub fn mask_linear_to_color(mut self, c: IssColor) -> Self { self.push_mask_slot(|s| s.to = Some(GradientStopSpec { color: ColorExpr::Solid(c), position: None, position_end: None, hint: None })); self }
            #[inline] pub fn mask_radial_from_pct(mut self, pct: f32) -> Self {
                self.push_mask_slot(|s| {
                    s.implicit_kind = Some(GradientKind::Radial {
                        shape: RadialShape::Ellipse,
                        size: RadialSizeSpec::Extent(RadialExtent::FarthestCorner),
                        center: (LengthExpr::Percent(50.0), LengthExpr::Percent(50.0)),
                    });
                    s.from_pos = Some(LengthExpr::Percent(pct));
                });
                self
            }
            #[inline] pub fn mask_radial_to_pct(mut self, pct: f32) -> Self {
                self.push_mask_slot(|s| {
                    s.implicit_kind = Some(GradientKind::Radial {
                        shape: RadialShape::Ellipse,
                        size: RadialSizeSpec::Extent(RadialExtent::FarthestCorner),
                        center: (LengthExpr::Percent(50.0), LengthExpr::Percent(50.0)),
                    });
                    s.to_pos = Some(LengthExpr::Percent(pct));
                });
                self
            }
            #[inline] pub fn mask_radial_from_px(mut self, px: impl Px) -> Self {
                self.push_mask_slot(|s| {
                    s.implicit_kind = Some(GradientKind::Radial {
                        shape: RadialShape::Ellipse,
                        size: RadialSizeSpec::Extent(RadialExtent::FarthestCorner),
                        center: (LengthExpr::Percent(50.0), LengthExpr::Percent(50.0)),
                    });
                    s.from_pos = Some(LengthExpr::Px(px.to_px_raw()));
                });
                self
            }
            #[inline] pub fn mask_radial_to_px(mut self, px: impl Px) -> Self {
                self.push_mask_slot(|s| {
                    s.implicit_kind = Some(GradientKind::Radial {
                        shape: RadialShape::Ellipse,
                        size: RadialSizeSpec::Extent(RadialExtent::FarthestCorner),
                        center: (LengthExpr::Percent(50.0), LengthExpr::Percent(50.0)),
                    });
                    s.to_pos = Some(LengthExpr::Px(px.to_px_raw()));
                });
                self
            }
            #[inline] pub fn mask_radial_from_color(mut self, c: IssColor) -> Self {
                self.push_mask_slot(|s| {
                    s.implicit_kind = Some(GradientKind::Radial {
                        shape: RadialShape::Ellipse,
                        size: RadialSizeSpec::Extent(RadialExtent::FarthestCorner),
                        center: (LengthExpr::Percent(50.0), LengthExpr::Percent(50.0)),
                    });
                    s.from = Some(GradientStopSpec { color: ColorExpr::Solid(c), position: None, position_end: None, hint: None });
                });
                self
            }
            #[inline] pub fn mask_radial_to_color(mut self, c: IssColor) -> Self {
                self.push_mask_slot(|s| {
                    s.implicit_kind = Some(GradientKind::Radial {
                        shape: RadialShape::Ellipse,
                        size: RadialSizeSpec::Extent(RadialExtent::FarthestCorner),
                        center: (LengthExpr::Percent(50.0), LengthExpr::Percent(50.0)),
                    });
                    s.to = Some(GradientStopSpec { color: ColorExpr::Solid(c), position: None, position_end: None, hint: None });
                });
                self
            }
            #[inline] pub fn mask_conic_from_pct(mut self, pct: f32) -> Self {
                self.push_mask_slot(|s| {
                    s.implicit_kind = Some(GradientKind::Conic {
                        from_angle_deg: 0.0,
                        center: (LengthExpr::Percent(50.0), LengthExpr::Percent(50.0)),
                    });
                    s.from_pos = Some(LengthExpr::Percent(pct));
                });
                self
            }
            #[inline] pub fn mask_conic_to_pct(mut self, pct: f32) -> Self {
                self.push_mask_slot(|s| {
                    s.implicit_kind = Some(GradientKind::Conic {
                        from_angle_deg: 0.0,
                        center: (LengthExpr::Percent(50.0), LengthExpr::Percent(50.0)),
                    });
                    s.to_pos = Some(LengthExpr::Percent(pct));
                });
                self
            }
            #[inline] pub fn mask_conic_from_px(mut self, px: impl Px) -> Self {
                self.push_mask_slot(|s| {
                    s.implicit_kind = Some(GradientKind::Conic {
                        from_angle_deg: 0.0,
                        center: (LengthExpr::Percent(50.0), LengthExpr::Percent(50.0)),
                    });
                    s.from_pos = Some(LengthExpr::Px(px.to_px_raw()));
                });
                self
            }
            #[inline] pub fn mask_conic_to_px(mut self, px: impl Px) -> Self {
                self.push_mask_slot(|s| {
                    s.implicit_kind = Some(GradientKind::Conic {
                        from_angle_deg: 0.0,
                        center: (LengthExpr::Percent(50.0), LengthExpr::Percent(50.0)),
                    });
                    s.to_pos = Some(LengthExpr::Px(px.to_px_raw()));
                });
                self
            }
            #[inline] pub fn mask_conic_from_color(mut self, c: IssColor) -> Self {
                self.push_mask_slot(|s| {
                    s.implicit_kind = Some(GradientKind::Conic {
                        from_angle_deg: 0.0,
                        center: (LengthExpr::Percent(50.0), LengthExpr::Percent(50.0)),
                    });
                    s.from = Some(GradientStopSpec { color: ColorExpr::Solid(c), position: None, position_end: None, hint: None });
                });
                self
            }
            #[inline] pub fn mask_conic_to_color(mut self, c: IssColor) -> Self {
                self.push_mask_slot(|s| {
                    s.implicit_kind = Some(GradientKind::Conic {
                        from_angle_deg: 0.0,
                        center: (LengthExpr::Percent(50.0), LengthExpr::Percent(50.0)),
                    });
                    s.to = Some(GradientStopSpec { color: ColorExpr::Solid(c), position: None, position_end: None, hint: None });
                });
                self
            }
            #[inline] pub fn divide_y_w(mut self, px: impl Px) -> Self { self.push_prop(PropValue::DivideY(Some(LengthExpr::Px(px.to_px_raw())))); self }
            #[inline] pub fn divide_x_w(mut self, px: impl Px) -> Self { self.push_prop(PropValue::DivideX(Some(LengthExpr::Px(px.to_px_raw())))); self }
            #[inline] pub fn divide_color(mut self, c: IssColor) -> Self { self.push_prop(PropValue::DivideColor(ColorExpr::Solid(c))); self }

            #[inline] pub fn text_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::FontSize(LengthExpr::Px(px.to_px_raw()))); self }
            #[inline] pub fn leading(mut self, u: impl TwUnit) -> Self { self.push_prop(PropValue::LineHeight(LineHeightExpr::Length(LengthExpr::Px(u.to_px())))); self }
            #[inline] pub fn leading_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::LineHeight(LineHeightExpr::Length(LengthExpr::Px(px.to_px_raw())))); self }
            #[inline] pub fn leading_rel(mut self, factor: f32) -> Self { self.push_prop(PropValue::LineHeight(LineHeightExpr::Relative(factor))); self }
            #[inline] pub fn text_color(mut self, c: IssColor) -> Self { self.push_prop(PropValue::Color(ColorExpr::Solid(c))); self }
            #[inline] pub fn color(self, c: IssColor) -> Self { self.text_color(c) }
            #[inline] pub fn font_weight_num(mut self, weight: u16) -> Self { self.push_prop(PropValue::FontWeight(FontWeight::Custom(weight))); self }
            #[inline] pub fn font_stretch_pct(mut self, pct: u16) -> Self { self.push_prop(PropValue::FontStretch(FontStretch::Percent(pct))); self }
            #[inline] pub fn font_family_custom(mut self, family: &str) -> Self {
                let stack = crate::parser::spec_ast::parse_font_family_stack(family);
                self.push_prop(PropValue::FontFamily(stack));
                self
            }
            #[inline] pub fn font_feature_settings(mut self, features: &str) -> Self {
                let tags = crate::parser::spec_ast::parse_font_feature_list(features);
                self.push_prop(PropValue::FontFeatures(tags));
                self
            }
            #[inline] pub fn tracking_em(mut self, em: f32) -> Self { self.push_prop(PropValue::LetterSpacing(LetterSpacingExpr::Length(LengthExpr::Em(em)))); self }
            #[inline] pub fn tracking_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::LetterSpacing(LetterSpacingExpr::Length(LengthExpr::Px(px.to_px_raw())))); self }
            #[inline] pub fn line_clamp(mut self, lines: u16) -> Self { self.push_prop(PropValue::LineClamp(LineClamp::Lines(lines.max(1)))); self }
            #[inline] pub fn list_type_custom(mut self, marker: &str) -> Self {
                self.push_prop(PropValue::ListStyleType(
                    crate::parser::spec_ast::parse_list_style_type_spec(marker),
                ));
                self
            }
            #[inline] pub fn list_image(mut self, image: &str) -> Self {
                if let Some(src) = crate::parser::spec_ast::parse_list_style_image_spec(image) {
                    self.push_prop(PropValue::ListStyleImage(Some(src)));
                }
                self
            }
            #[inline] pub fn decoration_color(mut self, c: IssColor) -> Self { self.push_prop(PropValue::TextDecorationColor(ColorExpr::Solid(c))); self }
            #[inline] pub fn decoration_thickness_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::TextDecorationThickness(TextDecorationThickness::Px(px.to_px_raw()))); self }
            #[inline] pub fn underline_offset_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::TextUnderlineOffset(TextUnderlineOffset::Px(px.to_px_raw()))); self }
            #[inline] pub fn indent(mut self, u: impl TwUnit) -> Self { self.push_prop(PropValue::TextIndent(LengthExpr::Px(u.to_px()))); self }
            #[inline] pub fn indent_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::TextIndent(LengthExpr::Px(px.to_px_raw()))); self }
            #[inline] pub fn tab_size(mut self, n: u8) -> Self { self.push_prop(PropValue::TabSize(n)); self }
            #[inline] pub fn tab(mut self, n: u8) -> Self { self.push_prop(PropValue::TabSize(n)); self }
            #[inline] pub fn align_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::VerticalAlign(VerticalAlign::Px(px.to_px_raw()))); self }
            #[inline] pub fn content_str(mut self, s: &str) -> Self {
                self.push_prop(PropValue::Content(ContentSpec::Text(Arc::from(s))));
                self
            }
            #[inline]
            pub fn truncate(mut self) -> Self {
                self.push_prop(PropValue::OverflowX(Overflow::Hidden));
                self.push_prop(PropValue::OverflowY(Overflow::Hidden));
                self.push_prop(PropValue::TextOverflow(TextOverflow::Ellipsis));
                self.push_prop(PropValue::WhiteSpace(WhiteSpace::Nowrap));
                self
            }
            #[inline] pub fn text_truncate(self) -> Self { self.truncate() }
            #[inline] pub fn content(self, s: &str) -> Self { self.content_str(s) }

            // Tables parameterized
            #[inline] pub fn border_spacing(mut self, u: impl TwUnit) -> Self { let l = LengthExpr::Px(u.to_px()); self.push_prop(PropValue::BorderSpacingX(l.clone())); self.push_prop(PropValue::BorderSpacingY(l)); self }
            #[inline] pub fn border_spacing_px(mut self, px: impl Px) -> Self { let l = LengthExpr::Px(px.to_px_raw()); self.push_prop(PropValue::BorderSpacingX(l.clone())); self.push_prop(PropValue::BorderSpacingY(l)); self }
            #[inline] pub fn border_spacing_x(mut self, u: impl TwUnit) -> Self { self.push_prop(PropValue::BorderSpacingX(LengthExpr::Px(u.to_px()))); self }
            #[inline] pub fn border_spacing_x_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::BorderSpacingX(LengthExpr::Px(px.to_px_raw()))); self }
            #[inline] pub fn border_spacing_y(mut self, u: impl TwUnit) -> Self { self.push_prop(PropValue::BorderSpacingY(LengthExpr::Px(u.to_px()))); self }
            #[inline] pub fn border_spacing_y_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::BorderSpacingY(LengthExpr::Px(px.to_px_raw()))); self }

            // Transforms & Zoom parameterized
            #[inline] pub fn perspective_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::Perspective(Some(LengthExpr::Px(px.to_px_raw())))); self }
            #[inline] pub fn perspective_origin(mut self, x: BgCoord, y: BgCoord) -> Self { self.push_prop(PropValue::PerspectiveOrigin(crate::storage::RefSpec::new([bg_coord_to_len(x), bg_coord_to_len(y)]))); self }
            #[inline] pub fn rotate(mut self, deg: impl Px) -> Self { self.push_transform_slot(|s| s.rotate_z_deg = Some(deg.to_px_raw())); self }
            #[inline] pub fn rotate_x(mut self, deg: impl Px) -> Self { self.push_transform_slot(|s| s.rotate_x_deg = Some(deg.to_px_raw())); self }
            #[inline] pub fn rotate_y(mut self, deg: impl Px) -> Self { self.push_transform_slot(|s| s.rotate_y_deg = Some(deg.to_px_raw())); self }
            #[inline] pub fn rotate_z(mut self, deg: impl Px) -> Self { self.push_transform_slot(|s| s.rotate_z_deg = Some(deg.to_px_raw())); self }
            #[inline] pub fn scale(mut self, pct: impl Px) -> Self { let f = pct.to_px_raw() / 100.0; self.push_transform_slot(|s| { s.scale_x = Some(f); s.scale_y = Some(f); }); self }
            #[inline] pub fn scale_factor(mut self, factor: f32) -> Self { self.push_transform_slot(|s| { s.scale_x = Some(factor); s.scale_y = Some(factor); }); self }
            #[inline] pub fn scale_x(mut self, pct: impl Px) -> Self { self.push_transform_slot(|s| s.scale_x = Some(pct.to_px_raw() / 100.0)); self }
            #[inline] pub fn scale_x_factor(mut self, factor: f32) -> Self { self.push_transform_slot(|s| s.scale_x = Some(factor)); self }
            #[inline] pub fn scale_y(mut self, pct: impl Px) -> Self { self.push_transform_slot(|s| s.scale_y = Some(pct.to_px_raw() / 100.0)); self }
            #[inline] pub fn scale_y_factor(mut self, factor: f32) -> Self { self.push_transform_slot(|s| s.scale_y = Some(factor)); self }
            #[inline] pub fn scale_z(mut self, pct: impl Px) -> Self { self.push_transform_slot(|s| s.scale_z = Some(pct.to_px_raw() / 100.0)); self }
            #[inline] pub fn scale_z_factor(mut self, factor: f32) -> Self { self.push_transform_slot(|s| s.scale_z = Some(factor)); self }
            #[inline] pub fn skew(mut self, deg: impl Px) -> Self { let d = deg.to_px_raw(); self.push_transform_slot(|s| { s.skew_x_deg = Some(d); s.skew_y_deg = Some(d); }); self }
            #[inline] pub fn skew_x(mut self, deg: impl Px) -> Self { self.push_transform_slot(|s| s.skew_x_deg = Some(deg.to_px_raw())); self }
            #[inline] pub fn skew_y(mut self, deg: impl Px) -> Self { self.push_transform_slot(|s| s.skew_y_deg = Some(deg.to_px_raw())); self }
            #[inline] pub fn transform_raw(mut self, raw: &str) -> Self {
                if let Some(decl) = crate::parser::spec_ast::parse_transform_decl_str(raw) {
                    self.push_prop(PropValue::Transform(decl));
                }
                self
            }
            #[inline] pub fn origin(mut self, x: BgCoord, y: BgCoord) -> Self { self.push_prop(PropValue::TransformOrigin(crate::storage::RefSpec::new([bg_coord_to_len(x), bg_coord_to_len(y), LengthExpr::Px(0.0)]))); self }
            #[inline] pub fn origin_3d(mut self, x: BgCoord, y: BgCoord, z: impl Px) -> Self { self.push_prop(PropValue::TransformOrigin(crate::storage::RefSpec::new([bg_coord_to_len(x), bg_coord_to_len(y), LengthExpr::Px(z.to_px_raw())]))); self }
            #[inline] pub fn translate(mut self, u: impl TwUnit) -> Self { let l = LengthExpr::Px(u.to_px()); self.push_transform_slot(|s| { s.translate_x = Some(l.clone()); s.translate_y = Some(l); }); self }
            #[inline] pub fn translate_px_val(mut self, px: impl Px) -> Self { let l = LengthExpr::Px(px.to_px_raw()); self.push_transform_slot(|s| { s.translate_x = Some(l.clone()); s.translate_y = Some(l); }); self }
            #[inline] pub fn translate_pct(mut self, pct: impl Px) -> Self { let l = LengthExpr::Percent(pct.to_px_raw()); self.push_transform_slot(|s| { s.translate_x = Some(l.clone()); s.translate_y = Some(l); }); self }
            #[inline] pub fn translate_frac(mut self, n: i32, d: i32) -> Self { let l = LengthExpr::Percent((n as f32 / d as f32) * 100.0); self.push_transform_slot(|s| { s.translate_x = Some(l.clone()); s.translate_y = Some(l); }); self }
            #[inline] pub fn translate_x(mut self, u: impl TwUnit) -> Self { self.push_transform_slot(|s| s.translate_x = Some(LengthExpr::Px(u.to_px()))); self }
            #[inline] pub fn translate_x_px(mut self, px: impl Px) -> Self { self.push_transform_slot(|s| s.translate_x = Some(LengthExpr::Px(px.to_px_raw()))); self }
            #[inline] pub fn translate_x_pct(mut self, pct: impl Px) -> Self { self.push_transform_slot(|s| s.translate_x = Some(LengthExpr::Percent(pct.to_px_raw()))); self }
            #[inline] pub fn translate_x_frac(mut self, n: i32, d: i32) -> Self { self.push_transform_slot(|s| s.translate_x = Some(LengthExpr::Percent((n as f32 / d as f32) * 100.0))); self }
            #[inline] pub fn translate_y(mut self, u: impl TwUnit) -> Self { self.push_transform_slot(|s| s.translate_y = Some(LengthExpr::Px(u.to_px()))); self }
            #[inline] pub fn translate_y_px(mut self, px: impl Px) -> Self { self.push_transform_slot(|s| s.translate_y = Some(LengthExpr::Px(px.to_px_raw()))); self }
            #[inline] pub fn translate_y_pct(mut self, pct: impl Px) -> Self { self.push_transform_slot(|s| s.translate_y = Some(LengthExpr::Percent(pct.to_px_raw()))); self }
            #[inline] pub fn translate_y_frac(mut self, n: i32, d: i32) -> Self { self.push_transform_slot(|s| s.translate_y = Some(LengthExpr::Percent((n as f32 / d as f32) * 100.0))); self }
            #[inline] pub fn translate_z(mut self, u: impl TwUnit) -> Self { self.push_transform_slot(|s| s.translate_z = Some(LengthExpr::Px(u.to_px()))); self }
            #[inline] pub fn translate_z_px(mut self, px: impl Px) -> Self { self.push_transform_slot(|s| s.translate_z = Some(LengthExpr::Px(px.to_px_raw()))); self }
            #[inline] pub fn zoom(mut self, pct: impl Px) -> Self { self.push_prop(PropValue::Zoom(pct.to_px_raw() / 100.0)); self }
            #[inline] pub fn zoom_factor(mut self, factor: f32) -> Self { self.push_prop(PropValue::Zoom(factor)); self }

            // Transitions & Animation
            prop_fns! {
                transition           => PropValue::TransitionProperty(TransitionTargetSpec::Default);
                transition_all       => PropValue::TransitionProperty(TransitionTargetSpec::All);
                transition_colors    => PropValue::TransitionProperty(TransitionTargetSpec::Colors);
                transition_opacity   => PropValue::TransitionProperty(TransitionTargetSpec::Opacity);
                transition_shadow    => PropValue::TransitionProperty(TransitionTargetSpec::Shadow);
                transition_transform => PropValue::TransitionProperty(TransitionTargetSpec::Transform);
                transition_none      => PropValue::TransitionProperty(TransitionTargetSpec::None);
                transition_normal    => PropValue::TransitionBehavior(TransitionBehavior::Normal);
                transition_discrete  => PropValue::TransitionBehavior(TransitionBehavior::Discrete);
                duration_0           => PropValue::TransitionDuration(crate::values::DurationExpr::Ms(0.0));
                duration_75          => PropValue::TransitionDuration(crate::values::DurationExpr::Ms(75.0));
                duration_100         => PropValue::TransitionDuration(crate::values::DurationExpr::Ms(100.0));
                duration_150         => PropValue::TransitionDuration(crate::values::DurationExpr::Ms(150.0));
                duration_200         => PropValue::TransitionDuration(crate::values::DurationExpr::Ms(200.0));
                duration_300         => PropValue::TransitionDuration(crate::values::DurationExpr::Ms(300.0));
                duration_500         => PropValue::TransitionDuration(crate::values::DurationExpr::Ms(500.0));
                duration_700         => PropValue::TransitionDuration(crate::values::DurationExpr::Ms(700.0));
                duration_1000        => PropValue::TransitionDuration(crate::values::DurationExpr::Ms(1000.0));
                duration_initial     => PropValue::TransitionDuration(crate::values::DurationExpr::Initial);
                ease_linear          => PropValue::TransitionTiming(EasingSpec::Linear);
                ease_in              => PropValue::TransitionTiming(EasingSpec::EaseIn);
                ease_out             => PropValue::TransitionTiming(EasingSpec::EaseOut);
                ease_in_out          => PropValue::TransitionTiming(EasingSpec::EaseInOut);
                ease_initial         => PropValue::TransitionTiming(EasingSpec::Initial);
                delay_0              => PropValue::TransitionDelay(crate::values::DurationExpr::Ms(0.0));
                delay_75             => PropValue::TransitionDelay(crate::values::DurationExpr::Ms(75.0));
                delay_100            => PropValue::TransitionDelay(crate::values::DurationExpr::Ms(100.0));
                delay_150            => PropValue::TransitionDelay(crate::values::DurationExpr::Ms(150.0));
                delay_200            => PropValue::TransitionDelay(crate::values::DurationExpr::Ms(200.0));
                delay_300            => PropValue::TransitionDelay(crate::values::DurationExpr::Ms(300.0));
                delay_500            => PropValue::TransitionDelay(crate::values::DurationExpr::Ms(500.0));
                delay_700            => PropValue::TransitionDelay(crate::values::DurationExpr::Ms(700.0));
                delay_1000           => PropValue::TransitionDelay(crate::values::DurationExpr::Ms(1000.0));
                animate_none         => PropValue::Animation(crate::storage::RefSpec::new(AnimationSpec::None));
                animate_spin         => PropValue::Animation(crate::storage::RefSpec::new(AnimationSpec::Spin));
                animate_ping         => PropValue::Animation(crate::storage::RefSpec::new(AnimationSpec::Ping));
                animate_pulse        => PropValue::Animation(crate::storage::RefSpec::new(AnimationSpec::Pulse));
                animate_bounce       => PropValue::Animation(crate::storage::RefSpec::new(AnimationSpec::Bounce));
            }
            #[inline] pub fn transition_property_custom(mut self, props: &str) -> Self {
                let t = crate::parser::spec_ast::parse_transition_props(props);
                self.push_prop(PropValue::TransitionProperty(t));
                self
            }
            #[inline] pub fn duration(mut self, ms: impl Px) -> Self { self.push_prop(PropValue::TransitionDuration(crate::values::DurationExpr::Ms(ms.to_px_raw()))); self }
            #[inline] pub fn duration_custom(mut self, value: &str) -> Self {
                if let Some((var_name, fb)) = crate::theme::split_balanced_var_expr(value.trim()) {
                    if var_name.starts_with("--") && var_name.len() > 2 {
                        let fallback_ms = fb.and_then(|f| crate::parser::spec_ast::parse_time_ms(f.trim()));
                        self.push_prop(PropValue::TransitionDuration(crate::values::DurationExpr::Token {
                            token: crate::token::TokenRef::from_owned_name(var_name),
                            fallback_ms,
                        }));
                    }
                } else if let Some(ms) = crate::parser::spec_ast::parse_time_ms(value) {
                    self.push_prop(PropValue::TransitionDuration(crate::values::DurationExpr::Ms(ms)));
                }
                self
            }
            #[inline] pub fn ease_cubic_bezier(mut self, x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
                self.push_prop(PropValue::TransitionTiming(EasingSpec::CubicBezier([x1, y1, x2, y2])));
                self
            }
            #[inline] pub fn ease_steps(mut self, count: u16, pos: StepPosition) -> Self { self.push_prop(PropValue::TransitionTiming(EasingSpec::Steps { count: count.max(1), pos })); self }
            #[inline] pub fn ease_custom(mut self, value: &str) -> Self {
                if let Some(e) = crate::parser::spec_ast::parse_easing_spec(value) {
                    self.push_prop(PropValue::TransitionTiming(e));
                }
                self
            }
            #[inline] pub fn delay(mut self, ms: impl Px) -> Self { self.push_prop(PropValue::TransitionDelay(crate::values::DurationExpr::Ms(ms.to_px_raw()))); self }
            #[inline] pub fn delay_custom(mut self, value: &str) -> Self {
                if let Some((var_name, fb)) = crate::theme::split_balanced_var_expr(value.trim()) {
                    if var_name.starts_with("--") && var_name.len() > 2 {
                        let fallback_ms = fb.and_then(|f| crate::parser::spec_ast::parse_time_ms(f.trim()));
                        self.push_prop(PropValue::TransitionDelay(crate::values::DurationExpr::Token {
                            token: crate::token::TokenRef::from_owned_name(var_name),
                            fallback_ms,
                        }));
                    }
                } else if let Some(ms) = crate::parser::spec_ast::parse_time_ms(value) {
                    self.push_prop(PropValue::TransitionDelay(crate::values::DurationExpr::Ms(ms)));
                }
                self
            }
            #[inline] pub fn animate_custom(mut self, value: &str) -> Self {
                let a = crate::parser::spec_ast::parse_animation_spec(value);
                self.push_prop(PropValue::Animation(crate::storage::RefSpec::new(a)));
                self
            }

            // SVG
            prop_fns! {
                fill_none          => PropValue::SvgFill(crate::values::SvgPaintSpec::None);
                fill_inherit       => PropValue::SvgFill(crate::values::SvgPaintSpec::Inherit);
                fill_current       => PropValue::SvgFill(crate::values::SvgPaintSpec::Current);
                fill_transparent   => PropValue::SvgFill(crate::values::SvgPaintSpec::Color(ColorExpr::Solid(IssColor::TRANSPARENT)));
                stroke_none        => PropValue::SvgStroke(crate::values::SvgPaintSpec::None);
                stroke_inherit     => PropValue::SvgStroke(crate::values::SvgPaintSpec::Inherit);
                stroke_current     => PropValue::SvgStroke(crate::values::SvgPaintSpec::Current);
                stroke_transparent => PropValue::SvgStroke(crate::values::SvgPaintSpec::Color(ColorExpr::Solid(IssColor::TRANSPARENT)));
                stroke_0           => PropValue::SvgStrokeWidth(Some(LengthExpr::Px(0.0)));
                stroke_1           => PropValue::SvgStrokeWidth(Some(LengthExpr::Px(1.0)));
                stroke_2           => PropValue::SvgStrokeWidth(Some(LengthExpr::Px(2.0)));
            }
            #[inline] pub fn fill(mut self, c: IssColor) -> Self { self.push_prop(PropValue::SvgFill(crate::values::SvgPaintSpec::Color(ColorExpr::Solid(c)))); self }
            #[inline] pub fn stroke(mut self, c: IssColor) -> Self { self.push_prop(PropValue::SvgStroke(crate::values::SvgPaintSpec::Color(ColorExpr::Solid(c)))); self }
            #[inline] pub fn stroke_width(mut self, n: impl Px) -> Self { self.push_prop(PropValue::SvgStrokeWidth(Some(LengthExpr::Px(n.to_px_raw())))); self }
            #[inline] pub fn stroke_width_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::SvgStrokeWidth(Some(LengthExpr::Px(px.to_px_raw())))); self }

            // Accessibility
            prop_fns! {
                forced_color_adjust_auto => PropValue::ForcedColorAdjust(ForcedColorAdjust::Auto);
                forced_color_adjust_none => PropValue::ForcedColorAdjust(ForcedColorAdjust::None);
                sr_only                  => PropValue::SrOnly(true);
                not_sr_only              => PropValue::SrOnly(false);
            }

            // Interactivity
            prop_fns! {
                accent_auto              => PropValue::AccentColor(ColorOrAuto::Auto);
                accent_inherit           => PropValue::AccentColor(ColorOrAuto::Color(ColorExpr::Inherit));
                accent_current           => PropValue::AccentColor(ColorOrAuto::Color(ColorExpr::CurrentColor { alpha: None }));
                accent_transparent       => PropValue::AccentColor(ColorOrAuto::Color(ColorExpr::Solid(IssColor::TRANSPARENT)));
                appearance_none          => PropValue::Appearance(Appearance::None);
                appearance_auto          => PropValue::Appearance(Appearance::Auto);
                caret_auto               => PropValue::CaretColor(ColorOrAuto::Auto);
                caret_inherit            => PropValue::CaretColor(ColorOrAuto::Color(ColorExpr::Inherit));
                caret_current            => PropValue::CaretColor(ColorOrAuto::Color(ColorExpr::CurrentColor { alpha: None }));
                caret_transparent        => PropValue::CaretColor(ColorOrAuto::Color(ColorExpr::Solid(IssColor::TRANSPARENT)));
                scheme_normal            => PropValue::ColorScheme(ColorScheme::Normal);
                scheme_dark              => PropValue::ColorScheme(ColorScheme::Dark);
                scheme_light             => PropValue::ColorScheme(ColorScheme::Light);
                scheme_light_dark        => PropValue::ColorScheme(ColorScheme::LightDark);
                scheme_only_dark         => PropValue::ColorScheme(ColorScheme::OnlyDark);
                scheme_only_light        => PropValue::ColorScheme(ColorScheme::OnlyLight);
                cursor_auto              => PropValue::Cursor(CursorSpec::Keyword(Cursor::Auto));
                cursor_default           => PropValue::Cursor(CursorSpec::Keyword(Cursor::Default));
                cursor_pointer           => PropValue::Cursor(CursorSpec::Keyword(Cursor::Pointer));
                cursor_wait              => PropValue::Cursor(CursorSpec::Keyword(Cursor::Wait));
                cursor_text              => PropValue::Cursor(CursorSpec::Keyword(Cursor::Text));
                cursor_move              => PropValue::Cursor(CursorSpec::Keyword(Cursor::Move));
                cursor_help              => PropValue::Cursor(CursorSpec::Keyword(Cursor::Help));
                cursor_not_allowed       => PropValue::Cursor(CursorSpec::Keyword(Cursor::NotAllowed));
                cursor_none              => PropValue::Cursor(CursorSpec::Keyword(Cursor::None));
                cursor_context_menu      => PropValue::Cursor(CursorSpec::Keyword(Cursor::ContextMenu));
                cursor_progress          => PropValue::Cursor(CursorSpec::Keyword(Cursor::Progress));
                cursor_cell              => PropValue::Cursor(CursorSpec::Keyword(Cursor::Cell));
                cursor_crosshair         => PropValue::Cursor(CursorSpec::Keyword(Cursor::Crosshair));
                cursor_vertical_text     => PropValue::Cursor(CursorSpec::Keyword(Cursor::VerticalText));
                cursor_alias             => PropValue::Cursor(CursorSpec::Keyword(Cursor::Alias));
                cursor_copy              => PropValue::Cursor(CursorSpec::Keyword(Cursor::Copy));
                cursor_no_drop           => PropValue::Cursor(CursorSpec::Keyword(Cursor::NoDrop));
                cursor_grab              => PropValue::Cursor(CursorSpec::Keyword(Cursor::Grab));
                cursor_grabbing          => PropValue::Cursor(CursorSpec::Keyword(Cursor::Grabbing));
                cursor_all_scroll        => PropValue::Cursor(CursorSpec::Keyword(Cursor::AllScroll));
                cursor_col_resize        => PropValue::Cursor(CursorSpec::Keyword(Cursor::ColResize));
                cursor_row_resize        => PropValue::Cursor(CursorSpec::Keyword(Cursor::RowResize));
                cursor_n_resize          => PropValue::Cursor(CursorSpec::Keyword(Cursor::NResize));
                cursor_e_resize          => PropValue::Cursor(CursorSpec::Keyword(Cursor::EResize));
                cursor_s_resize          => PropValue::Cursor(CursorSpec::Keyword(Cursor::SResize));
                cursor_w_resize          => PropValue::Cursor(CursorSpec::Keyword(Cursor::WResize));
                cursor_ne_resize         => PropValue::Cursor(CursorSpec::Keyword(Cursor::NeResize));
                cursor_nw_resize         => PropValue::Cursor(CursorSpec::Keyword(Cursor::NwResize));
                cursor_se_resize         => PropValue::Cursor(CursorSpec::Keyword(Cursor::SeResize));
                cursor_sw_resize         => PropValue::Cursor(CursorSpec::Keyword(Cursor::SwResize));
                cursor_ew_resize         => PropValue::Cursor(CursorSpec::Keyword(Cursor::EwResize));
                cursor_ns_resize         => PropValue::Cursor(CursorSpec::Keyword(Cursor::NsResize));
                cursor_nesw_resize       => PropValue::Cursor(CursorSpec::Keyword(Cursor::NeswResize));
                cursor_nwse_resize       => PropValue::Cursor(CursorSpec::Keyword(Cursor::NwseResize));
                cursor_zoom_in           => PropValue::Cursor(CursorSpec::Keyword(Cursor::ZoomIn));
                cursor_zoom_out          => PropValue::Cursor(CursorSpec::Keyword(Cursor::ZoomOut));
                field_sizing_fixed       => PropValue::FieldSizing(FieldSizing::Fixed);
                field_sizing_content     => PropValue::FieldSizing(FieldSizing::Content);
                pointer_events_none      => PropValue::PointerEvents(PointerEvents::None);
                pointer_events_auto      => PropValue::PointerEvents(PointerEvents::Auto);
                resize_none              => PropValue::Resize(Resize::None);
                resize                   => PropValue::Resize(Resize::Both);
                resize_y                 => PropValue::Resize(Resize::Vertical);
                resize_x                 => PropValue::Resize(Resize::Horizontal);
                scroll_auto              => PropValue::ScrollBehavior(ScrollBehavior::Auto);
                scroll_smooth            => PropValue::ScrollBehavior(ScrollBehavior::Smooth);
                scrollbar_color_auto     => PropValue::ScrollbarColor(crate::storage::RefSpec::new(ScrollbarColorsSpec::Auto));
                scrollbar_thumb_auto     => PropValue::ScrollbarColor(crate::storage::RefSpec::new(ScrollbarColorsSpec::Auto));
                scrollbar_thumb_inherit  => PropValue::ScrollbarColor(crate::storage::RefSpec::new(ScrollbarColorsSpec::Custom { thumb: Some(ColorExpr::Inherit), track: None, resets_prior: false }));
                scrollbar_thumb_current  => PropValue::ScrollbarColor(crate::storage::RefSpec::new(ScrollbarColorsSpec::Custom { thumb: Some(ColorExpr::CurrentColor { alpha: None }), track: None, resets_prior: false }));
                scrollbar_thumb_transparent => PropValue::ScrollbarColor(crate::storage::RefSpec::new(ScrollbarColorsSpec::Custom { thumb: Some(ColorExpr::Solid(IssColor::TRANSPARENT)), track: None, resets_prior: false }));
                scrollbar_track_auto     => PropValue::ScrollbarColor(crate::storage::RefSpec::new(ScrollbarColorsSpec::Auto));
                scrollbar_track_inherit  => PropValue::ScrollbarColor(crate::storage::RefSpec::new(ScrollbarColorsSpec::Custom { thumb: None, track: Some(ColorExpr::Inherit), resets_prior: false }));
                scrollbar_track_current  => PropValue::ScrollbarColor(crate::storage::RefSpec::new(ScrollbarColorsSpec::Custom { thumb: None, track: Some(ColorExpr::CurrentColor { alpha: None }), resets_prior: false }));
                scrollbar_track_transparent => PropValue::ScrollbarColor(crate::storage::RefSpec::new(ScrollbarColorsSpec::Custom { thumb: None, track: Some(ColorExpr::Solid(IssColor::TRANSPARENT)), resets_prior: false }));
                scrollbar_auto           => PropValue::ScrollbarWidth(ScrollbarWidth::Auto);
                scrollbar_thin           => PropValue::ScrollbarWidth(ScrollbarWidth::Thin);
                scrollbar_none           => PropValue::ScrollbarWidth(ScrollbarWidth::None);
                scrollbar_gutter_auto    => PropValue::ScrollbarGutter(ScrollbarGutter::Auto);
                scrollbar_gutter_stable  => PropValue::ScrollbarGutter(ScrollbarGutter::Stable);
                scrollbar_gutter_both    => PropValue::ScrollbarGutter(ScrollbarGutter::StableBothEdges);
                snap_start               => PropValue::ScrollSnapAlign(ScrollSnapAlign::Start);
                snap_end                 => PropValue::ScrollSnapAlign(ScrollSnapAlign::End);
                snap_center              => PropValue::ScrollSnapAlign(ScrollSnapAlign::Center);
                snap_align_none          => PropValue::ScrollSnapAlign(ScrollSnapAlign::None);
                snap_normal              => PropValue::ScrollSnapStop(ScrollSnapStop::Normal);
                snap_always              => PropValue::ScrollSnapStop(ScrollSnapStop::Always);
                snap_none                => PropValue::ScrollSnapType(ScrollSnapType::None);
                snap_x                   => PropValue::ScrollSnapType(ScrollSnapType::X);
                snap_y                   => PropValue::ScrollSnapType(ScrollSnapType::Y);
                snap_both                => PropValue::ScrollSnapType(ScrollSnapType::Both);
                snap_mandatory           => PropValue::ScrollSnapStrictness(ScrollSnapStrictness::Mandatory);
                snap_proximity           => PropValue::ScrollSnapStrictness(ScrollSnapStrictness::Proximity);
                touch_auto               => PropValue::TouchAction(TouchAction::AUTO);
                touch_none               => PropValue::TouchAction(TouchAction::NONE);
                touch_pan_x              => PropValue::TouchAction(TouchAction::PAN_X);
                touch_pan_left           => PropValue::TouchAction(TouchAction::PAN_LEFT);
                touch_pan_right          => PropValue::TouchAction(TouchAction::PAN_RIGHT);
                touch_pan_y              => PropValue::TouchAction(TouchAction::PAN_Y);
                touch_pan_up             => PropValue::TouchAction(TouchAction::PAN_UP);
                touch_pan_down           => PropValue::TouchAction(TouchAction::PAN_DOWN);
                touch_pinch_zoom         => PropValue::TouchAction(TouchAction::PINCH_ZOOM);
                touch_manipulation       => PropValue::TouchAction(TouchAction::MANIPULATION);
                select_none              => PropValue::UserSelect(UserSelect::None);
                select_text              => PropValue::UserSelect(UserSelect::Text);
                select_all               => PropValue::UserSelect(UserSelect::All);
                select_auto              => PropValue::UserSelect(UserSelect::Auto);
                will_change_auto         => PropValue::CompositorHint(CompositorHint::AUTO);
                will_change_scroll       => PropValue::CompositorHint(CompositorHint::WILL_CHANGE_SCROLL);
                will_change_contents     => PropValue::CompositorHint(CompositorHint::WILL_CHANGE_CONTENTS);
                will_change_transform    => PropValue::CompositorHint(CompositorHint::WILL_CHANGE_TRANSFORM);
            }
            #[inline] pub fn accent(mut self, c: IssColor) -> Self { self.push_prop(PropValue::AccentColor(ColorOrAuto::Color(ColorExpr::Solid(c)))); self }
            #[inline] pub fn accent_custom(mut self, value: &str) -> Self {
                if let Some(c) = crate::color::parse_color_token(value).or_else(|| crate::color::parse_arbitrary_color(value)) {
                    self.push_prop(PropValue::AccentColor(ColorOrAuto::Color(ColorExpr::Solid(c))));
                }
                self
            }
            #[inline] pub fn caret(mut self, c: IssColor) -> Self { self.push_prop(PropValue::CaretColor(ColorOrAuto::Color(ColorExpr::Solid(c)))); self }
            #[inline] pub fn caret_custom(mut self, value: &str) -> Self {
                if let Some(c) = crate::color::parse_color_token(value).or_else(|| crate::color::parse_arbitrary_color(value)) {
                    self.push_prop(PropValue::CaretColor(ColorOrAuto::Color(ColorExpr::Solid(c))));
                }
                self
            }
            #[inline] pub fn cursor_custom(mut self, value: &str) -> Self {
                if let Some(c) = crate::parser::spec_ast::parse_cursor_spec(value) {
                    self.push_prop(PropValue::Cursor(c));
                }
                self
            }
            #[inline] pub fn scrollbar_thumb(mut self, c: IssColor) -> Self { self.push_prop(PropValue::ScrollbarColor(crate::storage::RefSpec::new(ScrollbarColorsSpec::Custom { thumb: Some(ColorExpr::Solid(c)), track: None, resets_prior: false }))); self }
            #[inline] pub fn scrollbar_track(mut self, c: IssColor) -> Self { self.push_prop(PropValue::ScrollbarColor(crate::storage::RefSpec::new(ScrollbarColorsSpec::Custom { thumb: None, track: Some(ColorExpr::Solid(c)), resets_prior: false }))); self }
            #[inline] pub fn scrollbar_color_custom(mut self, value: &str) -> Self {
                if let Some(sc) = crate::parser::spec_ast::parse_scrollbar_colors_spec(value) {
                    self.push_prop(PropValue::ScrollbarColor(crate::storage::RefSpec::new(sc)));
                }
                self
            }
            #[inline] pub fn will_change_custom(mut self, value: &str) -> Self {
                let h = crate::parser::spec_ast::parse_will_change_hint(value);
                self.push_prop(PropValue::CompositorHint(h));
                self
            }
            #[inline] pub fn scroll_m(mut self, u: impl TwUnit) -> Self { self.push_scroll_margin(0b1111, u.to_px()); self }
            #[inline] pub fn scroll_m_px(mut self, px: impl Px) -> Self { self.push_scroll_margin(0b1111, px.to_px_raw()); self }
            #[inline] pub fn scroll_mx(mut self, u: impl TwUnit) -> Self { self.push_scroll_margin(0b1010, u.to_px()); self }
            #[inline] pub fn scroll_mx_px(mut self, px: impl Px) -> Self { self.push_scroll_margin(0b1010, px.to_px_raw()); self }
            #[inline] pub fn scroll_my(mut self, u: impl TwUnit) -> Self { self.push_scroll_margin(0b0101, u.to_px()); self }
            #[inline] pub fn scroll_my_px(mut self, px: impl Px) -> Self { self.push_scroll_margin(0b0101, px.to_px_raw()); self }
            #[inline] pub fn scroll_mt(mut self, u: impl TwUnit) -> Self { self.push_scroll_margin(0b0001, u.to_px()); self }
            #[inline] pub fn scroll_mr(mut self, u: impl TwUnit) -> Self { self.push_scroll_margin(0b0010, u.to_px()); self }
            #[inline] pub fn scroll_mb(mut self, u: impl TwUnit) -> Self { self.push_scroll_margin(0b0100, u.to_px()); self }
            #[inline] pub fn scroll_ml(mut self, u: impl TwUnit) -> Self { self.push_scroll_margin(0b1000, u.to_px()); self }
            #[inline] pub fn scroll_ms(mut self, u: impl TwUnit) -> Self { self.push_scroll_margin(0x10 | 0b1000, u.to_px()); self }
            #[inline] pub fn scroll_me(mut self, u: impl TwUnit) -> Self { self.push_scroll_margin(0x20 | 0b0010, u.to_px()); self }
            #[inline] pub fn scroll_p(mut self, u: impl TwUnit) -> Self { self.push_scroll_padding(0b1111, u.to_px()); self }
            #[inline] pub fn scroll_p_px(mut self, px: impl Px) -> Self { self.push_scroll_padding(0b1111, px.to_px_raw()); self }
            #[inline] pub fn scroll_px(mut self, u: impl TwUnit) -> Self { self.push_scroll_padding(0b1010, u.to_px()); self }
            #[inline] pub fn scroll_px_px(mut self, px: impl Px) -> Self { self.push_scroll_padding(0b1010, px.to_px_raw()); self }
            #[inline] pub fn scroll_py(mut self, u: impl TwUnit) -> Self { self.push_scroll_padding(0b0101, u.to_px()); self }
            #[inline] pub fn scroll_py_px(mut self, px: impl Px) -> Self { self.push_scroll_padding(0b0101, px.to_px_raw()); self }
            #[inline] pub fn scroll_pt(mut self, u: impl TwUnit) -> Self { self.push_scroll_padding(0b0001, u.to_px()); self }
            #[inline] pub fn scroll_pr(mut self, u: impl TwUnit) -> Self { self.push_scroll_padding(0b0010, u.to_px()); self }
            #[inline] pub fn scroll_pb(mut self, u: impl TwUnit) -> Self { self.push_scroll_padding(0b0100, u.to_px()); self }
            #[inline] pub fn scroll_pl(mut self, u: impl TwUnit) -> Self { self.push_scroll_padding(0b1000, u.to_px()); self }
            #[inline] pub fn scroll_ps(mut self, u: impl TwUnit) -> Self { self.push_scroll_padding(0x10 | 0b1000, u.to_px()); self }
            #[inline] pub fn scroll_pe(mut self, u: impl TwUnit) -> Self { self.push_scroll_padding(0x20 | 0b0010, u.to_px()); self }

            // Glass presets
            #[inline] pub fn glass_sheet_dark(mut self) -> Self { let _ = apply_glass_preset_sink(&mut self, "glass-sheet-dark"); self }
            #[inline] pub fn glass_sheet_light(mut self) -> Self { let _ = apply_glass_preset_sink(&mut self, "glass-sheet-light"); self }
            #[inline] pub fn glass_sidebar(mut self) -> Self { let _ = apply_glass_preset_sink(&mut self, "glass-sidebar"); self }
            #[inline] pub fn glass_pane_dark(mut self) -> Self { let _ = apply_glass_preset_sink(&mut self, "glass-pane-dark"); self }
            #[inline] pub fn glass_pane_light(mut self) -> Self { let _ = apply_glass_preset_sink(&mut self, "glass-pane-light"); self }
            #[inline] pub fn glass_card_dark(mut self) -> Self { let _ = apply_glass_preset_sink(&mut self, "glass-card-dark"); self }
            #[inline] pub fn glass_card_light(mut self) -> Self { let _ = apply_glass_preset_sink(&mut self, "glass-card-light"); self }
            #[inline] pub fn glass_input_dark(mut self) -> Self { let _ = apply_glass_preset_sink(&mut self, "glass-input-dark"); self }
            #[inline] pub fn glass_input_light(mut self) -> Self { let _ = apply_glass_preset_sink(&mut self, "glass-input-light"); self }
        }
    };
}

impl_typography_motion_builders!(IssStyle);
impl_typography_motion_builders!(VariantBuilder);
