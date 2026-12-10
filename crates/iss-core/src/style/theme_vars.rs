//! Out-of-line Tailwind CSS v4 theme-variable bindings ([`ThemeVarTarget`], [`ThemeVarPayload`],
//! [`ThemeVarBinding`]) and live resolution against [`crate::theme::IssTheme`].
//!
//! Stored strictly inside [`super::StaticDeclBundle`] / [`super::OwnedDeclSet`]
//! behind [`super::DeclStorage`] so non-themed styles pay **0 extra bytes** and **0 ns**
//! runtime overhead (`FeatureFlags::HAS_THEME_TOKENS` single-bit fast skip).

use crate::color::IssColor;
use crate::theme::{
    fnv1a_32, parse_theme_color_str, parse_theme_cubic_bezier, parse_theme_length_px,
    parse_theme_length_px_strict, parse_theme_shadow_str, split_balanced_var_expr, IssTheme,
    ThemeValue,
};
use super::*;

/// Target CSS property slot bound to a dynamic Tailwind CSS v4 theme variable
/// (`(--var)`, `(--var)/alpha`, `[var(--var)]`, or `[var(--var, fallback)]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ThemeVarTarget {
    // Colors
    Bg = 1,
    TextColor = 2,
    BorderColor = 3,
    /// `mask`: bit0=top, bit1=right, bit2=bottom, bit3=left.
    BorderSideColor = 4,
    /// `mask`: bit0=inline-start, bit1=inline-end.
    BorderSideColorLogical = 5,
    OutlineColor = 6,
    RingColor = 7,
    InsetRingColor = 8,
    DecorationColor = 9,
    BgFromColor = 10,
    BgViaColor = 11,
    BgToColor = 12,
    ShadowColor = 13,
    InsetShadowColor = 14,
    TextShadowColor = 15,
    DropShadowColor = 16,
    SvgFill = 17,
    SvgStroke = 18,
    AccentColor = 19,
    CaretColor = 20,
    ScrollbarThumb = 21,
    ScrollbarTrack = 22,
    DivideColor = 23,

    // Spacing & Sizing
    /// `mask`: bit0=top, bit1=right, bit2=bottom, bit3=left.
    Pad = 30,
    /// `mask`: bit0=inline-start, bit1=inline-end.
    PadLogical = 31,
    /// `mask`: bit0=top, bit1=right, bit2=bottom, bit3=left.
    Margin = 32,
    /// `mask`: bit0=inline-start, bit1=inline-end.
    MarginLogical = 33,
    /// `mask`: bit0=x, bit1=y.
    Gap = 34,
    Width = 35,
    Height = 36,
    MinWidth = 37,
    MaxWidth = 38,
    MinHeight = 39,
    MaxHeight = 40,
    InlineSize = 41,
    MinInlineSize = 42,
    MaxInlineSize = 43,
    BlockSize = 44,
    MinBlockSize = 45,
    MaxBlockSize = 46,

    // Radius & Border width
    /// `mask`: bit0=TL, bit1=TR, bit2=BR, bit3=BL.
    BorderRadius = 50,
    /// `mask`: bit0=SS, bit1=SE, bit2=EE, bit3=ES.
    BorderRadiusLogical = 51,
    /// `mask`: bit0=top, bit1=right, bit2=bottom, bit3=left.
    BorderWidth = 52,
    /// `mask`: bit0=inline-start, bit1=inline-end.
    BorderWidthLogical = 53,

    // Typography & Fonts
    FontFamily = 60,
    FontSize = 61,
    LineHeight = 62,
    LetterSpacing = 63,

    // Effects & Motion
    BoxShadow = 70,
    TransitionTiming = 71,
}

