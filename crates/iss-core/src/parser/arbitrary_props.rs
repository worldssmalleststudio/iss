//! Tailwind CSS v4 arbitrary CSS property utilities (`[prop:val]`) and scoped CSS custom
//! property declarations (`[--side-w:216px]`, `data-collapsed:[--side-w:56px]`,
//! `[--pad:clamp(24px,3.4vw,56px)]`, `[--pass:rgb(255_255_255/0.74)]`, `[scrollbar-width:thin]`,
//! `[scrollbar-color:var(--color-hair)_transparent]`).

use crate::color::parse_color_token;
use crate::style::*;
use crate::theme::{
    parse_theme_color_str, parse_theme_length_px_strict, parse_theme_shadow_str,
    split_balanced_var_expr,
};
use super::typography::decode_tailwind_arbitrary_str;
use super::{ParseError, StyleSink};

fn split_top_level_prop_colon(s: &str) -> Option<(&str, &str)> {
    let mut depth = 0i32;
    let mut quote: Option<u8> = None;
    for (idx, b) in s.bytes().enumerate() {
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
            continue;
        }
        match b {
            b'\'' | b'"' => quote = Some(b),
            b'(' | b'[' => depth += 1,
            b')' | b']' => depth = depth.saturating_sub(1),
            b':' if depth == 0 => return Some((s[..idx].trim(), s[idx + 1..].trim())),
            _ => {}
        }
    }
    None
}

fn is_valid_css_prop_ident(prop: &str) -> bool {
    !prop.is_empty()
        && prop
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && prop.bytes().any(|b| b.is_ascii_lowercase())
}

