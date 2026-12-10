//! Out-of-line Tailwind CSS v4 theme-variable bindings ([`ThemeVarTarget`], [`ThemeVarPayload`],
//! [`ThemeVarBinding`]) and live resolution against [`crate::theme::IssTheme`].
//!
//! Stored strictly inside [`super::StaticDeclBundle`] / [`super::OwnedDeclSet`]
//! behind [`super::DeclStorage`] so non-themed styles pay **0 extra bytes** and **0 ns**
//! runtime overhead (`FeatureFlags::HAS_THEME_TOKENS` single-bit fast skip).

use crate::color::IssColor;
use crate::theme::{
    eval_theme_calc_expr, fnv1a_32, parse_theme_color_str, parse_theme_cubic_bezier,
    parse_theme_length_px, parse_theme_length_px_strict, parse_theme_shadow_str,
    split_balanced_var_expr, substitute_theme_vars_in_str, IssTheme, ThemeValue,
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
    /// `bg-(image:--*)` / `bg-[image:var(--*)]`.
    BgImage = 24,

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
    /// `mask`: bit0=top, bit1=right, bit2=bottom, bit3=left.
    PosOffset = 47,
    /// `mask`: bit0=inline-start, bit1=inline-end.
    PosLogical = 48,

    // Radius & Border width
    /// `mask`: bit0=TL, bit1=TR, bit2=BR, bit3=BL.
    BorderRadius = 50,
    /// `mask`: bit0=SS, bit1=SE, bit2=EE, bit3=ES.
    BorderRadiusLogical = 51,
    /// `mask`: bit0=top, bit1=right, bit2=bottom, bit3=left.
    BorderWidth = 52,
    /// `mask`: bit0=inline-start, bit1=inline-end.
    BorderWidthLogical = 53,
    /// `mask`: bit0=x, bit1=y (`translate-(--*)`, `translate-x-(--*)`, `translate-y-(--*)`).
    Translate = 54,
    /// `origin-(--*)`.
    TransformOrigin = 55,
    /// `grid-cols-[...var(--*)...]`.
    GridColsTemplate = 56,
    /// `grid-rows-[...var(--*)...]`.
    GridRowsTemplate = 57,

    // Typography & Fonts
    FontFamily = 60,
    FontSize = 61,
    LineHeight = 62,
    LetterSpacing = 63,

    // Effects, Filters & Motion
    BoxShadow = 70,
    TransitionTiming = 71,
    InsetBoxShadow = 72,
    FilterBlur = 73,
    BackdropBlur = 74,
    FilterSaturate = 75,
    BackdropSaturate = 76,
    Animation = 77,
    /// Scoped CSS custom property declaration (`[--side-w:216px]`, `dark:[--pass:...]`).
    CustomProperty = 80,
}