impl ThemeVarTarget {
    /// Exhaustive canonical [`PropertyOrder`] for a theme-variable target slot and side mask.
    #[inline]
    pub const fn property_order(self, mask: u8) -> PropertyOrder {
        use PropertyOrder as P;
        match self {
            Self::Bg => P::BG_COLOR,
            Self::TextColor | Self::DecorationColor | Self::FontFamily | Self::LetterSpacing => {
                P::TYPO_PROP
            }
            Self::BorderColor => P::BORDER_COLOR_ALL,
            Self::BorderSideColor => {
                if (mask & 0x0F).count_ones() == 2 {
                    P::BORDER_COLOR_AXIS
                } else {
                    P::BORDER_COLOR_SIDE
                }
            }
            Self::BorderSideColorLogical => {
                if (mask & 0b11) == 0b11 {
                    P::BORDER_COLOR_AXIS
                } else {
                    P::BORDER_COLOR_SIDE
                }
            }
            Self::OutlineColor => P::OUTLINE_LONGHAND,
            Self::RingColor | Self::InsetRingColor => P::RING,
            Self::BgFromColor | Self::BgViaColor | Self::BgToColor => P::BG_GRAD_STOP,
            Self::ShadowColor | Self::BoxShadow => P::SHADOW,
            Self::InsetShadowColor => P::INSET_SHADOW,
            Self::TextShadowColor => P::TEXT_SHADOW,
            Self::DropShadowColor => P::FILTER,
            Self::SvgFill | Self::SvgStroke => P::SVG,
            Self::AccentColor
            | Self::CaretColor
            | Self::ScrollbarThumb
            | Self::ScrollbarTrack => P::INTERACTIVITY,
            Self::DivideColor => P::DIVIDE,
            Self::Pad => match (mask & 0x0F).count_ones() {
                4 => P::PADDING_ALL,
                2 => P::PADDING_AXIS,
                _ => P::PADDING_SIDE,
            },
            Self::PadLogical => {
                if (mask & 0b11) == 0b11 {
                    P::PADDING_AXIS
                } else {
                    P::PADDING_SIDE
                }
            }
            Self::Margin => match (mask & 0x0F).count_ones() {
                4 => P::MARGIN_ALL,
                2 => P::MARGIN_AXIS,
                _ => P::MARGIN_SIDE,
            },
            Self::MarginLogical => {
                if (mask & 0b11) == 0b11 {
                    P::MARGIN_AXIS
                } else {
                    P::MARGIN_SIDE
                }
            }
            Self::Gap => {
                if (mask & 0b11) == 0b11 {
                    P::GAP_ALL
                } else {
                    P::GAP_AXIS
                }
            }
            Self::Width | Self::Height | Self::InlineSize | Self::BlockSize => P::SIZE_AXIS,
            Self::MinWidth
            | Self::MaxWidth
            | Self::MinHeight
            | Self::MaxHeight
            | Self::MinInlineSize
            | Self::MaxInlineSize
            | Self::MinBlockSize
            | Self::MaxBlockSize => P::SIZE_BOUNDS,
            Self::BorderRadius | Self::BorderRadiusLogical => match (mask & 0x0F).count_ones() {
                4 => P::RADIUS_ALL,
                2 => P::RADIUS_SIDE,
                _ => P::RADIUS_CORNER,
            },
            Self::BorderWidth => match (mask & 0x0F).count_ones() {
                4 => P::BORDER_WIDTH_ALL,
                2 => P::BORDER_WIDTH_AXIS,
                _ => P::BORDER_WIDTH_SIDE,
            },
            Self::BorderWidthLogical => {
                if (mask & 0b11) == 0b11 {
                    P::BORDER_WIDTH_AXIS
                } else {
                    P::BORDER_WIDTH_SIDE
                }
            }
            Self::FontSize => P::FONT_SIZE,
            Self::LineHeight => P::LINE_HEIGHT,
            Self::TransitionTiming => P::MOTION,
        }
    }

    /// Returns `true` when this target writes direction-sensitive logical inline edges/corners.
    #[inline]
    pub const fn is_logical(self) -> bool {
        matches!(
            self,
            Self::PadLogical
                | Self::MarginLogical
                | Self::BorderSideColorLogical
                | Self::BorderRadiusLogical
                | Self::BorderWidthLogical
        )
    }
}

#[inline]
const fn fnv1a_32_inline40(s: &InlineStr<40>) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    let mut i = 0usize;
    let n = s.len as usize;
    while i < n {
        hash ^= s.bytes[i] as u32;
        hash = hash.wrapping_mul(0x0100_0193);
        i += 1;
    }
    hash
}

/// Condition-free theme-variable payload stored in a style's `theme_vars` side table and
/// referenced by `Decl::theme_idx` (`1`-based).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThemeVarPayload {
    pub target: ThemeVarTarget,
    pub mask: u8,
    pub negate: bool,
    pub alpha: OptF32,
    pub var_hash: u32,
    pub var_name: InlineStr<40>,
    pub fallback: InlineStr<52>,
}

