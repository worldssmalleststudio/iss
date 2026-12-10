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
    Image,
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
    } else if let Some(rest) = trimmed.strip_prefix("image:") {
        (VarTypeHint::Image, rest.trim())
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

fn is_balanced_parens(s: &str) -> bool {
    let mut depth = 0i32;
    for b in s.bytes() {
        match b {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ => {}
        }
    }
    depth == 0
}

fn is_math_fn_expr(expr: &str) -> bool {
    let lower = expr.trim();
    if !lower.ends_with(')') || !is_balanced_parens(lower) {
        return false;
    }
    let prefixes = ["calc(", "clamp(", "min(", "max("];
    prefixes.iter().any(|p| {
        lower.len() >= p.len() && lower[..p.len()].eq_ignore_ascii_case(p)
    })
}

fn is_viewport_length_literal(expr: &str) -> bool {
    let s = expr.trim();
    for suffix in ["dvw", "dvh", "svw", "svh", "lvw", "lvh", "vmin", "vmax", "vw", "vh"] {
        if let Some(num) = s.strip_suffix(suffix) {
            if let Ok(v) = num.trim().parse::<f32>() {
                return v.is_finite();
            }
        }
    }
    false
}

/// Parses either a direct variable reference (`(--var)`, `[var(--var, fb)]`), a deferred
/// runtime math expression containing `var(--*)` (`[calc(720px+2*var(--pad))]`, `[clamp(...)]`),
/// or a viewport-dependent CSS math/length expression (`[min(560px,calc(100%-32px))]`,
/// `[calc(100vh-64px)]`, `[22vh]`).
fn parse_var_ref_or_calc(rest: &str, allow_alpha: bool, allow_calc: bool) -> Option<ParsedVarRef> {
    if let Some(v) = parse_var_ref(rest, allow_alpha) {
        return Some(v);
    }
    if !allow_calc {
        return None;
    }
    let inner = rest.strip_prefix('[')?.strip_suffix(']')?;
    let decoded = decode_tailwind_arbitrary_str(inner);
    let (hint, expr) = split_type_hint(&decoded);
    let expr = expr.trim();
    if expr.len() > 52 {
        return None;
    }
    let is_var_math = expr.contains("var(--") && is_math_fn_expr(expr);
    let is_static_vp_math = !expr.contains("var(--")
        && (is_math_fn_expr(expr) || is_viewport_length_literal(expr))
        && crate::theme::eval_theme_calc_expr(expr, &[], Some(1280.0), Some(800.0)).is_some();
    if !is_var_math && !is_static_vp_math {
        return None;
    }
    Some(ParsedVarRef {
        var_name: InlineStr::<40>::from_str(crate::style::ThemeVarPayload::CALC_VAR_SENTINEL),
        fallback: InlineStr::<52>::from_str(expr),
        alpha: OptF32::NONE,
        hint,
    })
}

fn is_inset_box_shadow_var(v: &ParsedVarRef) -> bool {
    match v.hint {
        VarTypeHint::Shadow => true,
        VarTypeHint::Color => false,
        _ => {
            if v.alpha.is_some() {
                return false;
            }
            let fb = terminal_fallback(v.fallback.as_str());
            if !fb.is_empty() {
                if parse_theme_color_str(fb).is_some() {
                    return false;
                }
                if crate::theme::parse_theme_shadow_str(fb).is_some() {
                    return true;
                }
            }
            let name = v.var_name.as_str();
            (name.starts_with("--inset-shadow-") || name.starts_with("--shadow-"))
                && !name.contains("color")
        }
    }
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

    // Signed spacing / margin / offset / translate / tracking utilities supporting leading `-`
    if let Some((target, mask, rest)) = match_margin_or_tracking(pos) {
        let allow_calc = !matches!(target, ThemeVarTarget::LetterSpacing);
        if looks_like_var_rhs(rest) || (allow_calc && looks_like_vp_math_rhs(rest)) {
            let v = parse_var_ref_or_calc(rest, false, allow_calc)
                .ok_or_else(|| ParseError::unknown(raw_token))?;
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

    // 0. Dynamic grid templates containing `var(--*)` (e.g. `grid-cols-[var(--side-w)_minmax(0,1fr)]`)
    if let Some((target, rest)) = token
        .strip_prefix("grid-cols-")
        .map(|r| (ThemeVarTarget::GridColsTemplate, r))
        .or_else(|| {
            token
                .strip_prefix("grid-rows-")
                .map(|r| (ThemeVarTarget::GridRowsTemplate, r))
        })
    {
        if looks_like_var_rhs(rest) {
            if let Some(v) = parse_var_ref(rest, false) {
                sink.push_theme_binding(ThemeVarBinding::new(
                    target,
                    0,
                    false,
                    OptF32::NONE,
                    v.var_name,
                    v.fallback,
                ));
                return Ok(true);
            }
            if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                let decoded = decode_tailwind_arbitrary_str(inner);
                let trimmed = decoded.trim();
                if trimmed.contains("var(--")
                    && is_balanced_parens(trimmed)
                    && trimmed.len() <= 52
                {
                    sink.push_theme_binding(ThemeVarBinding::new(
                        target,
                        0,
                        false,
                        OptF32::NONE,
                        InlineStr::<40>::from_str(crate::style::ThemeVarPayload::CALC_VAR_SENTINEL),
                        InlineStr::<52>::from_str(trimmed),
                    ));
                    return Ok(true);
                }
            }
            return Err(ParseError::unknown(raw_token));
        }
    }

    // 0b. `bg-(image:--*)` / `bg-[image:var(--*)]`
    if let Some(rest) = token.strip_prefix("bg-") {
        if looks_like_var_rhs(rest) {
            let v = parse_var_ref(rest, true).ok_or_else(|| ParseError::unknown(raw_token))?;
            let target = if v.hint == VarTypeHint::Image {
                ThemeVarTarget::BgImage
            } else {
                ThemeVarTarget::Bg
            };
            sink.push_theme_binding(ThemeVarBinding::new(
                target,
                0,
                false,
                if target == ThemeVarTarget::Bg {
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

    // 0c. `inset-shadow-(--*)` or `inset-shadow-[...var(--*)...]`
    if let Some(rest) = token.strip_prefix("inset-shadow-") {
        if looks_like_var_rhs(rest) {
            if let Some(v) = parse_var_ref(rest, true) {
                let target = if is_inset_box_shadow_var(&v) {
                    ThemeVarTarget::InsetBoxShadow
                } else {
                    ThemeVarTarget::InsetShadowColor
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
            if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                let decoded = decode_tailwind_arbitrary_str(inner);
                let trimmed = decoded.trim();
                if trimmed.contains("var(--")
                    && is_balanced_parens(trimmed)
                    && trimmed.len() <= 52
                {
                    sink.push_theme_binding(ThemeVarBinding::new(
                        ThemeVarTarget::InsetBoxShadow,
                        0,
                        false,
                        OptF32::NONE,
                        InlineStr::<40>::from_str(crate::style::ThemeVarPayload::CALC_VAR_SENTINEL),
                        InlineStr::<52>::from_str(trimmed),
                    ));
                    return Ok(true);
                }
            }
            return Err(ParseError::unknown(raw_token));
        }
    }

    // 0d. Filters, origin, and animation variable bindings
    if let Some((target, rest)) = token
        .strip_prefix("backdrop-blur-")
        .map(|r| (ThemeVarTarget::BackdropBlur, r))
        .or_else(|| token.strip_prefix("blur-").map(|r| (ThemeVarTarget::FilterBlur, r)))
        .or_else(|| {
            token
                .strip_prefix("backdrop-saturate-")
                .map(|r| (ThemeVarTarget::BackdropSaturate, r))
        })
        .or_else(|| {
            token
                .strip_prefix("saturate-")
                .map(|r| (ThemeVarTarget::FilterSaturate, r))
        })
        .or_else(|| {
            token
                .strip_prefix("origin-")
                .map(|r| (ThemeVarTarget::TransformOrigin, r))
        })
        .or_else(|| {
            token
                .strip_prefix("animate-")
                .map(|r| (ThemeVarTarget::Animation, r))
        })
    {
        if looks_like_var_rhs(rest) {
            let allow_calc = matches!(
                target,
                ThemeVarTarget::BackdropBlur | ThemeVarTarget::FilterBlur
            );
            let v = parse_var_ref_or_calc(rest, false, allow_calc)
                .ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.push_theme_binding(ThemeVarBinding::new(
                target,
                0,
                false,
                OptF32::NONE,
                v.var_name,
                v.fallback,
            ));
            return Ok(true);
        }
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

    // 2. Shadow color vs full box-shadow token (including `shadow-[inset_0_-1px_0_var(--color-hair)]`)
    if let Some(rest) = token.strip_prefix("shadow-") {
        if looks_like_var_rhs(rest) {
            if let Some(v) = parse_var_ref(rest, true) {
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
            if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                let decoded = decode_tailwind_arbitrary_str(inner);
                let trimmed = decoded.trim();
                if trimmed.contains("var(--")
                    && is_balanced_parens(trimmed)
                    && trimmed.len() <= 52
                {
                    sink.push_theme_binding(ThemeVarBinding::new(
                        ThemeVarTarget::BoxShadow,
                        0,
                        false,
                        OptF32::NONE,
                        InlineStr::<40>::from_str(crate::style::ThemeVarPayload::CALC_VAR_SENTINEL),
                        InlineStr::<52>::from_str(trimmed),
                    ));
                    return Ok(true);
                }
            }
            return Err(ParseError::unknown(raw_token));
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
            } else if target == ThemeVarTarget::CaretColor {
                sink.push_op(crate::style::StyleOp::CaretColor(
                    crate::style::CaretColor::Custom,
                ));
                sink.set_text_str(
                    crate::style::TextStrSlot::CaretColorCustom,
                    &binding.to_css_expr(),
                );
            }
            sink.push_theme_binding(binding);
            return Ok(true);
        }
    }

    // 5. `size-` emits both Width and Height bindings
    if let Some(rest) = token.strip_prefix("size-") {
        if looks_like_var_rhs(rest) || looks_like_vp_math_rhs(rest) {
            let v = parse_var_ref_or_calc(rest, false, true)
                .ok_or_else(|| ParseError::unknown(raw_token))?;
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
        let allow_calc = !matches!(
            target,
            ThemeVarTarget::FontFamily | ThemeVarTarget::TransitionTiming
        );
        if looks_like_var_rhs(rest) || (allow_calc && looks_like_vp_math_rhs(rest)) {
            let v = parse_var_ref_or_calc(rest, false, allow_calc)
                .ok_or_else(|| ParseError::unknown(raw_token))?;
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

/// Detects bracketed CSS math functions (`min(...)`, `max(...)`, `clamp(...)`, or `calc(...)`
/// containing viewport units) and standalone viewport-unit lengths (`[22vh]`, `[10vw]`) that
/// require deferred viewport-aware evaluation rather than static px/percent parsing.
fn looks_like_vp_math_rhs(rest: &str) -> bool {
    let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) else {
        return false;
    };
    let s = inner.trim();
    let s = s.strip_prefix("length:").map_or(s, str::trim);
    if is_viewport_length_literal(s) {
        return true;
    }
    if !s.ends_with(')') {
        return false;
    }
    let has_fn = |p: &str| s.len() >= p.len() && s[..p.len()].eq_ignore_ascii_case(p);
    if has_fn("min(") || has_fn("max(") || has_fn("clamp(") {
        return true;
    }
    if has_fn("calc(") {
        return s.contains("vw")
            || s.contains("vh")
            || s.contains("vmin")
            || s.contains("vmax");
    }
    false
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
    if let Some(r) = pos.strip_prefix("inset-x-") {
        return Some((ThemeVarTarget::PosOffset, 0b1010, r));
    }
    if let Some(r) = pos.strip_prefix("inset-y-") {
        return Some((ThemeVarTarget::PosOffset, 0b0101, r));
    }
    if let Some(r) = pos.strip_prefix("inset-") {
        return Some((ThemeVarTarget::PosOffset, 0b1111, r));
    }
    if let Some(r) = pos.strip_prefix("top-") {
        return Some((ThemeVarTarget::PosOffset, 0b0001, r));
    }
    if let Some(r) = pos.strip_prefix("right-") {
        return Some((ThemeVarTarget::PosOffset, 0b0010, r));
    }
    if let Some(r) = pos.strip_prefix("bottom-") {
        return Some((ThemeVarTarget::PosOffset, 0b0100, r));
    }
    if let Some(r) = pos.strip_prefix("left-") {
        return Some((ThemeVarTarget::PosOffset, 0b1000, r));
    }
    if let Some(r) = pos.strip_prefix("start-") {
        return Some((ThemeVarTarget::PosLogical, 0b01, r));
    }
    if let Some(r) = pos.strip_prefix("end-") {
        return Some((ThemeVarTarget::PosLogical, 0b10, r));
    }
    if let Some(r) = pos.strip_prefix("translate-x-") {
        return Some((ThemeVarTarget::Translate, 0b01, r));
    }
    if let Some(r) = pos.strip_prefix("translate-y-") {
        return Some((ThemeVarTarget::Translate, 0b10, r));
    }
    if let Some(r) = pos.strip_prefix("translate-") {
        return Some((ThemeVarTarget::Translate, 0b11, r));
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

fn is_valid_theme_token_ident(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 32
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn split_named_alpha(rest: &str) -> Option<(&str, OptF32)> {
    match split_top_level_slash(rest) {
        Some((l, r)) => {
            let a = parse_alpha_modifier_value(r)?;
            Some((l, OptF32::some(a)))
        }
        None => Some((rest, OptF32::NONE)),
    }
}

fn theme_value_to_fallback(val: &crate::theme::ThemeValue) -> InlineStr<52> {
    use crate::theme::ThemeValue;
    let formatted = match val {
        ThemeValue::Color(c) => {
            if c.a == 255 {
                format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
            } else {
                format!("#{:02x}{:02x}{:02x}{:02x}", c.r, c.g, c.b, c.a)
            }
        }
        ThemeValue::LengthPx(px) => format!("{px}px"),
        ThemeValue::Number(n) => format!("{n}"),
        ThemeValue::Font(s) | ThemeValue::Shadow(s) | ThemeValue::Raw(s) => s.clone(),
        ThemeValue::Ease([x1, y1, x2, y2]) => format!("cubic-bezier({x1},{y1},{x2},{y2})"),
    };
    if formatted.len() <= 52 {
        InlineStr::<52>::from_str(&formatted)
    } else {
        InlineStr::<52>::EMPTY
    }
}

fn push_named_var<T: StyleSink + ?Sized>(
    sink: &mut T,
    theme: &crate::theme::IssTheme,
    target: ThemeVarTarget,
    mask: u8,
    negate: bool,
    alpha: OptF32,
    canonical_var: &str,
) -> bool {
    if canonical_var.len() > 40 {
        return false;
    }
    let fallback = theme
        .get(canonical_var)
        .map(theme_value_to_fallback)
        .unwrap_or(InlineStr::<52>::EMPTY);
    sink.push_theme_binding(ThemeVarBinding::new(
        target,
        mask,
        negate,
        alpha,
        InlineStr::<40>::from_str(canonical_var),
        fallback,
    ));
    true
}

/// Resolves custom Tailwind CSS v4 `@theme` named utilities (e.g. `bg-frost-shell`, `text-ink`,
/// `border-hair`, `rounded-window`, `shadow-window-frost`, `inset-shadow-edge-frost`,
/// `backdrop-blur-frost`, `ease-out-quint`, `animate-fade-up`, `text-meta`, `tracking-ui`)
/// against tokens registered on `theme`, emitting dynamic [`ThemeVarBinding`]s with inline
/// fallbacks from `theme` so they work both standalone and with live `theme_provider` overrides.
pub(super) fn try_apply_named_theme_token<T: StyleSink + ?Sized>(
    sink: &mut T,
    token: &str,
    _raw_token: &str,
    theme: &crate::theme::IssTheme,
) -> Result<bool, ParseError> {
    let (neg, pos) = match token.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, token),
    };

    // Signed tracking (`tracking-ui`, `-tracking-ui`)
    if let Some(rest) = pos.strip_prefix("tracking-") {
        if is_valid_theme_token_ident(rest) {
            let var = format!("--tracking-{rest}");
            if theme.has_var(&var) {
                return Ok(push_named_var(
                    sink,
                    theme,
                    ThemeVarTarget::LetterSpacing,
                    0,
                    neg,
                    OptF32::NONE,
                    &var,
                ));
            }
        }
    }
    if neg {
        return Ok(false);
    }

    // `backdrop-blur-<name>` and `blur-<name>` -> `--blur-<name>`
    if let Some(rest) = token.strip_prefix("backdrop-blur-") {
        if is_valid_theme_token_ident(rest) {
            let var = format!("--blur-{rest}");
            if theme.has_var(&var) {
                return Ok(push_named_var(
                    sink,
                    theme,
                    ThemeVarTarget::BackdropBlur,
                    0,
                    false,
                    OptF32::NONE,
                    &var,
                ));
            }
        }
    }
    if let Some(rest) = token.strip_prefix("blur-") {
        if is_valid_theme_token_ident(rest) {
            let var = format!("--blur-{rest}");
            if theme.has_var(&var) {
                return Ok(push_named_var(
                    sink,
                    theme,
                    ThemeVarTarget::FilterBlur,
                    0,
                    false,
                    OptF32::NONE,
                    &var,
                ));
            }
        }
    }

    // `ease-<name>` -> `--ease-<name>`
    if let Some(rest) = token.strip_prefix("ease-") {
        if is_valid_theme_token_ident(rest) {
            let var = format!("--ease-{rest}");
            if theme.has_var(&var) {
                return Ok(push_named_var(
                    sink,
                    theme,
                    ThemeVarTarget::TransitionTiming,
                    0,
                    false,
                    OptF32::NONE,
                    &var,
                ));
            }
        }
    }

    // `animate-<name>` -> `--animate-<name>`
    if let Some(rest) = token.strip_prefix("animate-") {
        if is_valid_theme_token_ident(rest) {
            let var = format!("--animate-{rest}");
            if theme.has_var(&var) {
                return Ok(push_named_var(
                    sink,
                    theme,
                    ThemeVarTarget::Animation,
                    0,
                    false,
                    OptF32::NONE,
                    &var,
                ));
            }
        }
    }

    // `font-<name>` -> `--font-<name>`
    if let Some(rest) = token.strip_prefix("font-") {
        if is_valid_theme_token_ident(rest) {
            let var = format!("--font-{rest}");
            if theme.has_var(&var) {
                return Ok(push_named_var(
                    sink,
                    theme,
                    ThemeVarTarget::FontFamily,
                    0,
                    false,
                    OptF32::NONE,
                    &var,
                ));
            }
        }
    }

    // `leading-<name>` -> `--leading-<name>`
    if let Some(rest) = token.strip_prefix("leading-") {
        if is_valid_theme_token_ident(rest) {
            let var = format!("--leading-{rest}");
            if theme.has_var(&var) {
                return Ok(push_named_var(
                    sink,
                    theme,
                    ThemeVarTarget::LineHeight,
                    0,
                    false,
                    OptF32::NONE,
                    &var,
                ));
            }
        }
    }

    // `rounded*-<name>` -> `--radius-<name>`
    if let Some((target, mask, rest)) = match_length_or_font_prefix(token) {
        if matches!(
            target,
            ThemeVarTarget::BorderRadius | ThemeVarTarget::BorderRadiusLogical
        ) && is_valid_theme_token_ident(rest)
        {
            let var = format!("--radius-{rest}");
            if theme.has_var(&var) {
                return Ok(push_named_var(
                    sink,
                    theme,
                    target,
                    mask,
                    false,
                    OptF32::NONE,
                    &var,
                ));
            }
        }
    }

    // `inset-shadow-<name>[/<alpha>]` -> `--inset-shadow-<name>` (or `--color-<name>`)
    if let Some(rest) = token.strip_prefix("inset-shadow-") {
        if let Some((name, alpha)) = split_named_alpha(rest) {
            if is_valid_theme_token_ident(name) {
                if alpha.is_none() {
                    let svar = format!("--inset-shadow-{name}");
                    if theme.has_var(&svar) {
                        return Ok(push_named_var(
                            sink,
                            theme,
                            ThemeVarTarget::InsetBoxShadow,
                            0,
                            false,
                            OptF32::NONE,
                            &svar,
                        ));
                    }
                }
                let cvar = format!("--color-{name}");
                if theme.has_var(&cvar) {
                    return Ok(push_named_var(
                        sink,
                        theme,
                        ThemeVarTarget::InsetShadowColor,
                        0,
                        false,
                        alpha,
                        &cvar,
                    ));
                }
            }
        }
    }

    // `shadow-<name>[/<alpha>]` -> `--shadow-<name>` (or `--color-<name>`)
    if let Some(rest) = token.strip_prefix("shadow-") {
        if let Some((name, alpha)) = split_named_alpha(rest) {
            if is_valid_theme_token_ident(name) {
                if alpha.is_none() {
                    let svar = format!("--shadow-{name}");
                    if theme.has_var(&svar) {
                        return Ok(push_named_var(
                            sink,
                            theme,
                            ThemeVarTarget::BoxShadow,
                            0,
                            false,
                            OptF32::NONE,
                            &svar,
                        ));
                    }
                }
                let cvar = format!("--color-{name}");
                if theme.has_var(&cvar) {
                    return Ok(push_named_var(
                        sink,
                        theme,
                        ThemeVarTarget::ShadowColor,
                        0,
                        false,
                        alpha,
                        &cvar,
                    ));
                }
            }
        }
    }

    // `text-shadow-<name>[/<alpha>]` -> `--color-<name>`
    if let Some(rest) = token.strip_prefix("text-shadow-") {
        if let Some((name, alpha)) = split_named_alpha(rest) {
            if is_valid_theme_token_ident(name) {
                let cvar = format!("--color-{name}");
                if theme.has_var(&cvar) {
                    return Ok(push_named_var(
                        sink,
                        theme,
                        ThemeVarTarget::TextShadowColor,
                        0,
                        false,
                        alpha,
                        &cvar,
                    ));
                }
            }
        }
    }

    // `text-<name>[/<alpha>]` -> `--color-<name>` OR `--text-<name>` (+ optional `--text-<name>--line-height`)
    if let Some(rest) = token.strip_prefix("text-") {
        if let Some((name, alpha)) = split_named_alpha(rest) {
            if is_valid_theme_token_ident(name) {
                let cvar = format!("--color-{name}");
                if theme.has_var(&cvar) {
                    return Ok(push_named_var(
                        sink,
                        theme,
                        ThemeVarTarget::TextColor,
                        0,
                        false,
                        alpha,
                        &cvar,
                    ));
                }
                if alpha.is_none() {
                    let tvar = format!("--text-{name}");
                    if theme.has_var(&tvar) {
                        let ok = push_named_var(
                            sink,
                            theme,
                            ThemeVarTarget::FontSize,
                            0,
                            false,
                            OptF32::NONE,
                            &tvar,
                        );
                        let lh_var = format!("--text-{name}--line-height");
                        if ok && theme.has_var(&lh_var) {
                            push_named_var(
                                sink,
                                theme,
                                ThemeVarTarget::LineHeight,
                                0,
                                false,
                                OptF32::NONE,
                                &lh_var,
                            );
                        }
                        return Ok(ok);
                    }
                }
            }
        }
    }

    // `border[-side]-<name>[/<alpha>]` -> `--color-<name>`
    if let Some((side_mask, is_logical, is_uniform, rest)) = match_border_prefix(token) {
        if let Some((name, alpha)) = split_named_alpha(rest) {
            if is_valid_theme_token_ident(name) {
                let cvar = format!("--color-{name}");
                if theme.has_var(&cvar) {
                    let target = if is_uniform {
                        ThemeVarTarget::BorderColor
                    } else if is_logical {
                        ThemeVarTarget::BorderSideColorLogical
                    } else {
                        ThemeVarTarget::BorderSideColor
                    };
                    return Ok(push_named_var(
                        sink,
                        theme,
                        target,
                        side_mask,
                        false,
                        alpha,
                        &cvar,
                    ));
                }
            }
        }
    }

    // All other color utilities (`bg-*`, `fill-*`, `stroke-*`, `ring-*`, `inset-ring-*`, `outline-*`,
    // `decoration-*`, `divide-*`, `accent-*`, `caret-*`, `from-*`, `via-*`, `to-*`, `drop-shadow-*`,
    // `scrollbar-thumb-*`, `scrollbar-track-*`) -> `--color-<name>`
    if let Some((target, rest)) = match_color_prefix(token) {
        if let Some((name, alpha)) = split_named_alpha(rest) {
            if is_valid_theme_token_ident(name) {
                let cvar = format!("--color-{name}");
                if theme.has_var(&cvar) {
                    return Ok(push_named_var(
                        sink,
                        theme,
                        target,
                        0,
                        false,
                        alpha,
                        &cvar,
                    ));
                }
            }
        }
    }

    Ok(false)
}
