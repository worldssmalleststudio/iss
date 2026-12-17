//! Tailwind CSS v4 theme-variable reference parser emitting typed [`PropValue<OwnedStorage>`]
//! with lossless [`TokenRef<OwnedStorage>`] and flat RPN [`LengthExpr::Calc`] (lossless storage,
//! zero `ThemeVarBinding`, zero 3-pass string round-trip).
//!
//! Supports:
//! - Shorthand `(--var)` and `(--var)/<alpha>`
//! - Typed shorthand `(length:--var)`, `(color:--var)/<alpha>`, `(family-name:--var)`, `(shadow:--var)`
//! - Arbitrary `[var(--var)]`, `[var(--var)]/<alpha>`, `[var(--var, fallback)]`
//! - Math expressions `[calc(100%-var(--side-w))]`, `[clamp(24px,3.4vw,56px)]`, `[min(...)]`, `[max(...)]`
//! - Standalone viewport lengths `[22vh]`, `[10vw]`, `[100dvh]`
//! - Dynamic grid templates `grid-cols-[var(--side-w)_minmax(0,1fr)]`
//! - Named `@theme` utilities (`bg-frost-shell`, `rounded-window`, `backdrop-blur-frost`, etc.)

use std::sync::Arc;

use crate::color::{parse_alpha_modifier_value, parse_color_token};
use crate::schema::PropValue;
use crate::storage::OwnedStorage;
use crate::style::spec::DirMask;
use crate::style::PropertyOrder;
use crate::theme::{
    parse_theme_color_str, parse_theme_length_px_strict, split_balanced_var_expr, ThemeValue,
};
use crate::token::TokenRef;
use crate::values::{
    AlphaMod, BgGradientSlots, BoxShadowDecl, BoxShadowSlots, CalcOp, ColorExpr, ColorOrAuto,
    FilterDecl, FilterSlots, GradientStopSpec, GridTemplateSpec, GridTrackBoundSpec, GridTrackSpec,
    LengthExpr, LetterSpacingExpr, LineHeightExpr, OffsetExpr, RingDecl, ScrollbarColorsSpec,
    SizeExpr, SvgPaintSpec, TransformSlots, ViaSlot,
};
use super::helpers::parse_signed_css_px;
use super::layout::split_top_level_tracks;
use super::spec_ast::*;
use super::typography::decode_tailwind_arbitrary_str;
use super::visual::{parse_css_color_value, split_top_level_slash};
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VarTarget {
    Bg,
    BgImage,
    BgFromColor,
    BgViaColor,
    BgToColor,
    TextColor,
    BorderColor,
    BorderSideColor,
    BorderSideColorLogical,
    BorderWidth,
    BorderWidthLogical,
    BorderRadius,
    BorderRadiusLogical,
    RingColor,
    InsetRingColor,
    OutlineColor,
    DivideColor,
    DecorationColor,
    ShadowColor,
    InsetShadowColor,
    TextShadowColor,
    DropShadowColor,
    BoxShadow,
    InsetBoxShadow,
    AccentColor,
    CaretColor,
    ScrollbarThumb,
    ScrollbarTrack,
    SvgFill,
    SvgStroke,
    Pad,
    PadLogical,
    Margin,
    MarginLogical,
    Gap,
    Width,
    Height,
    MinWidth,
    MaxWidth,
    MinHeight,
    MaxHeight,
    PosOffset,
    PosLogical,
    Translate,
    FontSize,
    LineHeight,
    LetterSpacing,
    FontFamily,
    TransitionTiming,
    Animation,
    FilterBlur,
    BackdropBlur,
    FilterSaturate,
    BackdropSaturate,
    TransformOrigin,
    GridColsTemplate,
    GridRowsTemplate,
}

struct ParsedVar {
    var_name: Option<String>,
    raw_expr: String,
    fallback: String,
    alpha: Option<f32>,
    hint: VarTypeHint,
}

fn is_valid_css_var_name(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("--") else {
        return false;
    };
    !rest.is_empty()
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

fn parse_var_ref(rest: &str, allow_alpha: bool) -> Option<ParsedVar> {
    let (lhs, alpha) = match split_top_level_slash(rest) {
        Some((l, r)) => {
            if !allow_alpha {
                return None;
            }
            let a = parse_alpha_modifier_value(r)?;
            (l, Some(a))
        }
        None => (rest, None),
    };

    if let Some(inner) = lhs.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
        let (hint, name) = split_type_hint(inner);
        if !is_valid_css_var_name(name) {
            return None;
        }
        return Some(ParsedVar {
            var_name: Some(name.to_owned()),
            raw_expr: format!("var({name})"),
            fallback: String::new(),
            alpha,
            hint,
        });
    }

    if let Some(inner) = lhs.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let decoded = decode_tailwind_arbitrary_str(inner);
        let (hint, expr) = split_type_hint(&decoded);
        let (raw_name, raw_fb_opt) = split_balanced_var_expr(expr)?;
        if !is_valid_css_var_name(raw_name) {
            return None;
        }
        return Some(ParsedVar {
            var_name: Some(raw_name.to_owned()),
            raw_expr: expr.to_owned(),
            fallback: raw_fb_opt.unwrap_or("").trim().to_owned(),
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
    let prefixes = [
        "calc(", "clamp(", "min(", "max(", "round(", "abs(", "sign(", "mod(", "rem(",
    ];
    prefixes.iter().any(|p| {
        lower
            .as_bytes()
            .get(..p.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(p.as_bytes()))
    })
}

fn is_viewport_length_literal(expr: &str) -> bool {
    let s = expr.trim();
    for suffix in [
        "dvw", "dvh", "svw", "svh", "lvw", "lvh", "vmin", "vmax", "vw", "vh", "cqmin", "cqmax",
        "cqw", "cqh", "cqi", "cqb",
    ] {
        if let Some(num) = s.strip_suffix(suffix)
            && let Ok(v) = num.trim().parse::<f32>() {
                return v.is_finite();
            }
    }
    if !s.ends_with("rlh")
        && let Some(num) = s.strip_suffix("lh")
            && let Ok(v) = num.trim().parse::<f32>() {
                return v.is_finite();
            }
    if !s.ends_with("rem")
        && let Some(num) = s.strip_suffix("em")
            && let Ok(v) = num.trim().parse::<f32>() {
                return v.is_finite();
            }
    false
}

fn parse_var_ref_or_calc(rest: &str, allow_alpha: bool, allow_calc: bool) -> Option<ParsedVar> {
    if let Some(v) = parse_var_ref(rest, allow_alpha) {
        return Some(v);
    }
    if !allow_calc {
        return None;
    }
    let inner = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']'))?;
    let decoded = decode_tailwind_arbitrary_str(inner);
    let (hint, expr) = split_type_hint(&decoded);
    let trimmed = expr.trim();
    if !is_math_fn_expr(trimmed) && !is_viewport_length_literal(trimmed) {
        return None;
    }
    Some(ParsedVar {
        var_name: None,
        raw_expr: trimmed.to_owned(),
        fallback: String::new(),
        alpha: None,
        hint,
    })
}

fn terminal_fallback(mut s: &str) -> &str {
    for _ in 0..8 {
        let t = s.trim();
        if let Some((_, Some(next_fb))) = split_balanced_var_expr(t) {
            s = next_fb;
        } else {
            return t;
        }
    }
    s.trim()
}

fn is_border_width_var(v: &ParsedVar) -> bool {
    match v.hint {
        VarTypeHint::Length => true,
        VarTypeHint::Color => false,
        _ => {
            if v.alpha.is_some() {
                return false;
            }
            let fb = terminal_fallback(&v.fallback);
            if !fb.is_empty() {
                if parse_theme_length_px_strict(fb).is_some() {
                    return true;
                }
                if parse_theme_color_str(fb).is_some() {
                    return false;
                }
            }
            let name = v.var_name.as_deref().unwrap_or("");
            name.contains("width") || name.contains("thickness")
        }
    }
}

