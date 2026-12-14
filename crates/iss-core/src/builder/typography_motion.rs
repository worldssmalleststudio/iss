//! Typed builder methods for typography, tables, transforms, transitions, animations, SVG, a11y, and interactivity.

use crate::color::IssColor;
use super::{apply_glass_preset_builder as apply_glass_preset_sink, BuilderStyleSink};
use crate::style::*;
use super::{Px, TwUnit, VariantBuilder};

macro_rules! impl_typography_motion_builders {
    ($target:ty) => {
        impl $target {
            op_fns! {
                // Typography (#58..#89)
                text_xs => StyleOp::FontSize { px: 12.0, paired_lh_idx: 1 };
                text_sm => StyleOp::FontSize { px: 14.0, paired_lh_idx: 2 };
                text_base => StyleOp::FontSize { px: 16.0, paired_lh_idx: 3 };
                text_lg => StyleOp::FontSize { px: 18.0, paired_lh_idx: 4 };
                text_xl => StyleOp::FontSize { px: 20.0, paired_lh_idx: 4 };
                text_2xl => StyleOp::FontSize { px: 24.0, paired_lh_idx: 5 };
                text_3xl => StyleOp::FontSize { px: 30.0, paired_lh_idx: 6 };
                text_4xl => StyleOp::FontSize { px: 36.0, paired_lh_idx: 7 };
                text_5xl => StyleOp::FontSize { px: 48.0, paired_lh_idx: 8 };
                text_6xl => StyleOp::FontSize { px: 60.0, paired_lh_idx: 8 };
                text_7xl => StyleOp::FontSize { px: 72.0, paired_lh_idx: 8 };
                text_8xl => StyleOp::FontSize { px: 96.0, paired_lh_idx: 8 };
                text_9xl => StyleOp::FontSize { px: 128.0, paired_lh_idx: 8 };
                leading_none => StyleOp::LineHeight(LineHeight::Relative(1.0));
                leading_tight => StyleOp::LineHeight(LineHeight::Relative(1.25));
                leading_snug => StyleOp::LineHeight(LineHeight::Relative(1.375));
                leading_normal => StyleOp::LineHeight(LineHeight::Relative(1.5));
                leading_relaxed => StyleOp::LineHeight(LineHeight::Relative(1.625));
                leading_loose => StyleOp::LineHeight(LineHeight::Relative(2.0));
                font_thin => StyleOp::FontWeight(FontWeight::Thin);
                font_extralight => StyleOp::FontWeight(FontWeight::ExtraLight);
                font_light => StyleOp::FontWeight(FontWeight::Light);
                font_normal => StyleOp::FontWeight(FontWeight::Normal);
                font_medium => StyleOp::FontWeight(FontWeight::Medium);
                font_semibold => StyleOp::FontWeight(FontWeight::Semibold);
                font_bold => StyleOp::FontWeight(FontWeight::Bold);
                font_extrabold => StyleOp::FontWeight(FontWeight::ExtraBold);
                font_black => StyleOp::FontWeight(FontWeight::Black);
                font_sans => StyleOp::FontFamily(FontFamily::Sans);
                font_serif => StyleOp::FontFamily(FontFamily::Serif);
                font_mono => StyleOp::FontFamily(FontFamily::Mono);
                antialiased => StyleOp::FontSmoothing(FontSmoothing::Antialiased);
                subpixel_antialiased => StyleOp::FontSmoothing(FontSmoothing::Subpixel);
                italic => StyleOp::FontStyle(FontStyle::Italic);
                not_italic => StyleOp::FontStyle(FontStyle::Normal);
                font_stretch_ultra_condensed => StyleOp::FontStretch(FontStretch::UltraCondensed);
                font_stretch_extra_condensed => StyleOp::FontStretch(FontStretch::ExtraCondensed);
                font_stretch_condensed => StyleOp::FontStretch(FontStretch::Condensed);
                font_stretch_semi_condensed => StyleOp::FontStretch(FontStretch::SemiCondensed);
                font_stretch_normal => StyleOp::FontStretch(FontStretch::Normal);
                font_stretch_semi_expanded => StyleOp::FontStretch(FontStretch::SemiExpanded);
                font_stretch_expanded => StyleOp::FontStretch(FontStretch::Expanded);
                font_stretch_extra_expanded => StyleOp::FontStretch(FontStretch::ExtraExpanded);
                font_stretch_ultra_expanded => StyleOp::FontStretch(FontStretch::UltraExpanded);
                normal_nums => StyleOp::FontVariantNumeric(FontVariantNumeric::NORMAL);
                ordinal => StyleOp::FontVariantNumeric(FontVariantNumeric::ORDINAL);
                slashed_zero => StyleOp::FontVariantNumeric(FontVariantNumeric::SLASHED_ZERO);
                lining_nums => StyleOp::FontVariantNumeric(FontVariantNumeric::LINING_NUMS);
                oldstyle_nums => StyleOp::FontVariantNumeric(FontVariantNumeric::OLDSTYLE_NUMS);
                proportional_nums => StyleOp::FontVariantNumeric(FontVariantNumeric::PROPORTIONAL_NUMS);
                tabular_nums => StyleOp::FontVariantNumeric(FontVariantNumeric::TABULAR_NUMS);
                diagonal_fractions => StyleOp::FontVariantNumeric(FontVariantNumeric::DIAGONAL_FRACTIONS);
                stacked_fractions => StyleOp::FontVariantNumeric(FontVariantNumeric::STACKED_FRACTIONS);
                tracking_tighter => StyleOp::LetterSpacing(LetterSpacing::Em(-0.05));
                tracking_tight => StyleOp::LetterSpacing(LetterSpacing::Em(-0.025));
                tracking_normal => StyleOp::LetterSpacing(LetterSpacing::Em(0.0));
                tracking_wide => StyleOp::LetterSpacing(LetterSpacing::Em(0.025));
                tracking_wider => StyleOp::LetterSpacing(LetterSpacing::Em(0.05));
                tracking_widest => StyleOp::LetterSpacing(LetterSpacing::Em(0.1));
                line_clamp_1 => StyleOp::LineClamp(LineClamp::Lines(1));
                line_clamp_2 => StyleOp::LineClamp(LineClamp::Lines(2));
                line_clamp_3 => StyleOp::LineClamp(LineClamp::Lines(3));
                line_clamp_4 => StyleOp::LineClamp(LineClamp::Lines(4));
                line_clamp_5 => StyleOp::LineClamp(LineClamp::Lines(5));
                line_clamp_6 => StyleOp::LineClamp(LineClamp::Lines(6));
                line_clamp_none => StyleOp::LineClamp(LineClamp::None);
                list_none => StyleOp::ListStyleType(ListStyleType::None);
                list_disc => StyleOp::ListStyleType(ListStyleType::Disc);
                list_decimal => StyleOp::ListStyleType(ListStyleType::Decimal);
                list_inside => StyleOp::ListStylePosition(ListStylePosition::Inside);
                list_outside => StyleOp::ListStylePosition(ListStylePosition::Outside);
                list_image_none => StyleOp::ListStyleImage(ListStyleImage::None);
                text_left => StyleOp::TextAlign(TextAlign::Left);
                text_center => StyleOp::TextAlign(TextAlign::Center);
                text_right => StyleOp::TextAlign(TextAlign::Right);
                text_justify => StyleOp::TextAlign(TextAlign::Justify);
                text_start => StyleOp::TextAlign(TextAlign::Start);
                text_end => StyleOp::TextAlign(TextAlign::End);
                text_inherit => StyleOp::TextColorKeyword(TextColorKeyword::Inherit);
                text_current => StyleOp::TextColorKeyword(TextColorKeyword::Current);
                text_transparent => StyleOp::TextColor(IssColor::TRANSPARENT);
                underline => StyleOp::TextDecorationLine(TextDecorationLine::UNDERLINE);
                overline => StyleOp::TextDecorationLine(TextDecorationLine::OVERLINE);
                line_through => StyleOp::TextDecorationLine(TextDecorationLine::LINE_THROUGH);
                no_underline => StyleOp::TextDecorationLine(TextDecorationLine::NONE);
                decoration_inherit => StyleOp::TextDecorationColor(DecorationColor::Inherit);
                decoration_current => StyleOp::TextDecorationColor(DecorationColor::Current);
                decoration_transparent => StyleOp::TextDecorationColor(DecorationColor::Color(IssColor::TRANSPARENT));
                decoration_solid => StyleOp::TextDecorationStyle(TextDecorationStyle::Solid);
                decoration_double => StyleOp::TextDecorationStyle(TextDecorationStyle::Double);
                decoration_dotted => StyleOp::TextDecorationStyle(TextDecorationStyle::Dotted);
                decoration_dashed => StyleOp::TextDecorationStyle(TextDecorationStyle::Dashed);
                decoration_wavy => StyleOp::TextDecorationStyle(TextDecorationStyle::Wavy);
                decoration_auto => StyleOp::TextDecorationThickness(TextDecorationThickness::Auto);
                decoration_from_font => StyleOp::TextDecorationThickness(TextDecorationThickness::FromFont);
                decoration_0 => StyleOp::TextDecorationThickness(TextDecorationThickness::Px(0.0));
                decoration_1 => StyleOp::TextDecorationThickness(TextDecorationThickness::Px(1.0));
                decoration_2 => StyleOp::TextDecorationThickness(TextDecorationThickness::Px(2.0));
                decoration_4 => StyleOp::TextDecorationThickness(TextDecorationThickness::Px(4.0));
                decoration_8 => StyleOp::TextDecorationThickness(TextDecorationThickness::Px(8.0));
                underline_offset_auto => StyleOp::TextUnderlineOffset(TextUnderlineOffset::Auto);
                underline_offset_0 => StyleOp::TextUnderlineOffset(TextUnderlineOffset::Px(0.0));
                underline_offset_1 => StyleOp::TextUnderlineOffset(TextUnderlineOffset::Px(1.0));
                underline_offset_2 => StyleOp::TextUnderlineOffset(TextUnderlineOffset::Px(2.0));
                underline_offset_4 => StyleOp::TextUnderlineOffset(TextUnderlineOffset::Px(4.0));
                underline_offset_8 => StyleOp::TextUnderlineOffset(TextUnderlineOffset::Px(8.0));
                uppercase => StyleOp::TextTransform(TextTransform::Uppercase);
                lowercase => StyleOp::TextTransform(TextTransform::Lowercase);
                capitalize => StyleOp::TextTransform(TextTransform::Capitalize);
                normal_case => StyleOp::TextTransform(TextTransform::None);
                text_ellipsis => StyleOp::TextOverflow(TextOverflow::Ellipsis);
                text_clip => StyleOp::TextOverflow(TextOverflow::Clip);
                text_wrap => StyleOp::TextWrap(TextWrap::Wrap);
                text_nowrap => StyleOp::TextWrap(TextWrap::Nowrap);
                text_balance => StyleOp::TextWrap(TextWrap::Balance);
                text_pretty => StyleOp::TextWrap(TextWrap::Pretty);
                tab_size_0 => StyleOp::TabSize(0);
                tab_size_2 => StyleOp::TabSize(2);
                tab_size_4 => StyleOp::TabSize(4);
                tab_size_8 => StyleOp::TabSize(8);
                align_baseline => StyleOp::VerticalAlign(VerticalAlign::Baseline);
                align_top => StyleOp::VerticalAlign(VerticalAlign::Top);
                align_middle => StyleOp::VerticalAlign(VerticalAlign::Middle);
                align_bottom => StyleOp::VerticalAlign(VerticalAlign::Bottom);
                align_text_top => StyleOp::VerticalAlign(VerticalAlign::TextTop);
                align_text_bottom => StyleOp::VerticalAlign(VerticalAlign::TextBottom);
                align_sub => StyleOp::VerticalAlign(VerticalAlign::Sub);
                align_super => StyleOp::VerticalAlign(VerticalAlign::Super);
                whitespace_normal => StyleOp::WhiteSpace(WhiteSpace::Normal);
                whitespace_nowrap => StyleOp::WhiteSpace(WhiteSpace::Nowrap);
                whitespace_pre => StyleOp::WhiteSpace(WhiteSpace::Pre);
                whitespace_pre_line => StyleOp::WhiteSpace(WhiteSpace::PreLine);
                whitespace_pre_wrap => StyleOp::WhiteSpace(WhiteSpace::PreWrap);
                whitespace_break_spaces => StyleOp::WhiteSpace(WhiteSpace::BreakSpaces);
                break_normal => StyleOp::WordBreak(WordBreak::Normal);
                break_all => StyleOp::WordBreak(WordBreak::All);
                break_keep => StyleOp::WordBreak(WordBreak::Keep);
                wrap_normal => StyleOp::OverflowWrap(OverflowWrap::Normal);
                wrap_break_word => StyleOp::OverflowWrap(OverflowWrap::BreakWord);
                break_words => StyleOp::OverflowWrap(OverflowWrap::BreakWord);
                wrap_anywhere => StyleOp::OverflowWrap(OverflowWrap::Anywhere);
                hyphens_none => StyleOp::Hyphens(Hyphens::None);
                hyphens_manual => StyleOp::Hyphens(Hyphens::Manual);
                hyphens_auto => StyleOp::Hyphens(Hyphens::Auto);
                content_none => StyleOp::ContentValue(ContentValue::None);
                // Section 10: Tables (#140..#143)
                border_collapse => StyleOp::BorderCollapse(BorderCollapse::Collapse);
                border_separate => StyleOp::BorderCollapse(BorderCollapse::Separate);
                table_auto => StyleOp::TableLayout(TableLayout::Auto);
                table_fixed => StyleOp::TableLayout(TableLayout::Fixed);
                caption_top => StyleOp::CaptionSide(CaptionSide::Top);
                caption_bottom => StyleOp::CaptionSide(CaptionSide::Bottom);

                // Section 12: Transforms & Zoom (#150..#160)
                backface_visible => StyleOp::BackfaceVisibility(BackfaceVisibility::Visible);
                backface_hidden => StyleOp::BackfaceVisibility(BackfaceVisibility::Hidden);
                perspective_dramatic => StyleOp::Perspective(100.0);
                perspective_near => StyleOp::Perspective(300.0);
                perspective_normal => StyleOp::Perspective(500.0);
                perspective_midrange => StyleOp::Perspective(800.0);
                perspective_distant => StyleOp::Perspective(1200.0);
                perspective_none => StyleOp::PerspectiveNone;
                perspective_origin_center => StyleOp::PerspectiveOriginPreset(BgPositionPreset::Center);
                perspective_origin_top => StyleOp::PerspectiveOriginPreset(BgPositionPreset::Top);
                perspective_origin_top_right => StyleOp::PerspectiveOriginPreset(BgPositionPreset::TopRight);
                perspective_origin_right => StyleOp::PerspectiveOriginPreset(BgPositionPreset::Right);
                perspective_origin_bottom_right => StyleOp::PerspectiveOriginPreset(BgPositionPreset::BottomRight);
                perspective_origin_bottom => StyleOp::PerspectiveOriginPreset(BgPositionPreset::Bottom);
                perspective_origin_bottom_left => StyleOp::PerspectiveOriginPreset(BgPositionPreset::BottomLeft);
                perspective_origin_left => StyleOp::PerspectiveOriginPreset(BgPositionPreset::Left);
                perspective_origin_top_left => StyleOp::PerspectiveOriginPreset(BgPositionPreset::TopLeft);
                rotate_none => StyleOp::RotateNone;
                scale_none => StyleOp::ScaleNone;
                scale_3d => StyleOp::Scale3d;
                transform_none => StyleOp::TransformNone;
                transform_gpu => StyleOp::TransformGpu;
                transform_cpu => StyleOp::TransformCpu;
                transform_3d => StyleOp::TransformStyle(TransformStyle::Preserve3d);
                transform_flat => StyleOp::TransformStyle(TransformStyle::Flat);
                origin_center => StyleOp::TransformOriginPreset(BgPositionPreset::Center);
                origin_top => StyleOp::TransformOriginPreset(BgPositionPreset::Top);
                origin_top_right => StyleOp::TransformOriginPreset(BgPositionPreset::TopRight);
                origin_right => StyleOp::TransformOriginPreset(BgPositionPreset::Right);
                origin_bottom_right => StyleOp::TransformOriginPreset(BgPositionPreset::BottomRight);
                origin_bottom => StyleOp::TransformOriginPreset(BgPositionPreset::Bottom);
                origin_bottom_left => StyleOp::TransformOriginPreset(BgPositionPreset::BottomLeft);
                origin_left => StyleOp::TransformOriginPreset(BgPositionPreset::Left);
                origin_top_left => StyleOp::TransformOriginPreset(BgPositionPreset::TopLeft);
                translate_none => StyleOp::TranslateNone;
                translate_3d => StyleOp::Translate3d;
                translate_full => StyleOp::Translate(BgCoord::Percent(100.0));
                translate_x_full => StyleOp::TranslateX(BgCoord::Percent(100.0));
                translate_y_full => StyleOp::TranslateY(BgCoord::Percent(100.0));
                translate_px => StyleOp::Translate(BgCoord::Px(1.0));
                translate_x_px_1 => StyleOp::TranslateX(BgCoord::Px(1.0));
                translate_y_px_1 => StyleOp::TranslateY(BgCoord::Px(1.0));
                zoom_normal => StyleOp::ZoomNormal;
            }

            #[inline]
            pub fn outline(mut self) -> Self {
                self.push_op_with_order(StyleOp::OutlineStyle(OutlineStyle::Solid), PropertyOrder::OUTLINE_SHORTHAND);
                self.push_op_with_order(StyleOp::OutlineWidth(1.0), PropertyOrder::OUTLINE_SHORTHAND);
                self
            }
            #[inline] pub fn outline_w(mut self, px: impl Px) -> Self { self.push_op(StyleOp::OutlineWidth(px.to_px_raw())); self }
            #[inline] pub fn outline_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::OutlineColor(OutlineColor::Color(c))); self }
            #[inline] pub fn outline_offset(mut self, px: impl Px) -> Self { self.push_op(StyleOp::OutlineOffset(px.to_px_raw())); self }
            #[inline] pub fn outline_offset_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::OutlineOffset(px.to_px_raw())); self }

            // Section 9: Filters & Backdrop Filters (#120..#139)
            op_fns! {
                filter_none => StyleOp::FilterNone;
                blur_none => StyleOp::FilterBlurNone;
                blur_xs => StyleOp::FilterBlur(4.0);
                blur_sm => StyleOp::FilterBlur(8.0);
                blur_md => StyleOp::FilterBlur(12.0);
                blur_lg => StyleOp::FilterBlur(16.0);
                blur_xl => StyleOp::FilterBlur(24.0);
                blur_2xl => StyleOp::FilterBlur(40.0);
                blur_3xl => StyleOp::FilterBlur(64.0);
                drop_shadow_none => StyleOp::FilterDropShadow(DropShadowPreset::None);
                drop_shadow_xs => StyleOp::FilterDropShadow(DropShadowPreset::Xs);
                drop_shadow_sm => StyleOp::FilterDropShadow(DropShadowPreset::Sm);
                drop_shadow_md => StyleOp::FilterDropShadow(DropShadowPreset::Md);
                drop_shadow_lg => StyleOp::FilterDropShadow(DropShadowPreset::Lg);
                drop_shadow_xl => StyleOp::FilterDropShadow(DropShadowPreset::Xl);
                drop_shadow_2xl => StyleOp::FilterDropShadow(DropShadowPreset::TwoXl);
                drop_shadow_initial => StyleOp::FilterDropShadowColor(ShadowColor::Initial);
                drop_shadow_inherit => StyleOp::FilterDropShadowColor(ShadowColor::Inherit);
                drop_shadow_current => StyleOp::FilterDropShadowColor(ShadowColor::Current);
                drop_shadow_transparent => StyleOp::FilterDropShadowColor(ShadowColor::Color(IssColor::TRANSPARENT));
                grayscale => StyleOp::FilterGrayscale(1.0);
                grayscale_0 => StyleOp::FilterGrayscale(0.0);
                invert => StyleOp::FilterInvert(1.0);
                invert_0 => StyleOp::FilterInvert(0.0);
                sepia => StyleOp::FilterSepia(1.0);
                sepia_0 => StyleOp::FilterSepia(0.0);
                backdrop_filter_none => StyleOp::BackdropFilterNone;
                backdrop_blur_none => StyleOp::BackdropBlurNone;
                backdrop_blur_xs => StyleOp::BackdropBlur(4.0);
                backdrop_blur_sm => StyleOp::BackdropBlur(8.0);
                backdrop_blur_md => StyleOp::BackdropBlur(12.0);
                backdrop_blur_lg => StyleOp::BackdropBlur(16.0);
                backdrop_blur_xl => StyleOp::BackdropBlur(24.0);
                backdrop_blur_2xl => StyleOp::BackdropBlur(40.0);
                backdrop_blur_3xl => StyleOp::BackdropBlur(64.0);
                backdrop_grayscale => StyleOp::BackdropGrayscale(1.0);
                backdrop_grayscale_0 => StyleOp::BackdropGrayscale(0.0);
                backdrop_invert => StyleOp::BackdropInvert(1.0);
                backdrop_invert_0 => StyleOp::BackdropInvert(0.0);
                backdrop_sepia => StyleOp::BackdropSepia(1.0);
                backdrop_sepia_0 => StyleOp::BackdropSepia(0.0);
            }

            #[inline] pub fn filter_raw(mut self, raw: &str) -> Self { self.set_text_str(TextStrSlot::FilterCustom, raw); self }
            #[inline] pub fn blur_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::FilterBlur(px.to_px_raw())); self }
            #[inline] pub fn brightness(mut self, pct: u16) -> Self { self.push_op(StyleOp::FilterBrightness(f32::from(pct) / 100.0)); self }
            #[inline] pub fn brightness_factor(mut self, factor: f32) -> Self { self.push_op(StyleOp::FilterBrightness(factor.max(0.0))); self }
            #[inline] pub fn contrast(mut self, pct: u16) -> Self { self.push_op(StyleOp::FilterContrast(f32::from(pct) / 100.0)); self }
            #[inline] pub fn contrast_factor(mut self, factor: f32) -> Self { self.push_op(StyleOp::FilterContrast(factor.max(0.0))); self }
            #[inline] pub fn drop_shadow_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::FilterDropShadowColor(ShadowColor::Color(c))); self }
            #[inline] pub fn drop_shadow_alpha(mut self, pct: f32) -> Self { self.push_op(StyleOp::FilterDropShadowAlpha((pct / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn drop_shadow_custom(mut self, dx: f32, dy: f32, blur: f32, color: IssColor) -> Self {
                self.push_op(StyleOp::FilterDropShadowCustom(CompactShadow::from_px(dx, dy, blur, 0.0, color)));
                self
            }
            #[inline] pub fn grayscale_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::FilterGrayscale((pct / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn hue_rotate(mut self, deg: f32) -> Self { self.push_op(StyleOp::FilterHueRotate(deg)); self }
            #[inline] pub fn invert_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::FilterInvert((pct / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn saturate(mut self, pct: u16) -> Self { self.push_op(StyleOp::FilterSaturate(f32::from(pct) / 100.0)); self }
            #[inline] pub fn saturate_factor(mut self, factor: f32) -> Self { self.push_op(StyleOp::FilterSaturate(factor.max(0.0))); self }
            #[inline] pub fn sepia_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::FilterSepia((pct / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn backdrop_filter_raw(mut self, raw: &str) -> Self { self.set_text_str(TextStrSlot::BackdropFilterCustom, raw); self }
            #[inline] pub fn backdrop_blur_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::BackdropBlur(px.to_px_raw())); self }
            #[inline] pub fn backdrop_brightness(mut self, pct: u16) -> Self { self.push_op(StyleOp::BackdropBrightness(f32::from(pct) / 100.0)); self }
            #[inline] pub fn backdrop_brightness_factor(mut self, factor: f32) -> Self { self.push_op(StyleOp::BackdropBrightness(factor.max(0.0))); self }
            #[inline] pub fn backdrop_contrast(mut self, pct: u16) -> Self { self.push_op(StyleOp::BackdropContrast(f32::from(pct) / 100.0)); self }
            #[inline] pub fn backdrop_contrast_factor(mut self, factor: f32) -> Self { self.push_op(StyleOp::BackdropContrast(factor.max(0.0))); self }
            #[inline] pub fn backdrop_grayscale_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::BackdropGrayscale((pct / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn backdrop_hue_rotate(mut self, deg: f32) -> Self { self.push_op(StyleOp::BackdropHueRotate(deg)); self }
            #[inline] pub fn backdrop_invert_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::BackdropInvert((pct / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn backdrop_opacity(mut self, pct: u16) -> Self { self.push_op(StyleOp::BackdropOpacity((f32::from(pct) / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn backdrop_opacity_factor(mut self, factor: f32) -> Self { self.push_op(StyleOp::BackdropOpacity(factor.clamp(0.0, 1.0))); self }
            #[inline] pub fn backdrop_saturate(mut self, pct: u16) -> Self { self.push_op(StyleOp::BackdropSaturate(f32::from(pct) / 100.0)); self }
            #[inline] pub fn backdrop_saturate_factor(mut self, factor: f32) -> Self { self.push_op(StyleOp::BackdropSaturate(factor.max(0.0))); self }
            #[inline] pub fn backdrop_sepia_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::BackdropSepia((pct / 100.0).clamp(0.0, 1.0))); self }

            impl_border_side_group!(border, border_0, border_2, border_4, border_8, border_w, 0b1111);
            impl_border_side_group!(border_t, border_t_0, border_t_2, border_t_4, border_t_8, border_t_w, 0b0001);
            impl_border_side_group!(border_r, border_r_0, border_r_2, border_r_4, border_r_8, border_r_w, 0b0010);
            impl_border_side_group!(border_b, border_b_0, border_b_2, border_b_4, border_b_8, border_b_w, 0b0100);
            impl_border_side_group!(border_l, border_l_0, border_l_2, border_l_4, border_l_8, border_l_w, 0b1000);
            impl_border_side_group!(border_x, border_x_0, border_x_2, border_x_4, border_x_8, border_x_w, 0b1010);
            impl_border_side_group!(border_y, border_y_0, border_y_2, border_y_4, border_y_8, border_y_w, 0b0101);
            impl_border_logical_group!(border_s, border_s_0, border_s_2, border_s_4, border_s_8, border_s_w, 0b0001);
            impl_border_logical_group!(border_e, border_e_0, border_e_2, border_e_4, border_e_8, border_e_w, 0b0010);

            #[inline] pub fn border_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::BorderColor(c)); self }
            #[inline] pub fn border_t_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::BorderSideColor { mask: 0b0001, color: c }); self }
            #[inline] pub fn border_r_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::BorderSideColor { mask: 0b0010, color: c }); self }
            #[inline] pub fn border_b_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::BorderSideColor { mask: 0b0100, color: c }); self }
            #[inline] pub fn border_l_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::BorderSideColor { mask: 0b1000, color: c }); self }
            #[inline] pub fn border_x_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::BorderSideColor { mask: 0b1010, color: c }); self }
            #[inline] pub fn border_y_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::BorderSideColor { mask: 0b0101, color: c }); self }
            #[inline] pub fn border_s_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::BorderSideColorLogical { mask: 0b0001, color: c }); self }
            #[inline] pub fn border_e_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::BorderSideColorLogical { mask: 0b0010, color: c }); self }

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

            #[inline] pub fn ring_w(mut self, px: impl Px) -> Self { self.push_op(StyleOp::RingWidth(px.to_px_raw())); self }
            #[inline] pub fn ring_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::RingColor(c)); self }
            #[inline] pub fn inset_ring_w(mut self, px: impl Px) -> Self { self.push_op(StyleOp::InsetRingWidth(px.to_px_raw())); self }
            #[inline] pub fn inset_ring_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::InsetRingColor(ShadowColor::Color(c))); self }
            #[inline] pub fn shadow_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::ShadowColor(ShadowColor::Color(c))); self }
            #[inline] pub fn shadow_alpha(mut self, pct: f32) -> Self { self.push_op(StyleOp::ShadowAlpha((pct / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn shadow_custom(mut self, dx: f32, dy: f32, blur: f32, spread: f32, color: IssColor) -> Self {
                self.push_op(StyleOp::ShadowCustom(CompactShadow::from_px(dx, dy, blur, spread, color)));
                self
            }
            #[inline] pub fn inset_shadow_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::InsetShadowColor(ShadowColor::Color(c))); self }
            #[inline] pub fn inset_shadow_alpha(mut self, pct: f32) -> Self { self.push_op(StyleOp::InsetShadowAlpha((pct / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn inset_shadow_custom(mut self, dx: f32, dy: f32, blur: f32, spread: f32, color: IssColor) -> Self {
                self.push_op(StyleOp::InsetShadowCustom(CompactShadow::from_px(dx, dy, blur, spread, color)));
                self
            }
            #[inline] pub fn text_shadow_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::TextShadowColor(ShadowColor::Color(c))); self }
            #[inline] pub fn text_shadow_alpha(mut self, pct: f32) -> Self { self.push_op(StyleOp::TextShadowAlpha((pct / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn text_shadow_custom(mut self, dx: f32, dy: f32, blur: f32, color: IssColor) -> Self {
                self.push_op(StyleOp::TextShadowCustom(CompactShadow::from_px(dx, dy, blur, 0.0, color)));
                self
            }
            #[inline] pub fn mask_position(mut self, x: BgCoord, y: BgCoord) -> Self { self.push_op(StyleOp::MaskPosX(x)); self.push_op(StyleOp::MaskPosY(y)); self }
            #[inline] pub fn mask_size(mut self, w: BgSizeDim, h: BgSizeDim) -> Self { self.push_op(StyleOp::MaskSizeX(w)); self.push_op(StyleOp::MaskSizeY(h)); self }
            #[inline] pub fn mask_size_px(mut self, w: impl Px, h: impl Px) -> Self { self.push_op(StyleOp::MaskSizeX(BgSizeDim::Px(w.to_px_raw()))); self.push_op(StyleOp::MaskSizeY(BgSizeDim::Px(h.to_px_raw()))); self }
            #[inline] pub fn mask_linear_deg(mut self, deg: f32) -> Self { self.push_op(StyleOp::MaskLinearAngle(deg)); self }
            #[inline] pub fn mask_conic_deg(mut self, deg: f32) -> Self { self.push_op(StyleOp::MaskConicAngle(deg)); self }
            #[inline] pub fn mask_radial_at(mut self, x: BgCoord, y: BgCoord) -> Self { self.push_op(StyleOp::MaskRadialAtX(x)); self.push_op(StyleOp::MaskRadialAtY(y)); self }
            #[inline] pub fn mask_radial_at_top_left(self) -> Self { self.mask_radial_at(BgCoord::Percent(0.0), BgCoord::Percent(0.0)) }
            #[inline] pub fn mask_radial_at_top(self) -> Self { self.mask_radial_at(BgCoord::Percent(50.0), BgCoord::Percent(0.0)) }
            #[inline] pub fn mask_radial_at_top_right(self) -> Self { self.mask_radial_at(BgCoord::Percent(100.0), BgCoord::Percent(0.0)) }
            #[inline] pub fn mask_radial_at_left(self) -> Self { self.mask_radial_at(BgCoord::Percent(0.0), BgCoord::Percent(50.0)) }
            #[inline] pub fn mask_radial_at_center(self) -> Self { self.mask_radial_at(BgCoord::Percent(50.0), BgCoord::Percent(50.0)) }
            #[inline] pub fn mask_radial_at_right(self) -> Self { self.mask_radial_at(BgCoord::Percent(100.0), BgCoord::Percent(50.0)) }
            #[inline] pub fn mask_radial_at_bottom_left(self) -> Self { self.mask_radial_at(BgCoord::Percent(0.0), BgCoord::Percent(100.0)) }
            #[inline] pub fn mask_radial_at_bottom(self) -> Self { self.mask_radial_at(BgCoord::Percent(50.0), BgCoord::Percent(100.0)) }
            #[inline] pub fn mask_radial_at_bottom_right(self) -> Self { self.mask_radial_at(BgCoord::Percent(100.0), BgCoord::Percent(100.0)) }
            #[inline] pub fn mask_image_raw(mut self, raw: &str) -> Self { self.set_text_str(TextStrSlot::MaskImageCustom, raw); self }
            #[inline] pub fn mask_t_from_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 0, is_to: false, is_px: false, val: pct }); self }
            #[inline] pub fn mask_t_to_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 0, is_to: true, is_px: false, val: pct }); self }
            #[inline] pub fn mask_t_from_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 0, is_to: false, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_t_to_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 0, is_to: true, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_t_from_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: 1 << 0, is_to: false, color: c }); self }
            #[inline] pub fn mask_t_to_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: 1 << 0, is_to: true, color: c }); self }
            #[inline] pub fn mask_r_from_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 1, is_to: false, is_px: false, val: pct }); self }
            #[inline] pub fn mask_r_to_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 1, is_to: true, is_px: false, val: pct }); self }
            #[inline] pub fn mask_r_from_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 1, is_to: false, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_r_to_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 1, is_to: true, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_r_from_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: 1 << 1, is_to: false, color: c }); self }
            #[inline] pub fn mask_r_to_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: 1 << 1, is_to: true, color: c }); self }
            #[inline] pub fn mask_b_from_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 2, is_to: false, is_px: false, val: pct }); self }
            #[inline] pub fn mask_b_to_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 2, is_to: true, is_px: false, val: pct }); self }
            #[inline] pub fn mask_b_from_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 2, is_to: false, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_b_to_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 2, is_to: true, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_b_from_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: 1 << 2, is_to: false, color: c }); self }
            #[inline] pub fn mask_b_to_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: 1 << 2, is_to: true, color: c }); self }
            #[inline] pub fn mask_l_from_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 3, is_to: false, is_px: false, val: pct }); self }
            #[inline] pub fn mask_l_to_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 3, is_to: true, is_px: false, val: pct }); self }
            #[inline] pub fn mask_l_from_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 3, is_to: false, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_l_to_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 3, is_to: true, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_l_from_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: 1 << 3, is_to: false, color: c }); self }
            #[inline] pub fn mask_l_to_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: 1 << 3, is_to: true, color: c }); self }
            #[inline] pub fn mask_x_from_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: (1 << 1) | (1 << 3), is_to: false, is_px: false, val: pct }); self }
            #[inline] pub fn mask_x_to_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: (1 << 1) | (1 << 3), is_to: true, is_px: false, val: pct }); self }
            #[inline] pub fn mask_x_from_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: (1 << 1) | (1 << 3), is_to: false, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_x_to_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: (1 << 1) | (1 << 3), is_to: true, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_x_from_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: (1 << 1) | (1 << 3), is_to: false, color: c }); self }
            #[inline] pub fn mask_x_to_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: (1 << 1) | (1 << 3), is_to: true, color: c }); self }
            #[inline] pub fn mask_y_from_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: (1 << 0) | (1 << 2), is_to: false, is_px: false, val: pct }); self }
            #[inline] pub fn mask_y_to_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: (1 << 0) | (1 << 2), is_to: true, is_px: false, val: pct }); self }
            #[inline] pub fn mask_y_from_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: (1 << 0) | (1 << 2), is_to: false, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_y_to_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: (1 << 0) | (1 << 2), is_to: true, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_y_from_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: (1 << 0) | (1 << 2), is_to: false, color: c }); self }
            #[inline] pub fn mask_y_to_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: (1 << 0) | (1 << 2), is_to: true, color: c }); self }
            #[inline] pub fn mask_linear_from_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 4, is_to: false, is_px: false, val: pct }); self }
            #[inline] pub fn mask_linear_to_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 4, is_to: true, is_px: false, val: pct }); self }
            #[inline] pub fn mask_linear_from_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 4, is_to: false, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_linear_to_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 4, is_to: true, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_linear_from_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: 1 << 4, is_to: false, color: c }); self }
            #[inline] pub fn mask_linear_to_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: 1 << 4, is_to: true, color: c }); self }
            #[inline] pub fn mask_radial_from_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 5, is_to: false, is_px: false, val: pct }); self }
            #[inline] pub fn mask_radial_to_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 5, is_to: true, is_px: false, val: pct }); self }
            #[inline] pub fn mask_radial_from_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 5, is_to: false, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_radial_to_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 5, is_to: true, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_radial_from_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: 1 << 5, is_to: false, color: c }); self }
            #[inline] pub fn mask_radial_to_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: 1 << 5, is_to: true, color: c }); self }
            #[inline] pub fn mask_conic_from_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 6, is_to: false, is_px: false, val: pct }); self }
            #[inline] pub fn mask_conic_to_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 6, is_to: true, is_px: false, val: pct }); self }
            #[inline] pub fn mask_conic_from_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 6, is_to: false, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_conic_to_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 6, is_to: true, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_conic_from_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: 1 << 6, is_to: false, color: c }); self }
            #[inline] pub fn mask_conic_to_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: 1 << 6, is_to: true, color: c }); self }
            #[inline] pub fn divide_y_w(mut self, px: impl Px) -> Self { self.push_op(StyleOp::DivideY(px.to_px_raw())); self }
            #[inline] pub fn divide_x_w(mut self, px: impl Px) -> Self { self.push_op(StyleOp::DivideX(px.to_px_raw())); self }
            #[inline] pub fn divide_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::DivideColor(c)); self }

            #[inline] pub fn text_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::FontSize { px: px.to_px_raw(), paired_lh_idx: 0 }); self }
            #[inline] pub fn leading(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::LineHeight(LineHeight::Absolute(u.to_px()))); self }
            #[inline] pub fn leading_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::LineHeight(LineHeight::Absolute(px.to_px_raw()))); self }
            #[inline] pub fn leading_rel(mut self, factor: f32) -> Self { self.push_op(StyleOp::LineHeight(LineHeight::Relative(factor))); self }
            #[inline] pub fn text_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::TextColor(c)); self }
            #[inline] pub fn color(self, c: IssColor) -> Self { self.text_color(c) }
            #[inline] pub fn font_weight_num(mut self, weight: u16) -> Self { self.push_op(StyleOp::FontWeight(FontWeight::Custom(weight))); self }
            #[inline] pub fn font_stretch_pct(mut self, pct: u16) -> Self { self.push_op(StyleOp::FontStretch(FontStretch::Percent(pct))); self }
            #[inline] pub fn font_family_custom(mut self, family: &str) -> Self { self.set_text_str(TextStrSlot::FontFamilyCustom, family); self }
            #[inline] pub fn font_feature_settings(mut self, features: &str) -> Self { self.set_text_str(TextStrSlot::FontFeatureSettings, features); self }
            #[inline] pub fn tracking_em(mut self, em: f32) -> Self { self.push_op(StyleOp::LetterSpacing(LetterSpacing::Em(em))); self }
            #[inline] pub fn tracking_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::LetterSpacing(LetterSpacing::Px(px.to_px_raw()))); self }
            #[inline] pub fn line_clamp(mut self, lines: u16) -> Self { self.push_op(StyleOp::LineClamp(LineClamp::Lines(lines.max(1)))); self }
            #[inline] pub fn list_type_custom(mut self, marker: &str) -> Self { self.set_text_str(TextStrSlot::ListStyleTypeCustom, marker); self }
            #[inline] pub fn list_image(mut self, image: &str) -> Self { self.set_text_str(TextStrSlot::ListStyleImage, image); self }
            #[inline] pub fn decoration_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::TextDecorationColor(DecorationColor::Color(c))); self }
            #[inline] pub fn decoration_thickness_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::TextDecorationThickness(TextDecorationThickness::Px(px.to_px_raw()))); self }
            #[inline] pub fn underline_offset_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::TextUnderlineOffset(TextUnderlineOffset::Px(px.to_px_raw()))); self }
            #[inline] pub fn indent(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::TextIndent(u.to_px())); self }
            #[inline] pub fn indent_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::TextIndent(px.to_px_raw())); self }
            #[inline] pub fn tab_size(mut self, n: u8) -> Self { self.push_op(StyleOp::TabSize(n)); self }
            #[inline] pub fn tab(mut self, n: u8) -> Self { self.push_op(StyleOp::TabSize(n)); self }
            #[inline] pub fn align_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::VerticalAlign(VerticalAlign::Px(px.to_px_raw()))); self }
            #[inline]
            pub fn content_str(mut self, s: &str) -> Self {
                if s.is_empty() {
                    self.push_op(StyleOp::ContentValue(ContentValue::Text));
                } else {
                    self.set_text_str(TextStrSlot::Content, s);
                }
                self
            }
            #[inline]
            pub fn truncate(mut self) -> Self {
                self.push_op_with_order(
                    StyleOp::OverflowX(Overflow::Hidden),
                    crate::style::PropertyOrder::OVERFLOW_ALL,
                );
                self.push_op_with_order(
                    StyleOp::OverflowY(Overflow::Hidden),
                    crate::style::PropertyOrder::OVERFLOW_ALL,
                );
                self.push_op(StyleOp::Truncate);
                self
            }
            #[inline]
            pub fn text_truncate(self) -> Self {
                self.truncate()
            }
            #[inline] pub fn content(self, s: &str) -> Self { self.content_str(s) }

            // Section 10: Tables parameterized builders
            #[inline] pub fn border_spacing(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::BorderSpacing(u.to_px())); self }
            #[inline] pub fn border_spacing_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::BorderSpacing(px.to_px_raw())); self }
            #[inline] pub fn border_spacing_x(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::BorderSpacingX(u.to_px())); self }
            #[inline] pub fn border_spacing_x_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::BorderSpacingX(px.to_px_raw())); self }
            #[inline] pub fn border_spacing_y(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::BorderSpacingY(u.to_px())); self }
            #[inline] pub fn border_spacing_y_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::BorderSpacingY(px.to_px_raw())); self }

            // Section 12: Transforms & Zoom parameterized builders
            #[inline] pub fn perspective_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Perspective(px.to_px_raw())); self }
            #[inline] pub fn perspective_origin(mut self, x: BgCoord, y: BgCoord) -> Self { self.push_op(StyleOp::PerspectiveOriginX(x)); self.push_op(StyleOp::PerspectiveOriginY(y)); self }
            #[inline] pub fn rotate(mut self, deg: impl Px) -> Self { self.push_op(StyleOp::Rotate(deg.to_px_raw())); self }
            #[inline] pub fn rotate_x(mut self, deg: impl Px) -> Self { self.push_op(StyleOp::RotateX(deg.to_px_raw())); self }
            #[inline] pub fn rotate_y(mut self, deg: impl Px) -> Self { self.push_op(StyleOp::RotateY(deg.to_px_raw())); self }
            #[inline] pub fn rotate_z(mut self, deg: impl Px) -> Self { self.push_op(StyleOp::RotateZ(deg.to_px_raw())); self }
            #[inline] pub fn scale(mut self, pct: impl Px) -> Self { self.push_op(StyleOp::Scale(pct.to_px_raw() / 100.0)); self }
            #[inline] pub fn scale_factor(mut self, factor: f32) -> Self { self.push_op(StyleOp::Scale(factor)); self }
            #[inline] pub fn scale_x(mut self, pct: impl Px) -> Self { self.push_op(StyleOp::ScaleX(pct.to_px_raw() / 100.0)); self }
            #[inline] pub fn scale_x_factor(mut self, factor: f32) -> Self { self.push_op(StyleOp::ScaleX(factor)); self }
            #[inline] pub fn scale_y(mut self, pct: impl Px) -> Self { self.push_op(StyleOp::ScaleY(pct.to_px_raw() / 100.0)); self }
            #[inline] pub fn scale_y_factor(mut self, factor: f32) -> Self { self.push_op(StyleOp::ScaleY(factor)); self }
            #[inline] pub fn scale_z(mut self, pct: impl Px) -> Self { self.push_op(StyleOp::ScaleZ(pct.to_px_raw() / 100.0)); self }
            #[inline] pub fn scale_z_factor(mut self, factor: f32) -> Self { self.push_op(StyleOp::ScaleZ(factor)); self }
            #[inline] pub fn skew(mut self, deg: impl Px) -> Self { self.push_op(StyleOp::Skew(deg.to_px_raw())); self }
            #[inline] pub fn skew_x(mut self, deg: impl Px) -> Self { self.push_op(StyleOp::SkewX(deg.to_px_raw())); self }
            #[inline] pub fn skew_y(mut self, deg: impl Px) -> Self { self.push_op(StyleOp::SkewY(deg.to_px_raw())); self }
            #[inline] pub fn transform_raw(mut self, raw: &str) -> Self { self.set_text_str(TextStrSlot::TransformCustom, raw); self }
            #[inline] pub fn origin(mut self, x: BgCoord, y: BgCoord) -> Self { self.push_op(StyleOp::TransformOriginX(x)); self.push_op(StyleOp::TransformOriginY(y)); self.push_op(StyleOp::TransformOriginClearZ); self }
            #[inline] pub fn origin_3d(mut self, x: BgCoord, y: BgCoord, z: impl Px) -> Self { self.push_op(StyleOp::TransformOriginX(x)); self.push_op(StyleOp::TransformOriginY(y)); self.push_op(StyleOp::TransformOriginZ(z.to_px_raw())); self }
            #[inline] pub fn translate(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Translate(BgCoord::Px(u.to_px()))); self }
            #[inline] pub fn translate_px_val(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Translate(BgCoord::Px(px.to_px_raw()))); self }
            #[inline] pub fn translate_pct(mut self, pct: impl Px) -> Self { self.push_op(StyleOp::Translate(BgCoord::Percent(pct.to_px_raw()))); self }
            #[inline] pub fn translate_frac(mut self, n: i32, d: i32) -> Self { self.push_op(StyleOp::Translate(BgCoord::Percent((n as f32 / d as f32) * 100.0))); self }
            #[inline] pub fn translate_x(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::TranslateX(BgCoord::Px(u.to_px()))); self }
            #[inline] pub fn translate_x_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::TranslateX(BgCoord::Px(px.to_px_raw()))); self }
            #[inline] pub fn translate_x_pct(mut self, pct: impl Px) -> Self { self.push_op(StyleOp::TranslateX(BgCoord::Percent(pct.to_px_raw()))); self }
            #[inline] pub fn translate_x_frac(mut self, n: i32, d: i32) -> Self { self.push_op(StyleOp::TranslateX(BgCoord::Percent((n as f32 / d as f32) * 100.0))); self }
            #[inline] pub fn translate_y(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::TranslateY(BgCoord::Px(u.to_px()))); self }
            #[inline] pub fn translate_y_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::TranslateY(BgCoord::Px(px.to_px_raw()))); self }
            #[inline] pub fn translate_y_pct(mut self, pct: impl Px) -> Self { self.push_op(StyleOp::TranslateY(BgCoord::Percent(pct.to_px_raw()))); self }
            #[inline] pub fn translate_y_frac(mut self, n: i32, d: i32) -> Self { self.push_op(StyleOp::TranslateY(BgCoord::Percent((n as f32 / d as f32) * 100.0))); self }
            #[inline] pub fn translate_z(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::TranslateZ(u.to_px())); self }
            #[inline] pub fn translate_z_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::TranslateZ(px.to_px_raw())); self }
            #[inline] pub fn zoom(mut self, pct: impl Px) -> Self { self.push_op(StyleOp::Zoom(pct.to_px_raw() / 100.0)); self }
            #[inline] pub fn zoom_factor(mut self, factor: f32) -> Self { self.push_op(StyleOp::Zoom(factor)); self }

            // Section 11: Transitions & Animation (#144..#149)
            op_fns! {
                transition           => StyleOp::TransitionProperty(TransitionProperty::Default);
                transition_all       => StyleOp::TransitionProperty(TransitionProperty::All);
                transition_colors    => StyleOp::TransitionProperty(TransitionProperty::Colors);
                transition_opacity   => StyleOp::TransitionProperty(TransitionProperty::Opacity);
                transition_shadow    => StyleOp::TransitionProperty(TransitionProperty::Shadow);
                transition_transform => StyleOp::TransitionProperty(TransitionProperty::Transform);
                transition_none      => StyleOp::TransitionProperty(TransitionProperty::None);
                transition_normal    => StyleOp::TransitionBehavior(TransitionBehavior::Normal);
                transition_discrete  => StyleOp::TransitionBehavior(TransitionBehavior::Discrete);
                duration_0           => StyleOp::TransitionDuration(0.0);
                duration_75          => StyleOp::TransitionDuration(75.0);
                duration_100         => StyleOp::TransitionDuration(100.0);
                duration_150         => StyleOp::TransitionDuration(150.0);
                duration_200         => StyleOp::TransitionDuration(200.0);
                duration_300         => StyleOp::TransitionDuration(300.0);
                duration_500         => StyleOp::TransitionDuration(500.0);
                duration_700         => StyleOp::TransitionDuration(700.0);
                duration_1000        => StyleOp::TransitionDuration(1000.0);
                duration_initial     => StyleOp::TransitionDurationInitial;
                ease_linear          => StyleOp::TransitionTiming(TransitionTiming::Linear);
                ease_in              => StyleOp::TransitionTiming(TransitionTiming::In);
                ease_out             => StyleOp::TransitionTiming(TransitionTiming::Out);
                ease_in_out          => StyleOp::TransitionTiming(TransitionTiming::InOut);
                ease_initial         => StyleOp::TransitionTiming(TransitionTiming::Initial);
                delay_0              => StyleOp::TransitionDelay(0.0);
                delay_75             => StyleOp::TransitionDelay(75.0);
                delay_100            => StyleOp::TransitionDelay(100.0);
                delay_150            => StyleOp::TransitionDelay(150.0);
                delay_200            => StyleOp::TransitionDelay(200.0);
                delay_300            => StyleOp::TransitionDelay(300.0);
                delay_500            => StyleOp::TransitionDelay(500.0);
                delay_700            => StyleOp::TransitionDelay(700.0);
                delay_1000           => StyleOp::TransitionDelay(1000.0);
                animate_none         => StyleOp::Animation(AnimationPreset::None);
                animate_spin         => StyleOp::Animation(AnimationPreset::Spin);
                animate_ping         => StyleOp::Animation(AnimationPreset::Ping);
                animate_pulse        => StyleOp::Animation(AnimationPreset::Pulse);
                animate_bounce       => StyleOp::Animation(AnimationPreset::Bounce);
            }
            #[inline] pub fn transition_property_custom(mut self, props: &str) -> Self { self.set_text_str(TextStrSlot::TransitionPropertyCustom, props); self }
            #[inline] pub fn duration(mut self, ms: impl Px) -> Self { self.push_op(StyleOp::TransitionDuration(ms.to_px_raw())); self }
            #[inline] pub fn duration_custom(mut self, value: &str) -> Self { self.set_text_str(TextStrSlot::DurationCustom, value); self }
            #[inline] pub fn ease_cubic_bezier(mut self, x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
                self.push_op(StyleOp::TransitionBezierP1(x1, y1));
                self.push_op(StyleOp::TransitionBezierP2(x2, y2));
                self
            }
            #[inline] pub fn ease_steps(mut self, count: u16, pos: StepPosition) -> Self { self.push_op(StyleOp::TransitionSteps { count: count.max(1), pos }); self }
            #[inline] pub fn ease_custom(mut self, value: &str) -> Self { self.set_text_str(TextStrSlot::EaseCustom, value); self }
            #[inline] pub fn delay(mut self, ms: impl Px) -> Self { self.push_op(StyleOp::TransitionDelay(ms.to_px_raw())); self }
            #[inline] pub fn delay_custom(mut self, value: &str) -> Self { self.set_text_str(TextStrSlot::DelayCustom, value); self }
            #[inline] pub fn animate_custom(mut self, value: &str) -> Self { self.set_text_str(TextStrSlot::AnimationCustom, value); self }

            // Section 14: SVG (#181..#183)
            op_fns! {
                fill_none          => StyleOp::SvgFill(SvgPaint::None);
                fill_inherit       => StyleOp::SvgFill(SvgPaint::Inherit);
                fill_current       => StyleOp::SvgFill(SvgPaint::Current);
                fill_transparent   => StyleOp::SvgFill(SvgPaint::Color(IssColor::TRANSPARENT));
                stroke_none        => StyleOp::SvgStroke(SvgPaint::None);
                stroke_inherit     => StyleOp::SvgStroke(SvgPaint::Inherit);
                stroke_current     => StyleOp::SvgStroke(SvgPaint::Current);
                stroke_transparent => StyleOp::SvgStroke(SvgPaint::Color(IssColor::TRANSPARENT));
                stroke_0           => StyleOp::SvgStrokeWidth { val: 0.0, is_px: false };
                stroke_1           => StyleOp::SvgStrokeWidth { val: 1.0, is_px: false };
                stroke_2           => StyleOp::SvgStrokeWidth { val: 2.0, is_px: false };
            }
            #[inline] pub fn fill(mut self, c: IssColor) -> Self { self.push_op(StyleOp::SvgFill(SvgPaint::Color(c))); self }
            #[inline] pub fn stroke(mut self, c: IssColor) -> Self { self.push_op(StyleOp::SvgStroke(SvgPaint::Color(c))); self }
            #[inline] pub fn stroke_width(mut self, n: impl Px) -> Self { self.push_op(StyleOp::SvgStrokeWidth { val: n.to_px_raw(), is_px: false }); self }
            #[inline] pub fn stroke_width_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::SvgStrokeWidth { val: px.to_px_raw(), is_px: true }); self }

            // Section 15: Accessibility (#184 + sr-only / not-sr-only)
            op_fns! {
                forced_color_adjust_auto => StyleOp::ForcedColorAdjust(ForcedColorAdjust::Auto);
                forced_color_adjust_none => StyleOp::ForcedColorAdjust(ForcedColorAdjust::None);
                sr_only                  => StyleOp::SrOnly(true);
                not_sr_only              => StyleOp::SrOnly(false);
            }

            // Section 13: Interactivity (#161..#180)
            op_fns! {
                accent_auto              => StyleOp::AccentColor(AccentColor::Auto);
                accent_inherit           => StyleOp::AccentColor(AccentColor::Inherit);
                accent_current           => StyleOp::AccentColor(AccentColor::Current);
                accent_transparent       => StyleOp::AccentColor(AccentColor::Color(IssColor::TRANSPARENT));
                appearance_none          => StyleOp::Appearance(Appearance::None);
                appearance_auto          => StyleOp::Appearance(Appearance::Auto);
                caret_auto               => StyleOp::CaretColor(CaretColor::Auto);
                caret_inherit            => StyleOp::CaretColor(CaretColor::Inherit);
                caret_current            => StyleOp::CaretColor(CaretColor::Current);
                caret_transparent        => StyleOp::CaretColor(CaretColor::Color(IssColor::TRANSPARENT));
                scheme_normal            => StyleOp::ColorScheme(ColorScheme::Normal);
                scheme_dark              => StyleOp::ColorScheme(ColorScheme::Dark);
                scheme_light             => StyleOp::ColorScheme(ColorScheme::Light);
                scheme_light_dark        => StyleOp::ColorScheme(ColorScheme::LightDark);
                scheme_only_dark         => StyleOp::ColorScheme(ColorScheme::OnlyDark);
                scheme_only_light        => StyleOp::ColorScheme(ColorScheme::OnlyLight);
                cursor_auto              => StyleOp::Cursor(Cursor::Auto);
                cursor_default           => StyleOp::Cursor(Cursor::Default);
                cursor_pointer           => StyleOp::Cursor(Cursor::Pointer);
                cursor_wait              => StyleOp::Cursor(Cursor::Wait);
                cursor_text              => StyleOp::Cursor(Cursor::Text);
                cursor_move              => StyleOp::Cursor(Cursor::Move);
                cursor_help              => StyleOp::Cursor(Cursor::Help);
                cursor_not_allowed       => StyleOp::Cursor(Cursor::NotAllowed);
                cursor_none              => StyleOp::Cursor(Cursor::None);
                cursor_context_menu      => StyleOp::Cursor(Cursor::ContextMenu);
                cursor_progress          => StyleOp::Cursor(Cursor::Progress);
                cursor_cell              => StyleOp::Cursor(Cursor::Cell);
                cursor_crosshair         => StyleOp::Cursor(Cursor::Crosshair);
                cursor_vertical_text     => StyleOp::Cursor(Cursor::VerticalText);
                cursor_alias             => StyleOp::Cursor(Cursor::Alias);
                cursor_copy              => StyleOp::Cursor(Cursor::Copy);
                cursor_no_drop           => StyleOp::Cursor(Cursor::NoDrop);
                cursor_grab              => StyleOp::Cursor(Cursor::Grab);
                cursor_grabbing          => StyleOp::Cursor(Cursor::Grabbing);
                cursor_all_scroll        => StyleOp::Cursor(Cursor::AllScroll);
                cursor_col_resize        => StyleOp::Cursor(Cursor::ColResize);
                cursor_row_resize        => StyleOp::Cursor(Cursor::RowResize);
                cursor_n_resize          => StyleOp::Cursor(Cursor::NResize);
                cursor_e_resize          => StyleOp::Cursor(Cursor::EResize);
                cursor_s_resize          => StyleOp::Cursor(Cursor::SResize);
                cursor_w_resize          => StyleOp::Cursor(Cursor::WResize);
                cursor_ne_resize         => StyleOp::Cursor(Cursor::NeResize);
                cursor_nw_resize         => StyleOp::Cursor(Cursor::NwResize);
                cursor_se_resize         => StyleOp::Cursor(Cursor::SeResize);
                cursor_sw_resize         => StyleOp::Cursor(Cursor::SwResize);
                cursor_ew_resize         => StyleOp::Cursor(Cursor::EwResize);
                cursor_ns_resize         => StyleOp::Cursor(Cursor::NsResize);
                cursor_nesw_resize       => StyleOp::Cursor(Cursor::NeswResize);
                cursor_nwse_resize       => StyleOp::Cursor(Cursor::NwseResize);
                cursor_zoom_in           => StyleOp::Cursor(Cursor::ZoomIn);
                cursor_zoom_out          => StyleOp::Cursor(Cursor::ZoomOut);
                field_sizing_fixed       => StyleOp::FieldSizing(FieldSizing::Fixed);
                field_sizing_content     => StyleOp::FieldSizing(FieldSizing::Content);
                pointer_events_none      => StyleOp::PointerEvents(PointerEvents::None);
                pointer_events_auto      => StyleOp::PointerEvents(PointerEvents::Auto);
                resize_none              => StyleOp::Resize(Resize::None);
                resize                   => StyleOp::Resize(Resize::Both);
                resize_y                 => StyleOp::Resize(Resize::Vertical);
                resize_x                 => StyleOp::Resize(Resize::Horizontal);
                scroll_auto              => StyleOp::ScrollBehavior(ScrollBehavior::Auto);
                scroll_smooth            => StyleOp::ScrollBehavior(ScrollBehavior::Smooth);
                scrollbar_color_auto     => StyleOp::ScrollbarColorAuto;
                scrollbar_thumb_auto     => StyleOp::ScrollbarThumb(ScrollbarColorPart::Auto);
                scrollbar_thumb_inherit  => StyleOp::ScrollbarThumb(ScrollbarColorPart::Inherit);
                scrollbar_thumb_current  => StyleOp::ScrollbarThumb(ScrollbarColorPart::Current);
                scrollbar_thumb_transparent => StyleOp::ScrollbarThumb(ScrollbarColorPart::Color(IssColor::TRANSPARENT));
                scrollbar_track_auto     => StyleOp::ScrollbarTrack(ScrollbarColorPart::Auto);
                scrollbar_track_inherit  => StyleOp::ScrollbarTrack(ScrollbarColorPart::Inherit);
                scrollbar_track_current  => StyleOp::ScrollbarTrack(ScrollbarColorPart::Current);
                scrollbar_track_transparent => StyleOp::ScrollbarTrack(ScrollbarColorPart::Color(IssColor::TRANSPARENT));
                scrollbar_auto           => StyleOp::ScrollbarWidth(ScrollbarWidth::Auto);
                scrollbar_thin           => StyleOp::ScrollbarWidth(ScrollbarWidth::Thin);
                scrollbar_none           => StyleOp::ScrollbarWidth(ScrollbarWidth::None);
                scrollbar_gutter_auto    => StyleOp::ScrollbarGutter(ScrollbarGutter::Auto);
                scrollbar_gutter_stable  => StyleOp::ScrollbarGutter(ScrollbarGutter::Stable);
                scrollbar_gutter_both    => StyleOp::ScrollbarGutter(ScrollbarGutter::StableBothEdges);
                snap_start               => StyleOp::ScrollSnapAlign(ScrollSnapAlign::Start);
                snap_end                 => StyleOp::ScrollSnapAlign(ScrollSnapAlign::End);
                snap_center              => StyleOp::ScrollSnapAlign(ScrollSnapAlign::Center);
                snap_align_none          => StyleOp::ScrollSnapAlign(ScrollSnapAlign::None);
                snap_normal              => StyleOp::ScrollSnapStop(ScrollSnapStop::Normal);
                snap_always              => StyleOp::ScrollSnapStop(ScrollSnapStop::Always);
                snap_none                => StyleOp::ScrollSnapType(ScrollSnapType::None);
                snap_x                   => StyleOp::ScrollSnapType(ScrollSnapType::X);
                snap_y                   => StyleOp::ScrollSnapType(ScrollSnapType::Y);
                snap_both                => StyleOp::ScrollSnapType(ScrollSnapType::Both);
                snap_mandatory           => StyleOp::ScrollSnapStrictness(ScrollSnapStrictness::Mandatory);
                snap_proximity           => StyleOp::ScrollSnapStrictness(ScrollSnapStrictness::Proximity);
                touch_auto               => StyleOp::TouchAction(TouchAction::AUTO);
                touch_none               => StyleOp::TouchAction(TouchAction::NONE);
                touch_pan_x              => StyleOp::TouchAction(TouchAction::PAN_X);
                touch_pan_left           => StyleOp::TouchAction(TouchAction::PAN_LEFT);
                touch_pan_right          => StyleOp::TouchAction(TouchAction::PAN_RIGHT);
                touch_pan_y              => StyleOp::TouchAction(TouchAction::PAN_Y);
                touch_pan_up             => StyleOp::TouchAction(TouchAction::PAN_UP);
                touch_pan_down           => StyleOp::TouchAction(TouchAction::PAN_DOWN);
                touch_pinch_zoom         => StyleOp::TouchAction(TouchAction::PINCH_ZOOM);
                touch_manipulation       => StyleOp::TouchAction(TouchAction::MANIPULATION);
                select_none              => StyleOp::UserSelect(UserSelect::None);
                select_text              => StyleOp::UserSelect(UserSelect::Text);
                select_all               => StyleOp::UserSelect(UserSelect::All);
                select_auto              => StyleOp::UserSelect(UserSelect::Auto);
                will_change_auto         => StyleOp::WillChange(WillChange::Auto);
                will_change_scroll       => StyleOp::WillChange(WillChange::Scroll);
                will_change_contents     => StyleOp::WillChange(WillChange::Contents);
                will_change_transform    => StyleOp::WillChange(WillChange::Transform);
            }
            #[inline] pub fn accent(mut self, c: IssColor) -> Self { self.push_op(StyleOp::AccentColor(AccentColor::Color(c))); self }
            #[inline] pub fn accent_custom(mut self, value: &str) -> Self { self.set_text_str(TextStrSlot::AccentColorCustom, value); self }
            #[inline] pub fn caret(mut self, c: IssColor) -> Self { self.push_op(StyleOp::CaretColor(CaretColor::Color(c))); self }
            #[inline] pub fn caret_custom(mut self, value: &str) -> Self { self.set_text_str(TextStrSlot::CaretColorCustom, value); self }
            #[inline] pub fn cursor_custom(mut self, value: &str) -> Self { self.set_text_str(TextStrSlot::CursorCustom, value); self }
            #[inline] pub fn scrollbar_thumb(mut self, c: IssColor) -> Self { self.push_op(StyleOp::ScrollbarThumb(ScrollbarColorPart::Color(c))); self }
            #[inline] pub fn scrollbar_track(mut self, c: IssColor) -> Self { self.push_op(StyleOp::ScrollbarTrack(ScrollbarColorPart::Color(c))); self }
            #[inline] pub fn scrollbar_color_custom(mut self, value: &str) -> Self { self.set_text_str(TextStrSlot::ScrollbarColorCustom, value); self }
            #[inline] pub fn will_change_custom(mut self, value: &str) -> Self { self.set_text_str(TextStrSlot::WillChangeCustom, value); self }
            #[inline] pub fn scroll_m(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollMargin { mask: 0b1111, px: u.to_px() }); self }
            #[inline] pub fn scroll_m_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::ScrollMargin { mask: 0b1111, px: px.to_px_raw() }); self }
            #[inline] pub fn scroll_mx(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollMargin { mask: 0b1010, px: u.to_px() }); self }
            #[inline] pub fn scroll_mx_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::ScrollMargin { mask: 0b1010, px: px.to_px_raw() }); self }
            #[inline] pub fn scroll_my(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollMargin { mask: 0b0101, px: u.to_px() }); self }
            #[inline] pub fn scroll_my_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::ScrollMargin { mask: 0b0101, px: px.to_px_raw() }); self }
            #[inline] pub fn scroll_mt(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollMargin { mask: 0b0001, px: u.to_px() }); self }
            #[inline] pub fn scroll_mr(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollMargin { mask: 0b0010, px: u.to_px() }); self }
            #[inline] pub fn scroll_mb(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollMargin { mask: 0b0100, px: u.to_px() }); self }
            #[inline] pub fn scroll_ml(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollMargin { mask: 0b1000, px: u.to_px() }); self }
            #[inline] pub fn scroll_ms(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollMargin { mask: 0x10 | 0b1000, px: u.to_px() }); self }
            #[inline] pub fn scroll_me(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollMargin { mask: 0x20 | 0b0010, px: u.to_px() }); self }
            #[inline] pub fn scroll_p(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollPadding { mask: 0b1111, px: u.to_px() }); self }
            #[inline] pub fn scroll_p_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::ScrollPadding { mask: 0b1111, px: px.to_px_raw() }); self }
            #[inline] pub fn scroll_px(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollPadding { mask: 0b1010, px: u.to_px() }); self }
            #[inline] pub fn scroll_px_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::ScrollPadding { mask: 0b1010, px: px.to_px_raw() }); self }
            #[inline] pub fn scroll_py(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollPadding { mask: 0b0101, px: u.to_px() }); self }
            #[inline] pub fn scroll_py_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::ScrollPadding { mask: 0b0101, px: px.to_px_raw() }); self }
            #[inline] pub fn scroll_pt(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollPadding { mask: 0b0001, px: u.to_px() }); self }
            #[inline] pub fn scroll_pr(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollPadding { mask: 0b0010, px: u.to_px() }); self }
            #[inline] pub fn scroll_pb(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollPadding { mask: 0b0100, px: u.to_px() }); self }
            #[inline] pub fn scroll_pl(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollPadding { mask: 0b1000, px: u.to_px() }); self }
            #[inline] pub fn scroll_ps(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollPadding { mask: 0x10 | 0b1000, px: u.to_px() }); self }
            #[inline] pub fn scroll_pe(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollPadding { mask: 0x20 | 0b0010, px: u.to_px() }); self }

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
