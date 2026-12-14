//! Typed CSS AST parsers for canonical `OwnedStyleSpec` emission.
//!
//! Converts CSS strings directly into schema-registered `iss_core::values` and `iss_core::token`
//! ASTs (`LengthExpr`, `CalcOp`, `ColorExpr`, `FilterDecl`, `BgImageDecl`, `MaskImageDecl`,
//! `ClipShapeSpec`, `TransformDecl`, `BoxShadowDecl`, `FontFamilyStackSpec`, `FontFeatureListSpec`,
//! `TransitionTargetSpec`, `AnimationSpec`, `EasingSpec`, `CursorSpec`, `ScrollbarColorsSpec`,
//! `CompositorHint`, `ContentSpec`, `ListStyleTypeSpec`, `TokenExpr`).

use std::sync::Arc;

use crate::color::{parse_arbitrary_color, parse_color_token, IssColor};
use crate::schema::{PropId, PROP_META};
use crate::storage::OwnedStorage;
use crate::style::{
    BgAttachment, BgBlendMode, BgClip, BgCoord, BgOrigin, BgPositionPreset, BgRepeat, BgSize,
    BgSizeDim, BgSizePreset, BorderColorKeyword, CompactShadow, Cursor, DecorationColor,
    FontFamily, GridTemplate, GridTrack, GridTrackBound, IssLength, IssOffset, LetterSpacing,
    LineHeight, ListStyleType, MaskClip, MaskComposite, MaskMode, MaskOrigin, MaskRepeat,
    OutlineColor, ShadowColor, StepPosition, SvgPaint,
};
use crate::theme::{
    parse_theme_color_str, parse_theme_length_px_strict, split_balanced_var_expr,
};
use crate::token::{TokenExpr, TokenRef};
use crate::values::{
    parse_css_clip_path, parse_css_filter_chain, parse_css_paint_image_list, AlphaMod,
    AnimationSpec, BgImageDecl, BgLayerSpec, BoxShadowDecl, BoxShadowItemSpec, CalcOp,
    ClipRadius, ClipRadiusSpec, ClipShape, ClipShapeSpec, ColorExpr, ColorOrAuto, CompositorHint,
    ContainerUnit, CursorSpec, EasingSpec, FilterChainSpec, FilterDecl, FilterOp, FilterOpSpec,
    FontFamilyEntrySpec, FontFamilyStackSpec, FontFeatureListSpec, FontFeatureTag,
    GridTemplateSpec, GridTrackBoundSpec, GridTrackSpec, ImageFormat, ImageSource, LengthExpr,
    LetterSpacingExpr, LineHeightExpr, ListStyleTypeSpec, MaskImageDecl, MaskLayerSpec, OffsetExpr,
    PaintImageSpec, ResolvedLength, ScrollbarColorsSpec, SizeExpr, SvgPaintSpec, TransformDecl,
    TransformOpSpec, TransitionTargetSpec, ViewportUnit,
};

use super::cursor::ParseCursor;
use super::filters::parse_filter_angle_deg;
use super::helpers::parse_signed_css_px;
use super::visual::{parse_arbitrary_shadow, parse_css_color_value};

/// Converts an `IssLength` into a canonical [`SizeExpr<OwnedStorage>`].
pub(crate) fn iss_length_to_size_expr(len: IssLength, vertical: bool) -> SizeExpr<OwnedStorage> {
    match len {
        IssLength::Px(px) => SizeExpr::Length(LengthExpr::Px(px)),
        IssLength::Full => SizeExpr::Length(LengthExpr::Percent(100.0)),
        IssLength::Auto => SizeExpr::Auto,
        IssLength::Fraction(n, d) => {
            let pct = if d == 0 {
                0.0
            } else {
                (f32::from(n) / f32::from(d)) * 100.0
            };
            SizeExpr::Length(LengthExpr::Percent(pct))
        }
        IssLength::Percent(p) => SizeExpr::Length(LengthExpr::Percent(p)),
        IssLength::MinContent => SizeExpr::MinContent,
        IssLength::MaxContent => SizeExpr::MaxContent,
        IssLength::FitContent => SizeExpr::FitContent,
        IssLength::Screen => SizeExpr::Length(LengthExpr::Viewport(
            if vertical {
                ViewportUnit::Vh
            } else {
                ViewportUnit::Vw
            },
            100.0,
        )),
        IssLength::Svw => SizeExpr::Length(LengthExpr::Viewport(ViewportUnit::Svw, 100.0)),
        IssLength::Lvw => SizeExpr::Length(LengthExpr::Viewport(ViewportUnit::Lvw, 100.0)),
        IssLength::Dvw => SizeExpr::Length(LengthExpr::Viewport(ViewportUnit::Dvw, 100.0)),
        IssLength::Svh => SizeExpr::Length(LengthExpr::Viewport(ViewportUnit::Svh, 100.0)),
        IssLength::Lvh => SizeExpr::Length(LengthExpr::Viewport(ViewportUnit::Lvh, 100.0)),
        IssLength::Dvh => SizeExpr::Length(LengthExpr::Viewport(ViewportUnit::Dvh, 100.0)),
        IssLength::Ch(c) => SizeExpr::Ch(c),
        IssLength::CalcLinear(pct_x100, px_x8) => SizeExpr::Length(LengthExpr::Linear {
            pct: f32::from(pct_x100) * 0.01,
            px: f32::from(px_x8) * 0.125,
        }),
    }
}

/// Converts an `IssOffset` into a canonical [`OffsetExpr<OwnedStorage>`].
pub(crate) fn iss_offset_to_offset_expr(off: IssOffset) -> OffsetExpr<OwnedStorage> {
    match off {
        IssOffset::Px(px) => OffsetExpr::Length(LengthExpr::Px(px)),
        IssOffset::Auto => OffsetExpr::Auto,
        IssOffset::Fraction(n, d) => {
            let pct = if d == 0 {
                0.0
            } else {
                (f32::from(n) / f32::from(d)) * 100.0
            };
            OffsetExpr::Length(LengthExpr::Percent(pct))
        }
    }
}

/// Converts a `BgCoord` into a canonical [`LengthExpr<OwnedStorage>`].
pub(crate) fn bg_coord_to_length_expr(c: BgCoord) -> LengthExpr<OwnedStorage> {
    match c {
        BgCoord::Percent(p) => LengthExpr::Percent(p),
        BgCoord::Px(px) => LengthExpr::Px(px),
    }
}

/// Converts a `BgPositionPreset` into a canonical `(LengthExpr, LengthExpr)` pair.
pub(crate) fn bg_pos_preset_to_lengths(
    p: BgPositionPreset,
) -> (LengthExpr<OwnedStorage>, LengthExpr<OwnedStorage>) {
    let (x, y) = p.to_coords();
    (bg_coord_to_length_expr(x), bg_coord_to_length_expr(y))
}

/// Converts a `BgSizePreset` into a canonical [`BgSize`].
pub(crate) fn bg_size_preset_to_bg_size(p: BgSizePreset) -> BgSize {
    match p {
        BgSizePreset::Auto => BgSize::Auto,
        BgSizePreset::Cover => BgSize::Cover,
        BgSizePreset::Contain => BgSize::Contain,
    }
}

/// Converts a `GridTrackBound` into a canonical [`GridTrackBoundSpec<OwnedStorage>`].
pub(crate) fn grid_track_bound_to_spec(b: GridTrackBound) -> GridTrackBoundSpec<OwnedStorage> {
    match b {
        GridTrackBound::Auto => GridTrackBoundSpec::Auto,
        GridTrackBound::MinContent => GridTrackBoundSpec::MinContent,
        GridTrackBound::MaxContent => GridTrackBoundSpec::MaxContent,
        GridTrackBound::Px(px) => GridTrackBoundSpec::Length(LengthExpr::Px(px)),
        GridTrackBound::Percent(p) => GridTrackBoundSpec::Length(LengthExpr::Percent(p)),
        GridTrackBound::Fr(f) => GridTrackBoundSpec::Fr(f),
    }
}