fn is_box_shadow_var(v: &ParsedVar) -> bool {
    match v.hint {
        VarTypeHint::Shadow => true,
        VarTypeHint::Color => false,
        _ => {
            if v.alpha.is_some() {
                return false;
            }
            let fb = terminal_fallback(&v.fallback);
            if !fb.is_empty() && parse_theme_color_str(fb).is_some() {
                return false;
            }
            let name = v.var_name.as_deref().unwrap_or("");
            name.starts_with("--shadow-") && !name.contains("color")
        }
    }
}

fn is_inset_box_shadow_var(v: &ParsedVar) -> bool {
    match v.hint {
        VarTypeHint::Shadow => true,
        VarTypeHint::Color => false,
        _ => {
            if v.alpha.is_some() {
                return false;
            }
            let fb = terminal_fallback(&v.fallback);
            if !fb.is_empty() && parse_theme_color_str(fb).is_some() {
                return false;
            }
            let name = v.var_name.as_deref().unwrap_or("");
            (name.starts_with("--inset-shadow-") || name.starts_with("--shadow-"))
                && !name.contains("color")
        }
    }
}

fn extract_var_chain<'a>(first_name: &'a str, fallback: &'a str) -> (Vec<&'a str>, &'a str) {
    let mut names = vec![first_name];
    let mut cur = fallback.trim();
    for _ in 0..8 {
        if let Some((next_var, next_fb)) = split_balanced_var_expr(cur)
            && is_valid_css_var_name(next_var) {
                names.push(next_var);
                cur = next_fb.unwrap_or("").trim();
                continue;
            }
        break;
    }
    (names, cur)
}

fn parsed_var_to_color_expr(v: &ParsedVar) -> ColorExpr<OwnedStorage> {
    let alpha = v.alpha.map(AlphaMod::Fixed);
    let fb_str = terminal_fallback(&v.fallback);
    let fallback = if fb_str.is_empty() {
        None
    } else {
        parse_theme_color_str(fb_str)
            .or_else(|| parse_css_color_value(fb_str))
            .or_else(|| parse_color_token(fb_str))
    };
    if let Some(ref name) = v.var_name {
        let (chain, _) = extract_var_chain(name, &v.fallback);
        if chain.len() > 1 {
            let tokens: Vec<TokenRef<OwnedStorage>> = chain
                .into_iter()
                .map(TokenRef::from_owned_name)
                .collect();
            ColorExpr::TokenChain {
                tokens: Arc::from(tokens),
                alpha,
                fallback,
            }
        } else {
            ColorExpr::Token {
                token: TokenRef::from_owned_name(name),
                alpha,
                fallback,
            }
        }
    } else if let Some(c) = fallback {
        ColorExpr::Solid(match v.alpha {
            Some(a) => c.with_opacity(a),
            None => c,
        })
    } else {
        ColorExpr::CurrentColor { alpha }
    }
}

fn negate_length_expr(expr: LengthExpr<OwnedStorage>) -> LengthExpr<OwnedStorage> {
    match expr {
        LengthExpr::Px(v) => LengthExpr::Px(-v),
        LengthExpr::Rem(v) => LengthExpr::Rem(-v),
        LengthExpr::Em(v) => LengthExpr::Em(-v),
        LengthExpr::Lh(v) => LengthExpr::Lh(-v),
        LengthExpr::Percent(v) => LengthExpr::Percent(-v),
        LengthExpr::Viewport(u, v) => LengthExpr::Viewport(u, -v),
        LengthExpr::Container(u, v) => LengthExpr::Container(u, -v),
        LengthExpr::Linear { pct, px } => LengthExpr::Linear { pct: -pct, px: -px },
        LengthExpr::Token { token, fallback_px } => {
            let mut ops = vec![CalcOp::Token(token)];
            if let Some(fb) = fallback_px {
                ops.push(CalcOp::Px(fb));
                ops.push(CalcOp::Fallback);
            }
            ops.push(CalcOp::Mul(-1.0));
            LengthExpr::Calc(Arc::from(ops))
        }
        LengthExpr::Calc(ops) => {
            let mut v: Vec<CalcOp<OwnedStorage>> = ops.iter().cloned().collect();
            v.push(CalcOp::Mul(-1.0));
            LengthExpr::Calc(Arc::from(v))
        }
    }
}

fn parsed_var_to_length_expr(v: &ParsedVar, neg: bool) -> Option<LengthExpr<OwnedStorage>> {
    let base = if let Some(ref name) = v.var_name {
        let (chain, fb_str) = extract_var_chain(name, &v.fallback);
        let fallback_px = if fb_str.is_empty() {
            None
        } else {
            parse_theme_length_px_strict(fb_str).or_else(|| parse_signed_css_px(fb_str))
        };
        if chain.len() > 1 {
            let mut ops: Vec<CalcOp<OwnedStorage>> = Vec::with_capacity(chain.len() * 2 + 1);
            for n in &chain {
                ops.push(CalcOp::Token(TokenRef::from_owned_name(n)));
            }
            if let Some(px) = fallback_px {
                ops.push(CalcOp::Px(px));
                for _ in 0..chain.len() {
                    ops.push(CalcOp::Fallback);
                }
            } else {
                for _ in 0..(chain.len() - 1) {
                    ops.push(CalcOp::Fallback);
                }
            }
            LengthExpr::Calc(Arc::from(ops))
        } else {
            LengthExpr::Token {
                token: TokenRef::from_owned_name(name),
                fallback_px,
            }
        }
    } else {
        parse_css_length_expr(&v.raw_expr)?
    };
    Some(if neg { negate_length_expr(base) } else { base })
}

/// Parses dynamic grid templates containing `var(--*)` into [`GridTemplateSpec<OwnedStorage>`].
pub(super) fn parse_dynamic_grid_template(raw: &str) -> Option<GridTemplateSpec<OwnedStorage>> {
    let parts = split_top_level_tracks(raw);
    if parts.is_empty() {
        return None;
    }
    let mut tracks = Vec::with_capacity(parts.len());
    for part in parts {
        tracks.push(parse_dynamic_grid_track(part)?);
    }
    Some(GridTemplateSpec::Tracks(Arc::from(tracks)))
}

fn parse_dynamic_grid_bound(s: &str) -> Option<GridTrackBoundSpec<OwnedStorage>> {
    let t = s.trim();
    match t {
        "auto" => Some(GridTrackBoundSpec::Auto),
        "min-content" => Some(GridTrackBoundSpec::MinContent),
        "max-content" => Some(GridTrackBoundSpec::MaxContent),
        _ => {
            if let Some(fr) = t.strip_suffix("fr") {
                let v: f32 = fr.trim().parse().ok()?;
                return (v.is_finite() && v >= 0.0).then_some(GridTrackBoundSpec::Fr(v));
            }
            parse_css_length_expr(t).map(GridTrackBoundSpec::Length)
        }
    }
}

fn parse_dynamic_grid_track(s: &str) -> Option<GridTrackSpec<OwnedStorage>> {
    let t = s.trim();
    if let Some(body) = t.strip_prefix("minmax(").and_then(|r| r.strip_suffix(')')) {
        let args = split_top_level_commas(body);
        if args.len() == 2 {
            return Some(GridTrackSpec::MinMax {
                min: parse_dynamic_grid_bound(args[0])?,
                max: parse_dynamic_grid_bound(args[1])?,
            });
        }
        return None;
    }
    match parse_dynamic_grid_bound(t)? {
        GridTrackBoundSpec::Auto => Some(GridTrackSpec::Auto),
        GridTrackBoundSpec::MinContent => Some(GridTrackSpec::MinContent),
        GridTrackBoundSpec::MaxContent => Some(GridTrackSpec::MaxContent),
        GridTrackBoundSpec::Fr(v) => Some(GridTrackSpec::Fr(v)),
        GridTrackBoundSpec::Length(l) => Some(GridTrackSpec::Length(l)),
    }
}

