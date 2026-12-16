//! Font, line-height, tracking, decoration, list, truncation, and text utility parsers.

use super::layout::parse_positive_u16_or_arbitrary;
use super::spec_ast::*;
use super::visual::split_top_level_slash;
use crate::color::parse_color_token;
use crate::schema::PropValue;
use crate::style::*;
use crate::values::ContentSpec;
use std::sync::Arc;
use super::helpers::*;
use super::{ParseError, StyleSink};

pub(super) fn try_apply_typography_prefix<T: StyleSink>(
    style: &mut T,
    token: &str,
    raw_token: &str,
) -> Result<bool, ParseError> {
    // Font stretch: font-stretch-*
    if let Some(rest) = token.strip_prefix("font-stretch-") {
        let fs = parse_font_stretch(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_font_stretch(fs);
        return Ok(true);
    }

    // Font feature settings: font-features-[...]
    if let Some(inner) = token
        .strip_prefix("font-features-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        if inner.is_empty() {
            return Err(ParseError::unknown(raw_token));
        }
        let val = decode_tailwind_arbitrary_str(inner);
        style.push_base(PropValue::FontFeatures(parse_font_feature_list(&val)));
        return Ok(true);
    }

    // Arbitrary font weight `font-[550]` or arbitrary font family `font-['Inter']` / `font-[Georgia]`
    if let Some(inner) = token
        .strip_prefix("font-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        if inner.is_empty() {
            return Err(ParseError::unknown(raw_token));
        }
        if let Ok(w) = inner.parse::<u16>() {
            if (1..=1000).contains(&w) {
                style.set_font_weight(FontWeight::Custom(w));
                return Ok(true);
            }
            return Err(ParseError::unknown(raw_token));
        }
        let fam = decode_font_family_arbitrary(inner);
        style.push_base(PropValue::FontFamily(parse_font_family_stack(&fam)));
        return Ok(true);
    }

    // Line clamp: line-clamp-1..6, line-clamp-<n>, line-clamp-[<n>]
    if let Some(rest) = token.strip_prefix("line-clamp-") {
        let n = parse_positive_u16_or_arbitrary(rest)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_line_clamp(LineClamp::Lines(n));
        return Ok(true);
    }

    // List style image: list-image-[...]
    if let Some(inner) = token
        .strip_prefix("list-image-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        if inner.is_empty() {
            return Err(ParseError::unknown(raw_token));
        }
        let val = decode_tailwind_arbitrary_str(inner);
        let img = parse_list_style_image_spec(&val);
        // `None` is ambiguous between the `none` keyword and an unparseable value: only the
        // former is valid, anything else must surface as an error instead of silently resetting.
        if img.is_none() && !val.trim().eq_ignore_ascii_case("none") {
            return Err(ParseError::unknown(raw_token));
        }
        style.push_base(PropValue::ListStyleImage(img));
        return Ok(true);
    }

    // List style type arbitrary: list-[...]
    if let Some(inner) = token
        .strip_prefix("list-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        if inner.is_empty() {
            return Err(ParseError::unknown(raw_token));
        }
        let val = decode_tailwind_arbitrary_str(inner);
        let spec = parse_list_style_type_spec(&val).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.push_base(PropValue::ListStyleType(spec));
        return Ok(true);
    }

    // Text decoration thickness or color: decoration-*
    if let Some(rest) = token.strip_prefix("decoration-") {
        if let Some(th) = parse_decoration_thickness(rest) {
            style.set_decoration_thickness(th);
            return Ok(true);
        }
        if let Some(color) = parse_color_token(rest) {
            style.set_decoration_color(DecorationColor::Color(color));
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }

    // Tab size: canonical Tailwind v4 `tab-<n>` / `tab-[<n>]` and `tab-size-<n>` / `tab-size-[<n>]` alias
    if let Some(rest) = token
        .strip_prefix("tab-size-")
        .or_else(|| token.strip_prefix("tab-"))
    {
        let n = parse_u8_or_arbitrary(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_tab_size(n);
        return Ok(true);
    }

    // Vertical align arbitrary: align-[...]
    if let Some(inner) = token
        .strip_prefix("align-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        let px = parse_signed_css_px(inner).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_vertical_align(VerticalAlign::Px(px));
        return Ok(true);
    }

    // Content arbitrary: content-['...'] / content-["..."]
    if let Some(inner) = token
        .strip_prefix("content-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        let val = decode_quoted_content(inner).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.push_base(PropValue::Content(ContentSpec::Text(Arc::from(val))));
        return Ok(true);
    }

    // Line-height: leading-*
    if let Some(rest) = token.strip_prefix("leading-") {
        let lh = parse_line_height(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_line_height(lh);
        return Ok(true);
    }

    // Text Shadow (#107) MUST be matched BEFORE `text-*`!
    if let Some(rest) = token.strip_prefix("text-shadow-") {
        super::visual::apply_text_shadow_rest(style, rest, raw_token)?;
        return Ok(true);
    }

    // Typography: text-* (size+paired line-height, size/leading modifier, or color)
    if let Some(rest) = token.strip_prefix("text-") {
        if let Some((lhs, rhs)) = split_top_level_slash(rest)
            && let Some((sz, _paired_lh)) = parse_font_size(lhs) {
                let lh = parse_line_height(rhs).ok_or_else(|| ParseError::unknown(raw_token))?;
                style.set_font_size_with_lh(sz, lh);
                return Ok(true);
            }
        if let Some((sz, paired_lh)) = parse_font_size(rest) {
            style.set_font_size(sz, paired_lh);
            return Ok(true);
        }
        if let Some(expr) = super::visual::parse_deferred_color_utility(rest) {
            style.push_base(crate::schema::PropValue::Color(expr));
            return Ok(true);
        }
        if let Some(color) = parse_color_token(rest) {
            style.set_text_color(color);
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }

    // Shadows (#106): shadow-* (presets, /alpha, colors, initial/inherit/current/transparent, arbitrary)
    if let Some(rest) = token.strip_prefix("shadow-") {
        super::visual::apply_outer_shadow_rest(style, rest, raw_token)?;
        return Ok(true);
    }
    Ok(false)
}

/// Positive paired values encode absolute px (`16..=40`); `-1.0` encodes relative `1.0` (`5xl..9xl`).
fn parse_font_size(token: &str) -> Option<(f32, Option<f32>)> {
    if let Some(inner) = token.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let s = inner.trim();
        let val_str = s.strip_prefix("length:").map_or(s, str::trim);
        if let Some(n) = val_str.strip_suffix("px") {
            let v: f32 = n.trim().parse().ok()?;
            return (v.is_finite() && v >= 0.0).then_some((v, None));
        }
        if let Some(n) = val_str.strip_suffix("rem") {
            let v: f32 = n.trim().parse().ok()?;
            let px = v * 16.0;
            return (px.is_finite() && px >= 0.0).then_some((px, None));
        }
        if let Some(n) = val_str.strip_suffix("em") {
            let v: f32 = n.trim().parse().ok()?;
            let px = v * 16.0;
            return (px.is_finite() && px >= 0.0).then_some((px, None));
        }
        if let Some(n) = val_str.strip_suffix("pt") {
            let v: f32 = n.trim().parse().ok()?;
            let px = v * (96.0 / 72.0);
            return (px.is_finite() && px >= 0.0).then_some((px, None));
        }
        return None;
    }
    match token {
        "xs" => Some((12.0, Some(16.0))),
        "sm" => Some((14.0, Some(20.0))),
        "base" => Some((16.0, Some(24.0))),
        "lg" => Some((18.0, Some(28.0))),
        "xl" => Some((20.0, Some(28.0))),
        "2xl" => Some((24.0, Some(32.0))),
        "3xl" => Some((30.0, Some(36.0))),
        "4xl" => Some((36.0, Some(40.0))),
        "5xl" => Some((48.0, Some(-1.0))),
        "6xl" => Some((60.0, Some(-1.0))),
        "7xl" => Some((72.0, Some(-1.0))),
        "8xl" => Some((96.0, Some(-1.0))),
        "9xl" => Some((128.0, Some(-1.0))),
        _ => None,
    }
}

/// Parses Tailwind CSS v4 `leading-*` utilities.
fn parse_line_height(token: &str) -> Option<LineHeight> {
    if let Some(px) = parse_arbitrary_px(token) {
        return Some(LineHeight::Absolute(px));
    }
    if let Some(rem) = parse_arbitrary_rem(token) {
        let px = rem * 16.0;
        return px.is_finite().then_some(LineHeight::Absolute(px));
    }
    if let Some(rel) = parse_arbitrary_number(token) {
        return Some(LineHeight::Relative(rel));
    }
    match token {
        "none" => Some(LineHeight::Relative(1.0)),
        "tight" => Some(LineHeight::Relative(1.25)),
        "snug" => Some(LineHeight::Relative(1.375)),
        "normal" => Some(LineHeight::Relative(1.5)),
        "relaxed" => Some(LineHeight::Relative(1.625)),
        "loose" => Some(LineHeight::Relative(2.0)),
        _ => parse_nonneg_decimal_token(token).and_then(|u| {
            let px = u * 4.0;
            px.is_finite().then_some(LineHeight::Absolute(px))
        }),
    }
}

fn parse_font_stretch(token: &str) -> Option<FontStretch> {
    match token {
        "ultra-condensed" => return Some(FontStretch::UltraCondensed),
        "extra-condensed" => return Some(FontStretch::ExtraCondensed),
        "condensed" => return Some(FontStretch::Condensed),
        "semi-condensed" => return Some(FontStretch::SemiCondensed),
        "normal" => return Some(FontStretch::Normal),
        "semi-expanded" => return Some(FontStretch::SemiExpanded),
        "expanded" => return Some(FontStretch::Expanded),
        "extra-expanded" => return Some(FontStretch::ExtraExpanded),
        "ultra-expanded" => return Some(FontStretch::UltraExpanded),
        _ => {}
    }
    let inner = token
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(token);
    if let Some(pct_str) = inner.strip_suffix('%') {
        let pct: f32 = pct_str.parse().ok()?;
        if pct.is_finite() && (50.0..=200.0).contains(&pct) {
            if (pct - 62.5).abs() < 1e-3 {
                return Some(FontStretch::ExtraCondensed);
            }
            if (pct - 87.5).abs() < 1e-3 {
                return Some(FontStretch::SemiCondensed);
            }
            if (pct - 112.5).abs() < 1e-3 {
                return Some(FontStretch::SemiExpanded);
            }
            return Some(FontStretch::Percent(pct.round() as u16));
        }
    }
    None
}

pub(super) fn parse_letter_spacing(token: &str, negated: bool) -> Option<LetterSpacing> {
    let base_em = match token {
        "tighter" => Some(-0.05_f32),
        "tight" => Some(-0.025_f32),
        "normal" => Some(0.0_f32),
        "wide" => Some(0.025_f32),
        "wider" => Some(0.05_f32),
        "widest" => Some(0.1_f32),
        _ => None,
    };
    if let Some(em) = base_em {
        return Some(LetterSpacing::Em(if negated { -em } else { em }));
    }
    let inner = token.strip_prefix('[')?.strip_suffix(']')?;
    if let Some(em_str) = inner.strip_suffix("em") {
        let v: f32 = em_str.parse().ok()?;
        if v.is_finite() {
            return Some(LetterSpacing::Em(if negated { -v } else { v }));
        }
    }
    if let Some(px) = parse_signed_css_px(inner) {
        return Some(LetterSpacing::Px(if negated { -px } else { px }));
    }
    None
}

fn parse_decoration_thickness(token: &str) -> Option<TextDecorationThickness> {
    if let Some(px) = parse_arbitrary_px(token) {
        return Some(TextDecorationThickness::Px(px));
    }
    if let Some(rem) = parse_arbitrary_rem(token) {
        let px = rem * 16.0;
        return px.is_finite().then_some(TextDecorationThickness::Px(px));
    }
    if token.bytes().all(|b| b.is_ascii_digit()) && !token.is_empty() {
        let n: u8 = token.parse().ok()?;
        return Some(TextDecorationThickness::Px(f32::from(n)));
    }
    None
}

pub(super) fn parse_underline_offset(token: &str, negated: bool) -> Option<TextUnderlineOffset> {
    if !negated && token == "auto" {
        return Some(TextUnderlineOffset::Auto);
    }
    if let Some(px) = parse_signed_arbitrary_length_px(token) {
        return Some(TextUnderlineOffset::Px(if negated { -px } else { px }));
    }
    if token.bytes().all(|b| b.is_ascii_digit()) && !token.is_empty() {
        let n: u8 = token.parse().ok()?;
        let base = f32::from(n);
        return Some(TextUnderlineOffset::Px(if negated { -base } else { base }));
    }
    None
}

fn parse_u8_or_arbitrary(token: &str) -> Option<u8> {
    let inner = token
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(token);
    inner.parse::<u8>().ok()
}

pub(super) fn decode_tailwind_arbitrary_str(inner: &str) -> String {
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.peek().copied() {
                Some('_') => {
                    chars.next();
                    out.push('_');
                    continue;
                }
                Some(h) if h.is_ascii_hexdigit() => {
                    // CSS Syntax L3 4.3.7: consume 1 to 6 hex digits, plus one optional
                    // trailing whitespace separator.
                    let mut val: u32 = 0;
                    let mut count = 0u8;
                    while count < 6 {
                        if let Some(&d) = chars.peek()
                            && let Some(digit) = d.to_digit(16)
                        {
                            chars.next();
                            val = (val << 4) | digit;
                            count += 1;
                        } else {
                            break;
                        }
                    }
                    if matches!(chars.peek(), Some(' ' | '\t' | '\n' | '\r' | '\x0C')) {
                        chars.next();
                    }
                    let ch = if val == 0 || val > 0x10FFFF || (0xD800..=0xDFFF).contains(&val) {
                        '\u{FFFD}'
                    } else {
                        char::from_u32(val).unwrap_or('\u{FFFD}')
                    };
                    out.push(ch);
                    continue;
                }
                Some(escaped) => {
                    chars.next();
                    out.push(escaped);
                    continue;
                }
                None => {
                    out.push('\u{FFFD}');
                    continue;
                }
            }
        }
        if c == '_' {
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out
}

fn decode_font_family_arbitrary(inner: &str) -> String {
    let decoded = decode_tailwind_arbitrary_str(inner);
    let trimmed = decoded.trim();
    if trimmed.len() >= 2
        && ((trimmed.starts_with('\'') && trimmed.ends_with('\''))
            || (trimmed.starts_with('"') && trimmed.ends_with('"')))
    {
        return trimmed[1..trimmed.len() - 1].to_owned();
    }
    trimmed.to_owned()
}

pub(super) fn decode_quoted_content(inner: &str) -> Option<String> {
    let trimmed = inner.trim();
    let unquoted = if trimmed.len() >= 2
        && ((trimmed.starts_with('\'') && trimmed.ends_with('\''))
            || (trimmed.starts_with('"') && trimmed.ends_with('"')))
    {
        &trimmed[1..trimmed.len() - 1]
    } else {
        return None;
    };
    Some(decode_tailwind_arbitrary_str(unquoted))
}