impl ThemeVarPayload {
    /// Creates a theme-variable payload with precomputed FNV-1a hash.
    #[inline]
    pub const fn new(
        target: ThemeVarTarget,
        mask: u8,
        negate: bool,
        alpha: OptF32,
        var_name: InlineStr<40>,
        fallback: InlineStr<52>,
    ) -> Self {
        let var_hash = fnv1a_32_inline40(&var_name);
        Self {
            target,
            mask,
            negate,
            alpha,
            var_hash,
            var_name,
            fallback,
        }
    }

    #[inline]
    pub const fn from_binding(b: &ThemeVarBinding) -> Self {
        Self {
            target: b.target,
            mask: b.mask,
            negate: b.negate,
            alpha: b.alpha,
            var_hash: b.var_hash,
            var_name: b.var_name,
            fallback: b.fallback,
        }
    }

    #[inline]
    pub const fn to_binding(self, key: VariantKey, chain: SelectorChain) -> ThemeVarBinding {
        ThemeVarBinding {
            key,
            chain,
            target: self.target,
            mask: self.mask,
            negate: self.negate,
            alpha: self.alpha,
            var_hash: self.var_hash,
            var_name: self.var_name,
            fallback: self.fallback,
        }
    }

    #[inline]
    pub const fn property_order(&self) -> PropertyOrder {
        self.target.property_order(self.mask)
    }

    #[inline]
    pub const fn is_logical(&self) -> bool {
        self.target.is_logical()
    }

    #[inline]
    pub fn var_name_str(&self) -> &str {
        self.var_name.as_str()
    }

    #[inline]
    pub fn fallback_str(&self) -> Option<&str> {
        let s = self.fallback.as_str();
        if s.is_empty() { None } else { Some(s) }
    }

    /// Formats the CSS `var(--name)` or `var(--name, fallback)` expression (wrapping with
    /// Tailwind v4 `color-mix(in oklab, ..., <pct>%, transparent)` when an alpha modifier is set).
    pub fn to_css_expr(&self) -> String {
        let base_var = match self.fallback_str() {
            Some(fb) => format!("var({}, {fb})", self.var_name_str()),
            None => format!("var({})", self.var_name_str()),
        };
        if let Some(a) = self.alpha.get() {
            let pct = a * 100.0;
            let pct_str = if (pct - pct.round()).abs() < 1e-3 {
                format!("{}%", pct.round() as i32)
            } else {
                let s = format!("{pct:.2}");
                format!("{}%", s.trim_end_matches('0').trim_end_matches('.'))
            };
            format!("color-mix(in oklab, {base_var} {pct_str}, transparent)")
        } else if self.negate {
            format!("calc({base_var} * -1)")
        } else {
            base_var
        }
    }
}

/// Compact, `Copy`, `.rodata`-compatible theme-variable binding entry (`<= 256 B`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThemeVarBinding {
    pub key: VariantKey,
    pub chain: SelectorChain,
    pub target: ThemeVarTarget,
    pub mask: u8,
    pub negate: bool,
    pub alpha: OptF32,
    pub var_hash: u32,
    pub var_name: InlineStr<40>,
    pub fallback: InlineStr<52>,
}

impl ThemeVarBinding {
    /// Creates an unconditional base theme-variable binding with precomputed FNV-1a hash.
    #[inline]
    pub const fn new(
        target: ThemeVarTarget,
        mask: u8,
        negate: bool,
        alpha: OptF32,
        var_name: InlineStr<40>,
        fallback: InlineStr<52>,
    ) -> Self {
        let var_hash = fnv1a_32_inline40(&var_name);
        Self {
            key: VariantKey::BASE,
            chain: SelectorChain::EMPTY,
            target,
            mask,
            negate,
            alpha,
            var_hash,
            var_name,
            fallback,
        }
    }

    #[inline]
    pub const fn with_variant(mut self, key: VariantKey, chain: SelectorChain) -> Self {
        self.key = key;
        self.chain = chain;
        self
    }

    #[inline]
    pub fn var_name_str(&self) -> &str {
        self.var_name.as_str()
    }

    #[inline]
    pub fn fallback_str(&self) -> Option<&str> {
        let s = self.fallback.as_str();
        if s.is_empty() { None } else { Some(s) }
    }

