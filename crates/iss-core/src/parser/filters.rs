//! Section 9 CSS filter and backdrop-filter utility parsers (`#120..#139`).

use super::layout::split_top_level_tracks;
use crate::color::{parse_color_token, IssColor};
use crate::style::*;
use super::visual::{
    parse_alpha_modifier, parse_arbitrary_shadow, parse_css_color_value, split_top_level_slash,
};
use super::{ParseError, StyleSink};

// ============================================================================
// Section 9: Filters & Backdrop Filters (#120..#139)
// ============================================================================

fn parse_blur_radius(rest: &str) -> Option<f32> {
    match rest {
        "xs" => return Some(4.0),
        "sm" => return Some(8.0),
        "md" => return Some(12.0),
        "lg" => return Some(16.0),
        "xl" => return Some(24.0),
        "2xl" => return Some(40.0),
        "3xl" => return Some(64.0),
        "0" => return Some(0.0),
        _ => {}
    }
    if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        return parse_css_nonneg_px(inner);
    }
    None
}

pub(super) fn parse_css_nonneg_px(s: &str) -> Option<f32> {
    let s = s.trim();
    if s == "0" {
        return Some(0.0);
    }
    if let Some(px_str) = s.strip_suffix("px") {
        let v: f32 = px_str.trim().parse().ok()?;
        return (v.is_finite() && v >= 0.0).then_some(v);
    }
    if let Some(rem_str) = s.strip_suffix("rem") {
        let v: f32 = rem_str.trim().parse().ok()?;
        let px = v * 16.0;
        return (px.is_finite() && px >= 0.0).then_some(px);
    }
    if let Some(em_str) = s.strip_suffix("em") {
        let v: f32 = em_str.trim().parse().ok()?;
        let px = v * 16.0;
        return (px.is_finite() && px >= 0.0).then_some(px);
    }
    None
}

fn parse_filter_factor_token(rest: &str, clamp_unit: bool) -> Option<f32> {
    if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let s = inner.trim();
        let val = if let Some(pct_str) = s.strip_suffix('%') {
            let v: f32 = pct_str.trim().parse().ok()?;
            v / 100.0
        } else {
            s.parse::<f32>().ok()?
        };
        if !val.is_finite() || val < 0.0 {
            return None;
        }
        return Some(if clamp_unit { val.clamp(0.0, 1.0) } else { val });
    }
    let n: f32 = rest.parse().ok()?;
    if !n.is_finite() || n < 0.0 {
        return None;
    }
    let val = n / 100.0;
    Some(if clamp_unit { val.clamp(0.0, 1.0) } else { val })
}

pub(super) fn parse_filter_angle_deg(s: &str) -> Option<f32> {
    let s = s.trim();
    if s == "0" {
        return Some(0.0);
    }
    if let Some(deg_str) = s.strip_suffix("deg") {
        let v: f32 = deg_str.trim().parse().ok()?;
        return v.is_finite().then_some(v);
    }
    if let Some(turn_str) = s.strip_suffix("turn") {
        let v: f32 = turn_str.trim().parse().ok()?;
        let deg = v * 360.0;
        return deg.is_finite().then_some(deg);
    }
    if let Some(grad_str) = s.strip_suffix("grad") {
        let v: f32 = grad_str.trim().parse().ok()?;
        let deg = v * 0.9;
        return deg.is_finite().then_some(deg);
    }
    if let Some(rad_str) = s.strip_suffix("rad") {
        let v: f32 = rad_str.trim().parse().ok()?;
        let deg = v.to_degrees();
        return deg.is_finite().then_some(deg);
    }
    None
}

fn parse_hue_rotate_token(rest: &str, neg: bool) -> Option<f32> {
    let deg = if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        parse_filter_angle_deg(inner)?
    } else {
        let v: f32 = rest.parse().ok()?;
        if !v.is_finite() || v < 0.0 {
            return None;
        }
        v
    };
    Some(if neg { -deg } else { deg })
}

