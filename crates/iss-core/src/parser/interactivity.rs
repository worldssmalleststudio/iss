//! Section 13 interactivity, cursor, scroll/snap, and user-select utility parsers (`#161..#180`).

use crate::color::{parse_color_token, IssColor};
use crate::schema::PropValue;
use crate::storage::OwnedStorage;
use crate::style::spec::DirMask;
use crate::style::*;
use crate::token::TokenRef;
use crate::values::{
    ColorExpr, ColorOrAuto, CompositorHint, CursorSpec, LengthExpr, ScrollbarColorsSpec,
};
use super::helpers::*;
use super::spec_ast::{
    parse_css_color_expr, parse_cursor_spec, parse_scrollbar_colors_spec, parse_will_change_hint,
};
use super::{ParseError, StyleSink};

fn parse_scrollbar_color_expr(rest: &str) -> Option<ColorExpr<OwnedStorage>> {
    match rest {
        "inherit" => Some(ColorExpr::Inherit),
        "current" => Some(ColorExpr::CurrentColor { alpha: None }),
        "transparent" => Some(ColorExpr::Solid(IssColor::TRANSPARENT)),
        _ => parse_color_token(rest).map(ColorExpr::Solid),
    }
}

pub(super) fn push_scroll_margin<T: StyleSink + ?Sized>(sink: &mut T, mask: u8, px: f32) {
    push_scroll_margin_ordered(sink, mask, px, false);
}

/// Like [`push_scroll_margin`]; `shorthand` forces `PropertyOrder::SCROLL_MARGIN_ALL` so every side of
/// an authored multi-value `scroll-margin` shorthand shares the shorthand cascade tier.
pub(super) fn push_scroll_margin_ordered<T: StyleSink + ?Sized>(
    sink: &mut T,
    mask: u8,
    px: f32,
    shorthand: bool,
) {
    let val = LengthExpr::Px(px);
    if (mask & 0x10) != 0 {
        sink.push_prop(
            PropValue::ScrollMarginLeft(val.clone()),
            DirMask::Ltr,
            PropertyOrder::SCROLL_MARGIN_SIDE,
        );
        sink.push_prop(
            PropValue::ScrollMarginRight(val),
            DirMask::Rtl,
            PropertyOrder::SCROLL_MARGIN_SIDE,
        );
        return;
    }
    if (mask & 0x20) != 0 {
        sink.push_prop(
            PropValue::ScrollMarginRight(val.clone()),
            DirMask::Ltr,
            PropertyOrder::SCROLL_MARGIN_SIDE,
        );
        sink.push_prop(
            PropValue::ScrollMarginLeft(val),
            DirMask::Rtl,
            PropertyOrder::SCROLL_MARGIN_SIDE,
        );
        return;
    }
    let order = if shorthand {
        PropertyOrder::SCROLL_MARGIN_ALL
    } else {
        match (mask & 0b1111).count_ones() {
            4 => PropertyOrder::SCROLL_MARGIN_ALL,
            2 => PropertyOrder::SCROLL_MARGIN_AXIS,
            _ => PropertyOrder::SCROLL_MARGIN_SIDE,
        }
    };
    if (mask & 0b0001) != 0 {
        sink.push_base_order(PropValue::ScrollMarginTop(val.clone()), order);
    }
    if (mask & 0b0010) != 0 {
        sink.push_base_order(PropValue::ScrollMarginRight(val.clone()), order);
    }
    if (mask & 0b0100) != 0 {
        sink.push_base_order(PropValue::ScrollMarginBottom(val.clone()), order);
    }
    if (mask & 0b1000) != 0 {
        sink.push_base_order(PropValue::ScrollMarginLeft(val), order);
    }
}

pub(super) fn push_scroll_padding<T: StyleSink + ?Sized>(sink: &mut T, mask: u8, px: f32) {
    push_scroll_padding_ordered(sink, mask, px, false);
}