fn emit_var_target<T: StyleSink + ?Sized>(
    sink: &mut T,
    target: VarTarget,
    mask: u8,
    neg: bool,
    v: &ParsedVar,
) -> bool {
    match target {
        VarTarget::Bg => {
            sink.push_base(PropValue::BackgroundColor(parsed_var_to_color_expr(v)));
        }
        VarTarget::BgImage => {
            if let Some(decl) = parse_bg_image_decl_str(&v.fallback) {
                sink.set_bg_image_decl(decl);
            } else if let Some(ref name) = v.var_name {
                // Store token reference in LocalFile marker for theme-time gradient/image expansion.
                let layer = crate::values::BgLayerSpec {
                    source: crate::values::PaintImageSpec::Image(
                        crate::values::ImageSource::LocalFile {
                            path: Arc::from(format!("var({name})")),
                            format: crate::values::ImageFormat::Svg,
                        },
                    ),
                    size: crate::BgSize::Auto,
                    position: (LengthExpr::Percent(0.0), LengthExpr::Percent(0.0)),
                    repeat: crate::BgRepeat::Repeat,
                    origin: crate::BgOrigin::Padding,
                    clip: crate::BgClip::Border,
                    attachment: crate::BgAttachment::Scroll,
                    blend: crate::BgBlendMode::Normal,
                };
                sink.set_bg_image_decl(crate::values::BgImageDecl::explicit(Arc::from([layer])));
            }
        }
        VarTarget::BgFromColor => {
            let mut s = BgGradientSlots::empty();
            s.from = Some(GradientStopSpec {
                color: parsed_var_to_color_expr(v),
                position: None,
                position_end: None,
                hint: None,
            });
            sink.push_bg_slot(s);
        }
        VarTarget::BgViaColor => {
            let mut s = BgGradientSlots::empty();
            s.via = ViaSlot::Set(GradientStopSpec {
                color: parsed_var_to_color_expr(v),
                position: None,
                position_end: None,
                hint: None,
            });
            sink.push_bg_slot(s);
        }
        VarTarget::BgToColor => {
            let mut s = BgGradientSlots::empty();
            s.to = Some(GradientStopSpec {
                color: parsed_var_to_color_expr(v),
                position: None,
                position_end: None,
                hint: None,
            });
            sink.push_bg_slot(s);
        }
        VarTarget::TextColor => {
            sink.push_base(PropValue::Color(parsed_var_to_color_expr(v)));
        }
        VarTarget::BorderColor => {
            sink.set_border_color_expr_sides(0b1111, parsed_var_to_color_expr(v));
        }
        VarTarget::BorderSideColor => {
            sink.set_border_color_expr_sides(mask, parsed_var_to_color_expr(v));
        }
        VarTarget::BorderSideColorLogical => {
            let expr = parsed_var_to_color_expr(v);
            if (mask & 0b01) != 0 {
                sink.push_prop(
                    PropValue::BorderLeftColor(expr.clone()),
                    DirMask::Ltr,
                    PropertyOrder::BORDER_COLOR_SIDE,
                );
                sink.push_prop(
                    PropValue::BorderRightColor(expr.clone()),
                    DirMask::Rtl,
                    PropertyOrder::BORDER_COLOR_SIDE,
                );
            }
            if (mask & 0b10) != 0 {
                sink.push_prop(
                    PropValue::BorderRightColor(expr.clone()),
                    DirMask::Ltr,
                    PropertyOrder::BORDER_COLOR_SIDE,
                );
                sink.push_prop(
                    PropValue::BorderLeftColor(expr),
                    DirMask::Rtl,
                    PropertyOrder::BORDER_COLOR_SIDE,
                );
            }
        }
        VarTarget::BorderWidth => {
            let Some(len) = parsed_var_to_length_expr(v, false) else {
                return false;
            };
            let order = match mask.count_ones() {
                4 => PropertyOrder::BORDER_WIDTH_ALL,
                2 => PropertyOrder::BORDER_WIDTH_AXIS,
                _ => PropertyOrder::BORDER_WIDTH_SIDE,
            };
            if (mask & 0b0001) != 0 {
                sink.push_base_order(PropValue::BorderTopWidth(len.clone()), order);
            }
            if (mask & 0b0010) != 0 {
                sink.push_base_order(PropValue::BorderRightWidth(len.clone()), order);
            }
            if (mask & 0b0100) != 0 {
                sink.push_base_order(PropValue::BorderBottomWidth(len.clone()), order);
            }
            if (mask & 0b1000) != 0 {
                sink.push_base_order(PropValue::BorderLeftWidth(len), order);
            }
        }
        VarTarget::BorderWidthLogical => {
            let Some(len) = parsed_var_to_length_expr(v, false) else {
                return false;
            };
            if (mask & 0b01) != 0 {
                sink.push_prop(
                    PropValue::BorderLeftWidth(len.clone()),
                    DirMask::Ltr,
                    PropertyOrder::BORDER_WIDTH_SIDE,
                );
                sink.push_prop(
                    PropValue::BorderRightWidth(len.clone()),
                    DirMask::Rtl,
                    PropertyOrder::BORDER_WIDTH_SIDE,
                );
            }
            if (mask & 0b10) != 0 {
                sink.push_prop(
                    PropValue::BorderRightWidth(len.clone()),
                    DirMask::Ltr,
                    PropertyOrder::BORDER_WIDTH_SIDE,
                );
                sink.push_prop(
                    PropValue::BorderLeftWidth(len),
                    DirMask::Rtl,
                    PropertyOrder::BORDER_WIDTH_SIDE,
                );
            }
        }
        VarTarget::BorderRadius => {
            let Some(len) = parsed_var_to_length_expr(v, false) else {
                return false;
            };
            let cr = crate::values::CornerRadiusExpr::uniform(len);
            let order = match mask.count_ones() {
                4 => PropertyOrder::RADIUS_ALL,
                2 => PropertyOrder::RADIUS_SIDE,
                _ => PropertyOrder::RADIUS_CORNER,
            };
            if (mask & 0b0001) != 0 {
                sink.push_base_order(PropValue::BorderTopLeftRadius(cr.clone()), order);
            }
            if (mask & 0b0010) != 0 {
                sink.push_base_order(PropValue::BorderTopRightRadius(cr.clone()), order);
            }
            if (mask & 0b0100) != 0 {
                sink.push_base_order(PropValue::BorderBottomRightRadius(cr.clone()), order);
            }
            if (mask & 0b1000) != 0 {
                sink.push_base_order(PropValue::BorderBottomLeftRadius(cr), order);
            }
        }
        VarTarget::BorderRadiusLogical => {
            let Some(len) = parsed_var_to_length_expr(v, false) else {
                return false;
            };
            let cr = crate::values::CornerRadiusExpr::uniform(len);
            let order = match mask.count_ones() {
                4 => PropertyOrder::RADIUS_ALL,
                2 => PropertyOrder::RADIUS_SIDE,
                _ => PropertyOrder::RADIUS_CORNER,
            };
            if (mask & 0b0001) != 0 {
                sink.push_prop(PropValue::BorderTopLeftRadius(cr.clone()), DirMask::Ltr, order);
                sink.push_prop(PropValue::BorderTopRightRadius(cr.clone()), DirMask::Rtl, order);
            }
            if (mask & 0b0010) != 0 {
                sink.push_prop(PropValue::BorderTopRightRadius(cr.clone()), DirMask::Ltr, order);
                sink.push_prop(PropValue::BorderTopLeftRadius(cr.clone()), DirMask::Rtl, order);
            }
            if (mask & 0b0100) != 0 {
                sink.push_prop(PropValue::BorderBottomRightRadius(cr.clone()), DirMask::Ltr, order);
                sink.push_prop(PropValue::BorderBottomLeftRadius(cr.clone()), DirMask::Rtl, order);
            }
            if (mask & 0b1000) != 0 {
                sink.push_prop(PropValue::BorderBottomLeftRadius(cr.clone()), DirMask::Ltr, order);
                sink.push_prop(PropValue::BorderBottomRightRadius(cr), DirMask::Rtl, order);
            }
        }
        VarTarget::RingColor => {
            let mut r = RingDecl::empty();
            r.color = Some(parsed_var_to_color_expr(v));
            sink.push_base(PropValue::Ring(crate::storage::RefSpec::new(r)));
        }
        VarTarget::InsetRingColor => {
            let mut r = RingDecl::empty();
            r.inset_color = Some(parsed_var_to_color_expr(v));
            sink.push_base(PropValue::Ring(crate::storage::RefSpec::new(r)));
        }
        VarTarget::OutlineColor => {
            sink.push_base(PropValue::OutlineColor(parsed_var_to_color_expr(v)));
        }
        VarTarget::DivideColor => {
            sink.push_base(PropValue::DivideColor(parsed_var_to_color_expr(v)));
        }
        VarTarget::DecorationColor => {
            sink.push_base(PropValue::TextDecorationColor(parsed_var_to_color_expr(v)));
        }
        VarTarget::ShadowColor => {
            let mut s = BoxShadowSlots::empty();
            s.outer_color = Some(parsed_var_to_color_expr(v));
            sink.push_box_shadow_slot(s);
        }
        VarTarget::InsetShadowColor => {
            let mut s = BoxShadowSlots::empty();
            s.inset_color = Some(parsed_var_to_color_expr(v));
            sink.push_box_shadow_slot(s);
        }
        VarTarget::TextShadowColor => {
            let mut s = BoxShadowSlots::empty();
            s.outer_color = Some(parsed_var_to_color_expr(v));
            sink.push_text_shadow_slot(s);
        }
        VarTarget::DropShadowColor => {
            let mut s = crate::values::FilterSlots::empty();
            s.drop_shadow_color = Some(parsed_var_to_color_expr(v));
            sink.push_filter_slot(s, false);
        }
        VarTarget::BoxShadow | VarTarget::InsetBoxShadow => {
            if let Some(decl) = parse_box_shadow_list(&v.fallback)
                .or_else(|| parse_box_shadow_list(&v.raw_expr))
            {
                sink.push_base(PropValue::BoxShadow(decl));
            } else {
                sink.push_base(PropValue::BoxShadow(BoxShadowDecl::None));
            }
        }
        VarTarget::AccentColor => {
            sink.push_base(PropValue::AccentColor(ColorOrAuto::Color(
                parsed_var_to_color_expr(v),
            )));
        }
        VarTarget::CaretColor => {
            sink.push_base(PropValue::CaretColor(ColorOrAuto::Color(
                parsed_var_to_color_expr(v),
            )));
        }
        VarTarget::ScrollbarThumb => {
            sink.push_base(PropValue::ScrollbarColor(crate::storage::RefSpec::new(
                ScrollbarColorsSpec::Custom {
                    thumb: Some(parsed_var_to_color_expr(v)),
                    track: None,
                    resets_prior: false,
                },
            )));
        }
        VarTarget::ScrollbarTrack => {
            sink.push_base(PropValue::ScrollbarColor(crate::storage::RefSpec::new(
                ScrollbarColorsSpec::Custom {
                    thumb: None,
                    track: Some(parsed_var_to_color_expr(v)),
                    resets_prior: false,
                },
            )));
        }
        VarTarget::SvgFill => {
            sink.push_base(PropValue::SvgFill(SvgPaintSpec::Color(
                parsed_var_to_color_expr(v),
            )));
        }
        VarTarget::SvgStroke => {
            sink.push_base(PropValue::SvgStroke(SvgPaintSpec::Color(
                parsed_var_to_color_expr(v),
            )));
        }
        VarTarget::Pad => {
            let Some(len) = parsed_var_to_length_expr(v, neg) else {
                return false;
            };
            let order = match mask.count_ones() {
                4 => PropertyOrder::PADDING_ALL,
                2 => PropertyOrder::PADDING_AXIS,
                _ => PropertyOrder::PADDING_SIDE,
            };
            if (mask & 0b0001) != 0 {
                sink.push_base_order(PropValue::PaddingTop(len.clone()), order);
            }
            if (mask & 0b0010) != 0 {
                sink.push_base_order(PropValue::PaddingRight(len.clone()), order);
            }
            if (mask & 0b0100) != 0 {
                sink.push_base_order(PropValue::PaddingBottom(len.clone()), order);
            }
            if (mask & 0b1000) != 0 {
                sink.push_base_order(PropValue::PaddingLeft(len), order);
            }
        }
        VarTarget::PadLogical => {
            let Some(len) = parsed_var_to_length_expr(v, neg) else {
                return false;
            };
            if (mask & 0b01) != 0 {
                sink.push_prop(PropValue::PaddingLeft(len.clone()), DirMask::Ltr, PropertyOrder::PADDING_SIDE);
                sink.push_prop(PropValue::PaddingRight(len.clone()), DirMask::Rtl, PropertyOrder::PADDING_SIDE);
            }
            if (mask & 0b10) != 0 {
                sink.push_prop(PropValue::PaddingRight(len.clone()), DirMask::Ltr, PropertyOrder::PADDING_SIDE);
                sink.push_prop(PropValue::PaddingLeft(len), DirMask::Rtl, PropertyOrder::PADDING_SIDE);
            }
        }
        VarTarget::Margin => {
            let Some(len) = parsed_var_to_length_expr(v, neg) else {
                return false;
            };
            let off = OffsetExpr::Length(len);
            let m4 = mask & 0b1111;
            let order = match m4.count_ones() {
                4 => PropertyOrder::MARGIN_ALL,
                2 => PropertyOrder::MARGIN_AXIS,
                _ => PropertyOrder::MARGIN_SIDE,
            };
            if (m4 & 0b0001) != 0 {
                sink.push_base_order(PropValue::MarginTop(off.clone()), order);
            }
            if (m4 & 0b0010) != 0 {
                sink.push_base_order(PropValue::MarginRight(off.clone()), order);
            }
            if (m4 & 0b0100) != 0 {
                sink.push_base_order(PropValue::MarginBottom(off.clone()), order);
            }
            if (m4 & 0b1000) != 0 {
                sink.push_base_order(PropValue::MarginLeft(off), order);
            }
        }
        VarTarget::MarginLogical => {
            let Some(len) = parsed_var_to_length_expr(v, neg) else {
                return false;
            };
            let off = OffsetExpr::Length(len);
            if (mask & 0b01) != 0 {
                sink.push_prop(PropValue::MarginLeft(off.clone()), DirMask::Ltr, PropertyOrder::MARGIN_SIDE);
                sink.push_prop(PropValue::MarginRight(off.clone()), DirMask::Rtl, PropertyOrder::MARGIN_SIDE);
            }
            if (mask & 0b10) != 0 {
                sink.push_prop(PropValue::MarginRight(off.clone()), DirMask::Ltr, PropertyOrder::MARGIN_SIDE);
                sink.push_prop(PropValue::MarginLeft(off), DirMask::Rtl, PropertyOrder::MARGIN_SIDE);
            }
        }
        VarTarget::Gap => {
            let Some(len) = parsed_var_to_length_expr(v, false) else {
                return false;
            };
            let order = if mask == 0b11 {
                PropertyOrder::GAP_ALL
            } else {
                PropertyOrder::GAP_AXIS
            };
            if (mask & 0b01) != 0 {
                sink.push_base_order(PropValue::GapX(len.clone()), order);
            }
            if (mask & 0b10) != 0 {
                sink.push_base_order(PropValue::GapY(len), order);
            }
        }
        VarTarget::Width => {
            let Some(len) = parsed_var_to_length_expr(v, false) else {
                return false;
            };
            let order = if mask == 1 {
                PropertyOrder::SIZE_SHORTHAND
            } else {
                PropertyOrder::SIZE_AXIS
            };
            sink.push_base_order(PropValue::Width(SizeExpr::Length(len)), order);
        }
        VarTarget::Height => {
            let Some(len) = parsed_var_to_length_expr(v, false) else {
                return false;
            };
            let order = if mask == 1 {
                PropertyOrder::SIZE_SHORTHAND
            } else {
                PropertyOrder::SIZE_AXIS
            };
            sink.push_base_order(PropValue::Height(SizeExpr::Length(len)), order);
        }
        VarTarget::MinWidth => {
            let Some(len) = parsed_var_to_length_expr(v, false) else {
                return false;
            };
            sink.push_base(PropValue::MinWidth(SizeExpr::Length(len)));
        }
        VarTarget::MaxWidth => {
            let Some(len) = parsed_var_to_length_expr(v, false) else {
                return false;
            };
            sink.push_base(PropValue::MaxWidth(SizeExpr::Length(len)));
        }
        VarTarget::MinHeight => {
            let Some(len) = parsed_var_to_length_expr(v, false) else {
                return false;
            };
            sink.push_base(PropValue::MinHeight(SizeExpr::Length(len)));
        }
        VarTarget::MaxHeight => {
            let Some(len) = parsed_var_to_length_expr(v, false) else {
                return false;
            };
            sink.push_base(PropValue::MaxHeight(SizeExpr::Length(len)));
        }
        VarTarget::PosOffset => {
            let Some(len) = parsed_var_to_length_expr(v, neg) else {
                return false;
            };
            let off = OffsetExpr::Length(len);
            let order = match mask.count_ones() {
                4 => PropertyOrder::INSET_ALL,
                2 => PropertyOrder::INSET_AXIS,
                _ => PropertyOrder::INSET_SIDE,
            };
            if (mask & 0b0001) != 0 {
                sink.push_base_order(PropValue::InsetTop(off.clone()), order);
            }
            if (mask & 0b0010) != 0 {
                sink.push_base_order(PropValue::InsetRight(off.clone()), order);
            }
            if (mask & 0b0100) != 0 {
                sink.push_base_order(PropValue::InsetBottom(off.clone()), order);
            }
            if (mask & 0b1000) != 0 {
                sink.push_base_order(PropValue::InsetLeft(off), order);
            }
        }
        VarTarget::PosLogical => {
            let Some(len) = parsed_var_to_length_expr(v, neg) else {
                return false;
            };
            let off = OffsetExpr::Length(len);
            if (mask & 0b01) != 0 {
                sink.push_prop(PropValue::InsetLeft(off.clone()), DirMask::Ltr, PropertyOrder::INSET_SIDE);
                sink.push_prop(PropValue::InsetRight(off.clone()), DirMask::Rtl, PropertyOrder::INSET_SIDE);
            }
            if (mask & 0b10) != 0 {
                sink.push_prop(PropValue::InsetRight(off.clone()), DirMask::Ltr, PropertyOrder::INSET_SIDE);
                sink.push_prop(PropValue::InsetLeft(off), DirMask::Rtl, PropertyOrder::INSET_SIDE);
            }
        }
        VarTarget::Translate => {
            let Some(len) = parsed_var_to_length_expr(v, neg) else {
                return false;
            };
            let mut s = TransformSlots::empty();
            if (mask & 0b01) != 0 {
                s.translate_x = Some(len.clone());
            }
            if (mask & 0b10) != 0 {
                s.translate_y = Some(len);
            }
            sink.push_transform_slot(s);
        }
        VarTarget::FontSize => {
            let Some(len) = parsed_var_to_length_expr(v, false) else {
                return false;
            };
            sink.push_base_order(PropValue::FontSize(len), PropertyOrder::FONT_SIZE);
        }
        VarTarget::LineHeight => {
            let fb = terminal_fallback(&v.fallback);
            if let Ok(r) = fb.parse::<f32>()
                && r.is_finite() && r > 0.0 {
                    sink.push_base_order(
                        PropValue::LineHeight(LineHeightExpr::Relative(r)),
                        PropertyOrder::LINE_HEIGHT,
                    );
                    return true;
                }
            let Some(len) = parsed_var_to_length_expr(v, false) else {
                return false;
            };
            sink.push_base_order(
                PropValue::LineHeight(LineHeightExpr::Length(len)),
                PropertyOrder::LINE_HEIGHT,
            );
        }
        VarTarget::LetterSpacing => {
            let Some(len) = parsed_var_to_length_expr(v, neg) else {
                return false;
            };
            sink.push_base(PropValue::LetterSpacing(LetterSpacingExpr::Length(len)));
        }
        VarTarget::FontFamily => {
            let fb = if v.fallback.is_empty() {
                v.var_name.as_deref().unwrap_or("sans-serif")
            } else {
                &v.fallback
            };
            sink.push_base(PropValue::FontFamily(parse_font_family_stack(fb)));
        }
        VarTarget::TransitionTiming => {
            // `PropValue::TransitionTiming` holds a concrete curve (no token slot). An unbound
            // `ease-(--x)` with no authored fallback must not silently become `ease-in-out`.
            let Some(e) = parse_easing_spec(&v.fallback) else {
                return false;
            };
            sink.push_base(PropValue::TransitionTiming(e));
        }
        VarTarget::Animation => {
            let s = if v.fallback.is_empty() {
                v.var_name.as_deref().unwrap_or("none")
            } else {
                &v.fallback
            };
            sink.push_base(PropValue::Animation(crate::storage::RefSpec::new(
                parse_animation_spec(s),
            )));
        }
        VarTarget::FilterBlur | VarTarget::BackdropBlur => {
            let Some(len) = parsed_var_to_length_expr(v, false) else {
                return false;
            };
            let mut s = FilterSlots::empty();
            s.blur = Some(len);
            let decl = FilterDecl::Slots {
                slots: Arc::new(s),
                resets_prior: false,
            };
            if target == VarTarget::BackdropBlur {
                sink.push_base(PropValue::BackdropFilter(decl));
            } else {
                sink.push_base(PropValue::Filter(decl));
            }
        }
        VarTarget::FilterSaturate | VarTarget::BackdropSaturate => {
            let factor = terminal_fallback(&v.fallback)
                .trim_end_matches('%')
                .parse::<f32>()
                .ok()
                .map(|n| if v.fallback.contains('%') { n / 100.0 } else { n })
                .unwrap_or(1.0);
            let mut s = FilterSlots::empty();
            s.saturate = Some(factor);
            let decl = FilterDecl::Slots {
                slots: Arc::new(s),
                resets_prior: false,
            };
            if target == VarTarget::BackdropSaturate {
                sink.push_base(PropValue::BackdropFilter(decl));
            } else {
                sink.push_base(PropValue::Filter(decl));
            }
        }
        VarTarget::TransformOrigin => {
            if let Some(ref name) = v.var_name {
                sink.push_base(PropValue::TransformOrigin(crate::storage::RefSpec::new([
                    LengthExpr::Token {
                        token: TokenRef::from_owned_name(name),
                        fallback_px: None,
                    },
                    LengthExpr::Percent(50.0),
                    LengthExpr::Px(0.0),
                ])));
            } else {
                sink.push_base(PropValue::TransformOrigin(crate::storage::RefSpec::new([
                    LengthExpr::Percent(50.0),
                    LengthExpr::Percent(50.0),
                    LengthExpr::Px(0.0),
                ])));
            }
        }
        VarTarget::GridColsTemplate | VarTarget::GridRowsTemplate => {
            let tpl = if let Some(spec) = parse_dynamic_grid_template(&v.raw_expr) {
                spec
            } else if let Some(ref name) = v.var_name {
                GridTemplateSpec::Tracks(Arc::from([GridTrackSpec::Length(LengthExpr::Token {
                    token: TokenRef::from_owned_name(name),
                    fallback_px: None,
                })]))
            } else {
                return false;
            };
            if target == VarTarget::GridColsTemplate {
                sink.push_base(PropValue::GridTemplateColumns(tpl));
            } else {
                sink.push_base(PropValue::GridTemplateRows(tpl));
            }
        }
    }
    true
}

