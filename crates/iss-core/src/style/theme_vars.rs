//! Out-of-line Tailwind CSS v4 theme-variable bindings ([`ThemeVarTarget`], [`ThemeVarBinding`])
//! and live resolution against [`crate::theme::IssTheme`].
//!
//! Stored strictly inside [`super::StaticExtendedVariants`] / [`super::OwnedExtendedVariants`]
//! behind [`super::VariantStorage`] so non-themed styles pay **0 extra bytes** and **0 ns**
//! runtime overhead (`FeatureFlags::HAS_THEME_TOKENS` single-bit fast skip).

use crate::color::IssColor;
use crate::theme::{
    parse_theme_color_str, parse_theme_cubic_bezier, parse_theme_length_px,
    parse_theme_length_px_strict, parse_theme_shadow_str, IssTheme,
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
    /// `mask`: bit0=top, bit1=right, bit2=bottom, bit3=left, bit4=clear_x_auto.
    Margin = 32,
    /// `mask`: bit0=inline-start, bit1=inline-end, bit4=clear_x_auto.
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

/// Compact, `Copy`, `.rodata`-compatible theme-variable binding entry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThemeVarBinding {
    pub key: VariantKey,
    pub chain: SelectorChain,
    pub target: ThemeVarTarget,
    pub mask: u8,
    pub negate: bool,
    pub alpha: OptF32,
    pub var_name: InlineStr<40>,
    pub fallback: InlineStr<32>,
}

