//! Typed builder methods for backgrounds, gradients, borders, outlines, effects, masks, and filters.

use std::sync::Arc;

use super::{
    bg_coord_to_len, bg_pos_preset_to_lens, grid_template_to_spec, grid_track_to_spec,
    iss_length_to_size_expr, iss_offset_to_offset_expr, Px, SpecBuilderSink, TwUnit,
    VariantBuilder,
};
use crate::color::IssColor;
use crate::schema::PropValue;
use crate::style::*;
use crate::values::{
    BgImageDecl, ColorExpr, GradientKind,
    GradientStopSpec, GridTemplateSpec, LengthExpr, LinearDirection, MaskImageDecl, OffsetExpr,
    RadialSizeSpec, RingDecl, SizeExpr, ViaSlot,
};

macro_rules! impl_visual_builders {
    ($target:ty) => {
        impl $target {
            #[inline] pub fn bg_blend_normal(mut self) -> Self { self.push_bg_slot(|s| s.blend = Some(BgBlendMode::Normal)); self }
            #[inline] pub fn bg_blend_multiply(mut self) -> Self { self.push_bg_slot(|s| s.blend = Some(BgBlendMode::Multiply)); self }
            #[inline] pub fn bg_blend_screen(mut self) -> Self { self.push_bg_slot(|s| s.blend = Some(BgBlendMode::Screen)); self }
            #[inline] pub fn bg_blend_overlay(mut self) -> Self { self.push_bg_slot(|s| s.blend = Some(BgBlendMode::Overlay)); self }
            #[inline] pub fn bg_blend_darken(mut self) -> Self { self.push_bg_slot(|s| s.blend = Some(BgBlendMode::Darken)); self }
            #[inline] pub fn bg_blend_lighten(mut self) -> Self { self.push_bg_slot(|s| s.blend = Some(BgBlendMode::Lighten)); self }
            #[inline] pub fn bg_blend_color_dodge(mut self) -> Self { self.push_bg_slot(|s| s.blend = Some(BgBlendMode::ColorDodge)); self }
            #[inline] pub fn bg_blend_color_burn(mut self) -> Self { self.push_bg_slot(|s| s.blend = Some(BgBlendMode::ColorBurn)); self }
            #[inline] pub fn bg_blend_hard_light(mut self) -> Self { self.push_bg_slot(|s| s.blend = Some(BgBlendMode::HardLight)); self }
            #[inline] pub fn bg_blend_soft_light(mut self) -> Self { self.push_bg_slot(|s| s.blend = Some(BgBlendMode::SoftLight)); self }
            #[inline] pub fn bg_blend_difference(mut self) -> Self { self.push_bg_slot(|s| s.blend = Some(BgBlendMode::Difference)); self }
            #[inline] pub fn bg_blend_exclusion(mut self) -> Self { self.push_bg_slot(|s| s.blend = Some(BgBlendMode::Exclusion)); self }
            #[inline] pub fn bg_blend_hue(mut self) -> Self { self.push_bg_slot(|s| s.blend = Some(BgBlendMode::Hue)); self }
            #[inline] pub fn bg_blend_saturation(mut self) -> Self { self.push_bg_slot(|s| s.blend = Some(BgBlendMode::Saturation)); self }
            #[inline] pub fn bg_blend_color(mut self) -> Self { self.push_bg_slot(|s| s.blend = Some(BgBlendMode::Color)); self }
            #[inline] pub fn bg_blend_luminosity(mut self) -> Self { self.push_bg_slot(|s| s.blend = Some(BgBlendMode::Luminosity)); self }
            #[inline] pub fn bg_fixed(mut self) -> Self { self.push_bg_slot(|s| s.attachment = Some(BgAttachment::Fixed)); self }
            #[inline] pub fn bg_local(mut self) -> Self { self.push_bg_slot(|s| s.attachment = Some(BgAttachment::Local)); self }
            #[inline] pub fn bg_scroll(mut self) -> Self { self.push_bg_slot(|s| s.attachment = Some(BgAttachment::Scroll)); self }
            #[inline] pub fn bg_clip_border(mut self) -> Self { self.push_prop(PropValue::BackgroundClip(BgClip::Border)); self }
            #[inline] pub fn bg_clip_padding(mut self) -> Self { self.push_prop(PropValue::BackgroundClip(BgClip::Padding)); self }
            #[inline] pub fn bg_clip_content(mut self) -> Self { self.push_prop(PropValue::BackgroundClip(BgClip::Content)); self }
            #[inline] pub fn bg_clip_text(mut self) -> Self { self.push_prop(PropValue::BackgroundClip(BgClip::Text)); self }
            #[inline] pub fn bg_origin_border(mut self) -> Self { self.push_bg_slot(|s| s.origin = Some(BgOrigin::Border)); self }
            #[inline] pub fn bg_origin_padding(mut self) -> Self { self.push_bg_slot(|s| s.origin = Some(BgOrigin::Padding)); self }
            #[inline] pub fn bg_origin_content(mut self) -> Self { self.push_bg_slot(|s| s.origin = Some(BgOrigin::Content)); self }
            #[inline] pub fn bg_repeat(mut self) -> Self { self.push_bg_slot(|s| s.repeat = Some(BgRepeat::Repeat)); self }
            #[inline] pub fn bg_no_repeat(mut self) -> Self { self.push_bg_slot(|s| s.repeat = Some(BgRepeat::NoRepeat)); self }
            #[inline] pub fn bg_repeat_x(mut self) -> Self { self.push_bg_slot(|s| s.repeat = Some(BgRepeat::RepeatX)); self }
            #[inline] pub fn bg_repeat_y(mut self) -> Self { self.push_bg_slot(|s| s.repeat = Some(BgRepeat::RepeatY)); self }
            #[inline] pub fn bg_repeat_space(mut self) -> Self { self.push_bg_slot(|s| s.repeat = Some(BgRepeat::Space)); self }
            #[inline] pub fn bg_repeat_round(mut self) -> Self { self.push_bg_slot(|s| s.repeat = Some(BgRepeat::Round)); self }
            #[inline] pub fn bg_auto(mut self) -> Self { self.push_bg_slot(|s| s.size = Some(BgSize::Auto)); self }
            #[inline] pub fn bg_cover(mut self) -> Self { self.push_bg_slot(|s| s.size = Some(BgSize::Cover)); self }
            #[inline] pub fn bg_contain(mut self) -> Self { self.push_bg_slot(|s| s.size = Some(BgSize::Contain)); self }
            // --- Shadows, Rings, Text Shadow, Blend, Mask ---
            #[inline] pub fn shadow_none(mut self) -> Self { self.push_shadow_slot(|s| s.outer_preset = Some(ShadowPreset::None)); self }
            #[inline] pub fn shadow_2xs(mut self) -> Self { self.push_shadow_slot(|s| s.outer_preset = Some(ShadowPreset::TwoXs)); self }
            #[inline] pub fn shadow_xs(mut self) -> Self { self.push_shadow_slot(|s| s.outer_preset = Some(ShadowPreset::Xs)); self }
            #[inline] pub fn shadow_sm(mut self) -> Self { self.push_shadow_slot(|s| s.outer_preset = Some(ShadowPreset::Sm)); self }
            #[inline] pub fn shadow_md(mut self) -> Self { self.push_shadow_slot(|s| s.outer_preset = Some(ShadowPreset::Md)); self }
            #[inline] pub fn shadow_lg(mut self) -> Self { self.push_shadow_slot(|s| s.outer_preset = Some(ShadowPreset::Lg)); self }
            #[inline] pub fn shadow_xl(mut self) -> Self { self.push_shadow_slot(|s| s.outer_preset = Some(ShadowPreset::Xl)); self }
            #[inline] pub fn shadow_2xl(mut self) -> Self { self.push_shadow_slot(|s| s.outer_preset = Some(ShadowPreset::TwoXl)); self }
            #[inline] pub fn shadow_initial(mut self) -> Self { self.push_shadow_slot(|s| s.outer_color = None); self }
            #[inline] pub fn shadow_inherit(mut self) -> Self { self.push_shadow_slot(|s| s.outer_color = Some(ColorExpr::Inherit)); self }
            #[inline] pub fn shadow_current(mut self) -> Self { self.push_shadow_slot(|s| s.outer_color = Some(ColorExpr::CurrentColor { alpha: None })); self }
            #[inline] pub fn shadow_transparent(mut self) -> Self { self.push_shadow_slot(|s| s.outer_color = Some(ColorExpr::Solid(IssColor::TRANSPARENT))); self }
            #[inline] pub fn inset_shadow_none(mut self) -> Self { self.push_shadow_slot(|s| s.inset_preset = Some(ShadowPreset::None)); self }
            #[inline] pub fn inset_shadow_2xs(mut self) -> Self { self.push_shadow_slot(|s| s.inset_preset = Some(ShadowPreset::TwoXs)); self }
            #[inline] pub fn inset_shadow_xs(mut self) -> Self { self.push_shadow_slot(|s| s.inset_preset = Some(ShadowPreset::Xs)); self }
            #[inline] pub fn inset_shadow_sm(mut self) -> Self { self.push_shadow_slot(|s| s.inset_preset = Some(ShadowPreset::Sm)); self }
            #[inline] pub fn inset_shadow_initial(mut self) -> Self { self.push_shadow_slot(|s| s.inset_color = None); self }
            #[inline] pub fn inset_shadow_inherit(mut self) -> Self { self.push_shadow_slot(|s| s.inset_color = Some(ColorExpr::Inherit)); self }
            #[inline] pub fn inset_shadow_current(mut self) -> Self { self.push_shadow_slot(|s| s.inset_color = Some(ColorExpr::CurrentColor { alpha: None })); self }
            #[inline] pub fn inset_shadow_transparent(mut self) -> Self { self.push_shadow_slot(|s| s.inset_color = Some(ColorExpr::Solid(IssColor::TRANSPARENT))); self }

            #[inline] pub fn ring_inset(mut self) -> Self { self.push_ring(RingDecl { inset: Some(true), ..RingDecl::empty() }); self }
            #[inline] pub fn ring_inherit(mut self) -> Self { self.push_ring(RingDecl { color: Some(ColorExpr::Inherit), ..RingDecl::empty() }); self }
            #[inline] pub fn ring_current(mut self) -> Self { self.push_ring(RingDecl { color: Some(ColorExpr::CurrentColor { alpha: None }), ..RingDecl::empty() }); self }
            #[inline] pub fn ring_transparent(mut self) -> Self { self.push_ring(RingDecl { color: Some(ColorExpr::Solid(IssColor::TRANSPARENT)), ..RingDecl::empty() }); self }
            #[inline] pub fn inset_ring(mut self) -> Self { self.push_ring(RingDecl { inset_width: Some(LengthExpr::Px(1.0)), ..RingDecl::empty() }); self }
            #[inline] pub fn inset_ring_0(mut self) -> Self { self.push_ring(RingDecl { inset_width: Some(LengthExpr::Px(0.0)), ..RingDecl::empty() }); self }
            #[inline] pub fn inset_ring_1(mut self) -> Self { self.push_ring(RingDecl { inset_width: Some(LengthExpr::Px(1.0)), ..RingDecl::empty() }); self }
            #[inline] pub fn inset_ring_2(mut self) -> Self { self.push_ring(RingDecl { inset_width: Some(LengthExpr::Px(2.0)), ..RingDecl::empty() }); self }
            #[inline] pub fn inset_ring_4(mut self) -> Self { self.push_ring(RingDecl { inset_width: Some(LengthExpr::Px(4.0)), ..RingDecl::empty() }); self }
            #[inline] pub fn inset_ring_8(mut self) -> Self { self.push_ring(RingDecl { inset_width: Some(LengthExpr::Px(8.0)), ..RingDecl::empty() }); self }
            #[inline] pub fn inset_ring_inherit(mut self) -> Self { self.push_ring(RingDecl { inset_color: Some(ColorExpr::Inherit), ..RingDecl::empty() }); self }
            #[inline] pub fn inset_ring_current(mut self) -> Self { self.push_ring(RingDecl { inset_color: Some(ColorExpr::CurrentColor { alpha: None }), ..RingDecl::empty() }); self }
            #[inline] pub fn inset_ring_transparent(mut self) -> Self { self.push_ring(RingDecl { inset_color: Some(ColorExpr::Solid(IssColor::TRANSPARENT)), ..RingDecl::empty() }); self }

            prop_fns! {
                text_shadow_none => PropValue::TextShadow(crate::values::BoxShadowDecl::None);
                text_shadow_2xs => PropValue::TextShadow(crate::values::BoxShadowDecl::Slots { slots: Arc::new(crate::values::BoxShadowSlots { outer_preset: Some(ShadowPreset::TwoXs), ..crate::values::BoxShadowSlots::empty() }), resets_prior: false });
                text_shadow_xs => PropValue::TextShadow(crate::values::BoxShadowDecl::Slots { slots: Arc::new(crate::values::BoxShadowSlots { outer_preset: Some(ShadowPreset::Xs), ..crate::values::BoxShadowSlots::empty() }), resets_prior: false });
                text_shadow_sm => PropValue::TextShadow(crate::values::BoxShadowDecl::Slots { slots: Arc::new(crate::values::BoxShadowSlots { outer_preset: Some(ShadowPreset::Sm), ..crate::values::BoxShadowSlots::empty() }), resets_prior: false });
                text_shadow_md => PropValue::TextShadow(crate::values::BoxShadowDecl::Slots { slots: Arc::new(crate::values::BoxShadowSlots { outer_preset: Some(ShadowPreset::Md), ..crate::values::BoxShadowSlots::empty() }), resets_prior: false });
                text_shadow_lg => PropValue::TextShadow(crate::values::BoxShadowDecl::Slots { slots: Arc::new(crate::values::BoxShadowSlots { outer_preset: Some(ShadowPreset::Lg), ..crate::values::BoxShadowSlots::empty() }), resets_prior: false });
                text_shadow_initial => PropValue::TextShadow(crate::values::BoxShadowDecl::Slots { slots: Arc::new(crate::values::BoxShadowSlots::empty()), resets_prior: false });
                text_shadow_inherit => PropValue::TextShadow(crate::values::BoxShadowDecl::Slots { slots: Arc::new(crate::values::BoxShadowSlots { outer_color: Some(ColorExpr::Inherit), ..crate::values::BoxShadowSlots::empty() }), resets_prior: false });
                text_shadow_current => PropValue::TextShadow(crate::values::BoxShadowDecl::Slots { slots: Arc::new(crate::values::BoxShadowSlots { outer_color: Some(ColorExpr::CurrentColor { alpha: None }), ..crate::values::BoxShadowSlots::empty() }), resets_prior: false });
                text_shadow_transparent => PropValue::TextShadow(crate::values::BoxShadowDecl::Slots { slots: Arc::new(crate::values::BoxShadowSlots { outer_color: Some(ColorExpr::Solid(IssColor::TRANSPARENT)), ..crate::values::BoxShadowSlots::empty() }), resets_prior: false });
                mix_blend_normal => PropValue::MixBlendMode(MixBlendMode::Normal);
                mix_blend_multiply => PropValue::MixBlendMode(MixBlendMode::Multiply);
                mix_blend_screen => PropValue::MixBlendMode(MixBlendMode::Screen);
                mix_blend_overlay => PropValue::MixBlendMode(MixBlendMode::Overlay);
                mix_blend_darken => PropValue::MixBlendMode(MixBlendMode::Darken);
                mix_blend_lighten => PropValue::MixBlendMode(MixBlendMode::Lighten);
                mix_blend_color_dodge => PropValue::MixBlendMode(MixBlendMode::ColorDodge);
                mix_blend_color_burn => PropValue::MixBlendMode(MixBlendMode::ColorBurn);
                mix_blend_hard_light => PropValue::MixBlendMode(MixBlendMode::HardLight);
                mix_blend_soft_light => PropValue::MixBlendMode(MixBlendMode::SoftLight);
                mix_blend_difference => PropValue::MixBlendMode(MixBlendMode::Difference);
                mix_blend_exclusion => PropValue::MixBlendMode(MixBlendMode::Exclusion);
                mix_blend_hue => PropValue::MixBlendMode(MixBlendMode::Hue);
                mix_blend_saturation => PropValue::MixBlendMode(MixBlendMode::Saturation);
                mix_blend_color => PropValue::MixBlendMode(MixBlendMode::Color);
                mix_blend_luminosity => PropValue::MixBlendMode(MixBlendMode::Luminosity);
                mix_blend_plus_darker => PropValue::MixBlendMode(MixBlendMode::PlusDarker);
                mix_blend_plus_lighter => PropValue::MixBlendMode(MixBlendMode::PlusLighter);
                                                                                                                                                                                                                                                                                mask_none => PropValue::MaskImage(MaskImageDecl::None);
            }

            #[inline] pub fn mask_clip_border(mut self) -> Self { self.push_mask_slot(|s| s.clip = Some(MaskClip::Border)); self }
            #[inline] pub fn mask_clip_padding(mut self) -> Self { self.push_mask_slot(|s| s.clip = Some(MaskClip::Padding)); self }
            #[inline] pub fn mask_clip_content(mut self) -> Self { self.push_mask_slot(|s| s.clip = Some(MaskClip::Content)); self }
            #[inline] pub fn mask_clip_fill(mut self) -> Self { self.push_mask_slot(|s| s.clip = Some(MaskClip::Fill)); self }
            #[inline] pub fn mask_clip_stroke(mut self) -> Self { self.push_mask_slot(|s| s.clip = Some(MaskClip::Stroke)); self }
            #[inline] pub fn mask_clip_view(mut self) -> Self { self.push_mask_slot(|s| s.clip = Some(MaskClip::View)); self }
            #[inline] pub fn mask_no_clip(mut self) -> Self { self.push_mask_slot(|s| s.clip = Some(MaskClip::NoClip)); self }
            #[inline] pub fn mask_add(mut self) -> Self { self.push_mask_slot(|s| s.composite = Some(MaskComposite::Add)); self }
            #[inline] pub fn mask_subtract(mut self) -> Self { self.push_mask_slot(|s| s.composite = Some(MaskComposite::Subtract)); self }
            #[inline] pub fn mask_intersect(mut self) -> Self { self.push_mask_slot(|s| s.composite = Some(MaskComposite::Intersect)); self }
            #[inline] pub fn mask_exclude(mut self) -> Self { self.push_mask_slot(|s| s.composite = Some(MaskComposite::Exclude)); self }
            #[inline] pub fn mask_alpha(mut self) -> Self { self.push_mask_slot(|s| s.mode = Some(MaskMode::Alpha)); self }
            #[inline] pub fn mask_luminance(mut self) -> Self { self.push_mask_slot(|s| s.mode = Some(MaskMode::Luminance)); self }
            #[inline] pub fn mask_match(mut self) -> Self { self.push_mask_slot(|s| s.mode = Some(MaskMode::MatchSource)); self }
            #[inline] pub fn mask_origin_border(mut self) -> Self { self.push_mask_slot(|s| s.origin = Some(MaskOrigin::Border)); self }
            #[inline] pub fn mask_origin_padding(mut self) -> Self { self.push_mask_slot(|s| s.origin = Some(MaskOrigin::Padding)); self }
            #[inline] pub fn mask_origin_content(mut self) -> Self { self.push_mask_slot(|s| s.origin = Some(MaskOrigin::Content)); self }
            #[inline] pub fn mask_origin_fill(mut self) -> Self { self.push_mask_slot(|s| s.origin = Some(MaskOrigin::Fill)); self }
            #[inline] pub fn mask_origin_stroke(mut self) -> Self { self.push_mask_slot(|s| s.origin = Some(MaskOrigin::Stroke)); self }
            #[inline] pub fn mask_origin_view(mut self) -> Self { self.push_mask_slot(|s| s.origin = Some(MaskOrigin::View)); self }
            #[inline] pub fn mask_top_left(mut self) -> Self { self.push_mask_slot(|s| s.position = Some(bg_pos_preset_to_lens(BgPositionPreset::TopLeft))); self }
            #[inline] pub fn mask_top(mut self) -> Self { self.push_mask_slot(|s| s.position = Some(bg_pos_preset_to_lens(BgPositionPreset::Top))); self }
            #[inline] pub fn mask_top_right(mut self) -> Self { self.push_mask_slot(|s| s.position = Some(bg_pos_preset_to_lens(BgPositionPreset::TopRight))); self }
            #[inline] pub fn mask_left(mut self) -> Self { self.push_mask_slot(|s| s.position = Some(bg_pos_preset_to_lens(BgPositionPreset::Left))); self }
            #[inline] pub fn mask_center(mut self) -> Self { self.push_mask_slot(|s| s.position = Some(bg_pos_preset_to_lens(BgPositionPreset::Center))); self }
            #[inline] pub fn mask_right(mut self) -> Self { self.push_mask_slot(|s| s.position = Some(bg_pos_preset_to_lens(BgPositionPreset::Right))); self }
            #[inline] pub fn mask_bottom_left(mut self) -> Self { self.push_mask_slot(|s| s.position = Some(bg_pos_preset_to_lens(BgPositionPreset::BottomLeft))); self }
            #[inline] pub fn mask_bottom(mut self) -> Self { self.push_mask_slot(|s| s.position = Some(bg_pos_preset_to_lens(BgPositionPreset::Bottom))); self }
            #[inline] pub fn mask_bottom_right(mut self) -> Self { self.push_mask_slot(|s| s.position = Some(bg_pos_preset_to_lens(BgPositionPreset::BottomRight))); self }
            #[inline] pub fn mask_repeat(mut self) -> Self { self.push_mask_slot(|s| s.repeat = Some(MaskRepeat::Repeat)); self }
            #[inline] pub fn mask_no_repeat(mut self) -> Self { self.push_mask_slot(|s| s.repeat = Some(MaskRepeat::NoRepeat)); self }
            #[inline] pub fn mask_repeat_x(mut self) -> Self { self.push_mask_slot(|s| s.repeat = Some(MaskRepeat::RepeatX)); self }
            #[inline] pub fn mask_repeat_y(mut self) -> Self { self.push_mask_slot(|s| s.repeat = Some(MaskRepeat::RepeatY)); self }
            #[inline] pub fn mask_repeat_space(mut self) -> Self { self.push_mask_slot(|s| s.repeat = Some(MaskRepeat::Space)); self }
            #[inline] pub fn mask_repeat_round(mut self) -> Self { self.push_mask_slot(|s| s.repeat = Some(MaskRepeat::Round)); self }
            #[inline] pub fn mask_auto(mut self) -> Self { self.push_mask_slot(|s| s.size = Some(BgSize::Auto)); self }
            #[inline] pub fn mask_cover(mut self) -> Self { self.push_mask_slot(|s| s.size = Some(BgSize::Cover)); self }
            #[inline] pub fn mask_contain(mut self) -> Self { self.push_mask_slot(|s| s.size = Some(BgSize::Contain)); self }
            #[inline] pub fn mask_type_alpha(mut self) -> Self { self.push_mask_slot(|s| s.mask_type = Some(MaskType::Alpha)); self }
            #[inline] pub fn mask_type_luminance(mut self) -> Self { self.push_mask_slot(|s| s.mask_type = Some(MaskType::Luminance)); self }
            #[inline] pub fn mask_linear(mut self) -> Self { self.push_mask_slot(|s| s.kind = Some(GradientKind::Linear { direction: LinearDirection::AngleDeg(0.0) })); self }
            #[inline] pub fn mask_radial(mut self) -> Self { self.push_mask_slot(|s| s.kind = Some(GradientKind::Radial { shape: RadialShape::Ellipse, size: RadialSizeSpec::Extent(RadialExtent::FarthestCorner), center: (LengthExpr::Percent(50.0), LengthExpr::Percent(50.0)) })); self }
            #[inline] pub fn mask_conic(mut self) -> Self { self.push_mask_slot(|s| s.kind = Some(GradientKind::Conic { from_angle_deg: 0.0, center: (LengthExpr::Percent(50.0), LengthExpr::Percent(50.0)) })); self }
            #[inline] pub fn mask_circle(mut self) -> Self { self.push_mask_slot(|s| s.radial_shape = Some(RadialShape::Circle)); self }
            #[inline] pub fn mask_ellipse(mut self) -> Self { self.push_mask_slot(|s| s.radial_shape = Some(RadialShape::Ellipse)); self }
            #[inline] pub fn mask_radial_circle(self) -> Self { self.mask_circle() }
            #[inline] pub fn mask_radial_ellipse(self) -> Self { self.mask_ellipse() }
            #[inline] pub fn mask_radial_closest_side(mut self) -> Self { self.push_mask_slot(|s| s.radial_extent = Some(RadialExtent::ClosestSide)); self }
            #[inline] pub fn mask_radial_farthest_side(mut self) -> Self { self.push_mask_slot(|s| s.radial_extent = Some(RadialExtent::FarthestSide)); self }
            #[inline] pub fn mask_radial_closest_corner(mut self) -> Self { self.push_mask_slot(|s| s.radial_extent = Some(RadialExtent::ClosestCorner)); self }
            #[inline] pub fn mask_radial_farthest_corner(mut self) -> Self { self.push_mask_slot(|s| s.radial_extent = Some(RadialExtent::FarthestCorner)); self }

            prop2_fns! {
                col_auto => PropValue::GridColumnStart(GridLine::Auto), PropValue::GridColumnEnd(GridLine::Auto);
                col_span_full => PropValue::GridColumnStart(GridLine::Line(1)), PropValue::GridColumnEnd(GridLine::Line(-1));
                row_auto => PropValue::GridRowStart(GridLine::Auto), PropValue::GridRowEnd(GridLine::Auto);
                row_span_full => PropValue::GridRowStart(GridLine::Line(1)), PropValue::GridRowEnd(GridLine::Line(-1));

                place_content_center => PropValue::AlignContent(AlignContent::Center), PropValue::JustifyContent(JustifyContent::Center);
                place_content_start => PropValue::AlignContent(AlignContent::Start), PropValue::JustifyContent(JustifyContent::Start);
                place_content_end => PropValue::AlignContent(AlignContent::End), PropValue::JustifyContent(JustifyContent::End);
                place_content_between => PropValue::AlignContent(AlignContent::Between), PropValue::JustifyContent(JustifyContent::Between);
                place_content_around => PropValue::AlignContent(AlignContent::Around), PropValue::JustifyContent(JustifyContent::Around);
                place_content_evenly => PropValue::AlignContent(AlignContent::Evenly), PropValue::JustifyContent(JustifyContent::Evenly);
                place_content_baseline => PropValue::AlignContent(AlignContent::Baseline), PropValue::JustifyContent(JustifyContent::Start);
                place_content_stretch => PropValue::AlignContent(AlignContent::Stretch), PropValue::JustifyContent(JustifyContent::Stretch);

                place_items_start => PropValue::AlignItems(AlignItems::Start), PropValue::JustifyItems(JustifyItems::Start);
                place_items_end => PropValue::AlignItems(AlignItems::End), PropValue::JustifyItems(JustifyItems::End);
                place_items_center => PropValue::AlignItems(AlignItems::Center), PropValue::JustifyItems(JustifyItems::Center);
                place_items_baseline => PropValue::AlignItems(AlignItems::Baseline), PropValue::JustifyItems(JustifyItems::Start);
                place_items_stretch => PropValue::AlignItems(AlignItems::Stretch), PropValue::JustifyItems(JustifyItems::Stretch);

                place_self_auto => PropValue::AlignSelf(AlignSelf::Auto), PropValue::JustifySelf(JustifySelf::Auto);
                place_self_start => PropValue::AlignSelf(AlignSelf::Start), PropValue::JustifySelf(JustifySelf::Start);
                place_self_end => PropValue::AlignSelf(AlignSelf::End), PropValue::JustifySelf(JustifySelf::End);
                place_self_center => PropValue::AlignSelf(AlignSelf::Center), PropValue::JustifySelf(JustifySelf::Center);
                place_self_stretch => PropValue::AlignSelf(AlignSelf::Stretch), PropValue::JustifySelf(JustifySelf::Stretch);

                overflow_hidden => PropValue::OverflowX(Overflow::Hidden), PropValue::OverflowY(Overflow::Hidden);
                overflow_clip => PropValue::OverflowX(Overflow::Clip), PropValue::OverflowY(Overflow::Clip);
                overflow_visible => PropValue::OverflowX(Overflow::Visible), PropValue::OverflowY(Overflow::Visible);
                overflow_auto => PropValue::OverflowX(Overflow::Auto), PropValue::OverflowY(Overflow::Auto);
                overflow_scroll => PropValue::OverflowX(Overflow::Scroll), PropValue::OverflowY(Overflow::Scroll);
                overscroll_auto => PropValue::OverscrollX(OverscrollBehavior::Auto), PropValue::OverscrollY(OverscrollBehavior::Auto);
                overscroll_contain => PropValue::OverscrollX(OverscrollBehavior::Contain), PropValue::OverscrollY(OverscrollBehavior::Contain);
                overscroll_none => PropValue::OverscrollX(OverscrollBehavior::None), PropValue::OverscrollY(OverscrollBehavior::None);

                inset_x_0 => PropValue::InsetLeft(OffsetExpr::Length(LengthExpr::Px(0.0))), PropValue::InsetRight(OffsetExpr::Length(LengthExpr::Px(0.0)));
                inset_x_auto => PropValue::InsetLeft(OffsetExpr::Auto), PropValue::InsetRight(OffsetExpr::Auto);
                inset_y_0 => PropValue::InsetTop(OffsetExpr::Length(LengthExpr::Px(0.0))), PropValue::InsetBottom(OffsetExpr::Length(LengthExpr::Px(0.0)));
                inset_y_auto => PropValue::InsetTop(OffsetExpr::Auto), PropValue::InsetBottom(OffsetExpr::Auto);
            }

            // Parameterized builders
            #[inline] pub fn aspect_ratio(mut self, w: impl Px, h: impl Px) -> Self { self.push_prop(PropValue::AspectRatio(AspectRatio::Ratio(w.to_px_raw(), h.to_px_raw()))); self }
            #[inline] pub fn columns(mut self, count: u16) -> Self { self.push_prop(PropValue::Columns(Columns::Count(count.max(1)))); self }
            #[inline] pub fn columns_width(mut self, px: impl Px) -> Self { self.push_prop(PropValue::Columns(Columns::Width(px.to_px_raw()))); self }
            #[inline] pub fn basis(mut self, u: impl TwUnit) -> Self { self.push_prop(PropValue::FlexBasis(SizeExpr::Length(LengthExpr::Px(u.to_px())))); self }
            #[inline] pub fn basis_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::FlexBasis(SizeExpr::Length(LengthExpr::Px(px.to_px_raw())))); self }
            #[inline] pub fn basis_frac(mut self, n: u16, d: u16) -> Self { self.push_prop(PropValue::FlexBasis(iss_length_to_size_expr(IssLength::Fraction(n, d)))); self }
            #[inline] pub fn basis_percent(mut self, pct: impl Px) -> Self { self.push_prop(PropValue::FlexBasis(SizeExpr::Length(LengthExpr::Percent(pct.to_px_raw())))); self }

            #[inline] pub fn flex_1(mut self) -> Self { self.push_prop(PropValue::FlexGrow(1.0)); self.push_prop(PropValue::FlexShrink(1.0)); self.push_prop(PropValue::FlexBasis(SizeExpr::Length(LengthExpr::Percent(0.0)))); self }
            #[inline] pub fn flex_auto(mut self) -> Self { self.push_prop(PropValue::FlexGrow(1.0)); self.push_prop(PropValue::FlexShrink(1.0)); self.push_prop(PropValue::FlexBasis(SizeExpr::Auto)); self }
            #[inline] pub fn flex_initial(mut self) -> Self { self.push_prop(PropValue::FlexGrow(0.0)); self.push_prop(PropValue::FlexShrink(1.0)); self.push_prop(PropValue::FlexBasis(SizeExpr::Auto)); self }
            #[inline] pub fn flex_none(mut self) -> Self { self.push_prop(PropValue::FlexGrow(0.0)); self.push_prop(PropValue::FlexShrink(0.0)); self.push_prop(PropValue::FlexBasis(SizeExpr::Auto)); self }
            #[inline] pub fn flex_num(mut self, n: impl Px) -> Self { self.push_prop(PropValue::FlexGrow(n.to_px_raw())); self.push_prop(PropValue::FlexShrink(1.0)); self.push_prop(PropValue::FlexBasis(SizeExpr::Length(LengthExpr::Percent(0.0)))); self }
            #[inline] pub fn flex_shorthand(mut self, g: impl Px, s: impl Px, b: IssLength) -> Self { self.push_prop(PropValue::FlexGrow(g.to_px_raw())); self.push_prop(PropValue::FlexShrink(s.to_px_raw())); self.push_prop(PropValue::FlexBasis(iss_length_to_size_expr(b))); self }
            #[inline] pub fn grow_n(mut self, n: impl Px) -> Self { self.push_prop(PropValue::FlexGrow(n.to_px_raw())); self }
            #[inline] pub fn shrink_n(mut self, n: impl Px) -> Self { self.push_prop(PropValue::FlexShrink(n.to_px_raw())); self }
            #[inline] pub fn order(mut self, n: i32) -> Self { self.push_prop(PropValue::Order(n)); self }

            #[inline] pub fn grid_cols(mut self, cols: u8) -> Self { self.push_prop(PropValue::GridTemplateColumns(GridTemplateSpec::RepeatEqual(u16::from(cols)))); self }
            #[inline] pub fn grid_cols_tracks(mut self, tracks: &[GridTrack]) -> Self {
                let v: Vec<_> = tracks.iter().map(|&t| grid_track_to_spec(t)).collect();
                self.push_prop(PropValue::GridTemplateColumns(GridTemplateSpec::Tracks(Arc::from(v))));
                self
            }
            #[inline] pub fn grid_cols_template(mut self, tpl: GridTemplate) -> Self { self.push_prop(PropValue::GridTemplateColumns(grid_template_to_spec(tpl))); self }
            #[inline] pub fn grid_rows(mut self, rows: u8) -> Self { self.push_prop(PropValue::GridTemplateRows(GridTemplateSpec::RepeatEqual(u16::from(rows)))); self }
            #[inline] pub fn grid_rows_tracks(mut self, tracks: &[GridTrack]) -> Self {
                let v: Vec<_> = tracks.iter().map(|&t| grid_track_to_spec(t)).collect();
                self.push_prop(PropValue::GridTemplateRows(GridTemplateSpec::Tracks(Arc::from(v))));
                self
            }
            #[inline] pub fn grid_rows_template(mut self, tpl: GridTemplate) -> Self { self.push_prop(PropValue::GridTemplateRows(grid_template_to_spec(tpl))); self }
            #[inline] pub fn col_span(mut self, n: u16) -> Self { let s = n.max(1); self.push_prop(PropValue::GridColumnStart(GridLine::Span(s))); self.push_prop(PropValue::GridColumnEnd(GridLine::Span(s))); self }
            #[inline] pub fn col_start(mut self, line: i16) -> Self { self.push_prop(PropValue::GridColumnStart(GridLine::Line(line))); self }
            #[inline] pub fn col_end(mut self, line: i16) -> Self { self.push_prop(PropValue::GridColumnEnd(GridLine::Line(line))); self }
            #[inline] pub fn col_lines(mut self, s: GridLine, e: GridLine) -> Self { self.push_prop(PropValue::GridColumnStart(s)); self.push_prop(PropValue::GridColumnEnd(e)); self }
            #[inline] pub fn row_span(mut self, n: u16) -> Self { let s = n.max(1); self.push_prop(PropValue::GridRowStart(GridLine::Span(s))); self.push_prop(PropValue::GridRowEnd(GridLine::Span(s))); self }
            #[inline] pub fn row_start(mut self, line: i16) -> Self { self.push_prop(PropValue::GridRowStart(GridLine::Line(line))); self }
            #[inline] pub fn row_end(mut self, line: i16) -> Self { self.push_prop(PropValue::GridRowEnd(GridLine::Line(line))); self }
            #[inline] pub fn row_lines(mut self, s: GridLine, e: GridLine) -> Self { self.push_prop(PropValue::GridRowStart(s)); self.push_prop(PropValue::GridRowEnd(e)); self }
            #[inline] pub fn auto_cols(mut self, track: GridTrack) -> Self { self.push_prop(PropValue::GridAutoColumns(grid_track_to_spec(track))); self }
            #[inline] pub fn auto_cols_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::GridAutoColumns(grid_track_to_spec(GridTrack::Px(px.to_px_raw())))); self }
            #[inline] pub fn auto_rows(mut self, track: GridTrack) -> Self { self.push_prop(PropValue::GridAutoRows(grid_track_to_spec(track))); self }
            #[inline] pub fn auto_rows_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::GridAutoRows(grid_track_to_spec(GridTrack::Px(px.to_px_raw())))); self }

            // Inset & offsets
            #[inline] pub fn inset_0(mut self) -> Self { let o = OffsetExpr::Length(LengthExpr::Px(0.0)); self.push_prop(PropValue::InsetTop(o.clone())); self.push_prop(PropValue::InsetRight(o.clone())); self.push_prop(PropValue::InsetBottom(o.clone())); self.push_prop(PropValue::InsetLeft(o)); self }
            #[inline] pub fn inset_auto(mut self) -> Self { self.push_prop(PropValue::InsetTop(OffsetExpr::Auto)); self.push_prop(PropValue::InsetRight(OffsetExpr::Auto)); self.push_prop(PropValue::InsetBottom(OffsetExpr::Auto)); self.push_prop(PropValue::InsetLeft(OffsetExpr::Auto)); self }
            #[inline] pub fn inset(mut self, u: impl TwUnit) -> Self { let o = OffsetExpr::Length(LengthExpr::Px(u.to_px())); self.push_prop(PropValue::InsetTop(o.clone())); self.push_prop(PropValue::InsetRight(o.clone())); self.push_prop(PropValue::InsetBottom(o.clone())); self.push_prop(PropValue::InsetLeft(o)); self }
            #[inline] pub fn inset_px(mut self, px: impl Px) -> Self { let o = OffsetExpr::Length(LengthExpr::Px(px.to_px_raw())); self.push_prop(PropValue::InsetTop(o.clone())); self.push_prop(PropValue::InsetRight(o.clone())); self.push_prop(PropValue::InsetBottom(o.clone())); self.push_prop(PropValue::InsetLeft(o)); self }
            #[inline] pub fn inset_frac(mut self, n: i16, d: u16) -> Self { let o = iss_offset_to_offset_expr(IssOffset::Fraction(n, d)); self.push_prop(PropValue::InsetTop(o.clone())); self.push_prop(PropValue::InsetRight(o.clone())); self.push_prop(PropValue::InsetBottom(o.clone())); self.push_prop(PropValue::InsetLeft(o)); self }
            #[inline] pub fn inset_half(self) -> Self { self.inset_frac(1, 2) }
            #[inline] pub fn inset_x(mut self, u: impl TwUnit) -> Self { let o = OffsetExpr::Length(LengthExpr::Px(u.to_px())); self.push_prop(PropValue::InsetLeft(o.clone())); self.push_prop(PropValue::InsetRight(o)); self }
            #[inline] pub fn inset_x_frac(mut self, n: i16, d: u16) -> Self { let o = iss_offset_to_offset_expr(IssOffset::Fraction(n, d)); self.push_prop(PropValue::InsetLeft(o.clone())); self.push_prop(PropValue::InsetRight(o)); self }
            #[inline] pub fn inset_y(mut self, u: impl TwUnit) -> Self { let o = OffsetExpr::Length(LengthExpr::Px(u.to_px())); self.push_prop(PropValue::InsetTop(o.clone())); self.push_prop(PropValue::InsetBottom(o)); self }
            #[inline] pub fn inset_y_frac(mut self, n: i16, d: u16) -> Self { let o = iss_offset_to_offset_expr(IssOffset::Fraction(n, d)); self.push_prop(PropValue::InsetTop(o.clone())); self.push_prop(PropValue::InsetBottom(o)); self }
            #[inline] pub fn top(mut self, u: impl TwUnit) -> Self { self.push_prop(PropValue::InsetTop(OffsetExpr::Length(LengthExpr::Px(u.to_px())))); self }
            #[inline] pub fn top_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::InsetTop(OffsetExpr::Length(LengthExpr::Px(px.to_px_raw())))); self }
            #[inline] pub fn top_frac(mut self, n: i16, d: u16) -> Self { self.push_prop(PropValue::InsetTop(iss_offset_to_offset_expr(IssOffset::Fraction(n, d)))); self }
            #[inline] pub fn right(mut self, u: impl TwUnit) -> Self { self.push_prop(PropValue::InsetRight(OffsetExpr::Length(LengthExpr::Px(u.to_px())))); self }
            #[inline] pub fn right_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::InsetRight(OffsetExpr::Length(LengthExpr::Px(px.to_px_raw())))); self }
            #[inline] pub fn right_frac(mut self, n: i16, d: u16) -> Self { self.push_prop(PropValue::InsetRight(iss_offset_to_offset_expr(IssOffset::Fraction(n, d)))); self }
            #[inline] pub fn bottom(mut self, u: impl TwUnit) -> Self { self.push_prop(PropValue::InsetBottom(OffsetExpr::Length(LengthExpr::Px(u.to_px())))); self }
            #[inline] pub fn bottom_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::InsetBottom(OffsetExpr::Length(LengthExpr::Px(px.to_px_raw())))); self }
            #[inline] pub fn bottom_frac(mut self, n: i16, d: u16) -> Self { self.push_prop(PropValue::InsetBottom(iss_offset_to_offset_expr(IssOffset::Fraction(n, d)))); self }
            #[inline] pub fn left(mut self, u: impl TwUnit) -> Self { self.push_prop(PropValue::InsetLeft(OffsetExpr::Length(LengthExpr::Px(u.to_px())))); self }
            #[inline] pub fn left_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::InsetLeft(OffsetExpr::Length(LengthExpr::Px(px.to_px_raw())))); self }
            #[inline] pub fn left_frac(mut self, n: i16, d: u16) -> Self { self.push_prop(PropValue::InsetLeft(iss_offset_to_offset_expr(IssOffset::Fraction(n, d)))); self }
            #[inline] pub fn start(mut self, u: impl TwUnit) -> Self { let o = OffsetExpr::Length(LengthExpr::Px(u.to_px())); self.push_dir_prop(DirMask::Ltr, PropValue::InsetLeft(o.clone())); self.push_dir_prop(DirMask::Rtl, PropValue::InsetRight(o)); self }
            #[inline] pub fn start_px(mut self, px: impl Px) -> Self { let o = OffsetExpr::Length(LengthExpr::Px(px.to_px_raw())); self.push_dir_prop(DirMask::Ltr, PropValue::InsetLeft(o.clone())); self.push_dir_prop(DirMask::Rtl, PropValue::InsetRight(o)); self }
            #[inline] pub fn start_frac(mut self, n: i16, d: u16) -> Self { let o = iss_offset_to_offset_expr(IssOffset::Fraction(n, d)); self.push_dir_prop(DirMask::Ltr, PropValue::InsetLeft(o.clone())); self.push_dir_prop(DirMask::Rtl, PropValue::InsetRight(o)); self }
            #[inline] pub fn end(mut self, u: impl TwUnit) -> Self { let o = OffsetExpr::Length(LengthExpr::Px(u.to_px())); self.push_dir_prop(DirMask::Ltr, PropValue::InsetRight(o.clone())); self.push_dir_prop(DirMask::Rtl, PropValue::InsetLeft(o)); self }
            #[inline] pub fn end_px(mut self, px: impl Px) -> Self { let o = OffsetExpr::Length(LengthExpr::Px(px.to_px_raw())); self.push_dir_prop(DirMask::Ltr, PropValue::InsetRight(o.clone())); self.push_dir_prop(DirMask::Rtl, PropValue::InsetLeft(o)); self }
            #[inline] pub fn end_frac(mut self, n: i16, d: u16) -> Self { let o = iss_offset_to_offset_expr(IssOffset::Fraction(n, d)); self.push_dir_prop(DirMask::Ltr, PropValue::InsetRight(o.clone())); self.push_dir_prop(DirMask::Rtl, PropValue::InsetLeft(o)); self }
            #[inline] pub fn z(mut self, z: i16) -> Self { self.push_prop(PropValue::ZIndex(ZIndex::Value(z))); self }

            // Colors, Backgrounds, Gradients, Opacity
            #[inline] pub fn bg(mut self, c: IssColor) -> Self { self.push_prop(PropValue::BackgroundColor(ColorExpr::Solid(c))); self }
            #[inline] pub fn bg_transparent(mut self) -> Self { self.push_prop(PropValue::BackgroundColor(ColorExpr::Solid(IssColor::TRANSPARENT))); self }
            #[inline] pub fn bg_inherit(mut self) -> Self { self.push_prop(PropValue::BackgroundColor(ColorExpr::Inherit)); self }
            #[inline] pub fn bg_current(mut self) -> Self { self.push_prop(PropValue::BackgroundColor(ColorExpr::CurrentColor { alpha: None })); self }
            #[inline] pub fn bg_linear_deg(mut self, deg: f32) -> Self { self.push_bg_slot(|s| s.kind = Some(GradientKind::Linear { direction: LinearDirection::AngleDeg(deg) })); self }
            #[inline] pub fn bg_radial_extent(mut self, ex: RadialExtent) -> Self { self.push_bg_slot(|s| s.radial_extent = Some(ex)); self }
            #[inline] pub fn bg_radial_at(mut self, x: BgCoord, y: BgCoord) -> Self { self.push_bg_slot(|s| s.grad_at = Some((bg_coord_to_len(x), bg_coord_to_len(y)))); self }
            #[inline] pub fn bg_conic_deg(mut self, deg: f32) -> Self { self.push_bg_slot(|s| s.kind = Some(GradientKind::Conic { from_angle_deg: deg, center: (LengthExpr::Percent(50.0), LengthExpr::Percent(50.0)) })); self }
            #[inline] pub fn bg_conic_at(mut self, x: BgCoord, y: BgCoord) -> Self { self.push_bg_slot(|s| s.grad_at = Some((bg_coord_to_len(x), bg_coord_to_len(y)))); self }
            #[inline] pub fn bg_interp(mut self, i: GradientInterp) -> Self { self.push_bg_slot(|s| s.interp = Some(i)); self }
            #[inline] pub fn from_color(mut self, c: IssColor) -> Self { self.push_bg_slot(|s| s.from = Some(GradientStopSpec { color: ColorExpr::Solid(c), position: None, position_end: None, hint: None })); self }
            #[inline] pub fn from_inherit(mut self) -> Self { self.push_bg_slot(|s| s.from = Some(GradientStopSpec { color: ColorExpr::Inherit, position: None, position_end: None, hint: None })); self }
            #[inline] pub fn from_current(mut self) -> Self { self.push_bg_slot(|s| s.from = Some(GradientStopSpec { color: ColorExpr::CurrentColor { alpha: None }, position: None, position_end: None, hint: None })); self }
            #[inline] pub fn from_pct(mut self, pct: f32) -> Self { self.push_bg_slot(|s| s.from_pos = Some(LengthExpr::Percent(pct))); self }
            #[inline] pub fn via_color(mut self, c: IssColor) -> Self { self.push_bg_slot(|s| s.via = ViaSlot::Set(GradientStopSpec { color: ColorExpr::Solid(c), position: None, position_end: None, hint: None })); self }
            #[inline] pub fn via_inherit(mut self) -> Self { self.push_bg_slot(|s| s.via = ViaSlot::Set(GradientStopSpec { color: ColorExpr::Inherit, position: None, position_end: None, hint: None })); self }
            #[inline] pub fn via_current(mut self) -> Self { self.push_bg_slot(|s| s.via = ViaSlot::Set(GradientStopSpec { color: ColorExpr::CurrentColor { alpha: None }, position: None, position_end: None, hint: None })); self }
            #[inline] pub fn via_pct(mut self, pct: f32) -> Self { self.push_bg_slot(|s| s.via_pos = Some(LengthExpr::Percent(pct))); self }
            #[inline] pub fn to_color(mut self, c: IssColor) -> Self { self.push_bg_slot(|s| s.to = Some(GradientStopSpec { color: ColorExpr::Solid(c), position: None, position_end: None, hint: None })); self }
            #[inline] pub fn to_inherit(mut self) -> Self { self.push_bg_slot(|s| s.to = Some(GradientStopSpec { color: ColorExpr::Inherit, position: None, position_end: None, hint: None })); self }
            #[inline] pub fn to_current(mut self) -> Self { self.push_bg_slot(|s| s.to = Some(GradientStopSpec { color: ColorExpr::CurrentColor { alpha: None }, position: None, position_end: None, hint: None })); self }
            #[inline] pub fn to_pct(mut self, pct: f32) -> Self { self.push_bg_slot(|s| s.to_pos = Some(LengthExpr::Percent(pct))); self }
            #[inline] pub fn bg_image_raw(mut self, raw: &str) -> Self {
                if let Some(decl) = crate::parser::spec_ast::parse_bg_image_decl_str(raw) {
                    self.push_prop(PropValue::BackgroundImage(decl));
                }
                self
            }
            #[inline] pub fn bg_position(mut self, x: BgCoord, y: BgCoord) -> Self { self.push_bg_slot(|s| s.position = Some((bg_coord_to_len(x), bg_coord_to_len(y)))); self }
            #[inline] pub fn bg_size(mut self, w: BgSizeDim, h: BgSizeDim) -> Self { self.push_bg_slot(|s| s.size = Some(BgSize::Custom(w, h))); self }
            #[inline] pub fn bg_size_px(mut self, w: impl Px, h: impl Px) -> Self { self.push_bg_slot(|s| s.size = Some(BgSize::Custom(BgSizeDim::Px(w.to_px_raw()), BgSizeDim::Px(h.to_px_raw())))); self }
            #[inline] pub fn opacity(mut self, pct: u8) -> Self { self.push_prop(PropValue::Opacity(f32::from(pct.min(100)) / 100.0)); self }
            #[inline] pub fn opacity_f32(mut self, alpha: f32) -> Self { self.push_prop(PropValue::Opacity(alpha.clamp(0.0, 1.0))); self }

            #[inline] pub fn bg_linear_to_t(mut self) -> Self { self.push_bg_slot(|s| s.kind = Some(GradientKind::Linear { direction: LinearDirection::SideOrCorner(GradientDirection::ToT) })); self }
            #[inline] pub fn bg_linear_to_tr(mut self) -> Self { self.push_bg_slot(|s| s.kind = Some(GradientKind::Linear { direction: LinearDirection::SideOrCorner(GradientDirection::ToTr) })); self }
            #[inline] pub fn bg_linear_to_r(mut self) -> Self { self.push_bg_slot(|s| s.kind = Some(GradientKind::Linear { direction: LinearDirection::SideOrCorner(GradientDirection::ToR) })); self }
            #[inline] pub fn bg_linear_to_br(mut self) -> Self { self.push_bg_slot(|s| s.kind = Some(GradientKind::Linear { direction: LinearDirection::SideOrCorner(GradientDirection::ToBr) })); self }
            #[inline] pub fn bg_linear_to_b(mut self) -> Self { self.push_bg_slot(|s| s.kind = Some(GradientKind::Linear { direction: LinearDirection::SideOrCorner(GradientDirection::ToB) })); self }
            #[inline] pub fn bg_linear_to_bl(mut self) -> Self { self.push_bg_slot(|s| s.kind = Some(GradientKind::Linear { direction: LinearDirection::SideOrCorner(GradientDirection::ToBl) })); self }
            #[inline] pub fn bg_linear_to_l(mut self) -> Self { self.push_bg_slot(|s| s.kind = Some(GradientKind::Linear { direction: LinearDirection::SideOrCorner(GradientDirection::ToL) })); self }
            #[inline] pub fn bg_linear_to_tl(mut self) -> Self { self.push_bg_slot(|s| s.kind = Some(GradientKind::Linear { direction: LinearDirection::SideOrCorner(GradientDirection::ToTl) })); self }
            #[inline] pub fn bg_radial(mut self) -> Self { self.push_bg_slot(|s| s.kind = Some(GradientKind::Radial { shape: RadialShape::Ellipse, size: RadialSizeSpec::Extent(RadialExtent::FarthestCorner), center: (LengthExpr::Percent(50.0), LengthExpr::Percent(50.0)) })); self }
            #[inline] pub fn bg_radial_circle(mut self) -> Self { self.push_bg_slot(|s| s.radial_shape = Some(RadialShape::Circle)); self }
            #[inline] pub fn bg_radial_ellipse(mut self) -> Self { self.push_bg_slot(|s| s.radial_shape = Some(RadialShape::Ellipse)); self }
            #[inline] pub fn bg_conic(self) -> Self { self.bg_conic_deg(0.0) }
            #[inline] pub fn bg_interp_oklab(self) -> Self { self.bg_interp(GradientInterp::Oklab) }
            #[inline] pub fn bg_interp_oklch(self) -> Self { self.bg_interp(GradientInterp::Oklch) }
            #[inline] pub fn bg_interp_srgb(self) -> Self { self.bg_interp(GradientInterp::Srgb) }
            #[inline] pub fn bg_interp_hsl(self) -> Self { self.bg_interp(GradientInterp::Hsl) }
            #[inline] pub fn bg_interp_longer(self) -> Self { self.bg_interp(GradientInterp::OklchLonger) }
            #[inline] pub fn bg_interp_shorter(self) -> Self { self.bg_interp(GradientInterp::OklchShorter) }
            #[inline] pub fn bg_interp_increasing(self) -> Self { self.bg_interp(GradientInterp::OklchIncreasing) }
            #[inline] pub fn bg_interp_decreasing(self) -> Self { self.bg_interp(GradientInterp::OklchDecreasing) }
            #[inline] pub fn via_none(mut self) -> Self { self.push_bg_slot(|s| s.via = ViaSlot::Cleared); self }
            #[inline] pub fn bg_top_left(mut self) -> Self { self.push_bg_slot(|s| s.position = Some(bg_pos_preset_to_lens(BgPositionPreset::TopLeft))); self }
            #[inline] pub fn bg_top(mut self) -> Self { self.push_bg_slot(|s| s.position = Some(bg_pos_preset_to_lens(BgPositionPreset::Top))); self }
            #[inline] pub fn bg_top_right(mut self) -> Self { self.push_bg_slot(|s| s.position = Some(bg_pos_preset_to_lens(BgPositionPreset::TopRight))); self }
            #[inline] pub fn bg_left(mut self) -> Self { self.push_bg_slot(|s| s.position = Some(bg_pos_preset_to_lens(BgPositionPreset::Left))); self }
            #[inline] pub fn bg_center(mut self) -> Self { self.push_bg_slot(|s| s.position = Some(bg_pos_preset_to_lens(BgPositionPreset::Center))); self }
            #[inline] pub fn bg_right(mut self) -> Self { self.push_bg_slot(|s| s.position = Some(bg_pos_preset_to_lens(BgPositionPreset::Right))); self }
            #[inline] pub fn bg_bottom_left(mut self) -> Self { self.push_bg_slot(|s| s.position = Some(bg_pos_preset_to_lens(BgPositionPreset::BottomLeft))); self }
            #[inline] pub fn bg_bottom(mut self) -> Self { self.push_bg_slot(|s| s.position = Some(bg_pos_preset_to_lens(BgPositionPreset::Bottom))); self }
            #[inline] pub fn bg_bottom_right(mut self) -> Self { self.push_bg_slot(|s| s.position = Some(bg_pos_preset_to_lens(BgPositionPreset::BottomRight))); self }

            prop_fns! {
                bg_none => PropValue::BackgroundImage(BgImageDecl::None);
                border_solid => PropValue::BorderStyle(BorderStyle::Solid);
                border_dashed => PropValue::BorderStyle(BorderStyle::Dashed);
                border_dotted => PropValue::BorderStyle(BorderStyle::Dotted);
                border_double => PropValue::BorderStyle(BorderStyle::Double);
                border_hidden => PropValue::BorderStyle(BorderStyle::Hidden);
                border_none => PropValue::BorderStyle(BorderStyle::None);
                divide_solid => PropValue::DivideStyle(BorderStyle::Solid);
                divide_dashed => PropValue::DivideStyle(BorderStyle::Dashed);
                divide_dotted => PropValue::DivideStyle(BorderStyle::Dotted);
                divide_double => PropValue::DivideStyle(BorderStyle::Double);
                divide_none => PropValue::DivideStyle(BorderStyle::None);
                divide_x_reverse => PropValue::DivideXReverse(true);
                divide_y_reverse => PropValue::DivideYReverse(true);
                divide_inherit => PropValue::DivideColor(ColorExpr::Inherit);
                divide_current => PropValue::DivideColor(ColorExpr::CurrentColor { alpha: None });
                outline_0 => PropValue::OutlineWidth(LengthExpr::Px(0.0));
                outline_1 => PropValue::OutlineWidth(LengthExpr::Px(1.0));
                outline_2 => PropValue::OutlineWidth(LengthExpr::Px(2.0));
                outline_4 => PropValue::OutlineWidth(LengthExpr::Px(4.0));
                outline_8 => PropValue::OutlineWidth(LengthExpr::Px(8.0));
                outline_solid => PropValue::OutlineStyle(OutlineStyle::Solid);
                outline_dashed => PropValue::OutlineStyle(OutlineStyle::Dashed);
                outline_dotted => PropValue::OutlineStyle(OutlineStyle::Dotted);
                outline_double => PropValue::OutlineStyle(OutlineStyle::Double);
                outline_none => PropValue::OutlineStyle(OutlineStyle::None);
                outline_hidden => PropValue::OutlineStyle(OutlineStyle::Hidden);
                outline_inherit => PropValue::OutlineColor(ColorExpr::Inherit);
                outline_current => PropValue::OutlineColor(ColorExpr::CurrentColor { alpha: None });
                outline_transparent => PropValue::OutlineColor(ColorExpr::Solid(IssColor::TRANSPARENT));
                outline_offset_0 => PropValue::OutlineOffset(LengthExpr::Px(0.0));
                outline_offset_1 => PropValue::OutlineOffset(LengthExpr::Px(1.0));
                outline_offset_2 => PropValue::OutlineOffset(LengthExpr::Px(2.0));
                outline_offset_4 => PropValue::OutlineOffset(LengthExpr::Px(4.0));
                outline_offset_8 => PropValue::OutlineOffset(LengthExpr::Px(8.0));
            }

            #[inline] pub fn border_inherit(mut self) -> Self { self.push_border_color(0b1111, ColorExpr::Inherit); self }
            #[inline] pub fn border_current(mut self) -> Self { self.push_border_color(0b1111, ColorExpr::CurrentColor { alpha: None }); self }
            #[inline] pub fn border_t_inherit(mut self) -> Self { self.push_border_color(0b0001, ColorExpr::Inherit); self }
            #[inline] pub fn border_t_current(mut self) -> Self { self.push_border_color(0b0001, ColorExpr::CurrentColor { alpha: None }); self }
            #[inline] pub fn border_r_inherit(mut self) -> Self { self.push_border_color(0b0010, ColorExpr::Inherit); self }
            #[inline] pub fn border_r_current(mut self) -> Self { self.push_border_color(0b0010, ColorExpr::CurrentColor { alpha: None }); self }
            #[inline] pub fn border_b_inherit(mut self) -> Self { self.push_border_color(0b0100, ColorExpr::Inherit); self }
            #[inline] pub fn border_b_current(mut self) -> Self { self.push_border_color(0b0100, ColorExpr::CurrentColor { alpha: None }); self }
            #[inline] pub fn border_l_inherit(mut self) -> Self { self.push_border_color(0b1000, ColorExpr::Inherit); self }
            #[inline] pub fn border_l_current(mut self) -> Self { self.push_border_color(0b1000, ColorExpr::CurrentColor { alpha: None }); self }
            #[inline] pub fn border_x_inherit(mut self) -> Self { self.push_border_color(0b1010, ColorExpr::Inherit); self }
            #[inline] pub fn border_x_current(mut self) -> Self { self.push_border_color(0b1010, ColorExpr::CurrentColor { alpha: None }); self }
            #[inline] pub fn border_y_inherit(mut self) -> Self { self.push_border_color(0b0101, ColorExpr::Inherit); self }
            #[inline] pub fn border_y_current(mut self) -> Self { self.push_border_color(0b0101, ColorExpr::CurrentColor { alpha: None }); self }
            #[inline] pub fn border_s_inherit(mut self) -> Self { self.push_border_color_logical(0b01, ColorExpr::Inherit); self }
            #[inline] pub fn border_s_current(mut self) -> Self { self.push_border_color_logical(0b01, ColorExpr::CurrentColor { alpha: None }); self }
            #[inline] pub fn border_e_inherit(mut self) -> Self { self.push_border_color_logical(0b10, ColorExpr::Inherit); self }
            #[inline] pub fn border_e_current(mut self) -> Self { self.push_border_color_logical(0b10, ColorExpr::CurrentColor { alpha: None }); self }
        }
    };
}

impl_visual_builders!(IssStyle);
impl_visual_builders!(VariantBuilder);
