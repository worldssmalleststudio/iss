//! Section 10 table (`#140..#143`) and Section 12 2D/3D transform + zoom (`#150..#160`) parsers.

use super::filters::{parse_css_nonneg_px, parse_filter_angle_deg};
use super::helpers::*;
use super::spec_ast::{
    bg_coord_to_length_expr, bg_pos_preset_to_lengths, parse_transform_decl_str,
};
use super::visual::{parse_bg_coord_pair, parse_bg_position_arbitrary};
use super::{ParseError, StyleSink};
use crate::schema::PropValue;
use crate::style::*;
use crate::values::{CompositorHint, LengthExpr, TransformDecl, TransformSlots};

// ============================================================================
// Section 10 Tables (#140..#143) & Section 12 Transforms + Zoom (#150..#160)
// ============================================================================

fn parse_nonneg_spacing_or_arbitrary_px(rest: &str) -> Option<f32> {
    if rest == "px" {
        return Some(1.0);
    }
    if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        return parse_css_nonneg_px(inner);
    }
    let u = parse_nonneg_decimal_token(rest)?;
    let px = u * 4.0;
    px.is_finite().then_some(px)
}

fn parse_origin_preset(rest: &str) -> Option<BgPositionPreset> {
    match rest {
        "center" => Some(BgPositionPreset::Center),
        "top" => Some(BgPositionPreset::Top),
        "top-right" => Some(BgPositionPreset::TopRight),
        "right" => Some(BgPositionPreset::Right),
        "bottom-right" => Some(BgPositionPreset::BottomRight),
        "bottom" => Some(BgPositionPreset::Bottom),
        "bottom-left" => Some(BgPositionPreset::BottomLeft),
        "left" => Some(BgPositionPreset::Left),
        "top-left" => Some(BgPositionPreset::TopLeft),
        _ => None,
    }
}

fn parse_origin_arbitrary(inner: &str) -> Option<(BgCoord, BgCoord, Option<f32>)> {
    let normalized = inner.replace('_', " ");
    let parts: Vec<&str> = normalized.split_whitespace().collect();
    match parts.len() {
        1 | 2 => {
            let (x, y) = parse_bg_coord_pair(&parts)?;
            Some((x, y, None))
        }
        3 => {
            let (x, y) = parse_bg_coord_pair(&parts[..2])?;
            let z = parse_signed_css_px(parts[2])?;
            Some((x, y, Some(z)))
        }
        _ => None,
    }
}

fn parse_transform_angle_deg(rest: &str, neg: bool) -> Option<f32> {
    let deg = if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        eval_css_calc(inner, CalcUnit::Deg).or_else(|| parse_filter_angle_deg(inner))?
    } else {
        let v: f32 = rest.parse().ok()?;
        if !v.is_finite() || v < 0.0 {
            return None;
        }
        v
    };
    Some(if neg { -deg } else { deg })
}

fn parse_scale_factor_token(rest: &str, neg: bool) -> Option<f32> {
    let f = if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let s = inner.trim();
        let v = if let Some(pct) = s.strip_suffix('%') {
            pct.trim().parse::<f32>().ok()? / 100.0
        } else {
            s.parse::<f32>().ok()?
        };
        if !v.is_finite() {
            return None;
        }
        v
    } else {
        let v: f32 = rest.parse().ok()?;
        if !v.is_finite() || v < 0.0 {
            return None;
        }
        v / 100.0
    };
    Some(if neg { -f } else { f })
}

fn parse_translate_coord(rest: &str, neg: bool) -> Option<BgCoord> {
    if rest == "full" {
        return Some(BgCoord::Percent(if neg { -100.0 } else { 100.0 }));
    }
    if rest == "px" {
        return Some(BgCoord::Px(if neg { -1.0 } else { 1.0 }));
    }
    if let Some((num_s, den_s)) = rest.split_once('/') {
        if !rest.starts_with('[') {
            let n: f32 = num_s.parse().ok()?;
            let d: f32 = den_s.parse().ok()?;
            if n.is_finite() && d.is_finite() && d > 0.0 {
                let pct = (n / d) * 100.0;
                if pct.is_finite() {
                    return Some(BgCoord::Percent(if neg { -pct } else { pct }));
                }
            }
            return None;
        }
    }
    if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let s = inner.trim();
        if let Some(p) = eval_css_calc(s, CalcUnit::Percent) {
            return Some(BgCoord::Percent(if neg { -p } else { p }));
        }
        if let Some(pct_s) = s.strip_suffix('%') {
            let p: f32 = pct_s.trim().parse().ok()?;
            if p.is_finite() {
                return Some(BgCoord::Percent(if neg { -p } else { p }));
            }
            return None;
        }
        let px = parse_signed_css_px(s)?;
        return Some(BgCoord::Px(if neg { -px } else { px }));
    }
    let u = parse_nonneg_decimal_token(rest)?;
    let px = u * 4.0;
    px.is_finite()
        .then_some(BgCoord::Px(if neg { -px } else { px }))
}

