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
    FontFamily, GridTrack, GridTrackBound, IssLength, IssOffset, LetterSpacing,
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
    GridTrackBoundSpec, GridTrackSpec, ImageFormat, ImageSource, LengthExpr,
    LetterSpacingExpr, LineHeightExpr, ListStyleTypeSpec, MaskImageDecl, MaskLayerSpec, OffsetExpr,
    PaintImageSpec, ResolvedLength, RoundStrategy, ScrollbarColorsSpec, SizeExpr, SvgPaintSpec,
    TransformDecl, TransformOpSpec, TransitionTargetSpec, ViewportUnit,
};

use super::cursor::ParseCursor;
use super::filters::parse_filter_angle_deg;
use super::helpers::parse_signed_css_px;
use super::visual::{parse_arbitrary_shadow, parse_css_color_value};

/// Converts an `IssLength` into a canonical [`SizeExpr<OwnedStorage>`].
#[inline]
pub(crate) fn iss_length_to_size_expr(len: IssLength, vertical: bool) -> SizeExpr<OwnedStorage> {
    len.to_size_expr(vertical)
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
    if let Some((names, leaf)) = split_var_chain(s) {
        let fallback_px =
            leaf.and_then(|t| parse_theme_length_px_strict(t).or_else(|| parse_signed_css_px(t)));
        return Some(length_expr_for_var_chain(&names, fallback_px));
    }

    // Math function expression: `calc(...)`, `min(...)`, `max(...)`, `clamp(...)`,
    // `round(...)`, `abs(...)`, `sign(...)`, `mod(...)`, `rem(...)`
    if s.get(..4).is_some_and(|p| {
        p.eq_ignore_ascii_case("min(")
            || p.eq_ignore_ascii_case("max(")
            || p.eq_ignore_ascii_case("abs(")
            || p.eq_ignore_ascii_case("mod(")
            || p.eq_ignore_ascii_case("rem(")
    }) || s.get(..5).is_some_and(|p| {
        p.eq_ignore_ascii_case("calc(") || p.eq_ignore_ascii_case("sign(")
    }) || s.get(..6).is_some_and(|p| {
        p.eq_ignore_ascii_case("clamp(") || p.eq_ignore_ascii_case("round(")
    }) {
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
    type UnitCtor = fn(f32) -> LengthExpr<OwnedStorage>;
    let unit_suffixes: &[(&str, UnitCtor)] = &[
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
    let _dim = parse_rpn_add_sub(&mut cur, &mut ops)?;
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

/// Dimension of a parsed `calc()` sub-expression, used to reject unit-conflating math such as
/// `calc(10px * 20px)` (length squared), `calc(10px / 2px)`, or `calc(100% - 16)`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum CalcDim {
    /// A unitless `<number>`.
    Number,
    /// A `<length>` or `<percentage>`.
    Length,
    /// A `var()` token whose dimension is only known after substitution.
    Unknown,
}

impl CalcDim {
    /// Dimension of `a +/- b`, `min(a, b)`, etc.: operands must agree (unknown adopts the other).
    fn same(self, other: Self) -> Option<Self> {
        match (self, other) {
            (Self::Unknown, o) | (o, Self::Unknown) => Some(o),
            (a, b) if a == b => Some(a),
            _ => None,
        }
    }

    /// Dimension of `a * b`: at most one operand may carry a length.
    fn mul(self, other: Self) -> Option<Self> {
        match (self, other) {
            (Self::Length, Self::Length) => None,
            (Self::Length, _) | (_, Self::Length) => Some(Self::Length),
            (Self::Unknown, _) | (_, Self::Unknown) => Some(Self::Unknown),
            (Self::Number, Self::Number) => Some(Self::Number),
        }
    }
}

fn parse_rpn_add_sub(
    cur: &mut ParseCursor<'_>,
    ops: &mut Vec<CalcOp<OwnedStorage>>,
) -> Option<CalcDim> {
    cur.with_depth(|cur| {
        let mut dim = parse_rpn_mul_div(cur, ops)?;
        loop {
            cur.skip_ws();
            let Some(ch) = cur.peek() else {
                break;
            };
            if ch != b'+' && ch != b'-' {
                break;
            }
            cur.bump()?;
            let rhs = parse_rpn_mul_div(cur, ops)?;
            dim = dim.same(rhs)?;
            ops.push(if ch == b'+' {
                CalcOp::Add
            } else {
                CalcOp::Sub
            });
        }
        Some(dim)
    })
}

fn parse_rpn_mul_div(
    cur: &mut ParseCursor<'_>,
    ops: &mut Vec<CalcOp<OwnedStorage>>,
) -> Option<CalcDim> {
    cur.with_depth(|cur| {
        let lhs_start = ops.len();
        let mut dim = parse_rpn_unary(cur, ops)?;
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
            let rhs_dim = parse_rpn_unary(cur, &mut rhs_ops)?;
            if ch == b'*' {
                dim = dim.mul(rhs_dim)?;
            } else {
                // Typed division (`length / length`) is not representable; the divisor must be
                // a number (or a token resolved later).
                if rhs_dim == CalcDim::Length {
                    return None;
                }
            }
            if rhs_ops.len() == 1
                && let CalcOp::Px(k) = rhs_ops[0]
            {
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
            // Support `scalar * dim` by flipping when LHS was a single scalar.
            if ch == b'*'
                && ops.len() - lhs_start == 1
                && let CalcOp::Px(k) = ops[lhs_start]
            {
                ops.truncate(lhs_start);
                ops.extend(rhs_ops);
                ops.push(CalcOp::Mul(k));
                continue;
            }
            // Dynamic binary multiply/divide (e.g. `var(--rsvp-i) * (100% + 2px)`).
            ops.extend(rhs_ops);
            ops.push(if ch == b'*' {
                CalcOp::MulBinary
            } else {
                CalcOp::DivBinary
            });
        }
        Some(dim)
    })
}

fn parse_rpn_unary(
    cur: &mut ParseCursor<'_>,
    ops: &mut Vec<CalcOp<OwnedStorage>>,
) -> Option<CalcDim> {
    cur.with_depth(|cur| {
        cur.skip_ws();
        let next = cur.peek()?;
        if next == b'+' {
            cur.bump()?;
            return parse_rpn_unary(cur, ops);
        }
        if next == b'-' {
            cur.bump()?;
            let dim = parse_rpn_unary(cur, ops)?;
            ops.push(CalcOp::Mul(-1.0));
            return Some(dim);
        }
        if next == b'(' {
            cur.bump()?;
            let dim = parse_rpn_add_sub(cur, ops)?;
            cur.skip_ws();
            if !cur.eat(b')') {
                return None;
            }
            return Some(dim);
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
                let dim = parse_rpn_add_sub(cur, ops)?;
                cur.skip_ws();
                return cur.eat(b')').then_some(dim);
            }
            if ident.eq_ignore_ascii_case("min") || ident.eq_ignore_ascii_case("max") {
                let is_min = ident.eq_ignore_ascii_case("min");
                let mut dim = parse_rpn_add_sub(cur, ops)?;
                loop {
                    cur.skip_ws();
                    if cur.eat(b',') {
                        dim = dim.same(parse_rpn_add_sub(cur, ops)?)?;
                        ops.push(if is_min { CalcOp::Min } else { CalcOp::Max });
                    } else {
                        break;
                    }
                }
                cur.skip_ws();
                return cur.eat(b')').then_some(dim);
            }
            if ident.eq_ignore_ascii_case("clamp") {
                let lo = parse_rpn_add_sub(cur, ops)?;
                cur.skip_ws();
                if !cur.eat(b',') {
                    return None;
                }
                let val = parse_rpn_add_sub(cur, ops)?;
                cur.skip_ws();
                if !cur.eat(b',') {
                    return None;
                }
                let hi = parse_rpn_add_sub(cur, ops)?;
                cur.skip_ws();
                if !cur.eat(b')') {
                    return None;
                }
                ops.push(CalcOp::Clamp);
                return lo.same(val)?.same(hi);
            }
            if ident.eq_ignore_ascii_case("abs") || ident.eq_ignore_ascii_case("sign") {
                let is_abs = ident.eq_ignore_ascii_case("abs");
                let dim = parse_rpn_add_sub(cur, ops)?;
                cur.skip_ws();
                if !cur.eat(b')') {
                    return None;
                }
                ops.push(if is_abs { CalcOp::Abs } else { CalcOp::Sign });
                return Some(if is_abs { dim } else { CalcDim::Number });
            }
            if ident.eq_ignore_ascii_case("mod") || ident.eq_ignore_ascii_case("rem") {
                let is_mod = ident.eq_ignore_ascii_case("mod");
                let lhs = parse_rpn_add_sub(cur, ops)?;
                cur.skip_ws();
                if !cur.eat(b',') {
                    return None;
                }
                let rhs = parse_rpn_add_sub(cur, ops)?;
                cur.skip_ws();
                if !cur.eat(b')') {
                    return None;
                }
                ops.push(if is_mod { CalcOp::Mod } else { CalcOp::RemOp });
                return lhs.same(rhs);
            }
            if ident.eq_ignore_ascii_case("round") {
                cur.skip_ws();
                let mut strategy = RoundStrategy::Nearest;
                let rem_after_open = cur.rest();
                for (kw, strat) in [
                    ("nearest", RoundStrategy::Nearest),
                    ("up", RoundStrategy::Up),
                    ("down", RoundStrategy::Down),
                    ("to-zero", RoundStrategy::ToZero),
                ] {
                    if rem_after_open
                        .as_bytes()
                        .get(..kw.len())
                        .is_some_and(|head| head.eq_ignore_ascii_case(kw.as_bytes()))
                        && let Some(tail) = rem_after_open.get(kw.len()..)
                    {
                        let after = tail.trim_start();
                        if after.starts_with(',') {
                            for _ in 0..kw.len() {
                                cur.bump()?;
                            }
                            cur.skip_ws();
                            cur.eat(b',');
                            strategy = strat;
                            break;
                        }
                    }
                }
                let mut dim = parse_rpn_add_sub(cur, ops)?;
                cur.skip_ws();
                if cur.eat(b',') {
                    dim = dim.same(parse_rpn_add_sub(cur, ops)?)?;
                    cur.skip_ws();
                } else {
                    ops.push(CalcOp::Px(1.0));
                }
                if !cur.eat(b')') {
                    return None;
                }
                ops.push(CalcOp::Round(strategy));
                return Some(dim);
            }
            if ident.eq_ignore_ascii_case("var") {
                cur.skip_ws();
                let var_name =
                    cur.take_while(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')?;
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
                return cur.eat(b')').then_some(CalcDim::Unknown);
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
        Some(if suffix.is_empty() {
            CalcDim::Number
        } else {
            CalcDim::Length
        })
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
    if let Some((light, dark)) = crate::color::parse_light_dark(s) {
        return Some(match alpha {
            Some(a) => ColorExpr::LightDark {
                light: light.with_opacity(a),
                dark: dark.with_opacity(a),
            },
            None => ColorExpr::LightDark { light, dark },
        });
    }
    if let Some((names, leaf)) = split_var_chain(s) {
        let fallback = leaf.and_then(|t| {
            parse_theme_color_str(t)
                .or_else(|| parse_css_color_value(t))
                .or_else(|| parse_color_token(t))
        });
        return Some(color_expr_for_var_chain(&names, fallback, alpha_mod));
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

/// Splits `var(--a, var(--b, leaf))` into its ordered valid token names and the final non-`var()`
/// fallback text (`None` when the chain ends without a literal fallback).
fn split_var_chain(s: &str) -> Option<(Vec<&str>, Option<&str>)> {
    let (first, mut cur_fb) = split_balanced_var_expr(s.trim())?;
    if !is_valid_token_name(first) {
        return None;
    }
    let mut names = vec![first];
    let mut leaf = None;
    while let Some(fb) = cur_fb {
        let t = fb.trim();
        match split_balanced_var_expr(t) {
            Some((next, next_fb)) if is_valid_token_name(next) => {
                names.push(next);
                cur_fb = next_fb;
            }
            _ => {
                leaf = Some(t);
                break;
            }
        }
    }
    Some((names, leaf))
}

/// Builds a color expression for a `var()` chain, keeping every intermediate token.
fn color_expr_for_var_chain(
    names: &[&str],
    fallback: Option<IssColor>,
    alpha: Option<AlphaMod>,
) -> ColorExpr<OwnedStorage> {
    if names.len() == 1 {
        ColorExpr::Token {
            token: TokenRef::from_owned_name(names[0]),
            alpha,
            fallback,
        }
    } else {
        let tokens: Vec<TokenRef<OwnedStorage>> =
            names.iter().map(|n| TokenRef::from_owned_name(n)).collect();
        ColorExpr::TokenChain {
            tokens: Arc::from(tokens),
            alpha,
            fallback,
        }
    }
}

/// Builds a length expression for a `var()` chain with a px leaf fallback, nesting
/// `Fallback` ops so `var(--a, var(--b, 4px))` resolves `--a`, then `--b`, then `4px`.
fn length_expr_for_var_chain(names: &[&str], fallback_px: Option<f32>) -> LengthExpr<OwnedStorage> {
    if names.len() == 1 {
        return LengthExpr::Token {
            token: TokenRef::from_owned_name(names[0]),
            fallback_px,
        };
    }
    let mut ops: Vec<CalcOp<OwnedStorage>> = names
        .iter()
        .map(|n| CalcOp::Token(TokenRef::from_owned_name(n)))
        .collect();
    let mut fallbacks = names.len() - 1;
    if let Some(px) = fallback_px {
        ops.push(CalcOp::Px(px));
        fallbacks += 1;
    }
    ops.extend(std::iter::repeat_n(CalcOp::Fallback, fallbacks));
    LengthExpr::Calc(Arc::from(ops))
}

/// Parses a `[--var:val]` value into a typed [`TokenExpr<OwnedStorage>`] (zero string round-trip).
pub(crate) fn parse_token_expr(raw: &str) -> TokenExpr<OwnedStorage> {
    let s = raw.trim();
    // 1. Alias chain: `var(--a)` or `var(--a, var(--b))`
    if let Some((names, leaf)) = split_var_chain(s) {
        if let Some(lf) = leaf {
            if let Some(c) = parse_theme_color_str(lf)
                .or_else(|| parse_css_color_value(lf))
                .or_else(|| parse_color_token(lf))
            {
                return TokenExpr::Color(color_expr_for_var_chain(&names, Some(c), None));
            }
            if let Some(px) = parse_theme_length_px_strict(lf).or_else(|| parse_signed_css_px(lf)) {
                return TokenExpr::Length(length_expr_for_var_chain(&names, Some(px)));
            }
        }
        let chain: Vec<TokenRef<OwnedStorage>> =
            names.iter().map(|n| TokenRef::from_owned_name(n)).collect();
        return TokenExpr::Alias {
            chain: Arc::from(chain),
        };
    }
    // 1b. CSS Color 5 `light-dark(<light>, <dark>)` must not fall through to the font-stack arm.
    if let Some((light, dark)) = crate::color::parse_light_dark(s) {
        return TokenExpr::Color(ColorExpr::LightDark { light, dark });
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
    if let Ok(n) = s.parse::<f32>()
        && n.is_finite() {
            return TokenExpr::Number(n);
        }
    // 5. Easing
    if let Some(e) = parse_easing_spec(s) {
        return TokenExpr::Easing(e);
    }
    // 6. Paint image (gradient / url)
    if let Some(mut imgs) = parse_css_paint_image_list(s)
        && let Some(first) = imgs.drain(..).next() {
            return TokenExpr::Image(first);
        }
    // 7. Filter chain
    if let Some(chain) = parse_css_filter_chain(s, false)
        && !chain.is_empty() {
            return TokenExpr::Filter(FilterDecl::Explicit(FilterChainSpec::Concrete(Arc::from(
                chain.as_slice(),
            ))));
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
        return Some(BgImageDecl::none());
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
    Some(BgImageDecl::explicit(Arc::from(layers)))
}

/// Parses CSS `mask-image` list into [`MaskImageDecl<OwnedStorage>`].
pub(crate) fn parse_mask_image_decl_str(raw: &str) -> Option<MaskImageDecl<OwnedStorage>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.eq_ignore_ascii_case("none") {
        return Some(MaskImageDecl::none());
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
    Some(MaskImageDecl::explicit(Arc::from(layers)))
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
    parse_transition_props_strict(raw).unwrap_or(TransitionTargetSpec::Default)
}

/// Strict variant of [`parse_transition_props`]: returns `None` when the list is empty or names a
/// property that is not a known CSS property (so `transition-[bogus]` is rejected, not defaulted).
pub(crate) fn parse_transition_props_strict(
    raw: &str,
) -> Option<TransitionTargetSpec<OwnedStorage>> {
    let trimmed = raw.trim();
    match trimmed {
        "none" => return Some(TransitionTargetSpec::None),
        "all" => return Some(TransitionTargetSpec::All),
        "opacity" => return Some(TransitionTargetSpec::Opacity),
        "transform" => return Some(TransitionTargetSpec::Transform),
        "box-shadow" => return Some(TransitionTargetSpec::Shadow),
        _ => {}
    }
    let mut props: Vec<PropId> = Vec::new();
    // Custom properties (`--wp-accent`) have no `PropId`; they drive derived colors, so a list that
    // names one transitions the default animatable set (an explicit rule, not a typo fallback).
    let mut names_custom_property = false;
    for part in split_top_level_commas(trimmed) {
        let name = part.trim();
        if name.is_empty() {
            continue;
        }
        if is_valid_token_name(name) {
            names_custom_property = true;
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
            "padding-inline" => {
                for id in [PropId::PaddingLeft, PropId::PaddingRight] {
                    if !props.contains(&id) {
                        props.push(id);
                    }
                }
            }
            "padding-block" => {
                for id in [PropId::PaddingTop, PropId::PaddingBottom] {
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
            "margin-inline" => {
                for id in [PropId::MarginLeft, PropId::MarginRight] {
                    if !props.contains(&id) {
                        props.push(id);
                    }
                }
            }
            "margin-block" => {
                for id in [PropId::MarginTop, PropId::MarginBottom] {
                    if !props.contains(&id) {
                        props.push(id);
                    }
                }
            }
            "border" => {
                for id in [
                    PropId::BorderTopWidth,
                    PropId::BorderRightWidth,
                    PropId::BorderBottomWidth,
                    PropId::BorderLeftWidth,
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
            "translate" | "rotate" | "scale" => {
                if !props.contains(&PropId::Transform) {
                    props.push(PropId::Transform);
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
                let meta = PROP_META.iter().find(|m| m.css_name == name)?;
                if !props.contains(&meta.id) {
                    props.push(meta.id);
                }
            }
        }
    }
    if names_custom_property {
        Some(TransitionTargetSpec::Default)
    } else if props.is_empty() {
        None
    } else {
        Some(TransitionTargetSpec::Props(Arc::from(props)))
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
        "initial" | "ease" => return Some(EasingSpec::Initial),
        "linear" => return Some(EasingSpec::Linear),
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
/// supporting both concrete colors and `var(--*)` color tokens across all comma-separated layers.
pub(crate) fn parse_box_shadow_list(raw: &str) -> Option<BoxShadowDecl<OwnedStorage>> {
    parse_box_shadow_list_with_opts(raw, false, None)
}

/// Parses CSS `box-shadow` list with optional forced `inset` flag (for `inset-shadow-[...]`)
/// and optional alpha override (for `shadow-[...]/alpha` and `inset-shadow-[...]/alpha`).
pub(crate) fn parse_box_shadow_list_with_opts(
    raw: &str,
    force_inset: bool,
    alpha_override: Option<f32>,
) -> Option<BoxShadowDecl<OwnedStorage>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.eq_ignore_ascii_case("none") {
        return Some(BoxShadowDecl::None);
    }
    let alpha_mod = alpha_override.map(AlphaMod::Fixed);
    let mut items = Vec::new();
    for part in split_top_level_commas(trimmed) {
        let mut item = if let Some((is_inset, cs)) = parse_arbitrary_shadow(part, true) {
            compact_shadow_to_spec(cs, is_inset)
        } else {
            parse_shadow_item_with_vars(part)?
        };
        if force_inset {
            item.inset = true;
        }
        if let Some(a) = alpha_override {
            item.color = match item.color {
                ColorExpr::Solid(c) => ColorExpr::Solid(c.with_opacity(a)),
                ColorExpr::LightDark { light, dark } => ColorExpr::LightDark {
                    light: light.with_opacity(a),
                    dark: dark.with_opacity(a),
                },
                ColorExpr::CurrentColor { .. } => ColorExpr::CurrentColor { alpha: alpha_mod },
                ColorExpr::Inherit => ColorExpr::Inherit,
                ColorExpr::Token {
                    token, fallback, ..
                } => ColorExpr::Token {
                    token,
                    alpha: alpha_mod,
                    fallback: fallback.map(|c| c.with_opacity(a)),
                },
                ColorExpr::TokenChain {
                    tokens, fallback, ..
                } => ColorExpr::TokenChain {
                    tokens,
                    alpha: alpha_mod,
                    fallback: fallback.map(|c| c.with_opacity(a)),
                },
            };
        }
        items.push(item);
    }
    if items.is_empty() {
        None
    } else {
        Some(BoxShadowDecl::Explicit(Arc::from(items)))
    }
}

/// Parses a CSS `text-shadow` list (`none` or comma-separated `<offset-x> <offset-y> [<blur>] [<color>]`).
///
/// Preserves ALL layers `1..N` and emits `ColorExpr::CurrentColor` when color is omitted per CSS
/// Text Decoration Level 3 Section 4.
pub(crate) fn parse_text_shadow_list_with_opts(
    raw: &str,
    alpha_override: Option<f32>,
) -> Option<BoxShadowDecl<OwnedStorage>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.eq_ignore_ascii_case("none") {
        return Some(BoxShadowDecl::None);
    }
    let alpha_mod = alpha_override.map(AlphaMod::Fixed);
    let mut items = Vec::new();
    for part in split_top_level_commas(trimmed) {
        let mut item = parse_shadow_item_with_vars(part)?;
        if item.inset {
            return None;
        }
        item.spread = LengthExpr::Px(0.0);
        if let Some(a) = alpha_override {
            item.color = match item.color {
                ColorExpr::Solid(c) => ColorExpr::Solid(c.with_opacity(a)),
                ColorExpr::LightDark { light, dark } => ColorExpr::LightDark {
                    light: light.with_opacity(a),
                    dark: dark.with_opacity(a),
                },
                ColorExpr::CurrentColor { .. } => ColorExpr::CurrentColor { alpha: alpha_mod },
                ColorExpr::Inherit => ColorExpr::Inherit,
                ColorExpr::Token {
                    token, fallback, ..
                } => ColorExpr::Token {
                    token,
                    alpha: alpha_mod,
                    fallback: fallback.map(|c| c.with_opacity(a)),
                },
                ColorExpr::TokenChain {
                    tokens, fallback, ..
                } => ColorExpr::TokenChain {
                    tokens,
                    alpha: alpha_mod,
                    fallback: fallback.map(|c| c.with_opacity(a)),
                },
            };
        }
        items.push(item);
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
        } else {
            lengths.push(parse_css_length_expr(p)?);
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

/// Parses a CSS `border-radius` shorthand value supporting 1..4 horizontal radii and optional
/// `/` followed by 1..4 vertical radii (e.g. `56px / 20px`, `64px 12px 64px 12px / 28px 12px 28px 12px`,
/// `50%`, `24px 8px`).
pub(crate) fn parse_css_border_radius_shorthand(
    raw: &str,
) -> Option<[crate::values::CornerRadiusExpr<OwnedStorage>; 4]> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parse_len_nonneg = |tok: &str| -> Option<LengthExpr<OwnedStorage>> {
        let l = parse_css_length_expr(tok)?;
        match l {
            LengthExpr::Px(v) | LengthExpr::Rem(v) | LengthExpr::Em(v) | LengthExpr::Percent(v)
                if !v.is_finite() || v < 0.0 =>
            {
                None
            }
            _ => Some(l),
        }
    };
    let expand4 = |parts: &[&str]| -> Option<[LengthExpr<OwnedStorage>; 4]> {
        match parts.len() {
            1 => {
                let a = parse_len_nonneg(parts[0])?;
                Some([a.clone(), a.clone(), a.clone(), a])
            }
            2 => {
                let a = parse_len_nonneg(parts[0])?;
                let b = parse_len_nonneg(parts[1])?;
                Some([a.clone(), b.clone(), a, b])
            }
            3 => {
                let a = parse_len_nonneg(parts[0])?;
                let b = parse_len_nonneg(parts[1])?;
                let c = parse_len_nonneg(parts[2])?;
                Some([a, b.clone(), c, b])
            }
            4 => Some([
                parse_len_nonneg(parts[0])?,
                parse_len_nonneg(parts[1])?,
                parse_len_nonneg(parts[2])?,
                parse_len_nonneg(parts[3])?,
            ]),
            _ => None,
        }
    };
    fn split_ws_top(s: &str) -> Vec<&str> {
        let mut out = Vec::new();
        let mut depth = 0i32;
        let mut start: Option<usize> = None;
        for (i, b) in s.bytes().enumerate() {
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
    // Find at most one top-level `/` outside parentheses.
    let mut slash_idx: Option<usize> = None;
    let mut depth = 0i32;
    for (i, b) in trimmed.bytes().enumerate() {
        match b {
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b'/' if depth == 0 => {
                if slash_idx.is_some() {
                    return None;
                }
                slash_idx = Some(i);
            }
            _ => {}
        }
    }
    if let Some(si) = slash_idx {
        let lhs = split_ws_top(trimmed[..si].trim());
        let rhs = split_ws_top(trimmed[si + 1..].trim());
        let xs = expand4(&lhs)?;
        let ys = expand4(&rhs)?;
        Some([
            crate::values::CornerRadiusExpr::elliptical(xs[0].clone(), ys[0].clone()),
            crate::values::CornerRadiusExpr::elliptical(xs[1].clone(), ys[1].clone()),
            crate::values::CornerRadiusExpr::elliptical(xs[2].clone(), ys[2].clone()),
            crate::values::CornerRadiusExpr::elliptical(xs[3].clone(), ys[3].clone()),
        ])
    } else {
        let lhs = split_ws_top(trimmed);
        let xs = expand4(&lhs)?;
        Some([
            crate::values::CornerRadiusExpr::uniform(xs[0].clone()),
            crate::values::CornerRadiusExpr::uniform(xs[1].clone()),
            crate::values::CornerRadiusExpr::uniform(xs[2].clone()),
            crate::values::CornerRadiusExpr::uniform(xs[3].clone()),
        ])
    }
}

/// Splits a CSS value on whitespace outside parentheses and quotes.
pub(crate) fn split_css_ws_top(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut quote: Option<u8> = None;
    let mut start: Option<usize> = None;
    for (i, b) in s.bytes().enumerate() {
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
            continue;
        }
        match b {
            b'\'' | b'"' => {
                if start.is_none() {
                    start = Some(i);
                }
                quote = Some(b);
            }
            b'(' => {
                if start.is_none() {
                    start = Some(i);
                }
                depth += 1;
            }
            b')' => depth = depth.saturating_sub(1),
            b' ' | b'\t' if depth == 0 => {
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

pub(crate) fn parse_border_image_source_spec(
    raw: &str,
) -> Option<crate::values::BorderImageSourceSpec<OwnedStorage>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.eq_ignore_ascii_case("none") {
        return Some(crate::values::BorderImageSourceSpec::None);
    }
    let mut imgs = parse_css_paint_image_list(trimmed)?;
    if imgs.len() != 1 {
        return None;
    }
    Some(crate::values::BorderImageSourceSpec::Image(Arc::new(
        imgs.remove(0),
    )))
}

fn expand_four<T: Clone>(items: &[T]) -> Option<[T; 4]> {
    match items.len() {
        1 => Some([
            items[0].clone(),
            items[0].clone(),
            items[0].clone(),
            items[0].clone(),
        ]),
        2 => Some([
            items[0].clone(),
            items[1].clone(),
            items[0].clone(),
            items[1].clone(),
        ]),
        3 => Some([
            items[0].clone(),
            items[1].clone(),
            items[2].clone(),
            items[1].clone(),
        ]),
        4 => Some([
            items[0].clone(),
            items[1].clone(),
            items[2].clone(),
            items[3].clone(),
        ]),
        _ => None,
    }
}

pub(crate) fn parse_border_image_slice_spec(raw: &str) -> Option<crate::values::BorderImageSliceSpec> {
    let mut fill = false;
    let mut vals = Vec::new();
    for tok in split_css_ws_top(raw.trim()) {
        if tok.eq_ignore_ascii_case("fill") {
            if fill {
                return None;
            }
            fill = true;
            continue;
        }
        if let Some(p) = tok.strip_suffix('%') {
            let v: f32 = p.trim().parse().ok()?;
            if !v.is_finite() || v < 0.0 {
                return None;
            }
            vals.push(crate::values::BorderImageSliceDim::Percent(v));
        } else {
            let v: f32 = tok.parse().ok()?;
            if !v.is_finite() || v < 0.0 {
                return None;
            }
            vals.push(crate::values::BorderImageSliceDim::Number(v));
        }
    }
    let sides = expand_four(&vals)?;
    Some(crate::values::BorderImageSliceSpec { sides, fill })
}

pub(crate) fn parse_border_image_width_spec(
    raw: &str,
) -> Option<crate::values::BorderImageWidthSpec<OwnedStorage>> {
    let mut vals = Vec::new();
    for tok in split_css_ws_top(raw.trim()) {
        if tok.eq_ignore_ascii_case("auto") {
            vals.push(crate::values::BorderImageWidthDim::Auto);
        } else if let Ok(n) = tok.parse::<f32>() {
            if !n.is_finite() || n < 0.0 {
                return None;
            }
            vals.push(crate::values::BorderImageWidthDim::Number(n));
        } else {
            let l = parse_css_length_expr(tok)?;
            vals.push(crate::values::BorderImageWidthDim::Length(l));
        }
    }
    let sides = expand_four(&vals)?;
    Some(crate::values::BorderImageWidthSpec { sides })
}

pub(crate) fn parse_border_image_outset_spec(
    raw: &str,
) -> Option<crate::values::BorderImageOutsetSpec<OwnedStorage>> {
    let mut vals = Vec::new();
    for tok in split_css_ws_top(raw.trim()) {
        if let Ok(n) = tok.parse::<f32>() {
            if !n.is_finite() || n < 0.0 {
                return None;
            }
            vals.push(crate::values::BorderImageOutsetDim::Number(n));
        } else {
            let l = parse_css_length_expr(tok)?;
            vals.push(crate::values::BorderImageOutsetDim::Length(l));
        }
    }
    let sides = expand_four(&vals)?;
    Some(crate::values::BorderImageOutsetSpec { sides })
}

fn parse_border_image_repeat_mode(tok: &str) -> Option<crate::values::BorderImageRepeatMode> {
    match tok.to_ascii_lowercase().as_str() {
        "stretch" => Some(crate::values::BorderImageRepeatMode::Stretch),
        "repeat" => Some(crate::values::BorderImageRepeatMode::Repeat),
        "round" => Some(crate::values::BorderImageRepeatMode::Round),
        "space" => Some(crate::values::BorderImageRepeatMode::Space),
        _ => None,
    }
}

pub(crate) fn parse_border_image_repeat_spec(
    raw: &str,
) -> Option<crate::values::BorderImageRepeatSpec> {
    let parts = split_css_ws_top(raw.trim());
    match parts.as_slice() {
        [a] => {
            let m = parse_border_image_repeat_mode(a)?;
            Some(crate::values::BorderImageRepeatSpec { x: m, y: m })
        }
        [a, b] => Some(crate::values::BorderImageRepeatSpec {
            x: parse_border_image_repeat_mode(a)?,
            y: parse_border_image_repeat_mode(b)?,
        }),
        _ => None,
    }
}

pub(crate) struct ParsedBorderImageShorthand {
    pub source: crate::values::BorderImageSourceSpec<OwnedStorage>,
    pub slice: crate::values::BorderImageSliceSpec,
    pub width: crate::values::BorderImageWidthSpec<OwnedStorage>,
    pub outset: crate::values::BorderImageOutsetSpec<OwnedStorage>,
    pub repeat: crate::values::BorderImageRepeatSpec,
}

/// Parses CSS `border-image` shorthand:
/// `<'border-image-source'> || <'border-image-slice'> [ / <'border-image-width'> | / <'border-image-width'>? / <'border-image-outset'> ]? || <'border-image-repeat'>`.
pub(crate) fn parse_border_image_shorthand(raw: &str) -> Option<ParsedBorderImageShorthand> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.eq_ignore_ascii_case("none") {
        return Some(ParsedBorderImageShorthand {
            source: crate::values::BorderImageSourceSpec::None,
            slice: crate::values::BorderImageSliceSpec::DEFAULT,
            width: crate::values::BorderImageWidthSpec {
                sides: [
                    crate::values::BorderImageWidthDim::Number(1.0),
                    crate::values::BorderImageWidthDim::Number(1.0),
                    crate::values::BorderImageWidthDim::Number(1.0),
                    crate::values::BorderImageWidthDim::Number(1.0),
                ],
            },
            outset: crate::values::BorderImageOutsetSpec {
                sides: [
                    crate::values::BorderImageOutsetDim::Number(0.0),
                    crate::values::BorderImageOutsetDim::Number(0.0),
                    crate::values::BorderImageOutsetDim::Number(0.0),
                    crate::values::BorderImageOutsetDim::Number(0.0),
                ],
            },
            repeat: crate::values::BorderImageRepeatSpec::STRETCH,
        });
    }

    // Separate slash tokens even when attached (e.g. `1/6px` -> `1`, `/`, `6px`) outside parens.
    let mut tokens: Vec<String> = Vec::new();
    for raw_tok in split_css_ws_top(trimmed) {
        if raw_tok.contains('(') || !raw_tok.contains('/') {
            tokens.push(raw_tok.to_string());
        } else {
            let mut cur = String::new();
            for ch in raw_tok.chars() {
                if ch == '/' {
                    if !cur.is_empty() {
                        tokens.push(std::mem::take(&mut cur));
                    }
                    tokens.push("/".to_string());
                } else {
                    cur.push(ch);
                }
            }
            if !cur.is_empty() {
                tokens.push(cur);
            }
        }
    }

    let mut source: Option<crate::values::BorderImageSourceSpec<OwnedStorage>> = None;
    let mut slice: Option<crate::values::BorderImageSliceSpec> = None;
    let mut width: Option<crate::values::BorderImageWidthSpec<OwnedStorage>> = None;
    let mut outset: Option<crate::values::BorderImageOutsetSpec<OwnedStorage>> = None;
    let mut repeat_modes: Vec<crate::values::BorderImageRepeatMode> = Vec::new();

    let mut i = 0usize;
    while i < tokens.len() {
        let t = tokens[i].as_str();
        if let Some(m) = parse_border_image_repeat_mode(t) {
            if repeat_modes.len() >= 2 {
                return None;
            }
            repeat_modes.push(m);
            i += 1;
            continue;
        }
        if t.eq_ignore_ascii_case("none") || t.contains('(') {
            if source.is_some() {
                return None;
            }
            source = Some(parse_border_image_source_spec(t)?);
            i += 1;
            continue;
        }
        // Otherwise parse `<slice> [ / <width>? [ / <outset> ]? ]?`
        if slice.is_some() {
            return None;
        }
        let mut slice_parts: Vec<&str> = Vec::new();
        while i < tokens.len() {
            let cur = tokens[i].as_str();
            if cur == "/"
                || parse_border_image_repeat_mode(cur).is_some()
                || cur.contains('(')
                || cur.eq_ignore_ascii_case("none")
            {
                break;
            }
            slice_parts.push(cur);
            i += 1;
        }
        if slice_parts.is_empty() {
            return None;
        }
        slice = Some(parse_border_image_slice_spec(&slice_parts.join(" "))?);

        if i < tokens.len() && tokens[i] == "/" {
            i += 1;
            let mut width_parts: Vec<&str> = Vec::new();
            while i < tokens.len() {
                let cur = tokens[i].as_str();
                if cur == "/"
                    || parse_border_image_repeat_mode(cur).is_some()
                    || cur.contains('(')
                    || cur.eq_ignore_ascii_case("none")
                {
                    break;
                }
                width_parts.push(cur);
                i += 1;
            }
            if !width_parts.is_empty() {
                width = Some(parse_border_image_width_spec(&width_parts.join(" "))?);
            }
            if i < tokens.len() && tokens[i] == "/" {
                i += 1;
                let mut outset_parts: Vec<&str> = Vec::new();
                while i < tokens.len() {
                    let cur = tokens[i].as_str();
                    if cur == "/"
                        || parse_border_image_repeat_mode(cur).is_some()
                        || cur.contains('(')
                        || cur.eq_ignore_ascii_case("none")
                    {
                        break;
                    }
                    outset_parts.push(cur);
                    i += 1;
                }
                if outset_parts.is_empty() {
                    return None;
                }
                outset = Some(parse_border_image_outset_spec(&outset_parts.join(" "))?);
            } else if width.is_none() {
                return None;
            }
        }
    }

    if source.is_none() && slice.is_none() && repeat_modes.is_empty() {
        return None;
    }

    let repeat = match repeat_modes.as_slice() {
        [] => crate::values::BorderImageRepeatSpec::STRETCH,
        [a] => crate::values::BorderImageRepeatSpec { x: *a, y: *a },
        [a, b] => crate::values::BorderImageRepeatSpec { x: *a, y: *b },
        _ => return None,
    };

    Some(ParsedBorderImageShorthand {
        source: source.unwrap_or(crate::values::BorderImageSourceSpec::None),
        slice: slice.unwrap_or(crate::values::BorderImageSliceSpec::DEFAULT),
        width: width.unwrap_or(crate::values::BorderImageWidthSpec {
            sides: [
                crate::values::BorderImageWidthDim::Number(1.0),
                crate::values::BorderImageWidthDim::Number(1.0),
                crate::values::BorderImageWidthDim::Number(1.0),
                crate::values::BorderImageWidthDim::Number(1.0),
            ],
        }),
        outset: outset.unwrap_or(crate::values::BorderImageOutsetSpec {
            sides: [
                crate::values::BorderImageOutsetDim::Number(0.0),
                crate::values::BorderImageOutsetDim::Number(0.0),
                crate::values::BorderImageOutsetDim::Number(0.0),
                crate::values::BorderImageOutsetDim::Number(0.0),
            ],
        }),
        repeat,
    })
}

use crate::OutlineStyle;

/// Parses CSS `outline-style` keyword.
pub(crate) fn parse_outline_style_kw(tok: &str) -> Option<OutlineStyle> {
    match tok.to_ascii_lowercase().as_str() {
        "none" => Some(OutlineStyle::None),
        "hidden" => Some(OutlineStyle::Hidden),
        "solid" => Some(OutlineStyle::Solid),
        "dashed" => Some(OutlineStyle::Dashed),
        "dotted" => Some(OutlineStyle::Dotted),
        "double" => Some(OutlineStyle::Double),
        _ => None,
    }
}

/// Parses CSS `outline-width` keyword (`thin` / `medium` / `thick`) or length expression.
pub(crate) fn parse_outline_width_expr(tok: &str) -> Option<LengthExpr<OwnedStorage>> {
    match tok.to_ascii_lowercase().as_str() {
        "thin" => Some(LengthExpr::Px(1.0)),
        "medium" => Some(LengthExpr::Px(3.0)),
        "thick" => Some(LengthExpr::Px(5.0)),
        _ => {
            let l = parse_css_length_expr(tok)?;
            if let LengthExpr::Px(px) = l
                && (!px.is_finite() || px < 0.0) {
                    return None;
                }
            Some(l)
        }
    }
}

pub(crate) type ParsedOutlineShorthand = (
    Option<LengthExpr<OwnedStorage>>,
    Option<OutlineStyle>,
    Option<ColorExpr<OwnedStorage>>,
);

/// Parses CSS `outline` shorthand (`<outline-width> || <outline-style> || <outline-color>`).
pub(crate) fn parse_outline_shorthand(raw: &str) -> Option<ParsedOutlineShorthand> {
    let parts = split_css_ws_top(raw.trim());
    if parts.is_empty() || parts.len() > 3 {
        return None;
    }
    let mut width: Option<LengthExpr<OwnedStorage>> = None;
    let mut style: Option<OutlineStyle> = None;
    let mut color: Option<ColorExpr<OwnedStorage>> = None;
    for tok in parts {
        if let Some(st) = parse_outline_style_kw(tok) {
            if style.is_some() {
                return None;
            }
            style = Some(st);
        } else if let Some(w) = parse_outline_width_expr(tok) {
            if width.is_some() {
                return None;
            }
            width = Some(w);
        } else if tok.eq_ignore_ascii_case("invert") {
            if color.is_some() {
                return None;
            }
            color = Some(ColorExpr::CurrentColor { alpha: None });
        } else {
            let c = parse_css_color_expr(tok, None)?;
            if color.is_some() {
                return None;
            }
            color = Some(c);
        }
    }
    Some((width, style, color))
}

/// Parses CSS `list-style-type` value into [`ListStyleTypeSpec<OwnedStorage>`].
/// Distinguishes quoted custom string literals (`'>>'`, `"*"`) from unquoted CSS Counter Styles
/// Level 3 predefined keywords (`lower-alpha`, `decimal-leading-zero`, `square`, etc.), returning
/// `None` for unknown unquoted identifiers so invalid tokens fail cleanly at parse time.
pub(crate) fn parse_list_style_type_spec(raw: &str) -> Option<ListStyleTypeSpec<OwnedStorage>> {
    let t = raw.trim();
    if t.is_empty() {
        return None;
    }
    if let Some(unq) = t
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| t.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
    {
        return Some(ListStyleTypeSpec::Literal(Arc::from(unq)));
    }
    let lower = t.to_ascii_lowercase();
    match lower.as_str() {
        "none" => Some(ListStyleTypeSpec::None),
        "disc" => Some(ListStyleTypeSpec::Disc),
        "decimal" => Some(ListStyleTypeSpec::Decimal),
        _ => {
            crate::values::CounterStyle::from_keyword(&lower)?;
            Some(ListStyleTypeSpec::CounterName(Arc::from(lower.as_str())))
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
            return Some(ScrollbarColorsSpec::Custom {
                thumb,
                track,
                resets_prior: true,
            });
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
