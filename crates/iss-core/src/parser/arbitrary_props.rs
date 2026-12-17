//! Tailwind CSS v4 arbitrary CSS property utilities (`[prop:val]`) and scoped CSS custom
//! property declarations (`[--side-w:216px]`, `data-collapsed:[--side-w:56px]`,
//! `[--pad:clamp(24px,3.4vw,56px)]`, `[--pass:rgb(255_255_255/0.74)]`, `[clip-path:polygon(...)]`,
//! `[backdrop-filter:invert(90%)_sepia(85%)_hue-rotate(150deg)_blur(4px)]`).
//!
//! Gate (a): every `[prop:val]` either parses into a schema-registered `PropValue<OwnedStorage>`
//! or `TokenRule<OwnedStorage>` or emits a strict `ParseError` (`compile_error!` in `tw!()`).

use std::sync::Arc;

use crate::schema::PropValue;
use crate::style::*;
use crate::token::TokenRef;
use crate::values::{
    ContainerNameSpec, LengthExpr, OffsetExpr, SizeExpr,
};
use super::helpers::levenshtein_bounded;
use super::spec_ast::*;
use super::typography::decode_tailwind_arbitrary_str;
use super::{ParseError, StyleSink};

const SUPPORTED_ARBITRARY_PROPS: &[&str] = &[
    "-webkit-line-clamp",
    "accent-color",
    "align-content",
    "align-items",
    "align-self",
    "animation",
    "appearance",
    "aspect-ratio",
    "backdrop-filter",
    "backface-visibility",
    "background",
    "background-blend-mode",
    "background-clip",
    "background-color",
    "background-image",
    "background-origin",
    "background-position",
    "background-repeat",
    "background-size",
    "block-size",
    "border-bottom-style",
    "border-collapse",
    "border-color",
    "border-image",
    "border-image-outset",
    "border-image-repeat",
    "border-image-slice",
    "border-image-source",
    "border-image-width",
    "border-left-style",
    "border-radius",
    "border-right-style",
    "border-spacing",
    "border-style",
    "border-top-style",
    "box-decoration-break",
    "box-shadow",
    "box-sizing",
    "caption-side",
    "caret-color",
    "clear",
    "clip-path",
    "color",
    "color-scheme",
    "column-count",
    "column-fill",
    "column-gap",
    "column-rule",
    "column-rule-color",
    "column-rule-style",
    "column-rule-width",
    "column-span",
    "column-width",
    "columns",
    "container-name",
    "container-type",
    "content",
    "cursor",
    "direction",
    "filter",
    "flex-basis",
    "flex-flow",
    "flex-grow",
    "flex-shrink",
    "flex-wrap",
    "float",
    "font-feature-settings",
    "gap",
    "grid-auto-columns",
    "grid-auto-flow",
    "grid-auto-rows",
    "grid-column",
    "grid-column-end",
    "grid-column-start",
    "grid-row",
    "grid-row-end",
    "grid-row-start",
    "grid-template-columns",
    "grid-template-rows",
    "height",
    "hyphens",
    "inline-size",
    "inset-block-end",
    "inset-block-start",
    "inset-inline-end",
    "inset-inline-start",
    "isolation",
    "justify-content",
    "justify-items",
    "justify-self",
    "letter-spacing",
    "line-clamp",
    "list-style-image",
    "list-style-position",
    "list-style-type",
    "margin",
    "margin-block-end",
    "margin-block-start",
    "margin-inline-end",
    "margin-inline-start",
    "mask",
    "mask-clip",
    "mask-composite",
    "mask-image",
    "mask-mode",
    "mask-origin",
    "mask-position",
    "mask-repeat",
    "mask-size",
    "max-block-size",
    "max-height",
    "max-inline-size",
    "max-width",
    "min-block-size",
    "min-height",
    "min-inline-size",
    "min-width",
    "object-fit",
    "object-position",
    "opacity",
    "order",
    "outline",
    "outline-color",
    "outline-offset",
    "outline-style",
    "outline-width",
    "overflow",
    "overflow-clip-margin",
    "overflow-wrap",
    "overflow-x",
    "overflow-y",
    "padding",
    "padding-block-end",
    "padding-block-start",
    "padding-inline-end",
    "padding-inline-start",
    "perspective",
    "perspective-origin",
    "place-content",
    "place-items",
    "place-self",
    "pointer-events",
    "scroll-margin",
    "scroll-margin-block",
    "scroll-margin-block-end",
    "scroll-margin-block-start",
    "scroll-margin-bottom",
    "scroll-margin-inline",
    "scroll-margin-inline-end",
    "scroll-margin-inline-start",
    "scroll-margin-left",
    "scroll-margin-right",
    "scroll-margin-top",
    "scroll-padding",
    "scroll-padding-block",
    "scroll-padding-block-end",
    "scroll-padding-block-start",
    "scroll-padding-bottom",
    "scroll-padding-inline",
    "scroll-padding-inline-end",
    "scroll-padding-inline-start",
    "scroll-padding-left",
    "scroll-padding-right",
    "scroll-padding-top",
    "scroll-snap-align",
    "scroll-snap-stop",
    "scroll-snap-type",
    "scrollbar-color",
    "scrollbar-gutter",
    "scrollbar-width",
    "shape-outside",
    "table-layout",
    "text-decoration",
    "text-decoration-color",
    "text-decoration-line",
    "text-decoration-skip-ink",
    "text-decoration-style",
    "text-decoration-thickness",
    "text-indent",
    "text-orientation",
    "text-overflow",
    "text-shadow",
    "text-underline-offset",
    "text-wrap",
    "transform",
    "transform-origin",
    "transform-style",
    "transition-delay",
    "transition-duration",
    "transition-property",
    "transition-timing-function",
    "user-select",
    "vertical-align",
    "visibility",
    "white-space",
    "width",
    "will-change",
    "word-break",
    "word-spacing",
    "writing-mode",
    "z-index",
];

fn suggest_utility_for_css_prop(prop: &str) -> Option<&'static str> {
    match prop {
        "display" => Some("use Tailwind display utilities like 'flex', 'grid', 'block', 'inline-flex', or 'hidden'"),
        "flex-direction" => Some("use 'flex-row', 'flex-col', 'flex-row-reverse', or 'flex-col-reverse'"),
        "position" => Some("use 'relative', 'absolute', 'fixed', 'sticky', or 'static'"),
        "font-size" => Some("use 'text-sm', 'text-base', or arbitrary 'text-[14px]'"),
        "font-weight" => Some("use 'font-medium', 'font-semibold', 'font-bold', or 'font-[600]'"),
        "font-family" => Some("use 'font-sans', 'font-mono', or arbitrary 'font-[Inter]'"),
        "line-height" => Some("use 'leading-none', 'leading-normal', or arbitrary 'leading-[1.5]'"),
        "text-align" => Some("use 'text-left', 'text-center', 'text-right', or 'text-justify'"),
        "border-width" => Some("use 'border', 'border-2', or arbitrary 'border-[1.5px]'"),
        "padding-top" | "padding-right" | "padding-bottom" | "padding-left" => {
            Some("use side padding utilities 'pt-[...]', 'pr-[...]', 'pb-[...]', or 'pl-[...]'")
        }
        "margin-top" | "margin-right" | "margin-bottom" | "margin-left" => {
            Some("use side margin utilities 'mt-[...]', 'mr-[...]', 'mb-[...]', or 'ml-[...]'")
        }
        "top" | "right" | "bottom" | "left" => {
            Some("use inset utilities 'top-[...]', 'right-[...]', 'bottom-[...]', or 'left-[...]'")
        }
        "mix-blend-mode" => Some("use 'mix-blend-multiply', 'mix-blend-screen', 'mix-blend-difference', etc."),
        _ => None,
    }
}

fn unknown_arbitrary_prop_error(raw_token: &str, prop: &str, raw_val: &str) -> ParseError {
    let max_d = if prop.len() <= 4 { 1 } else { 2 };
    let mut best: Option<(&str, usize)> = None;
    for &cand in SUPPORTED_ARBITRARY_PROPS {
        if let Some(d) = levenshtein_bounded(prop, cand, max_d)
            && best.is_none_or(|(_, bd)| d < bd) {
                best = Some((cand, d));
            }
    }
    if let Some((cand, _)) = best {
        return ParseError::invalid(
            raw_token,
            &format!("unknown CSS property '{prop}' (did you mean '[{cand}:{raw_val}]'?)"),
        );
    }
    if let Some(util_hint) = suggest_utility_for_css_prop(prop) {
        return ParseError::invalid(
            raw_token,
            &format!("unsupported arbitrary CSS property '{prop}' (hint: {util_hint})"),
        );
    }
    ParseError::invalid(
        raw_token,
        &format!(
            "unregistered CSS property '{prop}' (hint: declare a custom property with '[--{prop}:{raw_val}]' or use a schema-registered property like clip-path, backdrop-filter, filter, background-image, mask-image, transform, box-shadow)"
        ),
    )
}

fn invalid_arbitrary_val_error(
    raw_token: &str,
    prop: &str,
    val: &str,
    expected: &str,
) -> ParseError {
    ParseError::invalid(
        raw_token,
        &format!("invalid value '{val}' for CSS property '{prop}' (hint: expected {expected})"),
    )
}

fn split_top_level_whitespace(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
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
                    parts.push(&s[st..i]);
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
        parts.push(&s[st..]);
    }
    parts
}

fn split_top_level_prop_colon(s: &str) -> Option<(&str, &str)> {
    let mut depth = 0i32;
    let mut quote: Option<u8> = None;
    for (idx, b) in s.bytes().enumerate() {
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
            b':' if depth == 0 => return Some((s[..idx].trim(), s[idx + 1..].trim())),
            _ => {}
        }
    }
    None
}

fn is_valid_css_prop_ident(prop: &str) -> bool {
    !prop.is_empty()
        && prop
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && prop.bytes().any(|b| b.is_ascii_lowercase())
}