/// Like [`push_scroll_padding`]; `shorthand` forces `PropertyOrder::SCROLL_PADDING_ALL` so every side of
/// an authored multi-value `scroll-padding` shorthand shares the shorthand cascade tier.
pub(super) fn push_scroll_padding_ordered<T: StyleSink + ?Sized>(
    sink: &mut T,
    mask: u8,
    px: f32,
    shorthand: bool,
) {
    let val = LengthExpr::Px(px);
    if (mask & 0x10) != 0 {
        sink.push_prop(
            PropValue::ScrollPaddingLeft(val.clone()),
            DirMask::Ltr,
            PropertyOrder::SCROLL_PADDING_SIDE,
        );
        sink.push_prop(
            PropValue::ScrollPaddingRight(val),
            DirMask::Rtl,
            PropertyOrder::SCROLL_PADDING_SIDE,
        );
        return;
    }
    if (mask & 0x20) != 0 {
        sink.push_prop(
            PropValue::ScrollPaddingRight(val.clone()),
            DirMask::Ltr,
            PropertyOrder::SCROLL_PADDING_SIDE,
        );
        sink.push_prop(
            PropValue::ScrollPaddingLeft(val),
            DirMask::Rtl,
            PropertyOrder::SCROLL_PADDING_SIDE,
        );
        return;
    }
    let order = if shorthand {
        PropertyOrder::SCROLL_PADDING_ALL
    } else {
        match (mask & 0b1111).count_ones() {
            4 => PropertyOrder::SCROLL_PADDING_ALL,
            2 => PropertyOrder::SCROLL_PADDING_AXIS,
            _ => PropertyOrder::SCROLL_PADDING_SIDE,
        }
    };
    if (mask & 0b0001) != 0 {
        sink.push_base_order(PropValue::ScrollPaddingTop(val.clone()), order);
    }
    if (mask & 0b0010) != 0 {
        sink.push_base_order(PropValue::ScrollPaddingRight(val.clone()), order);
    }
    if (mask & 0b0100) != 0 {
        sink.push_base_order(PropValue::ScrollPaddingBottom(val.clone()), order);
    }
    if (mask & 0b1000) != 0 {
        sink.push_base_order(PropValue::ScrollPaddingLeft(val), order);
    }
}