fn parse_drop_shadow_preset(s: &str) -> Option<DropShadowPreset> {
    match s {
        "none" => Some(DropShadowPreset::None),
        "xs" => Some(DropShadowPreset::Xs),
        "sm" => Some(DropShadowPreset::Sm),
        "md" => Some(DropShadowPreset::Md),
        "lg" => Some(DropShadowPreset::Lg),
        "xl" => Some(DropShadowPreset::Xl),
        "2xl" => Some(DropShadowPreset::TwoXl),
        _ => None,
    }
}

fn apply_drop_shadow_rest<T: StyleSink>(
    sink: &mut T,
    rest: &str,
    raw_token: &str,
) -> Result<(), ParseError> {
    match rest {
        "initial" => {
            sink.set_filter_drop_shadow_color(ShadowColor::Initial);
            return Ok(());
        }
        "inherit" => {
            sink.set_filter_drop_shadow_color(ShadowColor::Inherit);
            return Ok(());
        }
        "current" => {
            sink.set_filter_drop_shadow_color(ShadowColor::Current);
            return Ok(());
        }
        "transparent" => {
            sink.set_filter_drop_shadow_color(ShadowColor::Color(IssColor::TRANSPARENT));
            return Ok(());
        }
        _ => {}
    }
    if let Some((lhs, rhs)) = split_top_level_slash(rest) {
        if let Some(ds) = parse_drop_shadow_preset(lhs) {
            let a = parse_alpha_modifier(rhs).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.set_filter_drop_shadow(ds);
            sink.set_filter_drop_shadow_alpha(a);
            return Ok(());
        }
        if let Some(inner) = lhs.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            if let Some(col_inner) = inner.strip_prefix("color:") {
                let c = parse_css_color_value(col_inner)
                    .ok_or_else(|| ParseError::unknown(raw_token))?;
                let a = parse_alpha_modifier(rhs).ok_or_else(|| ParseError::unknown(raw_token))?;
                sink.set_filter_drop_shadow_color(ShadowColor::Color(c.with_opacity(a)));
                return Ok(());
            }
            if let Some((_, cs)) = parse_arbitrary_shadow(inner, false) {
                let a = parse_alpha_modifier(rhs).ok_or_else(|| ParseError::unknown(raw_token))?;
                sink.set_filter_drop_shadow_custom(cs);
                sink.set_filter_drop_shadow_alpha(a);
                return Ok(());
            }
        }
    }
    if let Some(ds) = parse_drop_shadow_preset(rest) {
        sink.set_filter_drop_shadow(ds);
        return Ok(());
    }
    if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        if let Some(col_inner) = inner.strip_prefix("color:") {
            let c =
                parse_css_color_value(col_inner).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.set_filter_drop_shadow_color(ShadowColor::Color(c));
            return Ok(());
        }
        if let Some(c) = parse_css_color_value(inner) {
            sink.set_filter_drop_shadow_color(ShadowColor::Color(c));
            return Ok(());
        }
        if let Some((_, cs)) = parse_arbitrary_shadow(inner, false) {
            sink.set_filter_drop_shadow_custom(cs);
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }
    if let Some(c) = parse_color_token(rest) {
        sink.set_filter_drop_shadow_color(ShadowColor::Color(c));
        return Ok(());
    }
    Err(ParseError::unknown(raw_token))
}

fn parse_css_filter_arg_factor(arg: &str, clamp_unit: bool) -> Option<f32> {
    let s = arg.trim();
    let v = if let Some(pct) = s.strip_suffix('%') {
        pct.trim().parse::<f32>().ok()? / 100.0
    } else {
        s.parse::<f32>().ok()?
    };
    if !v.is_finite() || v < 0.0 {
        return None;
    }
    Some(if clamp_unit { v.clamp(0.0, 1.0) } else { v })
}

