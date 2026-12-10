//! Section 10 table (`#140..#143`) and Section 12 2D/3D transform + zoom (`#150..#160`) parsers.

use super::filters::{parse_css_nonneg_px, parse_filter_angle_deg};
use super::visual::parse_bg_position_arbitrary;
use crate::style::*;
use super::helpers::*;
use super::visual::parse_bg_coord_pair;
use super::{ParseError, StyleSink};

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
        sink.push_op(StyleOp::RotateX(deg));
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("rotate-y-") {
        let deg = parse_transform_angle_deg(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::RotateY(deg));
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("rotate-z-") {
        let deg = parse_transform_angle_deg(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::RotateZ(deg));
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("rotate-") {
        if !neg && rest == "none" {
            sink.push_op(StyleOp::RotateNone);
            return Ok(true);
        }
        let deg = parse_transform_angle_deg(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::Rotate(deg));
        return Ok(true);
    }

    if let Some(rest) = body.strip_prefix("scale-x-") {
        let f = parse_scale_factor_token(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::ScaleX(f));
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("scale-y-") {
        let f = parse_scale_factor_token(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::ScaleY(f));
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("scale-z-") {
        let f = parse_scale_factor_token(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::ScaleZ(f));
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("scale-") {
        if !neg && rest == "none" {
            sink.push_op(StyleOp::ScaleNone);
            return Ok(true);
        }
        if !neg && rest == "3d" {
            sink.push_op(StyleOp::Scale3d);
            return Ok(true);
        }
        let f = parse_scale_factor_token(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::Scale(f));
        return Ok(true);
    }

    if let Some(rest) = body.strip_prefix("skew-x-") {
        let deg = parse_transform_angle_deg(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::SkewX(deg));
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("skew-y-") {
        let deg = parse_transform_angle_deg(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::SkewY(deg));
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("skew-") {
        let deg = parse_transform_angle_deg(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::Skew(deg));
        return Ok(true);
    }

    if let Some(rest) = body.strip_prefix("translate-x-") {
        let c = parse_translate_coord(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::TranslateX(c));
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("translate-y-") {
        let c = parse_translate_coord(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::TranslateY(c));
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("translate-z-") {
        let px = parse_translate_z_px(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::TranslateZ(px));
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("translate-") {
        if !neg && rest == "none" {
            sink.push_op(StyleOp::TranslateNone);
            return Ok(true);
        }
        if !neg && rest == "3d" {
            sink.push_op(StyleOp::Translate3d);
            return Ok(true);
        }
        let c = parse_translate_coord(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::Translate(c));
        return Ok(true);
    }

    if neg {
        return Ok(false);
    }

    // Standalone Table & Transform keywords
    match token {
        // Section 10: Tables (#140..#143)
        "border-collapse" => {
            sink.push_op(StyleOp::BorderCollapse(BorderCollapse::Collapse));
            return Ok(true);
        }
        "border-separate" => {
            sink.push_op(StyleOp::BorderCollapse(BorderCollapse::Separate));
            return Ok(true);
        }
        "table-auto" => {
            sink.push_op(StyleOp::TableLayout(TableLayout::Auto));
            return Ok(true);
        }
        "table-fixed" => {
            sink.push_op(StyleOp::TableLayout(TableLayout::Fixed));
            return Ok(true);
        }
        "caption-top" => {
            sink.push_op(StyleOp::CaptionSide(CaptionSide::Top));
            return Ok(true);
        }
        "caption-bottom" => {
            sink.push_op(StyleOp::CaptionSide(CaptionSide::Bottom));
            return Ok(true);
        }
        // Section 12: Transforms (#150, #151, #156, #158)
        "backface-visible" => {
            sink.push_op(StyleOp::BackfaceVisibility(BackfaceVisibility::Visible));
            return Ok(true);
        }
        "backface-hidden" => {
            sink.push_op(StyleOp::BackfaceVisibility(BackfaceVisibility::Hidden));
            return Ok(true);
        }
        "perspective-none" => {
            sink.push_op(StyleOp::PerspectiveNone);
            return Ok(true);
        }
        "transform" => return Ok(true),
        "transform-none" => {
            sink.push_op(StyleOp::TransformNone);
            return Ok(true);
        }
        "transform-gpu" => {
            sink.push_op(StyleOp::TransformGpu);
            return Ok(true);
        }
        "transform-cpu" => {
            sink.push_op(StyleOp::TransformCpu);
            return Ok(true);
        }
        "transform-3d" => {
            sink.push_op(StyleOp::TransformStyle(TransformStyle::Preserve3d));
            return Ok(true);
        }
        "transform-flat" => {
            sink.push_op(StyleOp::TransformStyle(TransformStyle::Flat));
            return Ok(true);
        }
        _ => {}
    }

    // Section 10: border-spacing-* (#141)
    if let Some(rest) = token.strip_prefix("border-spacing-x-") {
        let px = parse_nonneg_spacing_or_arbitrary_px(rest)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::BorderSpacingX(px));
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("border-spacing-y-") {
        let px = parse_nonneg_spacing_or_arbitrary_px(rest)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::BorderSpacingY(px));
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("border-spacing-") {
        let px = parse_nonneg_spacing_or_arbitrary_px(rest)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::BorderSpacing(px));
        return Ok(true);
    }

    // Section 12: perspective-origin-* (#152) MUST be before `perspective-*`
    if let Some(rest) = token.strip_prefix("perspective-origin-") {
        if let Some(p) = parse_origin_preset(rest) {
            sink.push_op(StyleOp::PerspectiveOriginPreset(p));
            return Ok(true);
        }
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let (x, y) = parse_bg_position_arbitrary(inner)
                .ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.push_op(StyleOp::PerspectiveOriginX(x));
            sink.push_op(StyleOp::PerspectiveOriginY(y));
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }

    // Section 12: perspective-* (#151)
    if let Some(rest) = token.strip_prefix("perspective-") {
        let px = parse_perspective_px(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::Perspective(px));
        return Ok(true);
    }

    // Section 12: origin-* (#157)
    if let Some(rest) = token.strip_prefix("origin-") {
        if let Some(p) = parse_origin_preset(rest) {
            sink.push_op(StyleOp::TransformOriginPreset(p));
            return Ok(true);
        }
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let (x, y, z) = parse_origin_arbitrary(inner)
                .ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.push_op(StyleOp::TransformOriginX(x));
            sink.push_op(StyleOp::TransformOriginY(y));
            if let Some(zv) = z {
                sink.push_op(StyleOp::TransformOriginZ(zv));
            } else {
                sink.push_op(StyleOp::TransformOriginClearZ);
            }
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
        let trimmed = normalized.trim();
        if trimmed.is_empty() {
            return Err(ParseError::unknown(raw_token));
        }
        if trimmed == "none" {
            sink.push_op(StyleOp::TransformNone);
        } else {
            sink.set_text_str(TextStrSlot::TransformCustom, trimmed);
        }
        return Ok(true);
    }

    // Section 12: zoom-* (#160)
    if let Some(rest) = token.strip_prefix("zoom-") {
        match parse_zoom_token(rest).ok_or_else(|| ParseError::unknown(raw_token))? {
            None => sink.push_op(StyleOp::ZoomNormal),
            Some(f) => sink.push_op(StyleOp::Zoom(f)),
        }
        return Ok(true);
    }

    Ok(false)
}