/// Attempts to parse a Tailwind CSS v4 utility token referencing a CSS variable (`(--*)`,
/// `[var(--*)]`, `[calc(...)]`, `[clamp(...)]`, `[22vh]`).
pub(super) fn try_apply_theme_var_token<T: StyleSink + ?Sized>(
    sink: &mut T,
    token: &str,
    raw_token: &str,
) -> Result<bool, ParseError> {
    let (neg, pos) = match token.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, token),
    };

    if let Some((target, mask, rest)) = match_margin_or_tracking(pos) {
        let allow_calc = !matches!(target, VarTarget::LetterSpacing);
        let allow_pct_calc = matches!(target, VarTarget::Margin | VarTarget::MarginLogical);
        if looks_like_var_rhs(rest) || (allow_calc && looks_like_vp_math_rhs(rest, allow_pct_calc)) {
            let v = parse_var_ref_or_calc(rest, false, allow_calc)
                .ok_or_else(|| ParseError::unknown(raw_token))?;
            if emit_var_target(sink, target, mask, neg, &v) {
                return Ok(true);
            }
            return Err(ParseError::unknown(raw_token));
        }
    }
    if neg {
        return Ok(false);
    }

    // Dynamic grid templates containing `var(--*)`
    if let Some((target, rest)) = token
        .strip_prefix("grid-cols-")
        .map(|r| (VarTarget::GridColsTemplate, r))
        .or_else(|| {
            token
                .strip_prefix("grid-rows-")
                .map(|r| (VarTarget::GridRowsTemplate, r))
        })
        && looks_like_var_rhs(rest) {
            if let Some(v) = parse_var_ref(rest, false) {
                emit_var_target(sink, target, 0, false, &v);
                return Ok(true);
            }
            if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                let decoded = decode_tailwind_arbitrary_str(inner);
                let trimmed = decoded.trim();
                if let Some(spec) = parse_dynamic_grid_template(trimmed) {
                    if target == VarTarget::GridColsTemplate {
                        sink.push_base(PropValue::GridTemplateColumns(spec));
                    } else {
                        sink.push_base(PropValue::GridTemplateRows(spec));
                    }
                    return Ok(true);
                }
            }
            return Err(ParseError::unknown(raw_token));
        }

    // `bg-(image:--*)` / `bg-(--*)`
    if let Some(rest) = token.strip_prefix("bg-")
        && looks_like_var_rhs(rest) {
            let v = parse_var_ref(rest, true).ok_or_else(|| ParseError::unknown(raw_token))?;
            let target = if v.hint == VarTypeHint::Image {
                VarTarget::BgImage
            } else {
                VarTarget::Bg
            };
            emit_var_target(sink, target, 0, false, &v);
            return Ok(true);
        }

    // `inset-shadow-(--*)` or `inset-shadow-[...var(--*)...]`
    if let Some(rest) = token.strip_prefix("inset-shadow-")
        && looks_like_var_rhs(rest) {
            if let Some(v) = parse_var_ref(rest, true) {
                let target = if is_inset_box_shadow_var(&v) {
                    VarTarget::InsetBoxShadow
                } else {
                    VarTarget::InsetShadowColor
                };
                emit_var_target(sink, target, 0, false, &v);
                return Ok(true);
            }
            if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                let decoded = decode_tailwind_arbitrary_str(inner);
                if let Some(decl) = parse_box_shadow_list(decoded.trim()) {
                    sink.push_base(PropValue::BoxShadow(decl));
                    return Ok(true);
                }
            }
            return Err(ParseError::unknown(raw_token));
        }

    // Filters, origin, animation variable bindings
    if let Some((target, rest)) = token
        .strip_prefix("backdrop-blur-")
        .map(|r| (VarTarget::BackdropBlur, r))
        .or_else(|| token.strip_prefix("blur-").map(|r| (VarTarget::FilterBlur, r)))
        .or_else(|| {
            token
                .strip_prefix("backdrop-saturate-")
                .map(|r| (VarTarget::BackdropSaturate, r))
        })
        .or_else(|| {
            token
                .strip_prefix("saturate-")
                .map(|r| (VarTarget::FilterSaturate, r))
        })
        .or_else(|| {
            token
                .strip_prefix("origin-")
                .map(|r| (VarTarget::TransformOrigin, r))
        })
        .or_else(|| {
            token
                .strip_prefix("animate-")
                .map(|r| (VarTarget::Animation, r))
        })
        && looks_like_var_rhs(rest) {
            let allow_calc = matches!(target, VarTarget::BackdropBlur | VarTarget::FilterBlur);
            let v = parse_var_ref_or_calc(rest, false, allow_calc)
                .ok_or_else(|| ParseError::unknown(raw_token))?;
            emit_var_target(sink, target, 0, false, &v);
            return Ok(true);
        }

    // Border width vs border color
    if let Some((side_mask, is_logical, is_uniform, rest)) = match_border_prefix(token)
        && looks_like_var_rhs(rest) {
            let v = parse_var_ref(rest, true).ok_or_else(|| ParseError::unknown(raw_token))?;
            let target = if is_border_width_var(&v) {
                if is_logical {
                    VarTarget::BorderWidthLogical
                } else {
                    VarTarget::BorderWidth
                }
            } else if is_uniform {
                VarTarget::BorderColor
            } else if is_logical {
                VarTarget::BorderSideColorLogical
            } else {
                VarTarget::BorderSideColor
            };
            emit_var_target(sink, target, side_mask, false, &v);
            return Ok(true);
        }

    // Shadow color vs full box-shadow token
    if let Some(rest) = token.strip_prefix("shadow-")
        && looks_like_var_rhs(rest) {
            if let Some(v) = parse_var_ref(rest, true) {
                let target = if is_box_shadow_var(&v) {
                    VarTarget::BoxShadow
                } else {
                    VarTarget::ShadowColor
                };
                emit_var_target(sink, target, 0, false, &v);
                return Ok(true);
            }
            if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                let decoded = decode_tailwind_arbitrary_str(inner);
                if let Some(decl) = parse_box_shadow_list(decoded.trim()) {
                    sink.push_base(PropValue::BoxShadow(decl));
                    return Ok(true);
                }
            }
            return Err(ParseError::unknown(raw_token));
        }

    // `text-shadow-` and `text-`
    if let Some(rest) = token.strip_prefix("text-shadow-")
        && looks_like_var_rhs(rest) {
            let v = parse_var_ref(rest, true).ok_or_else(|| ParseError::unknown(raw_token))?;
            emit_var_target(sink, VarTarget::TextShadowColor, 0, false, &v);
            return Ok(true);
        }
    if let Some(rest) = token.strip_prefix("text-") {
        if looks_like_var_rhs(rest) {
            let v = parse_var_ref(rest, true).ok_or_else(|| ParseError::unknown(raw_token))?;
            let target = if v.hint == VarTypeHint::Length {
                VarTarget::FontSize
            } else {
                VarTarget::TextColor
            };
            emit_var_target(sink, target, 0, false, &v);
            return Ok(true);
        }
        if looks_like_vp_math_rhs(rest, false) {
            let v = parse_var_ref_or_calc(rest, false, true)
                .ok_or_else(|| ParseError::unknown(raw_token))?;
            if emit_var_target(sink, VarTarget::FontSize, 0, false, &v) {
                return Ok(true);
            }
            return Err(ParseError::unknown(raw_token));
        }
    }

    // Remaining color utilities
    if let Some((target, rest)) = match_color_prefix(token)
        && looks_like_var_rhs(rest) {
            let v = parse_var_ref(rest, true).ok_or_else(|| ParseError::unknown(raw_token))?;
            emit_var_target(sink, target, 0, false, &v);
            return Ok(true);
        }

    // `size-` emits both Width and Height with SIZE_SHORTHAND order
    if let Some(rest) = token.strip_prefix("size-")
        && (looks_like_var_rhs(rest) || looks_like_vp_math_rhs(rest, false)) {
            let v = parse_var_ref_or_calc(rest, false, true)
                .ok_or_else(|| ParseError::unknown(raw_token))?;
            if emit_var_target(sink, VarTarget::Width, 1, false, &v)
                && emit_var_target(sink, VarTarget::Height, 1, false, &v)
            {
                return Ok(true);
            }
            return Err(ParseError::unknown(raw_token));
        }

    // Padding, gap, sizing, border-radius, typography, easing
    if let Some((target, mask, rest)) = match_length_or_font_prefix(token) {
        let allow_calc = !matches!(target, VarTarget::FontFamily | VarTarget::TransitionTiming);
        let allow_pct_calc = matches!(target, VarTarget::Pad | VarTarget::PadLogical | VarTarget::Gap);
        if looks_like_var_rhs(rest) || (allow_calc && looks_like_vp_math_rhs(rest, allow_pct_calc)) {
            let v = parse_var_ref_or_calc(rest, false, allow_calc)
                .ok_or_else(|| ParseError::unknown(raw_token))?;
            if emit_var_target(sink, target, mask, false, &v) {
                return Ok(true);
            }
            return Err(ParseError::unknown(raw_token));
        }
    }

    Ok(false)
}

