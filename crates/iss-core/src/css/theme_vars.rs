//! Inline CSS serialization for Tailwind CSS v4 live theme-variable bindings
//! (`var(--token)`, `var(--token, fallback)`, and `color-mix(in oklab, var(--token) <pct>%, transparent)`).

use crate::style::{
    BgImageKind, BorderStyle, ColdBackground, StyleRef, ThemeVarBinding, ThemeVarTarget,
    VariantKey,
};
use super::{fmt_bg_coord, fmt_border_style, fmt_num};

pub(super) fn base_theme_bindings<'a>(style: &'a StyleRef<'a>) -> impl Iterator<Item = &'a ThemeVarBinding> {
    style
        .theme_bindings()
        .iter()
        .filter(|b| b.key == VariantKey::BASE && b.chain.is_empty())
}

pub(super) fn has_base_binding(style: &StyleRef<'_>, target: ThemeVarTarget) -> bool {
    base_theme_bindings(style).any(|b| b.target == target)
}

pub(super) fn last_base_binding_expr(
    style: &StyleRef<'_>,
    target: ThemeVarTarget,
) -> Option<String> {
    base_theme_bindings(style)
        .filter(|b| b.target == target)
        .last()
        .map(ThemeVarBinding::to_css_expr)
}

/// Emits a `background-image` gradient string substituting any live `from-(--*)` / `via-(--*)` /
/// `to-(--*)` theme-variable bindings directly into CSS `var(--...)` / `color-mix(...)`.
pub(super) fn fmt_gradient_with_theme_vars(
    style: &StyleRef<'_>,
    b: &ColdBackground,
) -> Option<String> {
    let from_var = last_base_binding_expr(style, ThemeVarTarget::BgFromColor);
    let via_var = last_base_binding_expr(style, ThemeVarTarget::BgViaColor);
    let to_var = last_base_binding_expr(style, ThemeVarTarget::BgToColor);
    if from_var.is_none() && via_var.is_none() && to_var.is_none() {
        return None;
    }
    let kind = b.image_kind?;
    if matches!(kind, BgImageKind::None | BgImageKind::Arbitrary) {
        return None;
    }

    let from_c = from_var.unwrap_or_else(|| {
        b.from_color()
            .map(|c| c.to_css())
            .unwrap_or_else(|| String::from("transparent"))
    });
    let to_c = to_var.unwrap_or_else(|| {
        b.to_color()
            .map(|c| c.to_css())
            .unwrap_or_else(|| String::from("transparent"))
    });
    let mut stops = Vec::with_capacity(3);
    stops.push(match b.from_pos.get() {
        Some(p) => format!("{from_c} {}%", fmt_num(p)),
        None => from_c,
    });
    if !b.via_cleared() {
        let via_c = via_var.or_else(|| b.via_color().map(|c| c.to_css()));
        if let Some(vc) = via_c {
            stops.push(match b.via_pos.get() {
                Some(p) => format!("{vc} {}%", fmt_num(p)),
                None => vc,
            });
        }
    }
    stops.push(match b.to_pos.get() {
        Some(p) => format!("{to_c} {}%", fmt_num(p)),
        None => to_c,
    });
    let stops_css = stops.join(", ");
    let interp = b.interp.unwrap_or(crate::style::GradientInterp::Oklab).to_css();

    match kind {
        BgImageKind::LinearDir => {
            let dir = b.linear_dir?.to_css();
            Some(format!("linear-gradient({dir} {interp}, {stops_css})"))
        }
        BgImageKind::LinearAngle => {
            let deg = b.angle_deg.unwrap_or(180.0);
            Some(format!("linear-gradient({}deg {interp}, {stops_css})", fmt_num(deg)))
        }
        BgImageKind::Radial => {
            let mut head_parts: Vec<String> = Vec::new();
            if let Some(sh) = b.radial_shape {
                head_parts.push(String::from(match sh {
                    crate::style::RadialShape::Circle => "circle",
                    crate::style::RadialShape::Ellipse => "ellipse",
                }));
            }
            if let Some(ex) = b.radial_extent {
                head_parts.push(String::from(match ex {
                    crate::style::RadialExtent::ClosestSide => "closest-side",
                    crate::style::RadialExtent::FarthestSide => "farthest-side",
                    crate::style::RadialExtent::ClosestCorner => "closest-corner",
                    crate::style::RadialExtent::FarthestCorner => "farthest-corner",
                }));
            }
            if b.grad_at_x().is_some() || b.grad_at_y().is_some() {
                let ax = fmt_bg_coord(b.grad_at_x().unwrap_or(crate::style::BgCoord::Percent(50.0)));
                let ay = fmt_bg_coord(b.grad_at_y().unwrap_or(crate::style::BgCoord::Percent(50.0)));
                head_parts.push(format!("at {ax} {ay}"));
            }
            let head = if head_parts.is_empty() {
                interp.to_owned()
            } else {
                format!("{} {interp}", head_parts.join(" "))
            };
            Some(format!("radial-gradient({head}, {stops_css})"))
        }
        BgImageKind::Conic => {
            let mut head = format!("from {}deg", fmt_num(b.angle_deg.unwrap_or(0.0)));
            if b.grad_at_x().is_some() || b.grad_at_y().is_some() {
                let ax = fmt_bg_coord(b.grad_at_x().unwrap_or(crate::style::BgCoord::Percent(50.0)));
                let ay = fmt_bg_coord(b.grad_at_y().unwrap_or(crate::style::BgCoord::Percent(50.0)));
                head.push_str(&format!(" at {ax} {ay}"));
            }
            Some(format!("conic-gradient({head} {interp}, {stops_css})"))
        }
        BgImageKind::None | BgImageKind::Arbitrary => None,
    }
}

