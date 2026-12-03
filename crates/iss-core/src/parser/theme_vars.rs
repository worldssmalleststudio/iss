//! Tailwind CSS v4 theme-variable reference parser:
//! - Shorthand `(--var)` and `(--var)/<alpha>`
//! - Typed shorthand `(length:--var)`, `(color:--var)/<alpha>`, `(family-name:--var)`, `(shadow:--var)`
//! - Arbitrary `[var(--var)]`, `[var(--var)]/<alpha>`, `[var(--var, fallback)]`, `[var(--var, fallback)]/<alpha>`
//! - Typed arbitrary `[length:var(--var, 1px)]`, `[color:var(--var, #fff)]`, `[family-name:var(--var)]`

use crate::color::parse_alpha_modifier_value;
use crate::style::{InlineStr, OptF32, ThemeVarBinding, ThemeVarTarget};
use crate::theme::{
    parse_theme_color_str, parse_theme_length_px_strict, split_balanced_var_expr,
};
use super::typography::decode_tailwind_arbitrary_str;
use super::visual::split_top_level_slash;
use super::{ParseError, StyleSink};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VarTypeHint {
    None,
    Color,
    Length,
    FamilyName,
    Shadow,
}

struct ParsedVarRef {
    var_name: InlineStr<40>,
    fallback: InlineStr<52>,
    alpha: OptF32,
    hint: VarTypeHint,
}

fn is_valid_css_var_name(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("--") else {
        return false;
    };
    !rest.is_empty()
        && name.len() <= 40
        && rest
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn split_type_hint(s: &str) -> (VarTypeHint, &str) {
    let trimmed = s.trim();
    if let Some(rest) = trimmed.strip_prefix("color:") {
        (VarTypeHint::Color, rest.trim())
    } else if let Some(rest) = trimmed.strip_prefix("length:") {
        (VarTypeHint::Length, rest.trim())
    } else if let Some(rest) = trimmed.strip_prefix("family-name:") {
        (VarTypeHint::FamilyName, rest.trim())
    } else if let Some(rest) = trimmed.strip_prefix("generic-name:") {
        (VarTypeHint::FamilyName, rest.trim())
    } else if let Some(rest) = trimmed.strip_prefix("shadow:") {
        (VarTypeHint::Shadow, rest.trim())
    } else {
        (VarTypeHint::None, trimmed)
    }
}

/// Parses a Tailwind v4 variable value RHS:
/// `(--var)`, `(--var)/25`, `(length:--var)`, `[var(--var)]`, `[var(--var, fallback)]/50`,
/// `[length:var(--var,1px)]`.
fn parse_var_ref(rest: &str, allow_alpha: bool) -> Option<ParsedVarRef> {
    let (lhs, alpha) = match split_top_level_slash(rest) {
        Some((l, r)) => {
            if !allow_alpha {
                return None;
            }
            let a = parse_alpha_modifier_value(r)?;
            (l, OptF32::some(a))
        }
        None => (rest, OptF32::NONE),
    };

    // Form 1: Tailwind v4 shorthand `(--var)` or `(hint:--var)`
    if let Some(inner) = lhs.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
        let (hint, name) = split_type_hint(inner);
        if !is_valid_css_var_name(name) {
            return None;
        }
        return Some(ParsedVarRef {
            var_name: InlineStr::<40>::from_str(name),
            fallback: InlineStr::<52>::EMPTY,
            alpha,
            hint,
        });
    }

    // Form 2: Arbitrary `[var(--var)]` or `[var(--var, fallback)]` or `[var(--a, var(--b, fallback))]`
    // (including Tailwind underscore-as-space syntax inside brackets, e.g. `[var(--a,_var(--b,_#22c55e))]`).
    if let Some(inner) = lhs.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let decoded = decode_tailwind_arbitrary_str(inner);
        let (hint, expr) = split_type_hint(&decoded);
        let (raw_name, raw_fb_opt) = split_balanced_var_expr(expr)?;
        let raw_fb = raw_fb_opt.unwrap_or("");
        if !is_valid_css_var_name(raw_name) || raw_fb.len() > 52 {
            return None;
        }
        return Some(ParsedVarRef {
            var_name: InlineStr::<40>::from_str(raw_name),
            fallback: InlineStr::<52>::from_str(raw_fb),
            alpha,
            hint,
        });
    }

    None
}