#[inline]
fn looks_like_var_rhs(rest: &str) -> bool {
    rest.starts_with('(') || (rest.starts_with('[') && rest.contains("var(--"))
}

fn contains_live_em_or_lh(s: &str) -> bool {
    let bytes = s.as_bytes();
    for i in 0..bytes.len().saturating_sub(1) {
        let pair = &bytes[i..i + 2];
        if (pair == b"em" || pair == b"lh")
            && (i == 0 || bytes[i - 1] != b'r')
            && (i > 0 && bytes[i - 1].is_ascii_digit())
        {
            return true;
        }
    }
    false
}

fn looks_like_vp_math_rhs(rest: &str, allow_percent_calc: bool) -> bool {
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
    let has_fn = |p: &str| {
        s.as_bytes()
            .get(..p.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(p.as_bytes()))
    };
    if has_fn("min(")
        || has_fn("max(")
        || has_fn("clamp(")
        || has_fn("round(")
        || has_fn("abs(")
        || has_fn("sign(")
        || has_fn("mod(")
        || has_fn("rem(")
    {
        return true;
    }
    if has_fn("calc(") {
        return s.contains("vw")
            || s.contains("vh")
            || s.contains("vmin")
            || s.contains("vmax")
            || s.contains("cqw")
            || s.contains("cqh")
            || s.contains("cqi")
            || s.contains("cqb")
            || s.contains("cqmin")
            || s.contains("cqmax")
            || s.contains("min(")
            || s.contains("max(")
            || s.contains("clamp(")
            || s.contains("round(")
            || s.contains("abs(")
            || s.contains("sign(")
            || s.contains("mod(")
            || s.contains("rem(")
            || contains_live_em_or_lh(s)
            || (allow_percent_calc && s.contains('%'));
    }
    false
}