/// Converts a `GridTrack` into a canonical [`GridTrackSpec<OwnedStorage>`].
pub(crate) fn grid_track_to_spec(t: GridTrack) -> GridTrackSpec<OwnedStorage> {
    match t {
        GridTrack::Auto => GridTrackSpec::Auto,
        GridTrack::MinContent => GridTrackSpec::MinContent,
        GridTrack::MaxContent => GridTrackSpec::MaxContent,
        GridTrack::Px(px) => GridTrackSpec::Length(LengthExpr::Px(px)),
        GridTrack::Percent(p) => GridTrackSpec::Length(LengthExpr::Percent(p)),
        GridTrack::Fr(f) => GridTrackSpec::Fr(f),
        GridTrack::MinMax(min_b, max_b) => GridTrackSpec::MinMax {
            min: grid_track_bound_to_spec(min_b),
            max: grid_track_bound_to_spec(max_b),
        },
    }
}

/// Converts a `GridTemplate` into a canonical [`GridTemplateSpec<OwnedStorage>`].
pub(crate) fn grid_template_to_spec(tpl: GridTemplate) -> GridTemplateSpec<OwnedStorage> {
    match tpl {
        GridTemplate::None => GridTemplateSpec::None,
        GridTemplate::Subgrid => GridTemplateSpec::Subgrid,
        GridTemplate::RepeatEqual(n) => GridTemplateSpec::RepeatEqual(u16::from(n)),
        GridTemplate::Tracks { tracks, len } => {
            let mut out = Vec::with_capacity(len as usize);
            for &tr in tracks.iter().take(len as usize) {
                out.push(grid_track_to_spec(tr.to_track()));
            }
            GridTemplateSpec::Tracks(Arc::from(out))
        }
    }
}

/// Converts a `CompactShadow` into a canonical [`BoxShadowItemSpec<OwnedStorage>`].
pub(crate) fn compact_shadow_to_spec(s: CompactShadow, inset: bool) -> BoxShadowItemSpec<OwnedStorage> {
    BoxShadowItemSpec {
        inset,
        offset_x: LengthExpr::Px(s.dx()),
        offset_y: LengthExpr::Px(s.dy()),
        blur: LengthExpr::Px(s.blur()),
        spread: LengthExpr::Px(s.spread()),
        color: ColorExpr::Solid(s.color),
    }
}

/// Converts a `LineHeight` into a canonical [`LineHeightExpr<OwnedStorage>`].
pub(crate) fn line_height_to_expr(lh: LineHeight) -> LineHeightExpr<OwnedStorage> {
    match lh {
        LineHeight::Relative(r) => LineHeightExpr::Relative(r),
        LineHeight::Absolute(px) => LineHeightExpr::Length(LengthExpr::Px(px)),
    }
}

/// Converts a `LetterSpacing` into a canonical [`LetterSpacingExpr<OwnedStorage>`].
pub(crate) fn letter_spacing_to_expr(ls: LetterSpacing) -> LetterSpacingExpr<OwnedStorage> {
    match ls {
        LetterSpacing::Em(v) => LetterSpacingExpr::Length(LengthExpr::Em(v)),
        LetterSpacing::Px(px) => LetterSpacingExpr::Length(LengthExpr::Px(px)),
    }
}

/// Converts a `FontFamily` preset into a canonical [`FontFamilyStackSpec<OwnedStorage>`].
pub(crate) fn font_family_to_spec(ff: FontFamily) -> FontFamilyStackSpec<OwnedStorage> {
    let entry = match ff {
        FontFamily::Sans => FontFamilyEntrySpec::Sans,
        FontFamily::Serif => FontFamilyEntrySpec::Serif,
        FontFamily::Mono => FontFamilyEntrySpec::Mono,
    };
    FontFamilyStackSpec(Arc::from([entry]))
}

/// Converts a `ShadowColor` into a canonical [`ColorExpr<OwnedStorage>`].
pub(crate) fn shadow_color_to_expr(c: ShadowColor) -> Option<ColorExpr<OwnedStorage>> {
    match c {
        ShadowColor::Initial => None,
        ShadowColor::Inherit => Some(ColorExpr::Inherit),
        ShadowColor::Current => Some(ColorExpr::CurrentColor { alpha: None }),
        ShadowColor::Color(col) => Some(ColorExpr::Solid(col)),
    }
}

/// Converts an `OutlineColor` into a canonical [`ColorExpr<OwnedStorage>`].
pub(crate) fn outline_color_to_expr(c: OutlineColor) -> ColorExpr<OwnedStorage> {
    match c {
        OutlineColor::Inherit => ColorExpr::Inherit,
        OutlineColor::Current => ColorExpr::CurrentColor { alpha: None },
        OutlineColor::Color(col) => ColorExpr::Solid(col),
    }
}

/// Converts a `DecorationColor` into a canonical [`ColorExpr<OwnedStorage>`].
pub(crate) fn decoration_color_to_expr(c: DecorationColor) -> ColorExpr<OwnedStorage> {
    match c {
        DecorationColor::Inherit => ColorExpr::Inherit,
        DecorationColor::Current => ColorExpr::CurrentColor { alpha: None },
        DecorationColor::Color(col) => ColorExpr::Solid(col),
    }
}

/// Converts a `BorderColorKeyword` into a canonical [`ColorExpr<OwnedStorage>`].
pub(crate) fn border_color_kw_to_expr(kw: BorderColorKeyword) -> ColorExpr<OwnedStorage> {
    match kw {
        BorderColorKeyword::Inherit => ColorExpr::Inherit,
        BorderColorKeyword::Current => ColorExpr::CurrentColor { alpha: None },
    }
}

/// Converts an `SvgPaint` into a canonical [`SvgPaintSpec<OwnedStorage>`].
pub(crate) fn svg_paint_to_spec(p: SvgPaint) -> SvgPaintSpec<OwnedStorage> {
    match p {
        SvgPaint::None => SvgPaintSpec::None,
        SvgPaint::Inherit => SvgPaintSpec::Inherit,
        SvgPaint::Current => SvgPaintSpec::Current,
        SvgPaint::Color(c) => SvgPaintSpec::Color(ColorExpr::Solid(c)),
    }
}

/// Converts a `ListStyleType` preset into a canonical [`ListStyleTypeSpec<OwnedStorage>`].
pub(crate) fn list_style_type_to_spec(lst: ListStyleType) -> ListStyleTypeSpec<OwnedStorage> {
    match lst {
        ListStyleType::None => ListStyleTypeSpec::None,
        ListStyleType::Disc => ListStyleTypeSpec::Disc,
        ListStyleType::Decimal => ListStyleTypeSpec::Decimal,
        ListStyleType::Custom => ListStyleTypeSpec::Disc,
    }
}

// ============================================================================
// Flat RPN `calc()` / `min()` / `max()` / `clamp()` + `var(--x)` Length Parser
// ============================================================================

/// Parses any CSS length literal, `var(--x, fallback)`, or nested `calc()`/`min()`/`max()`/`clamp()`
/// expression into a typed [`LengthExpr<OwnedStorage>`].
pub(crate) fn parse_css_length_expr(raw: &str) -> Option<LengthExpr<OwnedStorage>> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    if s == "0" {
        return Some(LengthExpr::Px(0.0));
    }

    // Direct `var(--name)` or `var(--name, fallback)`
    if let Some((var_name, fb_opt)) = split_balanced_var_expr(s) {
        if is_valid_token_name(var_name) {
            let fallback_px = fb_opt.and_then(|fb| {
                let t = fb.trim();
                parse_theme_length_px_strict(t).or_else(|| parse_signed_css_px(t))
            });
            return Some(LengthExpr::Token {
                token: TokenRef::from_owned_name(var_name),
                fallback_px,
            });
        }
    }

    // Math function expression: `calc(...)`, `min(...)`, `max(...)`, `clamp(...)`
    let lower_head = s.get(..6).unwrap_or(s);
    if lower_head.len() >= 4
        && (lower_head[..4].eq_ignore_ascii_case("min(")
            || lower_head[..4].eq_ignore_ascii_case("max(")
            || s.len() >= 5 && s[..5].eq_ignore_ascii_case("calc(")
            || s.len() >= 6 && s[..6].eq_ignore_ascii_case("clamp("))
    {
        return parse_calc_to_length_expr(s);
    }

    parse_simple_length_atom(s)
}

