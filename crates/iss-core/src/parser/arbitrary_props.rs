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
use super::spec_ast::*;
use super::typography::decode_tailwind_arbitrary_str;
use super::{ParseError, StyleSink};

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
        "scrollbar-width" => match val {
            "auto" => sink.push_base(PropValue::ScrollbarWidth(ScrollbarWidth::Auto)),
            "thin" => sink.push_base(PropValue::ScrollbarWidth(ScrollbarWidth::Thin)),
            "none" => sink.push_base(PropValue::ScrollbarWidth(ScrollbarWidth::None)),
            _ => return Err(ParseError::unknown(raw_token)),
        },
        "scrollbar-color" => {
            let spec = parse_scrollbar_colors_spec(val)
                .ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.push_base(PropValue::ScrollbarColor(spec));
        }
        "scrollbar-gutter" => match val {
            "auto" => sink.push_base(PropValue::ScrollbarGutter(ScrollbarGutter::Auto)),
            "stable" => sink.push_base(PropValue::ScrollbarGutter(ScrollbarGutter::Stable)),
            "stable both-edges" => {
                sink.push_base(PropValue::ScrollbarGutter(ScrollbarGutter::StableBothEdges))
            }
            _ => return Err(ParseError::unknown(raw_token)),
        },
        "color" => {
            let expr =
                parse_css_color_expr(val, None).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.push_base(PropValue::Color(expr));
        }
        "background-color" => {
            let expr =
                parse_css_color_expr(val, None).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.push_base(PropValue::BackgroundColor(expr));
        }
        "background-image" | "background" => {
            if let Some(expr) = parse_css_color_expr(val, None) {
                sink.push_base(PropValue::BackgroundColor(expr));
            } else {
                let decl = parse_bg_image_decl_str(val)
                    .ok_or_else(|| ParseError::unknown(raw_token))?;
                sink.set_bg_image_decl(decl);
            }
        }
        "mask-image" | "mask" => {
            let decl = parse_mask_image_decl_str(val)
                .ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.set_mask_image_decl(decl);
        }
        "clip-path" => {
            let shape =
                parse_clip_shape_spec(val).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.set_clip_path(shape);
        }
        "border-color" => {
            let expr =
                parse_css_color_expr(val, None).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.set_border_color_expr_sides(0b1111, expr);
        }
        "border-radius" => {
            let len = parse_css_length_expr(val).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.push_base_order(
                PropValue::BorderTopLeftRadius(len.clone()),
                PropertyOrder::RADIUS_ALL,
            );
            sink.push_base_order(
                PropValue::BorderTopRightRadius(len.clone()),
                PropertyOrder::RADIUS_ALL,
            );
            sink.push_base_order(
                PropValue::BorderBottomRightRadius(len.clone()),
                PropertyOrder::RADIUS_ALL,
            );
            sink.push_base_order(
                PropValue::BorderBottomLeftRadius(len),
                PropertyOrder::RADIUS_ALL,
            );
        }
        "opacity" => {
            let v: f32 = if let Some(p) = val.strip_suffix('%') {
                p.trim()
                    .parse::<f32>()
                    .map(|n| n / 100.0)
                    .map_err(|_| ParseError::unknown(raw_token))?
            } else {
                val.parse::<f32>()
                    .map_err(|_| ParseError::unknown(raw_token))?
            };
            if v.is_finite() {
                sink.push_base(PropValue::Opacity(v.clamp(0.0, 1.0)));
            } else {
                return Err(ParseError::unknown(raw_token));
            }
        }
        "width" | "height" | "min-width" | "max-width" | "min-height" | "max-height" => {
            let size = match val {
                "auto" => SizeExpr::Auto,
                "none" => SizeExpr::None,
                "min-content" => SizeExpr::MinContent,
                "max-content" => SizeExpr::MaxContent,
                "fit-content" => SizeExpr::FitContent,
                _ => SizeExpr::Length(
                    parse_css_length_expr(val).ok_or_else(|| ParseError::unknown(raw_token))?,
                ),
            };
            let pv = match prop {
                "width" => PropValue::Width(size),
                "height" => PropValue::Height(size),
                "min-width" => PropValue::MinWidth(size),
                "max-width" => PropValue::MaxWidth(size),
                "min-height" => PropValue::MinHeight(size),
                _ => PropValue::MaxHeight(size),
            };
            sink.push_base(pv);
        }
        "padding" => {
            let len = parse_css_length_expr(val).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.push_base_order(PropValue::PaddingTop(len.clone()), PropertyOrder::PADDING_ALL);
            sink.push_base_order(PropValue::PaddingRight(len.clone()), PropertyOrder::PADDING_ALL);
            sink.push_base_order(PropValue::PaddingBottom(len.clone()), PropertyOrder::PADDING_ALL);
            sink.push_base_order(PropValue::PaddingLeft(len), PropertyOrder::PADDING_ALL);
        }
        "margin" => {
            let off = if val == "auto" {
                OffsetExpr::Auto
            } else {
                OffsetExpr::Length(
                    parse_css_length_expr(val).ok_or_else(|| ParseError::unknown(raw_token))?,
                )
            };
            sink.push_base_order(PropValue::MarginTop(off.clone()), PropertyOrder::MARGIN_ALL);
            sink.push_base_order(PropValue::MarginRight(off.clone()), PropertyOrder::MARGIN_ALL);
            sink.push_base_order(PropValue::MarginBottom(off.clone()), PropertyOrder::MARGIN_ALL);
            sink.push_base_order(PropValue::MarginLeft(off), PropertyOrder::MARGIN_ALL);
        }
        "gap" => {
            let len = parse_css_length_expr(val).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.push_base_order(PropValue::GapX(len.clone()), PropertyOrder::GAP_ALL);
            sink.push_base_order(PropValue::GapY(len), PropertyOrder::GAP_ALL);
        }
        "z-index" => {
            if val == "auto" {
                sink.push_base(PropValue::ZIndex(ZIndex::Auto));
            } else if let Ok(z) = val.parse::<i16>() {
                sink.push_base(PropValue::ZIndex(ZIndex::Value(z)));
            } else {
                return Err(ParseError::unknown(raw_token));
            }
        }
        "visibility" => match val {
            "visible" => sink.push_base(PropValue::Visibility(Visibility::Visible)),
            "hidden" => sink.push_base(PropValue::Visibility(Visibility::Hidden)),
            "collapse" => sink.push_base(PropValue::Visibility(Visibility::Collapse)),
            _ => return Err(ParseError::unknown(raw_token)),
        },
        "pointer-events" => match val {
            "none" => sink.push_base(PropValue::PointerEvents(PointerEvents::None)),
            "auto" => sink.push_base(PropValue::PointerEvents(PointerEvents::Auto)),
            _ => return Err(ParseError::unknown(raw_token)),
        },
        "user-select" => match val {
            "none" => sink.push_base(PropValue::UserSelect(UserSelect::None)),
            "text" => sink.push_base(PropValue::UserSelect(UserSelect::Text)),
            "all" => sink.push_base(PropValue::UserSelect(UserSelect::All)),
            "auto" => sink.push_base(PropValue::UserSelect(UserSelect::Auto)),
            _ => return Err(ParseError::unknown(raw_token)),
        },
        "cursor" => {
            let spec = parse_cursor_spec(val).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.push_base(PropValue::Cursor(spec));
        }
        "font-feature-settings" => {
            sink.push_base(PropValue::FontFeatures(parse_font_feature_list(val)));
        }
        "filter" => {
            let decl =
                parse_filter_decl_str(val, false).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.push_base(PropValue::Filter(decl));
        }
        "backdrop-filter" => {
            let decl =
                parse_filter_decl_str(val, true).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.push_base(PropValue::BackdropFilter(decl));
        }
        "transform" => {
            let decl =
                parse_transform_decl_str(val).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.push_base(PropValue::Transform(decl));
        }
        "transform-origin" => {
            let (x, y) = super::visual::parse_bg_position_arbitrary(val)
                .ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.push_base(PropValue::TransformOrigin([
                bg_coord_to_length_expr(x),
                bg_coord_to_length_expr(y),
                LengthExpr::Px(0.0),
            ]));
        }
        "box-shadow" => {
            let decl =
                parse_box_shadow_list(val).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.push_base(PropValue::BoxShadow(decl));
        }
        "will-change" => {
            sink.set_compositor_hint(parse_will_change_hint(val));
        }
        "accent-color" => {
            let v = parse_color_or_auto(val).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.push_base(PropValue::AccentColor(v));
        }
        "caret-color" => {
            let v = parse_color_or_auto(val).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.push_base(PropValue::CaretColor(v));
        }
        "animation" => {
            sink.push_base(PropValue::Animation(parse_animation_spec(val)));
        }
        "transition-property" => {
            sink.push_base(PropValue::TransitionProperty(parse_transition_props(val)));
        }
        "transition-duration" => {
            if let Some((var_name, fb)) = crate::theme::split_balanced_var_expr(val) {
                if !var_name.starts_with("--") || var_name.len() <= 2 {
                    return Err(ParseError::unknown(raw_token));
                }
                let fallback_ms = fb.and_then(|f| parse_time_ms(f.trim()));
                sink.push_base(PropValue::TransitionDuration(
                    crate::values::DurationExpr::Token {
                        token: crate::token::TokenRef::from_owned_name(var_name),
                        fallback_ms,
                    },
                ));
            } else {
                let ms = parse_time_ms(val).ok_or_else(|| ParseError::unknown(raw_token))?;
                sink.push_base(PropValue::TransitionDuration(
                    crate::values::DurationExpr::Ms(ms.max(0.0)),
                ));
            }
        }
        "transition-delay" => {
            if let Some((var_name, fb)) = crate::theme::split_balanced_var_expr(val) {
                if !var_name.starts_with("--") || var_name.len() <= 2 {
                    return Err(ParseError::unknown(raw_token));
                }
                let fallback_ms = fb.and_then(|f| parse_time_ms(f.trim()));
                sink.push_base(PropValue::TransitionDelay(
                    crate::values::DurationExpr::Token {
                        token: crate::token::TokenRef::from_owned_name(var_name),
                        fallback_ms,
                    },
                ));
            } else {
                let ms = parse_time_ms(val).ok_or_else(|| ParseError::unknown(raw_token))?;
                sink.push_base(PropValue::TransitionDelay(
                    crate::values::DurationExpr::Ms(ms),
                ));
            }
        }
        "transition-timing-function" => {
            let e = parse_easing_spec(val).ok_or_else(|| ParseError::unknown(raw_token))?;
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
            _ => return Err(ParseError::unknown(raw_token)),
        },
        "grid-template-columns" | "grid-template-rows" => {
            let bracketed = format!("[{val}]");
            if let Some(tpl) = super::layout::parse_grid_template(&bracketed) {
                if prop == "grid-template-columns" {
                    sink.set_grid_template_columns(tpl);
                } else {
                    sink.set_grid_template_rows(tpl);
                }
            } else if let Some(spec) = super::theme_vars::parse_dynamic_grid_template(val) {
                if prop == "grid-template-columns" {
                    sink.push_base(PropValue::GridTemplateColumns(spec));
                } else {
                    sink.push_base(PropValue::GridTemplateRows(spec));
                }
            } else {
                return Err(ParseError::unknown(raw_token));
            }
        }
        "flex-grow" => {
            let g: f32 = val.parse().map_err(|_| ParseError::unknown(raw_token))?;
            if g.is_finite() && g >= 0.0 {
                sink.push_base(PropValue::FlexGrow(g));
            } else {
                return Err(ParseError::unknown(raw_token));
            }
        }
        "flex-shrink" => {
            let s: f32 = val.parse().map_err(|_| ParseError::unknown(raw_token))?;
            if s.is_finite() && s >= 0.0 {
                sink.push_base(PropValue::FlexShrink(s));
            } else {
                return Err(ParseError::unknown(raw_token));
            }
        }
        "color-scheme" => match val {
            "normal" => sink.push_base(PropValue::ColorScheme(ColorScheme::Normal)),
            "dark" => sink.push_base(PropValue::ColorScheme(ColorScheme::Dark)),
            "light" => sink.push_base(PropValue::ColorScheme(ColorScheme::Light)),
            "light dark" => sink.push_base(PropValue::ColorScheme(ColorScheme::LightDark)),
            "only dark" => sink.push_base(PropValue::ColorScheme(ColorScheme::OnlyDark)),
            "only light" => sink.push_base(PropValue::ColorScheme(ColorScheme::OnlyLight)),
            _ => return Err(ParseError::unknown(raw_token)),
        },
        _ => return Err(ParseError::unknown(raw_token)),
    }

    Ok(true)
}