fn match_margin_or_tracking(pos: &str) -> Option<(VarTarget, u8, &str)> {
    const TABLE: &[(&str, VarTarget, u8)] = &[
        ("m-", VarTarget::Margin, 0b11111),
        ("mx-", VarTarget::Margin, 0b11010),
        ("my-", VarTarget::Margin, 0b00101),
        ("mt-", VarTarget::Margin, 0b00001),
        ("mr-", VarTarget::Margin, 0b10010),
        ("mb-", VarTarget::Margin, 0b00100),
        ("ml-", VarTarget::Margin, 0b11000),
        ("ms-", VarTarget::MarginLogical, 0b01),
        ("me-", VarTarget::MarginLogical, 0b10),
        ("tracking-", VarTarget::LetterSpacing, 0),
        ("inset-x-", VarTarget::PosOffset, 0b1010),
        ("inset-y-", VarTarget::PosOffset, 0b0101),
        ("inset-", VarTarget::PosOffset, 0b1111),
        ("top-", VarTarget::PosOffset, 0b0001),
        ("right-", VarTarget::PosOffset, 0b0010),
        ("bottom-", VarTarget::PosOffset, 0b0100),
        ("left-", VarTarget::PosOffset, 0b1000),
        ("start-", VarTarget::PosLogical, 0b01),
        ("end-", VarTarget::PosLogical, 0b10),
        ("translate-x-", VarTarget::Translate, 0b01),
        ("translate-y-", VarTarget::Translate, 0b10),
        ("translate-", VarTarget::Translate, 0b11),
    ];
    for &(prefix, target, mask) in TABLE {
        if let Some(rest) = pos.strip_prefix(prefix) {
            return Some((target, mask, rest));
        }
    }
    None
}