fn is_valid_token_name(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("--") else {
        return false;
    };
    !rest.is_empty()
        && rest
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn parse_simple_length_atom(s: &str) -> Option<LengthExpr<OwnedStorage>> {
    let s = s.trim();
    if s == "0" {
        return Some(LengthExpr::Px(0.0));
    }
    let unit_suffixes: &[(&str, fn(f32) -> LengthExpr<OwnedStorage>)] = &[
        ("cqmin", |v| LengthExpr::Container(ContainerUnit::Cqmin, v)),
        ("cqmax", |v| LengthExpr::Container(ContainerUnit::Cqmax, v)),
        ("vmin", |v| LengthExpr::Viewport(ViewportUnit::Vmin, v)),
        ("vmax", |v| LengthExpr::Viewport(ViewportUnit::Vmax, v)),
        ("rem", LengthExpr::Rem),
        ("dvw", |v| LengthExpr::Viewport(ViewportUnit::Dvw, v)),
        ("dvh", |v| LengthExpr::Viewport(ViewportUnit::Dvh, v)),
        ("svw", |v| LengthExpr::Viewport(ViewportUnit::Svw, v)),
        ("svh", |v| LengthExpr::Viewport(ViewportUnit::Svh, v)),
        ("lvw", |v| LengthExpr::Viewport(ViewportUnit::Lvw, v)),
        ("lvh", |v| LengthExpr::Viewport(ViewportUnit::Lvh, v)),
        ("cqw", |v| LengthExpr::Container(ContainerUnit::Cqw, v)),
        ("cqh", |v| LengthExpr::Container(ContainerUnit::Cqh, v)),
        ("cqi", |v| LengthExpr::Container(ContainerUnit::Cqi, v)),
        ("cqb", |v| LengthExpr::Container(ContainerUnit::Cqb, v)),
        ("px", LengthExpr::Px),
        ("em", LengthExpr::Em),
        ("lh", LengthExpr::Lh),
        ("vw", |v| LengthExpr::Viewport(ViewportUnit::Vw, v)),
        ("vh", |v| LengthExpr::Viewport(ViewportUnit::Vh, v)),
        ("%", LengthExpr::Percent),
    ];
    for &(suf, ctor) in unit_suffixes {
        if let Some(num) = s.strip_suffix(suf) {
            let v: f32 = num.trim().parse().ok()?;
            return v.is_finite().then(|| ctor(v));
        }
    }
    None
}

/// Parses CSS `calc(...)`, `min(...)`, `max(...)`, `clamp(...)` with nested `var(--x)` into
/// a flat RPN [`LengthExpr::Calc`] tape.
pub(crate) fn parse_calc_to_length_expr(raw: &str) -> Option<LengthExpr<OwnedStorage>> {
    let mut cur = ParseCursor::new(raw.trim());
    let mut ops: Vec<CalcOp<OwnedStorage>> = Vec::new();
    parse_rpn_add_sub(&mut cur, &mut ops)?;
    cur.skip_ws();
    if !cur.is_eof() || ops.is_empty() {
        return None;
    }
    if ops.len() == 1 {
        return match &ops[0] {
            CalcOp::Px(v) => Some(LengthExpr::Px(*v)),
            CalcOp::Rem(v) => Some(LengthExpr::Rem(*v)),
            CalcOp::Em(v) => Some(LengthExpr::Em(*v)),
            CalcOp::Lh(v) => Some(LengthExpr::Lh(*v)),
            CalcOp::Percent(v) => Some(LengthExpr::Percent(*v)),
            CalcOp::Viewport(u, v) => Some(LengthExpr::Viewport(*u, *v)),
            CalcOp::Container(u, v) => Some(LengthExpr::Container(*u, *v)),
            CalcOp::Token(t) => Some(LengthExpr::Token {
                token: t.clone(),
                fallback_px: None,
            }),
            _ => Some(LengthExpr::Calc(Arc::from(ops))),
        };
    }
    Some(LengthExpr::Calc(Arc::from(ops)))
}

fn parse_rpn_add_sub(cur: &mut ParseCursor<'_>, ops: &mut Vec<CalcOp<OwnedStorage>>) -> Option<()> {
    cur.with_depth(|cur| {
        parse_rpn_mul_div(cur, ops)?;
        loop {
            cur.skip_ws();
            let Some(ch) = cur.peek() else {
                break;
            };
            if ch != b'+' && ch != b'-' {
                break;
            }
            cur.bump()?;
            parse_rpn_mul_div(cur, ops)?;
            ops.push(if ch == b'+' {
                CalcOp::Add
            } else {
                CalcOp::Sub
            });
        }
        Some(())
    })
}

fn parse_rpn_mul_div(cur: &mut ParseCursor<'_>, ops: &mut Vec<CalcOp<OwnedStorage>>) -> Option<()> {
    cur.with_depth(|cur| {
        let lhs_start = ops.len();
        parse_rpn_unary(cur, ops)?;
        loop {
            cur.skip_ws();
            let Some(ch) = cur.peek() else {
                break;
            };
            if ch != b'*' && ch != b'/' {
                break;
            }
            cur.bump()?;
            cur.skip_ws();
            let mut rhs_ops = Vec::new();
            parse_rpn_unary(cur, &mut rhs_ops)?;
            if rhs_ops.len() == 1 {
                if let CalcOp::Px(k) = rhs_ops[0] {
                    if ch == b'/' {
                        if k.abs() < 1e-12 {
                            return None;
                        }
                        ops.push(CalcOp::Div(k));
                    } else {
                        ops.push(CalcOp::Mul(k));
                    }
                    continue;
                }
            }
            // Support `scalar * dim` by flipping when LHS was a single scalar.
            if ch == b'*' && ops.len() - lhs_start == 1 {
                if let CalcOp::Px(k) = ops[lhs_start] {
                    ops.truncate(lhs_start);
                    ops.extend(rhs_ops);
                    ops.push(CalcOp::Mul(k));
                    continue;
                }
            }
            // Dynamic binary multiply/divide (e.g. `var(--rsvp-i) * (100% + 2px)`).
            ops.extend(rhs_ops);
            ops.push(if ch == b'*' {
                CalcOp::MulBinary
            } else {
                CalcOp::DivBinary
            });
        }
        Some(())
    })
}

fn parse_rpn_unary(cur: &mut ParseCursor<'_>, ops: &mut Vec<CalcOp<OwnedStorage>>) -> Option<()> {
    cur.with_depth(|cur| {
        cur.skip_ws();
        let next = cur.peek()?;
        if next == b'+' {
            cur.bump()?;
            return parse_rpn_unary(cur, ops);
        }
        if next == b'-' {
            cur.bump()?;
            parse_rpn_unary(cur, ops)?;
            ops.push(CalcOp::Mul(-1.0));
            return Some(());
        }
        if next == b'(' {
            cur.bump()?;
            parse_rpn_add_sub(cur, ops)?;
            cur.skip_ws();
            if !cur.eat(b')') {
                return None;
            }
            return Some(());
        }
        // Check for function call: `calc(`, `min(`, `max(`, `clamp(`, `var(`
        let rem = cur.rest();
        if rem.as_bytes()[0].is_ascii_alphabetic() {
            let ident = cur.take_while(|b| b.is_ascii_alphanumeric() || b == b'-')?;
            cur.skip_ws();
            if !cur.eat(b'(') {
                return None;
            }
            if ident.eq_ignore_ascii_case("calc") {
                parse_rpn_add_sub(cur, ops)?;
                cur.skip_ws();
                return cur.eat(b')').then_some(());
            }
            if ident.eq_ignore_ascii_case("min") || ident.eq_ignore_ascii_case("max") {
                let is_min = ident.eq_ignore_ascii_case("min");
                parse_rpn_add_sub(cur, ops)?;
                let mut arg_count = 1usize;
                loop {
                    cur.skip_ws();
                    if cur.eat(b',') {
                        parse_rpn_add_sub(cur, ops)?;
                        arg_count += 1;
                        ops.push(if is_min { CalcOp::Min } else { CalcOp::Max });
                    } else {
                        break;
                    }
                }
                cur.skip_ws();
                return (arg_count >= 1 && cur.eat(b')')).then_some(());
            }
            if ident.eq_ignore_ascii_case("clamp") {
                parse_rpn_add_sub(cur, ops)?;
                cur.skip_ws();
                if !cur.eat(b',') {
                    return None;
                }
                parse_rpn_add_sub(cur, ops)?;
                cur.skip_ws();
                if !cur.eat(b',') {
                    return None;
                }
                parse_rpn_add_sub(cur, ops)?;
                cur.skip_ws();
                if !cur.eat(b')') {
                    return None;
                }
                ops.push(CalcOp::Clamp);
                return Some(());
            }
            if ident.eq_ignore_ascii_case("var") {
                cur.skip_ws();
                let var_name = cur.take_while(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')?;
                if !is_valid_token_name(var_name) {
                    return None;
                }
                ops.push(CalcOp::Token(TokenRef::from_owned_name(var_name)));
                cur.skip_ws();
                if cur.eat(b',') {
                    parse_rpn_add_sub(cur, ops)?;
                    ops.push(CalcOp::Fallback);
                    cur.skip_ws();
                }
                return cur.eat(b')').then_some(());
            }
            return None;
        }

        // Numeric literal + optional unit suffix
        let mut has_digit = false;
        let num_str = cur.take_while(|b| {
            if b.is_ascii_digit() {
                has_digit = true;
                true
            } else {
                b == b'.'
            }
        })?;
        if !has_digit {
            return None;
        }
        let n: f32 = num_str.parse().ok()?;
        if !n.is_finite() {
            return None;
        }
        let suffix = cur.take_while(|b| b.is_ascii_alphabetic() || b == b'%')?;
        let op = match suffix {
            "" | "px" => CalcOp::Px(n),
            "rem" => CalcOp::Rem(n),
            "em" => CalcOp::Em(n),
            "lh" => CalcOp::Lh(n),
            "%" => CalcOp::Percent(n),
            "vw" => CalcOp::Viewport(ViewportUnit::Vw, n),
            "vh" => CalcOp::Viewport(ViewportUnit::Vh, n),
            "vmin" => CalcOp::Viewport(ViewportUnit::Vmin, n),
            "vmax" => CalcOp::Viewport(ViewportUnit::Vmax, n),
            "dvw" => CalcOp::Viewport(ViewportUnit::Dvw, n),
            "dvh" => CalcOp::Viewport(ViewportUnit::Dvh, n),
            "svw" => CalcOp::Viewport(ViewportUnit::Svw, n),
            "svh" => CalcOp::Viewport(ViewportUnit::Svh, n),
            "lvw" => CalcOp::Viewport(ViewportUnit::Lvw, n),
            "lvh" => CalcOp::Viewport(ViewportUnit::Lvh, n),
            "cqw" => CalcOp::Container(ContainerUnit::Cqw, n),
            "cqh" => CalcOp::Container(ContainerUnit::Cqh, n),
            "cqi" => CalcOp::Container(ContainerUnit::Cqi, n),
            "cqb" => CalcOp::Container(ContainerUnit::Cqb, n),
            "cqmin" => CalcOp::Container(ContainerUnit::Cqmin, n),
            "cqmax" => CalcOp::Container(ContainerUnit::Cqmax, n),
            _ => return None,
        };
        ops.push(op);
        Some(())
    })
}

// ============================================================================
// Typed ColorExpr, TokenExpr, and Custom Property Value Parsers
// ============================================================================

/// Parses a CSS color value or `var(--name, fallback)` into a typed [`ColorExpr<OwnedStorage>`].
pub(crate) fn parse_css_color_expr(raw: &str, alpha: Option<f32>) -> Option<ColorExpr<OwnedStorage>> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let alpha_mod = alpha.map(AlphaMod::Fixed);
    if s.eq_ignore_ascii_case("inherit") {
        return Some(ColorExpr::Inherit);
    }
    if s.eq_ignore_ascii_case("currentcolor") || s == "current" {
        return Some(ColorExpr::CurrentColor { alpha: alpha_mod });
    }
    if s.eq_ignore_ascii_case("transparent") {
        return Some(ColorExpr::Solid(IssColor::TRANSPARENT));
    }
    if let Some((var_name, fb_opt)) = split_balanced_var_expr(s) {
        if is_valid_token_name(var_name) {
            let fallback = fb_opt.and_then(|fb| {
                let t = fb.trim();
                parse_theme_color_str(t)
                    .or_else(|| parse_css_color_value(t))
                    .or_else(|| parse_color_token(t))
            });
            return Some(ColorExpr::Token {
                token: TokenRef::from_owned_name(var_name),
                alpha: alpha_mod,
                fallback,
            });
        }
    }
    let col = parse_theme_color_str(s)
        .or_else(|| parse_css_color_value(s))
        .or_else(|| parse_color_token(s))
        .or_else(|| parse_arbitrary_color(s))?;
    let col = match alpha {
        Some(a) => col.with_opacity(a),
        None => col,
    };
    Some(ColorExpr::Solid(col))
}

/// Parses a `[--var:val]` value into a typed [`TokenExpr<OwnedStorage>`] (zero string round-trip).
pub(crate) fn parse_token_expr(raw: &str) -> TokenExpr<OwnedStorage> {
    let s = raw.trim();
    // 1. Alias chain: `var(--a)` or `var(--a, var(--b))`
    if let Some((first_var, fb_opt)) = split_balanced_var_expr(s) {
        if is_valid_token_name(first_var) {
            let mut chain = vec![TokenRef::from_owned_name(first_var)];
            let mut cur_fb = fb_opt;
            let mut leaf_fallback: Option<&str> = None;
            while let Some(fb) = cur_fb {
                let t = fb.trim();
                if let Some((next_var, next_fb)) = split_balanced_var_expr(t) {
                    if is_valid_token_name(next_var) {
                        chain.push(TokenRef::from_owned_name(next_var));
                        cur_fb = next_fb;
                        continue;
                    }
                }
                leaf_fallback = Some(t);
                break;
            }
            if let Some(lf) = leaf_fallback {
                if let Some(c) = parse_theme_color_str(lf)
                    .or_else(|| parse_css_color_value(lf))
                    .or_else(|| parse_color_token(lf))
                {
                    return TokenExpr::Color(ColorExpr::Token {
                        token: TokenRef::from_owned_name(first_var),
                        alpha: None,
                        fallback: Some(c),
                    });
                }
                if let Some(px) = parse_theme_length_px_strict(lf).or_else(|| parse_signed_css_px(lf))
                {
                    return TokenExpr::Length(LengthExpr::Token {
                        token: TokenRef::from_owned_name(first_var),
                        fallback_px: Some(px),
                    });
                }
            }
            return TokenExpr::Alias {
                chain: Arc::from(chain),
            };
        }
    }
    // 2. Color
    if let Some(c) = parse_theme_color_str(s).or_else(|| parse_css_color_value(s)) {
        return TokenExpr::Color(ColorExpr::Solid(c));
    }
    // 3. Length or calc()
    if let Some(len) = parse_css_length_expr(s) {
        return TokenExpr::Length(len);
    }
    // 4. Plain number
    if let Ok(n) = s.parse::<f32>() {
        if n.is_finite() {
            return TokenExpr::Number(n);
        }
    }
    // 5. Easing
    if let Some(e) = parse_easing_spec(s) {
        return TokenExpr::Easing(e);
    }
    // 6. Paint image (gradient / url)
    if let Some(mut imgs) = parse_css_paint_image_list(s) {
        if let Some(first) = imgs.drain(..).next() {
            return TokenExpr::Image(first);
        }
    }
    // 7. Filter chain
    if let Some(chain) = parse_css_filter_chain(s, false) {
        if !chain.is_empty() {
            return TokenExpr::Filter(FilterDecl::Explicit(FilterChainSpec::Concrete(Arc::from(
                chain.as_slice(),
            ))));
        }
    }
    // 8. Box shadow
    if let Some(sh) = parse_box_shadow_list(s) {
        return TokenExpr::Shadow(sh);
    }
    // 9. Font family stack fallback
    TokenExpr::FontStack(parse_font_family_stack(s).0)
}

// ============================================================================
// Typed Parsers for Structured CSS Value Properties
// ============================================================================

/// Parses CSS `filter` or `backdrop-filter` string into [`FilterDecl<OwnedStorage>`],
/// preserving concrete chains or typed `var(--*)` / `calc()` expressions in authored order.
pub(crate) fn parse_filter_decl_str(raw: &str, is_backdrop: bool) -> Option<FilterDecl<OwnedStorage>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.eq_ignore_ascii_case("none") {
        return Some(FilterDecl::Explicit(FilterChainSpec::Concrete(Arc::from(
            [] as [FilterOp; 0],
        ))));
    }
    if let Some(chain) = parse_css_filter_chain(trimmed, is_backdrop) {
        return Some(FilterDecl::Explicit(FilterChainSpec::Concrete(Arc::from(
            chain.as_slice(),
        ))));
    }
    let expr_ops = parse_filter_expr_chain(trimmed, is_backdrop)?;
    Some(FilterDecl::Explicit(FilterChainSpec::Expr(Arc::from(
        expr_ops,
    ))))
}