fn is_valid_custom_prop_name(prop: &str) -> bool {
    let Some(rest) = prop.strip_prefix("--") else {
        return false;
    };
    !rest.is_empty()
        && prop.len() <= 40
        && rest
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn split_top_level_ws(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut start: Option<usize> = None;
    for (i, b) in s.bytes().enumerate() {
        match b {
            b'(' => {
                if start.is_none() {
                    start = Some(i);
                }
                depth += 1;
            }
            b')' => depth = depth.saturating_sub(1),
            b' ' | b'\t' | b'\n' | b'\r' if depth == 0 => {
                if let Some(st) = start.take() {
                    parts.push(&s[st..i]);
                }
            }
            _ => {
                if start.is_none() {
                    start = Some(i);
                }
            }
        }
    }
    if let Some(st) = start {
        parts.push(&s[st..]);
    }
    parts
}

fn push_var_binding_if_var<T: StyleSink>(
    sink: &mut T,
    target: ThemeVarTarget,
    mask: u8,
    val: &str,
) -> bool {
    let trimmed = val.trim();
    if let Some((var_name, fb_opt)) = split_balanced_var_expr(trimmed) {
        let fb = fb_opt.unwrap_or("");
        if var_name.len() <= 40 && fb.len() <= 52 {
            sink.push_theme_binding(ThemeVarBinding::new(
                target,
                mask,
                false,
                OptF32::NONE,
                InlineStr::<40>::from_str(var_name),
                InlineStr::<52>::from_str(fb),
            ));
            return true;
        }
    }
    false
}

fn parse_scrollbar_part_or_var<T: StyleSink>(
    sink: &mut T,
    part: &str,
    is_thumb: bool,
) -> bool {
    let target = if is_thumb {
        ThemeVarTarget::ScrollbarThumb
    } else {
        ThemeVarTarget::ScrollbarTrack
    };
    if push_var_binding_if_var(sink, target, 0, part) {
        return true;
    }
    let parsed = match part {
        "auto" => Some(ScrollbarColorPart::Auto),
        "inherit" => Some(ScrollbarColorPart::Inherit),
        "current" | "currentcolor" | "currentColor" => Some(ScrollbarColorPart::Current),
        "transparent" => Some(ScrollbarColorPart::Color(crate::color::IssColor::TRANSPARENT)),
        other => parse_theme_color_str(other)
            .or_else(|| parse_color_token(other))
            .map(ScrollbarColorPart::Color),
    };
    if let Some(p) = parsed {
        if is_thumb {
            sink.push_op(StyleOp::ScrollbarThumb(p));
        } else {
            sink.push_op(StyleOp::ScrollbarTrack(p));
        }
        return true;
    }
    false
}

/// Attempts to parse a Tailwind CSS v4 arbitrary CSS property token (`[prop:val]`) or scoped
/// custom-property declaration (`[--var:val]`).
pub(super) fn try_apply_arbitrary_property<T: StyleSink>(
    sink: &mut T,
    token: &str,
    raw_token: &str,
) -> Result<bool, ParseError> {
    let Some(inner) = token.strip_prefix('[').and_then(|s| s.strip_suffix(']')) else {
        return Ok(false);
    };
    let Some((prop, raw_val)) = split_top_level_prop_colon(inner) else {
        return Ok(false);
    };
    if raw_val.is_empty() {
        return Err(ParseError::unknown(raw_token));
    }
    let decoded = decode_tailwind_arbitrary_str(raw_val);
    let val = decoded.trim();
    if val.is_empty() {
        return Err(ParseError::unknown(raw_token));
    }

    // 1. Scoped CSS custom property declaration: `[--side-w:216px]`, `data-collapsed:[--side-w:56px]`
    if prop.starts_with("--") {
        if !is_valid_custom_prop_name(prop) || val.len() > 52 {
            return Err(ParseError::unknown(raw_token));
        }
        sink.push_theme_binding(ThemeVarBinding::new(
            ThemeVarTarget::CustomProperty,
            0,
            false,
            OptF32::NONE,
            InlineStr::<40>::from_str(prop),
            InlineStr::<52>::from_str(val),
        ));
        return Ok(true);
    }

    if !is_valid_css_prop_ident(prop) {
        return Err(ParseError::unknown(raw_token));
    }

    match prop {
        "scrollbar-width" => match val {
            "auto" => {
                sink.push_op(StyleOp::ScrollbarWidth(ScrollbarWidth::Auto));
                return Ok(true);
            }
            "thin" => {
                sink.push_op(StyleOp::ScrollbarWidth(ScrollbarWidth::Thin));
                return Ok(true);
            }
            "none" => {
                sink.push_op(StyleOp::ScrollbarWidth(ScrollbarWidth::None));
                return Ok(true);
            }
            _ => return Err(ParseError::unknown(raw_token)),
        },
        "scrollbar-color" => {
            if val == "auto" {
                sink.push_op(StyleOp::ScrollbarColorAuto);
                return Ok(true);
            }
            let parts = split_top_level_ws(val);
            if parts.len() == 2 {
                let ok0 = parse_scrollbar_part_or_var(sink, parts[0], true);
                let ok1 = parse_scrollbar_part_or_var(sink, parts[1], false);
                if ok0 && ok1 {
                    return Ok(true);
                }
            }
            sink.set_text_str(TextStrSlot::ScrollbarColorCustom, val);
            return Ok(true);
        }
        "scrollbar-gutter" => match val {
            "auto" => {
                sink.push_op(StyleOp::ScrollbarGutter(ScrollbarGutter::Auto));
                return Ok(true);
            }
            "stable" => {
                sink.push_op(StyleOp::ScrollbarGutter(ScrollbarGutter::Stable));
                return Ok(true);
            }
            "stable both-edges" => {
                sink.push_op(StyleOp::ScrollbarGutter(ScrollbarGutter::StableBothEdges));
                return Ok(true);
            }
            _ => return Err(ParseError::unknown(raw_token)),
        },
        "color" => {
            if push_var_binding_if_var(sink, ThemeVarTarget::TextColor, 0, val) {
                return Ok(true);
            }
            if let Some(c) = parse_theme_color_str(val) {
                sink.push_op(StyleOp::TextColor(c));
                return Ok(true);
            }
            return Err(ParseError::unknown(raw_token));
        }
        "background-color" => {
            if push_var_binding_if_var(sink, ThemeVarTarget::Bg, 0, val) {
                return Ok(true);
            }
            if let Some(c) = parse_theme_color_str(val) {
                sink.push_op(StyleOp::Bg(c));
                return Ok(true);
            }
            return Err(ParseError::unknown(raw_token));
        }
        "background-image" | "background" => {
            if push_var_binding_if_var(sink, ThemeVarTarget::BgImage, 0, val) {
                return Ok(true);
            }
            if let Some(c) = parse_theme_color_str(val) {
                sink.push_op(StyleOp::Bg(c));
                return Ok(true);
            }
            sink.push_op(StyleOp::BgImageStrReset);
            for chunk in val.as_bytes().chunks(10) {
                let mut bytes = [0u8; 10];
                bytes[..chunk.len()].copy_from_slice(chunk);
                sink.push_op(StyleOp::BgImageStrChunk {
                    len: chunk.len() as u8,
                    bytes,
                });
            }
            return Ok(true);
        }
        "mask-image" | "mask" => {
            if val == "none" {
                sink.push_op(StyleOp::MaskNone);
            } else {
                sink.set_text_str(TextStrSlot::MaskImageCustom, val);
            }
            return Ok(true);
        }
        "clip-path" => {
            // Validate strictly at parse/compile time via typed `parse_css_clip_path`.
            if crate::values::parse_css_clip_path(val).is_none() {
                return Err(ParseError::unknown(raw_token));
            }
            sink.set_text_str(TextStrSlot::ClipPath, val);
            return Ok(true);
        }
        "border-color" => {
            if push_var_binding_if_var(sink, ThemeVarTarget::BorderColor, 0b1111, val) {
                return Ok(true);
            }
            if let Some(c) = parse_theme_color_str(val) {
                sink.push_op(StyleOp::BorderColor(c));
                return Ok(true);
            }
            return Err(ParseError::unknown(raw_token));
        }
        "border-radius" => {
            if push_var_binding_if_var(sink, ThemeVarTarget::BorderRadius, 0b1111, val) {
                return Ok(true);
            }
            if let Some(px) = parse_theme_length_px_strict(val) {
                sink.push_op(StyleOp::BorderRadius {
                    mask: 0b1111,
                    px: px.max(0.0),
                });
                return Ok(true);
            }
            return Err(ParseError::unknown(raw_token));
        }
        "opacity" => {
            let v: f32 = if let Some(p) = val.strip_suffix('%') {
                p.trim()
                    .parse::<f32>()
                    .map(|n| n / 100.0)
                    .map_err(|_| ParseError::unknown(raw_token))?
            } else {
                val.parse::<f32>()
                    .map_err(|_| ParseError::unknown(raw_token))?
            };
            if v.is_finite() {
                sink.push_op(StyleOp::Opacity(v.clamp(0.0, 1.0)));
                return Ok(true);
            }
            return Err(ParseError::unknown(raw_token));
        }
        "width" | "height" | "min-width" | "max-width" | "min-height" | "max-height" => {
            let target = match prop {
                "width" => ThemeVarTarget::Width,
                "height" => ThemeVarTarget::Height,
                "min-width" => ThemeVarTarget::MinWidth,
                "max-width" => ThemeVarTarget::MaxWidth,
                "min-height" => ThemeVarTarget::MinHeight,
                _ => ThemeVarTarget::MaxHeight,
            };
            if push_var_binding_if_var(sink, target, 0, val) {
                return Ok(true);
            }
            if let Some(px) = parse_theme_length_px_strict(val) {
                let len = IssLength::Px(px.max(0.0));
                let op = match prop {
                    "width" => StyleOp::Width(len),
                    "height" => StyleOp::Height(len),
                    "min-width" => StyleOp::MinWidth(len),
                    "max-width" => StyleOp::MaxWidth(len),
                    "min-height" => StyleOp::MinHeight(len),
                    _ => StyleOp::MaxHeight(len),
                };
                sink.push_op(op);
                return Ok(true);
            }
            return Err(ParseError::unknown(raw_token));
        }
        "padding" => {
            if push_var_binding_if_var(sink, ThemeVarTarget::Pad, 0b1111, val) {
                return Ok(true);
            }
            if let Some(px) = parse_theme_length_px_strict(val) {
                sink.push_op(StyleOp::Pad { mask: 0b1111, px });
                return Ok(true);
            }
            return Err(ParseError::unknown(raw_token));
        }
        "margin" => {
            if push_var_binding_if_var(sink, ThemeVarTarget::Margin, 0b1111, val) {
                return Ok(true);
            }
            if let Some(px) = parse_theme_length_px_strict(val) {
                sink.push_op(StyleOp::Margin { mask: 0b1111, px });
                return Ok(true);
            }
            return Err(ParseError::unknown(raw_token));
        }
        "gap" => {
            if push_var_binding_if_var(sink, ThemeVarTarget::Gap, 0b11, val) {
                return Ok(true);
            }
            if let Some(px) = parse_theme_length_px_strict(val) {
                sink.push_op(StyleOp::Gap { mask: 0b11, px });
                return Ok(true);
            }
            return Err(ParseError::unknown(raw_token));
        }
        "z-index" => {
            if val == "auto" {
                sink.push_op(StyleOp::ZIndex(ZIndex::Auto));
                return Ok(true);
            }
            if let Ok(z) = val.parse::<i16>() {
                sink.push_op(StyleOp::ZIndex(ZIndex::Value(z)));
                return Ok(true);
            }
            return Err(ParseError::unknown(raw_token));
        }
        "visibility" => match val {
            "visible" => {
                sink.push_op(StyleOp::Visibility(Visibility::Visible));
                return Ok(true);
            }
            "hidden" => {
                sink.push_op(StyleOp::Visibility(Visibility::Hidden));
                return Ok(true);
            }
            "collapse" => {
                sink.push_op(StyleOp::Visibility(Visibility::Collapse));
                return Ok(true);
            }
            _ => return Err(ParseError::unknown(raw_token)),
        },
        "pointer-events" => match val {
            "none" => {
                sink.push_op(StyleOp::PointerEvents(PointerEvents::None));
                return Ok(true);
            }
            "auto" => {
                sink.push_op(StyleOp::PointerEvents(PointerEvents::Auto));
                return Ok(true);
            }
            _ => return Err(ParseError::unknown(raw_token)),
        },
        "user-select" => match val {
            "none" => sink.push_op(StyleOp::UserSelect(UserSelect::None)),
            "text" => sink.push_op(StyleOp::UserSelect(UserSelect::Text)),
            "all" => sink.push_op(StyleOp::UserSelect(UserSelect::All)),
            "auto" => sink.push_op(StyleOp::UserSelect(UserSelect::Auto)),
            _ => return Err(ParseError::unknown(raw_token)),
        },
        "cursor" => {
            sink.set_text_str(TextStrSlot::CursorCustom, val);
            return Ok(true);
        }
        "filter" => {
            if val == "none" {
                sink.push_op(StyleOp::FilterNone);
            } else {
                sink.set_text_str(TextStrSlot::FilterCustom, val);
            }
            return Ok(true);
        }
        "backdrop-filter" => {
            if val == "none" {
                sink.push_op(StyleOp::BackdropFilterNone);
            } else {
                sink.set_text_str(TextStrSlot::BackdropFilterCustom, val);
            }
            return Ok(true);
        }
        "transform" => {
            if val == "none" {
                sink.push_op(StyleOp::TransformNone);
            } else {
                sink.set_text_str(TextStrSlot::TransformCustom, val);
            }
            return Ok(true);
        }
        "transform-origin" => {
            if push_var_binding_if_var(sink, ThemeVarTarget::TransformOrigin, 0, val) {
                return Ok(true);
            }
            sink.push_theme_binding(ThemeVarBinding::new(
                ThemeVarTarget::TransformOrigin,
                0,
                false,
                OptF32::NONE,
                InlineStr::<40>::from_str("__origin_lit__"),
                InlineStr::<52>::from_str(val),
            ));
            return Ok(true);
        }
        "box-shadow" => {
            if push_var_binding_if_var(sink, ThemeVarTarget::BoxShadow, 0, val) {
                return Ok(true);
            }
            if val == "none" {
                sink.push_op(StyleOp::Shadow(ShadowPreset::None));
                return Ok(true);
            }
            if let Some(cs) = parse_theme_shadow_str(val) {
                if val.trim_start().starts_with("inset") {
                    sink.push_op(StyleOp::InsetShadowCustom(cs));
                } else {
                    sink.push_op(StyleOp::ShadowCustom(cs));
                }
                return Ok(true);
            }
            return Err(ParseError::unknown(raw_token));
        }
        "will-change" => {
            sink.set_text_str(TextStrSlot::WillChangeCustom, val);
            return Ok(true);
        }
        "accent-color" => {
            if push_var_binding_if_var(sink, ThemeVarTarget::AccentColor, 0, val) {
                return Ok(true);
            }
            if let Some(c) = parse_theme_color_str(val) {
                sink.push_op(StyleOp::AccentColor(AccentColor::Color(c)));
            } else {
                sink.push_op(StyleOp::AccentColor(AccentColor::Custom));
                sink.set_text_str(TextStrSlot::AccentColorCustom, val);
            }
            return Ok(true);
        }
        "caret-color" => {
            if push_var_binding_if_var(sink, ThemeVarTarget::CaretColor, 0, val) {
                return Ok(true);
            }
            if let Some(c) = parse_theme_color_str(val) {
                sink.push_op(StyleOp::CaretColor(CaretColor::Color(c)));
            } else {
                sink.push_op(StyleOp::CaretColor(CaretColor::Custom));
                sink.set_text_str(TextStrSlot::CaretColorCustom, val);
            }
            return Ok(true);
        }
        "animation" => {
            if push_var_binding_if_var(sink, ThemeVarTarget::Animation, 0, val) {
                return Ok(true);
            }
            sink.push_op(StyleOp::Animation(AnimationPreset::Custom));
            sink.set_text_str(TextStrSlot::AnimationCustom, val);
            return Ok(true);
        }
        "transition-property" => {
            sink.push_op(StyleOp::TransitionProperty(TransitionProperty::Custom));
            sink.set_text_str(TextStrSlot::TransitionPropertyCustom, val);
            return Ok(true);
        }
        "transition-duration" => {
            sink.set_text_str(TextStrSlot::DurationCustom, val);
            return Ok(true);
        }
        "transition-delay" => {
            sink.set_text_str(TextStrSlot::DelayCustom, val);
            return Ok(true);
        }
        "transition-timing-function" => {
            if push_var_binding_if_var(sink, ThemeVarTarget::TransitionTiming, 0, val) {
                return Ok(true);
            }
            sink.set_text_str(TextStrSlot::EaseCustom, val);
            return Ok(true);
        }
        "grid-template-columns" | "grid-template-rows" => {
            let target = if prop == "grid-template-columns" {
                ThemeVarTarget::GridColsTemplate
            } else {
                ThemeVarTarget::GridRowsTemplate
            };
            if val.contains("var(--") && val.len() <= 52 {
                sink.push_theme_binding(ThemeVarBinding::new(
                    target,
                    0,
                    false,
                    OptF32::NONE,
                    InlineStr::<40>::from_str(ThemeVarPayload::CALC_VAR_SENTINEL),
                    InlineStr::<52>::from_str(val),
                ));
                return Ok(true);
            }
            let bracketed = format!("[{val}]");
            if let Some(tpl) = super::layout::parse_grid_template(&bracketed) {
                if prop == "grid-template-columns" {
                    sink.set_grid_template_columns(tpl);
                } else {
                    sink.set_grid_template_rows(tpl);
                }
                return Ok(true);
            }
            return Err(ParseError::unknown(raw_token));
        }
        "flex-grow" => {
            let g: f32 = val.parse().map_err(|_| ParseError::unknown(raw_token))?;
            if g.is_finite() && g >= 0.0 {
                sink.push_op(StyleOp::FlexGrow(g));
                return Ok(true);
            }
            return Err(ParseError::unknown(raw_token));
        }
        "flex-shrink" => {
            let s: f32 = val.parse().map_err(|_| ParseError::unknown(raw_token))?;
            if s.is_finite() && s >= 0.0 {
                sink.push_op(StyleOp::FlexShrink(s));
                return Ok(true);
            }
            return Err(ParseError::unknown(raw_token));
        }
        "color-scheme" => match val {
            "normal" => sink.push_op(StyleOp::ColorScheme(ColorScheme::Normal)),
            "dark" => sink.push_op(StyleOp::ColorScheme(ColorScheme::Dark)),
            "light" => sink.push_op(StyleOp::ColorScheme(ColorScheme::Light)),
            "light dark" => sink.push_op(StyleOp::ColorScheme(ColorScheme::LightDark)),
            "only dark" => sink.push_op(StyleOp::ColorScheme(ColorScheme::OnlyDark)),
            "only light" => sink.push_op(StyleOp::ColorScheme(ColorScheme::OnlyLight)),
            _ => return Err(ParseError::unknown(raw_token)),
        },
        _ => return Err(ParseError::unknown(raw_token)),
    }

    Ok(true)
}
