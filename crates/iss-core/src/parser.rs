//! Strict Tailwind CSS v4 utility class parser.
//!
//! Also supports strictly opt-in **ISS Desktop Extensions** (`glass-sheet-dark/light`,
//! `glass-sidebar`, `glass-pane-dark/light`, `glass-card-dark/light`, `glass-input-dark/light`)
//! calibrated for `wgpu` linear-sRGB compositing.

use std::fmt;

use crate::color::{parse_color_token, IssColor};
use crate::style::{
    AlignItems, FlexDirection, FontFamily, FontWeight, IssLength, IssStyle, JustifyContent,
    LineHeight, Overflow, ShadowPreset, StateStyle, TextAlign,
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
    if token == "ring" {
        state.ring_width = Some(1.0);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("ring-") {
        if let Some(w) = parse_ring_width(rest) {
            state.ring_width = Some(w);
            return Ok(());
        }
        if let Some(color) = parse_color_token(rest) {
            state.ring_color = Some(color);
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

/// Applies ISS Desktop Extension glass presets (calibrated for `wgpu` linear-sRGB compositing).
pub(crate) fn apply_glass_preset(style: &mut IssStyle, preset: &str) -> bool {
    match preset {
        "glass-sheet-dark" => {
            style.bg = Some(IssColor::rgba(8, 10, 18, 143)); // 0.56 linear
            true
        }
        "glass-sheet-light" => {
            style.bg = Some(IssColor::rgba(255, 255, 255, 6)); // 0.025 linear
            true
        }
        "glass-sidebar" => {
            style.bg = Some(IssColor::rgba(4, 6, 14, 87)); // 0.34 linear
            style.border_radius = Some(16.0);
            true
        }
        "glass-pane-dark" => {
            style.bg = Some(IssColor::rgba(220, 228, 255, 8)); // 0.032 linear
            style.border_radius = Some(16.0);
            true
        }
        "glass-pane-light" => {
            style.bg = Some(IssColor::rgba(255, 255, 255, 29)); // 0.115 linear
            style.border_radius = Some(16.0);
            true
        }
        "glass-card-dark" => {
            style.bg = Some(IssColor::rgba(220, 228, 255, 10)); // 0.038 linear
            style.border_width = Some(1.0);
            style.border_color = Some(IssColor::rgba(255, 255, 255, 26)); // 0.10 hairline
            style.border_radius = Some(12.0);
            true
        }
        "glass-card-light" => {
            style.bg = Some(IssColor::rgba(255, 255, 255, 36)); // 0.14 linear
            style.border_width = Some(1.0);
            style.border_color = Some(IssColor::rgba(20, 20, 26, 23)); // 0.09 hairline
            style.border_radius = Some(12.0);
            true
        }
        "glass-input-dark" => {
            style.bg = Some(IssColor::rgba(6, 8, 14, 87)); // 0.34 linear
            style.border_width = Some(1.0);
            style.border_color = Some(IssColor::rgba(255, 255, 255, 36)); // 0.14
            style.border_radius = Some(10.0);
            style.text_color = Some(IssColor::rgba(245, 245, 248, 255));
            style.hover.bg = Some(IssColor::rgba(6, 8, 14, 107)); // 0.42
            style.hover.border_color = Some(IssColor::rgba(255, 255, 255, 56)); // 0.22
            style.focus.bg = Some(IssColor::rgba(6, 8, 14, 122)); // 0.48
            style.focus.border_width = Some(1.25);
            style.focus.border_color = Some(IssColor::rgba(245, 224, 39, 166)); // 0.65
            style.disabled.bg = Some(IssColor::rgba(6, 8, 14, 56)); // 0.22
            style.disabled.border_color = Some(IssColor::rgba(255, 255, 255, 20)); // 0.08
            true
        }
        "glass-input-light" => {
            style.bg = Some(IssColor::rgba(255, 255, 255, 46)); // 0.18 linear
            style.border_width = Some(1.0);
            style.border_color = Some(IssColor::rgba(20, 20, 26, 31)); // 0.12
            style.border_radius = Some(10.0);
            style.text_color = Some(IssColor::rgba(20, 20, 26, 255));
            style.hover.bg = Some(IssColor::rgba(255, 255, 255, 71)); // 0.28
            style.hover.border_color = Some(IssColor::rgba(20, 20, 26, 46)); // 0.18
            style.focus.bg = Some(IssColor::rgba(255, 255, 255, 92)); // 0.36
            style.focus.border_color = Some(IssColor::rgba(20, 20, 26, 66)); // 0.26
            style.disabled.bg = Some(IssColor::rgba(255, 255, 255, 31)); // 0.12
            style.disabled.border_color = Some(IssColor::rgba(20, 20, 26, 20)); // 0.08
            true
        }
        _ => false,
    }
}

fn apply_base_token(style: &mut IssStyle, token: &str) -> Result<(), ParseError> {
    // ISS Desktop Glass Extensions (opt-in)
    if token.starts_with("glass-") && apply_glass_preset(style, token) {
        return Ok(());
    }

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
        "grid" => {
            style.display_grid = true;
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
        "mx-auto" => {
            style.margin_x_auto = true;
            style.margin_left = None;
            style.margin_right = None;
            return Ok(());
        }
        "overflow-hidden" => {
            style.overflow_x = Some(Overflow::Hidden);
            style.overflow_y = Some(Overflow::Hidden);
            return Ok(());
        }
        "overflow-visible" => {
            style.overflow_x = Some(Overflow::Visible);
            style.overflow_y = Some(Overflow::Visible);
            return Ok(());
        }
        "overflow-auto" => {
            style.overflow_x = Some(Overflow::Auto);
            style.overflow_y = Some(Overflow::Auto);
            return Ok(());
        }
        "overflow-x-auto" => {
            style.overflow_x = Some(Overflow::Auto);
            return Ok(());
        }
        "overflow-y-auto" => {
            style.overflow_y = Some(Overflow::Auto);
            return Ok(());
        }
        "overflow-x-hidden" => {
            style.overflow_x = Some(Overflow::Hidden);
            return Ok(());
        }
        "overflow-y-hidden" => {
            style.overflow_y = Some(Overflow::Hidden);
            return Ok(());
        }
        "border" => {
            style.border_width = Some(1.0);
            return Ok(());
        }
        "ring" => {
            style.ring_width = Some(1.0);
            return Ok(());
        }
        "divide-y" => {
            style.divide_y = Some(1.0);
            return Ok(());
        }
        "divide-x" => {
            style.divide_x = Some(1.0);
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
        "font-sans" => {
            style.font_family = Some(FontFamily::Sans);
            return Ok(());
        }
        "font-mono" => {
            style.font_family = Some(FontFamily::Mono);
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
        "whitespace-nowrap" => {
            style.whitespace_nowrap = true;
            return Ok(());
        }
        "truncate" => {
            style.truncate = true;
            style.whitespace_nowrap = true;
            return Ok(());
        }
        _ => {}
    }

    // Grid columns: grid-cols-1..6
    if let Some(rest) = token.strip_prefix("grid-cols-") {
        let cols: u8 = rest.parse().map_err(|_| ParseError::unknown(token))?;
        if (1..=6).contains(&cols) {
            style.display_grid = true;
            style.grid_cols = Some(cols);
            return Ok(());
        }
        return Err(ParseError::unknown(token));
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

    // Margin: m-*, mx-*, my-*, mt-*, mr-*, mb-*, ml-*
    if let Some(rest) = token.strip_prefix("m-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(token))?;
        style.margin_top = Some(v);
        style.margin_right = Some(v);
        style.margin_bottom = Some(v);
        style.margin_left = Some(v);
        style.margin_x_auto = false;
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("mx-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(token))?;
        style.margin_left = Some(v);
        style.margin_right = Some(v);
        style.margin_x_auto = false;
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("my-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(token))?;
        style.margin_top = Some(v);
        style.margin_bottom = Some(v);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("mt-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(token))?;
        style.margin_top = Some(v);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("mr-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(token))?;
        style.margin_right = Some(v);
        style.margin_x_auto = false;
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("mb-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(token))?;
        style.margin_bottom = Some(v);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("ml-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(token))?;
        style.margin_left = Some(v);
        style.margin_x_auto = false;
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

    // Ring width & color: ring-*
    if let Some(rest) = token.strip_prefix("ring-") {
        if let Some(w) = parse_ring_width(rest) {
            style.ring_width = Some(w);
            return Ok(());
        }
        if let Some(color) = parse_color_token(rest) {
            style.ring_color = Some(color);
            return Ok(());
        }
        return Err(ParseError::unknown(token));
    }

    // Dividers: divide-y-*, divide-x-*, divide-<color>
    if let Some(rest) = token.strip_prefix("divide-y-") {
        let w = parse_border_width(rest).ok_or_else(|| ParseError::unknown(token))?;
        style.divide_y = Some(w);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("divide-x-") {
        let w = parse_border_width(rest).ok_or_else(|| ParseError::unknown(token))?;
        style.divide_x = Some(w);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("divide-") {
        let color = parse_color_token(rest).ok_or_else(|| ParseError::unknown(token))?;
        style.divide_color = Some(color);
        return Ok(());
    }

    // Border radius: rounded-*
    if let Some(rest) = token.strip_prefix("rounded-") {
        let r = parse_border_radius(rest).ok_or_else(|| ParseError::unknown(token))?;
        style.border_radius = Some(r);
        return Ok(());
    }

    // Line-height: leading-*
    if let Some(rest) = token.strip_prefix("leading-") {
        let lh = parse_line_height(rest).ok_or_else(|| ParseError::unknown(token))?;
        style.line_height = Some(lh);
        return Ok(());
    }

    // Typography: text-* (size+paired line-height or color)
    if let Some(rest) = token.strip_prefix("text-") {
        if let Some((sz, paired_lh)) = parse_font_size(rest) {
            style.font_size = Some(sz);
            style.paired_line_height = paired_lh;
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

fn parse_arbitrary_number(token: &str) -> Option<f32> {
    let inner = token.strip_prefix('[')?.strip_suffix(']')?;
    let v: f32 = inner.parse().ok()?;
    if v.is_finite() && v > 0.0 {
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

fn parse_ring_width(token: &str) -> Option<f32> {
    if let Some(px) = parse_arbitrary_px(token) {
        return Some(px);
    }
    match token {
        "0" => Some(0.0),
        "1" => Some(1.0),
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

/// Returns `(font_size_px, paired_line_height_px)` per official Tailwind CSS v4 typography scale.
fn parse_font_size(token: &str) -> Option<(f32, Option<f32>)> {
    if let Some(px) = parse_arbitrary_px(token) {
        return Some((px, None));
    }
    match token {
        "xs" => Some((12.0, Some(16.0))),
        "sm" => Some((14.0, Some(20.0))),
        "base" => Some((16.0, Some(24.0))),
        "lg" => Some((18.0, Some(28.0))),
        "xl" => Some((20.0, Some(28.0))),
        "2xl" => Some((24.0, Some(32.0))),
        "3xl" => Some((30.0, Some(36.0))),
        _ => None,
    }
}

/// Parses Tailwind CSS v4 `leading-*` utilities.
fn parse_line_height(token: &str) -> Option<LineHeight> {
    if let Some(px) = parse_arbitrary_px(token) {
        return Some(LineHeight::Absolute(px));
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
        "3" => Some(LineHeight::Absolute(12.0)),
        "4" => Some(LineHeight::Absolute(16.0)),
        "5" => Some(LineHeight::Absolute(20.0)),
        "6" => Some(LineHeight::Absolute(24.0)),
        "7" => Some(LineHeight::Absolute(28.0)),
        "8" => Some(LineHeight::Absolute(32.0)),
        "9" => Some(LineHeight::Absolute(36.0)),
        "10" => Some(LineHeight::Absolute(40.0)),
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