    /// Formats the CSS `var(--name)` or `var(--name, fallback)` expression (wrapping with
    /// Tailwind v4 `color-mix(in oklab, ..., <pct>%, transparent)` when an alpha modifier is set).
    pub fn to_css_expr(&self) -> String {
        let base_var = match self.fallback_str() {
            Some(fb) => format!("var({}, {fb})", self.var_name_str()),
            None => format!("var({})", self.var_name_str()),
        };
        if let Some(a) = self.alpha.get() {
            let pct = a * 100.0;
            let pct_str = if (pct - pct.round()).abs() < 1e-3 {
                format!("{}%", pct.round() as i32)
            } else {
                let s = format!("{pct:.2}");
                format!("{}%", s.trim_end_matches('0').trim_end_matches('.'))
            };
            format!("color-mix(in oklab, {base_var} {pct_str}, transparent)")
        } else if self.negate {
            format!("calc({base_var} * -1)")
        } else {
            base_var
        }
    }
}

/// Zero-allocation resolved token result from walking a theme stack and any nested
/// `var(--a, var(--b, fallback))` or custom-property-to-custom-property chains.
enum ResolvedToken<'a> {
    Value(&'a ThemeValue),
    SpacingBase(f32),
    Literal(&'a str),
}

const MAX_VAR_CHAIN_DEPTH: u8 = 8;

/// Resolves a CSS custom property reference (including nested `var(--a, var(--b, fallback))`
/// chains and `--alias: var(--other)` references) against `themes` (outermost first, innermost
/// last) with zero heap allocations and cycle protection per W3C CSS Custom Properties Level 1.
#[inline]
fn resolve_var_token_bytes<'a>(
    themes: &'a [&'a IssTheme],
    hash: u32,
    var_bytes: &[u8],
    fallback: &'a InlineStr<52>,
    depth: u8,
) -> Option<ResolvedToken<'a>> {
    if depth >= MAX_VAR_CHAIN_DEPTH {
        return None;
    }
    // Fast path for the 99% single-theme case (avoids slice reverse iterator).
    if let [single] = themes {
        if let Some(val) = single.get_by_hash_bytes(hash, var_bytes) {
            if let ThemeValue::Raw(raw_s) = val {
                if let Some((next_var, next_fb)) = split_balanced_var_expr(raw_s) {
                    let next_hash = fnv1a_32(next_var.as_bytes());
                    if let Some(resolved) =
                        resolve_var_token_str(themes, next_hash, next_var, next_fb, depth + 1)
                    {
                        return Some(resolved);
                    }
                    // Fall through to caller fallback below.
                    return resolve_inline_fallback(themes, fallback, depth);
                }
            }
            return Some(ResolvedToken::Value(val));
        }
        if var_bytes == b"--spacing" {
            return Some(ResolvedToken::SpacingBase(single.spacing_base_px()));
        }
        return resolve_inline_fallback(themes, fallback, depth);
    }

    for t in themes.iter().rev() {
        if let Some(val) = t.get_by_hash_bytes(hash, var_bytes) {
            if let ThemeValue::Raw(raw_s) = val {
                if let Some((next_var, next_fb)) = split_balanced_var_expr(raw_s) {
                    let next_hash = fnv1a_32(next_var.as_bytes());
                    if let Some(resolved) =
                        resolve_var_token_str(themes, next_hash, next_var, next_fb, depth + 1)
                    {
                        return Some(resolved);
                    }
                    break;
                }
            }
            return Some(ResolvedToken::Value(val));
        }
        if var_bytes == b"--spacing" {
            return Some(ResolvedToken::SpacingBase(t.spacing_base_px()));
        }
    }
    resolve_inline_fallback(themes, fallback, depth)
}

#[inline]
fn resolve_inline_fallback<'a>(
    themes: &'a [&'a IssTheme],
    fallback: &'a InlineStr<52>,
    depth: u8,
) -> Option<ResolvedToken<'a>> {
    if fallback.is_empty() {
        return None;
    }
    let fb = fallback.as_str();
    if fb.starts_with("var(") {
        if let Some((next_var, next_fb)) = split_balanced_var_expr(fb) {
            let next_hash = fnv1a_32(next_var.as_bytes());
            return resolve_var_token_str(themes, next_hash, next_var, next_fb, depth + 1);
        }
    }
    Some(ResolvedToken::Literal(fb))
}