/// Unwraps nested `var(--b, var(--c, leaf))` fallbacks to inspect the terminal literal fallback.
fn terminal_fallback(mut fb: &str) -> &str {
    for _ in 0..8 {
        if let Some((_, Some(inner_fb))) = split_balanced_var_expr(fb) {
            fb = inner_fb;
        } else {
            break;
        }
    }
    fb
}

fn is_border_width_var(v: &ParsedVarRef) -> bool {
    match v.hint {
        VarTypeHint::Length => true,
        VarTypeHint::Color => false,
        _ => {
            if v.alpha.is_some() {
                return false;
            }
            let fb = terminal_fallback(v.fallback.as_str());
            if !fb.is_empty() {
                if parse_theme_length_px_strict(fb).is_some() {
                    return true;
                }
                if parse_theme_color_str(fb).is_some() {
                    return false;
                }
            }
            let name = v.var_name.as_str();
            !name.starts_with("--color-")
                && (name.contains("width")
                    || name.contains("border-w")
                    || name.starts_with("--spacing"))
        }
    }
}

fn is_box_shadow_var(v: &ParsedVarRef) -> bool {
    match v.hint {
        VarTypeHint::Shadow => true,
        VarTypeHint::Color => false,
        _ => {
            if v.alpha.is_some() {
                return false;
            }
            let fb = terminal_fallback(v.fallback.as_str());
            if !fb.is_empty() && parse_theme_color_str(fb).is_some() {
                return false;
            }
            let name = v.var_name.as_str();
            name.starts_with("--shadow-") && !name.contains("color")
        }
    }
}