fn parse_translate_z_px(rest: &str, neg: bool) -> Option<f32> {
    if rest == "px" {
        return Some(if neg { -1.0 } else { 1.0 });
    }
    if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let px = parse_signed_css_px(inner.trim())?;
        return Some(if neg { -px } else { px });
    }
    let u = parse_nonneg_decimal_token(rest)?;
    let px = u * 4.0;
    px.is_finite().then_some(if neg { -px } else { px })
}

fn parse_perspective_px(rest: &str) -> Option<f32> {
    match rest {
        "dramatic" => Some(100.0),
        "near" => Some(300.0),
        "normal" => Some(500.0),
        "midrange" => Some(800.0),
        "distant" => Some(1200.0),
        _ => {
            let inner = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']'))?;
            parse_css_nonneg_px(inner)
        }
    }
}

fn parse_zoom_token(rest: &str) -> Option<Option<f32>> {
    if rest == "normal" {
        return Some(None);
    }
    if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let s = inner.trim();
        if s == "normal" {
            return Some(None);
        }
        let v = if let Some(pct) = s.strip_suffix('%') {
            pct.trim().parse::<f32>().ok()? / 100.0
        } else {
            s.parse::<f32>().ok()?
        };
        if v.is_finite() && v >= 0.0 {
            return Some(Some(v));
        }
        return None;
    }
    let v: f32 = rest.parse().ok()?;
    if v.is_finite() && v >= 0.0 {
        Some(Some(v / 100.0))
    } else {
        None
    }
}