fn try_parse_arbitrary_filter_ops(inner: &str, is_backdrop: bool) -> Option<Vec<StyleOp>> {
    let trimmed = inner.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed == "none" {
        return Some(vec![if is_backdrop {
            StyleOp::BackdropFilterNone
        } else {
            StyleOp::FilterNone
        }]);
    }
    let parts = split_top_level_tracks(trimmed);
    if parts.is_empty() {
        return None;
    }
    let mut ops = Vec::with_capacity(parts.len());
    for part in parts {
        let lp = part.find('(')?;
        if !part.ends_with(')') || lp + 1 >= part.len() {
            return None;
        }
        let name = part[..lp].trim();
        let arg = &part[lp + 1..part.len() - 1];
        match name {
            "blur" => {
                let px = parse_css_nonneg_px(arg)?;
                ops.push(if is_backdrop {
                    StyleOp::BackdropBlur(px)
                } else {
                    StyleOp::FilterBlur(px)
                });
            }
            "brightness" => {
                let f = parse_css_filter_arg_factor(arg, false)?;
                ops.push(if is_backdrop {
                    StyleOp::BackdropBrightness(f)
                } else {
                    StyleOp::FilterBrightness(f)
                });
            }
            "contrast" => {
                let f = parse_css_filter_arg_factor(arg, false)?;
                ops.push(if is_backdrop {
                    StyleOp::BackdropContrast(f)
                } else {
                    StyleOp::FilterContrast(f)
                });
            }
            "grayscale" => {
                let f = if arg.trim().is_empty() {
                    1.0
                } else {
                    parse_css_filter_arg_factor(arg, true)?
                };
                ops.push(if is_backdrop {
                    StyleOp::BackdropGrayscale(f)
                } else {
                    StyleOp::FilterGrayscale(f)
                });
            }
            "hue-rotate" => {
                let deg = parse_filter_angle_deg(arg)?;
                ops.push(if is_backdrop {
                    StyleOp::BackdropHueRotate(deg)
                } else {
                    StyleOp::FilterHueRotate(deg)
                });
            }
            "invert" => {
                let f = if arg.trim().is_empty() {
                    1.0
                } else {
                    parse_css_filter_arg_factor(arg, true)?
                };
                ops.push(if is_backdrop {
                    StyleOp::BackdropInvert(f)
                } else {
                    StyleOp::FilterInvert(f)
                });
            }
            "opacity" if is_backdrop => {
                let f = parse_css_filter_arg_factor(arg, true)?;
                ops.push(StyleOp::BackdropOpacity(f));
            }
            "saturate" => {
                let f = parse_css_filter_arg_factor(arg, false)?;
                ops.push(if is_backdrop {
                    StyleOp::BackdropSaturate(f)
                } else {
                    StyleOp::FilterSaturate(f)
                });
            }
            "sepia" => {
                let f = if arg.trim().is_empty() {
                    1.0
                } else {
                    parse_css_filter_arg_factor(arg, true)?
                };
                ops.push(if is_backdrop {
                    StyleOp::BackdropSepia(f)
                } else {
                    StyleOp::FilterSepia(f)
                });
            }
            "drop-shadow" if !is_backdrop => {
                let (_, cs) = parse_arbitrary_shadow(arg, false)?;
                ops.push(StyleOp::FilterDropShadowCustom(cs));
            }
            _ => return None,
        }
    }
    Some(ops)
}

