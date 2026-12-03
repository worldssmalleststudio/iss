//! Section 13 interactivity, cursor, scroll/snap, and user-select utility parsers (`#161..#180`).

use crate::color::{parse_color_token, IssColor};
use crate::style::*;
use super::helpers::*;
use super::{ParseError, StyleSink};


fn parse_scrollbar_color_part(rest: &str) -> Option<ScrollbarColorPart> {
    match rest {
        "auto" => Some(ScrollbarColorPart::Auto),
        "inherit" => Some(ScrollbarColorPart::Inherit),
        "current" => Some(ScrollbarColorPart::Current),
        "transparent" => Some(ScrollbarColorPart::Color(IssColor::TRANSPARENT)),
        _ => parse_color_token(rest).map(ScrollbarColorPart::Color),
    }
}

/// Parses all 20 Tailwind CSS v4 Section 13 Interactivity pages (`#161..#180`).
pub(super) fn try_apply_interactivity_token<T: StyleSink + ?Sized>(
    sink: &mut T,
    token: &str,
    raw_token: &str,
) -> Result<bool, ParseError> {
    // Exact keyword tokens across #161..#180
    match token {
        // #162 appearance
        "appearance-none" => {
            sink.push_op(StyleOp::Appearance(Appearance::None));
            return Ok(true);
        }
        "appearance-auto" => {
            sink.push_op(StyleOp::Appearance(Appearance::Auto));
            return Ok(true);
        }
        // #164 color-scheme
        "scheme-normal" => {
            sink.push_op(StyleOp::ColorScheme(ColorScheme::Normal));
            return Ok(true);
        }
        "scheme-dark" => {
            sink.push_op(StyleOp::ColorScheme(ColorScheme::Dark));
            return Ok(true);
        }
        "scheme-light" => {
            sink.push_op(StyleOp::ColorScheme(ColorScheme::Light));
            return Ok(true);
        }
        "scheme-light-dark" => {
            sink.push_op(StyleOp::ColorScheme(ColorScheme::LightDark));
            return Ok(true);
        }
        "scheme-only-dark" => {
            sink.push_op(StyleOp::ColorScheme(ColorScheme::OnlyDark));
            return Ok(true);
        }
        "scheme-only-light" => {
            sink.push_op(StyleOp::ColorScheme(ColorScheme::OnlyLight));
            return Ok(true);
        }
        // #166 field-sizing
        "field-sizing-fixed" => {
            sink.push_op(StyleOp::FieldSizing(FieldSizing::Fixed));
            return Ok(true);
        }
        "field-sizing-content" => {
            sink.push_op(StyleOp::FieldSizing(FieldSizing::Content));
            return Ok(true);
        }
        // #167 pointer-events
        "pointer-events-none" => {
            sink.push_op(StyleOp::PointerEvents(PointerEvents::None));
            return Ok(true);
        }
        "pointer-events-auto" => {
            sink.push_op(StyleOp::PointerEvents(PointerEvents::Auto));
            return Ok(true);
        }
        // #168 resize
        "resize-none" => {
            sink.push_op(StyleOp::Resize(Resize::None));
            return Ok(true);
        }
        "resize" => {
            sink.push_op(StyleOp::Resize(Resize::Both));
            return Ok(true);
        }
        "resize-y" => {
            sink.push_op(StyleOp::Resize(Resize::Vertical));
            return Ok(true);
        }
        "resize-x" => {
            sink.push_op(StyleOp::Resize(Resize::Horizontal));
            return Ok(true);
        }
        // #169 scroll-behavior
        "scroll-auto" => {
            sink.push_op(StyleOp::ScrollBehavior(ScrollBehavior::Auto));
            return Ok(true);
        }
        "scroll-smooth" => {
            sink.push_op(StyleOp::ScrollBehavior(ScrollBehavior::Smooth));
            return Ok(true);
        }
        // #170 scrollbar-color auto
        "scrollbar-color-auto" => {
            sink.push_op(StyleOp::ScrollbarColorAuto);
            return Ok(true);
        }
        // #171 scrollbar-width (Tailwind v4.3)
        "scrollbar-auto" => {
            sink.push_op(StyleOp::ScrollbarWidth(ScrollbarWidth::Auto));
            return Ok(true);
        }
        "scrollbar-thin" => {
            sink.push_op(StyleOp::ScrollbarWidth(ScrollbarWidth::Thin));
            return Ok(true);
        }
        "scrollbar-none" => {
            sink.push_op(StyleOp::ScrollbarWidth(ScrollbarWidth::None));
            return Ok(true);
        }
        // #172 scrollbar-gutter (Tailwind v4.3)
        "scrollbar-gutter-auto" => {
            sink.push_op(StyleOp::ScrollbarGutter(ScrollbarGutter::Auto));
            return Ok(true);
        }
        "scrollbar-gutter-stable" => {
            sink.push_op(StyleOp::ScrollbarGutter(ScrollbarGutter::Stable));
            return Ok(true);
        }
        "scrollbar-gutter-both" | "scrollbar-gutter-both-edges" => {
            sink.push_op(StyleOp::ScrollbarGutter(ScrollbarGutter::StableBothEdges));
            return Ok(true);
        }
        // #175 scroll-snap-align
        "snap-start" => {
            sink.push_op(StyleOp::ScrollSnapAlign(ScrollSnapAlign::Start));
            return Ok(true);
        }
        "snap-end" => {
            sink.push_op(StyleOp::ScrollSnapAlign(ScrollSnapAlign::End));
            return Ok(true);
        }
        "snap-center" => {
            sink.push_op(StyleOp::ScrollSnapAlign(ScrollSnapAlign::Center));
            return Ok(true);
        }
        "snap-align-none" => {
            sink.push_op(StyleOp::ScrollSnapAlign(ScrollSnapAlign::None));
            return Ok(true);
        }
        // #176 scroll-snap-stop
        "snap-normal" => {
            sink.push_op(StyleOp::ScrollSnapStop(ScrollSnapStop::Normal));
            return Ok(true);
        }
        "snap-always" => {
            sink.push_op(StyleOp::ScrollSnapStop(ScrollSnapStop::Always));
            return Ok(true);
        }
        // #177 scroll-snap-type
        "snap-none" => {
            sink.push_op(StyleOp::ScrollSnapType(ScrollSnapType::None));
            return Ok(true);
        }
        "snap-x" => {
            sink.push_op(StyleOp::ScrollSnapType(ScrollSnapType::X));
            return Ok(true);
        }
        "snap-y" => {
            sink.push_op(StyleOp::ScrollSnapType(ScrollSnapType::Y));
            return Ok(true);
        }
        "snap-both" => {
            sink.push_op(StyleOp::ScrollSnapType(ScrollSnapType::Both));
            return Ok(true);
        }
        "snap-mandatory" => {
            sink.push_op(StyleOp::ScrollSnapStrictness(ScrollSnapStrictness::Mandatory));
            return Ok(true);
        }
        "snap-proximity" => {
            sink.push_op(StyleOp::ScrollSnapStrictness(ScrollSnapStrictness::Proximity));
            return Ok(true);
        }
        // #178 touch-action
        "touch-auto" => {
            sink.push_op(StyleOp::TouchAction(TouchAction::AUTO));
            return Ok(true);
        }
        "touch-none" => {
            sink.push_op(StyleOp::TouchAction(TouchAction::NONE));
            return Ok(true);
        }
        "touch-pan-x" => {
            sink.push_op(StyleOp::TouchAction(TouchAction::PAN_X));
            return Ok(true);
        }
        "touch-pan-left" => {
            sink.push_op(StyleOp::TouchAction(TouchAction::PAN_LEFT));
            return Ok(true);
        }
        "touch-pan-right" => {
            sink.push_op(StyleOp::TouchAction(TouchAction::PAN_RIGHT));
            return Ok(true);
        }
        "touch-pan-y" => {
            sink.push_op(StyleOp::TouchAction(TouchAction::PAN_Y));
            return Ok(true);
        }
        "touch-pan-up" => {
            sink.push_op(StyleOp::TouchAction(TouchAction::PAN_UP));
            return Ok(true);
        }
        "touch-pan-down" => {
            sink.push_op(StyleOp::TouchAction(TouchAction::PAN_DOWN));
            return Ok(true);
        }
        "touch-pinch-zoom" => {
            sink.push_op(StyleOp::TouchAction(TouchAction::PINCH_ZOOM));
            return Ok(true);
        }
        "touch-manipulation" => {
            sink.push_op(StyleOp::TouchAction(TouchAction::MANIPULATION));
            return Ok(true);
        }
        // #179 user-select
        "select-none" => {
            sink.push_op(StyleOp::UserSelect(UserSelect::None));
            return Ok(true);
        }
        "select-text" => {
            sink.push_op(StyleOp::UserSelect(UserSelect::Text));
            return Ok(true);
        }
        "select-all" => {
            sink.push_op(StyleOp::UserSelect(UserSelect::All));
            return Ok(true);
        }
        "select-auto" => {
            sink.push_op(StyleOp::UserSelect(UserSelect::Auto));
            return Ok(true);
        }
        // #180 will-change
        "will-change-auto" => {
            sink.push_op(StyleOp::WillChange(WillChange::Auto));
            return Ok(true);
        }
        "will-change-scroll" => {
            sink.push_op(StyleOp::WillChange(WillChange::Scroll));
            return Ok(true);
        }
        "will-change-contents" => {
            sink.push_op(StyleOp::WillChange(WillChange::Contents));
            return Ok(true);
        }
        "will-change-transform" => {
            sink.push_op(StyleOp::WillChange(WillChange::Transform));
            return Ok(true);
        }
        _ => {}
    }

    // #161 accent-color
    if let Some(rest) = token.strip_prefix("accent-") {
        match rest {
            "auto" => {
                sink.push_op(StyleOp::AccentColor(AccentColor::Auto));
                return Ok(true);
            }
            "inherit" => {
                sink.push_op(StyleOp::AccentColor(AccentColor::Inherit));
                return Ok(true);
            }
            "current" => {
                sink.push_op(StyleOp::AccentColor(AccentColor::Current));
                return Ok(true);
            }
            "transparent" => {
                sink.push_op(StyleOp::AccentColor(AccentColor::Color(IssColor::TRANSPARENT)));
                return Ok(true);
            }
            _ => {}
        }
        if let Some(var_name) = rest.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
            let t = var_name.trim();
            if !t.starts_with("--") || t.len() <= 2 {
                return Err(ParseError::unknown(raw_token));
            }
            sink.set_text_str(TextStrSlot::AccentColorCustom, &format!("var({t})"));
            return Ok(true);
        }
        if let Some(color) = parse_color_token(rest) {
            sink.push_op(StyleOp::AccentColor(AccentColor::Color(color)));
            return Ok(true);
        }
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let normalized = inner.replace('_', " ");
            let trimmed = normalized.trim();
            if !trimmed.is_empty() && (trimmed.starts_with("var(") || trimmed.starts_with("color-mix(")) {
                sink.set_text_str(TextStrSlot::AccentColorCustom, trimmed);
                return Ok(true);
            }
        }
        return Err(ParseError::unknown(raw_token));
    }

    // #163 caret-color
    if let Some(rest) = token.strip_prefix("caret-") {
        match rest {
            "auto" => {
                sink.push_op(StyleOp::CaretColor(CaretColor::Auto));
                return Ok(true);
            }
            "inherit" => {
                sink.push_op(StyleOp::CaretColor(CaretColor::Inherit));
                return Ok(true);
            }
            "current" => {
                sink.push_op(StyleOp::CaretColor(CaretColor::Current));
                return Ok(true);
            }
            "transparent" => {
                sink.push_op(StyleOp::CaretColor(CaretColor::Color(IssColor::TRANSPARENT)));
                return Ok(true);
            }
            _ => {}
        }
        if let Some(var_name) = rest.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
            let t = var_name.trim();
            if !t.starts_with("--") || t.len() <= 2 {
                return Err(ParseError::unknown(raw_token));
            }
            sink.set_text_str(TextStrSlot::CaretColorCustom, &format!("var({t})"));
            return Ok(true);
        }
        if let Some(color) = parse_color_token(rest) {
            sink.push_op(StyleOp::CaretColor(CaretColor::Color(color)));
            return Ok(true);
        }
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let normalized = inner.replace('_', " ");
            let trimmed = normalized.trim();
            if !trimmed.is_empty() && (trimmed.starts_with("var(") || trimmed.starts_with("color-mix(")) {
                sink.set_text_str(TextStrSlot::CaretColorCustom, trimmed);
                return Ok(true);
            }
        }
        return Err(ParseError::unknown(raw_token));
    }

    // #165 cursor (all 36 named Tailwind v4 cursor utilities + cursor-[...] + cursor-(--var))
    if let Some(rest) = token.strip_prefix("cursor-") {
        let named = match rest {
            "auto" => Some(Cursor::Auto),
            "default" => Some(Cursor::Default),
            "pointer" => Some(Cursor::Pointer),
            "wait" => Some(Cursor::Wait),
            "text" => Some(Cursor::Text),
            "move" => Some(Cursor::Move),
            "help" => Some(Cursor::Help),
            "not-allowed" => Some(Cursor::NotAllowed),
            "none" => Some(Cursor::None),
            "context-menu" => Some(Cursor::ContextMenu),
            "progress" => Some(Cursor::Progress),
            "cell" => Some(Cursor::Cell),
            "crosshair" => Some(Cursor::Crosshair),
            "vertical-text" => Some(Cursor::VerticalText),
            "alias" => Some(Cursor::Alias),
            "copy" => Some(Cursor::Copy),
            "no-drop" => Some(Cursor::NoDrop),
            "grab" => Some(Cursor::Grab),
            "grabbing" => Some(Cursor::Grabbing),
            "all-scroll" => Some(Cursor::AllScroll),
            "col-resize" => Some(Cursor::ColResize),
            "row-resize" => Some(Cursor::RowResize),
            "n-resize" => Some(Cursor::NResize),
            "e-resize" => Some(Cursor::EResize),
            "s-resize" => Some(Cursor::SResize),
            "w-resize" => Some(Cursor::WResize),
            "ne-resize" => Some(Cursor::NeResize),
            "nw-resize" => Some(Cursor::NwResize),
            "se-resize" => Some(Cursor::SeResize),
            "sw-resize" => Some(Cursor::SwResize),
            "ew-resize" => Some(Cursor::EwResize),
            "ns-resize" => Some(Cursor::NsResize),
            "nesw-resize" => Some(Cursor::NeswResize),
            "nwse-resize" => Some(Cursor::NwseResize),
            "zoom-in" => Some(Cursor::ZoomIn),
            "zoom-out" => Some(Cursor::ZoomOut),
            _ => None,
        };
        if let Some(cur) = named {
            sink.push_op(StyleOp::Cursor(cur));
            return Ok(true);
        }
        if let Some(var_name) = rest.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
            let t = var_name.trim();
            if !t.starts_with("--") || t.len() <= 2 {
                return Err(ParseError::unknown(raw_token));
            }
            sink.set_text_str(TextStrSlot::CursorCustom, &format!("var({t})"));
            return Ok(true);
        }
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let normalized = inner.replace('_', " ");
            let trimmed = normalized.trim();
            if trimmed.is_empty() {
                return Err(ParseError::unknown(raw_token));
            }
            sink.set_text_str(TextStrSlot::CursorCustom, trimmed);
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }

    // #170 scrollbar-color (`scrollbar-thumb-*`, `scrollbar-track-*`, `scrollbar-color-[...]`)
    if let Some(rest) = token.strip_prefix("scrollbar-thumb-") {
        let part = parse_scrollbar_color_part(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::ScrollbarThumb(part));
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("scrollbar-track-") {
        let part = parse_scrollbar_color_part(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::ScrollbarTrack(part));
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("scrollbar-color-") {
        if let Some(var_name) = rest.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
            let t = var_name.trim();
            if !t.starts_with("--") || t.len() <= 2 {
                return Err(ParseError::unknown(raw_token));
            }
            sink.set_text_str(TextStrSlot::ScrollbarColorCustom, &format!("var({t})"));
            return Ok(true);
        }
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let normalized = inner.replace('_', " ");
            let trimmed = normalized.trim();
            if trimmed.is_empty() {
                return Err(ParseError::unknown(raw_token));
            }
            if trimmed == "auto" {
                sink.push_op(StyleOp::ScrollbarColorAuto);
            } else {
                // If two colors are specified (e.g. `[#0ea5e9_#18181b]`), parse both into thumb & track!
                let parts: Vec<&str> = trimmed.split_whitespace().collect();
                if parts.len() == 2 {
                    if let (Some(th), Some(tr)) = (
                        parse_scrollbar_color_part(parts[0]).or_else(|| {
                            parse_color_token(&format!("[{}]", parts[0])).map(ScrollbarColorPart::Color)
                        }),
                        parse_scrollbar_color_part(parts[1]).or_else(|| {
                            parse_color_token(&format!("[{}]", parts[1])).map(ScrollbarColorPart::Color)
                        }),
                    ) {
                        sink.push_op(StyleOp::ScrollbarThumb(th));
                        sink.push_op(StyleOp::ScrollbarTrack(tr));
                        return Ok(true);
                    }
                }
                sink.set_text_str(TextStrSlot::ScrollbarColorCustom, trimmed);
            }
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }

    // #180 will-change-[...] and will-change-(--var)
    if let Some(rest) = token.strip_prefix("will-change-") {
        if let Some(var_name) = rest.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
            let t = var_name.trim();
            if !t.starts_with("--") || t.len() <= 2 {
                return Err(ParseError::unknown(raw_token));
            }
            sink.set_text_str(TextStrSlot::WillChangeCustom, &format!("var({t})"));
            return Ok(true);
        }
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let normalized = inner.replace('_', " ");
            let trimmed = normalized.trim();
            if trimmed.is_empty() {
                return Err(ParseError::unknown(raw_token));
            }
            match trimmed {
                "auto" => sink.push_op(StyleOp::WillChange(WillChange::Auto)),
                "scroll-position" => sink.push_op(StyleOp::WillChange(WillChange::Scroll)),
                "contents" => sink.push_op(StyleOp::WillChange(WillChange::Contents)),
                "transform" => sink.push_op(StyleOp::WillChange(WillChange::Transform)),
                _ => sink.set_text_str(TextStrSlot::WillChangeCustom, trimmed),
            }
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }

    // #173 scroll-margin (supports negative `-scroll-m-*`, logical `ms`/`me`/`mbs`/`mbe`, arbitrary `[...]`)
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
        let px = parse_signed_spacing_value(rest, neg).ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::ScrollMargin { mask, px });
        return Ok(true);
    }

    // #174 scroll-padding (non-negative, logical `ps`/`pe`/`pbs`/`pbe`, arbitrary `[...]`)
    if !neg {
        if let Some(after) = token.strip_prefix("scroll-p") {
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
            sink.push_op(StyleOp::ScrollPadding { mask, px });
            return Ok(true);
        }
    }

    Ok(false)
}