/// Attempts to parse a Tailwind CSS v4 utility token referencing a CSS variable (`(--*)` or `[var(--*)]`).
/// Returns `Ok(true)` when handled, `Ok(false)` if the token does not use theme-variable syntax
/// (so normal static parsing continues), or `Err(ParseError)` for malformed variable tokens.
pub(super) fn try_apply_theme_var_token<T: StyleSink + ?Sized>(
    sink: &mut T,
    token: &str,
    raw_token: &str,
) -> Result<bool, ParseError> {
    let (neg, pos) = match token.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, token),
    };

    // Signed spacing / margin / tracking utilities supporting leading `-`
    if let Some((target, mask, rest)) = match_margin_or_tracking(pos) {
        if looks_like_var_rhs(rest) {
            let v = parse_var_ref(rest, false).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.push_theme_binding(ThemeVarBinding::new(
                target,
                mask,
                neg,
                OptF32::NONE,
                v.var_name,
                v.fallback,
            ));
            return Ok(true);
        }
    }
    if neg {
        return Ok(false);
    }

    // 1. Border width vs border color (uniform, physical sides, and logical sides)
    if let Some((side_mask, is_logical, is_uniform, rest)) = match_border_prefix(token) {
        if looks_like_var_rhs(rest) {
            let v = parse_var_ref(rest, true).ok_or_else(|| ParseError::unknown(raw_token))?;
            let target = if is_border_width_var(&v) {
                if is_logical {
                    ThemeVarTarget::BorderWidthLogical
                } else {
                    ThemeVarTarget::BorderWidth
                }
            } else if is_uniform {
                ThemeVarTarget::BorderColor
            } else if is_logical {
                ThemeVarTarget::BorderSideColorLogical
            } else {
                ThemeVarTarget::BorderSideColor
            };
            sink.push_theme_binding(ThemeVarBinding::new(
                target,
                side_mask,
                false,
                v.alpha,
                v.var_name,
                v.fallback,
            ));
            return Ok(true);
        }
    }

    // 2. Shadow color vs full box-shadow token
    if let Some(rest) = token.strip_prefix("shadow-") {
        if looks_like_var_rhs(rest) {
            let v = parse_var_ref(rest, true).ok_or_else(|| ParseError::unknown(raw_token))?;
            let target = if is_box_shadow_var(&v) {
                ThemeVarTarget::BoxShadow
            } else {
                ThemeVarTarget::ShadowColor
            };
            sink.push_theme_binding(ThemeVarBinding::new(
                target,
                0,
                false,
                v.alpha,
                v.var_name,
                v.fallback,
            ));
            return Ok(true);
        }
    }

    // 3. `text-` (text-shadow-* must be checked first!)
    if let Some(rest) = token.strip_prefix("text-shadow-") {
        if looks_like_var_rhs(rest) {
            let v = parse_var_ref(rest, true).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.push_theme_binding(ThemeVarBinding::new(
                ThemeVarTarget::TextShadowColor,
                0,
                false,
                v.alpha,
                v.var_name,
                v.fallback,
            ));
            return Ok(true);
        }
    }
    if let Some(rest) = token.strip_prefix("text-") {
        if looks_like_var_rhs(rest) {
            let v = parse_var_ref(rest, true).ok_or_else(|| ParseError::unknown(raw_token))?;
            let target = if v.hint == VarTypeHint::Length {
                ThemeVarTarget::FontSize
            } else {
                ThemeVarTarget::TextColor
            };
            sink.push_theme_binding(ThemeVarBinding::new(
                target,
                0,
                false,
                if target == ThemeVarTarget::TextColor {
                    v.alpha
                } else {
                    OptF32::NONE
                },
                v.var_name,
                v.fallback,
            ));
            return Ok(true);
        }
    }

    // 4. All remaining color utilities (supporting `/<alpha>` modifiers)
    if let Some((target, rest)) = match_color_prefix(token) {
        if looks_like_var_rhs(rest) {
            let v = parse_var_ref(rest, true).ok_or_else(|| ParseError::unknown(raw_token))?;
            let binding = ThemeVarBinding::new(
                target,
                0,
                false,
                v.alpha,
                v.var_name,
                v.fallback,
            );
            if target == ThemeVarTarget::AccentColor {
                sink.push_op(crate::style::StyleOp::AccentColor(
                    crate::style::AccentColor::Custom,
                ));
                sink.set_text_str(
                    crate::style::TextStrSlot::AccentColorCustom,
                    &binding.to_css_expr(),
                );
            }
            sink.push_theme_binding(binding);
            return Ok(true);
        }
    }

    // 5. `size-` emits both Width and Height bindings
    if let Some(rest) = token.strip_prefix("size-") {
        if looks_like_var_rhs(rest) {
            let v = parse_var_ref(rest, false).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.push_theme_binding(ThemeVarBinding::new(
                ThemeVarTarget::Width,
                0,
                false,
                OptF32::NONE,
                v.var_name,
                v.fallback,
            ));
            sink.push_theme_binding(ThemeVarBinding::new(
                ThemeVarTarget::Height,
                0,
                false,
                OptF32::NONE,
                v.var_name,
                v.fallback,
            ));
            return Ok(true);
        }
    }

    // 6. Padding, gap, sizing, border-radius, typography, and easing utilities
    if let Some((target, mask, rest)) = match_length_or_font_prefix(token) {
        if looks_like_var_rhs(rest) {
            let v = parse_var_ref(rest, false).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.push_theme_binding(ThemeVarBinding::new(
                target,
                mask,
                false,
                OptF32::NONE,
                v.var_name,
                v.fallback,
            ));
            return Ok(true);
        }
    }

    Ok(false)
}

#[inline]
fn looks_like_var_rhs(rest: &str) -> bool {
    rest.starts_with('(') || (rest.starts_with('[') && rest.contains("var(--"))
}