pub(super) fn try_apply_filter_token<T: StyleSink>(
    sink: &mut T,
    token: &str,
    raw_token: &str,
) -> Result<bool, ParseError> {
    let (neg, body) = match token.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, token),
    };

    // Negative angles: `-hue-rotate-*` and `-backdrop-hue-rotate-*`
    if let Some(rest) = body.strip_prefix("hue-rotate-") {
        let deg = parse_hue_rotate_token(rest, neg).ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_filter_hue_rotate(deg);
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("backdrop-hue-rotate-") {
        let deg = parse_hue_rotate_token(rest, neg).ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_backdrop_hue_rotate(deg);
        return Ok(true);
    }
    if neg {
        return Ok(false);
    }

    // Bare keywords (#120, #121, #124, #125, #127, #129, #130, #131, #134, #136, #139)
    match token {
        "filter" => return Ok(true),
        "filter-none" => {
            sink.set_filter_none();
            return Ok(true);
        }
        "blur" => {
            sink.set_filter_blur(8.0);
            return Ok(true);
        }
        "blur-none" => {
            sink.set_filter_blur_none();
            return Ok(true);
        }
        "drop-shadow" => {
            sink.set_filter_drop_shadow(DropShadowPreset::Sm);
            return Ok(true);
        }
        "grayscale" => {
            sink.set_filter_grayscale(1.0);
            return Ok(true);
        }
        "invert" => {
            sink.set_filter_invert(1.0);
            return Ok(true);
        }
        "sepia" => {
            sink.set_filter_sepia(1.0);
            return Ok(true);
        }
        "backdrop-filter" => return Ok(true),
        "backdrop-filter-none" => {
            sink.set_backdrop_filter_none();
            return Ok(true);
        }
        "backdrop-blur" => {
            sink.set_backdrop_blur(8.0);
            return Ok(true);
        }
        "backdrop-blur-none" => {
            sink.set_backdrop_blur_none();
            return Ok(true);
        }
        "backdrop-grayscale" => {
            sink.set_backdrop_grayscale(1.0);
            return Ok(true);
        }
        "backdrop-invert" => {
            sink.set_backdrop_invert(1.0);
            return Ok(true);
        }
        "backdrop-sepia" => {
            sink.set_backdrop_sepia(1.0);
            return Ok(true);
        }
        _ => {}
    }

    // Arbitrary `filter-[...]` (#120)
    if let Some(inner) = token
        .strip_prefix("filter-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        if inner.trim().is_empty() {
            return Err(ParseError::unknown(raw_token));
        }
        if let Some(ops) = try_parse_arbitrary_filter_ops(inner, false) {
            if ops.as_slice() != [StyleOp::FilterNone] {
                sink.push_op(StyleOp::FilterNone);
            }
            for op in ops {
                sink.push_op(op);
            }
        } else {
            let normalized = inner.replace('_', " ");
            sink.set_text_str(TextStrSlot::FilterCustom, normalized.trim());
        }
        return Ok(true);
    }

    // Element filters (#121..#129)
    if let Some(rest) = token.strip_prefix("blur-") {
        let px = parse_blur_radius(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_filter_blur(px);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("brightness-") {
        let f = parse_filter_factor_token(rest, false)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_filter_brightness(f);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("contrast-") {
        let f = parse_filter_factor_token(rest, false)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_filter_contrast(f);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("drop-shadow-") {
        apply_drop_shadow_rest(sink, rest, raw_token)?;
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("grayscale-") {
        let f = parse_filter_factor_token(rest, true)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_filter_grayscale(f);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("invert-") {
        let f = parse_filter_factor_token(rest, true)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_filter_invert(f);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("saturate-") {
        let f = parse_filter_factor_token(rest, false)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_filter_saturate(f);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("sepia-") {
        let f = parse_filter_factor_token(rest, true)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_filter_sepia(f);
        return Ok(true);
    }

    // Backdrop filters (#130..#139)
    if let Some(inner) = token
        .strip_prefix("backdrop-filter-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        if inner.trim().is_empty() {
            return Err(ParseError::unknown(raw_token));
        }
        if let Some(ops) = try_parse_arbitrary_filter_ops(inner, true) {
            if ops.as_slice() != [StyleOp::BackdropFilterNone] {
                sink.push_op(StyleOp::BackdropFilterNone);
            }
            for op in ops {
                sink.push_op(op);
            }
        } else {
            let normalized = inner.replace('_', " ");
            sink.set_text_str(TextStrSlot::BackdropFilterCustom, normalized.trim());
        }
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("backdrop-blur-") {
        let px = parse_blur_radius(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_backdrop_blur(px);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("backdrop-brightness-") {
        let f = parse_filter_factor_token(rest, false)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_backdrop_brightness(f);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("backdrop-contrast-") {
        let f = parse_filter_factor_token(rest, false)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_backdrop_contrast(f);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("backdrop-grayscale-") {
        let f = parse_filter_factor_token(rest, true)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_backdrop_grayscale(f);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("backdrop-invert-") {
        let f = parse_filter_factor_token(rest, true)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_backdrop_invert(f);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("backdrop-opacity-") {
        let f = parse_filter_factor_token(rest, true)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_backdrop_opacity(f);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("backdrop-saturate-") {
        let f = parse_filter_factor_token(rest, false)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_backdrop_saturate(f);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("backdrop-sepia-") {
        let f = parse_filter_factor_token(rest, true)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_backdrop_sepia(f);
        return Ok(true);
    }

    Ok(false)
}
