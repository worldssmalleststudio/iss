//! Extended [`StyleOp`] application for effects, filters, tables, transforms, motion, SVG, and interactivity.

use super::*;

impl IssStyle {
    pub(super) fn apply_op_cold(&mut self, op: StyleOp) {
        match op {
            StyleOp::Shadow(sh) => {
                self.hot.flags.set_shadow(Some(sh));
                if sh == ShadowPreset::None
                    && self.cold.effects_ref().is_some_and(|e| e.shadow_alpha_q != ColdEffects::ALPHA_UNSET)
                {
                    self.cold.make_mut_effects().shadow_alpha_q = ColdEffects::ALPHA_UNSET;
                }
            }
            StyleOp::ShadowColor(c) => self.cold.make_mut_effects().set_shadow_color(Some(c)),
            StyleOp::ShadowAlpha(a) => {
                self.cold.make_mut_effects().shadow_alpha_q = ColdEffects::encode_alpha(a);
            }
            StyleOp::ShadowCustom(sh) => {
                self.hot.flags.set_shadow(Some(ShadowPreset::Custom));
                self.cold.make_mut_effects().outer_shadow_custom = sh;
            }
            StyleOp::InsetShadow(p) => {
                let e = self.cold.make_mut_effects();
                e.set_inset_shadow(Some(p));
                if p == InsetShadowPreset::None {
                    e.inset_shadow_alpha_q = ColdEffects::ALPHA_UNSET;
                }
            }
            StyleOp::InsetShadowColor(c) => self.cold.make_mut_effects().set_inset_shadow_color(Some(c)),
            StyleOp::InsetShadowAlpha(a) => {
                self.cold.make_mut_effects().inset_shadow_alpha_q = ColdEffects::encode_alpha(a);
            }
            StyleOp::InsetShadowCustom(sh) => {
                let e = self.cold.make_mut_effects();
                e.set_inset_shadow(Some(InsetShadowPreset::Custom));
                e.inset_shadow_custom = sh;
            }
            StyleOp::RingInset => self.cold.make_mut_effects().set_ring_inset(true),
            StyleOp::RingColorKeyword(kw) => {
                if self.cold.as_ref().is_some_and(|c| c.ring_color().is_some()) {
                    self.cold.make_mut().set_ring_color(None);
                }
                self.cold.make_mut_effects().set_ring_color_keyword(Some(kw));
            }
            StyleOp::InsetRingWidth(w) => self.cold.make_mut_effects().set_inset_ring_width(Some(w)),
            StyleOp::InsetRingColor(c) => self.cold.make_mut_effects().set_inset_ring_color(Some(c)),
            StyleOp::TextShadow(p) => {
                let e = self.cold.make_mut_effects();
                e.set_text_shadow(Some(p));
                if p == TextShadowPreset::None {
                    e.text_shadow_alpha_q = ColdEffects::ALPHA_UNSET;
                }
            }
            StyleOp::TextShadowColor(c) => self.cold.make_mut_effects().set_text_shadow_color(Some(c)),
            StyleOp::TextShadowAlpha(a) => {
                self.cold.make_mut_effects().text_shadow_alpha_q = ColdEffects::encode_alpha(a);
            }
            StyleOp::TextShadowCustom(sh) => {
                let e = self.cold.make_mut_effects();
                e.set_text_shadow(Some(TextShadowPreset::Custom));
                e.text_shadow_custom = sh;
            }
            StyleOp::MixBlendMode(m) => self.cold.make_mut_effects().set_mix_blend_mode(Some(m)),
            StyleOp::BgBlendMode(m) => self.cold.make_mut_effects().set_bg_blend_mode(Some(m)),
            StyleOp::MaskClip(c) => self.cold.make_mut_effects().set_mask_clip(Some(c)),
            StyleOp::MaskComposite(c) => self.cold.make_mut_effects().set_mask_composite(Some(c)),
            StyleOp::MaskMode(m) => self.cold.make_mut_effects().set_mask_mode(Some(m)),
            StyleOp::MaskOrigin(o) => self.cold.make_mut_effects().set_mask_origin(Some(o)),
            StyleOp::MaskPosPreset(p) => {
                let (x, y) = p.to_coords();
                let e = self.cold.make_mut_effects();
                e.set_mask_position_x(Some(x));
                e.set_mask_position_y(Some(y));
            }
            StyleOp::MaskPosX(x) => self.cold.make_mut_effects().set_mask_position_x(Some(x)),
            StyleOp::MaskPosY(y) => self.cold.make_mut_effects().set_mask_position_y(Some(y)),
            StyleOp::MaskRepeat(r) => self.cold.make_mut_effects().set_mask_repeat(Some(r)),
            StyleOp::MaskSizePreset(p) => {
                let sz = match p {
                    BgSizePreset::Auto => BgSize::Auto,
                    BgSizePreset::Cover => BgSize::Cover,
                    BgSizePreset::Contain => BgSize::Contain,
                };
                self.cold.make_mut_effects().set_mask_size(Some(sz));
            }
            StyleOp::MaskSizeX(dx) => {
                let e = self.cold.make_mut_effects();
                let dy = match e.mask_size() {
                    Some(BgSize::Custom(_, y)) => y,
                    _ => BgSizeDim::Auto,
                };
                e.set_mask_size(Some(BgSize::Custom(dx, dy)));
            }
            StyleOp::MaskSizeY(dy) => {
                let e = self.cold.make_mut_effects();
                let dx = match e.mask_size() {
                    Some(BgSize::Custom(x, _)) => x,
                    _ => BgSizeDim::Auto,
                };
                e.set_mask_size(Some(BgSize::Custom(dx, dy)));
            }
            StyleOp::MaskType(t) => self.cold.make_mut_effects().set_mask_type(Some(t)),
            StyleOp::MaskNone => {
                let e = self.cold.make_mut_effects();
                e.mask_flags = ColdEffects::MASK_NONE;
                self.clear_text_str_slot(TextStrSlot::MaskImageCustom);
            }
            StyleOp::MaskLinearAngle(deg) => {
                let e = self.cold.make_mut_effects();
                e.mask_flags = (e.mask_flags & !(ColdEffects::MASK_NONE | ColdEffects::MASK_ARBITRARY))
                    | ColdEffects::MASK_LINEAR;
                e.mask_linear_angle_q = ColdEffects::encode_q16(deg);
                self.clear_text_str_slot(TextStrSlot::MaskImageCustom);
            }
            StyleOp::MaskRadial => {
                let e = self.cold.make_mut_effects();
                e.mask_flags = (e.mask_flags & !(ColdEffects::MASK_NONE | ColdEffects::MASK_ARBITRARY))
                    | ColdEffects::MASK_RADIAL;
                self.clear_text_str_slot(TextStrSlot::MaskImageCustom);
            }
            StyleOp::MaskRadialShape(sh) => {
                let e = self.cold.make_mut_effects();
                e.set_mask_radial_shape(Some(sh));
            }
            StyleOp::MaskRadialExtent(ex) => {
                let e = self.cold.make_mut_effects();
                e.set_mask_radial_extent(Some(ex));
            }
            StyleOp::MaskRadialAtX(x) => self.cold.make_mut_effects().set_mask_radial_at_x(Some(x)),
            StyleOp::MaskRadialAtY(y) => self.cold.make_mut_effects().set_mask_radial_at_y(Some(y)),
            StyleOp::MaskConicAngle(deg) => {
                let e = self.cold.make_mut_effects();
                e.mask_flags = (e.mask_flags & !(ColdEffects::MASK_NONE | ColdEffects::MASK_ARBITRARY))
                    | ColdEffects::MASK_CONIC;
                e.mask_conic_angle_q = ColdEffects::encode_q16(deg);
                self.clear_text_str_slot(TextStrSlot::MaskImageCustom);
            }
            StyleOp::MaskStopColor { mask, is_to, color } => {
                let e = self.cold.make_mut_effects();
                e.mask_flags = (e.mask_flags & !(ColdEffects::MASK_NONE | ColdEffects::MASK_ARBITRARY))
                    | u16::from(mask & 0x7F);
                if is_to {
                    e.mask_to_color = color;
                } else {
                    e.mask_from_color = color;
                }
                for layer in 0..7usize {
                    if (mask & (1u8 << layer)) != 0 {
                        if is_to {
                            e.mask_stop_color_set |= 1u16 << (layer * 2 + 1);
                        } else {
                            e.mask_stop_color_set |= 1u16 << (layer * 2);
                        }
                    }
                }
                self.clear_text_str_slot(TextStrSlot::MaskImageCustom);
            }
            StyleOp::MaskStopPos { mask, is_to, is_px, val } => {
                let e = self.cold.make_mut_effects();
                e.mask_flags = (e.mask_flags & !(ColdEffects::MASK_NONE | ColdEffects::MASK_ARBITRARY))
                    | u16::from(mask & 0x7F);
                let q = MaskStops::encode_pos(val);
                for layer in 0..7usize {
                    if (mask & (1u8 << layer)) != 0 {
                        let bit = 1u16 << (layer * 2 + usize::from(is_to));
                        if is_to {
                            e.mask_stop_pos[layer][1] = q;
                        } else {
                            e.mask_stop_pos[layer][0] = q;
                        }
                        if is_px {
                            e.mask_stop_units |= bit;
                        } else {
                            e.mask_stop_units &= !bit;
                        }
                    }
                }
                self.clear_text_str_slot(TextStrSlot::MaskImageCustom);
            }
            StyleOp::FilterNone => {
                self.cold.make_mut_filters().set_filter_none();
                self.clear_text_str_slot(TextStrSlot::FilterCustom);
            }
            StyleOp::FilterBlur(px) => {
                self.cold.make_mut_filters().set_blur(px);
                self.clear_text_str_slot(TextStrSlot::FilterCustom);
            }
            StyleOp::FilterBlurNone => {
                self.cold.make_mut_filters().set_blur_none();
                self.clear_text_str_slot(TextStrSlot::FilterCustom);
            }
            StyleOp::FilterBrightness(f) => {
                self.cold.make_mut_filters().set_brightness(f);
                self.clear_text_str_slot(TextStrSlot::FilterCustom);
            }
            StyleOp::FilterContrast(f) => {
                self.cold.make_mut_filters().set_contrast(f);
                self.clear_text_str_slot(TextStrSlot::FilterCustom);
            }
            StyleOp::FilterDropShadow(p) => {
                self.cold.make_mut_filters().set_drop_shadow(Some(p));
                self.clear_text_str_slot(TextStrSlot::FilterCustom);
            }
            StyleOp::FilterDropShadowColor(c) => {
                self.cold.make_mut_filters().set_drop_shadow_color(Some(c));
            }
            StyleOp::FilterDropShadowAlpha(a) => {
                self.cold.make_mut_filters().set_drop_shadow_alpha(a);
            }
            StyleOp::FilterDropShadowCustom(sh) => {
                let fi = self.cold.make_mut_filters();
                fi.set_drop_shadow(Some(DropShadowPreset::Custom));
                fi.drop_shadow_custom = sh;
                self.clear_text_str_slot(TextStrSlot::FilterCustom);
            }
            StyleOp::FilterGrayscale(f) => {
                self.cold.make_mut_filters().set_grayscale(f);
                self.clear_text_str_slot(TextStrSlot::FilterCustom);
            }
            StyleOp::FilterHueRotate(deg) => {
                self.cold.make_mut_filters().set_hue_rotate(deg);
                self.clear_text_str_slot(TextStrSlot::FilterCustom);
            }
            StyleOp::FilterInvert(f) => {
                self.cold.make_mut_filters().set_invert(f);
                self.clear_text_str_slot(TextStrSlot::FilterCustom);
            }
            StyleOp::FilterSaturate(f) => {
                self.cold.make_mut_filters().set_saturate(f);
                self.clear_text_str_slot(TextStrSlot::FilterCustom);
            }
            StyleOp::FilterSepia(f) => {
                self.cold.make_mut_filters().set_sepia(f);
                self.clear_text_str_slot(TextStrSlot::FilterCustom);
            }
            StyleOp::BackdropFilterNone => {
                self.cold.make_mut_filters().set_backdrop_filter_none();
                self.clear_text_str_slot(TextStrSlot::BackdropFilterCustom);
            }
            StyleOp::BackdropBlur(px) => {
                self.cold.make_mut_filters().set_backdrop_blur(px);
                self.clear_text_str_slot(TextStrSlot::BackdropFilterCustom);
            }
            StyleOp::BackdropBlurNone => {
                self.cold.make_mut_filters().set_backdrop_blur_none();
                self.clear_text_str_slot(TextStrSlot::BackdropFilterCustom);
            }
            StyleOp::BackdropBrightness(f) => {
                self.cold.make_mut_filters().set_backdrop_brightness(f);
                self.clear_text_str_slot(TextStrSlot::BackdropFilterCustom);
            }
            StyleOp::BackdropContrast(f) => {
                self.cold.make_mut_filters().set_backdrop_contrast(f);
                self.clear_text_str_slot(TextStrSlot::BackdropFilterCustom);
            }
            StyleOp::BackdropGrayscale(f) => {
                self.cold.make_mut_filters().set_backdrop_grayscale(f);
                self.clear_text_str_slot(TextStrSlot::BackdropFilterCustom);
            }
            StyleOp::BackdropHueRotate(deg) => {
                self.cold.make_mut_filters().set_backdrop_hue_rotate(deg);
                self.clear_text_str_slot(TextStrSlot::BackdropFilterCustom);
            }
            StyleOp::BackdropInvert(f) => {
                self.cold.make_mut_filters().set_backdrop_invert(f);
                self.clear_text_str_slot(TextStrSlot::BackdropFilterCustom);
            }
            StyleOp::BackdropOpacity(f) => {
                self.cold.make_mut_filters().set_backdrop_opacity(f);
                self.clear_text_str_slot(TextStrSlot::BackdropFilterCustom);
            }
            StyleOp::BackdropSaturate(f) => {
                self.cold.make_mut_filters().set_backdrop_saturate(f);
                self.clear_text_str_slot(TextStrSlot::BackdropFilterCustom);
            }
            StyleOp::BackdropSepia(f) => {
                self.cold.make_mut_filters().set_backdrop_sepia(f);
                self.clear_text_str_slot(TextStrSlot::BackdropFilterCustom);
            }

            // Section 10: Tables (#140..#143)
            StyleOp::BorderCollapse(bc) => {
                self.cold.make_mut_transforms().set_border_collapse(Some(bc));
            }
            StyleOp::BorderSpacing(px) => {
                self.cold.make_mut_transforms().set_border_spacing(px);
            }
            StyleOp::BorderSpacingX(px) => {
                self.cold.make_mut_transforms().set_border_spacing_x(px);
            }
            StyleOp::BorderSpacingY(px) => {
                self.cold.make_mut_transforms().set_border_spacing_y(px);
            }
            StyleOp::TableLayout(tl) => {
                self.cold.make_mut_transforms().set_table_layout(Some(tl));
            }
            StyleOp::CaptionSide(cs) => {
                self.cold.make_mut_transforms().set_caption_side(Some(cs));
            }

            // Section 12: Transforms & Zoom (#150..#160)
            StyleOp::BackfaceVisibility(bv) => {
                self.cold.make_mut_transforms().set_backface_visibility(Some(bv));
            }
            StyleOp::Perspective(px) => {
                self.cold.make_mut_transforms().set_perspective(px);
            }
            StyleOp::PerspectiveNone => {
                self.cold.make_mut_transforms().set_perspective_none();
            }
            StyleOp::PerspectiveOriginPreset(p) => {
                let (x, y) = p.to_coords();
                let tr = self.cold.make_mut_transforms();
                tr.set_perspective_origin_x(x);
                tr.set_perspective_origin_y(y);
            }
            StyleOp::PerspectiveOriginX(x) => {
                self.cold.make_mut_transforms().set_perspective_origin_x(x);
            }
            StyleOp::PerspectiveOriginY(y) => {
                self.cold.make_mut_transforms().set_perspective_origin_y(y);
            }
            StyleOp::Rotate(deg) => {
                self.cold.make_mut_transforms().set_rotate(deg);
            }
            StyleOp::RotateNone => {
                self.cold.make_mut_transforms().set_rotate_none();
            }
            StyleOp::RotateX(deg) => {
                self.cold.make_mut_transforms().set_rotate_x(deg);
                self.clear_text_str_slot(TextStrSlot::TransformCustom);
            }
            StyleOp::RotateY(deg) => {
                self.cold.make_mut_transforms().set_rotate_y(deg);
                self.clear_text_str_slot(TextStrSlot::TransformCustom);
            }
            StyleOp::RotateZ(deg) => {
                self.cold.make_mut_transforms().set_rotate_z(deg);
                self.clear_text_str_slot(TextStrSlot::TransformCustom);
            }
            StyleOp::Scale(f) => {
                self.cold.make_mut_transforms().set_scale(f);
            }
            StyleOp::ScaleX(f) => {
                self.cold.make_mut_transforms().set_scale_x(f);
            }
            StyleOp::ScaleY(f) => {
                self.cold.make_mut_transforms().set_scale_y(f);
            }
            StyleOp::ScaleZ(f) => {
                self.cold.make_mut_transforms().set_scale_z(f);
            }
            StyleOp::Scale3d => {
                self.cold.make_mut_transforms().set_scale_3d();
            }
            StyleOp::ScaleNone => {
                self.cold.make_mut_transforms().set_scale_none();
            }
            StyleOp::Skew(deg) => {
                self.cold.make_mut_transforms().set_skew(deg);
                self.clear_text_str_slot(TextStrSlot::TransformCustom);
            }
            StyleOp::SkewX(deg) => {
                self.cold.make_mut_transforms().set_skew_x(deg);
                self.clear_text_str_slot(TextStrSlot::TransformCustom);
            }
            StyleOp::SkewY(deg) => {
                self.cold.make_mut_transforms().set_skew_y(deg);
                self.clear_text_str_slot(TextStrSlot::TransformCustom);
            }
            StyleOp::TransformNone => {
                self.cold.make_mut_transforms().set_transform_none();
                self.clear_text_str_slot(TextStrSlot::TransformCustom);
            }
            StyleOp::TransformGpu => {
                self.cold.make_mut_transforms().set_transform_gpu();
                self.clear_text_str_slot(TextStrSlot::TransformCustom);
            }
            StyleOp::TransformCpu => {
                self.cold.make_mut_transforms().set_transform_cpu();
                self.clear_text_str_slot(TextStrSlot::TransformCustom);
            }
            StyleOp::TransformOriginPreset(p) => {
                let (x, y) = p.to_coords();
                let tr = self.cold.make_mut_transforms();
                tr.set_origin_x(x);
                tr.set_origin_y(y);
                tr.clear_origin_z();
            }
            StyleOp::TransformOriginX(x) => {
                self.cold.make_mut_transforms().set_origin_x(x);
            }
            StyleOp::TransformOriginY(y) => {
                self.cold.make_mut_transforms().set_origin_y(y);
            }
            StyleOp::TransformOriginZ(z) => {
                self.cold.make_mut_transforms().set_origin_z(z);
            }
            StyleOp::TransformOriginClearZ => {
                self.cold.make_mut_transforms().clear_origin_z();
            }
            StyleOp::TransformStyle(ts) => {
                self.cold.make_mut_transforms().set_transform_style(Some(ts));
            }
            StyleOp::Translate(coord) => {
                self.cold.make_mut_transforms().set_translate(coord);
            }
            StyleOp::TranslateX(coord) => {
                self.cold.make_mut_transforms().set_translate_x(coord);
            }
            StyleOp::TranslateY(coord) => {
                self.cold.make_mut_transforms().set_translate_y(coord);
            }
            StyleOp::TranslateZ(px) => {
                self.cold.make_mut_transforms().set_translate_z(px);
            }
            StyleOp::Translate3d => {
                self.cold.make_mut_transforms().set_translate_3d();
            }
            StyleOp::TranslateNone => {
                self.cold.make_mut_transforms().set_translate_none();
            }
            StyleOp::Zoom(factor) => {
                self.cold.make_mut_transforms().set_zoom(factor);
            }
            StyleOp::ZoomNormal => {
                self.cold.make_mut_transforms().set_zoom_normal();
            }

            // Section 11: Transitions & Animation (#144..#149)
            StyleOp::TransitionProperty(tp) => {
                self.cold.make_mut_motion().set_transition_property(Some(tp));
                if tp != TransitionProperty::Custom {
                    self.clear_text_str_slot(TextStrSlot::TransitionPropertyCustom);
                }
            }
            StyleOp::TransitionBehavior(tb) => {
                self.cold.make_mut_motion().set_transition_behavior(Some(tb));
            }
            StyleOp::TransitionDuration(ms) => {
                self.cold.make_mut_motion().set_duration_ms(ms);
                self.clear_text_str_slot(TextStrSlot::DurationCustom);
            }
            StyleOp::TransitionDurationInitial => {
                self.cold.make_mut_motion().set_duration_initial();
                self.clear_text_str_slot(TextStrSlot::DurationCustom);
            }
            StyleOp::TransitionDelay(ms) => {
                self.cold.make_mut_motion().set_delay_ms(ms);
                self.clear_text_str_slot(TextStrSlot::DelayCustom);
            }
            StyleOp::TransitionTiming(tt) => {
                self.cold.make_mut_motion().set_timing(Some(tt));
                if tt != TransitionTiming::Custom {
                    self.clear_text_str_slot(TextStrSlot::EaseCustom);
                }
            }
            StyleOp::TransitionBezierP1(x1, y1) => {
                self.cold.make_mut_motion().set_timing_bezier_p1(x1, y1);
                self.clear_text_str_slot(TextStrSlot::EaseCustom);
            }
            StyleOp::TransitionBezierP2(x2, y2) => {
                self.cold.make_mut_motion().set_timing_bezier_p2(x2, y2);
                self.clear_text_str_slot(TextStrSlot::EaseCustom);
            }
            StyleOp::TransitionSteps { count, pos } => {
                self.cold.make_mut_motion().set_timing_steps(count, pos);
                self.clear_text_str_slot(TextStrSlot::EaseCustom);
            }
            StyleOp::Animation(anim) => {
                self.cold.make_mut_motion().set_animation(Some(anim));
                if anim != AnimationPreset::Custom {
                    self.clear_text_str_slot(TextStrSlot::AnimationCustom);
                }
            }

            // Section 14: SVG (#181..#183)
            StyleOp::SvgFill(p) => {
                self.cold.make_mut_motion().set_fill(Some(p));
            }
            StyleOp::SvgStroke(p) => {
                self.cold.make_mut_motion().set_stroke(Some(p));
            }
            StyleOp::SvgStrokeWidth { val, is_px } => {
                self.cold.make_mut_motion().set_stroke_width(val, is_px);
            }

            // Section 15: Accessibility (#184 + sr-only / not-sr-only)
            StyleOp::ForcedColorAdjust(fca) => {
                self.cold.make_mut_motion().set_forced_color_adjust(Some(fca));
            }
            StyleOp::SrOnly(v) => {
                self.cold.make_mut_motion().set_sr_only(Some(v));
            }

            // Section 13: Interactivity (#161..#180)
            StyleOp::AccentColor(ac) => {
                self.cold.make_mut_interactivity().set_accent_color(Some(ac));
                if ac != AccentColor::Custom {
                    self.clear_text_str_slot(TextStrSlot::AccentColorCustom);
                }
            }
            StyleOp::Appearance(ap) => {
                self.cold.make_mut_interactivity().set_appearance(Some(ap));
            }
            StyleOp::CaretColor(cc) => {
                self.cold.make_mut_interactivity().set_caret_color(Some(cc));
                if cc != CaretColor::Custom {
                    self.clear_text_str_slot(TextStrSlot::CaretColorCustom);
                }
            }
            StyleOp::ColorScheme(cs) => {
                self.cold.make_mut_interactivity().set_color_scheme(Some(cs));
            }
            StyleOp::Cursor(cur) => {
                self.cold.make_mut_interactivity().set_cursor(Some(cur));
                if cur != Cursor::Custom {
                    self.clear_text_str_slot(TextStrSlot::CursorCustom);
                }
            }
            StyleOp::FieldSizing(fs) => {
                self.cold.make_mut_interactivity().set_field_sizing(Some(fs));
            }
            StyleOp::PointerEvents(pe) => {
                self.cold.make_mut_interactivity().set_pointer_events(Some(pe));
            }
            StyleOp::Resize(r) => {
                self.cold.make_mut_interactivity().set_resize(Some(r));
            }
            StyleOp::ScrollBehavior(sb) => {
                self.cold.make_mut_interactivity().set_scroll_behavior(Some(sb));
            }
            StyleOp::ScrollbarThumb(p) => {
                self.cold.make_mut_interactivity().set_scrollbar_thumb(Some(p));
                if p != ScrollbarColorPart::Custom {
                    self.clear_text_str_slot(TextStrSlot::ScrollbarColorCustom);
                }
            }
            StyleOp::ScrollbarTrack(p) => {
                let ia = self.cold.make_mut_interactivity();
                if ia.scrollbar_thumb() == Some(ScrollbarColorPart::Custom)
                    || ia.scrollbar_thumb() == Some(ScrollbarColorPart::Auto)
                {
                    ia.set_scrollbar_thumb(None);
                }
                ia.set_scrollbar_track(Some(p));
                self.clear_text_str_slot(TextStrSlot::ScrollbarColorCustom);
            }
            StyleOp::ScrollbarColorAuto => {
                self.cold.make_mut_interactivity().set_scrollbar_color_auto();
                self.clear_text_str_slot(TextStrSlot::ScrollbarColorCustom);
            }
            StyleOp::ScrollbarWidth(sw) => {
                self.cold.make_mut_interactivity().set_scrollbar_width(Some(sw));
            }
            StyleOp::ScrollbarGutter(sg) => {
                self.cold.make_mut_interactivity().set_scrollbar_gutter(Some(sg));
            }
            StyleOp::ScrollMargin { mask, px } => {
                self.cold
                    .make_mut_interactivity()
                    .set_scroll_margin(mask & 0x0F, px);
                if (mask & 0x10) != 0 {
                    self.cold
                        .make_mut()
                        .set_logical_bits(ColdLayout::LOGICAL_SCROLL_M_START_BIT);
                } else if (mask & 0b1000) != 0 {
                    if let Some(c) = self.cold.as_ref() {
                        if (c.logical_bits() & ColdLayout::LOGICAL_SCROLL_M_START_BIT) != 0 {
                            self.cold
                                .make_mut()
                                .clear_logical_bits(ColdLayout::LOGICAL_SCROLL_M_START_BIT);
                        }
                    }
                }
                if (mask & 0x20) != 0 {
                    self.cold
                        .make_mut()
                        .set_logical_bits(ColdLayout::LOGICAL_SCROLL_M_END_BIT);
                } else if (mask & 0b0010) != 0 {
                    if let Some(c) = self.cold.as_ref() {
                        if (c.logical_bits() & ColdLayout::LOGICAL_SCROLL_M_END_BIT) != 0 {
                            self.cold
                                .make_mut()
                                .clear_logical_bits(ColdLayout::LOGICAL_SCROLL_M_END_BIT);
                        }
                    }
                }
            }
            StyleOp::ScrollPadding { mask, px } => {
                self.cold
                    .make_mut_interactivity()
                    .set_scroll_padding(mask & 0x0F, px);
                if (mask & 0x10) != 0 {
                    self.cold
                        .make_mut()
                        .set_logical_bits(ColdLayout::LOGICAL_SCROLL_P_START_BIT);
                } else if (mask & 0b1000) != 0 {
                    if let Some(c) = self.cold.as_ref() {
                        if (c.logical_bits() & ColdLayout::LOGICAL_SCROLL_P_START_BIT) != 0 {
                            self.cold
                                .make_mut()
                                .clear_logical_bits(ColdLayout::LOGICAL_SCROLL_P_START_BIT);
                        }
                    }
                }
                if (mask & 0x20) != 0 {
                    self.cold
                        .make_mut()
                        .set_logical_bits(ColdLayout::LOGICAL_SCROLL_P_END_BIT);
                } else if (mask & 0b0010) != 0 {
                    if let Some(c) = self.cold.as_ref() {
                        if (c.logical_bits() & ColdLayout::LOGICAL_SCROLL_P_END_BIT) != 0 {
                            self.cold
                                .make_mut()
                                .clear_logical_bits(ColdLayout::LOGICAL_SCROLL_P_END_BIT);
                        }
                    }
                }
            }
            StyleOp::ScrollSnapAlign(a) => {
                self.cold.make_mut_interactivity().set_scroll_snap_align(Some(a));
            }
            StyleOp::ScrollSnapStop(s) => {
                self.cold.make_mut_interactivity().set_scroll_snap_stop(Some(s));
            }
            StyleOp::ScrollSnapType(t) => {
                self.cold.make_mut_interactivity().set_scroll_snap_type(Some(t));
            }
            StyleOp::ScrollSnapStrictness(st) => {
                self.cold.make_mut_interactivity().set_scroll_snap_strictness(Some(st));
            }
            StyleOp::TouchAction(ta) => {
                self.cold.make_mut_interactivity().apply_touch_action(ta);
            }
            StyleOp::UserSelect(us) => {
                self.cold.make_mut_interactivity().set_user_select(Some(us));
            }
            StyleOp::WillChange(wc) => {
                self.cold.make_mut_interactivity().set_will_change(Some(wc));
                if wc != WillChange::Custom {
                    self.clear_text_str_slot(TextStrSlot::WillChangeCustom);
                }
            }
            _ => unreachable!("handled in apply_op_raw"),
        }
    }
}
