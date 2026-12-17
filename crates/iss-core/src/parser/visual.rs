//! Backgrounds, gradients, borders, outlines, rings, dividers, shadows, and mask utility parsers.

use super::typography::decode_tailwind_arbitrary_str;
use crate::color::{
    parse_alpha_modifier_value, parse_arbitrary_color, parse_color_token, parse_light_dark,
    split_top_level_color_slash, IssColor,
};
use crate::storage::OwnedStorage;
use crate::values::{AlphaMod, ColorExpr};
use crate::style::*;
use super::helpers::*;
use super::{ParseError, StyleSink};

pub(super) fn try_apply_signed_effects_and_bg_prefix<T: StyleSink>(
    style: &mut T,
    token: &str,
    pos_tok: &str,
    neg_offset: bool,
    raw_token: &str,
) -> Result<bool, ParseError> {
    // Section 8 prefix-order-sensitive utilities BEFORE positioning `inset-*`:
    if !neg_offset {
        if let Some(rest) = token.strip_prefix("inset-shadow-") {
            apply_inset_shadow_rest(style, rest, raw_token)?;
            return Ok(true);
        }
        if let Some(rest) = token.strip_prefix("inset-ring-") {
            apply_inset_ring_rest(style, rest, raw_token)?;
            return Ok(true);
        }
    }

    // Signed/unsigned mask-linear-* and mask-conic-*:
    if let Some(rest) = pos_tok.strip_prefix("mask-linear-from-") {
        if neg_offset {
            return Err(ParseError::unknown(raw_token));
        }
        apply_mask_stop(style, 1 << 4, false, rest, raw_token)?;
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("mask-linear-to-") {
        if neg_offset {
            return Err(ParseError::unknown(raw_token));
        }
        apply_mask_stop(style, 1 << 4, true, rest, raw_token)?;
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("mask-linear-") {
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let decoded = decode_tailwind_arbitrary_str(inner);
            let trimmed = decoded.trim();
            if let Some(deg) = parse_css_angle_deg(trimmed) {
                style.set_mask_linear_angle(if neg_offset { -deg } else { deg });
                return Ok(true);
            }
            if !neg_offset && trimmed.contains(',') {
                let css_grad = format!("linear-gradient({trimmed})");
                let decl = super::spec_ast::parse_mask_image_decl_str(&css_grad)
                    .ok_or_else(|| ParseError::unknown(raw_token))?;
                style.set_mask_image_decl(decl);
                return Ok(true);
            }
            return Err(ParseError::unknown(raw_token));
        }
        let deg = parse_nonneg_decimal_token(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_mask_linear_angle(if neg_offset { -deg } else { deg });
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("mask-conic-from-") {
        if neg_offset {
            return Err(ParseError::unknown(raw_token));
        }
        apply_mask_stop(style, 1 << 6, false, rest, raw_token)?;
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("mask-conic-to-") {
        if neg_offset {
            return Err(ParseError::unknown(raw_token));
        }
        apply_mask_stop(style, 1 << 6, true, rest, raw_token)?;
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("mask-conic-") {
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let decoded = decode_tailwind_arbitrary_str(inner);
            let trimmed = decoded.trim();
            if let Some(deg) = parse_css_angle_deg(trimmed) {
                style.set_mask_conic_angle(if neg_offset { -deg } else { deg });
                return Ok(true);
            }
            if !neg_offset && trimmed.contains(',') {
                let css_grad = format!("conic-gradient({trimmed})");
                let decl = super::spec_ast::parse_mask_image_decl_str(&css_grad)
                    .ok_or_else(|| ParseError::unknown(raw_token))?;
                style.set_mask_image_decl(decl);
                return Ok(true);
            }
            return Err(ParseError::unknown(raw_token));
        }
        let deg = parse_nonneg_decimal_token(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_mask_conic_angle(if neg_offset { -deg } else { deg });
        return Ok(true);
    }

    // Unsigned mask-* utilities (#111..#119)
    if !neg_offset && token.starts_with("mask-") {
        if let Some(inner) = token
            .strip_prefix("mask-position-[")
            .and_then(|s| s.strip_suffix(']'))
        {
            let (x, y) = parse_css_position_expr(inner)
                .ok_or_else(|| ParseError::unknown(raw_token))?;
            style.set_mask_pos_exprs(x, y);
            return Ok(true);
        }
        if let Some(inner) = token
            .strip_prefix("mask-size-[")
            .and_then(|s| s.strip_suffix(']'))
        {
            let (w, h) = parse_bg_size_arbitrary(inner)
                .ok_or_else(|| ParseError::unknown(raw_token))?;
            style.set_mask_size_custom(w, h);
            return Ok(true);
        }
        if let Some(inner) = token
            .strip_prefix("mask-radial-at-[")
            .and_then(|s| s.strip_suffix(']'))
        {
            let (x, y) = parse_bg_position_arbitrary(inner)
                .ok_or_else(|| ParseError::unknown(raw_token))?;
            style.set_mask_radial_at(x, y);
            return Ok(true);
        }
        if let Some(inner) = token
            .strip_prefix("mask-radial-[")
            .and_then(|s| s.strip_suffix(']'))
        {
            let decoded = decode_tailwind_arbitrary_str(inner);
            let trimmed = decoded.trim();
            if trimmed.is_empty() {
                return Err(ParseError::unknown(raw_token));
            }
            if let Some((shape, extent, at)) = parse_radial_arbitrary(inner) {
                style.set_mask_radial();
                if let Some(sh) = shape {
                    style.set_mask_radial_shape(sh);
                }
                if let Some(ex) = extent {
                    style.set_mask_radial_extent(ex);
                }
                if let Some((ax, ay)) = at {
                    style.set_mask_radial_at(ax, ay);
                }
                return Ok(true);
            }
            if trimmed.contains(',') {
                let css_grad = format!("radial-gradient({trimmed})");
                let decl = super::spec_ast::parse_mask_image_decl_str(&css_grad)
                    .ok_or_else(|| ParseError::unknown(raw_token))?;
                style.set_mask_image_decl(decl);
                return Ok(true);
            }
            if let Some((w, h)) = parse_bg_size_arbitrary(inner) {
                style.set_mask_radial();
                style.set_mask_size_custom(w, h);
                return Ok(true);
            }
            return Err(ParseError::unknown(raw_token));
        }
        if let Some(rest) = token.strip_prefix("mask-t-from-") {
            apply_mask_stop(style, 1 << 0, false, rest, raw_token)?;
            return Ok(true);
        }
        if let Some(rest) = token.strip_prefix("mask-t-to-") {
            apply_mask_stop(style, 1 << 0, true, rest, raw_token)?;
            return Ok(true);
        }
        if let Some(rest) = token.strip_prefix("mask-r-from-") {
            apply_mask_stop(style, 1 << 1, false, rest, raw_token)?;
            return Ok(true);
        }
        if let Some(rest) = token.strip_prefix("mask-r-to-") {
            apply_mask_stop(style, 1 << 1, true, rest, raw_token)?;
            return Ok(true);
        }
        if let Some(rest) = token.strip_prefix("mask-b-from-") {
            apply_mask_stop(style, 1 << 2, false, rest, raw_token)?;
            return Ok(true);
        }
        if let Some(rest) = token.strip_prefix("mask-b-to-") {
            apply_mask_stop(style, 1 << 2, true, rest, raw_token)?;
            return Ok(true);
        }
        if let Some(rest) = token.strip_prefix("mask-l-from-") {
            apply_mask_stop(style, 1 << 3, false, rest, raw_token)?;
            return Ok(true);
        }
        if let Some(rest) = token.strip_prefix("mask-l-to-") {
            apply_mask_stop(style, 1 << 3, true, rest, raw_token)?;
            return Ok(true);
        }
        if let Some(rest) = token.strip_prefix("mask-x-from-") {
            apply_mask_stop(style, (1 << 1) | (1 << 3), false, rest, raw_token)?;
            return Ok(true);
        }
        if let Some(rest) = token.strip_prefix("mask-x-to-") {
            apply_mask_stop(style, (1 << 1) | (1 << 3), true, rest, raw_token)?;
            return Ok(true);
        }
        if let Some(rest) = token.strip_prefix("mask-y-from-") {
            apply_mask_stop(style, (1 << 0) | (1 << 2), false, rest, raw_token)?;
            return Ok(true);
        }
        if let Some(rest) = token.strip_prefix("mask-y-to-") {
            apply_mask_stop(style, (1 << 0) | (1 << 2), true, rest, raw_token)?;
            return Ok(true);
        }
        if let Some(rest) = token.strip_prefix("mask-radial-from-") {
            apply_mask_stop(style, 1 << 5, false, rest, raw_token)?;
            return Ok(true);
        }
        if let Some(rest) = token.strip_prefix("mask-radial-to-") {
            apply_mask_stop(style, 1 << 5, true, rest, raw_token)?;
            return Ok(true);
        }
        if let Some(inner) = token
            .strip_prefix("mask-[")
            .and_then(|s| s.strip_suffix(']'))
        {
            if inner.is_empty() {
                return Err(ParseError::unknown(raw_token));
            }
            if let Some(len_inner) = inner.strip_prefix("length:") {
                let (w, h) = parse_bg_size_arbitrary(len_inner)
                    .ok_or_else(|| ParseError::unknown(raw_token))?;
                style.set_mask_size_custom(w, h);
                return Ok(true);
            }
            if let Some(pos_inner) = inner.strip_prefix("position:") {
                let (x, y) = parse_css_position_expr(pos_inner)
                    .ok_or_else(|| ParseError::unknown(raw_token))?;
                style.set_mask_pos_exprs(x, y);
                return Ok(true);
            }
            let decoded = decode_tailwind_arbitrary_str(inner);
            let decl = super::spec_ast::parse_mask_image_decl_str(&decoded)
                .ok_or_else(|| ParseError::unknown(raw_token))?;
            style.set_mask_image_decl(decl);
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }

    if let Some(rest) = pos_tok.strip_prefix("inset-x-") {
        let v = parse_signed_offset(rest, neg_offset).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pos(None, Some(v), None, Some(v));
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("inset-y-") {
        let v = parse_signed_offset(rest, neg_offset).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pos(Some(v), None, Some(v), None);
        return Ok(true);
    }
    Ok(false)
}

/// Parses Tailwind color utility values that can only be resolved at use time: `current/<alpha>`
/// (Tailwind v4 lowers it to `color-mix(in oklab, currentcolor <alpha>, transparent)`) and
/// arbitrary CSS Color 5 `[light-dark(<light>,<dark>)]` with an optional `/<alpha>` modifier.
/// Returns `None` for every statically resolvable color so callers keep their solid fast path.
pub(super) fn parse_deferred_color_utility(rest: &str) -> Option<ColorExpr<OwnedStorage>> {
    let (base, alpha) = match split_top_level_color_slash(rest) {
        Some((b, op)) => (b, Some(parse_alpha_modifier_value(op)?)),
        None => (rest, None),
    };
    if base == "current" {
        return alpha.map(|a| ColorExpr::CurrentColor {
            alpha: Some(AlphaMod::Fixed(a)),
        });
    }
    let inner = base.strip_prefix('[')?.strip_suffix(']')?;
    let decoded = decode_tailwind_arbitrary_str(inner);
    let value = decoded.trim();
    let value = value.strip_prefix("color:").map_or(value, str::trim);
    let (light, dark) = parse_light_dark(value)?;
    Some(match alpha {
        Some(a) => ColorExpr::LightDark {
            light: light.with_opacity(a),
            dark: dark.with_opacity(a),
        },
        None => ColorExpr::LightDark { light, dark },
    })
}

pub(super) fn try_apply_bg_border_outline_prefix<T: StyleSink>(
    style: &mut T,
    token: &str,
    raw_token: &str,
) -> Result<bool, ParseError> {
    // Gradient color stops: from-*, via-*, to-*
    if let Some(rest) = token.strip_prefix("from-") {
        if rest == "inherit" {
            style.set_bg_from_color_keyword(BgColorKeyword::Inherit);
            return Ok(true);
        }
        if rest == "current" {
            style.set_bg_from_color_keyword(BgColorKeyword::Current);
            return Ok(true);
        }
        if let Some(pct) = parse_grad_stop_pct(rest) {
            style.set_bg_from_pos(pct);
            return Ok(true);
        }
        if let Some(color) = parse_color_token(rest) {
            style.set_bg_from_color(color);
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }
    if let Some(rest) = token.strip_prefix("via-") {
        if rest == "inherit" {
            style.set_bg_via_color_keyword(BgColorKeyword::Inherit);
            return Ok(true);
        }
        if rest == "current" {
            style.set_bg_via_color_keyword(BgColorKeyword::Current);
            return Ok(true);
        }
        if let Some(pct) = parse_grad_stop_pct(rest) {
            style.set_bg_via_pos(pct);
            return Ok(true);
        }
        if let Some(color) = parse_color_token(rest) {
            style.set_bg_via_color(color);
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }
    if let Some(rest) = token.strip_prefix("to-") {
        if rest == "inherit" {
            style.set_bg_to_color_keyword(BgColorKeyword::Inherit);
            return Ok(true);
        }
        if rest == "current" {
            style.set_bg_to_color_keyword(BgColorKeyword::Current);
            return Ok(true);
        }
        if let Some(pct) = parse_grad_stop_pct(rest) {
            style.set_bg_to_pos(pct);
            return Ok(true);
        }
        if let Some(color) = parse_color_token(rest) {
            style.set_bg_to_color(color);
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }

    // Background arbitrary position, size, image, or color: bg-*
    if let Some(inner) = token
        .strip_prefix("bg-position-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        let (x, y) = parse_css_position_expr(inner)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_bg_position_exprs(x, y);
        return Ok(true);
    }
    if let Some(inner) = token
        .strip_prefix("bg-size-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        let (w, h) = parse_bg_size_arbitrary(inner)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_bg_size_custom(w, h);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("bg-") {
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            if let Some(len_inner) = inner.strip_prefix("length:") {
                let (w, h) = parse_bg_size_arbitrary(len_inner)
                    .ok_or_else(|| ParseError::unknown(raw_token))?;
                style.set_bg_size_custom(w, h);
                return Ok(true);
            }
            if let Some(pos_inner) = inner.strip_prefix("position:") {
                let (x, y) = parse_css_position_expr(pos_inner)
                    .ok_or_else(|| ParseError::unknown(raw_token))?;
                style.set_bg_position_exprs(x, y);
                return Ok(true);
            }
            if let Some(img_inner) = inner.strip_prefix("image:") {
                let decoded = decode_tailwind_arbitrary_str(img_inner);
                let decl = super::spec_ast::parse_bg_image_decl_str(&decoded)
                    .ok_or_else(|| ParseError::unknown(raw_token))?;
                style.set_bg_image_decl(decl);
                return Ok(true);
            }
            if inner.starts_with("url(")
                || inner.starts_with("linear-gradient(")
                || inner.starts_with("radial-gradient(")
                || inner.starts_with("conic-gradient(")
                || inner.starts_with("repeating-linear-gradient(")
                || inner.starts_with("repeating-radial-gradient(")
                || inner.starts_with("repeating-conic-gradient(")
            {
                let decoded = decode_tailwind_arbitrary_str(inner);
                let decl = super::spec_ast::parse_bg_image_decl_str(&decoded)
                    .ok_or_else(|| ParseError::unknown(raw_token))?;
                style.set_bg_image_decl(decl);
                return Ok(true);
            }
        }
        if let Some(expr) = parse_deferred_color_utility(rest) {
            style.push_base(crate::schema::PropValue::BackgroundColor(expr));
            return Ok(true);
        }
        let color = parse_color_token(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_bg(color);
        return Ok(true);
    }

    // Opacity: opacity-*
    if let Some(rest) = token.strip_prefix("opacity-") {
        let op = parse_opacity(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_opacity(op);
        return Ok(true);
    }

    // Per-side, logical, and uniform border widths & colors: border-t/r/b/l/x/y/s/e-*, border-*
    for (prefix, mask, is_logical) in [
        ("border-t-", 0b0001u8, false),
        ("border-r-", 0b0010u8, false),
        ("border-b-", 0b0100u8, false),
        ("border-l-", 0b1000u8, false),
        ("border-x-", 0b1010u8, false),
        ("border-y-", 0b0101u8, false),
        ("border-s-", 0b0001u8, true),
        ("border-e-", 0b0010u8, true),
    ] {
        if let Some(rest) = token.strip_prefix(prefix) {
            if rest == "inherit" {
                if is_logical {
                    style.set_border_side_color_keyword_logical(mask, BorderColorKeyword::Inherit);
                } else {
                    style.set_border_side_color_keyword(mask, BorderColorKeyword::Inherit);
                }
                return Ok(true);
            }
            if rest == "current" {
                if is_logical {
                    style.set_border_side_color_keyword_logical(mask, BorderColorKeyword::Current);
                } else {
                    style.set_border_side_color_keyword(mask, BorderColorKeyword::Current);
                }
                return Ok(true);
            }
            if let Some(w) = parse_border_width(rest) {
                if is_logical {
                    style.set_border_width_logical(mask, w);
                } else {
                    style.set_border_widths(
                        ((mask & 1) != 0).then_some(w),
                        ((mask & 2) != 0).then_some(w),
                        ((mask & 4) != 0).then_some(w),
                        ((mask & 8) != 0).then_some(w),
                    );
                }
                return Ok(true);
            }
            if let Some(expr) = parse_deferred_color_utility(rest) {
                if is_logical {
                    style.set_border_color_expr_logical(mask, expr);
                } else {
                    style.set_border_color_expr_sides(mask, expr);
                }
                return Ok(true);
            }
            if let Some(color) = parse_color_token(rest) {
                if is_logical {
                    style.set_border_side_color_logical(mask, color);
                } else {
                    style.set_border_side_color(mask, color);
                }
                return Ok(true);
            }
            return Err(ParseError::unknown(raw_token));
        }
    }
    // Section 10 Tables (#140..#143) MUST run before generic `border-*` color/width match!
    if (matches!(
        token,
        "border-collapse"
            | "border-separate"
            | "table-auto"
            | "table-fixed"
            | "caption-top"
            | "caption-bottom"
    ) || token.starts_with("border-spacing-"))
        && super::transforms::try_apply_table_transform_token(style, token, raw_token)?
    {
        return Ok(true);
    }

    if let Some(rest) = token.strip_prefix("border-") {
        if let Some(w) = parse_border_width(rest) {
            style.set_border_widths(Some(w), Some(w), Some(w), Some(w));
            return Ok(true);
        }
        if let Some(expr) = parse_deferred_color_utility(rest) {
            style.set_border_color_expr_sides(0b1111, expr);
            return Ok(true);
        }
        if let Some(color) = parse_color_token(rest) {
            style.set_border_color(color);
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }

    // Outline width & color: outline-*
    if let Some(rest) = token.strip_prefix("outline-") {
        if let Some(w) = parse_border_width(rest) {
            style.set_outline_width(w);
            return Ok(true);
        }
        if let Some(color) = parse_color_token(rest) {
            style.set_outline_color(OutlineColor::Color(color));
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }

    // Ring width & color: ring-*
    if let Some(rest) = token.strip_prefix("ring-") {
        if let Some(w) = parse_ring_width(rest) {
            style.set_ring_width(w);
            return Ok(true);
        }
        if let Some(color) = parse_color_token(rest) {
            style.set_ring_color(color);
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }

    // Dividers: divide-y-*, divide-x-*, divide-<color>
    if let Some(rest) = token.strip_prefix("divide-y-") {
        let w = parse_border_width(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_divide_y(w);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("divide-x-") {
        let w = parse_border_width(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_divide_x(w);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("divide-") {
        let color = parse_color_token(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_divide_color(color);
        return Ok(true);
    }

    Ok(false)
}

pub(super) fn parse_rounded_token_logical(token: &str) -> Option<([Option<f32>; 4], bool)> {
    let corners = parse_rounded_token(token)?;
    let is_logical = matches!(
        token,
        "rounded-s" | "rounded-e" | "rounded-ss" | "rounded-se" | "rounded-ee" | "rounded-es"
    ) || token
        .strip_prefix("rounded-")
        .is_some_and(|rest| {
            rest.starts_with("s-")
                || rest.starts_with("e-")
                || rest.starts_with("ss-")
                || rest.starts_with("se-")
                || rest.starts_with("ee-")
                || rest.starts_with("es-")
        });
    Some((corners, is_logical))
}

pub(super) fn parse_rounded_token(token: &str) -> Option<[Option<f32>; 4]> {
    match token {
        "rounded" => return Some([Some(4.0), Some(4.0), Some(4.0), Some(4.0)]),
        "rounded-t" => return Some([Some(4.0), Some(4.0), None, None]),
        "rounded-r" | "rounded-e" => return Some([None, Some(4.0), Some(4.0), None]),
        "rounded-b" => return Some([None, None, Some(4.0), Some(4.0)]),
        "rounded-l" | "rounded-s" => return Some([Some(4.0), None, None, Some(4.0)]),
        "rounded-tl" | "rounded-ss" => return Some([Some(4.0), None, None, None]),
        "rounded-tr" | "rounded-se" => return Some([None, Some(4.0), None, None]),
        "rounded-br" | "rounded-ee" => return Some([None, None, Some(4.0), None]),
        "rounded-bl" | "rounded-es" => return Some([None, None, None, Some(4.0)]),
        _ => {}
    }

    let rest = token.strip_prefix("rounded-")?;
    if let Some(r_tok) = rest.strip_prefix("tl-").or_else(|| rest.strip_prefix("ss-")) {
        let r = parse_border_radius(r_tok)?;
        return Some([Some(r), None, None, None]);
    }
    if let Some(r_tok) = rest.strip_prefix("tr-").or_else(|| rest.strip_prefix("se-")) {
        let r = parse_border_radius(r_tok)?;
        return Some([None, Some(r), None, None]);
    }
    if let Some(r_tok) = rest.strip_prefix("br-").or_else(|| rest.strip_prefix("ee-")) {
        let r = parse_border_radius(r_tok)?;
        return Some([None, None, Some(r), None]);
    }
    if let Some(r_tok) = rest.strip_prefix("bl-").or_else(|| rest.strip_prefix("es-")) {
        let r = parse_border_radius(r_tok)?;
        return Some([None, None, None, Some(r)]);
    }
    if let Some(r_tok) = rest.strip_prefix("t-") {
        let r = parse_border_radius(r_tok)?;
        return Some([Some(r), Some(r), None, None]);
    }
    if let Some(r_tok) = rest.strip_prefix("r-").or_else(|| rest.strip_prefix("e-")) {
        let r = parse_border_radius(r_tok)?;
        return Some([None, Some(r), Some(r), None]);
    }
    if let Some(r_tok) = rest.strip_prefix("b-") {
        let r = parse_border_radius(r_tok)?;
        return Some([None, None, Some(r), Some(r)]);
    }
    if let Some(r_tok) = rest.strip_prefix("l-").or_else(|| rest.strip_prefix("s-")) {
        let r = parse_border_radius(r_tok)?;
        return Some([Some(r), None, None, Some(r)]);
    }

    let r = parse_border_radius(rest)?;
    Some([Some(r), Some(r), Some(r), Some(r)])
}


pub(super) fn split_gradient_interp(rest: &str) -> Option<(&str, Option<GradientInterp>)> {
    let mut depth: i32 = 0;
    let mut slash_pos: Option<usize> = None;
    for (idx, b) in rest.bytes().enumerate() {
        match b {
            b'[' => depth += 1,
            b']' => depth -= 1,
            b'/' if depth == 0 => {
                slash_pos = Some(idx);
                break;
            }
            _ => {}
        }
    }
    match slash_pos {
        Some(pos) => {
            let core = &rest[..pos];
            let m = &rest[pos + 1..];
            let interp = match m {
                "oklab" => GradientInterp::Oklab,
                "oklch" => GradientInterp::Oklch,
                "srgb" => GradientInterp::Srgb,
                "hsl" => GradientInterp::Hsl,
                "longer" | "oklch-longer" => GradientInterp::OklchLonger,
                "shorter" | "oklch-shorter" => GradientInterp::OklchShorter,
                "increasing" | "oklch-increasing" => GradientInterp::OklchIncreasing,
                "decreasing" | "oklch-decreasing" => GradientInterp::OklchDecreasing,
                "hsl-longer" => GradientInterp::HslLonger,
                "hsl-shorter" => GradientInterp::HslShorter,
                "hsl-increasing" => GradientInterp::HslIncreasing,
                "hsl-decreasing" => GradientInterp::HslDecreasing,
                _ => return None,
            };
            Some((core, Some(interp)))
        }
        None => Some((rest, None)),
    }
}

pub(super) fn parse_bg_linear_dir(core: &str) -> Option<GradientDirection> {
    match core {
        "to-t" => Some(GradientDirection::ToT),
        "to-tr" => Some(GradientDirection::ToTr),
        "to-r" => Some(GradientDirection::ToR),
        "to-br" => Some(GradientDirection::ToBr),
        "to-b" => Some(GradientDirection::ToB),
        "to-bl" => Some(GradientDirection::ToBl),
        "to-l" => Some(GradientDirection::ToL),
        "to-tl" => Some(GradientDirection::ToTl),
        _ => None,
    }
}

pub(super) fn parse_css_linear_dir_phrase(s: &str) -> Option<GradientDirection> {
    match s {
        "to top" => Some(GradientDirection::ToT),
        "to top right" | "to right top" => Some(GradientDirection::ToTr),
        "to right" => Some(GradientDirection::ToR),
        "to bottom right" | "to right bottom" => Some(GradientDirection::ToBr),
        "to bottom" => Some(GradientDirection::ToB),
        "to bottom left" | "to left bottom" => Some(GradientDirection::ToBl),
        "to left" => Some(GradientDirection::ToL),
        "to top left" | "to left top" => Some(GradientDirection::ToTl),
        _ => None,
    }
}

pub(super) fn parse_css_angle_deg(s: &str) -> Option<f32> {
    if let Some(deg) = eval_css_calc(s, CalcUnit::Deg) {
        return Some(deg);
    }
    if let Some(n) = s.strip_suffix("deg") {
        let v: f32 = n.trim().parse().ok()?;
        return v.is_finite().then_some(v);
    }
    if let Some(n) = s.strip_suffix("turn") {
        let v: f32 = n.trim().parse().ok()?;
        let deg = v * 360.0;
        return deg.is_finite().then_some(deg);
    }
    if let Some(n) = s.strip_suffix("grad") {
        let v: f32 = n.trim().parse().ok()?;
        let deg = v * 0.9;
        return deg.is_finite().then_some(deg);
    }
    if let Some(n) = s.strip_suffix("rad") {
        let v: f32 = n.trim().parse().ok()?;
        let deg = v.to_degrees();
        return deg.is_finite().then_some(deg);
    }
    let v: f32 = s.trim().parse().ok()?;
    v.is_finite().then_some(v)
}

pub(super) fn parse_bg_coord_token(tok: &str, vertical: bool) -> Option<BgCoord> {
    match tok {
        "left" if !vertical => return Some(BgCoord::Percent(0.0)),
        "right" if !vertical => return Some(BgCoord::Percent(100.0)),
        "top" if vertical => return Some(BgCoord::Percent(0.0)),
        "bottom" if vertical => return Some(BgCoord::Percent(100.0)),
        "center" => return Some(BgCoord::Percent(50.0)),
        _ => {}
    }
    if let Some(pct) = tok.strip_suffix('%') {
        let v: f32 = pct.parse().ok()?;
        return v.is_finite().then_some(BgCoord::Percent(v));
    }
    if let Some(px) = parse_signed_css_px(tok) {
        return Some(BgCoord::Px(px));
    }
    None
}

pub(super) fn parse_bg_coord_pair(parts: &[&str]) -> Option<(BgCoord, BgCoord)> {
    match parts {
        [single] => {
            if *single == "top" {
                Some((BgCoord::Percent(50.0), BgCoord::Percent(0.0)))
            } else if *single == "bottom" {
                Some((BgCoord::Percent(50.0), BgCoord::Percent(100.0)))
            } else if *single == "left" {
                Some((BgCoord::Percent(0.0), BgCoord::Percent(50.0)))
            } else if *single == "right" {
                Some((BgCoord::Percent(100.0), BgCoord::Percent(50.0)))
            } else if *single == "center" {
                Some((BgCoord::Percent(50.0), BgCoord::Percent(50.0)))
            } else {
                let x = parse_bg_coord_token(single, false)?;
                Some((x, BgCoord::Percent(50.0)))
            }
        }
        [a, b] => {
            if (*a == "top" || *a == "bottom") && (*b == "left" || *b == "right" || *b == "center") {
                let x = parse_bg_coord_token(b, false)?;
                let y = parse_bg_coord_token(a, true)?;
                Some((x, y))
            } else {
                let x = parse_bg_coord_token(a, false)?;
                let y = parse_bg_coord_token(b, true)?;
                Some((x, y))
            }
        }
        _ => None,
    }
}

pub(super) fn parse_bg_position_arbitrary(inner: &str) -> Option<(BgCoord, BgCoord)> {
    let decoded = decode_tailwind_arbitrary_str(inner);
    let parts: Vec<&str> = decoded.split_whitespace().collect();
    parse_bg_coord_pair(&parts)
}

fn parse_pos_offset_val(tok: &str) -> Option<(bool, f32)> {
    if let Some(pct) = tok.strip_suffix('%') {
        let v: f32 = pct.parse().ok()?;
        return v.is_finite().then_some((true, v));
    }
    let px = parse_signed_css_px(tok)?;
    px.is_finite().then_some((false, px))
}

fn edge_offset_to_length_expr(
    edge: &str,
    offset: Option<(bool, f32)>,
) -> crate::values::LengthExpr<crate::storage::OwnedStorage> {
    use crate::values::LengthExpr;
    match edge {
        "left" | "top" => match offset {
            None => LengthExpr::Percent(0.0),
            Some((true, pct)) => LengthExpr::Percent(pct),
            Some((false, px)) => LengthExpr::Px(px),
        },
        "right" | "bottom" => match offset {
            None => LengthExpr::Percent(100.0),
            Some((true, pct)) => LengthExpr::Percent(100.0 - pct),
            Some((false, px)) => {
                if px.abs() < 1e-6 {
                    LengthExpr::Percent(100.0)
                } else {
                    LengthExpr::Linear {
                        pct: 100.0,
                        px: -px,
                    }
                }
            }
        },
        _ => LengthExpr::Percent(50.0),
    }
}

fn is_horiz_edge(s: &str) -> bool {
    matches!(s, "left" | "right")
}

fn is_vert_edge(s: &str) -> bool {
    matches!(s, "top" | "bottom")
}

/// Parses CSS Values & Units / CSS Backgrounds 3 `<position>` 1-, 2-, 3-, and 4-value syntax
/// (including edge offsets like `right 12px bottom 8px`, `left 10% top 20%`, `center bottom 8px`,
/// and negative offsets `-8px -6px`) into typed `(LengthExpr, LengthExpr)` coordinates.
pub(super) fn parse_css_position_expr(
    inner: &str,
) -> Option<(
    crate::values::LengthExpr<crate::storage::OwnedStorage>,
    crate::values::LengthExpr<crate::storage::OwnedStorage>,
)> {
    use crate::values::LengthExpr;
    let decoded = decode_tailwind_arbitrary_str(inner);
    let lower: Vec<String> = decoded
        .split_whitespace()
        .map(|s| s.to_ascii_lowercase())
        .collect();
    let parts: Vec<&str> = lower.iter().map(String::as_str).collect();
    match parts.as_slice() {
        [single] => match *single {
            "left" => Some((LengthExpr::Percent(0.0), LengthExpr::Percent(50.0))),
            "right" => Some((LengthExpr::Percent(100.0), LengthExpr::Percent(50.0))),
            "top" => Some((LengthExpr::Percent(50.0), LengthExpr::Percent(0.0))),
            "bottom" => Some((LengthExpr::Percent(50.0), LengthExpr::Percent(100.0))),
            "center" => Some((LengthExpr::Percent(50.0), LengthExpr::Percent(50.0))),
            other => {
                let off = parse_pos_offset_val(other)?;
                Some((edge_offset_to_length_expr("left", Some(off)), LengthExpr::Percent(50.0)))
            }
        },
        [a, b] => {
            if is_vert_edge(a) && (is_horiz_edge(b) || *b == "center") {
                Some((
                    edge_offset_to_length_expr(b, None),
                    edge_offset_to_length_expr(a, None),
                ))
            } else if *a == "center" && is_horiz_edge(b) {
                Some((
                    edge_offset_to_length_expr(b, None),
                    LengthExpr::Percent(50.0),
                ))
            } else if is_vert_edge(a) || is_horiz_edge(b) {
                None
            } else {
                let x = if is_horiz_edge(a) || *a == "center" {
                    edge_offset_to_length_expr(a, None)
                } else {
                    edge_offset_to_length_expr("left", Some(parse_pos_offset_val(a)?))
                };
                let y = if is_vert_edge(b) || *b == "center" {
                    edge_offset_to_length_expr(b, None)
                } else {
                    edge_offset_to_length_expr("top", Some(parse_pos_offset_val(b)?))
                };
                Some((x, y))
            }
        }
        [a, b, c] => {
            // Case 1: <edge1> <offset1> <edge2|center>
            if let Some(off1) = parse_pos_offset_val(b) {
                if is_horiz_edge(a) && (is_vert_edge(c) || *c == "center") {
                    return Some((
                        edge_offset_to_length_expr(a, Some(off1)),
                        edge_offset_to_length_expr(c, None),
                    ));
                }
                if is_vert_edge(a) && (is_horiz_edge(c) || *c == "center") {
                    return Some((
                        edge_offset_to_length_expr(c, None),
                        edge_offset_to_length_expr(a, Some(off1)),
                    ));
                }
                return None;
            }
            // Case 2: <edge1|center> <edge2> <offset2>
            let off2 = parse_pos_offset_val(c)?;
            if (is_horiz_edge(a) || *a == "center") && is_vert_edge(b) {
                Some((
                    edge_offset_to_length_expr(a, None),
                    edge_offset_to_length_expr(b, Some(off2)),
                ))
            } else if (is_vert_edge(a) || *a == "center") && is_horiz_edge(b) {
                Some((
                    edge_offset_to_length_expr(b, Some(off2)),
                    edge_offset_to_length_expr(a, None),
                ))
            } else {
                None
            }
        }
        [a, b, c, d] => {
            let off1 = parse_pos_offset_val(b)?;
            let off2 = parse_pos_offset_val(d)?;
            if is_horiz_edge(a) && is_vert_edge(c) {
                Some((
                    edge_offset_to_length_expr(a, Some(off1)),
                    edge_offset_to_length_expr(c, Some(off2)),
                ))
            } else if is_vert_edge(a) && is_horiz_edge(c) {
                Some((
                    edge_offset_to_length_expr(c, Some(off2)),
                    edge_offset_to_length_expr(a, Some(off1)),
                ))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Parses a comma-separated CSS `background-position` list (1..N layers).
pub(super) fn parse_bg_position_list(
    raw: &str,
) -> Option<
    Vec<(
        crate::values::LengthExpr<crate::storage::OwnedStorage>,
        crate::values::LengthExpr<crate::storage::OwnedStorage>,
    )>,
> {
    let mut out = Vec::new();
    for part in super::spec_ast::split_top_level_commas(raw) {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            return None;
        }
        out.push(parse_css_position_expr(trimmed)?);
    }
    (!out.is_empty()).then_some(out)
}

/// Parses a comma-separated CSS `background-size` list (1..N layers).
pub(super) fn parse_bg_size_list(raw: &str) -> Option<Vec<crate::BgSize>> {
    use crate::BgSize;
    let mut out = Vec::new();
    for part in super::spec_ast::split_top_level_commas(raw) {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            return None;
        }
        let sz = match trimmed.to_ascii_lowercase().as_str() {
            "auto" => BgSize::Auto,
            "cover" => BgSize::Cover,
            "contain" => BgSize::Contain,
            _ => {
                let (w, h) = parse_bg_size_arbitrary(trimmed)?;
                BgSize::Custom(w, h)
            }
        };
        out.push(sz);
    }
    (!out.is_empty()).then_some(out)
}

/// Parses a comma-separated CSS `background-repeat` list (1..N layers).
pub(super) fn parse_bg_repeat_list(raw: &str) -> Option<Vec<crate::BgRepeat>> {
    use crate::BgRepeat;
    let mut out = Vec::new();
    for part in super::spec_ast::split_top_level_commas(raw) {
        let norm: Vec<String> = part
            .split_whitespace()
            .map(|s| s.to_ascii_lowercase())
            .collect();
        let rep = match norm.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
            ["repeat"] | ["repeat", "repeat"] => Some(BgRepeat::Repeat),
            ["no-repeat"] | ["no-repeat", "no-repeat"] => Some(BgRepeat::NoRepeat),
            ["repeat-x"] | ["repeat", "no-repeat"] => Some(BgRepeat::RepeatX),
            ["repeat-y"] | ["no-repeat", "repeat"] => Some(BgRepeat::RepeatY),
            ["space"] | ["space", "space"] => Some(BgRepeat::Space),
            ["round"] | ["round", "round"] => Some(BgRepeat::Round),
            _ => None,
        }?;
        out.push(rep);
    }
    (!out.is_empty()).then_some(out)
}

/// Parses a comma-separated CSS `background-origin` list (1..N layers).
pub(super) fn parse_bg_origin_list(raw: &str) -> Option<Vec<crate::BgOrigin>> {
    use crate::BgOrigin;
    let mut out = Vec::new();
    for part in super::spec_ast::split_top_level_commas(raw) {
        let origin = match part.trim().to_ascii_lowercase().as_str() {
            "border-box" => BgOrigin::Border,
            "padding-box" => BgOrigin::Padding,
            "content-box" => BgOrigin::Content,
            _ => return None,
        };
        out.push(origin);
    }
    (!out.is_empty()).then_some(out)
}

fn parse_bg_size_dim(tok: &str) -> Option<BgSizeDim> {
    if tok == "auto" {
        return Some(BgSizeDim::Auto);
    }
    if let Some(pct) = tok.strip_suffix('%') {
        let v: f32 = pct.parse().ok()?;
        return (v.is_finite() && v >= 0.0).then_some(BgSizeDim::Percent(v));
    }
    if let Some(px) = parse_signed_css_px(tok) {
        return (px >= 0.0).then_some(BgSizeDim::Px(px));
    }
    None
}

pub(super) fn parse_bg_size_arbitrary(inner: &str) -> Option<(BgSizeDim, BgSizeDim)> {
    let decoded = decode_tailwind_arbitrary_str(inner);
    let parts: Vec<&str> = decoded.split_whitespace().collect();
    match parts.as_slice() {
        [w] => Some((parse_bg_size_dim(w)?, BgSizeDim::Auto)),
        [w, h] => Some((parse_bg_size_dim(w)?, parse_bg_size_dim(h)?)),
        _ => None,
    }
}

type RadialSpec = (Option<RadialShape>, Option<RadialExtent>, Option<(BgCoord, BgCoord)>);

pub(super) fn parse_radial_arbitrary(inner: &str) -> Option<RadialSpec> {
    let decoded = decode_tailwind_arbitrary_str(inner);
    let tokens: Vec<&str> = decoded.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }
    let mut shape = None;
    let mut extent = None;
    let mut at = None;
    let mut i = 0;
    while i < tokens.len() {
        match tokens[i] {
            "circle" => {
                shape = Some(RadialShape::Circle);
                i += 1;
            }
            "ellipse" => {
                shape = Some(RadialShape::Ellipse);
                i += 1;
            }
            "closest-side" => {
                extent = Some(RadialExtent::ClosestSide);
                i += 1;
            }
            "farthest-side" => {
                extent = Some(RadialExtent::FarthestSide);
                i += 1;
            }
            "closest-corner" => {
                extent = Some(RadialExtent::ClosestCorner);
                i += 1;
            }
            "farthest-corner" => {
                extent = Some(RadialExtent::FarthestCorner);
                i += 1;
            }
            "at" => {
                let pos_parts = &tokens[i + 1..];
                at = Some(parse_bg_coord_pair(pos_parts)?);
                i = tokens.len();
            }
            _ => return None,
        }
    }
    Some((shape, extent, at))
}

pub(super) fn parse_conic_arbitrary(inner: &str) -> Option<(f32, Option<(BgCoord, BgCoord)>)> {
    let decoded = decode_tailwind_arbitrary_str(inner);
    let tokens: Vec<&str> = decoded.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }
    let mut deg = 0.0f32;
    let mut at = None;
    let mut i = 0;
    while i < tokens.len() {
        match tokens[i] {
            "from" => {
                let next = *tokens.get(i + 1)?;
                deg = parse_css_angle_deg(next)?;
                i += 2;
            }
            "at" => {
                let pos_parts = &tokens[i + 1..];
                at = Some(parse_bg_coord_pair(pos_parts)?);
                i = tokens.len();
            }
            other => {
                deg = parse_css_angle_deg(other)?;
                i += 1;
            }
        }
    }
    Some((deg, at))
}

fn parse_grad_stop_pct(token: &str) -> Option<f32> {
    let inner = token
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(token);
    let pct_str = inner.strip_suffix('%')?;
    let v: f32 = pct_str.parse().ok()?;
    (v.is_finite() && (0.0..=100.0).contains(&v)).then_some(v)
}

fn parse_ring_width(token: &str) -> Option<f32> {
    if let Some(px) = parse_arbitrary_px(token) {
        return Some(px);
    }
    if let Some(rem) = parse_arbitrary_rem(token) {
        let px = rem * 16.0;
        return px.is_finite().then_some(px);
    }
    if !token.is_empty() && token.bytes().all(|b| b.is_ascii_digit()) {
        let n: u16 = token.parse().ok()?;
        return Some(f32::from(n));
    }
    None
}

fn parse_border_radius(token: &str) -> Option<f32> {
    if let Some(px) = parse_arbitrary_px(token) {
        return Some(px);
    }
    if let Some(rem) = parse_arbitrary_rem(token) {
        let px = rem * 16.0;
        return px.is_finite().then_some(px);
    }
    if let Some(inner) = token.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let s = inner.trim();
        if s.eq_ignore_ascii_case("inherit") {
            return Some(0.0);
        }
        if let Some(pct_str) = s.strip_suffix('%') {
            let pct: f32 = pct_str.trim().parse().ok()?;
            if pct.is_finite() && pct >= 0.0 {
                // Negative values encode percentage border radii (resolved against `min(w, h)` at draw time).
                return Some(if pct == 0.0 { 0.0 } else { -pct.min(100.0) });
            }
            return None;
        }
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
        "4xl" => Some(32.0),
        "full" => Some(9999.0),
        _ => None,
    }
}

fn parse_shadow(token: &str) -> Option<ShadowPreset> {
    match token {
        "none" => Some(ShadowPreset::None),
        "2xs" => Some(ShadowPreset::TwoXs),
        "xs" => Some(ShadowPreset::Xs),
        "sm" => Some(ShadowPreset::Sm),
        "md" => Some(ShadowPreset::Md),
        "lg" => Some(ShadowPreset::Lg),
        "xl" => Some(ShadowPreset::Xl),
        "2xl" => Some(ShadowPreset::TwoXl),
        _ => None,
    }
}

fn parse_inset_shadow_preset(token: &str) -> Option<InsetShadowPreset> {
    match token {
        "none" => Some(InsetShadowPreset::None),
        "2xs" => Some(InsetShadowPreset::TwoXs),
        "xs" => Some(InsetShadowPreset::Xs),
        "sm" => Some(InsetShadowPreset::Sm),
        _ => None,
    }
}

fn parse_text_shadow_preset(token: &str) -> Option<TextShadowPreset> {
    match token {
        "none" => Some(TextShadowPreset::None),
        "2xs" => Some(TextShadowPreset::TwoXs),
        "xs" => Some(TextShadowPreset::Xs),
        "sm" => Some(TextShadowPreset::Sm),
        "md" => Some(TextShadowPreset::Md),
        "lg" => Some(TextShadowPreset::Lg),
        _ => None,
    }
}

fn parse_opacity(token: &str) -> Option<f32> {
    if let Some(inner) = token.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        if let Some(pct_str) = inner.strip_suffix('%') {
            let v: f32 = pct_str.parse().ok()?;
            return (v.is_finite() && v >= 0.0).then_some((v / 100.0).clamp(0.0, 1.0));
        }
        let v: f32 = inner.parse().ok()?;
        return (v.is_finite() && v >= 0.0).then_some(v.clamp(0.0, 1.0));
    }
    let v = parse_nonneg_decimal_token(token)?;
    (v <= 100.0).then_some(v / 100.0)
}

pub(super) fn parse_alpha_modifier(rhs: &str) -> Option<f32> {
    parse_alpha_modifier_value(rhs)
}

pub(super) fn split_top_level_slash(rest: &str) -> Option<(&str, &str)> {
    let mut depth: i32 = 0;
    for (idx, b) in rest.bytes().enumerate() {
        match b {
            b'[' | b'(' => depth += 1,
            b']' | b')' => depth = depth.saturating_sub(1),
            b'/' if depth == 0 => return Some((&rest[..idx], &rest[idx + 1..])),
            _ => {}
        }
    }
    None
}

pub(super) fn split_ws_respecting_parens(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth: i32 = 0;
    let mut start: Option<usize> = None;
    for (i, b) in s.bytes().enumerate() {
        match b {
            b'(' => {
                if start.is_none() {
                    start = Some(i);
                }
                depth += 1;
            }
            b')' => {
                depth = depth.saturating_sub(1);
            }
            b' ' | b'\t' | b'\n' | b'\r' if depth == 0 => {
                if let Some(st) = start.take() {
                    out.push(&s[st..i]);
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
        out.push(&s[st..]);
    }
    out
}

pub(super) fn parse_css_color_value(tok: &str) -> Option<IssColor> {
    parse_arbitrary_color(tok).or_else(|| parse_color_token(tok.trim()))
}

pub(super) fn parse_arbitrary_shadow(inner: &str, allow_spread: bool) -> Option<(bool, CompactShadow)> {
    let decoded = decode_tailwind_arbitrary_str(inner);
    let trimmed = decoded.trim();
    // Split multi-layer comma-separated shadows outside parentheses; validate every layer
    // and return the primary layer.
    let mut layers: Vec<&str> = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    for (i, b) in trimmed.bytes().enumerate() {
        match b {
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                layers.push(trimmed[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    layers.push(trimmed[start..].trim());
    let mut primary: Option<(bool, CompactShadow)> = None;
    for layer in layers {
        let parsed = parse_single_arbitrary_shadow_layer(layer, allow_spread)?;
        if primary.is_none() {
            primary = Some(parsed);
        }
    }
    primary
}

fn parse_single_arbitrary_shadow_layer(layer: &str, allow_spread: bool) -> Option<(bool, CompactShadow)> {
    let mut parts = split_ws_respecting_parens(layer.trim());
    if parts.len() < 2 {
        return None;
    }
    let mut is_inset = false;
    if parts.first() == Some(&"inset") {
        is_inset = true;
        parts.remove(0);
    } else if parts.last() == Some(&"inset") {
        is_inset = true;
        parts.pop();
    }
    let mut lengths: Vec<f32> = Vec::new();
    let mut color: Option<IssColor> = None;
    for p in parts {
        if let Some(px) = parse_signed_css_px(p) {
            lengths.push(px);
        } else if color.is_none() {
            color = Some(parse_css_color_value(p)?);
        } else {
            return None;
        }
    }
    let max_lens = if allow_spread { 4 } else { 3 };
    if lengths.len() < 2 || lengths.len() > max_lens {
        return None;
    }
    let dx = lengths[0];
    let dy = lengths[1];
    let blur = lengths.get(2).copied().unwrap_or(0.0).max(0.0);
    let spread = if allow_spread {
        lengths.get(3).copied().unwrap_or(0.0)
    } else {
        0.0
    };
    let col = color.unwrap_or(IssColor::rgba(0, 0, 0, 255));
    Some((is_inset, CompactShadow::from_px(dx, dy, blur, spread, col)))
}

pub(super) fn apply_outer_shadow_rest<T: StyleSink>(
    sink: &mut T,
    rest: &str,
    raw_token: &str,
) -> Result<(), ParseError> {
    match rest {
        "initial" => {
            sink.set_shadow_color(ShadowColor::Initial);
            return Ok(());
        }
        "inherit" => {
            sink.set_shadow_color(ShadowColor::Inherit);
            return Ok(());
        }
        "current" => {
            sink.set_shadow_color(ShadowColor::Current);
            return Ok(());
        }
        _ => {}
    }
    if let Some((lhs, rhs)) = split_top_level_slash(rest) {
        if let Some(sh) = parse_shadow(lhs) {
            let a = parse_alpha_modifier(rhs).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.set_shadow(sh);
            sink.set_shadow_alpha(a);
            return Ok(());
        }
        if let Some(inner) = lhs.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            if let Some(col_inner) = inner.strip_prefix("color:") {
                let c = parse_css_color_value(col_inner)
                    .ok_or_else(|| ParseError::unknown(raw_token))?;
                let a = parse_alpha_modifier(rhs).ok_or_else(|| ParseError::unknown(raw_token))?;
                sink.set_shadow_color(ShadowColor::Color(c.with_opacity(a)));
                return Ok(());
            }
            if let Some(a) = parse_alpha_modifier(rhs)
                && let Some(decl) =
                    super::spec_ast::parse_box_shadow_list_with_opts(inner, false, Some(a))
                {
                    sink.push_base(crate::schema::PropValue::BoxShadow(decl));
                    return Ok(());
                }
        }
    }
    if let Some(sh) = parse_shadow(rest) {
        sink.set_shadow(sh);
        return Ok(());
    }
    if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        if let Some(col_inner) = inner.strip_prefix("color:") {
            let c =
                parse_css_color_value(col_inner).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.set_shadow_color(ShadowColor::Color(c));
            return Ok(());
        }
        if let Some(c) = parse_css_color_value(inner) {
            sink.set_shadow_color(ShadowColor::Color(c));
            return Ok(());
        }
        if let Some(decl) = super::spec_ast::parse_box_shadow_list(inner) {
            sink.push_base(crate::schema::PropValue::BoxShadow(decl));
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }
    if let Some(c) = parse_color_token(rest) {
        sink.set_shadow_color(ShadowColor::Color(c));
        return Ok(());
    }
    Err(ParseError::unknown(raw_token))
}

fn apply_inset_shadow_rest<T: StyleSink>(
    sink: &mut T,
    rest: &str,
    raw_token: &str,
) -> Result<(), ParseError> {
    match rest {
        "initial" => {
            sink.set_inset_shadow_color(ShadowColor::Initial);
            return Ok(());
        }
        "inherit" => {
            sink.set_inset_shadow_color(ShadowColor::Inherit);
            return Ok(());
        }
        "current" => {
            sink.set_inset_shadow_color(ShadowColor::Current);
            return Ok(());
        }
        _ => {}
    }
    if let Some((lhs, rhs)) = split_top_level_slash(rest) {
        if let Some(sh) = parse_inset_shadow_preset(lhs) {
            let a = parse_alpha_modifier(rhs).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.set_inset_shadow(sh);
            sink.set_inset_shadow_alpha(a);
            return Ok(());
        }
        if let Some(inner) = lhs.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            if let Some(col_inner) = inner.strip_prefix("color:") {
                let c = parse_css_color_value(col_inner)
                    .ok_or_else(|| ParseError::unknown(raw_token))?;
                let a = parse_alpha_modifier(rhs).ok_or_else(|| ParseError::unknown(raw_token))?;
                sink.set_inset_shadow_color(ShadowColor::Color(c.with_opacity(a)));
                return Ok(());
            }
            if let Some(a) = parse_alpha_modifier(rhs)
                && let Some(decl) =
                    super::spec_ast::parse_box_shadow_list_with_opts(inner, true, Some(a))
                {
                    sink.push_base(crate::schema::PropValue::BoxShadow(decl));
                    return Ok(());
                }
        }
    }
    if let Some(sh) = parse_inset_shadow_preset(rest) {
        sink.set_inset_shadow(sh);
        return Ok(());
    }
    if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        if let Some(col_inner) = inner.strip_prefix("color:") {
            let c =
                parse_css_color_value(col_inner).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.set_inset_shadow_color(ShadowColor::Color(c));
            return Ok(());
        }
        if let Some(c) = parse_css_color_value(inner) {
            sink.set_inset_shadow_color(ShadowColor::Color(c));
            return Ok(());
        }
        if let Some(decl) =
            super::spec_ast::parse_box_shadow_list_with_opts(inner, true, None)
        {
            sink.push_base(crate::schema::PropValue::BoxShadow(decl));
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }
    if let Some(c) = parse_color_token(rest) {
        sink.set_inset_shadow_color(ShadowColor::Color(c));
        return Ok(());
    }
    Err(ParseError::unknown(raw_token))
}

fn apply_inset_ring_rest<T: StyleSink>(
    sink: &mut T,
    rest: &str,
    raw_token: &str,
) -> Result<(), ParseError> {
    match rest {
        "inherit" => {
            sink.set_inset_ring_color(ShadowColor::Inherit);
            return Ok(());
        }
        "current" => {
            sink.set_inset_ring_color(ShadowColor::Current);
            return Ok(());
        }
        _ => {}
    }
    if let Some(w) = parse_ring_width(rest) {
        sink.set_inset_ring_width(w);
        return Ok(());
    }
    if let Some(c) = parse_color_token(rest) {
        sink.set_inset_ring_color(ShadowColor::Color(c));
        return Ok(());
    }
    Err(ParseError::unknown(raw_token))
}

pub(super) fn apply_text_shadow_rest<T: StyleSink>(
    sink: &mut T,
    rest: &str,
    raw_token: &str,
) -> Result<(), ParseError> {
    match rest {
        "initial" => {
            sink.set_text_shadow_color(ShadowColor::Initial);
            return Ok(());
        }
        "inherit" => {
            sink.set_text_shadow_color(ShadowColor::Inherit);
            return Ok(());
        }
        "current" => {
            sink.set_text_shadow_color(ShadowColor::Current);
            return Ok(());
        }
        _ => {}
    }
    if let Some((lhs, rhs)) = split_top_level_slash(rest) {
        if let Some(sh) = parse_text_shadow_preset(lhs) {
            let a = parse_alpha_modifier(rhs).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.set_text_shadow(sh);
            sink.set_text_shadow_alpha(a);
            return Ok(());
        }
        if let Some(inner) = lhs.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            if let Some(col_inner) = inner.strip_prefix("color:") {
                let c = parse_css_color_value(col_inner)
                    .ok_or_else(|| ParseError::unknown(raw_token))?;
                let a = parse_alpha_modifier(rhs).ok_or_else(|| ParseError::unknown(raw_token))?;
                sink.set_text_shadow_color(ShadowColor::Color(c.with_opacity(a)));
                return Ok(());
            }
            if let Some(a) = parse_alpha_modifier(rhs)
                && let Some(decl) =
                    super::spec_ast::parse_text_shadow_list_with_opts(inner, Some(a))
                {
                    sink.push_base(crate::schema::PropValue::TextShadow(decl));
                    return Ok(());
                }
        }
    }
    if let Some(sh) = parse_text_shadow_preset(rest) {
        sink.set_text_shadow(sh);
        return Ok(());
    }
    if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        if let Some(col_inner) = inner.strip_prefix("color:") {
            let c =
                parse_css_color_value(col_inner).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.set_text_shadow_color(ShadowColor::Color(c));
            return Ok(());
        }
        if let Some(c) = parse_css_color_value(inner) {
            sink.set_text_shadow_color(ShadowColor::Color(c));
            return Ok(());
        }
        if let Some(decl) = super::spec_ast::parse_text_shadow_list_with_opts(inner, None) {
            sink.push_base(crate::schema::PropValue::TextShadow(decl));
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }
    if let Some(c) = parse_color_token(rest) {
        sink.set_text_shadow_color(ShadowColor::Color(c));
        return Ok(());
    }
    Err(ParseError::unknown(raw_token))
}

fn apply_mask_stop<T: StyleSink>(
    sink: &mut T,
    mask: u8,
    is_to: bool,
    rest: &str,
    raw_token: &str,
) -> Result<(), ParseError> {
    if let Some(pct) = parse_grad_stop_pct(rest) {
        sink.set_mask_stop_pos(mask, is_to, false, pct);
        return Ok(());
    }
    if let Some(px) = parse_arbitrary_px(rest) {
        sink.set_mask_stop_pos(mask, is_to, true, px);
        return Ok(());
    }
    if let Some(rem) = parse_arbitrary_rem(rest) {
        let px = rem * 16.0;
        if !px.is_finite() {
            return Err(ParseError::unknown(raw_token));
        }
        sink.set_mask_stop_pos(mask, is_to, true, px);
        return Ok(());
    }
    if let Some(units) = parse_nonneg_decimal_token(rest) {
        let px = units * 4.0;
        if !px.is_finite() {
            return Err(ParseError::unknown(raw_token));
        }
        sink.set_mask_stop_pos(mask, is_to, true, px);
        return Ok(());
    }
    if let Some(color) = parse_color_token(rest) {
        sink.set_mask_stop_color(mask, is_to, color);
        return Ok(());
    }
    Err(ParseError::unknown(raw_token))
}