fn parse_filter_expr_chain(
    trimmed: &str,
    is_backdrop: bool,
) -> Option<Vec<FilterOpSpec<OwnedStorage>>> {
    let mut ops = Vec::new();
    let bytes = trimmed.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'_') {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let name_start = i;
        while i < bytes.len() && bytes[i] != b'(' {
            if bytes[i].is_ascii_whitespace() {
                return None;
            }
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'(' {
            return None;
        }
        let name = trimmed[name_start..i].trim().to_ascii_lowercase();
        i += 1;
        let arg_start = i;
        let mut depth = 1i32;
        while i < bytes.len() && depth > 0 {
            match bytes[i] {
                b'(' => depth += 1,
                b')' => depth -= 1,
                _ => {}
            }
            i += 1;
        }
        if depth != 0 {
            return None;
        }
        let arg = trimmed[arg_start..i - 1].trim();
        let parse_factor = |a: &str, default_empty: f32| -> Option<f32> {
            let s = a.trim();
            if s.is_empty() {
                return Some(default_empty);
            }
            if let Some(pct) = s.strip_suffix('%') {
                let v: f32 = pct.trim().parse().ok()?;
                v.is_finite().then_some(v / 100.0)
            } else {
                let v: f32 = s.parse().ok()?;
                v.is_finite().then_some(v)
            }
        };
        match name.as_str() {
            "blur" => {
                let len = if arg.is_empty() {
                    LengthExpr::Px(0.0)
                } else {
                    parse_css_length_expr(arg)?
                };
                ops.push(FilterOpSpec::Blur(len));
            }
            "brightness" => ops.push(FilterOpSpec::Brightness(parse_factor(arg, 1.0)?.max(0.0))),
            "contrast" => ops.push(FilterOpSpec::Contrast(parse_factor(arg, 1.0)?.max(0.0))),
            "grayscale" => ops.push(FilterOpSpec::Grayscale(
                parse_factor(arg, 1.0)?.clamp(0.0, 1.0),
            )),
            "hue-rotate" => {
                let deg = super::filters::parse_filter_angle_deg(arg)?;
                ops.push(FilterOpSpec::HueRotateDeg(deg));
            }
            "invert" => ops.push(FilterOpSpec::Invert(
                parse_factor(arg, 1.0)?.clamp(0.0, 1.0),
            )),
            "opacity" => ops.push(FilterOpSpec::Opacity(
                parse_factor(arg, 1.0)?.clamp(0.0, 1.0),
            )),
            "saturate" => ops.push(FilterOpSpec::Saturate(parse_factor(arg, 1.0)?.max(0.0))),
            "sepia" => ops.push(FilterOpSpec::Sepia(parse_factor(arg, 1.0)?.clamp(0.0, 1.0))),
            "drop-shadow" => {
                if is_backdrop {
                    return None;
                }
                let item = parse_shadow_item_with_vars(arg)?;
                if item.inset {
                    return None;
                }
                ops.push(FilterOpSpec::DropShadow {
                    offset_x: item.offset_x,
                    offset_y: item.offset_y,
                    blur_sigma: item.blur,
                    color: item.color,
                });
            }
            _ => return None,
        }
    }
    if ops.is_empty() {
        None
    } else {
        Some(ops)
    }
}

