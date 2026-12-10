//! Section 11 transitions & animation (`#144..#149`), Section 14 SVG (`#181..#183`),
//! and Section 15 accessibility (`#184`) utility parsers.

use super::visual::parse_css_color_value;
use crate::color::{parse_color_token, IssColor};
use crate::style::*;
use super::{ParseError, StyleSink};


fn parse_css_time_ms(s: &str, allow_negative: bool) -> Option<f32> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    let val = if let Some(ms_str) = trimmed.strip_suffix("ms") {
        ms_str.trim().parse::<f32>().ok()?
    } else {
        let s_str = trimmed.strip_suffix('s')?;
        s_str.trim().parse::<f32>().ok()? * 1000.0
    };
    if !val.is_finite() {
        return None;
    }
    if !allow_negative && val < 0.0 {
        return None;
    }
    Some(val)
}

fn parse_cubic_bezier_args(inner: &str) -> Option<[f32; 4]> {
    let body = inner
        .strip_prefix("cubic-bezier(")
        .and_then(|s| s.strip_suffix(')'))?;
    let mut vals = [0.0f32; 4];
    let mut count = 0usize;
    for part in body.split(',') {
        if count >= 4 {
            return None;
        }
        let v: f32 = part.trim().parse().ok()?;
        if !v.is_finite() {
            return None;
        }
        vals[count] = v;
        count += 1;
    }
    if count != 4 {
        return None;
    }
    if !(0.0..=1.0).contains(&vals[0]) || !(0.0..=1.0).contains(&vals[2]) {
        return None;
    }
    Some(vals)
}

fn parse_steps_args(inner: &str) -> Option<(u16, StepPosition)> {
    let body = inner.strip_prefix("steps(").and_then(|s| s.strip_suffix(')'))?;
    let mut parts = body.split(',');
    let n_str = parts.next()?.trim();
    let count: u16 = n_str.parse().ok()?;
    if count == 0 {
        return None;
    }
    let pos = match parts.next().map(str::trim) {
        None | Some("end" | "jump-end") => StepPosition::JumpEnd,
        Some("start" | "jump-start") => StepPosition::JumpStart,
        Some("jump-none") => {
            if count < 2 {
                return None;
            }
            StepPosition::JumpNone
        }
        Some("jump-both") => StepPosition::JumpBoth,
        _ => return None,
    };
    if parts.next().is_some() {
        return None;
    }
    Some((count, pos))
}

fn parse_svg_paint_rest(rest: &str) -> Option<SvgPaint> {
    match rest {
        "none" => return Some(SvgPaint::None),
        "inherit" => return Some(SvgPaint::Inherit),
        "current" => return Some(SvgPaint::Current),
        "transparent" => return Some(SvgPaint::Color(IssColor::TRANSPARENT)),
        _ => {}
    }
    if let Some(c) = parse_color_token(rest) {
        return Some(SvgPaint::Color(c));
    }
    if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let norm = inner.replace('_', " ");
        let t = norm.trim();
        let t = t.strip_prefix("color:").map(str::trim).unwrap_or(t);
        match t {
            "none" => return Some(SvgPaint::None),
            "inherit" => return Some(SvgPaint::Inherit),
            "currentColor" | "currentcolor" => return Some(SvgPaint::Current),
            "transparent" => return Some(SvgPaint::Color(IssColor::TRANSPARENT)),
            _ => {}
        }
        if let Some(c) = parse_css_color_value(t) {
            return Some(SvgPaint::Color(c));
        }
    }
    None
}

fn parse_stroke_width_rest(rest: &str) -> Option<(f32, bool)> {
    if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let t = inner.trim();
        let t = t.strip_prefix("length:").map(str::trim).unwrap_or(t);
        if let Some(px_s) = t.strip_suffix("px") {
            let v: f32 = px_s.trim().parse().ok()?;
            return (v.is_finite() && v >= 0.0).then_some((v, true));
        }
        if let Some(rem_s) = t.strip_suffix("rem") {
            let v: f32 = rem_s.trim().parse().ok()?;
            let px = v * 16.0;
            return (px.is_finite() && px >= 0.0).then_some((px, true));
        }
        if let Ok(v) = t.parse::<f32>() {
            if v.is_finite() && v >= 0.0 {
                return Some((v, false));
            }
        }
        return None;
    }
    // Dynamic numeric stroke-<n> (e.g. stroke-0, stroke-1, stroke-2, stroke-3, stroke-1.5)
    if rest.starts_with('-') || rest.starts_with('+') {
        return None;
    }
    let v: f32 = rest.parse().ok()?;
    (v.is_finite() && v >= 0.0).then_some((v, false))
}