/// Parses all 20 Tailwind CSS v4 Section 13 Interactivity pages (`#161..#180`).
pub(super) fn try_apply_interactivity_token<T: StyleSink + ?Sized>(
    sink: &mut T,
    token: &str,
    raw_token: &str,
) -> Result<bool, ParseError> {
    match token {
        "appearance-none" => {
            sink.push_base(PropValue::Appearance(Appearance::None));
            return Ok(true);
        }
        "appearance-auto" => {
            sink.push_base(PropValue::Appearance(Appearance::Auto));
            return Ok(true);
        }
        "scheme-normal" => {
            sink.push_base(PropValue::ColorScheme(ColorScheme::Normal));
            return Ok(true);
        }
        "scheme-dark" => {
            sink.push_base(PropValue::ColorScheme(ColorScheme::Dark));
            return Ok(true);
        }
        "scheme-light" => {
            sink.push_base(PropValue::ColorScheme(ColorScheme::Light));
            return Ok(true);
        }
        "scheme-light-dark" => {
            sink.push_base(PropValue::ColorScheme(ColorScheme::LightDark));
            return Ok(true);
        }
        "scheme-only-dark" => {
            sink.push_base(PropValue::ColorScheme(ColorScheme::OnlyDark));
            return Ok(true);
        }
        "scheme-only-light" => {
            sink.push_base(PropValue::ColorScheme(ColorScheme::OnlyLight));
            return Ok(true);
        }
        "field-sizing-fixed" => {
            sink.push_base(PropValue::FieldSizing(FieldSizing::Fixed));
            return Ok(true);
        }
        "field-sizing-content" => {
            sink.push_base(PropValue::FieldSizing(FieldSizing::Content));
            return Ok(true);
        }
        "pointer-events-none" => {
            sink.push_base(PropValue::PointerEvents(PointerEvents::None));
            return Ok(true);
        }
        "pointer-events-auto" => {
            sink.push_base(PropValue::PointerEvents(PointerEvents::Auto));
            return Ok(true);
        }
        "resize-none" => {
            sink.push_base(PropValue::Resize(Resize::None));
            return Ok(true);
        }
        "resize" => {
            sink.push_base(PropValue::Resize(Resize::Both));
            return Ok(true);
        }
        "resize-y" => {
            sink.push_base(PropValue::Resize(Resize::Vertical));
            return Ok(true);
        }
        "resize-x" => {
            sink.push_base(PropValue::Resize(Resize::Horizontal));
            return Ok(true);
        }
        "scroll-auto" => {
            sink.push_base(PropValue::ScrollBehavior(ScrollBehavior::Auto));
            return Ok(true);
        }
        "scroll-smooth" => {
            sink.push_base(PropValue::ScrollBehavior(ScrollBehavior::Smooth));
            return Ok(true);
        }
        "scrollbar-color-auto" => {
            sink.push_base(PropValue::ScrollbarColor(crate::storage::RefSpec::new(
                ScrollbarColorsSpec::Auto,
            )));
            return Ok(true);
        }
        "scrollbar-auto" => {
            sink.push_base(PropValue::ScrollbarWidth(ScrollbarWidth::Auto));
            return Ok(true);
        }
        "scrollbar-thin" => {
            sink.push_base(PropValue::ScrollbarWidth(ScrollbarWidth::Thin));
            return Ok(true);
        }
        "scrollbar-none" => {
            sink.push_base(PropValue::ScrollbarWidth(ScrollbarWidth::None));
            return Ok(true);
        }
        "scrollbar-gutter-auto" => {
            sink.push_base(PropValue::ScrollbarGutter(ScrollbarGutter::Auto));
            return Ok(true);
        }
        "scrollbar-gutter-stable" => {
            sink.push_base(PropValue::ScrollbarGutter(ScrollbarGutter::Stable));
            return Ok(true);
        }
        "scrollbar-gutter-both" | "scrollbar-gutter-both-edges" => {
            sink.push_base(PropValue::ScrollbarGutter(ScrollbarGutter::StableBothEdges));
            return Ok(true);
        }
        "snap-start" => {
            sink.push_base(PropValue::ScrollSnapAlign(ScrollSnapAlign::Start));
            return Ok(true);
        }
        "snap-end" => {
            sink.push_base(PropValue::ScrollSnapAlign(ScrollSnapAlign::End));
            return Ok(true);
        }
        "snap-center" => {
            sink.push_base(PropValue::ScrollSnapAlign(ScrollSnapAlign::Center));
            return Ok(true);
        }
        "snap-align-none" => {
            sink.push_base(PropValue::ScrollSnapAlign(ScrollSnapAlign::None));
            return Ok(true);
        }
        "snap-normal" => {
            sink.push_base(PropValue::ScrollSnapStop(ScrollSnapStop::Normal));
            return Ok(true);
        }
        "snap-always" => {
            sink.push_base(PropValue::ScrollSnapStop(ScrollSnapStop::Always));
            return Ok(true);
        }
        "snap-none" => {
            sink.push_base(PropValue::ScrollSnapType(ScrollSnapType::None));
            return Ok(true);
        }
        "snap-x" => {
            sink.push_base(PropValue::ScrollSnapType(ScrollSnapType::X));
            return Ok(true);
        }
        "snap-y" => {
            sink.push_base(PropValue::ScrollSnapType(ScrollSnapType::Y));
            return Ok(true);
        }
        "snap-both" => {
            sink.push_base(PropValue::ScrollSnapType(ScrollSnapType::Both));
            return Ok(true);
        }
        "snap-mandatory" => {
            sink.push_base(PropValue::ScrollSnapStrictness(ScrollSnapStrictness::Mandatory));
            return Ok(true);
        }
        "snap-proximity" => {
            sink.push_base(PropValue::ScrollSnapStrictness(ScrollSnapStrictness::Proximity));
            return Ok(true);
        }
        "touch-auto" => {
            sink.push_base(PropValue::TouchAction(TouchAction::AUTO));
            return Ok(true);
        }
        "touch-none" => {
            sink.push_base(PropValue::TouchAction(TouchAction::NONE));
            return Ok(true);
        }
        "touch-pan-x" => {
            sink.push_base(PropValue::TouchAction(TouchAction::PAN_X));
            return Ok(true);
        }
        "touch-pan-left" => {
            sink.push_base(PropValue::TouchAction(TouchAction::PAN_LEFT));
            return Ok(true);
        }
        "touch-pan-right" => {
            sink.push_base(PropValue::TouchAction(TouchAction::PAN_RIGHT));
            return Ok(true);
        }
        "touch-pan-y" => {
            sink.push_base(PropValue::TouchAction(TouchAction::PAN_Y));
            return Ok(true);
        }
        "touch-pan-up" => {
            sink.push_base(PropValue::TouchAction(TouchAction::PAN_UP));
            return Ok(true);
        }
        "touch-pan-down" => {
            sink.push_base(PropValue::TouchAction(TouchAction::PAN_DOWN));
            return Ok(true);
        }
        "touch-pinch-zoom" => {
            sink.push_base(PropValue::TouchAction(TouchAction::PINCH_ZOOM));
            return Ok(true);
        }
        "touch-manipulation" => {
            sink.push_base(PropValue::TouchAction(TouchAction::MANIPULATION));
            return Ok(true);
        }
        "select-none" => {
            sink.push_base(PropValue::UserSelect(UserSelect::None));
            return Ok(true);
        }
        "select-text" => {
            sink.push_base(PropValue::UserSelect(UserSelect::Text));
            return Ok(true);
        }
        "select-all" => {
            sink.push_base(PropValue::UserSelect(UserSelect::All));
            return Ok(true);
        }
        "select-auto" => {
            sink.push_base(PropValue::UserSelect(UserSelect::Auto));
            return Ok(true);
        }
        "will-change-auto" => {
            sink.set_compositor_hint(CompositorHint::AUTO);
            return Ok(true);
        }
        "will-change-scroll" => {
            sink.set_compositor_hint(CompositorHint::WILL_CHANGE_SCROLL);
            return Ok(true);
        }
        "will-change-contents" => {
            sink.set_compositor_hint(CompositorHint::WILL_CHANGE_CONTENTS);
            return Ok(true);
        }
        "will-change-transform" => {
            sink.set_compositor_hint(CompositorHint::WILL_CHANGE_TRANSFORM);
            return Ok(true);
        }
        _ => {}
    }

    // #161 accent-color
    if let Some(rest) = token.strip_prefix("accent-") {
        match rest {
            "auto" => {
                sink.push_base(PropValue::AccentColor(ColorOrAuto::Auto));
                return Ok(true);
            }
            "inherit" => {
                sink.push_base(PropValue::AccentColor(ColorOrAuto::Color(ColorExpr::Inherit)));
                return Ok(true);
            }
            "current" => {
                sink.push_base(PropValue::AccentColor(ColorOrAuto::Color(
                    ColorExpr::CurrentColor { alpha: None },
                )));
                return Ok(true);
            }
            "transparent" => {
                sink.push_base(PropValue::AccentColor(ColorOrAuto::Color(
                    ColorExpr::Solid(IssColor::TRANSPARENT),
                )));
                return Ok(true);
            }
            _ => {}
        }
        if let Some(var_name) = rest.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
            let t = var_name.trim();
            if !t.starts_with("--") || t.len() <= 2 {
                return Err(ParseError::unknown(raw_token));
            }
            sink.push_base(PropValue::AccentColor(ColorOrAuto::Color(ColorExpr::Token {
                token: TokenRef::from_owned_name(t),
                alpha: None,
                fallback: None,
            })));
            return Ok(true);
        }
        if let Some(color) = parse_color_token(rest) {
            sink.push_base(PropValue::AccentColor(ColorOrAuto::Color(ColorExpr::Solid(
                color,
            ))));
            return Ok(true);
        }
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let normalized = inner.replace('_', " ");
            if let Some(expr) = parse_css_color_expr(normalized.trim(), None) {
                sink.push_base(PropValue::AccentColor(ColorOrAuto::Color(expr)));
                return Ok(true);
            }
        }
        return Err(ParseError::unknown(raw_token));
    }

    // #163 caret-color
    if let Some(rest) = token.strip_prefix("caret-") {
        match rest {
            "auto" => {
                sink.push_base(PropValue::CaretColor(ColorOrAuto::Auto));
                return Ok(true);
            }
            "inherit" => {
                sink.push_base(PropValue::CaretColor(ColorOrAuto::Color(ColorExpr::Inherit)));
                return Ok(true);
            }
            "current" => {
                sink.push_base(PropValue::CaretColor(ColorOrAuto::Color(
                    ColorExpr::CurrentColor { alpha: None },
                )));
                return Ok(true);
            }
            "transparent" => {
                sink.push_base(PropValue::CaretColor(ColorOrAuto::Color(ColorExpr::Solid(
                    IssColor::TRANSPARENT,
                ))));
                return Ok(true);
            }
            _ => {}
        }
        if let Some(var_name) = rest.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
            let t = var_name.trim();
            if !t.starts_with("--") || t.len() <= 2 {
                return Err(ParseError::unknown(raw_token));
            }
            sink.push_base(PropValue::CaretColor(ColorOrAuto::Color(ColorExpr::Token {
                token: TokenRef::from_owned_name(t),
                alpha: None,
                fallback: None,
            })));
            return Ok(true);
        }
        if let Some(color) = parse_color_token(rest) {
            sink.push_base(PropValue::CaretColor(ColorOrAuto::Color(ColorExpr::Solid(
                color,
            ))));
            return Ok(true);
        }
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let normalized = inner.replace('_', " ");
            if let Some(expr) = parse_css_color_expr(normalized.trim(), None) {
                sink.push_base(PropValue::CaretColor(ColorOrAuto::Color(expr)));
                return Ok(true);
            }
        }
        return Err(ParseError::unknown(raw_token));
    }

    // #165 cursor
    if let Some(rest) = token.strip_prefix("cursor-") {
        if let Some(spec) = parse_cursor_spec(rest) {
            sink.push_base(PropValue::Cursor(spec));
            return Ok(true);
        }
        if let Some(var_name) = rest.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
            let t = var_name.trim();
            if !t.starts_with("--") || t.len() <= 2 {
                return Err(ParseError::unknown(raw_token));
            }
            sink.push_base(PropValue::Cursor(CursorSpec::Keyword(Cursor::Auto)));
            return Ok(true);
        }
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let normalized = inner.replace('_', " ");
            let spec = parse_cursor_spec(normalized.trim())
                .ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.push_base(PropValue::Cursor(spec));
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }

    // #170 scrollbar-color
    if let Some(rest) = token.strip_prefix("scrollbar-thumb-") {
        if rest == "auto" {
            sink.push_base(PropValue::ScrollbarColor(crate::storage::RefSpec::new(
                ScrollbarColorsSpec::Auto,
            )));
            return Ok(true);
        }
        let expr = parse_scrollbar_color_expr(rest)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_base(PropValue::ScrollbarColor(crate::storage::RefSpec::new(
            ScrollbarColorsSpec::Custom {
                thumb: Some(expr),
                track: None,
                resets_prior: false,
            },
        )));
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("scrollbar-track-") {
        if rest == "auto" {
            sink.push_base(PropValue::ScrollbarColor(crate::storage::RefSpec::new(
                ScrollbarColorsSpec::Auto,
            )));
            return Ok(true);
        }
        let expr = parse_scrollbar_color_expr(rest)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_base(PropValue::ScrollbarColor(crate::storage::RefSpec::new(
            ScrollbarColorsSpec::Custom {
                thumb: None,
                track: Some(expr),
                resets_prior: false,
            },
        )));
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("scrollbar-color-") {
        if let Some(var_name) = rest.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
            let t = var_name.trim();
            if !t.starts_with("--") || t.len() <= 2 {
                return Err(ParseError::unknown(raw_token));
            }
            sink.push_base(PropValue::ScrollbarColor(crate::storage::RefSpec::new(
                ScrollbarColorsSpec::Custom {
                    thumb: Some(ColorExpr::Token {
                        token: TokenRef::from_owned_name(t),
                        alpha: None,
                        fallback: None,
                    }),
                    track: None,
                    resets_prior: false,
                },
            )));
            return Ok(true);
        }
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let normalized = inner.replace('_', " ");
            let spec = parse_scrollbar_colors_spec(normalized.trim())
                .ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.push_base(PropValue::ScrollbarColor(crate::storage::RefSpec::new(
                spec,
            )));
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }

    // #180 will-change
    if let Some(rest) = token.strip_prefix("will-change-") {
        if let Some(var_name) = rest.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
            let t = var_name.trim();
            if !t.starts_with("--") || t.len() <= 2 {
                return Err(ParseError::unknown(raw_token));
            }
            sink.set_compositor_hint(CompositorHint::FORCE_LAYER);
            return Ok(true);
        }
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let normalized = inner.replace('_', " ");
            let trimmed = normalized.trim();
            if trimmed.is_empty() {
                return Err(ParseError::unknown(raw_token));
            }
            sink.set_compositor_hint(parse_will_change_hint(trimmed));
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }

    // #173 scroll-margin
    let (neg, stok) = match token.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, token),
    };
    if let Some(after) = stok.strip_prefix("scroll-m") {
        let (mask, rest) = if let Some(r) = after.strip_prefix('-') {
            (0b1111u8, r)
        } else if let Some(r) = after.strip_prefix("x-") {
            (0b1010u8, r)
        } else if let Some(r) = after.strip_prefix("y-") {
            (0b0101u8, r)
        } else if let Some(r) = after.strip_prefix("t-") {
            (0b0001u8, r)
        } else if let Some(r) = after.strip_prefix("r-") {
            (0b0010u8, r)
        } else if let Some(r) = after.strip_prefix("b-") {
            (0b0100u8, r)
        } else if let Some(r) = after.strip_prefix("l-") {
            (0b1000u8, r)
        } else if let Some(r) = after.strip_prefix("s-") {
            (0x10 | 0b1000u8, r)
        } else if let Some(r) = after.strip_prefix("e-") {
            (0x20 | 0b0010u8, r)
        } else if let Some(r) = after.strip_prefix("bs-") {
            (0b0001u8, r)
        } else if let Some(r) = after.strip_prefix("be-") {
            (0b0100u8, r)
        } else {
            return Err(ParseError::unknown(raw_token));
        };
        let px = parse_signed_spacing_value(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        push_scroll_margin(sink, mask, px);
        return Ok(true);
    }

    // #174 scroll-padding
    if !neg
        && let Some(after) = token.strip_prefix("scroll-p") {
            let (mask, rest) = if let Some(r) = after.strip_prefix('-') {
                (0b1111u8, r)
            } else if let Some(r) = after.strip_prefix("x-") {
                (0b1010u8, r)
            } else if let Some(r) = after.strip_prefix("y-") {
                (0b0101u8, r)
            } else if let Some(r) = after.strip_prefix("t-") {
                (0b0001u8, r)
            } else if let Some(r) = after.strip_prefix("r-") {
                (0b0010u8, r)
            } else if let Some(r) = after.strip_prefix("b-") {
                (0b0100u8, r)
            } else if let Some(r) = after.strip_prefix("l-") {
                (0b1000u8, r)
            } else if let Some(r) = after.strip_prefix("s-") {
                (0x10 | 0b1000u8, r)
            } else if let Some(r) = after.strip_prefix("e-") {
                (0x20 | 0b0010u8, r)
            } else if let Some(r) = after.strip_prefix("bs-") {
                (0b0001u8, r)
            } else if let Some(r) = after.strip_prefix("be-") {
                (0b0100u8, r)
            } else {
                return Err(ParseError::unknown(raw_token));
            };
            let px = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
            push_scroll_padding(sink, mask, px);
            return Ok(true);
        }

    Ok(false)
}