impl<'a> StyleRef<'a> {
    /// Emits CSS declarations for all unconditional base [`ThemeVarBinding`] entries.
    pub(super) fn emit_theme_var_css(&self, decls: &mut Vec<String>) {
        if !self.has_theme_tokens() {
            return;
        }
        let mut emitted_border_style = self.has_any_border_width_set() || self.border_style().is_some();
        for b in base_theme_bindings(self) {
            let expr = b.to_css_expr();
            match b.target {
                ThemeVarTarget::Bg => decls.push(format!("background-color: {expr}")),
                ThemeVarTarget::TextColor => decls.push(format!("color: {expr}")),
                ThemeVarTarget::BorderColor => decls.push(format!("border-color: {expr}")),
                ThemeVarTarget::BorderSideColor => {
                    if (b.mask & 1) != 0 { decls.push(format!("border-top-color: {expr}")); }
                    if (b.mask & 2) != 0 { decls.push(format!("border-right-color: {expr}")); }
                    if (b.mask & 4) != 0 { decls.push(format!("border-bottom-color: {expr}")); }
                    if (b.mask & 8) != 0 { decls.push(format!("border-left-color: {expr}")); }
                }
                ThemeVarTarget::BorderSideColorLogical => {
                    if (b.mask & 1) != 0 { decls.push(format!("border-inline-start-color: {expr}")); }
                    if (b.mask & 2) != 0 { decls.push(format!("border-inline-end-color: {expr}")); }
                }
                ThemeVarTarget::OutlineColor => decls.push(format!("outline-color: {expr}")),
                ThemeVarTarget::RingColor => decls.push(format!("--tw-ring-color: {expr}")),
                ThemeVarTarget::InsetRingColor => decls.push(format!("--tw-inset-ring-color: {expr}")),
                ThemeVarTarget::DecorationColor => decls.push(format!("text-decoration-color: {expr}")),
                ThemeVarTarget::BgFromColor
                | ThemeVarTarget::BgViaColor
                | ThemeVarTarget::BgToColor => {
                    // Handled inline inside `fmt_gradient_with_theme_vars` when a gradient is active.
                }
                ThemeVarTarget::ShadowColor => decls.push(format!("--tw-shadow-color: {expr}")),
                ThemeVarTarget::InsetShadowColor => decls.push(format!("--tw-inset-shadow-color: {expr}")),
                ThemeVarTarget::TextShadowColor => decls.push(format!("--tw-text-shadow-color: {expr}")),
                ThemeVarTarget::DropShadowColor => decls.push(format!("--tw-drop-shadow-color: {expr}")),
                ThemeVarTarget::SvgFill => decls.push(format!("fill: {expr}")),
                ThemeVarTarget::SvgStroke => decls.push(format!("stroke: {expr}")),
                ThemeVarTarget::AccentColor => decls.push(format!("accent-color: {expr}")),
                ThemeVarTarget::CaretColor => decls.push(format!("caret-color: {expr}")),
                ThemeVarTarget::ScrollbarThumb => decls.push(format!("--iss-scrollbar-thumb: {expr}")),
                ThemeVarTarget::ScrollbarTrack => decls.push(format!("--iss-scrollbar-track: {expr}")),
                ThemeVarTarget::DivideColor => decls.push(format!("--iss-divide-color: {expr}")),
                ThemeVarTarget::Pad => {
                    if b.mask == 0b1111 {
                        decls.push(format!("padding: {expr}"));
                    } else {
                        if (b.mask & 1) != 0 { decls.push(format!("padding-top: {expr}")); }
                        if (b.mask & 2) != 0 { decls.push(format!("padding-right: {expr}")); }
                        if (b.mask & 4) != 0 { decls.push(format!("padding-bottom: {expr}")); }
                        if (b.mask & 8) != 0 { decls.push(format!("padding-left: {expr}")); }
                    }
                }
                ThemeVarTarget::PadLogical => {
                    if (b.mask & 1) != 0 { decls.push(format!("padding-inline-start: {expr}")); }
                    if (b.mask & 2) != 0 { decls.push(format!("padding-inline-end: {expr}")); }
                }
                ThemeVarTarget::Margin => {
                    let sides = b.mask & 0b1111;
                    if sides == 0b1111 {
                        decls.push(format!("margin: {expr}"));
                    } else {
                        if (sides & 1) != 0 { decls.push(format!("margin-top: {expr}")); }
                        if (sides & 2) != 0 { decls.push(format!("margin-right: {expr}")); }
                        if (sides & 4) != 0 { decls.push(format!("margin-bottom: {expr}")); }
                        if (sides & 8) != 0 { decls.push(format!("margin-left: {expr}")); }
                    }
                }
                ThemeVarTarget::MarginLogical => {
                    if (b.mask & 1) != 0 { decls.push(format!("margin-inline-start: {expr}")); }
                    if (b.mask & 2) != 0 { decls.push(format!("margin-inline-end: {expr}")); }
                }
                ThemeVarTarget::Gap => {
                    if b.mask == 0b11 {
                        decls.push(format!("gap: {expr}"));
                    } else {
                        if (b.mask & 1) != 0 { decls.push(format!("column-gap: {expr}")); }
                        if (b.mask & 2) != 0 { decls.push(format!("row-gap: {expr}")); }
                    }
                }
                ThemeVarTarget::Width => decls.push(format!("width: {expr}")),
                ThemeVarTarget::Height => decls.push(format!("height: {expr}")),
                ThemeVarTarget::MinWidth => decls.push(format!("min-width: {expr}")),
                ThemeVarTarget::MaxWidth => decls.push(format!("max-width: {expr}")),
                ThemeVarTarget::MinHeight => decls.push(format!("min-height: {expr}")),
                ThemeVarTarget::MaxHeight => decls.push(format!("max-height: {expr}")),
                ThemeVarTarget::InlineSize => decls.push(format!("inline-size: {expr}")),
                ThemeVarTarget::MinInlineSize => decls.push(format!("min-inline-size: {expr}")),
                ThemeVarTarget::MaxInlineSize => decls.push(format!("max-inline-size: {expr}")),
                ThemeVarTarget::BlockSize => decls.push(format!("block-size: {expr}")),
                ThemeVarTarget::MinBlockSize => decls.push(format!("min-block-size: {expr}")),
                ThemeVarTarget::MaxBlockSize => decls.push(format!("max-block-size: {expr}")),
                ThemeVarTarget::BorderRadius => {
                    if b.mask == 0b1111 {
                        decls.push(format!("border-radius: {expr}"));
                    } else {
                        if (b.mask & 1) != 0 { decls.push(format!("border-top-left-radius: {expr}")); }
                        if (b.mask & 2) != 0 { decls.push(format!("border-top-right-radius: {expr}")); }
                        if (b.mask & 4) != 0 { decls.push(format!("border-bottom-right-radius: {expr}")); }
                        if (b.mask & 8) != 0 { decls.push(format!("border-bottom-left-radius: {expr}")); }
                    }
                }
                ThemeVarTarget::BorderRadiusLogical => {
                    if (b.mask & 1) != 0 { decls.push(format!("border-start-start-radius: {expr}")); }
                    if (b.mask & 2) != 0 { decls.push(format!("border-start-end-radius: {expr}")); }
                    if (b.mask & 4) != 0 { decls.push(format!("border-end-end-radius: {expr}")); }
                    if (b.mask & 8) != 0 { decls.push(format!("border-end-start-radius: {expr}")); }
                }
                ThemeVarTarget::BorderWidth => {
                    if b.mask == 0b1111 {
                        decls.push(format!("border-width: {expr}"));
                    } else {
                        if (b.mask & 1) != 0 { decls.push(format!("border-top-width: {expr}")); }
                        if (b.mask & 2) != 0 { decls.push(format!("border-right-width: {expr}")); }
                        if (b.mask & 4) != 0 { decls.push(format!("border-bottom-width: {expr}")); }
                        if (b.mask & 8) != 0 { decls.push(format!("border-left-width: {expr}")); }
                    }
                    if !emitted_border_style {
                        let bs = self.border_style().unwrap_or(BorderStyle::Solid);
                        decls.push(format!("border-style: {}", fmt_border_style(bs)));
                        emitted_border_style = true;
                    }
                }
                ThemeVarTarget::BorderWidthLogical => {
                    if (b.mask & 1) != 0 { decls.push(format!("border-inline-start-width: {expr}")); }
                    if (b.mask & 2) != 0 { decls.push(format!("border-inline-end-width: {expr}")); }
                    if !emitted_border_style {
                        let bs = self.border_style().unwrap_or(BorderStyle::Solid);
                        decls.push(format!("border-style: {}", fmt_border_style(bs)));
                        emitted_border_style = true;
                    }
                }
                ThemeVarTarget::FontFamily => decls.push(format!("font-family: {expr}")),
                ThemeVarTarget::FontSize => decls.push(format!("font-size: {expr}")),
                ThemeVarTarget::LineHeight => decls.push(format!("line-height: {expr}")),
                ThemeVarTarget::LetterSpacing => decls.push(format!("letter-spacing: {expr}")),
                ThemeVarTarget::BoxShadow => decls.push(format!("box-shadow: {expr}")),
                ThemeVarTarget::TransitionTiming => {
                    decls.push(format!("transition-timing-function: {expr}"));
                }
            }
        }
    }
}