impl ThemeVarBinding {
    /// Creates an unconditional base theme-variable binding.
    #[inline]
    pub const fn new(
        target: ThemeVarTarget,
        mask: u8,
        negate: bool,
        alpha: OptF32,
        var_name: InlineStr<40>,
        fallback: InlineStr<32>,
    ) -> Self {
        Self {
            key: VariantKey::BASE,
            chain: SelectorChain::EMPTY,
            target,
            mask,
            negate,
            alpha,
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

fn lookup_color(themes: &[&IssTheme], binding: &ThemeVarBinding) -> Option<IssColor> {
    let name = binding.var_name_str();
    let base = themes
        .iter()
        .rev()
        .find_map(|t| t.get_color(name))
        .or_else(|| binding.fallback_str().and_then(parse_theme_color_str))?;
    Some(match binding.alpha.get() {
        Some(a) => base.with_opacity(a),
        None => base,
    })
}

fn lookup_px(themes: &[&IssTheme], binding: &ThemeVarBinding) -> Option<f32> {
    let name = binding.var_name_str();
    let v = themes
        .iter()
        .rev()
        .find_map(|t| t.get_px(name))
        .or_else(|| binding.fallback_str().and_then(parse_theme_length_px))?;
    Some(if binding.negate { -v } else { v })
}

fn lookup_line_height(themes: &[&IssTheme], binding: &ThemeVarBinding) -> Option<LineHeight> {
    let name = binding.var_name_str();
    for t in themes.iter().rev() {
        if let Some(val) = t.get(name) {
            return match val {
                crate::theme::ThemeValue::Number(n) => Some(LineHeight::Relative(*n)),
                crate::theme::ThemeValue::LengthPx(px) => Some(LineHeight::Absolute(*px)),
                crate::theme::ThemeValue::Raw(s) => {
                    if let Some(px) = parse_theme_length_px_strict(s) {
                        Some(LineHeight::Absolute(px))
                    } else {
                        s.trim()
                            .parse::<f32>()
                            .ok()
                            .filter(|v| v.is_finite())
                            .map(LineHeight::Relative)
                    }
                }
                _ => None,
            };
        }
    }
    let fb = binding.fallback_str()?;
    if let Some(px) = parse_theme_length_px_strict(fb) {
        Some(LineHeight::Absolute(px))
    } else {
        fb.trim()
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())
            .map(LineHeight::Relative)
    }
}

fn lookup_letter_spacing(themes: &[&IssTheme], binding: &ThemeVarBinding) -> Option<LetterSpacing> {
    let name = binding.var_name_str();
    let sign = if binding.negate { -1.0 } else { 1.0 };
    for t in themes.iter().rev() {
        if let Some(val) = t.get(name) {
            return match val {
                crate::theme::ThemeValue::LengthPx(px) => Some(LetterSpacing::Px(px * sign)),
                crate::theme::ThemeValue::Number(em) => Some(LetterSpacing::Em(em * sign)),
                crate::theme::ThemeValue::Raw(s) => parse_letter_spacing_str(s, sign),
                _ => None,
            };
        }
    }
    binding
        .fallback_str()
        .and_then(|fb| parse_letter_spacing_str(fb, sign))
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

fn lookup_font<'a>(themes: &'a [&'a IssTheme], binding: &'a ThemeVarBinding) -> Option<&'a str> {
    let name = binding.var_name_str();
    themes
        .iter()
        .rev()
        .find_map(|t| t.get_font(name))
        .or_else(|| binding.fallback_str())
}

fn lookup_shadow(themes: &[&IssTheme], binding: &ThemeVarBinding) -> Option<CompactShadow> {
    let name = binding.var_name_str();
    themes
        .iter()
        .rev()
        .find_map(|t| t.get_shadow(name))
        .or_else(|| binding.fallback_str().and_then(parse_theme_shadow_str))
}

fn lookup_ease(themes: &[&IssTheme], binding: &ThemeVarBinding) -> Option<[f32; 4]> {
    let name = binding.var_name_str();
    themes
        .iter()
        .rev()
        .find_map(|t| t.get_ease(name))
        .or_else(|| binding.fallback_str().and_then(parse_theme_cubic_bezier))
}

/// Resolves a single [`ThemeVarBinding`] against the theme stack (innermost last) into zero or more
/// concrete [`StyleOp`]s and emits them into `emit`.
pub(crate) fn resolve_binding_ops(
    themes: &[&IssTheme],
    b: &ThemeVarBinding,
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

impl<'a> StyleRef<'a> {
    /// Returns all out-of-line theme-variable bindings attached to this style (empty for non-themed styles).
    #[inline]
    pub fn theme_bindings(&self) -> &[ThemeVarBinding] {
        match self {
            Self::Static(c) => match c.ext_variants {
                Some(ext) => ext.theme_bindings,
                None => &[],
            },
            Self::Borrowed(s) => s.variants.theme_bindings_slice(),
            Self::Owned(s) => s.variants.theme_bindings_slice(),
        }
    }

    /// Fast O(1) check returning `true` only when this style carries unresolved theme-variable tokens.
    #[inline]
    pub fn has_theme_tokens(&self) -> bool {
        self.features().contains(FeatureFlags::HAS_THEME_TOKENS)
    }

    /// Resolves all theme-variable bindings (`(--var)`, `(--var)/alpha`, `[var(--var, fallback)]`)
    /// against `theme`, converting base bindings into concrete fields and conditional bindings
    /// into concrete `VariantEntry` / `ExtendedVariantEntry` entries.
    #[inline]
    pub fn resolve_theme(&self, theme: &IssTheme) -> IssStyle {
        self.resolve_theme_stack(&[theme])
    }

    /// Resolves all theme-variable bindings against an ordered inheritance stack of themes
    /// (outermost first, innermost last) plus CSS `var(--x, fallback)` literals.
    pub fn resolve_theme_stack(&self, themes: &[&IssTheme]) -> IssStyle {
        if !self.has_theme_tokens() {
            return self.clone().into_owned();
        }
        let bindings = self.theme_bindings();
        let mut out = self.clone().into_owned();
        if bindings.is_empty() {
            out.hot.features = out.hot.features.without(FeatureFlags::HAS_THEME_TOKENS);
            return out;
        }
        let owned_bindings = bindings.to_vec();
        out.variants.clear_theme_bindings();
        for b in &owned_bindings {
            if b.key == VariantKey::BASE && b.chain.is_empty() {
                resolve_binding_ops(themes, b, |op| out.apply_op_raw(op));
            } else if b.chain.is_empty() {
                resolve_binding_ops(themes, b, |op| {
                    out.variants.push(VariantEntry { key: b.key, op });
                });
            } else {
                resolve_binding_ops(themes, b, |op| {
                    out.variants.push_extended(ExtendedVariantEntry {
                        key: b.key,
                        chain: b.chain,
                        op,
                    });
                });
            }
        }
        out.recompute_features();
        out
    }
}

impl TwStyle {
    /// Returns `true` when this compile-time style carries unresolved theme-variable tokens.
    #[inline]
    pub const fn has_theme_tokens(self) -> bool {
        self.0.features.contains(FeatureFlags::HAS_THEME_TOKENS)
    }

    /// Resolves theme-variable bindings against `theme`.
    #[inline]
    pub fn resolve_theme(self, theme: &IssTheme) -> IssStyle {
        StyleRef::Static(self.0).resolve_theme(theme)
    }
}

impl IssStyle {
    /// Returns all out-of-line theme-variable bindings attached to this style.
    #[inline]
    pub fn theme_bindings(&self) -> &[ThemeVarBinding] {
        self.variants.theme_bindings_slice()
    }

    /// Fast O(1) check returning `true` only when this style carries unresolved theme-variable tokens.
    #[inline]
    pub fn has_theme_tokens(&self) -> bool {
        self.hot.features.contains(FeatureFlags::HAS_THEME_TOKENS)
    }

    /// Resolves all theme-variable bindings against `theme`.
    #[inline]
    pub fn resolve_theme(&self, theme: &IssTheme) -> IssStyle {
        self.as_style_ref().resolve_theme(theme)
    }

    /// Resolves all theme-variable bindings against an inheritance stack of themes.
    #[inline]
    pub fn resolve_theme_stack(&self, themes: &[&IssTheme]) -> IssStyle {
        self.as_style_ref().resolve_theme_stack(themes)
    }
}