fn resolve_var_token_str<'a>(
    themes: &'a [&'a IssTheme],
    hash: u32,
    var_name: &str,
    fallback: Option<&'a str>,
    depth: u8,
) -> Option<ResolvedToken<'a>> {
    if depth >= MAX_VAR_CHAIN_DEPTH {
        return None;
    }
    let var_bytes = var_name.as_bytes();
    for t in themes.iter().rev() {
        if let Some(val) = t.get_by_hash_bytes(hash, var_bytes) {
            if let ThemeValue::Raw(raw_s) = val {
                if let Some((next_var, next_fb)) = split_balanced_var_expr(raw_s) {
                    let next_hash = fnv1a_32(next_var.as_bytes());
                    if let Some(resolved) =
                        resolve_var_token_str(themes, next_hash, next_var, next_fb, depth + 1)
                    {
                        return Some(resolved);
                    }
                    break;
                }
            }
            return Some(ResolvedToken::Value(val));
        }
        if var_bytes == b"--spacing" {
            return Some(ResolvedToken::SpacingBase(t.spacing_base_px()));
        }
    }
    let fb = fallback?;
    if fb.is_empty() {
        return None;
    }
    if fb.starts_with("var(") {
        if let Some((next_var, next_fb)) = split_balanced_var_expr(fb) {
            let next_hash = fnv1a_32(next_var.as_bytes());
            return resolve_var_token_str(themes, next_hash, next_var, next_fb, depth + 1);
        }
    }
    Some(ResolvedToken::Literal(fb))
}

#[inline]
fn lookup_color(themes: &[&IssTheme], binding: &ThemeVarPayload) -> Option<IssColor> {
    let base = match resolve_var_token_bytes(
        themes,
        binding.var_hash,
        binding.var_name.as_bytes(),
        &binding.fallback,
        0,
    )? {
        ResolvedToken::Value(v) => v.as_color()?,
        ResolvedToken::Literal(fb) => parse_theme_color_str(fb)?,
        ResolvedToken::SpacingBase(_) => return None,
    };
    Some(match binding.alpha.get() {
        Some(a) => base.with_opacity(a),
        None => base,
    })
}

#[inline]
fn lookup_px(themes: &[&IssTheme], binding: &ThemeVarPayload) -> Option<f32> {
    let v = match resolve_var_token_bytes(
        themes,
        binding.var_hash,
        binding.var_name.as_bytes(),
        &binding.fallback,
        0,
    )? {
        ResolvedToken::Value(val) => val.as_px()?,
        ResolvedToken::SpacingBase(px) => px,
        ResolvedToken::Literal(fb) => parse_theme_length_px(fb)?,
    };
    Some(if binding.negate { -v } else { v })
}

fn lookup_line_height(themes: &[&IssTheme], binding: &ThemeVarPayload) -> Option<LineHeight> {
    match resolve_var_token_bytes(
        themes,
        binding.var_hash,
        binding.var_name.as_bytes(),
        &binding.fallback,
        0,
    )? {
        ResolvedToken::Value(ThemeValue::Number(n)) => Some(LineHeight::Relative(*n)),
        ResolvedToken::Value(ThemeValue::LengthPx(px)) => Some(LineHeight::Absolute(*px)),
        ResolvedToken::SpacingBase(px) => Some(LineHeight::Absolute(px)),
        ResolvedToken::Value(ThemeValue::Raw(s)) => parse_line_height_str(s),
        ResolvedToken::Literal(fb) => parse_line_height_str(fb),
        _ => None,
    }
}

fn parse_line_height_str(raw: &str) -> Option<LineHeight> {
    if let Some(px) = parse_theme_length_px_strict(raw) {
        Some(LineHeight::Absolute(px))
    } else {
        raw.trim()
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())
            .map(LineHeight::Relative)
    }
}

fn lookup_letter_spacing(themes: &[&IssTheme], binding: &ThemeVarPayload) -> Option<LetterSpacing> {
    let sign = if binding.negate { -1.0 } else { 1.0 };
    match resolve_var_token_bytes(
        themes,
        binding.var_hash,
        binding.var_name.as_bytes(),
        &binding.fallback,
        0,
    )? {
        ResolvedToken::Value(ThemeValue::LengthPx(px)) => Some(LetterSpacing::Px(*px * sign)),
        ResolvedToken::SpacingBase(px) => Some(LetterSpacing::Px(px * sign)),
        ResolvedToken::Value(ThemeValue::Number(em)) => Some(LetterSpacing::Em(*em * sign)),
        ResolvedToken::Value(ThemeValue::Raw(s)) => parse_letter_spacing_str(s, sign),
        ResolvedToken::Literal(fb) => parse_letter_spacing_str(fb, sign),
        _ => None,
    }
}

fn parse_letter_spacing_str(raw: &str, sign: f32) -> Option<LetterSpacing> {
    let t = raw.trim();
    if let Some(em_s) = t.strip_suffix("em") {
        if !t.ends_with("rem") {
            let v: f32 = em_s.trim().parse().ok()?;
            return v.is_finite().then_some(LetterSpacing::Em(v * sign));
        }
    }
    parse_theme_length_px_strict(t).map(|px| LetterSpacing::Px(px * sign))
}