fn match_border_prefix(tok: &str) -> Option<(u8, bool, bool, &str)> {
    const TABLE: &[(&str, u8, bool, bool)] = &[
        ("border-t-", 0b0001, false, false),
        ("border-r-", 0b0010, false, false),
        ("border-b-", 0b0100, false, false),
        ("border-l-", 0b1000, false, false),
        ("border-x-", 0b1010, false, false),
        ("border-y-", 0b0101, false, false),
        ("border-s-", 0b01, true, false),
        ("border-e-", 0b10, true, false),
        ("border-", 0b1111, false, true),
    ];
    for &(prefix, mask, is_log, is_uni) in TABLE {
        if let Some(rest) = tok.strip_prefix(prefix) {
            return Some((mask, is_log, is_uni, rest));
        }
    }
    None
}

fn match_color_prefix(tok: &str) -> Option<(VarTarget, &str)> {
    const TABLE: &[(&str, VarTarget)] = &[
        ("scrollbar-thumb-", VarTarget::ScrollbarThumb),
        ("scrollbar-track-", VarTarget::ScrollbarTrack),
        ("inset-shadow-", VarTarget::InsetShadowColor),
        ("drop-shadow-", VarTarget::DropShadowColor),
        ("inset-ring-", VarTarget::InsetRingColor),
        ("decoration-", VarTarget::DecorationColor),
        ("outline-", VarTarget::OutlineColor),
        ("divide-", VarTarget::DivideColor),
        ("accent-", VarTarget::AccentColor),
        ("stroke-", VarTarget::SvgStroke),
        ("caret-", VarTarget::CaretColor),
        ("ring-", VarTarget::RingColor),
        ("from-", VarTarget::BgFromColor),
        ("fill-", VarTarget::SvgFill),
        ("via-", VarTarget::BgViaColor),
        ("bg-", VarTarget::Bg),
        ("to-", VarTarget::BgToColor),
    ];
    for &(prefix, target) in TABLE {
        if let Some(rest) = tok.strip_prefix(prefix) {
            return Some((target, rest));
        }
    }
    None
}

