//! Typed builder methods for backgrounds, gradients, borders, outlines, effects, masks, and filters.

use crate::color::IssColor;
use crate::parser::StyleSink;
use crate::style::*;
use super::{Px, TwUnit, VariantBuilder};

macro_rules! impl_visual_builders {
    ($target:ty) => {
        impl $target {
            op_fns! {
                // Section 8: Effects (#106..#119)
                shadow_none => StyleOp::Shadow(ShadowPreset::None);
                shadow_2xs => StyleOp::Shadow(ShadowPreset::TwoXs);
                shadow_xs => StyleOp::Shadow(ShadowPreset::Xs);
                shadow_sm => StyleOp::Shadow(ShadowPreset::Sm);
                shadow_md => StyleOp::Shadow(ShadowPreset::Md);
                shadow_lg => StyleOp::Shadow(ShadowPreset::Lg);
                shadow_xl => StyleOp::Shadow(ShadowPreset::Xl);
                shadow_2xl => StyleOp::Shadow(ShadowPreset::TwoXl);
                shadow_initial => StyleOp::ShadowColor(ShadowColor::Initial);
                shadow_inherit => StyleOp::ShadowColor(ShadowColor::Inherit);
                shadow_current => StyleOp::ShadowColor(ShadowColor::Current);
                shadow_transparent => StyleOp::ShadowColor(ShadowColor::Color(IssColor::TRANSPARENT));
                inset_shadow_none => StyleOp::InsetShadow(InsetShadowPreset::None);
                inset_shadow_2xs => StyleOp::InsetShadow(InsetShadowPreset::TwoXs);
                inset_shadow_xs => StyleOp::InsetShadow(InsetShadowPreset::Xs);
                inset_shadow_sm => StyleOp::InsetShadow(InsetShadowPreset::Sm);
                inset_shadow_initial => StyleOp::InsetShadowColor(ShadowColor::Initial);
                inset_shadow_inherit => StyleOp::InsetShadowColor(ShadowColor::Inherit);
                inset_shadow_current => StyleOp::InsetShadowColor(ShadowColor::Current);
                inset_shadow_transparent => StyleOp::InsetShadowColor(ShadowColor::Color(IssColor::TRANSPARENT));
                ring_inset => StyleOp::RingInset;
                ring_inherit => StyleOp::RingColorKeyword(BorderColorKeyword::Inherit);
                ring_current => StyleOp::RingColorKeyword(BorderColorKeyword::Current);
                ring_transparent => StyleOp::RingColor(IssColor::TRANSPARENT);
                inset_ring => StyleOp::InsetRingWidth(1.0);
                inset_ring_0 => StyleOp::InsetRingWidth(0.0);
                inset_ring_1 => StyleOp::InsetRingWidth(1.0);
                inset_ring_2 => StyleOp::InsetRingWidth(2.0);
                inset_ring_4 => StyleOp::InsetRingWidth(4.0);
                inset_ring_8 => StyleOp::InsetRingWidth(8.0);
                inset_ring_inherit => StyleOp::InsetRingColor(ShadowColor::Inherit);
                inset_ring_current => StyleOp::InsetRingColor(ShadowColor::Current);
                inset_ring_transparent => StyleOp::InsetRingColor(ShadowColor::Color(IssColor::TRANSPARENT));
                text_shadow_none => StyleOp::TextShadow(TextShadowPreset::None);
                text_shadow_2xs => StyleOp::TextShadow(TextShadowPreset::TwoXs);
                text_shadow_xs => StyleOp::TextShadow(TextShadowPreset::Xs);
                text_shadow_sm => StyleOp::TextShadow(TextShadowPreset::Sm);
                text_shadow_md => StyleOp::TextShadow(TextShadowPreset::Md);
                text_shadow_lg => StyleOp::TextShadow(TextShadowPreset::Lg);
                text_shadow_initial => StyleOp::TextShadowColor(ShadowColor::Initial);
                text_shadow_inherit => StyleOp::TextShadowColor(ShadowColor::Inherit);
                text_shadow_current => StyleOp::TextShadowColor(ShadowColor::Current);
                text_shadow_transparent => StyleOp::TextShadowColor(ShadowColor::Color(IssColor::TRANSPARENT));
                mix_blend_normal => StyleOp::MixBlendMode(MixBlendMode::Normal);
                mix_blend_multiply => StyleOp::MixBlendMode(MixBlendMode::Multiply);
                mix_blend_screen => StyleOp::MixBlendMode(MixBlendMode::Screen);
                mix_blend_overlay => StyleOp::MixBlendMode(MixBlendMode::Overlay);
                mix_blend_darken => StyleOp::MixBlendMode(MixBlendMode::Darken);
                mix_blend_lighten => StyleOp::MixBlendMode(MixBlendMode::Lighten);
                mix_blend_color_dodge => StyleOp::MixBlendMode(MixBlendMode::ColorDodge);
                mix_blend_color_burn => StyleOp::MixBlendMode(MixBlendMode::ColorBurn);
                mix_blend_hard_light => StyleOp::MixBlendMode(MixBlendMode::HardLight);
                mix_blend_soft_light => StyleOp::MixBlendMode(MixBlendMode::SoftLight);
                mix_blend_difference => StyleOp::MixBlendMode(MixBlendMode::Difference);
                mix_blend_exclusion => StyleOp::MixBlendMode(MixBlendMode::Exclusion);
                mix_blend_hue => StyleOp::MixBlendMode(MixBlendMode::Hue);
                mix_blend_saturation => StyleOp::MixBlendMode(MixBlendMode::Saturation);
                mix_blend_color => StyleOp::MixBlendMode(MixBlendMode::Color);
                mix_blend_luminosity => StyleOp::MixBlendMode(MixBlendMode::Luminosity);
                mix_blend_plus_darker => StyleOp::MixBlendMode(MixBlendMode::PlusDarker);
                mix_blend_plus_lighter => StyleOp::MixBlendMode(MixBlendMode::PlusLighter);
                bg_blend_normal => StyleOp::BgBlendMode(BgBlendMode::Normal);
                bg_blend_multiply => StyleOp::BgBlendMode(BgBlendMode::Multiply);
                bg_blend_screen => StyleOp::BgBlendMode(BgBlendMode::Screen);
                bg_blend_overlay => StyleOp::BgBlendMode(BgBlendMode::Overlay);
                bg_blend_darken => StyleOp::BgBlendMode(BgBlendMode::Darken);
                bg_blend_lighten => StyleOp::BgBlendMode(BgBlendMode::Lighten);
                bg_blend_color_dodge => StyleOp::BgBlendMode(BgBlendMode::ColorDodge);
                bg_blend_color_burn => StyleOp::BgBlendMode(BgBlendMode::ColorBurn);
                bg_blend_hard_light => StyleOp::BgBlendMode(BgBlendMode::HardLight);
                bg_blend_soft_light => StyleOp::BgBlendMode(BgBlendMode::SoftLight);
                bg_blend_difference => StyleOp::BgBlendMode(BgBlendMode::Difference);
                bg_blend_exclusion => StyleOp::BgBlendMode(BgBlendMode::Exclusion);
                bg_blend_hue => StyleOp::BgBlendMode(BgBlendMode::Hue);
                bg_blend_saturation => StyleOp::BgBlendMode(BgBlendMode::Saturation);
                bg_blend_color => StyleOp::BgBlendMode(BgBlendMode::Color);
                bg_blend_luminosity => StyleOp::BgBlendMode(BgBlendMode::Luminosity);
                mask_clip_border => StyleOp::MaskClip(MaskClip::Border);
                mask_clip_padding => StyleOp::MaskClip(MaskClip::Padding);
                mask_clip_content => StyleOp::MaskClip(MaskClip::Content);
                mask_clip_fill => StyleOp::MaskClip(MaskClip::Fill);
                mask_clip_stroke => StyleOp::MaskClip(MaskClip::Stroke);
                mask_clip_view => StyleOp::MaskClip(MaskClip::View);
                mask_no_clip => StyleOp::MaskClip(MaskClip::NoClip);
                mask_add => StyleOp::MaskComposite(MaskComposite::Add);
                mask_subtract => StyleOp::MaskComposite(MaskComposite::Subtract);
                mask_intersect => StyleOp::MaskComposite(MaskComposite::Intersect);
                mask_exclude => StyleOp::MaskComposite(MaskComposite::Exclude);
                mask_alpha => StyleOp::MaskMode(MaskMode::Alpha);
                mask_luminance => StyleOp::MaskMode(MaskMode::Luminance);
                mask_match => StyleOp::MaskMode(MaskMode::MatchSource);
                mask_origin_border => StyleOp::MaskOrigin(MaskOrigin::Border);
                mask_origin_padding => StyleOp::MaskOrigin(MaskOrigin::Padding);
                mask_origin_content => StyleOp::MaskOrigin(MaskOrigin::Content);
                mask_origin_fill => StyleOp::MaskOrigin(MaskOrigin::Fill);
                mask_origin_stroke => StyleOp::MaskOrigin(MaskOrigin::Stroke);
                mask_origin_view => StyleOp::MaskOrigin(MaskOrigin::View);
                mask_top_left => StyleOp::MaskPosPreset(BgPositionPreset::TopLeft);
                mask_top => StyleOp::MaskPosPreset(BgPositionPreset::Top);
                mask_top_right => StyleOp::MaskPosPreset(BgPositionPreset::TopRight);
                mask_left => StyleOp::MaskPosPreset(BgPositionPreset::Left);
                mask_center => StyleOp::MaskPosPreset(BgPositionPreset::Center);
                mask_right => StyleOp::MaskPosPreset(BgPositionPreset::Right);
                mask_bottom_left => StyleOp::MaskPosPreset(BgPositionPreset::BottomLeft);
                mask_bottom => StyleOp::MaskPosPreset(BgPositionPreset::Bottom);
                mask_bottom_right => StyleOp::MaskPosPreset(BgPositionPreset::BottomRight);
                mask_repeat => StyleOp::MaskRepeat(MaskRepeat::Repeat);
                mask_no_repeat => StyleOp::MaskRepeat(MaskRepeat::NoRepeat);
                mask_repeat_x => StyleOp::MaskRepeat(MaskRepeat::RepeatX);
                mask_repeat_y => StyleOp::MaskRepeat(MaskRepeat::RepeatY);
                mask_repeat_space => StyleOp::MaskRepeat(MaskRepeat::Space);
                mask_repeat_round => StyleOp::MaskRepeat(MaskRepeat::Round);
                mask_auto => StyleOp::MaskSizePreset(BgSizePreset::Auto);
                mask_cover => StyleOp::MaskSizePreset(BgSizePreset::Cover);
                mask_contain => StyleOp::MaskSizePreset(BgSizePreset::Contain);
                mask_type_alpha => StyleOp::MaskType(MaskType::Alpha);
                mask_type_luminance => StyleOp::MaskType(MaskType::Luminance);
                mask_none => StyleOp::MaskNone;
                mask_linear => StyleOp::MaskLinearAngle(0.0);
                mask_radial => StyleOp::MaskRadial;
                mask_conic => StyleOp::MaskConicAngle(0.0);
                mask_circle => StyleOp::MaskRadialShape(RadialShape::Circle);
                mask_ellipse => StyleOp::MaskRadialShape(RadialShape::Ellipse);
                mask_radial_circle => StyleOp::MaskRadialShape(RadialShape::Circle);
                mask_radial_ellipse => StyleOp::MaskRadialShape(RadialShape::Ellipse);
                mask_radial_closest_side => StyleOp::MaskRadialExtent(RadialExtent::ClosestSide);
                mask_radial_farthest_side => StyleOp::MaskRadialExtent(RadialExtent::FarthestSide);
                mask_radial_closest_corner => StyleOp::MaskRadialExtent(RadialExtent::ClosestCorner);
                mask_radial_farthest_corner => StyleOp::MaskRadialExtent(RadialExtent::FarthestCorner);

            }

            op2_fns! {
                col_auto => StyleOp::GridColStart(GridLine::Auto), StyleOp::GridColEnd(GridLine::Auto);
                col_span_full => StyleOp::GridColStart(GridLine::Line(1)), StyleOp::GridColEnd(GridLine::Line(-1));
                row_auto => StyleOp::GridRowStart(GridLine::Auto), StyleOp::GridRowEnd(GridLine::Auto);
                row_span_full => StyleOp::GridRowStart(GridLine::Line(1)), StyleOp::GridRowEnd(GridLine::Line(-1));

                place_content_center => StyleOp::AlignContent(AlignContent::Center), StyleOp::JustifyContent(JustifyContent::Center);
                place_content_start => StyleOp::AlignContent(AlignContent::Start), StyleOp::JustifyContent(JustifyContent::Start);
                place_content_end => StyleOp::AlignContent(AlignContent::End), StyleOp::JustifyContent(JustifyContent::End);
                place_content_between => StyleOp::AlignContent(AlignContent::Between), StyleOp::JustifyContent(JustifyContent::Between);
                place_content_around => StyleOp::AlignContent(AlignContent::Around), StyleOp::JustifyContent(JustifyContent::Around);
                place_content_evenly => StyleOp::AlignContent(AlignContent::Evenly), StyleOp::JustifyContent(JustifyContent::Evenly);
                place_content_baseline => StyleOp::AlignContent(AlignContent::Baseline), StyleOp::JustifyContent(JustifyContent::Start);
                place_content_stretch => StyleOp::AlignContent(AlignContent::Stretch), StyleOp::JustifyContent(JustifyContent::Stretch);

                place_items_start => StyleOp::AlignItems(AlignItems::Start), StyleOp::JustifyItems(JustifyItems::Start);
                place_items_end => StyleOp::AlignItems(AlignItems::End), StyleOp::JustifyItems(JustifyItems::End);
                place_items_center => StyleOp::AlignItems(AlignItems::Center), StyleOp::JustifyItems(JustifyItems::Center);
                place_items_baseline => StyleOp::AlignItems(AlignItems::Baseline), StyleOp::JustifyItems(JustifyItems::Start);
                place_items_stretch => StyleOp::AlignItems(AlignItems::Stretch), StyleOp::JustifyItems(JustifyItems::Stretch);

                place_self_auto => StyleOp::AlignSelf(AlignSelf::Auto), StyleOp::JustifySelf(JustifySelf::Auto);
                place_self_start => StyleOp::AlignSelf(AlignSelf::Start), StyleOp::JustifySelf(JustifySelf::Start);
                place_self_end => StyleOp::AlignSelf(AlignSelf::End), StyleOp::JustifySelf(JustifySelf::End);
                place_self_center => StyleOp::AlignSelf(AlignSelf::Center), StyleOp::JustifySelf(JustifySelf::Center);
                place_self_stretch => StyleOp::AlignSelf(AlignSelf::Stretch), StyleOp::JustifySelf(JustifySelf::Stretch);

                overflow_hidden => StyleOp::OverflowX(Overflow::Hidden), StyleOp::OverflowY(Overflow::Hidden);
                overflow_clip => StyleOp::OverflowX(Overflow::Clip), StyleOp::OverflowY(Overflow::Clip);
                overflow_visible => StyleOp::OverflowX(Overflow::Visible), StyleOp::OverflowY(Overflow::Visible);
                overflow_auto => StyleOp::OverflowX(Overflow::Auto), StyleOp::OverflowY(Overflow::Auto);
                overflow_scroll => StyleOp::OverflowX(Overflow::Scroll), StyleOp::OverflowY(Overflow::Scroll);
                overscroll_auto => StyleOp::OverscrollX(OverscrollBehavior::Auto), StyleOp::OverscrollY(OverscrollBehavior::Auto);
                overscroll_contain => StyleOp::OverscrollX(OverscrollBehavior::Contain), StyleOp::OverscrollY(OverscrollBehavior::Contain);
                overscroll_none => StyleOp::OverscrollX(OverscrollBehavior::None), StyleOp::OverscrollY(OverscrollBehavior::None);

                inset_x_0 => StyleOp::PosLeft(IssOffset::Px(0.0)), StyleOp::PosRight(IssOffset::Px(0.0));
                inset_x_auto => StyleOp::PosLeft(IssOffset::Auto), StyleOp::PosRight(IssOffset::Auto);
                inset_y_0 => StyleOp::PosTop(IssOffset::Px(0.0)), StyleOp::PosBottom(IssOffset::Px(0.0));
                inset_y_auto => StyleOp::PosTop(IssOffset::Auto), StyleOp::PosBottom(IssOffset::Auto);
            }

            // Parameterized builders
            #[inline] pub fn aspect_ratio(mut self, w: impl Px, h: impl Px) -> Self { self.push_op(StyleOp::AspectRatio(AspectRatio::Ratio(w.to_px_raw(), h.to_px_raw()))); self }
            #[inline] pub fn columns(mut self, count: u16) -> Self { self.push_op(StyleOp::Columns(Columns::Count(count.max(1)))); self }
            #[inline] pub fn columns_width(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Columns(Columns::Width(px.to_px_raw()))); self }
            #[inline] pub fn basis(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::FlexBasis(IssLength::Px(u.to_px()))); self }
            #[inline] pub fn basis_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::FlexBasis(IssLength::Px(px.to_px_raw()))); self }
            #[inline] pub fn basis_frac(mut self, n: u16, d: u16) -> Self { self.push_op(StyleOp::FlexBasis(IssLength::Fraction(n, d))); self }
            #[inline] pub fn basis_percent(mut self, pct: impl Px) -> Self { self.push_op(StyleOp::FlexBasis(IssLength::Percent(pct.to_px_raw()))); self }

            #[inline] pub fn flex_1(mut self) -> Self { self.push_op_with_order(StyleOp::FlexGrow(1.0), PropertyOrder::FLEX_SHORTHAND); self.push_op_with_order(StyleOp::FlexShrink(1.0), PropertyOrder::FLEX_SHORTHAND); self.push_op_with_order(StyleOp::FlexBasis(IssLength::Percent(0.0)), PropertyOrder::FLEX_SHORTHAND); self }
            #[inline] pub fn flex_auto(mut self) -> Self { self.push_op_with_order(StyleOp::FlexGrow(1.0), PropertyOrder::FLEX_SHORTHAND); self.push_op_with_order(StyleOp::FlexShrink(1.0), PropertyOrder::FLEX_SHORTHAND); self.push_op_with_order(StyleOp::FlexBasis(IssLength::Auto), PropertyOrder::FLEX_SHORTHAND); self }
            #[inline] pub fn flex_initial(mut self) -> Self { self.push_op_with_order(StyleOp::FlexGrow(0.0), PropertyOrder::FLEX_SHORTHAND); self.push_op_with_order(StyleOp::FlexShrink(1.0), PropertyOrder::FLEX_SHORTHAND); self.push_op_with_order(StyleOp::FlexBasis(IssLength::Auto), PropertyOrder::FLEX_SHORTHAND); self }
            #[inline] pub fn flex_none(mut self) -> Self { self.push_op_with_order(StyleOp::FlexGrow(0.0), PropertyOrder::FLEX_SHORTHAND); self.push_op_with_order(StyleOp::FlexShrink(0.0), PropertyOrder::FLEX_SHORTHAND); self.push_op_with_order(StyleOp::FlexBasis(IssLength::Auto), PropertyOrder::FLEX_SHORTHAND); self }
            #[inline] pub fn flex_num(mut self, n: impl Px) -> Self { self.push_op_with_order(StyleOp::FlexGrow(n.to_px_raw()), PropertyOrder::FLEX_SHORTHAND); self.push_op_with_order(StyleOp::FlexShrink(1.0), PropertyOrder::FLEX_SHORTHAND); self.push_op_with_order(StyleOp::FlexBasis(IssLength::Percent(0.0)), PropertyOrder::FLEX_SHORTHAND); self }
            #[inline] pub fn flex_shorthand(mut self, g: impl Px, s: impl Px, b: IssLength) -> Self { self.push_op_with_order(StyleOp::FlexGrow(g.to_px_raw()), PropertyOrder::FLEX_SHORTHAND); self.push_op_with_order(StyleOp::FlexShrink(s.to_px_raw()), PropertyOrder::FLEX_SHORTHAND); self.push_op_with_order(StyleOp::FlexBasis(b), PropertyOrder::FLEX_SHORTHAND); self }
            #[inline] pub fn grow_n(mut self, n: impl Px) -> Self { self.push_op(StyleOp::FlexGrow(n.to_px_raw())); self }
            #[inline] pub fn shrink_n(mut self, n: impl Px) -> Self { self.push_op(StyleOp::FlexShrink(n.to_px_raw())); self }
            #[inline] pub fn order(mut self, n: i32) -> Self { self.push_op(StyleOp::Order(n)); self }

            #[inline] pub fn grid_cols(mut self, cols: u8) -> Self { self.push_op(StyleOp::GridColsRepeat(cols)); self }
            #[inline] pub fn grid_cols_tracks(mut self, tracks: &[GridTrack]) -> Self {
                self.push_op(StyleOp::GridColsResetTracks);
                for &t in tracks.iter().take(crate::MAX_GRID_TRACKS) {
                    self.push_op(StyleOp::GridColsPushTrack(CompactGridTrack::from_track(t)));
                }
                self
            }
            #[inline] pub fn grid_cols_template(mut self, tpl: GridTemplate) -> Self {
                match tpl {
                    GridTemplate::None => self.push_op(StyleOp::GridColsNone),
                    GridTemplate::Subgrid => self.push_op(StyleOp::GridColsSubgrid),
                    GridTemplate::RepeatEqual(n) => self.push_op(StyleOp::GridColsRepeat(n)),
                    GridTemplate::Tracks { tracks, len } => {
                        self.push_op(StyleOp::GridColsResetTracks);
                        for &t in tracks.iter().take(len as usize) {
                            self.push_op(StyleOp::GridColsPushTrack(t));
                        }
                    }
                }
                self
            }
            #[inline] pub fn grid_rows(mut self, rows: u8) -> Self { self.push_op(StyleOp::GridRowsRepeat(rows)); self }
            #[inline] pub fn grid_rows_tracks(mut self, tracks: &[GridTrack]) -> Self {
                self.push_op(StyleOp::GridRowsResetTracks);
                for &t in tracks.iter().take(crate::MAX_GRID_TRACKS) {
                    self.push_op(StyleOp::GridRowsPushTrack(CompactGridTrack::from_track(t)));
                }
                self
            }
            #[inline] pub fn grid_rows_template(mut self, tpl: GridTemplate) -> Self {
                match tpl {
                    GridTemplate::None => self.push_op(StyleOp::GridRowsNone),
                    GridTemplate::Subgrid => self.push_op(StyleOp::GridRowsSubgrid),
                    GridTemplate::RepeatEqual(n) => self.push_op(StyleOp::GridRowsRepeat(n)),
                    GridTemplate::Tracks { tracks, len } => {
                        self.push_op(StyleOp::GridRowsResetTracks);
                        for &t in tracks.iter().take(len as usize) {
                            self.push_op(StyleOp::GridRowsPushTrack(t));
                        }
                    }
                }
                self
            }
            #[inline] pub fn col_span(mut self, n: u16) -> Self { let s = n.max(1); self.push_op_with_order(StyleOp::GridColStart(GridLine::Span(s)), PropertyOrder::GRID_COL_SHORTHAND); self.push_op_with_order(StyleOp::GridColEnd(GridLine::Span(s)), PropertyOrder::GRID_COL_SHORTHAND); self }
            #[inline] pub fn col_start(mut self, line: i16) -> Self { self.push_op(StyleOp::GridColStart(GridLine::Line(line))); self }
            #[inline] pub fn col_end(mut self, line: i16) -> Self { self.push_op(StyleOp::GridColEnd(GridLine::Line(line))); self }
            #[inline] pub fn col_lines(mut self, s: GridLine, e: GridLine) -> Self { self.push_op_with_order(StyleOp::GridColStart(s), PropertyOrder::GRID_COL_SHORTHAND); self.push_op_with_order(StyleOp::GridColEnd(e), PropertyOrder::GRID_COL_SHORTHAND); self }
            #[inline] pub fn row_span(mut self, n: u16) -> Self { let s = n.max(1); self.push_op_with_order(StyleOp::GridRowStart(GridLine::Span(s)), PropertyOrder::GRID_ROW_SHORTHAND); self.push_op_with_order(StyleOp::GridRowEnd(GridLine::Span(s)), PropertyOrder::GRID_ROW_SHORTHAND); self }
            #[inline] pub fn row_start(mut self, line: i16) -> Self { self.push_op(StyleOp::GridRowStart(GridLine::Line(line))); self }
            #[inline] pub fn row_end(mut self, line: i16) -> Self { self.push_op(StyleOp::GridRowEnd(GridLine::Line(line))); self }
            #[inline] pub fn row_lines(mut self, s: GridLine, e: GridLine) -> Self { self.push_op_with_order(StyleOp::GridRowStart(s), PropertyOrder::GRID_ROW_SHORTHAND); self.push_op_with_order(StyleOp::GridRowEnd(e), PropertyOrder::GRID_ROW_SHORTHAND); self }
            #[inline] pub fn auto_cols(mut self, track: GridTrack) -> Self { self.push_op(StyleOp::GridAutoColumns(CompactGridTrack::from_track(track))); self }
            #[inline] pub fn auto_cols_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::GridAutoColumns(CompactGridTrack::from_track(GridTrack::Px(px.to_px_raw())))); self }
            #[inline] pub fn auto_rows(mut self, track: GridTrack) -> Self { self.push_op(StyleOp::GridAutoRows(CompactGridTrack::from_track(track))); self }
            #[inline] pub fn auto_rows_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::GridAutoRows(CompactGridTrack::from_track(GridTrack::Px(px.to_px_raw())))); self }

            // Inset & offsets
            #[inline] pub fn inset_0(mut self) -> Self { let o = IssOffset::Px(0.0); self.push_op_with_order(StyleOp::PosTop(o), PropertyOrder::INSET_ALL); self.push_op_with_order(StyleOp::PosRight(o), PropertyOrder::INSET_ALL); self.push_op_with_order(StyleOp::PosBottom(o), PropertyOrder::INSET_ALL); self.push_op_with_order(StyleOp::PosLeft(o), PropertyOrder::INSET_ALL); self }
            #[inline] pub fn inset_auto(mut self) -> Self { let o = IssOffset::Auto; self.push_op_with_order(StyleOp::PosTop(o), PropertyOrder::INSET_ALL); self.push_op_with_order(StyleOp::PosRight(o), PropertyOrder::INSET_ALL); self.push_op_with_order(StyleOp::PosBottom(o), PropertyOrder::INSET_ALL); self.push_op_with_order(StyleOp::PosLeft(o), PropertyOrder::INSET_ALL); self }
            #[inline] pub fn inset(mut self, u: impl TwUnit) -> Self { let o = IssOffset::Px(u.to_px()); self.push_op_with_order(StyleOp::PosTop(o), PropertyOrder::INSET_ALL); self.push_op_with_order(StyleOp::PosRight(o), PropertyOrder::INSET_ALL); self.push_op_with_order(StyleOp::PosBottom(o), PropertyOrder::INSET_ALL); self.push_op_with_order(StyleOp::PosLeft(o), PropertyOrder::INSET_ALL); self }
            #[inline] pub fn inset_px(mut self, px: impl Px) -> Self { let o = IssOffset::Px(px.to_px_raw()); self.push_op_with_order(StyleOp::PosTop(o), PropertyOrder::INSET_ALL); self.push_op_with_order(StyleOp::PosRight(o), PropertyOrder::INSET_ALL); self.push_op_with_order(StyleOp::PosBottom(o), PropertyOrder::INSET_ALL); self.push_op_with_order(StyleOp::PosLeft(o), PropertyOrder::INSET_ALL); self }
            #[inline] pub fn inset_frac(mut self, n: i16, d: u16) -> Self { let o = IssOffset::Fraction(n, d); self.push_op_with_order(StyleOp::PosTop(o), PropertyOrder::INSET_ALL); self.push_op_with_order(StyleOp::PosRight(o), PropertyOrder::INSET_ALL); self.push_op_with_order(StyleOp::PosBottom(o), PropertyOrder::INSET_ALL); self.push_op_with_order(StyleOp::PosLeft(o), PropertyOrder::INSET_ALL); self }
            #[inline] pub fn inset_half(self) -> Self { self.inset_frac(1, 2) }
            #[inline] pub fn inset_x(mut self, u: impl TwUnit) -> Self { let o = IssOffset::Px(u.to_px()); self.push_op_with_order(StyleOp::PosLeft(o), PropertyOrder::INSET_AXIS); self.push_op_with_order(StyleOp::PosRight(o), PropertyOrder::INSET_AXIS); self }
            #[inline] pub fn inset_x_frac(mut self, n: i16, d: u16) -> Self { let o = IssOffset::Fraction(n, d); self.push_op_with_order(StyleOp::PosLeft(o), PropertyOrder::INSET_AXIS); self.push_op_with_order(StyleOp::PosRight(o), PropertyOrder::INSET_AXIS); self }
            #[inline] pub fn inset_y(mut self, u: impl TwUnit) -> Self { let o = IssOffset::Px(u.to_px()); self.push_op_with_order(StyleOp::PosTop(o), PropertyOrder::INSET_AXIS); self.push_op_with_order(StyleOp::PosBottom(o), PropertyOrder::INSET_AXIS); self }
            #[inline] pub fn inset_y_frac(mut self, n: i16, d: u16) -> Self { let o = IssOffset::Fraction(n, d); self.push_op_with_order(StyleOp::PosTop(o), PropertyOrder::INSET_AXIS); self.push_op_with_order(StyleOp::PosBottom(o), PropertyOrder::INSET_AXIS); self }
            #[inline] pub fn top(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::PosTop(IssOffset::Px(u.to_px()))); self }
            #[inline] pub fn top_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::PosTop(IssOffset::Px(px.to_px_raw()))); self }
            #[inline] pub fn top_frac(mut self, n: i16, d: u16) -> Self { self.push_op(StyleOp::PosTop(IssOffset::Fraction(n, d))); self }
            #[inline] pub fn right(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::PosRight(IssOffset::Px(u.to_px()))); self }
            #[inline] pub fn right_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::PosRight(IssOffset::Px(px.to_px_raw()))); self }
            #[inline] pub fn right_frac(mut self, n: i16, d: u16) -> Self { self.push_op(StyleOp::PosRight(IssOffset::Fraction(n, d))); self }
            #[inline] pub fn bottom(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::PosBottom(IssOffset::Px(u.to_px()))); self }
            #[inline] pub fn bottom_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::PosBottom(IssOffset::Px(px.to_px_raw()))); self }
            #[inline] pub fn bottom_frac(mut self, n: i16, d: u16) -> Self { self.push_op(StyleOp::PosBottom(IssOffset::Fraction(n, d))); self }
            #[inline] pub fn left(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::PosLeft(IssOffset::Px(u.to_px()))); self }
            #[inline] pub fn left_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::PosLeft(IssOffset::Px(px.to_px_raw()))); self }
            #[inline] pub fn left_frac(mut self, n: i16, d: u16) -> Self { self.push_op(StyleOp::PosLeft(IssOffset::Fraction(n, d))); self }
            #[inline] pub fn start(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::InsetInlineStart(IssOffset::Px(u.to_px()))); self }
            #[inline] pub fn start_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::InsetInlineStart(IssOffset::Px(px.to_px_raw()))); self }
            #[inline] pub fn start_frac(mut self, n: i16, d: u16) -> Self { self.push_op(StyleOp::InsetInlineStart(IssOffset::Fraction(n, d))); self }
            #[inline] pub fn end(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::InsetInlineEnd(IssOffset::Px(u.to_px()))); self }
            #[inline] pub fn end_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::InsetInlineEnd(IssOffset::Px(px.to_px_raw()))); self }
            #[inline] pub fn end_frac(mut self, n: i16, d: u16) -> Self { self.push_op(StyleOp::InsetInlineEnd(IssOffset::Fraction(n, d))); self }
            #[inline] pub fn z(mut self, z: i16) -> Self { self.push_op(StyleOp::ZIndex(ZIndex::Value(z))); self }

            // Colors, Backgrounds, Gradients, Opacity, Borders, Radius, Ring, Divide, Outline, Typography
            #[inline] pub fn bg(mut self, c: IssColor) -> Self { self.push_op(StyleOp::Bg(c)); self }
            #[inline] pub fn bg_transparent(mut self) -> Self { self.push_op(StyleOp::Bg(IssColor::TRANSPARENT)); self }
            #[inline] pub fn bg_inherit(mut self) -> Self { self.push_op(StyleOp::BgColorKeyword(BgColorKeyword::Inherit)); self }
            #[inline] pub fn bg_current(mut self) -> Self { self.push_op(StyleOp::BgColorKeyword(BgColorKeyword::Current)); self }
            #[inline] pub fn bg_linear_deg(mut self, deg: f32) -> Self { self.push_op(StyleOp::BgLinearAngle(deg)); self }
            #[inline] pub fn bg_radial_extent(mut self, ex: RadialExtent) -> Self { self.push_op(StyleOp::BgRadialExtent(ex)); self }
            #[inline] pub fn bg_radial_at(mut self, x: BgCoord, y: BgCoord) -> Self { self.push_op(StyleOp::BgGradAtX(x)); self.push_op(StyleOp::BgGradAtY(y)); self }
            #[inline] pub fn bg_conic_deg(mut self, deg: f32) -> Self { self.push_op(StyleOp::BgConic(deg)); self }
            #[inline] pub fn bg_conic_at(mut self, x: BgCoord, y: BgCoord) -> Self { self.push_op(StyleOp::BgGradAtX(x)); self.push_op(StyleOp::BgGradAtY(y)); self }
            #[inline] pub fn bg_interp(mut self, i: GradientInterp) -> Self { self.push_op(StyleOp::BgInterp(i)); self }
            #[inline] pub fn from_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::BgFromColor(c)); self }
            #[inline] pub fn from_inherit(mut self) -> Self { self.push_op(StyleOp::BgFromColorKeyword(BgColorKeyword::Inherit)); self }
            #[inline] pub fn from_current(mut self) -> Self { self.push_op(StyleOp::BgFromColorKeyword(BgColorKeyword::Current)); self }
            #[inline] pub fn from_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::BgFromPos(pct)); self }
            #[inline] pub fn via_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::BgViaColor(c)); self }
            #[inline] pub fn via_inherit(mut self) -> Self { self.push_op(StyleOp::BgViaColorKeyword(BgColorKeyword::Inherit)); self }
            #[inline] pub fn via_current(mut self) -> Self { self.push_op(StyleOp::BgViaColorKeyword(BgColorKeyword::Current)); self }
            #[inline] pub fn via_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::BgViaPos(pct)); self }
            #[inline] pub fn to_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::BgToColor(c)); self }
            #[inline] pub fn to_inherit(mut self) -> Self { self.push_op(StyleOp::BgToColorKeyword(BgColorKeyword::Inherit)); self }
            #[inline] pub fn to_current(mut self) -> Self { self.push_op(StyleOp::BgToColorKeyword(BgColorKeyword::Current)); self }
            #[inline] pub fn to_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::BgToPos(pct)); self }
            #[inline] pub fn bg_image_raw(mut self, raw: &str) -> Self { self.set_bg_image_str(raw); self }
            #[inline] pub fn bg_position(mut self, x: BgCoord, y: BgCoord) -> Self { self.push_op(StyleOp::BgPosX(x)); self.push_op(StyleOp::BgPosY(y)); self }
            #[inline] pub fn bg_size(mut self, w: BgSizeDim, h: BgSizeDim) -> Self { self.push_op(StyleOp::BgSizeX(w)); self.push_op(StyleOp::BgSizeY(h)); self }
            #[inline] pub fn bg_size_px(mut self, w: impl Px, h: impl Px) -> Self { self.push_op(StyleOp::BgSizeX(BgSizeDim::Px(w.to_px_raw()))); self.push_op(StyleOp::BgSizeY(BgSizeDim::Px(h.to_px_raw()))); self }
            #[inline] pub fn opacity(mut self, pct: u8) -> Self { self.push_op(StyleOp::Opacity(f32::from(pct.min(100)) / 100.0)); self }
            #[inline] pub fn opacity_f32(mut self, alpha: f32) -> Self { self.push_op(StyleOp::Opacity(alpha.clamp(0.0, 1.0))); self }

            op_fns! {
                // Section 6: Backgrounds (#90..#97)
                bg_fixed => StyleOp::BgAttachment(BgAttachment::Fixed);
                bg_local => StyleOp::BgAttachment(BgAttachment::Local);
                bg_scroll => StyleOp::BgAttachment(BgAttachment::Scroll);
                bg_clip_border => StyleOp::BgClip(BgClip::Border);
                bg_clip_padding => StyleOp::BgClip(BgClip::Padding);
                bg_clip_content => StyleOp::BgClip(BgClip::Content);
                bg_clip_text => StyleOp::BgClip(BgClip::Text);
                bg_origin_border => StyleOp::BgOrigin(BgOrigin::Border);
                bg_origin_padding => StyleOp::BgOrigin(BgOrigin::Padding);
                bg_origin_content => StyleOp::BgOrigin(BgOrigin::Content);
                bg_none => StyleOp::BgImageNone;
                bg_linear_to_t => StyleOp::BgLinearDir(GradientDirection::ToT);
                bg_linear_to_tr => StyleOp::BgLinearDir(GradientDirection::ToTr);
                bg_linear_to_r => StyleOp::BgLinearDir(GradientDirection::ToR);
                bg_linear_to_br => StyleOp::BgLinearDir(GradientDirection::ToBr);
                bg_linear_to_b => StyleOp::BgLinearDir(GradientDirection::ToB);
                bg_linear_to_bl => StyleOp::BgLinearDir(GradientDirection::ToBl);
                bg_linear_to_l => StyleOp::BgLinearDir(GradientDirection::ToL);
                bg_linear_to_tl => StyleOp::BgLinearDir(GradientDirection::ToTl);
                bg_radial => StyleOp::BgRadial;
                bg_radial_circle => StyleOp::BgRadialShape(RadialShape::Circle);
                bg_radial_ellipse => StyleOp::BgRadialShape(RadialShape::Ellipse);
                bg_conic => StyleOp::BgConic(0.0);
                bg_interp_oklab => StyleOp::BgInterp(GradientInterp::Oklab);
                bg_interp_oklch => StyleOp::BgInterp(GradientInterp::Oklch);
                bg_interp_srgb => StyleOp::BgInterp(GradientInterp::Srgb);
                bg_interp_hsl => StyleOp::BgInterp(GradientInterp::Hsl);
                bg_interp_longer => StyleOp::BgInterp(GradientInterp::OklchLonger);
                bg_interp_shorter => StyleOp::BgInterp(GradientInterp::OklchShorter);
                bg_interp_increasing => StyleOp::BgInterp(GradientInterp::OklchIncreasing);
                bg_interp_decreasing => StyleOp::BgInterp(GradientInterp::OklchDecreasing);
                via_none => StyleOp::BgViaNone;
                bg_top_left => StyleOp::BgPositionPreset(BgPositionPreset::TopLeft);
                bg_top => StyleOp::BgPositionPreset(BgPositionPreset::Top);
                bg_top_right => StyleOp::BgPositionPreset(BgPositionPreset::TopRight);
                bg_left => StyleOp::BgPositionPreset(BgPositionPreset::Left);
                bg_center => StyleOp::BgPositionPreset(BgPositionPreset::Center);
                bg_right => StyleOp::BgPositionPreset(BgPositionPreset::Right);
                bg_bottom_left => StyleOp::BgPositionPreset(BgPositionPreset::BottomLeft);
                bg_bottom => StyleOp::BgPositionPreset(BgPositionPreset::Bottom);
                bg_bottom_right => StyleOp::BgPositionPreset(BgPositionPreset::BottomRight);
                bg_repeat => StyleOp::BgRepeat(BgRepeat::Repeat);
                bg_no_repeat => StyleOp::BgRepeat(BgRepeat::NoRepeat);
                bg_repeat_x => StyleOp::BgRepeat(BgRepeat::RepeatX);
                bg_repeat_y => StyleOp::BgRepeat(BgRepeat::RepeatY);
                bg_repeat_space => StyleOp::BgRepeat(BgRepeat::Space);
                bg_repeat_round => StyleOp::BgRepeat(BgRepeat::Round);
                bg_auto => StyleOp::BgSizePreset(BgSizePreset::Auto);
                bg_cover => StyleOp::BgSizePreset(BgSizePreset::Cover);
                bg_contain => StyleOp::BgSizePreset(BgSizePreset::Contain);
                // Section 7: Border Styles, Divide Styles & Outlines (#101..#105)
                border_solid => StyleOp::BorderStyle(BorderStyle::Solid);
                border_dashed => StyleOp::BorderStyle(BorderStyle::Dashed);
                border_dotted => StyleOp::BorderStyle(BorderStyle::Dotted);
                border_double => StyleOp::BorderStyle(BorderStyle::Double);
                border_hidden => StyleOp::BorderStyle(BorderStyle::Hidden);
                border_none => StyleOp::BorderStyle(BorderStyle::None);
                border_inherit => StyleOp::BorderColorKeyword(BorderColorKeyword::Inherit);
                border_current => StyleOp::BorderColorKeyword(BorderColorKeyword::Current);
                border_t_inherit => StyleOp::BorderSideColorKeyword { mask: 0b0001, kw: BorderColorKeyword::Inherit };
                border_t_current => StyleOp::BorderSideColorKeyword { mask: 0b0001, kw: BorderColorKeyword::Current };
                border_r_inherit => StyleOp::BorderSideColorKeyword { mask: 0b0010, kw: BorderColorKeyword::Inherit };
                border_r_current => StyleOp::BorderSideColorKeyword { mask: 0b0010, kw: BorderColorKeyword::Current };
                border_b_inherit => StyleOp::BorderSideColorKeyword { mask: 0b0100, kw: BorderColorKeyword::Inherit };
                border_b_current => StyleOp::BorderSideColorKeyword { mask: 0b0100, kw: BorderColorKeyword::Current };
                border_l_inherit => StyleOp::BorderSideColorKeyword { mask: 0b1000, kw: BorderColorKeyword::Inherit };
                border_l_current => StyleOp::BorderSideColorKeyword { mask: 0b1000, kw: BorderColorKeyword::Current };
                border_x_inherit => StyleOp::BorderSideColorKeyword { mask: 0b1010, kw: BorderColorKeyword::Inherit };
                border_x_current => StyleOp::BorderSideColorKeyword { mask: 0b1010, kw: BorderColorKeyword::Current };
                border_y_inherit => StyleOp::BorderSideColorKeyword { mask: 0b0101, kw: BorderColorKeyword::Inherit };
                border_y_current => StyleOp::BorderSideColorKeyword { mask: 0b0101, kw: BorderColorKeyword::Current };
                border_s_inherit => StyleOp::BorderSideColorKeywordLogical { mask: 0b01, kw: BorderColorKeyword::Inherit };
                border_s_current => StyleOp::BorderSideColorKeywordLogical { mask: 0b01, kw: BorderColorKeyword::Current };
                border_e_inherit => StyleOp::BorderSideColorKeywordLogical { mask: 0b10, kw: BorderColorKeyword::Inherit };
                border_e_current => StyleOp::BorderSideColorKeywordLogical { mask: 0b10, kw: BorderColorKeyword::Current };
                divide_solid => StyleOp::DivideStyle(BorderStyle::Solid);
                divide_dashed => StyleOp::DivideStyle(BorderStyle::Dashed);
                divide_dotted => StyleOp::DivideStyle(BorderStyle::Dotted);
                divide_double => StyleOp::DivideStyle(BorderStyle::Double);
                divide_none => StyleOp::DivideStyle(BorderStyle::None);
                divide_x_reverse => StyleOp::DivideXReverse;
                divide_y_reverse => StyleOp::DivideYReverse;
                divide_inherit => StyleOp::DivideColorKeyword(BorderColorKeyword::Inherit);
                divide_current => StyleOp::DivideColorKeyword(BorderColorKeyword::Current);
                outline_0 => StyleOp::OutlineWidth(0.0);
                outline_1 => StyleOp::OutlineWidth(1.0);
                outline_2 => StyleOp::OutlineWidth(2.0);
                outline_4 => StyleOp::OutlineWidth(4.0);
                outline_8 => StyleOp::OutlineWidth(8.0);
                outline_solid => StyleOp::OutlineStyle(OutlineStyle::Solid);
                outline_dashed => StyleOp::OutlineStyle(OutlineStyle::Dashed);
                outline_dotted => StyleOp::OutlineStyle(OutlineStyle::Dotted);
                outline_double => StyleOp::OutlineStyle(OutlineStyle::Double);
                outline_none => StyleOp::OutlineStyle(OutlineStyle::None);
                outline_hidden => StyleOp::OutlineStyle(OutlineStyle::Hidden);
                outline_inherit => StyleOp::OutlineColor(OutlineColor::Inherit);
                outline_current => StyleOp::OutlineColor(OutlineColor::Current);
                outline_transparent => StyleOp::OutlineColor(OutlineColor::Color(IssColor::TRANSPARENT));
                outline_offset_0 => StyleOp::OutlineOffset(0.0);
                outline_offset_1 => StyleOp::OutlineOffset(1.0);
                outline_offset_2 => StyleOp::OutlineOffset(2.0);
                outline_offset_4 => StyleOp::OutlineOffset(4.0);
                outline_offset_8 => StyleOp::OutlineOffset(8.0);
            }
        }
    };
}

impl_visual_builders!(IssStyle);
impl_visual_builders!(VariantBuilder);