fn match_margin_or_tracking(pos: &str) -> Option<(ThemeVarTarget, u8, &str)> {
    if let Some(r) = pos.strip_prefix("m-") {
        return Some((ThemeVarTarget::Margin, 0b11111, r));
    }
    if let Some(r) = pos.strip_prefix("mx-") {
        return Some((ThemeVarTarget::Margin, 0b11010, r));
    }
    if let Some(r) = pos.strip_prefix("my-") {
        return Some((ThemeVarTarget::Margin, 0b00101, r));
    }
    if let Some(r) = pos.strip_prefix("mt-") {
        return Some((ThemeVarTarget::Margin, 0b00001, r));
    }
    if let Some(r) = pos.strip_prefix("mr-") {
        return Some((ThemeVarTarget::Margin, 0b10010, r));
    }
    if let Some(r) = pos.strip_prefix("mb-") {
        return Some((ThemeVarTarget::Margin, 0b00100, r));
    }
    if let Some(r) = pos.strip_prefix("ml-") {
        return Some((ThemeVarTarget::Margin, 0b11000, r));
    }
    if let Some(r) = pos.strip_prefix("ms-") {
        return Some((ThemeVarTarget::MarginLogical, 0b10001, r));
    }
    if let Some(r) = pos.strip_prefix("me-") {
        return Some((ThemeVarTarget::MarginLogical, 0b10010, r));
    }
    if let Some(r) = pos.strip_prefix("tracking-") {
        return Some((ThemeVarTarget::LetterSpacing, 0, r));
    }
    None
}

/// Returns `(mask, is_logical, is_uniform, rest)`.
fn match_border_prefix(tok: &str) -> Option<(u8, bool, bool, &str)> {
    if let Some(r) = tok.strip_prefix("border-t-") {
        return Some((0b0001, false, false, r));
    }
    if let Some(r) = tok.strip_prefix("border-r-") {
        return Some((0b0010, false, false, r));
    }
    if let Some(r) = tok.strip_prefix("border-b-") {
        return Some((0b0100, false, false, r));
    }
    if let Some(r) = tok.strip_prefix("border-l-") {
        return Some((0b1000, false, false, r));
    }
    if let Some(r) = tok.strip_prefix("border-x-") {
        return Some((0b1010, false, false, r));
    }
    if let Some(r) = tok.strip_prefix("border-y-") {
        return Some((0b0101, false, false, r));
    }
    if let Some(r) = tok.strip_prefix("border-s-") {
        return Some((0b01, true, false, r));
    }
    if let Some(r) = tok.strip_prefix("border-e-") {
        return Some((0b10, true, false, r));
    }
    if let Some(r) = tok.strip_prefix("border-") {
        return Some((0b1111, false, true, r));
    }
    None
}

fn match_color_prefix(tok: &str) -> Option<(ThemeVarTarget, &str)> {
    const TABLE: &[(&str, ThemeVarTarget)] = &[
        ("scrollbar-thumb-", ThemeVarTarget::ScrollbarThumb),
        ("scrollbar-track-", ThemeVarTarget::ScrollbarTrack),
        ("inset-shadow-", ThemeVarTarget::InsetShadowColor),
        ("drop-shadow-", ThemeVarTarget::DropShadowColor),
        ("inset-ring-", ThemeVarTarget::InsetRingColor),
        ("decoration-", ThemeVarTarget::DecorationColor),
        ("outline-", ThemeVarTarget::OutlineColor),
        ("divide-", ThemeVarTarget::DivideColor),
        ("accent-", ThemeVarTarget::AccentColor),
        ("stroke-", ThemeVarTarget::SvgStroke),
        ("caret-", ThemeVarTarget::CaretColor),
        ("ring-", ThemeVarTarget::RingColor),
        ("from-", ThemeVarTarget::BgFromColor),
        ("fill-", ThemeVarTarget::SvgFill),
        ("via-", ThemeVarTarget::BgViaColor),
        ("bg-", ThemeVarTarget::Bg),
        ("to-", ThemeVarTarget::BgToColor),
    ];
    for &(prefix, target) in TABLE {
        if let Some(rest) = tok.strip_prefix(prefix) {
            return Some((target, rest));
        }
    }
    None
}