/// Parses CSS `background-image` list into [`BgImageDecl<OwnedStorage>`].
pub(crate) fn parse_bg_image_decl_str(raw: &str) -> Option<BgImageDecl<OwnedStorage>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.eq_ignore_ascii_case("none") {
        return Some(BgImageDecl::None);
    }
    let imgs = parse_css_paint_image_list(trimmed)?;
    let layers: Vec<BgLayerSpec<OwnedStorage>> = imgs
        .into_iter()
        .map(|source| BgLayerSpec {
            source,
            size: BgSize::Auto,
            position: (LengthExpr::Percent(0.0), LengthExpr::Percent(0.0)),
            repeat: BgRepeat::Repeat,
            origin: BgOrigin::Padding,
            clip: BgClip::Border,
            attachment: BgAttachment::Scroll,
            blend: BgBlendMode::Normal,
        })
        .collect();
    Some(BgImageDecl::Explicit(Arc::from(layers)))
}

/// Parses CSS `mask-image` list into [`MaskImageDecl<OwnedStorage>`].
pub(crate) fn parse_mask_image_decl_str(raw: &str) -> Option<MaskImageDecl<OwnedStorage>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.eq_ignore_ascii_case("none") {
        return Some(MaskImageDecl::None);
    }
    let imgs = parse_css_paint_image_list(trimmed)?;
    let layers: Vec<MaskLayerSpec<OwnedStorage>> = imgs
        .into_iter()
        .map(|source| MaskLayerSpec {
            source,
            mode: MaskMode::MatchSource,
            composite: MaskComposite::Add,
            size: BgSize::Auto,
            position: (LengthExpr::Percent(0.0), LengthExpr::Percent(0.0)),
            repeat: MaskRepeat::Repeat,
            origin: MaskOrigin::Border,
            clip: MaskClip::Border,
        })
        .collect();
    Some(MaskImageDecl::Explicit(Arc::from(layers)))
}

fn resolved_length_to_expr(rl: &ResolvedLength) -> LengthExpr<OwnedStorage> {
    match rl {
        ResolvedLength::Px(v) => LengthExpr::Px(*v),
        ResolvedLength::Percent(p) => LengthExpr::Percent(*p),
        ResolvedLength::Linear { pct, px } => LengthExpr::Linear { pct: *pct, px: *px },
        ResolvedLength::Calc(_) => LengthExpr::Px(rl.resolve_px(0.0)),
    }
}

fn clip_radius_to_spec(r: &ClipRadius) -> ClipRadiusSpec<OwnedStorage> {
    match r {
        ClipRadius::Length(l) => ClipRadiusSpec::Length(resolved_length_to_expr(l)),
        ClipRadius::ClosestSide => ClipRadiusSpec::ClosestSide,
        ClipRadius::FarthestSide => ClipRadiusSpec::FarthestSide,
    }
}

/// Parses CSS `clip-path` value into [`ClipShapeSpec<OwnedStorage>`].
pub(crate) fn parse_clip_shape_spec(raw: &str) -> Option<ClipShapeSpec<OwnedStorage>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let shape = parse_css_clip_path(trimmed)?;
    Some(match shape {
        ClipShape::None => ClipShapeSpec::None,
        ClipShape::Inset {
            top,
            right,
            bottom,
            left,
            radius,
            ref_box,
        } => ClipShapeSpec::Inset {
            top: resolved_length_to_expr(&top),
            right: resolved_length_to_expr(&right),
            bottom: resolved_length_to_expr(&bottom),
            left: resolved_length_to_expr(&left),
            radius: [
                resolved_length_to_expr(&radius[0]),
                resolved_length_to_expr(&radius[1]),
                resolved_length_to_expr(&radius[2]),
                resolved_length_to_expr(&radius[3]),
            ],
            ref_box,
        },
        ClipShape::Circle {
            radius,
            center,
            ref_box,
        } => ClipShapeSpec::Circle {
            radius: clip_radius_to_spec(&radius),
            center: (
                resolved_length_to_expr(&center.0),
                resolved_length_to_expr(&center.1),
            ),
            ref_box,
        },
        ClipShape::Ellipse {
            rx,
            ry,
            center,
            ref_box,
        } => ClipShapeSpec::Ellipse {
            rx: clip_radius_to_spec(&rx),
            ry: clip_radius_to_spec(&ry),
            center: (
                resolved_length_to_expr(&center.0),
                resolved_length_to_expr(&center.1),
            ),
            ref_box,
        },
        ClipShape::Polygon {
            fill_rule,
            points,
            ref_box,
        } => {
            let pts: Vec<(LengthExpr<OwnedStorage>, LengthExpr<OwnedStorage>)> = points
                .iter()
                .map(|(x, y)| (resolved_length_to_expr(x), resolved_length_to_expr(y)))
                .collect();
            ClipShapeSpec::Polygon {
                fill_rule,
                points: Arc::from(pts),
                ref_box,
            }
        }
        ClipShape::Path {
            fill_rule,
            verbs,
            ref_box,
        } => ClipShapeSpec::Path {
            fill_rule,
            verbs: Arc::from(verbs.as_slice()),
            ref_box,
        },
    })
}