#[inline]
fn lookup_font<'a>(themes: &'a [&'a IssTheme], binding: &'a ThemeVarPayload) -> Option<&'a str> {
    match resolve_var_token_bytes(
        themes,
        binding.var_hash,
        binding.var_name.as_bytes(),
        &binding.fallback,
        0,
    )? {
        ResolvedToken::Value(val) => val.as_font(),
        ResolvedToken::Literal(fb) => Some(fb),
        ResolvedToken::SpacingBase(_) => None,
    }
}

#[inline]
fn lookup_shadow(themes: &[&IssTheme], binding: &ThemeVarPayload) -> Option<CompactShadow> {
    let key_bytes = binding.var_name.as_bytes();
    for t in themes.iter().rev() {
        if let Some(cs) = t.get_shadow_by_hash_bytes(binding.var_hash, key_bytes) {
            return Some(cs);
        }
    }
    match resolve_var_token_bytes(themes, binding.var_hash, key_bytes, &binding.fallback, 0)? {
        ResolvedToken::Value(val) => val.as_shadow(),
        ResolvedToken::Literal(fb) => parse_theme_shadow_str(fb),
        ResolvedToken::SpacingBase(_) => None,
    }
}

#[inline]
fn lookup_ease(themes: &[&IssTheme], binding: &ThemeVarPayload) -> Option<[f32; 4]> {
    match resolve_var_token_bytes(
        themes,
        binding.var_hash,
        binding.var_name.as_bytes(),
        &binding.fallback,
        0,
    )? {
        ResolvedToken::Value(val) => val.as_ease(),
        ResolvedToken::Literal(fb) => parse_theme_cubic_bezier(fb),
        ResolvedToken::SpacingBase(_) => None,
    }
}