pub(super) fn try_apply_table_transform_token<T: StyleSink>(
    sink: &mut T,
    token: &str,
    raw_token: &str,
) -> Result<bool, ParseError> {
    let (neg, body) = match token.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, token),
    };

    // Signed transforms: rotate / rotate-x/y/z / scale / scale-x/y/z / skew / skew-x/y / translate / translate-x/y/z
    if let Some(rest) = body.strip_prefix("rotate-x-") {
        let deg = parse_transform_angle_deg(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        let mut s = TransformSlots::empty();
        s.rotate_x_deg = Some(deg);
        sink.push_transform_slot(s);
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("rotate-y-") {
        let deg = parse_transform_angle_deg(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        let mut s = TransformSlots::empty();
        s.rotate_y_deg = Some(deg);
        sink.push_transform_slot(s);
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("rotate-z-") {
        let deg = parse_transform_angle_deg(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        let mut s = TransformSlots::empty();
        s.rotate_z_deg = Some(deg);
        sink.push_transform_slot(s);
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("rotate-") {
        if !neg && rest == "none" {
            let mut s = TransformSlots::empty();
            s.rotate_resets_prior = true;
            sink.push_transform_slot(s);
            return Ok(true);
        }
        let deg = parse_transform_angle_deg(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        let mut s = TransformSlots::empty();
        s.rotate_z_deg = Some(deg);
        sink.push_transform_slot(s);
        return Ok(true);
    }

    if let Some(rest) = body.strip_prefix("scale-x-") {
        let f = parse_scale_factor_token(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        let mut s = TransformSlots::empty();
        s.scale_x = Some(f);
        sink.push_transform_slot(s);
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("scale-y-") {
        let f = parse_scale_factor_token(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        let mut s = TransformSlots::empty();
        s.scale_y = Some(f);
        sink.push_transform_slot(s);
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("scale-z-") {
        let f = parse_scale_factor_token(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        let mut s = TransformSlots::empty();
        s.scale_z = Some(f);
        sink.push_transform_slot(s);
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("scale-") {
        if !neg && rest == "none" {
            let mut s = TransformSlots::empty();
            s.scale_resets_prior = true;
            sink.push_transform_slot(s);
            return Ok(true);
        }
        if !neg && rest == "3d" {
            let mut s = TransformSlots::empty();
            s.scale_x = Some(1.0);
            s.scale_y = Some(1.0);
            s.scale_z = Some(1.0);
            sink.push_transform_slot(s);
            return Ok(true);
        }
        let f = parse_scale_factor_token(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        let mut s = TransformSlots::empty();
        s.scale_x = Some(f);
        s.scale_y = Some(f);
        sink.push_transform_slot(s);
        return Ok(true);
    }

    if let Some(rest) = body.strip_prefix("skew-x-") {
        let deg = parse_transform_angle_deg(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        let mut s = TransformSlots::empty();
        s.skew_x_deg = Some(deg);
        sink.push_transform_slot(s);
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("skew-y-") {
        let deg = parse_transform_angle_deg(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        let mut s = TransformSlots::empty();
        s.skew_y_deg = Some(deg);
        sink.push_transform_slot(s);
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("skew-") {
        let deg = parse_transform_angle_deg(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        let mut s = TransformSlots::empty();
        s.skew_x_deg = Some(deg);
        s.skew_y_deg = Some(deg);
        sink.push_transform_slot(s);
        return Ok(true);
    }

    if let Some(rest) = body.strip_prefix("translate-x-") {
        let c = parse_translate_coord(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        let mut s = TransformSlots::empty();
        s.translate_x = Some(bg_coord_to_length_expr(c));
        sink.push_transform_slot(s);
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("translate-y-") {
        let c = parse_translate_coord(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        let mut s = TransformSlots::empty();
        s.translate_y = Some(bg_coord_to_length_expr(c));
        sink.push_transform_slot(s);
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("translate-z-") {
        let px = parse_translate_z_px(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        let mut s = TransformSlots::empty();
        s.translate_z = Some(LengthExpr::Px(px));
        sink.push_transform_slot(s);
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("translate-") {
        if !neg && rest == "none" {
            let mut s = TransformSlots::empty();
            s.translate_resets_prior = true;
            sink.push_transform_slot(s);
            return Ok(true);
        }
        if !neg && rest == "3d" {
            let mut s = TransformSlots::empty();
            s.translate_x = Some(LengthExpr::Px(0.0));
            s.translate_y = Some(LengthExpr::Px(0.0));
            s.translate_z = Some(LengthExpr::Px(0.0));
            sink.push_transform_slot(s);
            return Ok(true);
        }
        let c = parse_translate_coord(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        let l = bg_coord_to_length_expr(c);
        let mut s = TransformSlots::empty();
        s.translate_x = Some(l.clone());
        s.translate_y = Some(l);
        sink.push_transform_slot(s);
        return Ok(true);
    }

    if neg {
        return Ok(false);
    }

    // Standalone Table & Transform keywords
    match token {
        "border-collapse" => {
            sink.push_base(PropValue::BorderCollapse(BorderCollapse::Collapse));
            return Ok(true);
        }
        "border-separate" => {
            sink.push_base(PropValue::BorderCollapse(BorderCollapse::Separate));
            return Ok(true);
        }
        "table-auto" => {
            sink.push_base(PropValue::TableLayout(TableLayout::Auto));
            return Ok(true);
        }
        "table-fixed" => {
            sink.push_base(PropValue::TableLayout(TableLayout::Fixed));
            return Ok(true);
        }
        "caption-top" => {
            sink.push_base(PropValue::CaptionSide(CaptionSide::Top));
            return Ok(true);
        }
        "caption-bottom" => {
            sink.push_base(PropValue::CaptionSide(CaptionSide::Bottom));
            return Ok(true);
        }
        "backface-visible" => {
            sink.push_base(PropValue::BackfaceVisibility(BackfaceVisibility::Visible));
            return Ok(true);
        }
        "backface-hidden" => {
            sink.push_base(PropValue::BackfaceVisibility(BackfaceVisibility::Hidden));
            return Ok(true);
        }
        "perspective-none" => {
            sink.push_base(PropValue::Perspective(None));
            return Ok(true);
        }
        "transform" => return Ok(true),
        "transform-none" => {
            sink.push_base(PropValue::Transform(TransformDecl::None));
            return Ok(true);
        }
        "transform-gpu" => {
            sink.set_compositor_hint(CompositorHint::FORCE_LAYER);
            return Ok(true);
        }
        "transform-cpu" => {
            sink.set_compositor_hint(CompositorHint::PREFER_CPU);
            return Ok(true);
        }
        "transform-3d" => {
            sink.push_base(PropValue::TransformStyle(TransformStyle::Preserve3d));
            return Ok(true);
        }
        "transform-flat" => {
            sink.push_base(PropValue::TransformStyle(TransformStyle::Flat));
            return Ok(true);
        }
        _ => {}
    }

    // Section 10: border-spacing-* (#141)
    if let Some(rest) = token.strip_prefix("border-spacing-x-") {
        let px = parse_nonneg_spacing_or_arbitrary_px(rest)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_base_order(
            PropValue::BorderSpacingX(LengthExpr::Px(px)),
            PropertyOrder::BORDER_SPACING_AXIS,
        );
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("border-spacing-y-") {
        let px = parse_nonneg_spacing_or_arbitrary_px(rest)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_base_order(
            PropValue::BorderSpacingY(LengthExpr::Px(px)),
            PropertyOrder::BORDER_SPACING_AXIS,
        );
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("border-spacing-") {
        let px = parse_nonneg_spacing_or_arbitrary_px(rest)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_base_order(
            PropValue::BorderSpacingX(LengthExpr::Px(px)),
            PropertyOrder::BORDER_SPACING_ALL,
        );
        sink.push_base_order(
            PropValue::BorderSpacingY(LengthExpr::Px(px)),
            PropertyOrder::BORDER_SPACING_ALL,
        );
        return Ok(true);
    }

    // Section 12: perspective-origin-* (#152) MUST be before `perspective-*`
    if let Some(rest) = token.strip_prefix("perspective-origin-") {
        if let Some(p) = parse_origin_preset(rest) {
            let (x, y) = bg_pos_preset_to_lengths(p);
            sink.push_base(PropValue::PerspectiveOrigin(crate::storage::RefSpec::new([
                x, y,
            ])));
            return Ok(true);
        }
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let (x, y) = parse_bg_position_arbitrary(inner)
                .ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.push_base(PropValue::PerspectiveOrigin(crate::storage::RefSpec::new([
                bg_coord_to_length_expr(x),
                bg_coord_to_length_expr(y),
            ])));
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }

    // Section 12: perspective-* (#151)
    if let Some(rest) = token.strip_prefix("perspective-") {
        let px = parse_perspective_px(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_base(PropValue::Perspective(Some(LengthExpr::Px(px))));
        return Ok(true);
    }

    // Section 12: origin-* (#157)
    if let Some(rest) = token.strip_prefix("origin-") {
        if let Some(p) = parse_origin_preset(rest) {
            let (x, y) = bg_pos_preset_to_lengths(p);
            sink.push_base(PropValue::TransformOrigin(crate::storage::RefSpec::new([
                x,
                y,
                LengthExpr::Px(0.0),
            ])));
            return Ok(true);
        }
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let (x, y, z) = parse_origin_arbitrary(inner)
                .ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.push_base(PropValue::TransformOrigin(crate::storage::RefSpec::new([
                bg_coord_to_length_expr(x),
                bg_coord_to_length_expr(y),
                LengthExpr::Px(z.unwrap_or(0.0)),
            ])));
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }

    // Section 12: arbitrary transform-[...] (#156)
    if let Some(inner) = token
        .strip_prefix("transform-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        let normalized = inner.replace('_', " ");
        let decl = parse_transform_decl_str(normalized.trim())
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_base(PropValue::Transform(decl));
        return Ok(true);
    }

    // Section 12: zoom-* (#160)
    if let Some(rest) = token.strip_prefix("zoom-") {
        match parse_zoom_token(rest).ok_or_else(|| ParseError::unknown(raw_token))? {
            None => sink.push_base(PropValue::Zoom(1.0)),
            Some(f) => sink.push_base(PropValue::Zoom(f)),
        }
        return Ok(true);
    }

    Ok(false)
}