/// Parses CSS `transform` function list into [`TransformDecl<OwnedStorage>`].
pub(crate) fn parse_transform_decl_str(raw: &str) -> Option<TransformDecl<OwnedStorage>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.eq_ignore_ascii_case("none") {
        return Some(TransformDecl::None);
    }
    let mut ops: Vec<TransformOpSpec<OwnedStorage>> = Vec::new();
    let bytes = trimmed.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let name_start = i;
        while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-') {
            i += 1;
        }
        let fn_name = trimmed[name_start..i].trim();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'(' {
            return None;
        }
        let args_start = i + 1;
        let mut depth = 0i32;
        while i < bytes.len() {
            match bytes[i] {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => {}
            }
            i += 1;
        }
        if depth != 0 {
            return None;
        }
        let args_str = trimmed[args_start..i].trim();
        i += 1; // skip ')'
        let args = split_top_level_commas(args_str);
        match fn_name.to_ascii_lowercase().as_str() {
            "translate" => {
                let x = parse_css_length_expr(args.first()?)?;
                let y = match args.get(1) {
                    Some(s) => parse_css_length_expr(s)?,
                    None => LengthExpr::Px(0.0),
                };
                ops.push(TransformOpSpec::Translate3d(x, y, LengthExpr::Px(0.0)));
            }
            "translatex" => {
                let x = parse_css_length_expr(args.first()?)?;
                ops.push(TransformOpSpec::Translate3d(
                    x,
                    LengthExpr::Px(0.0),
                    LengthExpr::Px(0.0),
                ));
            }
            "translatey" => {
                let y = parse_css_length_expr(args.first()?)?;
                ops.push(TransformOpSpec::Translate3d(
                    LengthExpr::Px(0.0),
                    y,
                    LengthExpr::Px(0.0),
                ));
            }
            "translatez" => {
                let z = parse_css_length_expr(args.first()?)?;
                ops.push(TransformOpSpec::Translate3d(
                    LengthExpr::Px(0.0),
                    LengthExpr::Px(0.0),
                    z,
                ));
            }
            "translate3d" if args.len() == 3 => {
                let x = parse_css_length_expr(args[0])?;
                let y = parse_css_length_expr(args[1])?;
                let z = parse_css_length_expr(args[2])?;
                ops.push(TransformOpSpec::Translate3d(x, y, z));
            }
            "scale" => {
                let sx = parse_scale_num(args.first()?)?;
                let sy = match args.get(1) {
                    Some(s) => parse_scale_num(s)?,
                    None => sx,
                };
                ops.push(TransformOpSpec::Scale3d(sx, sy, 1.0));
            }
            "scalex" => {
                ops.push(TransformOpSpec::Scale3d(parse_scale_num(args.first()?)?, 1.0, 1.0));
            }
            "scaley" => {
                ops.push(TransformOpSpec::Scale3d(1.0, parse_scale_num(args.first()?)?, 1.0));
            }
            "scalez" => {
                ops.push(TransformOpSpec::Scale3d(1.0, 1.0, parse_scale_num(args.first()?)?));
            }
            "scale3d" if args.len() == 3 => {
                ops.push(TransformOpSpec::Scale3d(
                    parse_scale_num(args[0])?,
                    parse_scale_num(args[1])?,
                    parse_scale_num(args[2])?,
                ));
            }
            "rotate" | "rotatez" => {
                let deg = parse_filter_angle_deg(args.first()?)?;
                ops.push(TransformOpSpec::Rotate3d(0.0, 0.0, 1.0, deg));
            }
            "rotatex" => {
                let deg = parse_filter_angle_deg(args.first()?)?;
                ops.push(TransformOpSpec::Rotate3d(1.0, 0.0, 0.0, deg));
            }
            "rotatey" => {
                let deg = parse_filter_angle_deg(args.first()?)?;
                ops.push(TransformOpSpec::Rotate3d(0.0, 1.0, 0.0, deg));
            }
            "rotate3d" if args.len() == 4 => {
                let x: f32 = args[0].trim().parse().ok()?;
                let y: f32 = args[1].trim().parse().ok()?;
                let z: f32 = args[2].trim().parse().ok()?;
                let deg = parse_filter_angle_deg(args[3])?;
                ops.push(TransformOpSpec::Rotate3d(x, y, z, deg));
            }
            "skew" => {
                let ax = parse_filter_angle_deg(args.first()?)?;
                let ay = match args.get(1) {
                    Some(s) => parse_filter_angle_deg(s)?,
                    None => 0.0,
                };
                ops.push(TransformOpSpec::Skew(ax, ay));
            }
            "skewx" => {
                ops.push(TransformOpSpec::Skew(parse_filter_angle_deg(args.first()?)?, 0.0));
            }
            "skewy" => {
                ops.push(TransformOpSpec::Skew(0.0, parse_filter_angle_deg(args.first()?)?));
            }
            "perspective" => {
                let l = parse_css_length_expr(args.first()?)?;
                ops.push(TransformOpSpec::Perspective(l));
            }
            "matrix" if args.len() == 6 => {
                let a: f32 = args[0].trim().parse().ok()?;
                let b: f32 = args[1].trim().parse().ok()?;
                let c: f32 = args[2].trim().parse().ok()?;
                let d: f32 = args[3].trim().parse().ok()?;
                let tx: f32 = args[4].trim().parse().ok()?;
                let ty: f32 = args[5].trim().parse().ok()?;
                ops.push(TransformOpSpec::Matrix3d([
                    a, b, 0.0, 0.0, c, d, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, tx, ty, 0.0, 1.0,
                ]));
            }
            "matrix3d" if args.len() == 16 => {
                let mut m = [0.0f32; 16];
                for (slot, a) in m.iter_mut().zip(args.iter()) {
                    *slot = a.trim().parse().ok()?;
                }
                ops.push(TransformOpSpec::Matrix3d(m));
            }
            _ => return None,
        }
    }
    if ops.is_empty() {
        return None;
    }
    Some(TransformDecl::Explicit(Arc::from(ops)))
}

fn parse_scale_num(s: &str) -> Option<f32> {
    let t = s.trim();
    let v = if let Some(p) = t.strip_suffix('%') {
        p.trim().parse::<f32>().ok()? / 100.0
    } else {
        t.parse::<f32>().ok()?
    };
    v.is_finite().then_some(v)
}

