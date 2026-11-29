//! Strict Tailwind CSS v4 utility class parser.

use std::fmt;

use crate::color::parse_color_token;
use crate::style::{
    AlignItems, FlexDirection, FontWeight, IssLength, IssStyle, JustifyContent, ShadowPreset,
    StateStyle, TextAlign,
};

/// Error returned when parsing a Tailwind utility class list fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub token: String,
    pub message: String,
}

impl ParseError {
    pub fn unknown(token: &str) -> Self {
        Self {
            token: token.to_owned(),
            message: format!("unknown Tailwind class '{token}'"),
        }
    }

    pub fn invalid(token: &str, reason: &str) -> Self {
        Self {
            token: token.to_owned(),
            message: format!("invalid Tailwind class '{token}': {reason}"),
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ParseError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StateVariant {
    Hover,
    Active,
    Focus,
    Disabled,
}

/// Parses a whitespace-separated list of Tailwind CSS v4 utility classes into an [`IssStyle`].
pub fn parse_classes(input: &str) -> Result<IssStyle, ParseError> {
    let mut style = IssStyle::EMPTY;

    for token in input.split_whitespace() {
        apply_token(&mut style, token)?;
    }

    Ok(style)
}

fn apply_token(style: &mut IssStyle, raw_token: &str) -> Result<(), ParseError> {
    if let Some((prefix, rest)) = raw_token.split_once(':') {
        let variant = match prefix {
            "hover" => StateVariant::Hover,
            "active" => StateVariant::Active,
            "focus" => StateVariant::Focus,
            "disabled" => StateVariant::Disabled,
            _ => return Err(ParseError::unknown(raw_token)),
        };
        if rest.is_empty() || rest.contains(':') {
            return Err(ParseError::unknown(raw_token));
        }
        let target = match variant {
            StateVariant::Hover => &mut style.hover,
            StateVariant::Active => &mut style.active,
            StateVariant::Focus => &mut style.focus,
            StateVariant::Disabled => &mut style.disabled,
        };
        return apply_state_token(target, rest, raw_token);
    }

    apply_base_token(style, raw_token)
}

fn apply_state_token(
    state: &mut StateStyle,
    token: &str,
    raw_token: &str,
) -> Result<(), ParseError> {
    if let Some(rest) = token.strip_prefix("bg-") {
        let color = parse_color_token(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        state.bg = Some(color);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("text-") {
        if let Some(color) = parse_color_token(rest) {
            state.text_color = Some(color);
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }
    if token == "border" {
        state.border_width = Some(1.0);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("border-") {
        if let Some(w) = parse_border_width(rest) {
            state.border_width = Some(w);
            return Ok(());
        }
        if let Some(color) = parse_color_token(rest) {
            state.border_color = Some(color);
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }
    if token == "rounded" {
        state.border_radius = Some(6.0);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("rounded-") {
        let r = parse_border_radius(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        state.border_radius = Some(r);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("shadow-") {
        let sh = parse_shadow(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        state.shadow = Some(sh);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("opacity-") {
        let op = parse_opacity(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        state.opacity = Some(op);
        return Ok(());
    }

    Err(ParseError::unknown(raw_token))
}

fn apply_base_token(style: &mut IssStyle, token: &str) -> Result<(), ParseError> {
    // Exact standalone keywords first
    match token {
        "flex" => {
            style.display_flex = true;
            return Ok(());
        }
        "flex-row" => {
            style.display_flex = true;
            style.flex_direction = Some(FlexDirection::Row);
            return Ok(());
        }
        "flex-col" => {
            style.display_flex = true;
            style.flex_direction = Some(FlexDirection::Col);
            return Ok(());
        }
        "items-start" => {
            style.align_items = Some(AlignItems::Start);
            return Ok(());
        }
        "items-center" => {
            style.align_items = Some(AlignItems::Center);
            return Ok(());
        }
        "items-end" => {
            style.align_items = Some(AlignItems::End);
            return Ok(());
        }
        "justify-start" => {
            style.justify_content = Some(JustifyContent::Start);
            return Ok(());
        }
        "justify-center" => {
            style.justify_content = Some(JustifyContent::Center);
            return Ok(());
        }
        "justify-end" => {
            style.justify_content = Some(JustifyContent::End);
            return Ok(());
        }
        "justify-between" => {
            style.justify_content = Some(JustifyContent::Between);
            return Ok(());
        }
        "grow" | "flex-1" => {
            style.flex_grow = true;
            return Ok(());
        }
        "shrink-0" => {
            style.flex_shrink_zero = true;
            return Ok(());
        }
        "border" => {
            style.border_width = Some(1.0);
            return Ok(());
        }
        "rounded" => {
            style.border_radius = Some(6.0);
            return Ok(());
        }
        "font-normal" => {
            style.font_weight = Some(FontWeight::Normal);
            return Ok(());
        }
        "font-medium" => {
            style.font_weight = Some(FontWeight::Medium);
            return Ok(());
        }
        "font-semibold" => {
            style.font_weight = Some(FontWeight::Semibold);
            return Ok(());
        }
        "font-bold" => {
            style.font_weight = Some(FontWeight::Bold);
            return Ok(());
        }
        "text-left" => {
            style.text_align = Some(TextAlign::Left);
            return Ok(());
        }
        "text-center" => {
            style.text_align = Some(TextAlign::Center);
            return Ok(());
        }
        "text-right" => {
            style.text_align = Some(TextAlign::Right);
            return Ok(());
        }
        _ => {}
    }

    // Padding: p-*, px-*, py-*, pt-*, pr-*, pb-*, pl-*
    if let Some(rest) = token.strip_prefix("p-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(token))?;
        style.pad_top = Some(v);
        style.pad_right = Some(v);
        style.pad_bottom = Some(v);
        style.pad_left = Some(v);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("px-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(token))?;
        style.pad_left = Some(v);
        style.pad_right = Some(v);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("py-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(token))?;
        style.pad_top = Some(v);
        style.pad_bottom = Some(v);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("pt-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(token))?;
        style.pad_top = Some(v);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("pr-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(token))?;
        style.pad_right = Some(v);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("pb-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(token))?;
        style.pad_bottom = Some(v);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("pl-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(token))?;
        style.pad_left = Some(v);
        return Ok(());
    }

    // Gap: gap-x-*, gap-y-*, gap-*
    if let Some(rest) = token.strip_prefix("gap-x-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(token))?;
        style.gap_x = Some(v);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("gap-y-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(token))?;
        style.gap_y = Some(v);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("gap-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(token))?;
        style.gap_x = Some(v);
        style.gap_y = Some(v);
        return Ok(());
    }

    // Sizing: min-w-*, max-w-*, min-h-*, max-h-*, w-*, h-*, size-*
    if let Some(rest) = token.strip_prefix("min-w-") {
        let len = parse_size_length(rest, false).ok_or_else(|| ParseError::unknown(token))?;
        style.min_width = Some(len);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("max-w-") {
        let len = parse_size_length(rest, true).ok_or_else(|| ParseError::unknown(token))?;
        style.max_width = Some(len);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("min-h-") {
        let len = parse_size_length(rest, false).ok_or_else(|| ParseError::unknown(token))?;
        style.min_height = Some(len);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("max-h-") {
        let len = parse_size_length(rest, true).ok_or_else(|| ParseError::unknown(token))?;
        style.max_height = Some(len);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("w-") {
        let len = parse_size_length(rest, false).ok_or_else(|| ParseError::unknown(token))?;
        style.width = Some(len);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("h-") {
        let len = parse_size_length(rest, false).ok_or_else(|| ParseError::unknown(token))?;
        style.height = Some(len);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("size-") {
        let len = parse_size_length(rest, false).ok_or_else(|| ParseError::unknown(token))?;
        style.width = Some(len);
        style.height = Some(len);
        return Ok(());
    }

    // Background color: bg-*
    if let Some(rest) = token.strip_prefix("bg-") {
        let color = parse_color_token(rest).ok_or_else(|| ParseError::unknown(token))?;
        style.bg = Some(color);
        return Ok(());
    }

    // Opacity: opacity-*
    if let Some(rest) = token.strip_prefix("opacity-") {
        let op = parse_opacity(rest).ok_or_else(|| ParseError::unknown(token))?;
        style.opacity = Some(op);
        return Ok(());
    }

    // Border width & color: border-*
    if let Some(rest) = token.strip_prefix("border-") {
        if let Some(w) = parse_border_width(rest) {
            style.border_width = Some(w);
            return Ok(());
        }
        if let Some(color) = parse_color_token(rest) {
            style.border_color = Some(color);
            return Ok(());
        }
        return Err(ParseError::unknown(token));
    }

    // Border radius: rounded-*
    if let Some(rest) = token.strip_prefix("rounded-") {
        let r = parse_border_radius(rest).ok_or_else(|| ParseError::unknown(token))?;
        style.border_radius = Some(r);
        return Ok(());
    }

    // Typography: text-* (size or color)
    if let Some(rest) = token.strip_prefix("text-") {
        if let Some(sz) = parse_font_size(rest) {
            style.font_size = Some(sz);
            return Ok(());
        }
        if let Some(color) = parse_color_token(rest) {
            style.text_color = Some(color);
            return Ok(());
        }
        return Err(ParseError::unknown(token));
    }

    // Shadows: shadow-*
    if let Some(rest) = token.strip_prefix("shadow-") {
        let sh = parse_shadow(rest).ok_or_else(|| ParseError::unknown(token))?;
        style.shadow = Some(sh);
        return Ok(());
    }

    Err(ParseError::unknown(token))
}

/// Parses a Tailwind spacing scale token or arbitrary `[Npx]` value into pixels (`1 = 4px`).
pub fn parse_spacing_value(token: &str) -> Option<f32> {
    if let Some(px) = parse_arbitrary_px(token) {
        return Some(px);
    }
    let units: f32 = match token {
        "0" => 0.0,
        "0.5" => 0.5,
        "1" => 1.0,
        "1.5" => 1.5,
        "2" => 2.0,
        "2.5" => 2.5,
        "3" => 3.0,
        "3.5" => 3.5,
        "4" => 4.0,
        "5" => 5.0,
        "6" => 6.0,
        "7" => 7.0,
        "8" => 8.0,
        "9" => 9.0,
        "10" => 10.0,
        "11" => 11.0,
        "12" => 12.0,
        "14" => 14.0,
        "16" => 16.0,
        "20" => 20.0,
        "24" => 24.0,
        "28" => 28.0,
        "32" => 32.0,
        "36" => 36.0,
        "40" => 40.0,
        "44" => 44.0,
        "48" => 48.0,
        "52" => 52.0,
        "56" => 56.0,
        "60" => 60.0,
        "64" => 64.0,
        "72" => 72.0,
        "80" => 80.0,
        "96" => 96.0,
        _ => return None,
    };
    Some(units * 4.0)
}

fn parse_size_length(token: &str, allow_max_presets: bool) -> Option<IssLength> {
    match token {
        "full" => return Some(IssLength::Full),
        "auto" => return Some(IssLength::Auto),
        "1/2" => return Some(IssLength::Fraction(1, 2)),
        "1/3" => return Some(IssLength::Fraction(1, 3)),
        "2/3" => return Some(IssLength::Fraction(2, 3)),
        "1/4" => return Some(IssLength::Fraction(1, 4)),
        "3/4" => return Some(IssLength::Fraction(3, 4)),
        _ => {}
    }

    if allow_max_presets {
        let preset_px = match token {
            "none" => return Some(IssLength::Auto),
            "xs" => Some(320.0),
            "sm" => Some(384.0),
            "md" => Some(448.0),
            "lg" => Some(512.0),
            "xl" => Some(576.0),
            "2xl" => Some(672.0),
            "3xl" => Some(768.0),
            "4xl" => Some(896.0),
            "5xl" => Some(1024.0),
            "6xl" => Some(1152.0),
            "7xl" => Some(1280.0),
            _ => None,
        };
        if let Some(px) = preset_px {
            return Some(IssLength::Px(px));
        }
    }

    parse_spacing_value(token).map(IssLength::Px)
}

fn parse_arbitrary_px(token: &str) -> Option<f32> {
    let inner = token.strip_prefix('[')?.strip_suffix(']')?;
    let num_str = inner.strip_suffix("px")?;
    let v: f32 = num_str.parse().ok()?;
    if v.is_finite() && v >= 0.0 {
        Some(v)
    } else {
        None
    }
}

fn parse_border_width(token: &str) -> Option<f32> {
    if let Some(px) = parse_arbitrary_px(token) {
        return Some(px);
    }
    match token {
        "0" => Some(0.0),
        "2" => Some(2.0),
        "4" => Some(4.0),
        "8" => Some(8.0),
        _ => None,
    }
}

fn parse_border_radius(token: &str) -> Option<f32> {
    if let Some(px) = parse_arbitrary_px(token) {
        return Some(px);
    }
    match token {
        "none" => Some(0.0),
        "xs" => Some(2.0),
        "sm" => Some(4.0),
        "md" => Some(6.0),
        "lg" => Some(8.0),
        "xl" => Some(12.0),
        "2xl" => Some(16.0),
        "3xl" => Some(24.0),
        "full" => Some(9999.0),
        _ => None,
    }
}

fn parse_font_size(token: &str) -> Option<f32> {
    if let Some(px) = parse_arbitrary_px(token) {
        return Some(px);
    }
    match token {
        "xs" => Some(12.0),
        "sm" => Some(14.0),
        "base" => Some(16.0),
        "lg" => Some(18.0),
        "xl" => Some(20.0),
        "2xl" => Some(24.0),
        "3xl" => Some(30.0),
        _ => None,
    }
}

fn parse_shadow(token: &str) -> Option<ShadowPreset> {
    match token {
        "none" => Some(ShadowPreset::None),
        "xs" => Some(ShadowPreset::Xs),
        "sm" => Some(ShadowPreset::Sm),
        "md" => Some(ShadowPreset::Md),
        "lg" => Some(ShadowPreset::Lg),
        "xl" => Some(ShadowPreset::Xl),
        _ => None,
    }
}

fn parse_opacity(token: &str) -> Option<f32> {
    let pct: u8 = token.parse().ok()?;
    if pct <= 100 {
        Some((pct as f32) / 100.0)
    } else {
        None
    }
}