fn match_length_or_font_prefix(tok: &str) -> Option<(VarTarget, u8, &str)> {
    const TABLE: &[(&str, VarTarget, u8)] = &[
        ("p-", VarTarget::Pad, 0b1111),
        ("px-", VarTarget::Pad, 0b1010),
        ("py-", VarTarget::Pad, 0b0101),
        ("pt-", VarTarget::Pad, 0b0001),
        ("pr-", VarTarget::Pad, 0b0010),
        ("pb-", VarTarget::Pad, 0b0100),
        ("pl-", VarTarget::Pad, 0b1000),
        ("ps-", VarTarget::PadLogical, 0b01),
        ("pe-", VarTarget::PadLogical, 0b10),
        ("gap-x-", VarTarget::Gap, 0b01),
        ("gap-y-", VarTarget::Gap, 0b10),
        ("gap-", VarTarget::Gap, 0b11),
        ("min-inline-", VarTarget::MinWidth, 0),
        ("max-inline-", VarTarget::MaxWidth, 0),
        ("min-block-", VarTarget::MinHeight, 0),
        ("max-block-", VarTarget::MaxHeight, 0),
        ("inline-", VarTarget::Width, 0),
        ("block-", VarTarget::Height, 0),
        ("min-w-", VarTarget::MinWidth, 0),
        ("max-w-", VarTarget::MaxWidth, 0),
        ("min-h-", VarTarget::MinHeight, 0),
        ("max-h-", VarTarget::MaxHeight, 0),
        ("w-", VarTarget::Width, 0),
        ("h-", VarTarget::Height, 0),
        ("rounded-tl-", VarTarget::BorderRadius, 0b0001),
        ("rounded-tr-", VarTarget::BorderRadius, 0b0010),
        ("rounded-br-", VarTarget::BorderRadius, 0b0100),
        ("rounded-bl-", VarTarget::BorderRadius, 0b1000),
        ("rounded-ss-", VarTarget::BorderRadiusLogical, 0b0001),
        ("rounded-se-", VarTarget::BorderRadiusLogical, 0b0010),
        ("rounded-ee-", VarTarget::BorderRadiusLogical, 0b0100),
        ("rounded-es-", VarTarget::BorderRadiusLogical, 0b1000),
        ("rounded-t-", VarTarget::BorderRadius, 0b0011),
        ("rounded-r-", VarTarget::BorderRadius, 0b0110),
        ("rounded-b-", VarTarget::BorderRadius, 0b1100),
        ("rounded-l-", VarTarget::BorderRadius, 0b1001),
        ("rounded-s-", VarTarget::BorderRadiusLogical, 0b1001),
        ("rounded-e-", VarTarget::BorderRadiusLogical, 0b0110),
        ("rounded-", VarTarget::BorderRadius, 0b1111),
        ("font-", VarTarget::FontFamily, 0),
        ("leading-", VarTarget::LineHeight, 0),
        ("ease-", VarTarget::TransitionTiming, 0),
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
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn split_named_alpha(rest: &str) -> Option<(&str, Option<f32>)> {
    match split_top_level_slash(rest) {
        Some((l, r)) => Some((l, Some(parse_alpha_modifier_value(r)?))),
        None => Some((rest, None)),
    }
}

fn theme_value_to_fallback_string(val: &ThemeValue) -> String {
    match val {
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
    }
}

fn push_named_var<T: StyleSink + ?Sized>(
    sink: &mut T,
    theme: &crate::theme::IssTheme,
    target: VarTarget,
    mask: u8,
    negate: bool,
    alpha: Option<f32>,
    canonical_var: &str,
) -> bool {
    let fallback = theme
        .get(canonical_var)
        .map(theme_value_to_fallback_string)
        .unwrap_or_default();
    let v = ParsedVar {
        var_name: Some(canonical_var.to_owned()),
        raw_expr: format!("var({canonical_var})"),
        fallback,
        alpha,
        hint: VarTypeHint::None,
    };
    emit_var_target(sink, target, mask, negate, &v)
}

/// Resolves custom Tailwind CSS v4 `@theme` named utilities against tokens registered on `theme`.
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

    if let Some(rest) = pos.strip_prefix("tracking-")
        && is_valid_theme_token_ident(rest) {
            let var = format!("--tracking-{rest}");
            if theme.has_var(&var) {
                return Ok(push_named_var(
                    sink,
                    theme,
                    VarTarget::LetterSpacing,
                    0,
                    neg,
                    None,
                    &var,
                ));
            }
        }
    if neg {
        return Ok(false);
    }

    let simple_theme_prefixes: &[(&str, &str, VarTarget)] = &[
        ("backdrop-blur-", "--blur-", VarTarget::BackdropBlur),
        ("blur-", "--blur-", VarTarget::FilterBlur),
        ("ease-", "--ease-", VarTarget::TransitionTiming),
        ("animate-", "--animate-", VarTarget::Animation),
        ("font-", "--font-", VarTarget::FontFamily),
        ("leading-", "--leading-", VarTarget::LineHeight),
    ];
    for &(tok_p, var_p, target) in simple_theme_prefixes {
        if let Some(rest) = token.strip_prefix(tok_p)
            && is_valid_theme_token_ident(rest) {
                let var = format!("{var_p}{rest}");
                if theme.has_var(&var) {
                    return Ok(push_named_var(sink, theme, target, 0, false, None, &var));
                }
            }
    }

    if let Some((target, mask, rest)) = match_length_or_font_prefix(token)
        && matches!(
            target,
            VarTarget::BorderRadius | VarTarget::BorderRadiusLogical
        ) && is_valid_theme_token_ident(rest)
        {
            let var = format!("--radius-{rest}");
            if theme.has_var(&var) {
                return Ok(push_named_var(sink, theme, target, mask, false, None, &var));
            }
        }

    if let Some(rest) = token.strip_prefix("inset-shadow-")
        && let Some((name, alpha)) = split_named_alpha(rest)
            && is_valid_theme_token_ident(name) {
                if alpha.is_none() {
                    let svar = format!("--inset-shadow-{name}");
                    if theme.has_var(&svar) {
                        return Ok(push_named_var(
                            sink,
                            theme,
                            VarTarget::InsetBoxShadow,
                            0,
                            false,
                            None,
                            &svar,
                        ));
                    }
                }
                let cvar = format!("--color-{name}");
                if theme.has_var(&cvar) {
                    return Ok(push_named_var(
                        sink,
                        theme,
                        VarTarget::InsetShadowColor,
                        0,
                        false,
                        alpha,
                        &cvar,
                    ));
                }
            }

    if let Some(rest) = token.strip_prefix("shadow-")
        && let Some((name, alpha)) = split_named_alpha(rest)
            && is_valid_theme_token_ident(name) {
                if alpha.is_none() {
                    let svar = format!("--shadow-{name}");
                    if theme.has_var(&svar) {
                        return Ok(push_named_var(
                            sink,
                            theme,
                            VarTarget::BoxShadow,
                            0,
                            false,
                            None,
                            &svar,
                        ));
                    }
                }
                let cvar = format!("--color-{name}");
                if theme.has_var(&cvar) {
                    return Ok(push_named_var(
                        sink,
                        theme,
                        VarTarget::ShadowColor,
                        0,
                        false,
                        alpha,
                        &cvar,
                    ));
                }
            }

    if let Some(rest) = token.strip_prefix("text-shadow-")
        && let Some((name, alpha)) = split_named_alpha(rest)
            && is_valid_theme_token_ident(name) {
                let cvar = format!("--color-{name}");
                if theme.has_var(&cvar) {
                    return Ok(push_named_var(
                        sink,
                        theme,
                        VarTarget::TextShadowColor,
                        0,
                        false,
                        alpha,
                        &cvar,
                    ));
                }
            }

    if let Some(rest) = token.strip_prefix("text-")
        && let Some((name, alpha)) = split_named_alpha(rest)
            && is_valid_theme_token_ident(name) {
                let cvar = format!("--color-{name}");
                if theme.has_var(&cvar) {
                    return Ok(push_named_var(
                        sink,
                        theme,
                        VarTarget::TextColor,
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
                            VarTarget::FontSize,
                            0,
                            false,
                            None,
                            &tvar,
                        );
                        let lh_var = format!("--text-{name}--line-height");
                        if ok && theme.has_var(&lh_var) {
                            push_named_var(
                                sink,
                                theme,
                                VarTarget::LineHeight,
                                0,
                                false,
                                None,
                                &lh_var,
                            );
                        }
                        return Ok(ok);
                    }
                }
            }

    if let Some((side_mask, is_logical, is_uniform, rest)) = match_border_prefix(token)
        && let Some((name, alpha)) = split_named_alpha(rest)
            && is_valid_theme_token_ident(name) {
                let cvar = format!("--color-{name}");
                if theme.has_var(&cvar) {
                    let target = if is_uniform {
                        VarTarget::BorderColor
                    } else if is_logical {
                        VarTarget::BorderSideColorLogical
                    } else {
                        VarTarget::BorderSideColor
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

    if let Some((target, rest)) = match_color_prefix(token)
        && let Some((name, alpha)) = split_named_alpha(rest)
            && is_valid_theme_token_ident(name) {
                let cvar = format!("--color-{name}");
                if theme.has_var(&cvar) {
                    return Ok(push_named_var(sink, theme, target, 0, false, alpha, &cvar));
                }
            }

    Ok(false)
}