impl ThemeVarTarget {
    /// Exhaustive canonical [`PropertyOrder`] for a theme-variable target slot and side mask.
    #[inline]
    pub const fn property_order(self, mask: u8) -> PropertyOrder {
        use PropertyOrder as P;
        match self {
            Self::Bg => P::BG_COLOR,
            Self::BgImage => P::BG_IMAGE,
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
            Self::InsetShadowColor | Self::InsetBoxShadow => P::INSET_SHADOW,
            Self::TextShadowColor => P::TEXT_SHADOW,
            Self::DropShadowColor | Self::FilterBlur | Self::FilterSaturate => P::FILTER,
            Self::BackdropBlur | Self::BackdropSaturate => P::BACKDROP_FILTER,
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
            Self::TransitionTiming | Self::Animation => P::MOTION,
            Self::PosOffset => match (mask & 0x0F).count_ones() {
                4 => P::INSET_ALL,
                2 => P::INSET_AXIS,
                _ => P::INSET_SIDE,
            },
            Self::PosLogical => P::INSET_SIDE,
            Self::Translate => P::TRANSLATE_ALL,
            Self::TransformOrigin => P::TRANSFORM_ORIGIN,
            Self::GridColsTemplate => P::GRID_TEMPLATE_COLS,
            Self::GridRowsTemplate => P::GRID_TEMPLATE_ROWS,
            Self::CustomProperty => P(0),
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
                | Self::PosLogical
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
    /// Sentinel `var_name` indicating `fallback` holds a deferred runtime `calc()` / `clamp()`
    /// / `min()` / `max()` or grid-template expression containing `var(--*)`.
    pub const CALC_VAR_SENTINEL: &'static str = "$calc";

    /// Returns `true` when this payload stores a deferred `calc(... var(--*))` / expression
    /// string inside `fallback`.
    #[inline]
    pub fn is_calc_expr(&self) -> bool {
        self.var_name.as_str() == Self::CALC_VAR_SENTINEL
    }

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
        if self.target == ThemeVarTarget::CustomProperty {
            return self.fallback.as_str().to_owned();
        }
        if self.var_name.as_str() == ThemeVarPayload::CALC_VAR_SENTINEL {
            let expr = self.fallback.as_str();
            return if self.negate {
                format!("calc(({expr}) * -1)")
            } else {
                expr.to_owned()
            };
        }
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
        if self.target == ThemeVarTarget::CustomProperty {
            return self.fallback.as_str().to_owned();
        }
        if self.var_name.as_str() == ThemeVarPayload::CALC_VAR_SENTINEL {
            let expr = self.fallback.as_str();
            return if self.negate {
                format!("calc(({expr}) * -1)")
            } else {
                expr.to_owned()
            };
        }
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
fn lookup_px_vp(
    themes: &[&IssTheme],
    binding: &ThemeVarPayload,
    vp_w: Option<f32>,
    vp_h: Option<f32>,
) -> Option<f32> {
    if binding.is_calc_expr() {
        let (px, pct) = eval_theme_calc_expr(binding.fallback.as_str(), themes, vp_w, vp_h)?;
        if pct.abs() > 1e-6 {
            return None;
        }
        return Some(if binding.negate { -px } else { px });
    }
    let v = match resolve_var_token_bytes(
        themes,
        binding.var_hash,
        binding.var_name.as_bytes(),
        &binding.fallback,
        0,
    )? {
        ResolvedToken::Value(val) => {
            if let Some(px) = val.as_px() {
                px
            } else {
                let raw = val.as_str()?;
                let (px, pct) = eval_theme_calc_expr(raw, themes, vp_w, vp_h)?;
                if pct.abs() > 1e-6 {
                    return None;
                }
                px
            }
        }
        ResolvedToken::SpacingBase(px) => px,
        ResolvedToken::Literal(fb) => parse_theme_length_px(fb).or_else(|| {
            let (px, pct) = eval_theme_calc_expr(fb, themes, vp_w, vp_h)?;
            (pct.abs() <= 1e-6).then_some(px)
        })?,
    };
    Some(if binding.negate { -v } else { v })
}

#[inline]
fn lookup_length_vp(
    themes: &[&IssTheme],
    binding: &ThemeVarPayload,
    vp_w: Option<f32>,
    vp_h: Option<f32>,
) -> Option<IssLength> {
    if binding.is_calc_expr() {
        let (mut px, mut pct) =
            eval_theme_calc_expr(binding.fallback.as_str(), themes, vp_w, vp_h)?;
        if binding.negate {
            px = -px;
            pct = -pct;
        }
        if pct.abs() <= 1e-6 {
            return Some(IssLength::Px(px.max(0.0)));
        }
        if px.abs() <= 1e-6 {
            return Some(IssLength::Percent(pct.max(0.0)));
        }
        return IssLength::calc_linear(pct, px).or(Some(IssLength::Px(px.max(0.0))));
    }
    lookup_px_vp(themes, binding, vp_w, vp_h).map(|px| IssLength::Px(px.max(0.0)))
}

#[inline]
fn lookup_offset_vp(
    themes: &[&IssTheme],
    binding: &ThemeVarPayload,
    vp_w: Option<f32>,
    vp_h: Option<f32>,
) -> Option<IssOffset> {
    if binding.is_calc_expr() {
        let (mut px, mut pct) =
            eval_theme_calc_expr(binding.fallback.as_str(), themes, vp_w, vp_h)?;
        if binding.negate {
            px = -px;
            pct = -pct;
        }
        if pct.abs() <= 1e-6 {
            return Some(IssOffset::Px(px));
        }
        if px.abs() <= 1e-6 {
            let scaled = (pct * 10.0).round() as i32;
            let n = scaled.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
            return Some(IssOffset::Fraction(n, 1000));
        }
        return Some(IssOffset::Px(px));
    }
    lookup_px_vp(themes, binding, vp_w, vp_h).map(IssOffset::Px)
}

#[inline]
fn lookup_bg_coord_vp(
    themes: &[&IssTheme],
    binding: &ThemeVarPayload,
    vp_w: Option<f32>,
    vp_h: Option<f32>,
) -> Option<BgCoord> {
    if binding.is_calc_expr() {
        let (mut px, mut pct) =
            eval_theme_calc_expr(binding.fallback.as_str(), themes, vp_w, vp_h)?;
        if binding.negate {
            px = -px;
            pct = -pct;
        }
        if pct.abs() > 1e-6 {
            return Some(BgCoord::Percent(pct));
        }
        return Some(BgCoord::Px(px));
    }
    if let Some(ResolvedToken::Value(ThemeValue::Raw(raw))) = resolve_var_token_bytes(
        themes,
        binding.var_hash,
        binding.var_name.as_bytes(),
        &binding.fallback,
        0,
    ) {
        if let Some(pct_s) = raw.trim().strip_suffix('%') {
            if let Ok(p) = pct_s.trim().parse::<f32>() {
                if p.is_finite() {
                    return Some(BgCoord::Percent(if binding.negate { -p } else { p }));
                }
            }
        }
    }
    lookup_px_vp(themes, binding, vp_w, vp_h).map(BgCoord::Px)
}

#[inline]
fn lookup_str_val<'a>(themes: &'a [&'a IssTheme], binding: &'a ThemeVarPayload) -> Option<&'a str> {
    match resolve_var_token_bytes(
        themes,
        binding.var_hash,
        binding.var_name.as_bytes(),
        &binding.fallback,
        0,
    )? {
        ResolvedToken::Value(val) => val.as_str(),
        ResolvedToken::Literal(fb) => Some(fb),
        ResolvedToken::SpacingBase(_) => None,
    }
}

#[inline]
fn lookup_saturate_factor(themes: &[&IssTheme], binding: &ThemeVarPayload) -> Option<f32> {
    match resolve_var_token_bytes(
        themes,
        binding.var_hash,
        binding.var_name.as_bytes(),
        &binding.fallback,
        0,
    )? {
        ResolvedToken::Value(ThemeValue::Number(n)) => Some((*n).max(0.0)),
        ResolvedToken::Value(ThemeValue::Raw(s)) => parse_sat_str(s.as_str()),
        ResolvedToken::Literal(s) => parse_sat_str(s),
        _ => None,
    }
}

fn parse_sat_str(s: &str) -> Option<f32> {
    let t = s.trim();
    if let Some(p) = t.strip_suffix('%') {
        let v: f32 = p.trim().parse().ok()?;
        (v.is_finite() && v >= 0.0).then_some(v / 100.0)
    } else {
        let v: f32 = t.parse().ok()?;
        (v.is_finite() && v >= 0.0).then_some(v)
    }
}

fn parse_origin_coord(tok: &str, is_y: bool) -> Option<BgCoord> {
    match tok {
        "center" => Some(BgCoord::Percent(50.0)),
        "left" if !is_y => Some(BgCoord::Percent(0.0)),
        "right" if !is_y => Some(BgCoord::Percent(100.0)),
        "top" if is_y => Some(BgCoord::Percent(0.0)),
        "bottom" if is_y => Some(BgCoord::Percent(100.0)),
        _ => {
            if let Some(p) = tok.strip_suffix('%') {
                let v: f32 = p.trim().parse().ok()?;
                return v.is_finite().then_some(BgCoord::Percent(v));
            }
            parse_theme_length_px_strict(tok).map(BgCoord::Px)
        }
    }
}

fn emit_text_str_ops(slot: TextStrSlot, s: &str, emit: &mut impl FnMut(StyleOp)) {
    emit(StyleOp::TextStrReset(slot));
    for chunk in s.as_bytes().chunks(10) {
        let mut bytes = [0u8; 10];
        bytes[..chunk.len()].copy_from_slice(chunk);
        emit(StyleOp::TextStrChunk {
            slot,
            len: chunk.len() as u8,
            bytes,
        });
    }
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
#[allow(dead_code)]
pub(crate) fn resolve_payload_ops(
    themes: &[&IssTheme],
    b: &ThemeVarPayload,
    emit: impl FnMut(StyleOp),
) {
    resolve_payload_ops_vp(themes, b, None, None, emit);
}

/// Viewport-aware [`ThemeVarPayload`] resolution supporting `calc(... var(--*))`, `clamp(... vw ...)`,
/// `bg-(image:--*)`, `inset-shadow-(--*)`, `backdrop-blur-(--*)`, `start-(--*)`, `origin-(--*)`,
/// `translate-*`, and dynamic grid templates.
pub(crate) fn resolve_payload_ops_vp(
    themes: &[&IssTheme],
    b: &ThemeVarPayload,
    vp_w: Option<f32>,
    vp_h: Option<f32>,
    mut emit: impl FnMut(StyleOp),
) {
    match b.target {
        ThemeVarTarget::Bg => {
            if let Some(c) = lookup_color(themes, b) {
                emit(StyleOp::Bg(c));
            }
        }
        ThemeVarTarget::BgImage => {
            if let Some(raw) = lookup_str_val(themes, b) {
                let resolved = substitute_theme_vars_in_str(raw, themes, 0)
                    .unwrap_or_else(|| raw.to_owned());
                let trimmed = resolved.trim();
                if !trimmed.is_empty() {
                    emit(StyleOp::BgImageStrReset);
                    for chunk in trimmed.as_bytes().chunks(10) {
                        let mut bytes = [0u8; 10];
                        bytes[..chunk.len()].copy_from_slice(chunk);
                        emit(StyleOp::BgImageStrChunk {
                            len: chunk.len() as u8,
                            bytes,
                        });
                    }
                }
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
            if let Some(px) = lookup_px_vp(themes, b, vp_w, vp_h) {
                emit(StyleOp::Pad { mask: b.mask, px });
            }
        }
        ThemeVarTarget::PadLogical => {
            if let Some(px) = lookup_px_vp(themes, b, vp_w, vp_h) {
                emit(StyleOp::PadLogical { mask: b.mask, px });
            }
        }
        ThemeVarTarget::Margin => {
            if let Some(px) = lookup_px_vp(themes, b, vp_w, vp_h) {
                emit(StyleOp::Margin { mask: b.mask, px });
            }
        }
        ThemeVarTarget::MarginLogical => {
            if let Some(px) = lookup_px_vp(themes, b, vp_w, vp_h) {
                emit(StyleOp::MarginLogical { mask: b.mask, px });
            }
        }
        ThemeVarTarget::Gap => {
            if let Some(px) = lookup_px_vp(themes, b, vp_w, vp_h) {
                emit(StyleOp::Gap { mask: b.mask, px });
            }
        }
        ThemeVarTarget::Width => {
            if let Some(len) = lookup_length_vp(themes, b, vp_w, vp_h) {
                emit(StyleOp::Width(len));
            }
        }
        ThemeVarTarget::Height => {
            if let Some(len) = lookup_length_vp(themes, b, vp_w, vp_h) {
                emit(StyleOp::Height(len));
            }
        }
        ThemeVarTarget::MinWidth => {
            if let Some(len) = lookup_length_vp(themes, b, vp_w, vp_h) {
                emit(StyleOp::MinWidth(len));
            }
        }
        ThemeVarTarget::MaxWidth => {
            if let Some(len) = lookup_length_vp(themes, b, vp_w, vp_h) {
                emit(StyleOp::MaxWidth(len));
            }
        }
        ThemeVarTarget::MinHeight => {
            if let Some(len) = lookup_length_vp(themes, b, vp_w, vp_h) {
                emit(StyleOp::MinHeight(len));
            }
        }
        ThemeVarTarget::MaxHeight => {
            if let Some(len) = lookup_length_vp(themes, b, vp_w, vp_h) {
                emit(StyleOp::MaxHeight(len));
            }
        }
        ThemeVarTarget::InlineSize => {
            if let Some(len) = lookup_length_vp(themes, b, vp_w, vp_h) {
                emit(StyleOp::InlineSize(len));
            }
        }
        ThemeVarTarget::MinInlineSize => {
            if let Some(len) = lookup_length_vp(themes, b, vp_w, vp_h) {
                emit(StyleOp::MinInlineSize(len));
            }
        }
        ThemeVarTarget::MaxInlineSize => {
            if let Some(len) = lookup_length_vp(themes, b, vp_w, vp_h) {
                emit(StyleOp::MaxInlineSize(len));
            }
        }
        ThemeVarTarget::BlockSize => {
            if let Some(len) = lookup_length_vp(themes, b, vp_w, vp_h) {
                emit(StyleOp::BlockSize(len));
            }
        }
        ThemeVarTarget::MinBlockSize => {
            if let Some(len) = lookup_length_vp(themes, b, vp_w, vp_h) {
                emit(StyleOp::MinBlockSize(len));
            }
        }
        ThemeVarTarget::MaxBlockSize => {
            if let Some(len) = lookup_length_vp(themes, b, vp_w, vp_h) {
                emit(StyleOp::MaxBlockSize(len));
            }
        }
        ThemeVarTarget::PosOffset => {
            if let Some(off) = lookup_offset_vp(themes, b, vp_w, vp_h) {
                if (b.mask & 1) != 0 { emit(StyleOp::PosTop(off)); }
                if (b.mask & 2) != 0 { emit(StyleOp::PosRight(off)); }
                if (b.mask & 4) != 0 { emit(StyleOp::PosBottom(off)); }
                if (b.mask & 8) != 0 { emit(StyleOp::PosLeft(off)); }
            }
        }
        ThemeVarTarget::PosLogical => {
            if let Some(off) = lookup_offset_vp(themes, b, vp_w, vp_h) {
                if (b.mask & 1) != 0 { emit(StyleOp::InsetInlineStart(off)); }
                if (b.mask & 2) != 0 { emit(StyleOp::InsetInlineEnd(off)); }
            }
        }
        ThemeVarTarget::BorderRadius => {
            if let Some(px) = lookup_px_vp(themes, b, vp_w, vp_h) {
                emit(StyleOp::BorderRadius {
                    mask: b.mask,
                    px: px.max(0.0),
                });
            }
        }
        ThemeVarTarget::BorderRadiusLogical => {
            if let Some(px) = lookup_px_vp(themes, b, vp_w, vp_h) {
                emit(StyleOp::BorderRadiusLogical {
                    mask: b.mask,
                    px: px.max(0.0),
                });
            }
        }
        ThemeVarTarget::BorderWidth => {
            if let Some(px) = lookup_px_vp(themes, b, vp_w, vp_h) {
                emit(StyleOp::BorderWidth {
                    mask: b.mask,
                    px: px.max(0.0),
                });
            }
        }
        ThemeVarTarget::BorderWidthLogical => {
            if let Some(px) = lookup_px_vp(themes, b, vp_w, vp_h) {
                emit(StyleOp::BorderWidthLogical {
                    mask: b.mask,
                    px: px.max(0.0),
                });
            }
        }
        ThemeVarTarget::Translate => {
            if let Some(coord) = lookup_bg_coord_vp(themes, b, vp_w, vp_h) {
                if b.mask == 0b11 {
                    emit(StyleOp::Translate(coord));
                } else {
                    if (b.mask & 1) != 0 { emit(StyleOp::TranslateX(coord)); }
                    if (b.mask & 2) != 0 { emit(StyleOp::TranslateY(coord)); }
                }
            }
        }
        ThemeVarTarget::TransformOrigin => {
            if let Some(raw) = lookup_str_val(themes, b) {
                let resolved = substitute_theme_vars_in_str(raw, themes, 0)
                    .unwrap_or_else(|| raw.to_owned());
                let parts: Vec<&str> = resolved.split_whitespace().collect();
                match parts.as_slice() {
                    ["center"] => emit(StyleOp::TransformOriginPreset(BgPositionPreset::Center)),
                    ["top"] => emit(StyleOp::TransformOriginPreset(BgPositionPreset::Top)),
                    ["bottom"] => emit(StyleOp::TransformOriginPreset(BgPositionPreset::Bottom)),
                    ["left"] => emit(StyleOp::TransformOriginPreset(BgPositionPreset::Left)),
                    ["right"] => emit(StyleOp::TransformOriginPreset(BgPositionPreset::Right)),
                    [a] => {
                        if let Some(x) = parse_origin_coord(a, false) {
                            emit(StyleOp::TransformOriginX(x));
                            emit(StyleOp::TransformOriginY(BgCoord::Percent(50.0)));
                        }
                    }
                    [a, c, ..] => {
                        let pair = parse_origin_coord(a, false)
                            .zip(parse_origin_coord(c, true))
                            .or_else(|| {
                                parse_origin_coord(c, false).zip(parse_origin_coord(a, true))
                            });
                        if let Some((x, y)) = pair {
                            emit(StyleOp::TransformOriginX(x));
                            emit(StyleOp::TransformOriginY(y));
                        }
                    }
                    [] => {}
                }
            }
        }
        ThemeVarTarget::GridColsTemplate | ThemeVarTarget::GridRowsTemplate => {
            let raw = if b.is_calc_expr() {
                Some(b.fallback.as_str().to_owned())
            } else {
                lookup_str_val(themes, b).map(|s| s.to_owned())
            };
            if let Some(tpl_raw) = raw {
                if let Some(expanded) = substitute_theme_vars_in_str(&tpl_raw, themes, 0) {
                    let bracketed = format!("[{}]", expanded.trim());
                    if let Some(tpl) = crate::parser::layout::parse_grid_template(&bracketed) {
                        let is_cols = b.target == ThemeVarTarget::GridColsTemplate;
                        match tpl {
                            GridTemplate::None => emit(if is_cols {
                                StyleOp::GridColsNone
                            } else {
                                StyleOp::GridRowsNone
                            }),
                            GridTemplate::Subgrid => emit(if is_cols {
                                StyleOp::GridColsSubgrid
                            } else {
                                StyleOp::GridRowsSubgrid
                            }),
                            GridTemplate::RepeatEqual(n) => emit(if is_cols {
                                StyleOp::GridColsRepeat(n)
                            } else {
                                StyleOp::GridRowsRepeat(n)
                            }),
                            GridTemplate::Tracks { .. } => {
                                emit(if is_cols {
                                    StyleOp::GridColsResetTracks
                                } else {
                                    StyleOp::GridRowsResetTracks
                                });
                                for i in 0..tpl.track_count() {
                                    if let Some(tr) = tpl.track_at(i) {
                                        let compact = CompactGridTrack::from_track(tr);
                                        emit(if is_cols {
                                            StyleOp::GridColsPushTrack(compact)
                                        } else {
                                            StyleOp::GridRowsPushTrack(compact)
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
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
                    other => emit_text_str_ops(TextStrSlot::FontFamilyCustom, other, &mut emit),
                }
            }
        }
        ThemeVarTarget::FontSize => {
            if let Some(px) = lookup_px_vp(themes, b, vp_w, vp_h) {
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
            if b.is_calc_expr() {
                if let Some(expanded) = substitute_theme_vars_in_str(b.fallback.as_str(), themes, 0) {
                    let trimmed = expanded.trim();
                    if let Some(cs) = parse_theme_shadow_str(trimmed) {
                        if trimmed.starts_with("inset ") || trimmed.ends_with(" inset") {
                            emit(StyleOp::InsetShadowCustom(cs));
                        } else {
                            emit(StyleOp::ShadowCustom(cs));
                        }
                    }
                }
            } else if let Some(cs) = lookup_shadow(themes, b) {
                emit(StyleOp::ShadowCustom(cs));
            }
        }
        ThemeVarTarget::InsetBoxShadow => {
            if b.is_calc_expr() {
                if let Some(expanded) = substitute_theme_vars_in_str(b.fallback.as_str(), themes, 0) {
                    if let Some(cs) = parse_theme_shadow_str(expanded.trim()) {
                        emit(StyleOp::InsetShadowCustom(cs));
                    }
                }
            } else if let Some(cs) = lookup_shadow(themes, b) {
                emit(StyleOp::InsetShadowCustom(cs));
            }
        }
        ThemeVarTarget::FilterBlur => {
            if let Some(px) = lookup_px_vp(themes, b, vp_w, vp_h) {
                emit(StyleOp::FilterBlur(px.max(0.0)));
            }
        }
        ThemeVarTarget::BackdropBlur => {
            if let Some(px) = lookup_px_vp(themes, b, vp_w, vp_h) {
                emit(StyleOp::BackdropBlur(px.max(0.0)));
            }
        }
        ThemeVarTarget::FilterSaturate => {
            if let Some(f) = lookup_saturate_factor(themes, b) {
                emit(StyleOp::FilterSaturate(f));
            }
        }
        ThemeVarTarget::BackdropSaturate => {
            if let Some(f) = lookup_saturate_factor(themes, b) {
                emit(StyleOp::BackdropSaturate(f));
            }
        }
        ThemeVarTarget::TransitionTiming => {
            if let Some([x1, y1, x2, y2]) = lookup_ease(themes, b) {
                emit(StyleOp::TransitionBezierP1(x1, y1));
                emit(StyleOp::TransitionBezierP2(x2, y2));
            }
        }
        ThemeVarTarget::Animation => {
            if let Some(raw) = lookup_str_val(themes, b) {
                let resolved = substitute_theme_vars_in_str(raw, themes, 0)
                    .unwrap_or_else(|| raw.to_owned());
                let trimmed = resolved.trim();
                match trimmed {
                    "none" => emit(StyleOp::Animation(AnimationPreset::None)),
                    "spin" => emit(StyleOp::Animation(AnimationPreset::Spin)),
                    "ping" => emit(StyleOp::Animation(AnimationPreset::Ping)),
                    "pulse" => emit(StyleOp::Animation(AnimationPreset::Pulse)),
                    "bounce" => emit(StyleOp::Animation(AnimationPreset::Bounce)),
                    other if !other.is_empty() => {
                        emit(StyleOp::Animation(AnimationPreset::Custom));
                        emit_text_str_ops(TextStrSlot::AnimationCustom, other, &mut emit);
                    }
                    _ => {}
                }
            }
        }
        ThemeVarTarget::CustomProperty => {
            // Applied in `resolve.rs` pre-pass into scoped `local_theme` + `TextStrSlot::CustomVars`.
        }
    }
}