fn is_valid_custom_prop_name(prop: &str) -> bool {
    let Some(rest) = prop.strip_prefix("--") else {
        return false;
    };
    !rest.is_empty()
        && rest
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Splits a CSS 1-or-2-value alignment shorthand (preserving `safe <pos>` / `unsafe <pos>` /
/// `first baseline` / `last baseline` pairs as a single axis token).
fn split_alignment_shorthand(val: &str) -> Option<(&str, Option<&str>)> {
    let trimmed = val.trim();
    if trimmed.is_empty() {
        return None;
    }
    let words: Vec<(usize, usize, &str)> = {
        let mut out = Vec::new();
        let mut start = None;
        for (i, ch) in trimmed.char_indices() {
            if ch.is_ascii_whitespace() {
                if let Some(st) = start.take() {
                    out.push((st, i, &trimmed[st..i]));
                }
            } else if start.is_none() {
                start = Some(i);
            }
        }
        if let Some(st) = start {
            out.push((st, trimmed.len(), &trimmed[st..]));
        }
        out
    };
    if words.is_empty() {
        return None;
    }
    let is_prefix = |w: &str| {
        w.eq_ignore_ascii_case("safe")
            || w.eq_ignore_ascii_case("unsafe")
            || w.eq_ignore_ascii_case("first")
            || w.eq_ignore_ascii_case("last")
    };
    let first_end_idx = if is_prefix(words[0].2) {
        if words.len() < 2 {
            return None;
        }
        1
    } else {
        0
    };
    let first = &trimmed[words[0].0..words[first_end_idx].1];
    let rest_start = first_end_idx + 1;
    if rest_start >= words.len() {
        return Some((first, None));
    }
    let second_end_idx = if is_prefix(words[rest_start].2) {
        if rest_start + 1 >= words.len() {
            return None;
        }
        rest_start + 1
    } else {
        rest_start
    };
    if second_end_idx + 1 != words.len() {
        return None;
    }
    let second = &trimmed[words[rest_start].0..words[second_end_idx].1];
    Some((first, Some(second)))
}

fn parse_overflow_pos(val: &str) -> Option<(bool, String)> {
    let mut parts = val.split_whitespace();
    let first = parts.next()?.to_ascii_lowercase();
    if let Some(second) = parts.next() {
        if parts.next().is_some() {
            return None;
        }
        let sec = second.to_ascii_lowercase();
        match first.as_str() {
            "safe" => Some((true, sec)),
            "unsafe" => Some((false, sec)),
            "first" | "last" if sec == "baseline" => Some((false, String::from("baseline"))),
            _ => None,
        }
    } else {
        Some((false, first))
    }
}

fn parse_css_align_items_single(val: &str) -> Option<AlignItems> {
    let (safe, kw) = parse_overflow_pos(val)?;
    match kw.as_str() {
        "normal" | "stretch" if !safe => Some(AlignItems::Stretch),
        "start" | "flex-start" | "self-start" => Some(AlignItems::Start),
        "end" | "flex-end" | "self-end" => {
            Some(if safe { AlignItems::EndSafe } else { AlignItems::End })
        }
        "center" => Some(if safe {
            AlignItems::CenterSafe
        } else {
            AlignItems::Center
        }),
        "baseline" if !safe => Some(AlignItems::Baseline),
        _ => None,
    }
}

fn parse_css_justify_items_single(val: &str) -> Option<JustifyItems> {
    let (safe, kw) = parse_overflow_pos(val)?;
    match kw.as_str() {
        "normal" if !safe => Some(JustifyItems::Normal),
        "stretch" if !safe => Some(JustifyItems::Stretch),
        "start" | "flex-start" | "self-start" | "left" | "baseline" => Some(JustifyItems::Start),
        "end" | "flex-end" | "self-end" | "right" => {
            Some(if safe { JustifyItems::EndSafe } else { JustifyItems::End })
        }
        "center" => Some(if safe {
            JustifyItems::CenterSafe
        } else {
            JustifyItems::Center
        }),
        _ => None,
    }
}

fn parse_css_align_self_single(val: &str) -> Option<AlignSelf> {
    let (safe, kw) = parse_overflow_pos(val)?;
    match kw.as_str() {
        "auto" if !safe => Some(AlignSelf::Auto),
        "normal" | "stretch" if !safe => Some(AlignSelf::Stretch),
        "start" | "flex-start" | "self-start" => Some(AlignSelf::Start),
        "end" | "flex-end" | "self-end" => {
            Some(if safe { AlignSelf::EndSafe } else { AlignSelf::End })
        }
        "center" => Some(if safe {
            AlignSelf::CenterSafe
        } else {
            AlignSelf::Center
        }),
        "baseline" if !safe => Some(AlignSelf::Baseline),
        _ => None,
    }
}

fn parse_css_justify_self_single(val: &str) -> Option<JustifySelf> {
    let (safe, kw) = parse_overflow_pos(val)?;
    match kw.as_str() {
        "auto" if !safe => Some(JustifySelf::Auto),
        "normal" | "stretch" if !safe => Some(JustifySelf::Stretch),
        "start" | "flex-start" | "self-start" | "left" | "baseline" => Some(JustifySelf::Start),
        "end" | "flex-end" | "self-end" | "right" => {
            Some(if safe { JustifySelf::EndSafe } else { JustifySelf::End })
        }
        "center" => Some(if safe {
            JustifySelf::CenterSafe
        } else {
            JustifySelf::Center
        }),
        _ => None,
    }
}

fn parse_css_align_content_single(val: &str) -> Option<AlignContent> {
    let (safe, kw) = parse_overflow_pos(val)?;
    match kw.as_str() {
        "normal" if !safe => Some(AlignContent::Normal),
        "stretch" if !safe => Some(AlignContent::Stretch),
        "start" | "flex-start" => Some(AlignContent::Start),
        "end" | "flex-end" => Some(if safe { AlignContent::EndSafe } else { AlignContent::End }),
        "center" => Some(if safe {
            AlignContent::CenterSafe
        } else {
            AlignContent::Center
        }),
        "space-between" if !safe => Some(AlignContent::Between),
        "space-around" if !safe => Some(AlignContent::Around),
        "space-evenly" if !safe => Some(AlignContent::Evenly),
        "baseline" if !safe => Some(AlignContent::Baseline),
        _ => None,
    }
}

fn parse_css_justify_content_single(val: &str) -> Option<JustifyContent> {
    let (safe, kw) = parse_overflow_pos(val)?;
    match kw.as_str() {
        "normal" if !safe => Some(JustifyContent::Normal),
        "stretch" if !safe => Some(JustifyContent::Stretch),
        "start" | "flex-start" | "left" => Some(JustifyContent::Start),
        "end" | "flex-end" | "right" => Some(if safe {
            JustifyContent::EndSafe
        } else {
            JustifyContent::End
        }),
        "center" => Some(if safe {
            JustifyContent::CenterSafe
        } else {
            JustifyContent::Center
        }),
        "space-between" if !safe => Some(JustifyContent::Between),
        "space-around" if !safe => Some(JustifyContent::Around),
        "space-evenly" if !safe => Some(JustifyContent::Evenly),
        _ => None,
    }
}

fn parse_css_place_items(val: &str) -> Option<(AlignItems, JustifyItems)> {
    let (a_tok, j_opt) = split_alignment_shorthand(val)?;
    let ai = parse_css_align_items_single(a_tok)?;
    let ji = match j_opt {
        Some(j_tok) => parse_css_justify_items_single(j_tok)?,
        None => match ai {
            AlignItems::Start | AlignItems::Baseline => JustifyItems::Start,
            AlignItems::End => JustifyItems::End,
            AlignItems::EndSafe => JustifyItems::EndSafe,
            AlignItems::Center => JustifyItems::Center,
            AlignItems::CenterSafe => JustifyItems::CenterSafe,
            AlignItems::Stretch => JustifyItems::Stretch,
        },
    };
    Some((ai, ji))
}

fn parse_css_place_self(val: &str) -> Option<(AlignSelf, JustifySelf)> {
    let (a_tok, j_opt) = split_alignment_shorthand(val)?;
    let as_ = parse_css_align_self_single(a_tok)?;
    let js = match j_opt {
        Some(j_tok) => parse_css_justify_self_single(j_tok)?,
        None => match as_ {
            AlignSelf::Auto => JustifySelf::Auto,
            AlignSelf::Start | AlignSelf::Baseline => JustifySelf::Start,
            AlignSelf::End => JustifySelf::End,
            AlignSelf::EndSafe => JustifySelf::EndSafe,
            AlignSelf::Center => JustifySelf::Center,
            AlignSelf::CenterSafe => JustifySelf::CenterSafe,
            AlignSelf::Stretch => JustifySelf::Stretch,
        },
    };
    Some((as_, js))
}

fn parse_css_place_content(val: &str) -> Option<(AlignContent, JustifyContent)> {
    let (a_tok, j_opt) = split_alignment_shorthand(val)?;
    let ac = parse_css_align_content_single(a_tok)?;
    let jc = match j_opt {
        Some(j_tok) => parse_css_justify_content_single(j_tok)?,
        None => match ac {
            AlignContent::Normal => JustifyContent::Normal,
            AlignContent::Start | AlignContent::Baseline => JustifyContent::Start,
            AlignContent::End => JustifyContent::End,
            AlignContent::EndSafe => JustifyContent::EndSafe,
            AlignContent::Center => JustifyContent::Center,
            AlignContent::CenterSafe => JustifyContent::CenterSafe,
            AlignContent::Between => JustifyContent::Between,
            AlignContent::Around => JustifyContent::Around,
            AlignContent::Evenly => JustifyContent::Evenly,
            AlignContent::Stretch => JustifyContent::Stretch,
        },
    };
    Some((ac, jc))
}

/// Attempts to parse a Tailwind CSS v4 arbitrary CSS property token (`[prop:val]`) or scoped
/// custom-property declaration (`[--var:val]`) directly into typed schema ASTs.
pub(super) fn try_apply_arbitrary_property<T: StyleSink>(
    sink: &mut T,
    token: &str,
    raw_token: &str,
) -> Result<bool, ParseError> {
    let Some(inner) = token.strip_prefix('[').and_then(|s| s.strip_suffix(']')) else {
        return Ok(false);
    };
    let Some((prop, raw_val)) = split_top_level_prop_colon(inner) else {
        return Ok(false);
    };
    if raw_val.is_empty() {
        return Err(ParseError::unknown(raw_token));
    }
    let decoded = decode_tailwind_arbitrary_str(raw_val);
    let val = decoded.trim();
    if val.is_empty() {
        return Err(ParseError::unknown(raw_token));
    }

    // 1. Scoped CSS custom property declaration: `[--side-w:216px]`, `data-collapsed:[--side-w:56px]`
    if prop.starts_with("--") {
        if !is_valid_custom_prop_name(prop) {
            return Err(ParseError::unknown(raw_token));
        }
        let tok_ref = TokenRef::from_owned_name(prop);
        let tok_expr = parse_token_expr(val);
        sink.push_token(tok_ref, tok_expr);
        return Ok(true);
    }

    if !is_valid_css_prop_ident(prop) {
        return Err(ParseError::unknown(raw_token));
    }

    match prop {
        "float" => match val {
            "left" => sink.push_base(PropValue::Float(Float::Left)),
            "right" => sink.push_base(PropValue::Float(Float::Right)),
            "inline-start" => sink.push_base(PropValue::Float(Float::Start)),
            "inline-end" => sink.push_base(PropValue::Float(Float::End)),
            "none" => sink.push_base(PropValue::Float(Float::None)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'left', 'right', 'inline-start', 'inline-end', or 'none'",
                ));
            }
        },
        "clear" => match val {
            "left" => sink.push_base(PropValue::Clear(Clear::Left)),
            "right" => sink.push_base(PropValue::Clear(Clear::Right)),
            "both" => sink.push_base(PropValue::Clear(Clear::Both)),
            "inline-start" => sink.push_base(PropValue::Clear(Clear::Start)),
            "inline-end" => sink.push_base(PropValue::Clear(Clear::End)),
            "none" => sink.push_base(PropValue::Clear(Clear::None)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'left', 'right', 'both', 'inline-start', 'inline-end', or 'none'",
                ));
            }
        },
        "shape-outside" => {
            let trimmed = val.trim();
            let shape = if trimmed == "none" {
                Some(ShapeOutside::None)
            } else if trimmed == "margin-box" {
                Some(ShapeOutside::MarginBox)
            } else if let Some(inner) = trimmed
                .strip_prefix("circle(")
                .and_then(|s| s.strip_suffix(')'))
            {
                let arg = inner.trim();
                if arg.is_empty() || arg == "closest-side" {
                    Some(ShapeOutside::Circle(5000))
                } else if let Some(pct) = arg
                    .split_whitespace()
                    .next()
                    .and_then(|tok| tok.strip_suffix('%'))
                    .and_then(|n| n.parse::<f32>().ok())
                    .filter(|n| n.is_finite() && *n >= 0.0)
                {
                    let bp = (pct * 100.0).round().clamp(0.0, 10000.0) as u16;
                    Some(ShapeOutside::Circle(bp))
                } else {
                    None
                }
            } else if trimmed.starts_with("ellipse(") && trimmed.ends_with(')') {
                Some(ShapeOutside::Ellipse)
            } else {
                None
            };
            let shape = shape.ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'none', 'margin-box', 'circle(50%)', or 'ellipse(...)'",
                )
            })?;
            sink.push_base(PropValue::ShapeOutside(shape));
        }
        "writing-mode" => match val {
            "horizontal-tb" => sink.push_base(PropValue::WritingMode(WritingMode::HorizontalTb)),
            "vertical-rl" => sink.push_base(PropValue::WritingMode(WritingMode::VerticalRl)),
            "vertical-lr" => sink.push_base(PropValue::WritingMode(WritingMode::VerticalLr)),
            "sideways-rl" => sink.push_base(PropValue::WritingMode(WritingMode::SidewaysRl)),
            "sideways-lr" => sink.push_base(PropValue::WritingMode(WritingMode::SidewaysLr)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'horizontal-tb', 'vertical-rl', 'vertical-lr', 'sideways-rl', or 'sideways-lr'",
                ));
            }
        },
        "text-orientation" => match val {
            "mixed" => sink.push_base(PropValue::TextOrientation(TextOrientation::Mixed)),
            "upright" => sink.push_base(PropValue::TextOrientation(TextOrientation::Upright)),
            "sideways" => sink.push_base(PropValue::TextOrientation(TextOrientation::Sideways)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'mixed', 'upright', or 'sideways'",
                ));
            }
        },
        "direction" => match val {
            "ltr" => sink.push_base(PropValue::Direction(IssDirection::Ltr)),
            "rtl" => sink.push_base(PropValue::Direction(IssDirection::Rtl)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'ltr' or 'rtl'",
                ));
            }
        },
        "list-style-type" => {
            let spec = parse_list_style_type_spec(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "a CSS counter style ('disc', 'circle', 'square', 'decimal', 'decimal-leading-zero', 'lower-alpha', 'upper-roman', 'none', ...) or a quoted string",
                )
            })?;
            sink.push_base(PropValue::ListStyleType(spec));
        }
        "list-style-position" => match val {
            "inside" => sink.push_base(PropValue::ListStylePosition(ListStylePosition::Inside)),
            "outside" => sink.push_base(PropValue::ListStylePosition(ListStylePosition::Outside)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'inside' or 'outside'",
                ));
            }
        },
        "list-style-image" => {
            if val.eq_ignore_ascii_case("none") {
                sink.push_base(PropValue::ListStyleImage(None));
            } else {
                let img = parse_list_style_image_spec(val).ok_or_else(|| {
                    invalid_arbitrary_val_error(raw_token, prop, val, "'none' or url(...)")
                })?;
                sink.push_base(PropValue::ListStyleImage(Some(img)));
            }
        }
        "vertical-align" => {
            let va = match val {
                "baseline" => VerticalAlign::Baseline,
                "top" => VerticalAlign::Top,
                "middle" => VerticalAlign::Middle,
                "bottom" => VerticalAlign::Bottom,
                "text-top" => VerticalAlign::TextTop,
                "text-bottom" => VerticalAlign::TextBottom,
                "sub" => VerticalAlign::Sub,
                "super" => VerticalAlign::Super,
                other => VerticalAlign::Px(super::helpers::parse_signed_css_px(other).ok_or_else(
                    || {
                        invalid_arbitrary_val_error(
                            raw_token,
                            prop,
                            val,
                            "'baseline', 'top', 'middle', 'bottom', 'text-top', 'text-bottom', 'sub', 'super', or a length",
                        )
                    },
                )?),
            };
            sink.set_vertical_align(va);
        }
        "text-indent" => {
            let px = super::helpers::parse_signed_css_px(val).ok_or_else(|| {
                invalid_arbitrary_val_error(raw_token, prop, val, "a length (e.g. '14px' or '-0.75rem')")
            })?;
            sink.set_text_indent(px);
        }
        "scroll-snap-type" => {
            let words: Vec<&str> = val.split_ascii_whitespace().collect();
            let axis = |w: &str| match w {
                "x" | "inline" => Some(ScrollSnapType::X),
                "y" | "block" => Some(ScrollSnapType::Y),
                "both" => Some(ScrollSnapType::Both),
                _ => None,
            };
            let strict = |w: &str| match w {
                "mandatory" => Some(ScrollSnapStrictness::Mandatory),
                "proximity" => Some(ScrollSnapStrictness::Proximity),
                _ => None,
            };
            let parsed = match words.as_slice() {
                ["none"] => Some((ScrollSnapType::None, None)),
                [a] => axis(a).map(|t| (t, Some(ScrollSnapStrictness::Proximity))),
                [a, b] => axis(a).zip(strict(b)).map(|(t, st)| (t, Some(st))),
                _ => None,
            };
            let (snap_type, strictness) = parsed.ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'none' or '<x | y | block | inline | both> [mandatory | proximity]?'",
                )
            })?;
            sink.push_base(PropValue::ScrollSnapType(snap_type));
            if let Some(st) = strictness {
                sink.push_base(PropValue::ScrollSnapStrictness(st));
            }
        }
        "scroll-snap-align" => {
            let one = |w: &str| match w {
                "none" => Some(ScrollSnapAlign::None),
                "start" => Some(ScrollSnapAlign::Start),
                "end" => Some(ScrollSnapAlign::End),
                "center" => Some(ScrollSnapAlign::Center),
                _ => None,
            };
            let words: Vec<&str> = val.split_ascii_whitespace().collect();
            // The per-axis `<block> <inline>` pair is only representable when both axes agree.
            let align = match words.as_slice() {
                [a] => one(a),
                [a, b] => one(a).filter(|x| Some(*x) == one(b)),
                _ => None,
            }
            .ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'none', 'start', 'end', or 'center' (a two-value pair must repeat the same keyword)",
                )
            })?;
            sink.push_base(PropValue::ScrollSnapAlign(align));
        }
        "scroll-snap-stop" => {
            let stop = match val {
                "normal" => ScrollSnapStop::Normal,
                "always" => ScrollSnapStop::Always,
                _ => {
                    return Err(invalid_arbitrary_val_error(
                        raw_token,
                        prop,
                        val,
                        "'normal' or 'always'",
                    ));
                }
            };
            sink.push_base(PropValue::ScrollSnapStop(stop));
        }
        "scroll-margin" |
        "scroll-margin-block" |
        "scroll-margin-block-end" |
        "scroll-margin-block-start" |
        "scroll-margin-bottom" |
        "scroll-margin-inline" |
        "scroll-margin-inline-end" |
        "scroll-margin-inline-start" |
        "scroll-margin-left" |
        "scroll-margin-right" |
        "scroll-margin-top" |
        "scroll-padding" |
        "scroll-padding-block" |
        "scroll-padding-block-end" |
        "scroll-padding-block-start" |
        "scroll-padding-bottom" |
        "scroll-padding-inline" |
        "scroll-padding-inline-end" |
        "scroll-padding-inline-start" |
        "scroll-padding-left" |
        "scroll-padding-right" |
        "scroll-padding-top" => {
            let is_padding = prop.starts_with("scroll-padding");
            let side = if is_padding {
                &prop["scroll-padding".len()..]
            } else {
                &prop["scroll-margin".len()..]
            };
            let lens: Option<Vec<f32>> = val
                .split_ascii_whitespace()
                .map(|w| {
                    let px = super::helpers::parse_signed_css_px(w)?;
                    (!is_padding || px >= 0.0).then_some(px)
                })
                .collect();
            let lens = lens.unwrap_or_default();
            // `(mask, px)` pairs reuse the `scroll-p*` / `scroll-m*` utility masks: physical
            // `TRBL` bits plus `0x10` (inline-start) and `0x20` (inline-end) logical flags.
            let pairs: Option<Vec<(u8, f32)>> = match (side, lens.as_slice()) {
                ("", [a]) => Some(vec![(0b1111, *a)]),
                ("", [v, h]) => Some(vec![(0b0101, *v), (0b1010, *h)]),
                ("", [t, h, b]) => Some(vec![(0b0001, *t), (0b1010, *h), (0b0100, *b)]),
                ("", [t, r, b, l]) => {
                    Some(vec![(0b0001, *t), (0b0010, *r), (0b0100, *b), (0b1000, *l)])
                }
                ("-top", [a]) => Some(vec![(0b0001, *a)]),
                ("-right", [a]) => Some(vec![(0b0010, *a)]),
                ("-bottom", [a]) => Some(vec![(0b0100, *a)]),
                ("-left", [a]) => Some(vec![(0b1000, *a)]),
                ("-inline", [a]) => Some(vec![(0x10 | 0b1000, *a), (0x20 | 0b0010, *a)]),
                ("-inline", [s, e]) => Some(vec![(0x10 | 0b1000, *s), (0x20 | 0b0010, *e)]),
                ("-inline-start", [a]) => Some(vec![(0x10 | 0b1000, *a)]),
                ("-inline-end", [a]) => Some(vec![(0x20 | 0b0010, *a)]),
                ("-block", [a]) => Some(vec![(0b0101, *a)]),
                ("-block", [s, e]) => Some(vec![(0b0001, *s), (0b0100, *e)]),
                ("-block-start", [a]) => Some(vec![(0b0001, *a)]),
                ("-block-end", [a]) => Some(vec![(0b0100, *a)]),
                _ => None,
            };
            let pairs = pairs.ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    if is_padding {
                        "1-4 non-negative lengths (1-2 for logical '-inline' / '-block')"
                    } else {
                        "1-4 lengths (1-2 for logical '-inline' / '-block')"
                    },
                )
            })?;
            // Physical multi-value shorthands (`scroll-margin: 1px 2px`) cascade as one shorthand
            // regardless of how many sides each value covers.
            let shorthand = side.is_empty();
            for (mask, px) in pairs {
                if is_padding {
                    super::interactivity::push_scroll_padding_ordered(sink, mask, px, shorthand);
                } else {
                    super::interactivity::push_scroll_margin_ordered(sink, mask, px, shorthand);
                }
            }
        }
        "text-wrap" => match val {
            "wrap" => sink.push_base(PropValue::TextWrap(TextWrap::Wrap)),
            "nowrap" => sink.push_base(PropValue::TextWrap(TextWrap::Nowrap)),
            "balance" => sink.push_base(PropValue::TextWrap(TextWrap::Balance)),
            "pretty" => sink.push_base(PropValue::TextWrap(TextWrap::Pretty)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'wrap', 'nowrap', 'balance', or 'pretty'",
                ));
            }
        },
        "word-break" => match val {
            "normal" => sink.push_base(PropValue::WordBreak(WordBreak::Normal)),
            "break-all" => sink.push_base(PropValue::WordBreak(WordBreak::All)),
            "keep-all" => sink.push_base(PropValue::WordBreak(WordBreak::Keep)),
            "break-word" => sink.push_base(PropValue::OverflowWrap(OverflowWrap::BreakWord)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'normal', 'break-all', 'keep-all', or 'break-word'",
                ));
            }
        },
        "overflow-wrap" => match val {
            "normal" => sink.push_base(PropValue::OverflowWrap(OverflowWrap::Normal)),
            "break-word" => sink.push_base(PropValue::OverflowWrap(OverflowWrap::BreakWord)),
            "anywhere" => sink.push_base(PropValue::OverflowWrap(OverflowWrap::Anywhere)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'normal', 'break-word', or 'anywhere'",
                ));
            }
        },
        "hyphens" => match val {
            "none" => sink.push_base(PropValue::Hyphens(Hyphens::None)),
            "manual" => sink.push_base(PropValue::Hyphens(Hyphens::Manual)),
            "auto" => sink.push_base(PropValue::Hyphens(Hyphens::Auto)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'none', 'manual', or 'auto'",
                ));
            }
        },
        "white-space" => match val {
            "normal" => sink.push_base(PropValue::WhiteSpace(WhiteSpace::Normal)),
            "nowrap" => sink.push_base(PropValue::WhiteSpace(WhiteSpace::Nowrap)),
            "pre" => sink.push_base(PropValue::WhiteSpace(WhiteSpace::Pre)),
            "pre-line" => sink.push_base(PropValue::WhiteSpace(WhiteSpace::PreLine)),
            "pre-wrap" => sink.push_base(PropValue::WhiteSpace(WhiteSpace::PreWrap)),
            "break-spaces" => sink.push_base(PropValue::WhiteSpace(WhiteSpace::BreakSpaces)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'normal', 'nowrap', 'pre', 'pre-line', 'pre-wrap', or 'break-spaces'",
                ));
            }
        },
        "padding-inline-start" | "padding-inline-end" | "padding-block-start" | "padding-block-end" => {
            let len = parse_css_length_expr(val).ok_or_else(|| {
                invalid_arbitrary_val_error(raw_token, prop, val, "a CSS length, percentage, or calc(...)")
            })?;
            match prop {
                "padding-inline-start" => {
                    sink.push_prop(PropValue::PaddingLeft(len.clone()), DirMask::Ltr, PropertyOrder::PADDING_SIDE);
                    sink.push_prop(PropValue::PaddingRight(len), DirMask::Rtl, PropertyOrder::PADDING_SIDE);
                }
                "padding-inline-end" => {
                    sink.push_prop(PropValue::PaddingRight(len.clone()), DirMask::Ltr, PropertyOrder::PADDING_SIDE);
                    sink.push_prop(PropValue::PaddingLeft(len), DirMask::Rtl, PropertyOrder::PADDING_SIDE);
                }
                "padding-block-start" => {
                    sink.push_base_order(PropValue::PaddingTop(len), PropertyOrder::PADDING_SIDE);
                }
                _ => {
                    sink.push_base_order(PropValue::PaddingBottom(len), PropertyOrder::PADDING_SIDE);
                }
            }
        }
        "margin-inline-start" | "margin-inline-end" | "margin-block-start" | "margin-block-end" => {
            let off = if val == "auto" {
                OffsetExpr::Auto
            } else {
                OffsetExpr::Length(parse_css_length_expr(val).ok_or_else(|| {
                    invalid_arbitrary_val_error(raw_token, prop, val, "'auto', a CSS length, percentage, or calc(...)")
                })?)
            };
            match prop {
                "margin-inline-start" => {
                    sink.push_prop(PropValue::MarginLeft(off.clone()), DirMask::Ltr, PropertyOrder::MARGIN_SIDE);
                    sink.push_prop(PropValue::MarginRight(off), DirMask::Rtl, PropertyOrder::MARGIN_SIDE);
                }
                "margin-inline-end" => {
                    sink.push_prop(PropValue::MarginRight(off.clone()), DirMask::Ltr, PropertyOrder::MARGIN_SIDE);
                    sink.push_prop(PropValue::MarginLeft(off), DirMask::Rtl, PropertyOrder::MARGIN_SIDE);
                }
                "margin-block-start" => {
                    sink.push_base_order(PropValue::MarginTop(off), PropertyOrder::MARGIN_SIDE);
                }
                _ => {
                    sink.push_base_order(PropValue::MarginBottom(off), PropertyOrder::MARGIN_SIDE);
                }
            }
        }
        "inset-inline-start" | "inset-inline-end" | "inset-block-start" | "inset-block-end" => {
            let off = if val == "auto" {
                OffsetExpr::Auto
            } else {
                OffsetExpr::Length(parse_css_length_expr(val).ok_or_else(|| {
                    invalid_arbitrary_val_error(raw_token, prop, val, "'auto', a CSS length, percentage, or calc(...)")
                })?)
            };
            match prop {
                "inset-inline-start" => {
                    sink.push_prop(PropValue::InsetLeft(off.clone()), DirMask::Ltr, PropertyOrder::INSET_SIDE);
                    sink.push_prop(PropValue::InsetRight(off), DirMask::Rtl, PropertyOrder::INSET_SIDE);
                }
                "inset-inline-end" => {
                    sink.push_prop(PropValue::InsetRight(off.clone()), DirMask::Ltr, PropertyOrder::INSET_SIDE);
                    sink.push_prop(PropValue::InsetLeft(off), DirMask::Rtl, PropertyOrder::INSET_SIDE);
                }
                "inset-block-start" => {
                    sink.push_base_order(PropValue::InsetTop(off), PropertyOrder::INSET_SIDE);
                }
                _ => {
                    sink.push_base_order(PropValue::InsetBottom(off), PropertyOrder::INSET_SIDE);
                }
            }
        }
        "border-collapse" => match val {
            "collapse" => sink.push_base(PropValue::BorderCollapse(BorderCollapse::Collapse)),
            "separate" => sink.push_base(PropValue::BorderCollapse(BorderCollapse::Separate)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'collapse' or 'separate'",
                ));
            }
        },
        "border-spacing" => {
            let parts = split_top_level_whitespace(val);
            match parts.as_slice() {
                [one] => {
                    let len = parse_css_length_expr(one).ok_or_else(|| {
                        invalid_arbitrary_val_error(raw_token, prop, val, "1 or 2 CSS lengths")
                    })?;
                    sink.push_base(PropValue::BorderSpacingX(len.clone()));
                    sink.push_base(PropValue::BorderSpacingY(len));
                }
                [x, y] => {
                    let lx = parse_css_length_expr(x).ok_or_else(|| {
                        invalid_arbitrary_val_error(raw_token, prop, val, "1 or 2 CSS lengths")
                    })?;
                    let ly = parse_css_length_expr(y).ok_or_else(|| {
                        invalid_arbitrary_val_error(raw_token, prop, val, "1 or 2 CSS lengths")
                    })?;
                    sink.push_base(PropValue::BorderSpacingX(lx));
                    sink.push_base(PropValue::BorderSpacingY(ly));
                }
                _ => {
                    return Err(invalid_arbitrary_val_error(
                        raw_token,
                        prop,
                        val,
                        "1 or 2 CSS lengths",
                    ));
                }
            }
        }
        "table-layout" => match val {
            "auto" => sink.push_base(PropValue::TableLayout(TableLayout::Auto)),
            "fixed" => sink.push_base(PropValue::TableLayout(TableLayout::Fixed)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'auto' or 'fixed'",
                ));
            }
        },
        "caption-side" => match val {
            "top" => sink.push_base(PropValue::CaptionSide(CaptionSide::Top)),
            "bottom" => sink.push_base(PropValue::CaptionSide(CaptionSide::Bottom)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'top' or 'bottom'",
                ));
            }
        },
        "scrollbar-width" => match val {
            "auto" => sink.push_base(PropValue::ScrollbarWidth(ScrollbarWidth::Auto)),
            "thin" => sink.push_base(PropValue::ScrollbarWidth(ScrollbarWidth::Thin)),
            "none" => sink.push_base(PropValue::ScrollbarWidth(ScrollbarWidth::None)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'auto', 'thin', or 'none'",
                ));
            }
        },
        "scrollbar-color" => {
            let spec = parse_scrollbar_colors_spec(val).ok_or_else(|| {
                invalid_arbitrary_val_error(raw_token, prop, val, "'auto' or '<thumb> <track>' colors")
            })?;
            sink.push_base(PropValue::ScrollbarColor(crate::storage::RefSpec::new(
                spec,
            )));
        }
        "scrollbar-gutter" => match val {
            "auto" => sink.push_base(PropValue::ScrollbarGutter(ScrollbarGutter::Auto)),
            "stable" => sink.push_base(PropValue::ScrollbarGutter(ScrollbarGutter::Stable)),
            "stable both-edges" => {
                sink.push_base(PropValue::ScrollbarGutter(ScrollbarGutter::StableBothEdges))
            }
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'auto', 'stable', or 'stable both-edges'",
                ));
            }
        },
        "color" => {
            let expr = parse_css_color_expr(val, None).ok_or_else(|| {
                invalid_arbitrary_val_error(raw_token, prop, val, "a valid CSS color or var(--token)")
            })?;
            sink.push_base(PropValue::Color(expr));
        }
        "background-color" => {
            let expr = parse_css_color_expr(val, None).ok_or_else(|| {
                invalid_arbitrary_val_error(raw_token, prop, val, "a valid CSS color or var(--token)")
            })?;
            sink.push_base(PropValue::BackgroundColor(expr));
        }
        "background-image" | "background" => {
            if let Some(expr) = parse_css_color_expr(val, None) {
                sink.push_base(PropValue::BackgroundColor(expr));
            } else {
                let decl = parse_bg_image_decl_str(val).ok_or_else(|| {
                    invalid_arbitrary_val_error(
                        raw_token,
                        prop,
                        val,
                        "'none', a CSS gradient (linear/radial/conic/repeating-*), or url(...)",
                    )
                })?;
                sink.set_bg_image_decl(decl);
            }
        }
        "mask-image" | "mask" => {
            let decl = parse_mask_image_decl_str(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'none', a CSS gradient, or url(...)",
                )
            })?;
            sink.set_mask_image_decl(decl);
        }
        "mask-composite" => {
            let mut list = Vec::new();
            for part in val.split(',') {
                let item = part.trim().to_ascii_lowercase();
                let op = match item.as_str() {
                    "add" => MaskComposite::Add,
                    "subtract" => MaskComposite::Subtract,
                    "intersect" => MaskComposite::Intersect,
                    "exclude" => MaskComposite::Exclude,
                    _ => {
                        return Err(invalid_arbitrary_val_error(
                            raw_token,
                            prop,
                            val,
                            "'add', 'subtract', 'intersect', or 'exclude' (comma-separated list allowed)",
                        ));
                    }
                };
                list.push(op);
            }
            if list.is_empty() {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'add', 'subtract', 'intersect', or 'exclude'",
                ));
            }
            sink.set_mask_composite_list(list);
        }
        "mask-mode" => {
            let mut list = Vec::new();
            for part in val.split(',') {
                let item = part.trim().to_ascii_lowercase();
                let mode = match item.as_str() {
                    "alpha" => MaskMode::Alpha,
                    "luminance" => MaskMode::Luminance,
                    "match-source" => MaskMode::MatchSource,
                    _ => {
                        return Err(invalid_arbitrary_val_error(
                            raw_token,
                            prop,
                            val,
                            "'alpha', 'luminance', or 'match-source'",
                        ));
                    }
                };
                list.push(mode);
            }
            if list.is_empty() {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'alpha', 'luminance', or 'match-source'",
                ));
            }
            sink.set_mask_mode_list(list);
        }
        "mask-clip" => {
            let mut list = Vec::new();
            for part in val.split(',') {
                let item = part.trim().to_ascii_lowercase();
                let clip = match item.as_str() {
                    "border-box" => MaskClip::Border,
                    "padding-box" => MaskClip::Padding,
                    "content-box" => MaskClip::Content,
                    "fill-box" => MaskClip::Fill,
                    "stroke-box" => MaskClip::Stroke,
                    "view-box" => MaskClip::View,
                    "no-clip" => MaskClip::NoClip,
                    _ => {
                        return Err(invalid_arbitrary_val_error(
                            raw_token,
                            prop,
                            val,
                            "'border-box', 'padding-box', 'content-box', 'fill-box', 'stroke-box', 'view-box', or 'no-clip'",
                        ));
                    }
                };
                list.push(clip);
            }
            if list.is_empty() {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'border-box', 'padding-box', 'content-box', 'fill-box', 'stroke-box', 'view-box', or 'no-clip'",
                ));
            }
            sink.set_mask_clip_list(list);
        }
        "mask-origin" => {
            let mut list = Vec::new();
            for part in val.split(',') {
                let item = part.trim().to_ascii_lowercase();
                let origin = match item.as_str() {
                    "border-box" => MaskOrigin::Border,
                    "padding-box" => MaskOrigin::Padding,
                    "content-box" => MaskOrigin::Content,
                    "fill-box" => MaskOrigin::Fill,
                    "stroke-box" => MaskOrigin::Stroke,
                    "view-box" => MaskOrigin::View,
                    _ => {
                        return Err(invalid_arbitrary_val_error(
                            raw_token,
                            prop,
                            val,
                            "'border-box', 'padding-box', 'content-box', 'fill-box', 'stroke-box', or 'view-box'",
                        ));
                    }
                };
                list.push(origin);
            }
            if list.is_empty() {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'border-box', 'padding-box', 'content-box', 'fill-box', 'stroke-box', or 'view-box'",
                ));
            }
            sink.set_mask_origin_list(list);
        }
        "mask-repeat" => {
            let mut list = Vec::new();
            for part in val.split(',') {
                let item = part.trim().to_ascii_lowercase();
                let tokens: Vec<&str> = item.split_whitespace().collect();
                let rep = match tokens.as_slice() {
                    ["repeat"] | ["repeat", "repeat"] => MaskRepeat::Repeat,
                    ["no-repeat"] | ["no-repeat", "no-repeat"] => MaskRepeat::NoRepeat,
                    ["repeat-x"] | ["repeat", "no-repeat"] => MaskRepeat::RepeatX,
                    ["repeat-y"] | ["no-repeat", "repeat"] => MaskRepeat::RepeatY,
                    ["space"] | ["space", "space"] => MaskRepeat::Space,
                    ["round"] | ["round", "round"] => MaskRepeat::Round,
                    _ => {
                        return Err(invalid_arbitrary_val_error(
                            raw_token,
                            prop,
                            val,
                            "'repeat', 'no-repeat', 'repeat-x', 'repeat-y', 'space', or 'round'",
                        ));
                    }
                };
                list.push(rep);
            }
            if list.is_empty() {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'repeat', 'no-repeat', 'repeat-x', 'repeat-y', 'space', or 'round'",
                ));
            }
            sink.set_mask_repeat_list(list);
        }
        "mask-size" => {
            let mut list = Vec::new();
            for part in super::spec_ast::split_top_level_commas(val) {
                let item = part.trim();
                let lower = item.to_ascii_lowercase();
                let sz = match lower.as_str() {
                    "auto" => BgSize::Auto,
                    "cover" => BgSize::Cover,
                    "contain" => BgSize::Contain,
                    _ => {
                        let (w, h) =
                            super::visual::parse_bg_size_arbitrary(item).ok_or_else(|| {
                                invalid_arbitrary_val_error(
                                    raw_token,
                                    prop,
                                    val,
                                    "'auto', 'cover', 'contain', or '<len|pct|auto> [<len|pct|auto>]'",
                                )
                            })?;
                        match (w, h) {
                            (BgSizeDim::Auto, BgSizeDim::Auto) => BgSize::Auto,
                            _ => BgSize::Custom(w, h),
                        }
                    }
                };
                list.push(sz);
            }
            if list.is_empty() {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'auto', 'cover', 'contain', or '<len|pct|auto> [<len|pct|auto>]'",
                ));
            }
            sink.set_mask_size_list(list);
        }
        "mask-position" => {
            let list = super::visual::parse_bg_position_list(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "a CSS position like 'center', 'top left', 'right 12px bottom 8px', or '50% 25%'",
                )
            })?;
            sink.set_mask_position_list(list);
        }
        "isolation" => match val.trim().to_ascii_lowercase().as_str() {
            "isolate" => sink.push_base(PropValue::Isolation(Isolation::Isolate)),
            "auto" => sink.push_base(PropValue::Isolation(Isolation::Auto)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'isolate' or 'auto'",
                ));
            }
        },
        "clip-path" => {
            let shape = parse_clip_shape_spec(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'none', inset(...), circle(...), ellipse(...), polygon(...), or path(...)",
                )
            })?;
            sink.set_clip_path(shape);
        }
        "border-color" => {
            let expr = parse_css_color_expr(val, None).ok_or_else(|| {
                invalid_arbitrary_val_error(raw_token, prop, val, "a valid CSS color or var(--token)")
            })?;
            sink.set_border_color_expr_sides(0b1111, expr);
        }
        "border-style" => {
            let parse_bs = |s: &str| match s.trim().to_ascii_lowercase().as_str() {
                "none" => Some(BorderStyle::None),
                "hidden" => Some(BorderStyle::Hidden),
                "solid" => Some(BorderStyle::Solid),
                "dashed" => Some(BorderStyle::Dashed),
                "dotted" => Some(BorderStyle::Dotted),
                "double" => Some(BorderStyle::Double),
                "groove" => Some(BorderStyle::Groove),
                "ridge" => Some(BorderStyle::Ridge),
                "inset" => Some(BorderStyle::Inset),
                "outset" => Some(BorderStyle::Outset),
                _ => None,
            };
            let parts: Vec<&str> = val.split_whitespace().collect();
            let parsed: Option<Vec<BorderStyle>> = parts.iter().map(|p| parse_bs(p)).collect();
            let sides = match parsed.as_deref() {
                Some([a]) => {
                    sink.push_base_order(PropValue::BorderStyle(*a), PropertyOrder::BORDER_STYLE);
                    None
                }
                Some([v, h]) => Some([*v, *h, *v, *h]),
                Some([t, h, b]) => Some([*t, *h, *b, *h]),
                Some([t, r, b, l]) => Some([*t, *r, *b, *l]),
                _ => {
                    return Err(invalid_arbitrary_val_error(
                        raw_token,
                        prop,
                        val,
                        "1 to 4 CSS border styles ('none', 'hidden', 'solid', 'dashed', 'dotted', 'double', 'groove', 'ridge', 'inset', 'outset')",
                    ));
                }
            };
            if let Some([t, r, b, l]) = sides {
                sink.push_base_order(PropValue::BorderTopStyle(t), PropertyOrder::BORDER_STYLE);
                sink.push_base_order(PropValue::BorderRightStyle(r), PropertyOrder::BORDER_STYLE);
                sink.push_base_order(PropValue::BorderBottomStyle(b), PropertyOrder::BORDER_STYLE);
                sink.push_base_order(PropValue::BorderLeftStyle(l), PropertyOrder::BORDER_STYLE);
            }
        }
        "border-top-style" | "border-right-style" | "border-bottom-style" | "border-left-style" => {
            let st = match val.trim().to_ascii_lowercase().as_str() {
                "none" => Some(BorderStyle::None),
                "hidden" => Some(BorderStyle::Hidden),
                "solid" => Some(BorderStyle::Solid),
                "dashed" => Some(BorderStyle::Dashed),
                "dotted" => Some(BorderStyle::Dotted),
                "double" => Some(BorderStyle::Double),
                "groove" => Some(BorderStyle::Groove),
                "ridge" => Some(BorderStyle::Ridge),
                "inset" => Some(BorderStyle::Inset),
                "outset" => Some(BorderStyle::Outset),
                _ => None,
            }
            .ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'none', 'hidden', 'solid', 'dashed', 'dotted', 'double', 'groove', 'ridge', 'inset', or 'outset'",
                )
            })?;
            let pv = match prop {
                "border-top-style" => PropValue::BorderTopStyle(st),
                "border-right-style" => PropValue::BorderRightStyle(st),
                "border-bottom-style" => PropValue::BorderBottomStyle(st),
                _ => PropValue::BorderLeftStyle(st),
            };
            sink.push_base_order(pv, PropertyOrder::BORDER_STYLE_SIDE);
        }
        "border-image" => {
            let parsed = parse_border_image_shorthand(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'none' or '<source> <slice> [/ <width> [/ <outset>]] [stretch|repeat|round|space]'",
                )
            })?;
            sink.push_base_order(
                PropValue::BorderImageSource(parsed.source),
                PropertyOrder::BORDER_IMAGE_SHORTHAND,
            );
            sink.push_base_order(
                PropValue::BorderImageSlice(parsed.slice),
                PropertyOrder::BORDER_IMAGE_SHORTHAND,
            );
            sink.push_base_order(
                PropValue::BorderImageWidth(crate::storage::RefSpec::new(parsed.width)),
                PropertyOrder::BORDER_IMAGE_SHORTHAND,
            );
            sink.push_base_order(
                PropValue::BorderImageOutset(crate::storage::RefSpec::new(parsed.outset)),
                PropertyOrder::BORDER_IMAGE_SHORTHAND,
            );
            sink.push_base_order(
                PropValue::BorderImageRepeat(parsed.repeat),
                PropertyOrder::BORDER_IMAGE_SHORTHAND,
            );
        }
        "border-image-source" => {
            let spec = parse_border_image_source_spec(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'none', a CSS gradient (linear/radial/conic/repeating-*), or url(...)",
                )
            })?;
            sink.push_base_order(
                PropValue::BorderImageSource(spec),
                PropertyOrder::BORDER_IMAGE_LONGHAND,
            );
        }
        "border-image-slice" => {
            let spec = parse_border_image_slice_spec(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "1 to 4 non-negative numbers or percentages with optional 'fill'",
                )
            })?;
            sink.push_base_order(
                PropValue::BorderImageSlice(spec),
                PropertyOrder::BORDER_IMAGE_LONGHAND,
            );
        }
        "border-image-width" => {
            let spec = parse_border_image_width_spec(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "1 to 4 lengths, percentages, numbers, or 'auto'",
                )
            })?;
            sink.push_base_order(
                PropValue::BorderImageWidth(crate::storage::RefSpec::new(spec)),
                PropertyOrder::BORDER_IMAGE_LONGHAND,
            );
        }
        "border-image-outset" => {
            let spec = parse_border_image_outset_spec(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "1 to 4 non-negative lengths or numbers",
                )
            })?;
            sink.push_base_order(
                PropValue::BorderImageOutset(crate::storage::RefSpec::new(spec)),
                PropertyOrder::BORDER_IMAGE_LONGHAND,
            );
        }
        "border-image-repeat" => {
            let spec = parse_border_image_repeat_spec(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "one or two of 'stretch', 'repeat', 'round', or 'space'",
                )
            })?;
            sink.push_base_order(
                PropValue::BorderImageRepeat(spec),
                PropertyOrder::BORDER_IMAGE_LONGHAND,
            );
        }
        "outline" => {
            let (width, style, color) = parse_outline_shorthand(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "CSS outline shorthand like '2px solid #38bdf8', '3px dotted #38bdf8', or 'none'",
                )
            })?;
            let eff_style = style.unwrap_or(OutlineStyle::None);
            sink.push_base_order(
                PropValue::OutlineStyle(eff_style),
                PropertyOrder::OUTLINE_SHORTHAND,
            );
            if let Some(w) = width {
                sink.push_base_order(PropValue::OutlineWidth(w), PropertyOrder::OUTLINE_SHORTHAND);
            } else if matches!(eff_style, OutlineStyle::None | OutlineStyle::Hidden) {
                sink.push_base_order(
                    PropValue::OutlineWidth(LengthExpr::Px(0.0)),
                    PropertyOrder::OUTLINE_SHORTHAND,
                );
            } else {
                // Per CSS UI Level 4, omitted width in outline shorthand defaults to `medium` (3px).
                sink.push_base_order(
                    PropValue::OutlineWidth(LengthExpr::Px(3.0)),
                    PropertyOrder::OUTLINE_SHORTHAND,
                );
            }
            if let Some(c) = color {
                sink.push_base_order(PropValue::OutlineColor(c), PropertyOrder::OUTLINE_SHORTHAND);
            }
        }
        "outline-width" => {
            let w = parse_outline_width_expr(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'thin', 'medium', 'thick', or a non-negative CSS length",
                )
            })?;
            sink.push_base_order(PropValue::OutlineWidth(w), PropertyOrder::OUTLINE_LONGHAND);
        }
        "outline-style" => {
            let st = parse_outline_style_kw(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'none', 'hidden', 'solid', 'dashed', 'dotted', or 'double'",
                )
            })?;
            sink.push_base_order(PropValue::OutlineStyle(st), PropertyOrder::OUTLINE_LONGHAND);
        }
        "outline-color" => {
            let c = if val.eq_ignore_ascii_case("invert") {
                crate::values::ColorExpr::CurrentColor { alpha: None }
            } else {
                parse_css_color_expr(val, None).ok_or_else(|| {
                    invalid_arbitrary_val_error(
                        raw_token,
                        prop,
                        val,
                        "a valid CSS color, 'currentColor', or 'invert'",
                    )
                })?
            };
            sink.push_base_order(PropValue::OutlineColor(c), PropertyOrder::OUTLINE_LONGHAND);
        }
        "outline-offset" => {
            let l = parse_css_length_expr(val).ok_or_else(|| {
                invalid_arbitrary_val_error(raw_token, prop, val, "a CSS length like '5px' or '-4px'")
            })?;
            sink.push_base_order(PropValue::OutlineOffset(l), PropertyOrder::OUTLINE_LONGHAND);
        }
        "border-radius" => {
            let [tl, tr, br, bl] = parse_css_border_radius_shorthand(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "CSS border-radius lengths/percentages (e.g. '12px', '50%', or '56px / 20px')",
                )
            })?;
            sink.push_base_order(PropValue::BorderTopLeftRadius(tl), PropertyOrder::RADIUS_ALL);
            sink.push_base_order(PropValue::BorderTopRightRadius(tr), PropertyOrder::RADIUS_ALL);
            sink.push_base_order(
                PropValue::BorderBottomRightRadius(br),
                PropertyOrder::RADIUS_ALL,
            );
            sink.push_base_order(PropValue::BorderBottomLeftRadius(bl), PropertyOrder::RADIUS_ALL);
        }
        "box-decoration-break" => match val.to_ascii_lowercase().as_str() {
            "clone" => sink.push_base(PropValue::BoxDecorationBreak(BoxDecorationBreak::Clone)),
            "slice" => sink.push_base(PropValue::BoxDecorationBreak(BoxDecorationBreak::Slice)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'clone' or 'slice'",
                ));
            }
        },
        "columns" => {
            let c = super::layout::parse_css_columns_value(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'auto', <count>, <width>, or '<count> <width>' (e.g. '2 40px')",
                )
            })?;
            sink.push_base(PropValue::Columns(c));
        }
        "column-count" => {
            let c = if val.eq_ignore_ascii_case("auto") {
                Columns::Auto
            } else {
                let n: u16 = val.parse().map_err(|_| {
                    invalid_arbitrary_val_error(raw_token, prop, val, "'auto' or a positive integer")
                })?;
                if n == 0 {
                    return Err(invalid_arbitrary_val_error(
                        raw_token,
                        prop,
                        val,
                        "'auto' or a positive integer >= 1",
                    ));
                }
                Columns::Count(n)
            };
            sink.push_base(PropValue::Columns(c));
        }
        "column-width" => {
            let c = if val.eq_ignore_ascii_case("auto") {
                Columns::Auto
            } else {
                match super::layout::parse_css_columns_value(val) {
                    Some(Columns::Width(px)) => Columns::Width(px),
                    _ => {
                        return Err(invalid_arbitrary_val_error(
                            raw_token,
                            prop,
                            val,
                            "'auto' or a positive CSS length (e.g. '44px')",
                        ));
                    }
                }
            };
            sink.push_base(PropValue::Columns(c));
        }
        "column-gap" => {
            let len = if val.eq_ignore_ascii_case("normal") {
                LengthExpr::Px(16.0)
            } else {
                parse_css_length_expr(val).ok_or_else(|| {
                    invalid_arbitrary_val_error(
                        raw_token,
                        prop,
                        val,
                        "'normal' or a non-negative CSS length like '12px'",
                    )
                })?
            };
            sink.push_base_order(PropValue::GapX(len), PropertyOrder::GAP_AXIS);
        }
        "column-fill" => match val.to_ascii_lowercase().as_str() {
            "balance" | "balance-all" => {
                sink.push_base(PropValue::ColumnFill(ColumnFill::Balance))
            }
            "auto" => sink.push_base(PropValue::ColumnFill(ColumnFill::Auto)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'balance' or 'auto'",
                ));
            }
        },
        "column-span" => match val.to_ascii_lowercase().as_str() {
            "none" => sink.push_base(PropValue::ColumnSpan(ColumnSpan::None)),
            "all" => sink.push_base(PropValue::ColumnSpan(ColumnSpan::All)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'none' or 'all'",
                ));
            }
        },
        "column-rule" => {
            let (width, style, color) = parse_outline_shorthand(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "CSS column-rule shorthand like '2px solid #f59e0b' or 'none'",
                )
            })?;
            let eff_style = match style.unwrap_or(OutlineStyle::None) {
                OutlineStyle::Solid => BorderStyle::Solid,
                OutlineStyle::Dashed => BorderStyle::Dashed,
                OutlineStyle::Dotted => BorderStyle::Dotted,
                OutlineStyle::Double => BorderStyle::Double,
                OutlineStyle::Hidden => BorderStyle::Hidden,
                OutlineStyle::None => BorderStyle::None,
            };
            sink.push_base_order(
                PropValue::ColumnRuleStyle(eff_style),
                PropertyOrder::OUTLINE_SHORTHAND,
            );
            if let Some(w) = width {
                sink.push_base_order(
                    PropValue::ColumnRuleWidth(w),
                    PropertyOrder::OUTLINE_SHORTHAND,
                );
            } else if matches!(eff_style, BorderStyle::None | BorderStyle::Hidden) {
                sink.push_base_order(
                    PropValue::ColumnRuleWidth(LengthExpr::Px(0.0)),
                    PropertyOrder::OUTLINE_SHORTHAND,
                );
            } else {
                sink.push_base_order(
                    PropValue::ColumnRuleWidth(LengthExpr::Px(3.0)),
                    PropertyOrder::OUTLINE_SHORTHAND,
                );
            }
            if let Some(c) = color {
                sink.push_base_order(
                    PropValue::ColumnRuleColor(c),
                    PropertyOrder::OUTLINE_SHORTHAND,
                );
            }
        }
        "column-rule-width" => {
            let w = parse_outline_width_expr(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'thin', 'medium', 'thick', or a non-negative CSS length",
                )
            })?;
            sink.push_base_order(PropValue::ColumnRuleWidth(w), PropertyOrder::OUTLINE_LONGHAND);
        }
        "column-rule-style" => {
            let st = match parse_outline_style_kw(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'none', 'hidden', 'solid', 'dashed', 'dotted', or 'double'",
                )
            })? {
                OutlineStyle::Solid => BorderStyle::Solid,
                OutlineStyle::Dashed => BorderStyle::Dashed,
                OutlineStyle::Dotted => BorderStyle::Dotted,
                OutlineStyle::Double => BorderStyle::Double,
                OutlineStyle::Hidden => BorderStyle::Hidden,
                OutlineStyle::None => BorderStyle::None,
            };
            sink.push_base_order(
                PropValue::ColumnRuleStyle(st),
                PropertyOrder::OUTLINE_LONGHAND,
            );
        }
        "column-rule-color" => {
            let c = parse_css_color_expr(val, None).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "a valid CSS color or 'currentColor'",
                )
            })?;
            sink.push_base_order(
                PropValue::ColumnRuleColor(c),
                PropertyOrder::OUTLINE_LONGHAND,
            );
        }
        "place-items" => {
            let (ai, ji) = parse_css_place_items(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "1 or 2 alignment values (e.g. 'center', 'end center', 'safe center')",
                )
            })?;
            sink.push_base_order(PropValue::AlignItems(ai), PropertyOrder::PLACE_ITEMS);
            sink.push_base_order(PropValue::JustifyItems(ji), PropertyOrder::PLACE_ITEMS);
        }
        "place-self" => {
            let (as_, js) = parse_css_place_self(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "1 or 2 alignment values (e.g. 'center', 'start end', 'safe center')",
                )
            })?;
            sink.push_base_order(PropValue::AlignSelf(as_), PropertyOrder::PLACE_SELF);
            sink.push_base_order(PropValue::JustifySelf(js), PropertyOrder::PLACE_SELF);
        }
        "place-content" => {
            let (ac, jc) = parse_css_place_content(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "1 or 2 content alignment values (e.g. 'center', 'space-between center')",
                )
            })?;
            sink.push_base_order(PropValue::AlignContent(ac), PropertyOrder::PLACE_CONTENT);
            sink.push_base_order(PropValue::JustifyContent(jc), PropertyOrder::PLACE_CONTENT);
        }
        "align-items" => {
            let ai = parse_css_align_items_single(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'start', 'end', 'center', 'safe center', 'baseline', or 'stretch'",
                )
            })?;
            sink.push_base(PropValue::AlignItems(ai));
        }
        "justify-items" => {
            let ji = parse_css_justify_items_single(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'start', 'end', 'center', 'safe center', 'stretch', or 'normal'",
                )
            })?;
            sink.push_base(PropValue::JustifyItems(ji));
        }
        "align-self" => {
            let as_ = parse_css_align_self_single(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'auto', 'start', 'end', 'center', 'safe center', 'baseline', or 'stretch'",
                )
            })?;
            sink.push_base(PropValue::AlignSelf(as_));
        }
        "justify-self" => {
            let js = parse_css_justify_self_single(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'auto', 'start', 'end', 'center', 'safe center', or 'stretch'",
                )
            })?;
            sink.push_base(PropValue::JustifySelf(js));
        }
        "align-content" => {
            let ac = parse_css_align_content_single(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'normal', 'start', 'end', 'center', 'space-between', 'space-around', 'space-evenly', 'baseline', or 'stretch'",
                )
            })?;
            sink.push_base(PropValue::AlignContent(ac));
        }
        "justify-content" => {
            let jc = parse_css_justify_content_single(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'normal', 'start', 'end', 'center', 'space-between', 'space-around', 'space-evenly', or 'stretch'",
                )
            })?;
            sink.push_base(PropValue::JustifyContent(jc));
        }
        "opacity" => {
            let v: f32 = if let Some(p) = val.strip_suffix('%') {
                p.trim().parse::<f32>().map(|n| n / 100.0).map_err(|_| {
                    invalid_arbitrary_val_error(raw_token, prop, val, "a number in 0..=1 or percentage")
                })?
            } else {
                val.parse::<f32>().map_err(|_| {
                    invalid_arbitrary_val_error(raw_token, prop, val, "a number in 0..=1 or percentage")
                })?
            };
            if v.is_finite() {
                sink.push_base(PropValue::Opacity(v.clamp(0.0, 1.0)));
            } else {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "a finite number in 0..=1 or percentage",
                ));
            }
        }
        "width" | "height" | "min-width" | "max-width" | "min-height" | "max-height" | "inline-size" | "block-size" | "min-inline-size" | "max-inline-size" | "min-block-size" | "max-block-size" => {
            let size = match val {
                "auto" => SizeExpr::Auto,
                "none" => SizeExpr::None,
                "min-content" => SizeExpr::MinContent,
                "max-content" => SizeExpr::MaxContent,
                "fit-content" => SizeExpr::FitContent,
                _ => SizeExpr::Length(parse_css_length_expr(val).ok_or_else(|| {
                    invalid_arbitrary_val_error(
                        raw_token,
                        prop,
                        val,
                        "'auto', 'none', 'min-content', 'max-content', 'fit-content', or a CSS length/calc(...)",
                    )
                })?),
            };
            let pv = match prop {
                "width" | "inline-size" => PropValue::Width(size),
                "height" | "block-size" => PropValue::Height(size),
                "min-width" | "min-inline-size" => PropValue::MinWidth(size),
                "max-width" | "max-inline-size" => PropValue::MaxWidth(size),
                "min-height" | "min-block-size" => PropValue::MinHeight(size),
                _ => PropValue::MaxHeight(size),
            };
            sink.push_base(pv);
        }
        "padding" => {
            let len = parse_css_length_expr(val).ok_or_else(|| {
                invalid_arbitrary_val_error(raw_token, prop, val, "a CSS length, percentage, or calc(...)")
            })?;
            sink.push_base_order(PropValue::PaddingTop(len.clone()), PropertyOrder::PADDING_ALL);
            sink.push_base_order(PropValue::PaddingRight(len.clone()), PropertyOrder::PADDING_ALL);
            sink.push_base_order(PropValue::PaddingBottom(len.clone()), PropertyOrder::PADDING_ALL);
            sink.push_base_order(PropValue::PaddingLeft(len), PropertyOrder::PADDING_ALL);
        }
        "margin" => {
            let off = if val == "auto" {
                OffsetExpr::Auto
            } else {
                OffsetExpr::Length(parse_css_length_expr(val).ok_or_else(|| {
                    invalid_arbitrary_val_error(
                        raw_token,
                        prop,
                        val,
                        "'auto', a CSS length, percentage, or calc(...)",
                    )
                })?)
            };
            sink.push_base_order(PropValue::MarginTop(off.clone()), PropertyOrder::MARGIN_ALL);
            sink.push_base_order(PropValue::MarginRight(off.clone()), PropertyOrder::MARGIN_ALL);
            sink.push_base_order(PropValue::MarginBottom(off.clone()), PropertyOrder::MARGIN_ALL);
            sink.push_base_order(PropValue::MarginLeft(off), PropertyOrder::MARGIN_ALL);
        }
        "gap" => {
            let len = parse_css_length_expr(val).ok_or_else(|| {
                invalid_arbitrary_val_error(raw_token, prop, val, "a CSS length, percentage, or calc(...)")
            })?;
            sink.push_base_order(PropValue::GapX(len.clone()), PropertyOrder::GAP_ALL);
            sink.push_base_order(PropValue::GapY(len), PropertyOrder::GAP_ALL);
        }
        "z-index" => {
            if val == "auto" {
                sink.push_base(PropValue::ZIndex(ZIndex::Auto));
            } else if let Ok(z) = val.parse::<i16>() {
                sink.push_base(PropValue::ZIndex(ZIndex::Value(z)));
            } else {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'auto' or an integer",
                ));
            }
        }
        "visibility" => match val {
            "visible" => sink.push_base(PropValue::Visibility(Visibility::Visible)),
            "hidden" => sink.push_base(PropValue::Visibility(Visibility::Hidden)),
            "collapse" => sink.push_base(PropValue::Visibility(Visibility::Collapse)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'visible', 'hidden', or 'collapse'",
                ));
            }
        },
        "pointer-events" => match val {
            "none" => sink.push_base(PropValue::PointerEvents(PointerEvents::None)),
            "auto" => sink.push_base(PropValue::PointerEvents(PointerEvents::Auto)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'auto' or 'none'",
                ));
            }
        },
        "user-select" => match val {
            "none" => sink.push_base(PropValue::UserSelect(UserSelect::None)),
            "text" => sink.push_base(PropValue::UserSelect(UserSelect::Text)),
            "all" => sink.push_base(PropValue::UserSelect(UserSelect::All)),
            "auto" => sink.push_base(PropValue::UserSelect(UserSelect::Auto)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'auto', 'none', 'text', or 'all'",
                ));
            }
        },
        "cursor" => {
            let spec = parse_cursor_spec(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "a standard CSS cursor keyword or url(...)",
                )
            })?;
            sink.push_base(PropValue::Cursor(spec));
        }
        "font-feature-settings" => {
            sink.push_base(PropValue::FontFeatures(parse_font_feature_list(val)));
        }
        "filter" => {
            let decl = parse_filter_decl_str(val, false).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'none' or CSS filter functions like blur(4px), brightness(120%), contrast(150%)",
                )
            })?;
            sink.push_base(PropValue::Filter(decl));
        }
        "backdrop-filter" => {
            let decl = parse_filter_decl_str(val, true).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'none' or CSS filter functions like blur(8px), invert(90%), sepia(85%), hue-rotate(150deg)",
                )
            })?;
            sink.push_base(PropValue::BackdropFilter(decl));
        }
        "transform" => {
            let decl = parse_transform_decl_str(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'none' or CSS transform functions like translateX(8px), rotate(12deg), scale(1.1)",
                )
            })?;
            sink.push_base(PropValue::Transform(decl));
        }
        "transform-origin" => {
            let (x, y) = super::visual::parse_bg_position_arbitrary(val).ok_or_else(|| {
                invalid_arbitrary_val_error(raw_token, prop, val, "position coordinates like 'center', '50% 50%', or 'top left'")
            })?;
            sink.push_base(PropValue::TransformOrigin(crate::storage::RefSpec::new([
                bg_coord_to_length_expr(x),
                bg_coord_to_length_expr(y),
                LengthExpr::Px(0.0),
            ])));
        }
        "perspective" => {
            if val.eq_ignore_ascii_case("none") {
                sink.push_base(PropValue::Perspective(None));
            } else {
                let len = parse_css_length_expr(val).ok_or_else(|| {
                    invalid_arbitrary_val_error(raw_token, prop, val, "'none' or a positive CSS length like '220px'")
                })?;
                if let LengthExpr::Px(px) = len
                    && (!px.is_finite() || px < 0.0) {
                        return Err(invalid_arbitrary_val_error(
                            raw_token,
                            prop,
                            val,
                            "'none' or a non-negative CSS length like '220px'",
                        ));
                    }
                sink.push_base(PropValue::Perspective(Some(len)));
            }
        }
        "perspective-origin" => {
            let (x, y) = super::visual::parse_bg_position_arbitrary(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "position coordinates like 'center', '20% 30%', or 'top left'",
                )
            })?;
            sink.push_base(PropValue::PerspectiveOrigin(crate::storage::RefSpec::new([
                bg_coord_to_length_expr(x),
                bg_coord_to_length_expr(y),
            ])));
        }
        "transform-style" => match val {
            "flat" => sink.push_base(PropValue::TransformStyle(TransformStyle::Flat)),
            "preserve-3d" => sink.push_base(PropValue::TransformStyle(TransformStyle::Preserve3d)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'flat' or 'preserve-3d'",
                ));
            }
        },
        "backface-visibility" => match val {
            "visible" => sink.push_base(PropValue::BackfaceVisibility(BackfaceVisibility::Visible)),
            "hidden" => sink.push_base(PropValue::BackfaceVisibility(BackfaceVisibility::Hidden)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'visible' or 'hidden'",
                ));
            }
        },
        "box-shadow" => {
            let decl = parse_box_shadow_list(val).ok_or_else(|| {
                invalid_arbitrary_val_error(raw_token, prop, val, "'none' or CSS box-shadow syntax '<x> <y> [blur] [spread] <color>'")
            })?;
            sink.push_base(PropValue::BoxShadow(decl));
        }
        "will-change" => {
            sink.set_compositor_hint(parse_will_change_hint(val));
        }
        "accent-color" => {
            let v = parse_color_or_auto(val).ok_or_else(|| {
                invalid_arbitrary_val_error(raw_token, prop, val, "'auto' or a valid CSS color")
            })?;
            sink.push_base(PropValue::AccentColor(v));
        }
        "caret-color" => {
            let v = parse_color_or_auto(val).ok_or_else(|| {
                invalid_arbitrary_val_error(raw_token, prop, val, "'auto' or a valid CSS color")
            })?;
            sink.push_base(PropValue::CaretColor(v));
        }
        "appearance" => match val {
            "none" => sink.push_base(PropValue::Appearance(Appearance::None)),
            "auto" => sink.push_base(PropValue::Appearance(Appearance::Auto)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'none' or 'auto'",
                ));
            }
        },
        "animation" => {
            sink.push_base(PropValue::Animation(crate::storage::RefSpec::new(
                parse_animation_spec(val),
            )));
        }
        "transition-property" => {
            let target = super::spec_ast::parse_transition_props_strict(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'none', 'all', or a comma-separated list of known CSS property names",
                )
            })?;
            sink.push_base(PropValue::TransitionProperty(target));
        }
        "transition-duration" => {
            if let Some((var_name, fb)) = crate::theme::split_balanced_var_expr(val) {
                if !var_name.starts_with("--") || var_name.len() <= 2 {
                    return Err(invalid_arbitrary_val_error(
                        raw_token,
                        prop,
                        val,
                        "var(--token) or a CSS duration like '150ms' or '0.2s'",
                    ));
                }
                let fallback_ms = fb.and_then(|f| parse_time_ms(f.trim()));
                sink.push_base(PropValue::TransitionDuration(
                    crate::values::DurationExpr::Token {
                        token: crate::token::TokenRef::from_owned_name(var_name),
                        fallback_ms,
                    },
                ));
            } else {
                let ms = parse_time_ms(val).ok_or_else(|| {
                    invalid_arbitrary_val_error(raw_token, prop, val, "a CSS duration like '150ms' or '0.2s'")
                })?;
                sink.push_base(PropValue::TransitionDuration(
                    crate::values::DurationExpr::Ms(ms.max(0.0)),
                ));
            }
        }
        "transition-delay" => {
            if let Some((var_name, fb)) = crate::theme::split_balanced_var_expr(val) {
                if !var_name.starts_with("--") || var_name.len() <= 2 {
                    return Err(invalid_arbitrary_val_error(
                        raw_token,
                        prop,
                        val,
                        "var(--token) or a CSS duration like '100ms' or '0.1s'",
                    ));
                }
                let fallback_ms = fb.and_then(|f| parse_time_ms(f.trim()));
                sink.push_base(PropValue::TransitionDelay(
                    crate::values::DurationExpr::Token {
                        token: crate::token::TokenRef::from_owned_name(var_name),
                        fallback_ms,
                    },
                ));
            } else {
                let ms = parse_time_ms(val).ok_or_else(|| {
                    invalid_arbitrary_val_error(raw_token, prop, val, "a CSS duration like '100ms' or '0.1s'")
                })?;
                sink.push_base(PropValue::TransitionDelay(
                    crate::values::DurationExpr::Ms(ms),
                ));
            }
        }
        "transition-timing-function" => {
            let e = parse_easing_spec(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'linear', 'ease', 'ease-in-out', cubic-bezier(...), or steps(...)",
                )
            })?;
            sink.push_base(PropValue::TransitionTiming(e));
        }
        "container-name" => {
            let name = if val == "none" {
                None
            } else {
                Some(Arc::from(val))
            };
            sink.push_base(PropValue::ContainerName(ContainerNameSpec(name)));
        }
        "container-type" => match val {
            "normal" => sink.push_base(PropValue::ContainerType(ContainerType::Normal)),
            "inline-size" => sink.push_base(PropValue::ContainerType(ContainerType::InlineSize)),
            "size" => sink.push_base(PropValue::ContainerType(ContainerType::Size)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'normal', 'inline-size', or 'size'",
                ));
            }
        },
        "grid-auto-flow" => {
            let norm: Vec<String> = val
                .split_whitespace()
                .map(|s| s.to_ascii_lowercase())
                .collect();
            let flow = match norm.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
                ["row"] => Some(GridAutoFlow::Row),
                ["column"] => Some(GridAutoFlow::Col),
                ["dense"] => Some(GridAutoFlow::Dense),
                ["row", "dense"] | ["dense", "row"] => Some(GridAutoFlow::RowDense),
                ["column", "dense"] | ["dense", "column"] => Some(GridAutoFlow::ColDense),
                _ => None,
            }
            .ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'row', 'column', 'dense', 'row dense', or 'column dense'",
                )
            })?;
            sink.set_grid_auto_flow(flow);
        }
        "grid-auto-columns" | "grid-auto-rows" => {
            let track = super::layout::parse_grid_track(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "a CSS grid track like 'auto', 'min-content', '28px', '1fr', or 'minmax(36px,1fr)'",
                )
            })?;
            if prop == "grid-auto-columns" {
                sink.set_grid_auto_columns(track);
            } else {
                sink.set_grid_auto_rows(track);
            }
        }
        "grid-column" | "grid-row" => {
            let (s, e) = super::layout::parse_grid_line_pair(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "a CSS grid line or range like '2', 'span 2', or '1 / 3'",
                )
            })?;
            if prop == "grid-column" {
                sink.set_grid_col(s, e);
            } else {
                sink.set_grid_row(s, e);
            }
        }
        "grid-column-start" | "grid-column-end" | "grid-row-start" | "grid-row-end" => {
            let line = super::layout::parse_grid_line_atom(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "a CSS grid line like 'auto', '1', '-1', or 'span 2'",
                )
            })?;
            match prop {
                "grid-column-start" => sink.set_grid_col(Some(line), None),
                "grid-column-end" => sink.set_grid_col(None, Some(line)),
                "grid-row-start" => sink.set_grid_row(Some(line), None),
                _ => sink.set_grid_row(None, Some(line)),
            }
        }
        "grid-template-columns" | "grid-template-rows" => {
            let bracketed = format!("[{val}]");
            if let Some(spec) = super::layout::parse_grid_template_spec(val)
                .or_else(|| super::layout::parse_grid_template_spec(&bracketed))
            {
                if prop == "grid-template-columns" {
                    sink.set_grid_template_columns_spec(spec);
                } else {
                    sink.set_grid_template_rows_spec(spec);
                }
            } else if let Some(spec) = super::theme_vars::parse_dynamic_grid_template(val) {
                if prop == "grid-template-columns" {
                    sink.push_base(PropValue::GridTemplateColumns(spec));
                } else {
                    sink.push_base(PropValue::GridTemplateRows(spec));
                }
            } else {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "grid tracks like '240px 1fr', 'repeat(auto-fit, minmax(100px, 1fr))', or 'subgrid'",
                ));
            }
        }
        "flex-wrap" => match val.trim() {
            "nowrap" => sink.push_base(PropValue::FlexWrap(FlexWrap::Nowrap)),
            "wrap" => sink.push_base(PropValue::FlexWrap(FlexWrap::Wrap)),
            "wrap-reverse" => sink.push_base(PropValue::FlexWrap(FlexWrap::WrapReverse)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'nowrap', 'wrap', or 'wrap-reverse'",
                ));
            }
        },
        "flex-flow" => {
            let mut parsed_any = false;
            for part in val.split_whitespace() {
                match part {
                    "row" => {
                        sink.push_base(PropValue::FlexDirection(FlexDirection::Row));
                        parsed_any = true;
                    }
                    "row-reverse" => {
                        sink.push_base(PropValue::FlexDirection(FlexDirection::RowReverse));
                        parsed_any = true;
                    }
                    "column" => {
                        sink.push_base(PropValue::FlexDirection(FlexDirection::Col));
                        parsed_any = true;
                    }
                    "column-reverse" => {
                        sink.push_base(PropValue::FlexDirection(FlexDirection::ColReverse));
                        parsed_any = true;
                    }
                    "nowrap" => {
                        sink.push_base(PropValue::FlexWrap(FlexWrap::Nowrap));
                        parsed_any = true;
                    }
                    "wrap" => {
                        sink.push_base(PropValue::FlexWrap(FlexWrap::Wrap));
                        parsed_any = true;
                    }
                    "wrap-reverse" => {
                        sink.push_base(PropValue::FlexWrap(FlexWrap::WrapReverse));
                        parsed_any = true;
                    }
                    _ => {
                        return Err(invalid_arbitrary_val_error(
                            raw_token,
                            prop,
                            val,
                            "flex-direction and/or flex-wrap keywords like 'row wrap' or 'column wrap-reverse'",
                        ));
                    }
                }
            }
            if !parsed_any {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "flex-direction and/or flex-wrap keywords like 'row wrap'",
                ));
            }
        }
        "flex-basis" => {
            let len = super::layout::parse_flex_basis_arbitrary(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'auto', a CSS length/percentage, or calc(...)",
                )
            })?;
            sink.set_flex_basis(len);
        }
        "order" => {
            let ord: i32 = val.trim().parse().map_err(|_| {
                invalid_arbitrary_val_error(raw_token, prop, val, "an integer order value")
            })?;
            sink.set_order(ord);
        }
        "aspect-ratio" => {
            let ar = super::layout::parse_aspect_ratio(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'auto', a positive number, or a ratio like '16/9' or '4 / 3'",
                )
            })?;
            sink.set_aspect_ratio(ar);
        }
        "flex-grow" => {
            let g: f32 = val.parse().map_err(|_| {
                invalid_arbitrary_val_error(raw_token, prop, val, "a non-negative number")
            })?;
            if g.is_finite() && g >= 0.0 {
                sink.push_base(PropValue::FlexGrow(g));
            } else {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "a non-negative finite number",
                ));
            }
        }
        "flex-shrink" => {
            let s: f32 = val.parse().map_err(|_| {
                invalid_arbitrary_val_error(raw_token, prop, val, "a non-negative number")
            })?;
            if s.is_finite() && s >= 0.0 {
                sink.push_base(PropValue::FlexShrink(s));
            } else {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "a non-negative finite number",
                ));
            }
        }
        "overflow" => {
            let parts: Vec<&str> = val.split_whitespace().collect();
            let parse_ov = |s: &str| match s {
                "visible" => Some(Overflow::Visible),
                "hidden" => Some(Overflow::Hidden),
                "clip" => Some(Overflow::Clip),
                "scroll" => Some(Overflow::Scroll),
                "auto" => Some(Overflow::Auto),
                _ => None,
            };
            match parts.as_slice() {
                [single] => {
                    let Some(ov) = parse_ov(single) else {
                        return Err(invalid_arbitrary_val_error(
                            raw_token,
                            prop,
                            val,
                            "'visible', 'hidden', 'clip', 'scroll', or 'auto'",
                        ));
                    };
                    sink.push_base_order(PropValue::OverflowX(ov), PropertyOrder::OVERFLOW_ALL);
                    sink.push_base_order(PropValue::OverflowY(ov), PropertyOrder::OVERFLOW_ALL);
                }
                [ox, oy] => {
                    let (Some(vx), Some(vy)) = (parse_ov(ox), parse_ov(oy)) else {
                        return Err(invalid_arbitrary_val_error(
                            raw_token,
                            prop,
                            val,
                            "one or two of 'visible', 'hidden', 'clip', 'scroll', 'auto'",
                        ));
                    };
                    sink.push_base_order(PropValue::OverflowX(vx), PropertyOrder::OVERFLOW_ALL);
                    sink.push_base_order(PropValue::OverflowY(vy), PropertyOrder::OVERFLOW_ALL);
                }
                _ => {
                    return Err(invalid_arbitrary_val_error(
                        raw_token,
                        prop,
                        val,
                        "one or two of 'visible', 'hidden', 'clip', 'scroll', 'auto'",
                    ));
                }
            }
        }
        "overflow-x" => match val {
            "visible" => sink.push_base(PropValue::OverflowX(Overflow::Visible)),
            "hidden" => sink.push_base(PropValue::OverflowX(Overflow::Hidden)),
            "clip" => sink.push_base(PropValue::OverflowX(Overflow::Clip)),
            "scroll" => sink.push_base(PropValue::OverflowX(Overflow::Scroll)),
            "auto" => sink.push_base(PropValue::OverflowX(Overflow::Auto)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'visible', 'hidden', 'clip', 'scroll', or 'auto'",
                ));
            }
        },
        "overflow-y" => match val {
            "visible" => sink.push_base(PropValue::OverflowY(Overflow::Visible)),
            "hidden" => sink.push_base(PropValue::OverflowY(Overflow::Hidden)),
            "clip" => sink.push_base(PropValue::OverflowY(Overflow::Clip)),
            "scroll" => sink.push_base(PropValue::OverflowY(Overflow::Scroll)),
            "auto" => sink.push_base(PropValue::OverflowY(Overflow::Auto)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'visible', 'hidden', 'clip', 'scroll', or 'auto'",
                ));
            }
        },
        "overflow-clip-margin" => {
            // CSS Overflow L3: `<visual-box>? <length [0,∞]>?`
            let mut len_part: Option<&str> = None;
            for part in val.split_whitespace() {
                match part {
                    "padding-box" | "content-box" | "border-box" => {}
                    other => {
                        if len_part.is_some() {
                            return Err(invalid_arbitrary_val_error(
                                raw_token,
                                prop,
                                val,
                                "a non-negative CSS length like '10px' or 'padding-box 8px'",
                            ));
                        }
                        len_part = Some(other);
                    }
                }
            }
            let expr = match len_part {
                Some(s) => {
                    let Some(l) = parse_css_length_expr(s) else {
                        return Err(invalid_arbitrary_val_error(
                            raw_token,
                            prop,
                            val,
                            "a non-negative CSS length like '10px' or '0.5rem'",
                        ));
                    };
                    if let LengthExpr::Px(px) = l
                        && (px < 0.0 || !px.is_finite()) {
                            return Err(invalid_arbitrary_val_error(
                                raw_token,
                                prop,
                                val,
                                "a non-negative CSS length",
                            ));
                        }
                    l
                }
                None => LengthExpr::Px(0.0),
            };
            sink.push_base(PropValue::OverflowClipMargin(expr));
        }
        "background-size" => {
            let sizes = super::visual::parse_bg_size_list(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'auto', 'cover', 'contain', or '<width> [<height>]' (comma-separated for multi-layer)",
                )
            })?;
            sink.set_bg_size_list(sizes);
        }
        "background-repeat" => {
            let reps = super::visual::parse_bg_repeat_list(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'repeat', 'no-repeat', 'repeat-x', 'repeat-y', 'space', or 'round' (comma-separated for multi-layer)",
                )
            })?;
            sink.set_bg_repeat_list(reps);
        }
        "background-position" => {
            let positions = super::visual::parse_bg_position_list(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "a CSS position like 'center', 'top left', 'right 12px bottom 8px', or comma-separated layers",
                )
            })?;
            sink.set_bg_position_list(positions);
        }
        "background-origin" => {
            let origins = super::visual::parse_bg_origin_list(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'border-box', 'padding-box', or 'content-box' (comma-separated for multi-layer)",
                )
            })?;
            sink.set_bg_origin_list(origins);
        }
        "background-clip" => {
            let parse_clip = |s: &str| match s.trim() {
                "border-box" => Some(BgClip::Border),
                "padding-box" => Some(BgClip::Padding),
                "content-box" => Some(BgClip::Content),
                "text" => Some(BgClip::Text),
                _ => None,
            };
            let mut clips = Vec::new();
            for part in val.split(',') {
                let Some(c) = parse_clip(part) else {
                    return Err(invalid_arbitrary_val_error(
                        raw_token,
                        prop,
                        val,
                        "'border-box', 'padding-box', 'content-box', or 'text'",
                    ));
                };
                clips.push(c);
            }
            if clips.is_empty() {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'border-box', 'padding-box', 'content-box', or 'text'",
                ));
            }
            sink.push_base_order(PropValue::BackgroundClip(clips[0]), PropertyOrder::BG_MISC);
        }
        "background-blend-mode" => {
            let parse_bm = |s: &str| match s.trim() {
                "normal" => Some(BgBlendMode::Normal),
                "multiply" => Some(BgBlendMode::Multiply),
                "screen" => Some(BgBlendMode::Screen),
                "overlay" => Some(BgBlendMode::Overlay),
                "darken" => Some(BgBlendMode::Darken),
                "lighten" => Some(BgBlendMode::Lighten),
                "color-dodge" => Some(BgBlendMode::ColorDodge),
                "color-burn" => Some(BgBlendMode::ColorBurn),
                "hard-light" => Some(BgBlendMode::HardLight),
                "soft-light" => Some(BgBlendMode::SoftLight),
                "difference" => Some(BgBlendMode::Difference),
                "exclusion" => Some(BgBlendMode::Exclusion),
                "hue" => Some(BgBlendMode::Hue),
                "saturation" => Some(BgBlendMode::Saturation),
                "color" => Some(BgBlendMode::Color),
                "luminosity" => Some(BgBlendMode::Luminosity),
                _ => None,
            };
            let mut modes = Vec::new();
            for part in val.split(',') {
                let Some(bm) = parse_bm(part) else {
                    return Err(invalid_arbitrary_val_error(
                        raw_token,
                        prop,
                        val,
                        "a CSS blend mode such as 'multiply', 'screen', 'overlay', or 'color-dodge'",
                    ));
                };
                modes.push(bm);
            }
            if modes.is_empty() {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "a CSS blend mode",
                ));
            }
            let mut m = crate::values::BgModifiers::empty();
            if modes.len() == 1 {
                m.blend = Some(modes[0]);
            } else {
                m.blend = Some(modes[0]);
                m.blend_list = Some(Arc::from(modes));
            }
            sink.push_base_order(
                PropValue::BackgroundImage(crate::values::BgImageDecl::modifiers(m)),
                PropertyOrder::BG_MISC,
            );
        }
        "color-scheme" => match val {
            "normal" => sink.push_base(PropValue::ColorScheme(ColorScheme::Normal)),
            "dark" => sink.push_base(PropValue::ColorScheme(ColorScheme::Dark)),
            "light" => sink.push_base(PropValue::ColorScheme(ColorScheme::Light)),
            "light dark" => sink.push_base(PropValue::ColorScheme(ColorScheme::LightDark)),
            "only dark" => sink.push_base(PropValue::ColorScheme(ColorScheme::OnlyDark)),
            "only light" => sink.push_base(PropValue::ColorScheme(ColorScheme::OnlyLight)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'normal', 'light', 'dark', 'light dark', 'only light', or 'only dark'",
                ));
            }
        },
        "text-shadow" => {
            let decl = parse_text_shadow_list_with_opts(val, None).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'none' or '<offset-x> <offset-y> [<blur>] [<color>]'",
                )
            })?;
            sink.push_base(PropValue::TextShadow(decl));
        }
        "text-decoration" => {
            let mut line_bits = TextDecorationLine::EMPTY;
            let mut has_none = false;
            let mut style_opt: Option<TextDecorationStyle> = None;
            let mut color_opt: Option<crate::values::ColorExpr<crate::storage::OwnedStorage>> = None;
            let mut thick_opt: Option<TextDecorationThickness> = None;
            for part in split_top_level_whitespace(val) {
                match part {
                    "none" => has_none = true,
                    "underline" => line_bits = line_bits.apply(TextDecorationLine::UNDERLINE),
                    "overline" => line_bits = line_bits.apply(TextDecorationLine::OVERLINE),
                    "line-through" => line_bits = line_bits.apply(TextDecorationLine::LINE_THROUGH),
                    "solid" => style_opt = Some(TextDecorationStyle::Solid),
                    "double" => style_opt = Some(TextDecorationStyle::Double),
                    "dotted" => style_opt = Some(TextDecorationStyle::Dotted),
                    "dashed" => style_opt = Some(TextDecorationStyle::Dashed),
                    "wavy" => style_opt = Some(TextDecorationStyle::Wavy),
                    "auto" => thick_opt = Some(TextDecorationThickness::Auto),
                    "from-font" => thick_opt = Some(TextDecorationThickness::FromFont),
                    other => {
                        if let Some(len) = parse_css_length_expr(other) {
                            let px = match len {
                                LengthExpr::Px(v) if v >= 0.0 => Some(v),
                                LengthExpr::Rem(v) if v >= 0.0 => Some(v * 16.0),
                                _ => None,
                            };
                            if let Some(v) = px {
                                thick_opt = Some(TextDecorationThickness::Px(v));
                                continue;
                            }
                        }
                        if let Some(c) = parse_css_color_expr(other, None) {
                            color_opt = Some(c);
                            continue;
                        }
                        return Err(invalid_arbitrary_val_error(
                            raw_token,
                            prop,
                            val,
                            "text-decoration line/style/color/thickness tokens",
                        ));
                    }
                }
            }
            let any_set = has_none
                || !line_bits.is_empty()
                || style_opt.is_some()
                || color_opt.is_some()
                || thick_opt.is_some();
            if !any_set {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "text-decoration line/style/color/thickness tokens",
                ));
            }
            if has_none {
                sink.push_base(PropValue::TextDecorationLine(TextDecorationLine::NONE));
            } else if !line_bits.is_empty() {
                sink.push_base(PropValue::TextDecorationLine(line_bits));
            }
            if let Some(st) = style_opt {
                sink.push_base(PropValue::TextDecorationStyle(st));
            }
            if let Some(c) = color_opt {
                sink.push_base(PropValue::TextDecorationColor(c));
            }
            if let Some(th) = thick_opt {
                sink.push_base(PropValue::TextDecorationThickness(th));
            }
        }
        "text-decoration-line" => {
            let mut bits = TextDecorationLine::EMPTY;
            let mut has_none = false;
            for part in split_top_level_whitespace(val) {
                match part {
                    "none" => has_none = true,
                    "underline" => bits = bits.apply(TextDecorationLine::UNDERLINE),
                    "overline" => bits = bits.apply(TextDecorationLine::OVERLINE),
                    "line-through" => bits = bits.apply(TextDecorationLine::LINE_THROUGH),
                    _ => {
                        return Err(invalid_arbitrary_val_error(
                            raw_token,
                            prop,
                            val,
                            "'none', 'underline', 'overline', or 'line-through'",
                        ));
                    }
                }
            }
            if has_none && bits.is_empty() {
                sink.push_base(PropValue::TextDecorationLine(TextDecorationLine::NONE));
            } else if !bits.is_empty() && !has_none {
                sink.push_base(PropValue::TextDecorationLine(bits));
            } else {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'none', 'underline', 'overline', or 'line-through'",
                ));
            }
        }
        "text-decoration-style" => {
            let st = match val {
                "solid" => TextDecorationStyle::Solid,
                "double" => TextDecorationStyle::Double,
                "dotted" => TextDecorationStyle::Dotted,
                "dashed" => TextDecorationStyle::Dashed,
                "wavy" => TextDecorationStyle::Wavy,
                _ => {
                    return Err(invalid_arbitrary_val_error(
                        raw_token,
                        prop,
                        val,
                        "'solid', 'double', 'dotted', 'dashed', or 'wavy'",
                    ));
                }
            };
            sink.push_base(PropValue::TextDecorationStyle(st));
        }
        "text-decoration-color" => {
            let c = parse_css_color_expr(val, None).ok_or_else(|| {
                invalid_arbitrary_val_error(raw_token, prop, val, "a CSS color")
            })?;
            sink.push_base(PropValue::TextDecorationColor(c));
        }
        "text-decoration-thickness" => {
            let th = match val {
                "auto" => TextDecorationThickness::Auto,
                "from-font" => TextDecorationThickness::FromFont,
                other => match parse_css_length_expr(other) {
                    Some(LengthExpr::Px(v)) if v >= 0.0 => TextDecorationThickness::Px(v),
                    Some(LengthExpr::Rem(v)) if v >= 0.0 => TextDecorationThickness::Px(v * 16.0),
                    _ => {
                        return Err(invalid_arbitrary_val_error(
                            raw_token,
                            prop,
                            val,
                            "'auto', 'from-font', or a non-negative length",
                        ));
                    }
                },
            };
            sink.push_base(PropValue::TextDecorationThickness(th));
        }
        "text-underline-offset" => {
            let uo = match val {
                "auto" => TextUnderlineOffset::Auto,
                other => match parse_css_length_expr(other) {
                    Some(LengthExpr::Px(v)) => TextUnderlineOffset::Px(v),
                    Some(LengthExpr::Rem(v)) => TextUnderlineOffset::Px(v * 16.0),
                    _ => {
                        return Err(invalid_arbitrary_val_error(
                            raw_token,
                            prop,
                            val,
                            "'auto' or a length such as '2px' or '-2px'",
                        ));
                    }
                },
            };
            sink.push_base(PropValue::TextUnderlineOffset(uo));
        }
        "text-decoration-skip-ink" => {
            let skip = match val {
                "auto" => TextDecorationSkipInk::Auto,
                "none" => TextDecorationSkipInk::None,
                "all" => TextDecorationSkipInk::All,
                _ => {
                    return Err(invalid_arbitrary_val_error(
                        raw_token,
                        prop,
                        val,
                        "'auto', 'none', or 'all'",
                    ));
                }
            };
            sink.push_base(PropValue::TextDecorationSkipInk(skip));
        }
        "text-overflow" => {
            let to = match val {
                "clip" => TextOverflow::Clip,
                "ellipsis" => TextOverflow::Ellipsis,
                _ => {
                    return Err(invalid_arbitrary_val_error(
                        raw_token,
                        prop,
                        val,
                        "'clip' or 'ellipsis'",
                    ));
                }
            };
            sink.push_base(PropValue::TextOverflow(to));
        }
        "line-clamp" | "-webkit-line-clamp" => {
            if val == "none" {
                sink.push_base(PropValue::LineClamp(LineClamp::None));
            } else if let Ok(n) = val.parse::<u16>() {
                if n >= 1 {
                    sink.push_base(PropValue::LineClamp(LineClamp::Lines(n)));
                } else {
                    return Err(invalid_arbitrary_val_error(
                        raw_token,
                        prop,
                        val,
                        "'none' or a positive integer",
                    ));
                }
            } else {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'none' or a positive integer",
                ));
            }
        }
        "letter-spacing" => {
            if val == "normal" {
                sink.push_base(PropValue::LetterSpacing(
                    crate::values::LetterSpacingExpr::Normal,
                ));
            } else if let Some(len) = parse_css_length_expr(val) {
                sink.push_base(PropValue::LetterSpacing(
                    crate::values::LetterSpacingExpr::Length(len),
                ));
            } else {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'normal' or a length such as '0.18em' or '2px'",
                ));
            }
        }
        "object-fit" => match val {
            "contain" => sink.push_base(PropValue::ObjectFit(ObjectFit::Contain)),
            "cover" => sink.push_base(PropValue::ObjectFit(ObjectFit::Cover)),
            "fill" => sink.push_base(PropValue::ObjectFit(ObjectFit::Fill)),
            "none" => sink.push_base(PropValue::ObjectFit(ObjectFit::None)),
            "scale-down" => sink.push_base(PropValue::ObjectFit(ObjectFit::ScaleDown)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'contain', 'cover', 'fill', 'none', or 'scale-down'",
                ));
            }
        },
        "object-position" => {
            let (x, y) = super::visual::parse_bg_position_arbitrary(val).ok_or_else(|| {
                invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "CSS <position> such as 'center', '15% 85%', or '100% 100%'",
                )
            })?;
            sink.push_base(PropValue::ObjectPosition(Position2D::from_bg_coords(x, y)));
        }
        "box-sizing" => match val {
            "border-box" => sink.push_base(PropValue::BoxSizing(BoxSizing::Border)),
            "content-box" => sink.push_base(PropValue::BoxSizing(BoxSizing::Content)),
            _ => {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'border-box' or 'content-box'",
                ));
            }
        },
        "content" => {
            let trimmed = raw_val.trim();
            if trimmed.eq_ignore_ascii_case("none") {
                sink.push_base(PropValue::Content(crate::values::ContentSpec::None));
            } else if trimmed.eq_ignore_ascii_case("normal") {
                sink.push_base(PropValue::Content(crate::values::ContentSpec::Normal));
            } else if trimmed.eq_ignore_ascii_case("open-quote") {
                sink.push_base(PropValue::Content(crate::values::ContentSpec::OpenQuote));
            } else if trimmed.eq_ignore_ascii_case("close-quote") {
                sink.push_base(PropValue::Content(crate::values::ContentSpec::CloseQuote));
            } else if let Some(text) = super::typography::decode_quoted_content(trimmed) {
                sink.push_base(PropValue::Content(crate::values::ContentSpec::Text(
                    Arc::from(text),
                )));
            } else {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'none', 'normal', or a quoted string such as '\"SPEC\"' or \"'SPEC'\"",
                ));
            }
        }
        "word-spacing" => {
            if val == "normal" {
                sink.push_base(PropValue::WordSpacing(LengthExpr::Px(0.0)));
            } else if let Some(len) = parse_css_length_expr(val) {
                sink.push_base(PropValue::WordSpacing(len));
            } else {
                return Err(invalid_arbitrary_val_error(
                    raw_token,
                    prop,
                    val,
                    "'normal' or a length such as '0.55em' or '-2px'",
                ));
            }
        }
        _ => return Err(unknown_arbitrary_prop_error(raw_token, prop, raw_val)),
    }

    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::SUPPORTED_ARBITRARY_PROPS;
    use std::collections::BTreeSet;

    #[test]
    fn supported_arbitrary_props_has_exact_1_to_1_match_arm_coverage() {
        let src = include_str!("arbitrary_props.rs");
        let fn_idx = src
            .find("fn try_apply_arbitrary_property")
            .expect("try_apply_arbitrary_property must exist");
        let match_idx = src[fn_idx..]
            .find("match prop {")
            .map(|o| fn_idx + o)
            .expect("match prop block must exist");
        let test_idx = src
            .find("#[cfg(test)]")
            .unwrap_or(src.len());
        let match_body = &src[match_idx..test_idx];

        let mut matched_props = BTreeSet::new();
        for line in match_body.lines() {
            if !line.starts_with("        \"") {
                continue;
            }
            let pat_part = line.split("=>").next().unwrap_or("");
            let mut rest = pat_part;
            while let Some(q1) = rest.find('"') {
                let after = &rest[q1 + 1..];
                let Some(q2) = after.find('"') else { break };
                matched_props.insert(&after[..q2]);
                rest = &after[q2 + 1..];
            }
        }

        let listed_props: BTreeSet<&str> = SUPPORTED_ARBITRARY_PROPS.iter().copied().collect();
        assert_eq!(
            listed_props.len(),
            SUPPORTED_ARBITRARY_PROPS.len(),
            "SUPPORTED_ARBITRARY_PROPS must not contain duplicates"
        );
        let missing_from_list: Vec<&&str> = matched_props.difference(&listed_props).collect();
        let extra_in_list: Vec<&&str> = listed_props.difference(&matched_props).collect();
        assert!(
            missing_from_list.is_empty() && extra_in_list.is_empty(),
            "SUPPORTED_ARBITRARY_PROPS drift detected: missing={missing_from_list:?}, extra={extra_in_list:?}"
        );
    }
}