fn match_length_or_font_prefix(tok: &str) -> Option<(ThemeVarTarget, u8, &str)> {
    const TABLE: &[(&str, ThemeVarTarget, u8)] = &[
        // Padding
        ("p-", ThemeVarTarget::Pad, 0b1111),
        ("px-", ThemeVarTarget::Pad, 0b1010),
        ("py-", ThemeVarTarget::Pad, 0b0101),
        ("pt-", ThemeVarTarget::Pad, 0b0001),
        ("pr-", ThemeVarTarget::Pad, 0b0010),
        ("pb-", ThemeVarTarget::Pad, 0b0100),
        ("pl-", ThemeVarTarget::Pad, 0b1000),
        ("ps-", ThemeVarTarget::PadLogical, 0b01),
        ("pe-", ThemeVarTarget::PadLogical, 0b10),
        // Gap
        ("gap-x-", ThemeVarTarget::Gap, 0b01),
        ("gap-y-", ThemeVarTarget::Gap, 0b10),
        ("gap-", ThemeVarTarget::Gap, 0b11),
        // Sizing (longer prefixes before shorter!)
        ("min-inline-", ThemeVarTarget::MinInlineSize, 0),
        ("max-inline-", ThemeVarTarget::MaxInlineSize, 0),
        ("min-block-", ThemeVarTarget::MinBlockSize, 0),
        ("max-block-", ThemeVarTarget::MaxBlockSize, 0),
        ("inline-", ThemeVarTarget::InlineSize, 0),
        ("block-", ThemeVarTarget::BlockSize, 0),
        ("min-w-", ThemeVarTarget::MinWidth, 0),
        ("max-w-", ThemeVarTarget::MaxWidth, 0),
        ("min-h-", ThemeVarTarget::MinHeight, 0),
        ("max-h-", ThemeVarTarget::MaxHeight, 0),
        ("w-", ThemeVarTarget::Width, 0),
        ("h-", ThemeVarTarget::Height, 0),
        // Border radius (longer prefixes before shorter!)
        ("rounded-tl-", ThemeVarTarget::BorderRadius, 0b0001),
        ("rounded-tr-", ThemeVarTarget::BorderRadius, 0b0010),
        ("rounded-br-", ThemeVarTarget::BorderRadius, 0b0100),
        ("rounded-bl-", ThemeVarTarget::BorderRadius, 0b1000),
        ("rounded-ss-", ThemeVarTarget::BorderRadiusLogical, 0b0001),
        ("rounded-se-", ThemeVarTarget::BorderRadiusLogical, 0b0010),
        ("rounded-ee-", ThemeVarTarget::BorderRadiusLogical, 0b0100),
        ("rounded-es-", ThemeVarTarget::BorderRadiusLogical, 0b1000),
        ("rounded-t-", ThemeVarTarget::BorderRadius, 0b0011),
        ("rounded-r-", ThemeVarTarget::BorderRadius, 0b0110),
        ("rounded-b-", ThemeVarTarget::BorderRadius, 0b1100),
        ("rounded-l-", ThemeVarTarget::BorderRadius, 0b1001),
        ("rounded-s-", ThemeVarTarget::BorderRadiusLogical, 0b1001),
        ("rounded-e-", ThemeVarTarget::BorderRadiusLogical, 0b0110),
        ("rounded-", ThemeVarTarget::BorderRadius, 0b1111),
        // Typography & Motion
        ("font-", ThemeVarTarget::FontFamily, 0),
        ("leading-", ThemeVarTarget::LineHeight, 0),
        ("ease-", ThemeVarTarget::TransitionTiming, 0),
    ];
    for &(prefix, target, mask) in TABLE {
        if let Some(rest) = tok.strip_prefix(prefix) {
            return Some((target, mask, rest));
        }
    }
    None
}