pub(super) fn try_apply_motion_svg_a11y_token<T: StyleSink>(
    sink: &mut T,
    token: &str,
    raw_token: &str,
) -> Result<bool, ParseError> {
    // Section 11: Transitions & Animation (#144..#149) + Section 15 Accessibility (#184 + sr-only)
    match token {
        "transition" => {
            sink.push_op(StyleOp::TransitionProperty(TransitionProperty::Default));
            return Ok(true);
        }
        "transition-all" => {
            sink.push_op(StyleOp::TransitionProperty(TransitionProperty::All));
            return Ok(true);
        }
        "transition-colors" => {
            sink.push_op(StyleOp::TransitionProperty(TransitionProperty::Colors));
            return Ok(true);
        }
        "transition-opacity" => {
            sink.push_op(StyleOp::TransitionProperty(TransitionProperty::Opacity));
            return Ok(true);
        }
        "transition-shadow" => {
            sink.push_op(StyleOp::TransitionProperty(TransitionProperty::Shadow));
            return Ok(true);
        }
        "transition-transform" => {
            sink.push_op(StyleOp::TransitionProperty(TransitionProperty::Transform));
            return Ok(true);
        }
        "transition-none" => {
            sink.push_op(StyleOp::TransitionProperty(TransitionProperty::None));
            return Ok(true);
        }
        "transition-normal" => {
            sink.push_op(StyleOp::TransitionBehavior(TransitionBehavior::Normal));
            return Ok(true);
        }
        "transition-discrete" => {
            sink.push_op(StyleOp::TransitionBehavior(TransitionBehavior::Discrete));
            return Ok(true);
        }
        "duration-initial" => {
            sink.push_op(StyleOp::TransitionDurationInitial);
            return Ok(true);
        }
        "ease-linear" => {
            sink.push_op(StyleOp::TransitionTiming(TransitionTiming::Linear));
            return Ok(true);
        }
        "ease-in" => {
            sink.push_op(StyleOp::TransitionTiming(TransitionTiming::In));
            return Ok(true);
        }
        "ease-out" => {
            sink.push_op(StyleOp::TransitionTiming(TransitionTiming::Out));
            return Ok(true);
        }
        "ease-in-out" => {
            sink.push_op(StyleOp::TransitionTiming(TransitionTiming::InOut));
            return Ok(true);
        }
        "ease-initial" => {
            sink.push_op(StyleOp::TransitionTiming(TransitionTiming::Initial));
            return Ok(true);
        }
        "animate-none" => {
            sink.push_op(StyleOp::Animation(AnimationPreset::None));
            return Ok(true);
        }
        "animate-spin" => {
            sink.push_op(StyleOp::Animation(AnimationPreset::Spin));
            return Ok(true);
        }
        "animate-ping" => {
            sink.push_op(StyleOp::Animation(AnimationPreset::Ping));
            return Ok(true);
        }
        "animate-pulse" => {
            sink.push_op(StyleOp::Animation(AnimationPreset::Pulse));
            return Ok(true);
        }
        "animate-bounce" => {
            sink.push_op(StyleOp::Animation(AnimationPreset::Bounce));
            return Ok(true);
        }
        "forced-color-adjust-auto" => {
            sink.push_op(StyleOp::ForcedColorAdjust(ForcedColorAdjust::Auto));
            return Ok(true);
        }
        "forced-color-adjust-none" => {
            sink.push_op(StyleOp::ForcedColorAdjust(ForcedColorAdjust::None));
            return Ok(true);
        }
        "sr-only" => {
            sink.push_op(StyleOp::SrOnly(true));
            return Ok(true);
        }
        "not-sr-only" => {
            sink.push_op(StyleOp::SrOnly(false));
            return Ok(true);
        }
        _ => {}
    }

    // #144 arbitrary transition-[...] and Tailwind v4 shorthand transition-(--custom-prop)
    if let Some(var_name) = token
        .strip_prefix("transition-(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let t = var_name.trim();
        if !t.starts_with("--") || t.len() <= 2 {
            return Err(ParseError::unknown(raw_token));
        }
        sink.set_text_str(TextStrSlot::TransitionPropertyCustom, &format!("var({t})"));
        return Ok(true);
    }
    if let Some(inner) = token
        .strip_prefix("transition-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        let normalized = inner.replace('_', " ");
        let trimmed = normalized.trim();
        if trimmed.is_empty() {
            return Err(ParseError::unknown(raw_token));
        }
        match trimmed {
            "none" => sink.push_op(StyleOp::TransitionProperty(TransitionProperty::None)),
            "all" => sink.push_op(StyleOp::TransitionProperty(TransitionProperty::All)),
            _ => sink.set_text_str(TextStrSlot::TransitionPropertyCustom, trimmed),
        }
        return Ok(true);
    }

    // #146 duration-<ms>, duration-(--custom-prop), and duration-[...]
    if let Some(rest) = token.strip_prefix("duration-") {
        if let Some(var_name) = rest.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
            let t = var_name.trim();
            if !t.starts_with("--") || t.len() <= 2 {
                return Err(ParseError::unknown(raw_token));
            }
            sink.set_text_str(TextStrSlot::DurationCustom, &format!("var({t})"));
            return Ok(true);
        }
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let normalized = inner.replace('_', " ");
            let trimmed = normalized.trim();
            if trimmed.is_empty() {
                return Err(ParseError::unknown(raw_token));
            }
            if trimmed == "initial" {
                sink.push_op(StyleOp::TransitionDurationInitial);
            } else if let Some(ms) = parse_css_time_ms(trimmed, false) {
                sink.push_op(StyleOp::TransitionDuration(ms));
            } else if trimmed.starts_with("var(") || trimmed.starts_with("calc(") {
                sink.set_text_str(TextStrSlot::DurationCustom, trimmed);
            } else {
                return Err(ParseError::unknown(raw_token));
            }
            return Ok(true);
        }
        if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) {
            let ms: u32 = rest
                .parse()
                .map_err(|_| ParseError::unknown(raw_token))?;
            sink.push_op(StyleOp::TransitionDuration(ms as f32));
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }

    // #147 ease-(--custom-prop) and ease-[...]
    if let Some(var_name) = token
        .strip_prefix("ease-(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let t = var_name.trim();
        if !t.starts_with("--") || t.len() <= 2 {
            return Err(ParseError::unknown(raw_token));
        }
        sink.set_text_str(TextStrSlot::EaseCustom, &format!("var({t})"));
        return Ok(true);
    }
    if let Some(inner) = token
        .strip_prefix("ease-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        let normalized = inner.replace('_', " ");
        let trimmed = normalized.trim();
        if trimmed.is_empty() {
            return Err(ParseError::unknown(raw_token));
        }
        match trimmed {
            "linear" => sink.push_op(StyleOp::TransitionTiming(TransitionTiming::Linear)),
            "ease-in" => sink.push_op(StyleOp::TransitionTiming(TransitionTiming::In)),
            "ease-out" => sink.push_op(StyleOp::TransitionTiming(TransitionTiming::Out)),
            "ease-in-out" => sink.push_op(StyleOp::TransitionTiming(TransitionTiming::InOut)),
            "initial" => sink.push_op(StyleOp::TransitionTiming(TransitionTiming::Initial)),
            _ => {
                if let Some([x1, y1, x2, y2]) = parse_cubic_bezier_args(trimmed) {
                    sink.push_op(StyleOp::TransitionBezierP1(x1, y1));
                    sink.push_op(StyleOp::TransitionBezierP2(x2, y2));
                } else if let Some((count, pos)) = parse_steps_args(trimmed) {
                    sink.push_op(StyleOp::TransitionSteps { count, pos });
                } else {
                    sink.set_text_str(TextStrSlot::EaseCustom, trimmed);
                }
            }
        }
        return Ok(true);
    }

    // #148 delay-<ms>, delay-(--custom-prop), and delay-[...]
    if let Some(rest) = token.strip_prefix("delay-") {
        if let Some(var_name) = rest.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
            let t = var_name.trim();
            if !t.starts_with("--") || t.len() <= 2 {
                return Err(ParseError::unknown(raw_token));
            }
            sink.set_text_str(TextStrSlot::DelayCustom, &format!("var({t})"));
            return Ok(true);
        }
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let normalized = inner.replace('_', " ");
            let trimmed = normalized.trim();
            if trimmed.is_empty() {
                return Err(ParseError::unknown(raw_token));
            }
            if let Some(ms) = parse_css_time_ms(trimmed, true) {
                sink.push_op(StyleOp::TransitionDelay(ms));
            } else if trimmed.starts_with("var(") || trimmed.starts_with("calc(") {
                sink.set_text_str(TextStrSlot::DelayCustom, trimmed);
            } else {
                return Err(ParseError::unknown(raw_token));
            }
            return Ok(true);
        }
        if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) {
            let ms: u32 = rest
                .parse()
                .map_err(|_| ParseError::unknown(raw_token))?;
            sink.push_op(StyleOp::TransitionDelay(ms as f32));
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }

    // #149 animate-(--custom-prop) and animate-[...]
    if let Some(var_name) = token
        .strip_prefix("animate-(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let t = var_name.trim();
        if !t.starts_with("--") || t.len() <= 2 {
            return Err(ParseError::unknown(raw_token));
        }
        sink.set_text_str(TextStrSlot::AnimationCustom, &format!("var({t})"));
        return Ok(true);
    }
    if let Some(inner) = token
        .strip_prefix("animate-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        let normalized = inner.replace('_', " ");
        let trimmed = normalized.trim();
        if trimmed.is_empty() {
            return Err(ParseError::unknown(raw_token));
        }
        if trimmed == "none" {
            sink.push_op(StyleOp::Animation(AnimationPreset::None));
        } else {
            sink.set_text_str(TextStrSlot::AnimationCustom, trimmed);
        }
        return Ok(true);
    }

    // Section 14: SVG #181 fill-*
    if let Some(rest) = token.strip_prefix("fill-") {
        let paint = parse_svg_paint_rest(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::SvgFill(paint));
        return Ok(true);
    }

    // Section 14: SVG #182 stroke-* (color) & #183 stroke-<n> / stroke-[<len>] (width)
    if let Some(rest) = token.strip_prefix("stroke-") {
        if let Some((val, is_px)) = parse_stroke_width_rest(rest) {
            sink.push_op(StyleOp::SvgStrokeWidth { val, is_px });
            return Ok(true);
        }
        if let Some(paint) = parse_svg_paint_rest(rest) {
            sink.push_op(StyleOp::SvgStroke(paint));
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }

    Ok(false)
}
