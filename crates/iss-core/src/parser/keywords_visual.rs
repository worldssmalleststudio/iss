//! Exact standalone keyword utilities for outlines, backgrounds, shadows, blend modes, and masks.

use crate::style::*;
use super::StyleSink;

pub(super) fn try_apply_visual_keyword<T: StyleSink>(style: &mut T, token: &str) -> bool {
    match token {
        // Section 7: Outline standalone keywords (#102..#104)
        "outline" => {
            style.set_outline_style(OutlineStyle::Solid);
            style.set_outline_width(1.0);
            true
        }
        "outline-solid" => {
            style.set_outline_style(OutlineStyle::Solid);
            true
        }
        "outline-dashed" => {
            style.set_outline_style(OutlineStyle::Dashed);
            true
        }
        "outline-dotted" => {
            style.set_outline_style(OutlineStyle::Dotted);
            true
        }
        "outline-double" => {
            style.set_outline_style(OutlineStyle::Double);
            true
        }
        "outline-none" => {
            style.set_outline_style(OutlineStyle::None);
            true
        }
        "outline-hidden" => {
            style.set_outline_style(OutlineStyle::Hidden);
            true
        }
        "outline-inherit" => {
            style.set_outline_color(OutlineColor::Inherit);
            true
        }
        "outline-current" => {
            style.set_outline_color(OutlineColor::Current);
            true
        }
        // Section 6: Background standalone keywords (#90..#97)
        "bg-fixed" => {
            style.set_bg_attachment(BgAttachment::Fixed);
            true
        }
        "bg-local" => {
            style.set_bg_attachment(BgAttachment::Local);
            true
        }
        "bg-scroll" => {
            style.set_bg_attachment(BgAttachment::Scroll);
            true
        }
        "bg-clip-border" => {
            style.set_bg_clip(BgClip::Border);
            true
        }
        "bg-clip-padding" => {
            style.set_bg_clip(BgClip::Padding);
            true
        }
        "bg-clip-content" => {
            style.set_bg_clip(BgClip::Content);
            true
        }
        "bg-clip-text" => {
            style.set_bg_clip(BgClip::Text);
            true
        }
        "bg-origin-border" => {
            style.set_bg_origin(BgOrigin::Border);
            true
        }
        "bg-origin-padding" => {
            style.set_bg_origin(BgOrigin::Padding);
            true
        }
        "bg-origin-content" => {
            style.set_bg_origin(BgOrigin::Content);
            true
        }
        "bg-inherit" => {
            style.set_bg_color_keyword(BgColorKeyword::Inherit);
            true
        }
        "bg-current" => {
            style.set_bg_color_keyword(BgColorKeyword::Current);
            true
        }
        "bg-none" => {
            style.set_bg_image_none();
            true
        }
        "bg-top-left" | "bg-left-top" => {
            style.set_bg_position_preset(BgPositionPreset::TopLeft);
            true
        }
        "bg-top" => {
            style.set_bg_position_preset(BgPositionPreset::Top);
            true
        }
        "bg-top-right" | "bg-right-top" => {
            style.set_bg_position_preset(BgPositionPreset::TopRight);
            true
        }
        "bg-left" => {
            style.set_bg_position_preset(BgPositionPreset::Left);
            true
        }
        "bg-center" => {
            style.set_bg_position_preset(BgPositionPreset::Center);
            true
        }
        "bg-right" => {
            style.set_bg_position_preset(BgPositionPreset::Right);
            true
        }
        "bg-bottom-left" | "bg-left-bottom" => {
            style.set_bg_position_preset(BgPositionPreset::BottomLeft);
            true
        }
        "bg-bottom" => {
            style.set_bg_position_preset(BgPositionPreset::Bottom);
            true
        }
        "bg-bottom-right" | "bg-right-bottom" => {
            style.set_bg_position_preset(BgPositionPreset::BottomRight);
            true
        }
        "bg-repeat" => {
            style.set_bg_repeat(BgRepeat::Repeat);
            true
        }
        "bg-no-repeat" => {
            style.set_bg_repeat(BgRepeat::NoRepeat);
            true
        }
        "bg-repeat-x" => {
            style.set_bg_repeat(BgRepeat::RepeatX);
            true
        }
        "bg-repeat-y" => {
            style.set_bg_repeat(BgRepeat::RepeatY);
            true
        }
        "bg-repeat-space" => {
            style.set_bg_repeat(BgRepeat::Space);
            true
        }
        "bg-repeat-round" => {
            style.set_bg_repeat(BgRepeat::Round);
            true
        }
        "bg-auto" => {
            style.set_bg_size_preset(BgSizePreset::Auto);
            true
        }
        "bg-cover" => {
            style.set_bg_size_preset(BgSizePreset::Cover);
            true
        }
        "bg-contain" => {
            style.set_bg_size_preset(BgSizePreset::Contain);
            true
        }
        "via-none" => {
            style.set_bg_via_none();
            true
        }
        "font-thin" => {
            style.set_font_weight(FontWeight::Thin);
            true
        }
        "font-extralight" => {
            style.set_font_weight(FontWeight::ExtraLight);
            true
        }
        "font-light" => {
            style.set_font_weight(FontWeight::Light);
            true
        }
        "font-normal" => {
            style.set_font_weight(FontWeight::Normal);
            true
        }
        "font-medium" => {
            style.set_font_weight(FontWeight::Medium);
            true
        }
        "font-semibold" => {
            style.set_font_weight(FontWeight::Semibold);
            true
        }
        "font-bold" => {
            style.set_font_weight(FontWeight::Bold);
            true
        }
        "font-extrabold" => {
            style.set_font_weight(FontWeight::ExtraBold);
            true
        }
        "font-black" => {
            style.set_font_weight(FontWeight::Black);
            true
        }
        "font-sans" => {
            style.set_font_family(FontFamily::Sans);
            true
        }
        "font-serif" => {
            style.set_font_family(FontFamily::Serif);
            true
        }
        "font-mono" => {
            style.set_font_family(FontFamily::Mono);
            true
        }
        "antialiased" => {
            style.set_font_smoothing(FontSmoothing::Antialiased);
            true
        }
        "subpixel-antialiased" => {
            style.set_font_smoothing(FontSmoothing::Subpixel);
            true
        }
        "italic" => {
            style.set_font_style(FontStyle::Italic);
            true
        }
        "not-italic" => {
            style.set_font_style(FontStyle::Normal);
            true
        }
        "normal-nums" => {
            style.set_font_variant_numeric(FontVariantNumeric::NORMAL);
            true
        }
        "ordinal" => {
            style.set_font_variant_numeric(FontVariantNumeric::ORDINAL);
            true
        }
        "slashed-zero" => {
            style.set_font_variant_numeric(FontVariantNumeric::SLASHED_ZERO);
            true
        }
        "lining-nums" => {
            style.set_font_variant_numeric(FontVariantNumeric::LINING_NUMS);
            true
        }
        "oldstyle-nums" => {
            style.set_font_variant_numeric(FontVariantNumeric::OLDSTYLE_NUMS);
            true
        }
        "proportional-nums" => {
            style.set_font_variant_numeric(FontVariantNumeric::PROPORTIONAL_NUMS);
            true
        }
        "tabular-nums" => {
            style.set_font_variant_numeric(FontVariantNumeric::TABULAR_NUMS);
            true
        }
        "diagonal-fractions" => {
            style.set_font_variant_numeric(FontVariantNumeric::DIAGONAL_FRACTIONS);
            true
        }
        "stacked-fractions" => {
            style.set_font_variant_numeric(FontVariantNumeric::STACKED_FRACTIONS);
            true
        }
        "line-clamp-none" => {
            style.set_line_clamp(LineClamp::None);
            true
        }
        "list-none" => {
            style.set_list_style_type(ListStyleType::None);
            true
        }
        "list-disc" => {
            style.set_list_style_type(ListStyleType::Disc);
            true
        }
        "list-decimal" => {
            style.set_list_style_type(ListStyleType::Decimal);
            true
        }
        "list-inside" => {
            style.set_list_style_position(ListStylePosition::Inside);
            true
        }
        "list-outside" => {
            style.set_list_style_position(ListStylePosition::Outside);
            true
        }
        "list-image-none" => {
            style.set_list_style_image(ListStyleImage::None);
            true
        }
        "text-left" => {
            style.set_text_align(TextAlign::Left);
            true
        }
        "text-center" => {
            style.set_text_align(TextAlign::Center);
            true
        }
        "text-right" => {
            style.set_text_align(TextAlign::Right);
            true
        }
        "text-justify" => {
            style.set_text_align(TextAlign::Justify);
            true
        }
        "text-start" => {
            style.set_text_align(TextAlign::Start);
            true
        }
        "text-end" => {
            style.set_text_align(TextAlign::End);
            true
        }
        "text-inherit" => {
            style.set_text_color_keyword(TextColorKeyword::Inherit);
            true
        }
        "text-current" => {
            style.set_text_color_keyword(TextColorKeyword::Current);
            true
        }
        "text-ellipsis" => {
            style.set_text_overflow(TextOverflow::Ellipsis);
            true
        }
        "text-clip" => {
            style.set_text_overflow(TextOverflow::Clip);
            true
        }
        "text-wrap" => {
            style.set_text_wrap(TextWrap::Wrap);
            true
        }
        "text-nowrap" => {
            style.set_text_wrap(TextWrap::Nowrap);
            true
        }
        "text-balance" => {
            style.set_text_wrap(TextWrap::Balance);
            true
        }
        "text-pretty" => {
            style.set_text_wrap(TextWrap::Pretty);
            true
        }
        "underline" => {
            style.set_decoration_line(TextDecorationLine::UNDERLINE);
            true
        }
        "overline" => {
            style.set_decoration_line(TextDecorationLine::OVERLINE);
            true
        }
        "line-through" => {
            style.set_decoration_line(TextDecorationLine::LINE_THROUGH);
            true
        }
        "no-underline" => {
            style.set_decoration_line(TextDecorationLine::NONE);
            true
        }
        "decoration-solid" => {
            style.set_decoration_style(TextDecorationStyle::Solid);
            true
        }
        "decoration-double" => {
            style.set_decoration_style(TextDecorationStyle::Double);
            true
        }
        "decoration-dotted" => {
            style.set_decoration_style(TextDecorationStyle::Dotted);
            true
        }
        "decoration-dashed" => {
            style.set_decoration_style(TextDecorationStyle::Dashed);
            true
        }
        "decoration-wavy" => {
            style.set_decoration_style(TextDecorationStyle::Wavy);
            true
        }
        "decoration-auto" => {
            style.set_decoration_thickness(TextDecorationThickness::Auto);
            true
        }
        "decoration-from-font" => {
            style.set_decoration_thickness(TextDecorationThickness::FromFont);
            true
        }
        "decoration-inherit" => {
            style.set_decoration_color(DecorationColor::Inherit);
            true
        }
        "decoration-current" => {
            style.set_decoration_color(DecorationColor::Current);
            true
        }
        "underline-offset-auto" => {
            style.set_underline_offset(TextUnderlineOffset::Auto);
            true
        }
        "uppercase" => {
            style.set_text_transform(TextTransform::Uppercase);
            true
        }
        "lowercase" => {
            style.set_text_transform(TextTransform::Lowercase);
            true
        }
        "capitalize" => {
            style.set_text_transform(TextTransform::Capitalize);
            true
        }
        "normal-case" => {
            style.set_text_transform(TextTransform::None);
            true
        }
        "align-baseline" => {
            style.set_vertical_align(VerticalAlign::Baseline);
            true
        }
        "align-top" => {
            style.set_vertical_align(VerticalAlign::Top);
            true
        }
        "align-middle" => {
            style.set_vertical_align(VerticalAlign::Middle);
            true
        }
        "align-bottom" => {
            style.set_vertical_align(VerticalAlign::Bottom);
            true
        }
        "align-text-top" => {
            style.set_vertical_align(VerticalAlign::TextTop);
            true
        }
        "align-text-bottom" => {
            style.set_vertical_align(VerticalAlign::TextBottom);
            true
        }
        "align-sub" => {
            style.set_vertical_align(VerticalAlign::Sub);
            true
        }
        "align-super" => {
            style.set_vertical_align(VerticalAlign::Super);
            true
        }
        "whitespace-normal" => {
            style.set_white_space(WhiteSpace::Normal);
            true
        }
        "whitespace-nowrap" => {
            style.set_white_space(WhiteSpace::Nowrap);
            true
        }
        "whitespace-pre" => {
            style.set_white_space(WhiteSpace::Pre);
            true
        }
        "whitespace-pre-line" => {
            style.set_white_space(WhiteSpace::PreLine);
            true
        }
        "whitespace-pre-wrap" => {
            style.set_white_space(WhiteSpace::PreWrap);
            true
        }
        "whitespace-break-spaces" => {
            style.set_white_space(WhiteSpace::BreakSpaces);
            true
        }
        "truncate" | "text-truncate" => {
            style.set_truncate();
            true
        }
        "break-normal" => {
            style.set_word_break(WordBreak::Normal);
            true
        }
        "break-all" => {
            style.set_word_break(WordBreak::All);
            true
        }
        "break-keep" => {
            style.set_word_break(WordBreak::Keep);
            true
        }
        "wrap-normal" => {
            style.set_overflow_wrap(OverflowWrap::Normal);
            true
        }
        "wrap-break-word" | "break-words" => {
            style.set_overflow_wrap(OverflowWrap::BreakWord);
            true
        }
        "wrap-anywhere" => {
            style.set_overflow_wrap(OverflowWrap::Anywhere);
            true
        }
        "hyphens-none" => {
            style.set_hyphens(Hyphens::None);
            true
        }
        "hyphens-manual" => {
            style.set_hyphens(Hyphens::Manual);
            true
        }
        "hyphens-auto" => {
            style.set_hyphens(Hyphens::Auto);
            true
        }
        "content-none" => {
            style.set_content_value(ContentValue::None);
            true
        }
        "box-decoration-clone" => {
            style.set_box_decoration_break(BoxDecorationBreak::Clone);
            true
        }
        "box-decoration-slice" => {
            style.set_box_decoration_break(BoxDecorationBreak::Slice);
            true
        }
        "break-after-auto" => {
            style.set_break_after(BreakEdge::Auto);
            true
        }
        "break-after-avoid" => {
            style.set_break_after(BreakEdge::Avoid);
            true
        }
        "break-after-all" => {
            style.set_break_after(BreakEdge::All);
            true
        }
        "break-after-avoid-page" => {
            style.set_break_after(BreakEdge::AvoidPage);
            true
        }
        "break-after-page" => {
            style.set_break_after(BreakEdge::Page);
            true
        }
        "break-after-left" => {
            style.set_break_after(BreakEdge::Left);
            true
        }
        "break-after-right" => {
            style.set_break_after(BreakEdge::Right);
            true
        }
        "break-after-column" => {
            style.set_break_after(BreakEdge::Column);
            true
        }
        "break-before-auto" => {
            style.set_break_before(BreakEdge::Auto);
            true
        }
        "break-before-avoid" => {
            style.set_break_before(BreakEdge::Avoid);
            true
        }
        "break-before-all" => {
            style.set_break_before(BreakEdge::All);
            true
        }
        "break-before-avoid-page" => {
            style.set_break_before(BreakEdge::AvoidPage);
            true
        }
        "break-before-page" => {
            style.set_break_before(BreakEdge::Page);
            true
        }
        "break-before-left" => {
            style.set_break_before(BreakEdge::Left);
            true
        }
        "break-before-right" => {
            style.set_break_before(BreakEdge::Right);
            true
        }
        "break-before-column" => {
            style.set_break_before(BreakEdge::Column);
            true
        }
        "break-inside-auto" => {
            style.set_break_inside(BreakInside::Auto);
            true
        }
        "break-inside-avoid" => {
            style.set_break_inside(BreakInside::Avoid);
            true
        }
        "break-inside-avoid-page" => {
            style.set_break_inside(BreakInside::AvoidPage);
            true
        }
        "break-inside-avoid-column" => {
            style.set_break_inside(BreakInside::AvoidColumn);
            true
        }
        // Section 8: Effects standalone keywords (#106..#119)
        "ring-inset" => {
            style.set_ring_inset();
            true
        }
        "ring-inherit" => {
            style.set_ring_color_keyword(BorderColorKeyword::Inherit);
            true
        }
        "ring-current" => {
            style.set_ring_color_keyword(BorderColorKeyword::Current);
            true
        }
        "inset-ring" => {
            style.set_inset_ring_width(1.0);
            true
        }
        "mix-blend-normal" => { style.set_mix_blend_mode(MixBlendMode::Normal); true }
        "mix-blend-multiply" => { style.set_mix_blend_mode(MixBlendMode::Multiply); true }
        "mix-blend-screen" => { style.set_mix_blend_mode(MixBlendMode::Screen); true }
        "mix-blend-overlay" => { style.set_mix_blend_mode(MixBlendMode::Overlay); true }
        "mix-blend-darken" => { style.set_mix_blend_mode(MixBlendMode::Darken); true }
        "mix-blend-lighten" => { style.set_mix_blend_mode(MixBlendMode::Lighten); true }
        "mix-blend-color-dodge" => { style.set_mix_blend_mode(MixBlendMode::ColorDodge); true }
        "mix-blend-color-burn" => { style.set_mix_blend_mode(MixBlendMode::ColorBurn); true }
        "mix-blend-hard-light" => { style.set_mix_blend_mode(MixBlendMode::HardLight); true }
        "mix-blend-soft-light" => { style.set_mix_blend_mode(MixBlendMode::SoftLight); true }
        "mix-blend-difference" => { style.set_mix_blend_mode(MixBlendMode::Difference); true }
        "mix-blend-exclusion" => { style.set_mix_blend_mode(MixBlendMode::Exclusion); true }
        "mix-blend-hue" => { style.set_mix_blend_mode(MixBlendMode::Hue); true }
        "mix-blend-saturation" => { style.set_mix_blend_mode(MixBlendMode::Saturation); true }
        "mix-blend-color" => { style.set_mix_blend_mode(MixBlendMode::Color); true }
        "mix-blend-luminosity" => { style.set_mix_blend_mode(MixBlendMode::Luminosity); true }
        "mix-blend-plus-darker" => { style.set_mix_blend_mode(MixBlendMode::PlusDarker); true }
        "mix-blend-plus-lighter" => { style.set_mix_blend_mode(MixBlendMode::PlusLighter); true }
        "bg-blend-normal" => { style.set_bg_blend_mode(BgBlendMode::Normal); true }
        "bg-blend-multiply" => { style.set_bg_blend_mode(BgBlendMode::Multiply); true }
        "bg-blend-screen" => { style.set_bg_blend_mode(BgBlendMode::Screen); true }
        "bg-blend-overlay" => { style.set_bg_blend_mode(BgBlendMode::Overlay); true }
        "bg-blend-darken" => { style.set_bg_blend_mode(BgBlendMode::Darken); true }
        "bg-blend-lighten" => { style.set_bg_blend_mode(BgBlendMode::Lighten); true }
        "bg-blend-color-dodge" => { style.set_bg_blend_mode(BgBlendMode::ColorDodge); true }
        "bg-blend-color-burn" => { style.set_bg_blend_mode(BgBlendMode::ColorBurn); true }
        "bg-blend-hard-light" => { style.set_bg_blend_mode(BgBlendMode::HardLight); true }
        "bg-blend-soft-light" => { style.set_bg_blend_mode(BgBlendMode::SoftLight); true }
        "bg-blend-difference" => { style.set_bg_blend_mode(BgBlendMode::Difference); true }
        "bg-blend-exclusion" => { style.set_bg_blend_mode(BgBlendMode::Exclusion); true }
        "bg-blend-hue" => { style.set_bg_blend_mode(BgBlendMode::Hue); true }
        "bg-blend-saturation" => { style.set_bg_blend_mode(BgBlendMode::Saturation); true }
        "bg-blend-color" => { style.set_bg_blend_mode(BgBlendMode::Color); true }
        "bg-blend-luminosity" => { style.set_bg_blend_mode(BgBlendMode::Luminosity); true }
        "mask-clip-border" => { style.set_mask_clip(MaskClip::Border); true }
        "mask-clip-padding" => { style.set_mask_clip(MaskClip::Padding); true }
        "mask-clip-content" => { style.set_mask_clip(MaskClip::Content); true }
        "mask-clip-fill" => { style.set_mask_clip(MaskClip::Fill); true }
        "mask-clip-stroke" => { style.set_mask_clip(MaskClip::Stroke); true }
        "mask-clip-view" => { style.set_mask_clip(MaskClip::View); true }
        "mask-no-clip" => { style.set_mask_clip(MaskClip::NoClip); true }
        "mask-add" => { style.set_mask_composite(MaskComposite::Add); true }
        "mask-subtract" => { style.set_mask_composite(MaskComposite::Subtract); true }
        "mask-intersect" => { style.set_mask_composite(MaskComposite::Intersect); true }
        "mask-exclude" => { style.set_mask_composite(MaskComposite::Exclude); true }
        "mask-alpha" => { style.set_mask_mode(MaskMode::Alpha); true }
        "mask-luminance" => { style.set_mask_mode(MaskMode::Luminance); true }
        "mask-match" => { style.set_mask_mode(MaskMode::MatchSource); true }
        "mask-origin-border" => { style.set_mask_origin(MaskOrigin::Border); true }
        "mask-origin-padding" => { style.set_mask_origin(MaskOrigin::Padding); true }
        "mask-origin-content" => { style.set_mask_origin(MaskOrigin::Content); true }
        "mask-origin-fill" => { style.set_mask_origin(MaskOrigin::Fill); true }
        "mask-origin-stroke" => { style.set_mask_origin(MaskOrigin::Stroke); true }
        "mask-origin-view" => { style.set_mask_origin(MaskOrigin::View); true }
        "mask-top-left" | "mask-left-top" => { style.set_mask_pos_preset(BgPositionPreset::TopLeft); true }
        "mask-top" => { style.set_mask_pos_preset(BgPositionPreset::Top); true }
        "mask-top-right" | "mask-right-top" => { style.set_mask_pos_preset(BgPositionPreset::TopRight); true }
        "mask-left" => { style.set_mask_pos_preset(BgPositionPreset::Left); true }
        "mask-center" => { style.set_mask_pos_preset(BgPositionPreset::Center); true }
        "mask-right" => { style.set_mask_pos_preset(BgPositionPreset::Right); true }
        "mask-bottom-left" | "mask-left-bottom" => { style.set_mask_pos_preset(BgPositionPreset::BottomLeft); true }
        "mask-bottom" => { style.set_mask_pos_preset(BgPositionPreset::Bottom); true }
        "mask-bottom-right" | "mask-right-bottom" => { style.set_mask_pos_preset(BgPositionPreset::BottomRight); true }
        "mask-repeat" => { style.set_mask_repeat(MaskRepeat::Repeat); true }
        "mask-no-repeat" => { style.set_mask_repeat(MaskRepeat::NoRepeat); true }
        "mask-repeat-x" => { style.set_mask_repeat(MaskRepeat::RepeatX); true }
        "mask-repeat-y" => { style.set_mask_repeat(MaskRepeat::RepeatY); true }
        "mask-repeat-space" => { style.set_mask_repeat(MaskRepeat::Space); true }
        "mask-repeat-round" => { style.set_mask_repeat(MaskRepeat::Round); true }
        "mask-auto" => { style.set_mask_size_preset(BgSizePreset::Auto); true }
        "mask-cover" => { style.set_mask_size_preset(BgSizePreset::Cover); true }
        "mask-contain" => { style.set_mask_size_preset(BgSizePreset::Contain); true }
        "mask-type-alpha" => { style.set_mask_type(MaskType::Alpha); true }
        "mask-type-luminance" => { style.set_mask_type(MaskType::Luminance); true }
        "mask-none" => { style.set_mask_none(); true }
        "mask-linear" => { style.set_mask_linear_angle(0.0); true }
        "mask-radial" => { style.set_mask_radial(); true }
        "mask-conic" => { style.set_mask_conic_angle(0.0); true }
        "mask-circle" | "mask-radial-circle" => { style.set_mask_radial_shape(RadialShape::Circle); true }
        "mask-ellipse" | "mask-radial-ellipse" => { style.set_mask_radial_shape(RadialShape::Ellipse); true }
        "mask-radial-closest-side" => { style.set_mask_radial_extent(RadialExtent::ClosestSide); true }
        "mask-radial-farthest-side" => { style.set_mask_radial_extent(RadialExtent::FarthestSide); true }
        "mask-radial-closest-corner" => { style.set_mask_radial_extent(RadialExtent::ClosestCorner); true }
        "mask-radial-farthest-corner" => { style.set_mask_radial_extent(RadialExtent::FarthestCorner); true }
        "mask-radial-at-top-left" | "mask-radial-at-left-top" => {
            style.set_mask_radial_at(BgCoord::Percent(0.0), BgCoord::Percent(0.0));
            true
        }
        "mask-radial-at-top" => {
            style.set_mask_radial_at(BgCoord::Percent(50.0), BgCoord::Percent(0.0));
            true
        }
        "mask-radial-at-top-right" | "mask-radial-at-right-top" => {
            style.set_mask_radial_at(BgCoord::Percent(100.0), BgCoord::Percent(0.0));
            true
        }
        "mask-radial-at-left" => {
            style.set_mask_radial_at(BgCoord::Percent(0.0), BgCoord::Percent(50.0));
            true
        }
        "mask-radial-at-center" => {
            style.set_mask_radial_at(BgCoord::Percent(50.0), BgCoord::Percent(50.0));
            true
        }
        "mask-radial-at-right" => {
            style.set_mask_radial_at(BgCoord::Percent(100.0), BgCoord::Percent(50.0));
            true
        }
        "mask-radial-at-bottom-left" | "mask-radial-at-left-bottom" => {
            style.set_mask_radial_at(BgCoord::Percent(0.0), BgCoord::Percent(100.0));
            true
        }
        "mask-radial-at-bottom" => {
            style.set_mask_radial_at(BgCoord::Percent(50.0), BgCoord::Percent(100.0));
            true
        }
        "mask-radial-at-bottom-right" | "mask-radial-at-right-bottom" => {
            style.set_mask_radial_at(BgCoord::Percent(100.0), BgCoord::Percent(100.0));
            true
        }
        _ => false,
    }
}