/// Resolves a single [`ThemeVarPayload`] against the theme stack (innermost last) into zero or more
/// concrete [`StyleOp`]s and emits them into `emit`.
pub(crate) fn resolve_payload_ops(
    themes: &[&IssTheme],
    b: &ThemeVarPayload,
    mut emit: impl FnMut(StyleOp),
) {
    match b.target {
        ThemeVarTarget::Bg => {
            if let Some(c) = lookup_color(themes, b) {
                emit(StyleOp::Bg(c));
            }
        }
        ThemeVarTarget::TextColor => {
            if let Some(c) = lookup_color(themes, b) {
                emit(StyleOp::TextColor(c));
            }
        }
        ThemeVarTarget::BorderColor => {
            if let Some(c) = lookup_color(themes, b) {
                emit(StyleOp::BorderColor(c));
            }
        }
        ThemeVarTarget::BorderSideColor => {
            if let Some(c) = lookup_color(themes, b) {
                emit(StyleOp::BorderSideColor {
                    mask: b.mask,
                    color: c,
                });
            }
        }
        ThemeVarTarget::BorderSideColorLogical => {
            if let Some(c) = lookup_color(themes, b) {
                emit(StyleOp::BorderSideColorLogical {
                    mask: b.mask,
                    color: c,
                });
            }
        }
        ThemeVarTarget::OutlineColor => {
            if let Some(c) = lookup_color(themes, b) {
                emit(StyleOp::OutlineColor(OutlineColor::Color(c)));
            }
        }
        ThemeVarTarget::RingColor => {
            if let Some(c) = lookup_color(themes, b) {
                emit(StyleOp::RingColor(c));
            }
        }
        ThemeVarTarget::InsetRingColor => {
            if let Some(c) = lookup_color(themes, b) {
                emit(StyleOp::InsetRingColor(ShadowColor::Color(c)));
            }
        }
        ThemeVarTarget::DecorationColor => {
            if let Some(c) = lookup_color(themes, b) {
                emit(StyleOp::TextDecorationColor(DecorationColor::Color(c)));
            }
        }
        ThemeVarTarget::BgFromColor => {
            if let Some(c) = lookup_color(themes, b) {
                emit(StyleOp::BgFromColor(c));
            }
        }
        ThemeVarTarget::BgViaColor => {
            if let Some(c) = lookup_color(themes, b) {
                emit(StyleOp::BgViaColor(c));
            }
        }
        ThemeVarTarget::BgToColor => {
            if let Some(c) = lookup_color(themes, b) {
                emit(StyleOp::BgToColor(c));
            }
        }
        ThemeVarTarget::ShadowColor => {
            if let Some(c) = lookup_color(themes, b) {
                emit(StyleOp::ShadowColor(ShadowColor::Color(c)));
            }
        }
        ThemeVarTarget::InsetShadowColor => {
            if let Some(c) = lookup_color(themes, b) {
                emit(StyleOp::InsetShadowColor(ShadowColor::Color(c)));
            }
        }
        ThemeVarTarget::TextShadowColor => {
            if let Some(c) = lookup_color(themes, b) {
                emit(StyleOp::TextShadowColor(ShadowColor::Color(c)));
            }
        }
        ThemeVarTarget::DropShadowColor => {
            if let Some(c) = lookup_color(themes, b) {
                emit(StyleOp::FilterDropShadowColor(ShadowColor::Color(c)));
            }
        }
        ThemeVarTarget::SvgFill => {
            if let Some(c) = lookup_color(themes, b) {
                emit(StyleOp::SvgFill(SvgPaint::Color(c)));
            }
        }
        ThemeVarTarget::SvgStroke => {
            if let Some(c) = lookup_color(themes, b) {
                emit(StyleOp::SvgStroke(SvgPaint::Color(c)));
            }
        }
        ThemeVarTarget::AccentColor => {
            if let Some(c) = lookup_color(themes, b) {
                emit(StyleOp::AccentColor(AccentColor::Color(c)));
            }
        }
        ThemeVarTarget::CaretColor => {
            if let Some(c) = lookup_color(themes, b) {
                emit(StyleOp::CaretColor(CaretColor::Color(c)));
            }
        }
        ThemeVarTarget::ScrollbarThumb => {
            if let Some(c) = lookup_color(themes, b) {
                emit(StyleOp::ScrollbarThumb(ScrollbarColorPart::Color(c)));
            }
        }
        ThemeVarTarget::ScrollbarTrack => {
            if let Some(c) = lookup_color(themes, b) {
                emit(StyleOp::ScrollbarTrack(ScrollbarColorPart::Color(c)));
            }
        }
        ThemeVarTarget::DivideColor => {
            if let Some(c) = lookup_color(themes, b) {
                emit(StyleOp::DivideColor(c));
            }
        }
        ThemeVarTarget::Pad => {
            if let Some(px) = lookup_px(themes, b) {
                emit(StyleOp::Pad { mask: b.mask, px });
            }
        }
        ThemeVarTarget::PadLogical => {
            if let Some(px) = lookup_px(themes, b) {
                emit(StyleOp::PadLogical { mask: b.mask, px });
            }
        }
        ThemeVarTarget::Margin => {
            if let Some(px) = lookup_px(themes, b) {
                emit(StyleOp::Margin { mask: b.mask, px });
            }
        }
        ThemeVarTarget::MarginLogical => {
            if let Some(px) = lookup_px(themes, b) {
                emit(StyleOp::MarginLogical { mask: b.mask, px });
            }
        }
        ThemeVarTarget::Gap => {
            if let Some(px) = lookup_px(themes, b) {
                emit(StyleOp::Gap { mask: b.mask, px });
            }
        }
        ThemeVarTarget::Width => {
            if let Some(px) = lookup_px(themes, b) {
                emit(StyleOp::Width(IssLength::Px(px.max(0.0))));
            }
        }
        ThemeVarTarget::Height => {
            if let Some(px) = lookup_px(themes, b) {
                emit(StyleOp::Height(IssLength::Px(px.max(0.0))));
            }
        }
        ThemeVarTarget::MinWidth => {
            if let Some(px) = lookup_px(themes, b) {
                emit(StyleOp::MinWidth(IssLength::Px(px.max(0.0))));
            }
        }
        ThemeVarTarget::MaxWidth => {
            if let Some(px) = lookup_px(themes, b) {
                emit(StyleOp::MaxWidth(IssLength::Px(px.max(0.0))));
            }
        }
        ThemeVarTarget::MinHeight => {
            if let Some(px) = lookup_px(themes, b) {
                emit(StyleOp::MinHeight(IssLength::Px(px.max(0.0))));
            }
        }
        ThemeVarTarget::MaxHeight => {
            if let Some(px) = lookup_px(themes, b) {
                emit(StyleOp::MaxHeight(IssLength::Px(px.max(0.0))));
            }
        }
        ThemeVarTarget::InlineSize => {
            if let Some(px) = lookup_px(themes, b) {
                emit(StyleOp::InlineSize(IssLength::Px(px.max(0.0))));
            }
        }
        ThemeVarTarget::MinInlineSize => {
            if let Some(px) = lookup_px(themes, b) {
                emit(StyleOp::MinInlineSize(IssLength::Px(px.max(0.0))));
            }
        }
        ThemeVarTarget::MaxInlineSize => {
            if let Some(px) = lookup_px(themes, b) {
                emit(StyleOp::MaxInlineSize(IssLength::Px(px.max(0.0))));
            }
        }
        ThemeVarTarget::BlockSize => {
            if let Some(px) = lookup_px(themes, b) {
                emit(StyleOp::BlockSize(IssLength::Px(px.max(0.0))));
            }
        }
        ThemeVarTarget::MinBlockSize => {
            if let Some(px) = lookup_px(themes, b) {
                emit(StyleOp::MinBlockSize(IssLength::Px(px.max(0.0))));
            }
        }
        ThemeVarTarget::MaxBlockSize => {
            if let Some(px) = lookup_px(themes, b) {
                emit(StyleOp::MaxBlockSize(IssLength::Px(px.max(0.0))));
            }
        }
        ThemeVarTarget::BorderRadius => {
            if let Some(px) = lookup_px(themes, b) {
                emit(StyleOp::BorderRadius {
                    mask: b.mask,
                    px: px.max(0.0),
                });
            }
        }
        ThemeVarTarget::BorderRadiusLogical => {
            if let Some(px) = lookup_px(themes, b) {
                emit(StyleOp::BorderRadiusLogical {
                    mask: b.mask,
                    px: px.max(0.0),
                });
            }
        }
        ThemeVarTarget::BorderWidth => {
            if let Some(px) = lookup_px(themes, b) {
                emit(StyleOp::BorderWidth {
                    mask: b.mask,
                    px: px.max(0.0),
                });
            }
        }
        ThemeVarTarget::BorderWidthLogical => {
            if let Some(px) = lookup_px(themes, b) {
                emit(StyleOp::BorderWidthLogical {
                    mask: b.mask,
                    px: px.max(0.0),
                });
            }
        }
        ThemeVarTarget::FontFamily => {
            if let Some(fam) = lookup_font(themes, b) {
                let cleaned = fam.trim();
                let cleaned = if cleaned.len() >= 2
                    && !cleaned.contains(',')
                    && ((cleaned.starts_with('\'') && cleaned.ends_with('\''))
                        || (cleaned.starts_with('"') && cleaned.ends_with('"')))
                {
                    &cleaned[1..cleaned.len() - 1]
                } else {
                    cleaned
                };
                match cleaned {
                    "sans-serif" | "sans" => emit(StyleOp::FontFamily(FontFamily::Sans)),
                    "serif" => emit(StyleOp::FontFamily(FontFamily::Serif)),
                    "monospace" | "mono" => emit(StyleOp::FontFamily(FontFamily::Mono)),
                    other => {
                        emit(StyleOp::TextStrReset(TextStrSlot::FontFamilyCustom));
                        for chunk in other.as_bytes().chunks(10) {
                            let mut bytes = [0u8; 10];
                            bytes[..chunk.len()].copy_from_slice(chunk);
                            emit(StyleOp::TextStrChunk {
                                slot: TextStrSlot::FontFamilyCustom,
                                len: chunk.len() as u8,
                                bytes,
                            });
                        }
                    }
                }
            }
        }
        ThemeVarTarget::FontSize => {
            if let Some(px) = lookup_px(themes, b) {
                emit(StyleOp::FontSize {
                    px: px.max(0.0),
                    paired_lh_idx: 0,
                });
            }
        }
        ThemeVarTarget::LineHeight => {
            if let Some(lh) = lookup_line_height(themes, b) {
                emit(StyleOp::LineHeight(lh));
            }
        }
        ThemeVarTarget::LetterSpacing => {
            if let Some(ls) = lookup_letter_spacing(themes, b) {
                emit(StyleOp::LetterSpacing(ls));
            }
        }
        ThemeVarTarget::BoxShadow => {
            if let Some(cs) = lookup_shadow(themes, b) {
                emit(StyleOp::ShadowCustom(cs));
            }
        }
        ThemeVarTarget::TransitionTiming => {
            if let Some([x1, y1, x2, y2]) = lookup_ease(themes, b) {
                emit(StyleOp::TransitionBezierP1(x1, y1));
                emit(StyleOp::TransitionBezierP2(x2, y2));
            }
        }
    }
}