pub(crate) fn split_top_level_commas(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut quote: Option<u8> = None;
    let mut start = 0usize;
    for (i, b) in s.bytes().enumerate() {
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
            continue;
        }
        match b {
            b'\'' | b'"' => quote = Some(b),
            b'(' | b'[' => depth += 1,
            b')' | b']' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                parts.push(s[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    if start <= s.len() {
        let tail = s[start..].trim();
        if !tail.is_empty() || !parts.is_empty() {
            parts.push(tail);
        }
    }
    parts
}

/// Parses comma-separated CSS `font-family` stack into [`FontFamilyStackSpec<OwnedStorage>`].
pub(crate) fn parse_font_family_stack(raw: &str) -> FontFamilyStackSpec<OwnedStorage> {
    let mut out = Vec::new();
    for part in split_top_level_commas(raw) {
        let t = part.trim();
        if t.is_empty() {
            continue;
        }
        let unquoted = t
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .or_else(|| t.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
            .unwrap_or(t);
        let entry = match unquoted.to_ascii_lowercase().as_str() {
            "sans-serif" | "ui-sans-serif" | "system-ui" => FontFamilyEntrySpec::Sans,
            "serif" | "ui-serif" => FontFamilyEntrySpec::Serif,
            "monospace" | "ui-monospace" => FontFamilyEntrySpec::Mono,
            _ => FontFamilyEntrySpec::Named(Arc::from(unquoted)),
        };
        out.push(entry);
    }
    FontFamilyStackSpec(Arc::from(out))
}

/// Parses CSS `font-feature-settings` into [`FontFeatureListSpec<OwnedStorage>`].
pub(crate) fn parse_font_feature_list(raw: &str) -> FontFeatureListSpec<OwnedStorage> {
    let cow = FontFeatureTag::parse_css_list(raw);
    FontFeatureListSpec(Arc::from(cow.as_slice()))
}

/// Parses CSS `transition-property` list into [`TransitionTargetSpec<OwnedStorage>`].
pub(crate) fn parse_transition_props(raw: &str) -> TransitionTargetSpec<OwnedStorage> {
    let trimmed = raw.trim();
    match trimmed {
        "none" => return TransitionTargetSpec::None,
        "all" => return TransitionTargetSpec::All,
        "opacity" => return TransitionTargetSpec::Opacity,
        "transform" => return TransitionTargetSpec::Transform,
        "box-shadow" => return TransitionTargetSpec::Shadow,
        _ => {}
    }
    let mut props: Vec<PropId> = Vec::new();
    for part in split_top_level_commas(trimmed) {
        let name = part.trim();
        if name.is_empty() {
            continue;
        }
        match name {
            "padding" => {
                for id in [
                    PropId::PaddingTop,
                    PropId::PaddingRight,
                    PropId::PaddingBottom,
                    PropId::PaddingLeft,
                ] {
                    if !props.contains(&id) {
                        props.push(id);
                    }
                }
            }
            "margin" => {
                for id in [
                    PropId::MarginTop,
                    PropId::MarginRight,
                    PropId::MarginBottom,
                    PropId::MarginLeft,
                ] {
                    if !props.contains(&id) {
                        props.push(id);
                    }
                }
            }
            "border-color" => {
                for id in [
                    PropId::BorderTopColor,
                    PropId::BorderRightColor,
                    PropId::BorderBottomColor,
                    PropId::BorderLeftColor,
                ] {
                    if !props.contains(&id) {
                        props.push(id);
                    }
                }
            }
            "border-width" => {
                for id in [
                    PropId::BorderTopWidth,
                    PropId::BorderRightWidth,
                    PropId::BorderBottomWidth,
                    PropId::BorderLeftWidth,
                ] {
                    if !props.contains(&id) {
                        props.push(id);
                    }
                }
            }
            "border-radius" => {
                for id in [
                    PropId::BorderTopLeftRadius,
                    PropId::BorderTopRightRadius,
                    PropId::BorderBottomRightRadius,
                    PropId::BorderBottomLeftRadius,
                ] {
                    if !props.contains(&id) {
                        props.push(id);
                    }
                }
            }
            "gap" => {
                for id in [PropId::GapX, PropId::GapY] {
                    if !props.contains(&id) {
                        props.push(id);
                    }
                }
            }
            _ => {
                if let Some(meta) = PROP_META.iter().find(|m| m.css_name == name) {
                    if !props.contains(&meta.id) {
                        props.push(meta.id);
                    }
                }
            }
        }
    }
    if props.is_empty() {
        TransitionTargetSpec::Default
    } else {
        TransitionTargetSpec::Props(Arc::from(props))
    }
}

/// Parses CSS `will-change` string into [`CompositorHint`] bitflags.
pub(crate) fn parse_will_change_hint(raw: &str) -> CompositorHint {
    let mut hint = CompositorHint::NONE;
    for part in split_top_level_commas(raw) {
        match part.trim() {
            "auto" => {}
            "transform" => hint = hint.union(CompositorHint::WILL_CHANGE_TRANSFORM),
            "opacity" => hint = hint.union(CompositorHint::WILL_CHANGE_OPACITY),
            "filter" | "backdrop-filter" => hint = hint.union(CompositorHint::WILL_CHANGE_FILTER),
            "contents" => hint = hint.union(CompositorHint::WILL_CHANGE_CONTENTS),
            "scroll-position" => hint = hint.union(CompositorHint::WILL_CHANGE_SCROLL),
            _ => hint = hint.union(CompositorHint::FORCE_LAYER),
        }
    }
    hint
}

/// Parses CSS `cursor` keyword or `url(...) [x y], fallback` into [`CursorSpec<OwnedStorage>`].
pub(crate) fn parse_cursor_spec(raw: &str) -> Option<CursorSpec<OwnedStorage>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(kw) = parse_cursor_keyword(trimmed) {
        return Some(CursorSpec::Keyword(kw));
    }
    // Check `url(...) [x y], fallback`
    let parts = split_top_level_commas(trimmed);
    let first = parts.first()?.trim();
    let fallback = parts
        .last()
        .and_then(|s| parse_cursor_keyword(s.trim()))
        .unwrap_or(Cursor::Auto);
    if let Some(url_rest) = first.strip_prefix("url(") {
        let close = url_rest.find(')')?;
        let url_inner = url_rest[..close].trim().trim_matches(|c| c == '"' || c == '\'');
        let after = url_rest[close + 1..].trim();
        let hotspot = if after.is_empty() {
            None
        } else {
            let mut nums = after.split_whitespace();
            let x: f32 = nums.next()?.parse().ok()?;
            let y: f32 = nums.next()?.parse().ok()?;
            Some((x, y))
        };
        let format = infer_image_format(url_inner);
        let src = ImageSource::LocalFile {
            path: Arc::from(url_inner),
            format,
        };
        return Some(CursorSpec::Url {
            src,
            hotspot,
            fallback,
        });
    }
    None
}

fn parse_cursor_keyword(s: &str) -> Option<Cursor> {
    Some(match s {
        "auto" => Cursor::Auto,
        "default" => Cursor::Default,
        "pointer" => Cursor::Pointer,
        "wait" => Cursor::Wait,
        "text" => Cursor::Text,
        "move" => Cursor::Move,
        "help" => Cursor::Help,
        "not-allowed" => Cursor::NotAllowed,
        "none" => Cursor::None,
        "context-menu" => Cursor::ContextMenu,
        "progress" => Cursor::Progress,
        "cell" => Cursor::Cell,
        "crosshair" => Cursor::Crosshair,
        "vertical-text" => Cursor::VerticalText,
        "alias" => Cursor::Alias,
        "copy" => Cursor::Copy,
        "no-drop" => Cursor::NoDrop,
        "grab" => Cursor::Grab,
        "grabbing" => Cursor::Grabbing,
        "all-scroll" => Cursor::AllScroll,
        "col-resize" => Cursor::ColResize,
        "row-resize" => Cursor::RowResize,
        "n-resize" => Cursor::NResize,
        "e-resize" => Cursor::EResize,
        "s-resize" => Cursor::SResize,
        "w-resize" => Cursor::WResize,
        "ne-resize" => Cursor::NeResize,
        "nw-resize" => Cursor::NwResize,
        "se-resize" => Cursor::SeResize,
        "sw-resize" => Cursor::SwResize,
        "ew-resize" => Cursor::EwResize,
        "ns-resize" => Cursor::NsResize,
        "nesw-resize" => Cursor::NeswResize,
        "nwse-resize" => Cursor::NwseResize,
        "zoom-in" => Cursor::ZoomIn,
        "zoom-out" => Cursor::ZoomOut,
        _ => return None,
    })
}

fn infer_image_format(path: &str) -> ImageFormat {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".svg") || lower.starts_with("data:image/svg+xml") {
        ImageFormat::Svg
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        ImageFormat::Jpeg
    } else if lower.ends_with(".webp") {
        ImageFormat::Webp
    } else {
        ImageFormat::Png
    }
}

/// Parses CSS easing string into [`EasingSpec`].
pub(crate) fn parse_easing_spec(raw: &str) -> Option<EasingSpec> {
    let t = raw.trim();
    match t {
        "initial" => return Some(EasingSpec::Initial),
        "linear" => return Some(EasingSpec::Linear),
        "ease" => return Some(EasingSpec::EaseInOut),
        "ease-in" => return Some(EasingSpec::EaseIn),
        "ease-out" => return Some(EasingSpec::EaseOut),
        "ease-in-out" => return Some(EasingSpec::EaseInOut),
        _ => {}
    }
    if let Some(body) = t.strip_prefix("cubic-bezier(").and_then(|s| s.strip_suffix(')')) {
        let parts = split_top_level_commas(body);
        if parts.len() == 4 {
            let x1: f32 = parts[0].parse().ok()?;
            let y1: f32 = parts[1].parse().ok()?;
            let x2: f32 = parts[2].parse().ok()?;
            let y2: f32 = parts[3].parse().ok()?;
            if (0.0..=1.0).contains(&x1) && (0.0..=1.0).contains(&x2) {
                return Some(EasingSpec::CubicBezier([x1, y1, x2, y2]));
            }
        }
    }
    if let Some(body) = t.strip_prefix("steps(").and_then(|s| s.strip_suffix(')')) {
        let parts = split_top_level_commas(body);
        if !parts.is_empty() && parts.len() <= 2 {
            let count: u16 = parts[0].parse().ok()?;
            if count == 0 {
                return None;
            }
            let pos = match parts.get(1).copied() {
                None | Some("end" | "jump-end") => StepPosition::JumpEnd,
                Some("start" | "jump-start") => StepPosition::JumpStart,
                Some("jump-none") if count >= 2 => StepPosition::JumpNone,
                Some("jump-both") => StepPosition::JumpBoth,
                _ => return None,
            };
            return Some(EasingSpec::Steps { count, pos });
        }
    }
    None
}

/// Parses CSS duration/delay time string (`150ms`, `0.3s`) into milliseconds.
pub(crate) fn parse_time_ms(raw: &str) -> Option<f32> {
    let t = raw.trim();
    if let Some(ms) = t.strip_suffix("ms") {
        let v: f32 = ms.trim().parse().ok()?;
        return v.is_finite().then_some(v);
    }
    if let Some(s) = t.strip_suffix('s') {
        let v: f32 = s.trim().parse().ok()?;
        return v.is_finite().then_some(v * 1000.0);
    }
    None
}

/// Parses CSS `animation` shorthand into [`AnimationSpec<OwnedStorage>`].
pub(crate) fn parse_animation_spec(raw: &str) -> AnimationSpec<OwnedStorage> {
    let t = raw.trim();
    match t {
        "none" => return AnimationSpec::None,
        "spin" => return AnimationSpec::Spin,
        "ping" => return AnimationSpec::Ping,
        "pulse" => return AnimationSpec::Pulse,
        "bounce" => return AnimationSpec::Bounce,
        _ => {}
    }
    let mut name: Option<&str> = None;
    let mut duration_ms = 1000.0f32;
    let mut delay_ms = 0.0f32;
    let mut saw_duration = false;
    let mut timing = EasingSpec::EaseInOut;
    let mut iterations = 1.0f32;

    for tok in t.split_whitespace() {
        if let Some(ms) = parse_time_ms(tok) {
            if !saw_duration {
                duration_ms = ms;
                saw_duration = true;
            } else {
                delay_ms = ms;
            }
        } else if let Some(e) = parse_easing_spec(tok) {
            timing = e;
        } else if tok == "infinite" {
            iterations = f32::INFINITY;
        } else if let Ok(n) = tok.parse::<f32>() {
            if n.is_finite() && n >= 0.0 {
                iterations = n;
            }
        } else if !matches!(
            tok,
            "normal" | "reverse" | "alternate" | "alternate-reverse" | "forwards" | "backwards"
                | "both" | "running" | "paused"
        ) && name.is_none()
        {
            name = Some(tok);
        }
    }
    AnimationSpec::Custom {
        name: Arc::from(name.unwrap_or(t)),
        duration_ms,
        delay_ms,
        timing,
        iterations,
    }
}

/// Parses CSS `box-shadow` / `text-shadow` list into [`BoxShadowDecl<OwnedStorage>`],
/// supporting both concrete colors and `var(--*)` color tokens.
pub(crate) fn parse_box_shadow_list(raw: &str) -> Option<BoxShadowDecl<OwnedStorage>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.eq_ignore_ascii_case("none") {
        return Some(BoxShadowDecl::None);
    }
    let mut items = Vec::new();
    for part in split_top_level_commas(trimmed) {
        if let Some((is_inset, cs)) = parse_arbitrary_shadow(part, true) {
            items.push(compact_shadow_to_spec(cs, is_inset));
        } else if let Some(item) = parse_shadow_item_with_vars(part) {
            items.push(item);
        } else {
            return None;
        }
    }
    if items.is_empty() {
        None
    } else {
        Some(BoxShadowDecl::Explicit(Arc::from(items)))
    }
}

fn parse_shadow_item_with_vars(raw: &str) -> Option<BoxShadowItemSpec<OwnedStorage>> {
    let normalized = raw.replace('_', " ");
    let mut parts: Vec<&str> = Vec::new();
    let mut depth = 0i32;
    let mut start: Option<usize> = None;
    for (i, b) in normalized.bytes().enumerate() {
        match b {
            b'(' => {
                if start.is_none() {
                    start = Some(i);
                }
                depth += 1;
            }
            b')' => depth = depth.saturating_sub(1),
            b' ' | b'\t' if depth == 0 => {
                if let Some(st) = start.take() {
                    parts.push(&normalized[st..i]);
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
        parts.push(&normalized[st..]);
    }
    let mut inset = false;
    let mut lengths: Vec<LengthExpr<OwnedStorage>> = Vec::new();
    let mut color: Option<ColorExpr<OwnedStorage>> = None;
    for p in parts {
        if p.eq_ignore_ascii_case("inset") {
            inset = true;
        } else if let Some(c) = parse_css_color_expr(p, None) {
            if color.is_some() {
                return None;
            }
            color = Some(c);
        } else if let Some(l) = parse_css_length_expr(p) {
            lengths.push(l);
        } else {
            return None;
        }
    }
    if lengths.len() < 2 || lengths.len() > 4 {
        return None;
    }
    Some(BoxShadowItemSpec {
        inset,
        offset_x: lengths[0].clone(),
        offset_y: lengths[1].clone(),
        blur: lengths.get(2).cloned().unwrap_or(LengthExpr::Px(0.0)),
        spread: lengths.get(3).cloned().unwrap_or(LengthExpr::Px(0.0)),
        color: color.unwrap_or(ColorExpr::CurrentColor { alpha: None }),
    })
}

/// Parses CSS `list-style-type` value into [`ListStyleTypeSpec<OwnedStorage>`].
pub(crate) fn parse_list_style_type_spec(raw: &str) -> ListStyleTypeSpec<OwnedStorage> {
    let t = raw.trim();
    match t {
        "none" => ListStyleTypeSpec::None,
        "disc" => ListStyleTypeSpec::Disc,
        "decimal" => ListStyleTypeSpec::Decimal,
        _ => {
            if let Some(unq) = t
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .or_else(|| t.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
            {
                ListStyleTypeSpec::Literal(Arc::from(unq))
            } else {
                ListStyleTypeSpec::CounterName(Arc::from(t))
            }
        }
    }
}

/// Parses CSS `list-style-image` value into `Option<ImageSource<OwnedStorage>>`.
pub(crate) fn parse_list_style_image_spec(raw: &str) -> Option<ImageSource<OwnedStorage>> {
    let t = raw.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("none") {
        return None;
    }
    match parse_css_paint_image_list(t)?.into_iter().next()? {
        PaintImageSpec::Image(src) => Some(src),
        PaintImageSpec::Gradient(_) => None,
    }
}

/// Parses CSS `scrollbar-color` value into [`ScrollbarColorsSpec<OwnedStorage>`].
pub(crate) fn parse_scrollbar_colors_spec(raw: &str) -> Option<ScrollbarColorsSpec<OwnedStorage>> {
    let t = raw.trim();
    if t.eq_ignore_ascii_case("auto") {
        return Some(ScrollbarColorsSpec::Auto);
    }
    // Split into 2 top-level whitespace-separated tokens
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut start: Option<usize> = None;
    for (i, b) in t.bytes().enumerate() {
        match b {
            b'(' => {
                if start.is_none() {
                    start = Some(i);
                }
                depth += 1;
            }
            b')' => depth = depth.saturating_sub(1),
            b' ' | b'\t' if depth == 0 => {
                if let Some(st) = start.take() {
                    parts.push(&t[st..i]);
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
        parts.push(&t[st..]);
    }
    if parts.len() == 2 {
        let thumb = parse_css_color_expr(parts[0], None);
        let track = parse_css_color_expr(parts[1], None);
        if thumb.is_some() || track.is_some() {
            return Some(ScrollbarColorsSpec::Custom { thumb, track });
        }
    }
    None
}

/// Parses `ColorOrAuto` (`auto` or color / `var(--...)`).
pub(crate) fn parse_color_or_auto(raw: &str) -> Option<ColorOrAuto<OwnedStorage>> {
    let t = raw.trim();
    if t.eq_ignore_ascii_case("auto") {
        return Some(ColorOrAuto::Auto);
    }
    parse_css_color_expr(t, None).map(ColorOrAuto::Color)
}

/// Converts a `BgSizeDim` pair into a canonical [`BgSize`].
pub(crate) fn bg_size_dims_to_bg_size(w: BgSizeDim, h: BgSizeDim) -> BgSize {
    BgSize::Custom(w, h)
}
