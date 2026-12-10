//! Inline CSS serialization for Tailwind CSS v4 live theme-variable bindings
//! (`var(--token)`, `var(--token, fallback)`, and `color-mix(in oklab, var(--token) <pct>%, transparent)`).

use crate::style::{
    BgImageKind, BorderStyle, ColdBackground, StyleRef, ThemeVarPayload, ThemeVarTarget,
};
use super::{fmt_bg_coord, fmt_border_style, fmt_num};

pub(super) fn base_theme_bindings<'a>(
    style: &'a StyleRef<'a>,
) -> impl Iterator<Item = &'a ThemeVarPayload> {
    let themes = style.theme_vars();
    style
        .non_pseudo_decls()
        .iter()
        .filter(|d| d.is_base() && d.theme_idx != 0)
        .filter_map(move |d| themes.get((d.theme_idx - 1) as usize))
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
        .map(ThemeVarPayload::to_css_expr)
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

/// Returns the bitmask of `target` overridden by a later base concrete `StyleOp`
/// (`0xFF` for scalar targets, or side/corner bitmask for masked targets).
fn concrete_op_override_mask(op: crate::style::StyleOp, target: ThemeVarTarget) -> u8 {
    use crate::style::{StyleOp, TextStrSlot};
    match target {
        ThemeVarTarget::Bg => match op {
            StyleOp::Bg(_) | StyleOp::BgColorKeyword(_) => 0xFF,
            _ => 0,
        },
        ThemeVarTarget::BgImage => u8::from(matches!(
            op,
            StyleOp::BgImageNone | StyleOp::BgImageStrReset
        )) * 0xFF,
        ThemeVarTarget::TextColor => match op {
            StyleOp::TextColor(_) | StyleOp::TextColorKeyword(_) => 0xFF,
            _ => 0,
        },
        ThemeVarTarget::BorderColor => match op {
            StyleOp::BorderColor(_) | StyleOp::BorderColorKeyword(_) => 0xFF,
            _ => 0,
        },
        ThemeVarTarget::BorderSideColor => match op {
            StyleOp::BorderColor(_) | StyleOp::BorderColorKeyword(_) => 0x0F,
            StyleOp::BorderSideColor { mask, .. }
            | StyleOp::BorderSideColorKeyword { mask, .. } => mask & 0x0F,
            _ => 0,
        },
        ThemeVarTarget::BorderSideColorLogical => match op {
            StyleOp::BorderSideColorLogical { mask, .. }
            | StyleOp::BorderSideColorKeywordLogical { mask, .. } => mask & 0b11,
            _ => 0,
        },
        ThemeVarTarget::OutlineColor => u8::from(matches!(op, StyleOp::OutlineColor(_))) * 0xFF,
        ThemeVarTarget::RingColor => {
            u8::from(matches!(op, StyleOp::RingColor(_) | StyleOp::RingColorKeyword(_))) * 0xFF
        }
        ThemeVarTarget::InsetRingColor => u8::from(matches!(op, StyleOp::InsetRingColor(_))) * 0xFF,
        ThemeVarTarget::DecorationColor => {
            u8::from(matches!(op, StyleOp::TextDecorationColor(_))) * 0xFF
        }
        ThemeVarTarget::ShadowColor => u8::from(matches!(op, StyleOp::ShadowColor(_))) * 0xFF,
        ThemeVarTarget::InsetShadowColor => {
            u8::from(matches!(op, StyleOp::InsetShadowColor(_))) * 0xFF
        }
        ThemeVarTarget::TextShadowColor => {
            u8::from(matches!(op, StyleOp::TextShadowColor(_))) * 0xFF
        }
        ThemeVarTarget::DropShadowColor => {
            u8::from(matches!(op, StyleOp::FilterDropShadowColor(_))) * 0xFF
        }
        ThemeVarTarget::SvgFill => u8::from(matches!(op, StyleOp::SvgFill(_))) * 0xFF,
        ThemeVarTarget::SvgStroke => u8::from(matches!(op, StyleOp::SvgStroke(_))) * 0xFF,
        ThemeVarTarget::AccentColor => u8::from(matches!(
            op,
            StyleOp::AccentColor(_) | StyleOp::TextStrReset(TextStrSlot::AccentColorCustom)
        )) * 0xFF,
        ThemeVarTarget::CaretColor => u8::from(matches!(
            op,
            StyleOp::CaretColor(_) | StyleOp::TextStrReset(TextStrSlot::CaretColorCustom)
        )) * 0xFF,
        ThemeVarTarget::ScrollbarThumb => u8::from(matches!(op, StyleOp::ScrollbarThumb(_))) * 0xFF,
        ThemeVarTarget::ScrollbarTrack => u8::from(matches!(op, StyleOp::ScrollbarTrack(_))) * 0xFF,
        ThemeVarTarget::DivideColor => u8::from(matches!(
            op,
            StyleOp::DivideColor(_) | StyleOp::DivideColorKeyword(_)
        )) * 0xFF,
        ThemeVarTarget::Pad => match op {
            StyleOp::Pad { mask, .. } => mask & 0x0F,
            _ => 0,
        },
        ThemeVarTarget::PadLogical => match op {
            StyleOp::PadLogical { mask, .. } => mask & 0b11,
            _ => 0,
        },
        ThemeVarTarget::Margin => match op {
            StyleOp::Margin { mask, .. } | StyleOp::MarginAuto(mask) => mask & 0x0F,
            StyleOp::MarginXAuto => 0b1010,
            _ => 0,
        },
        ThemeVarTarget::MarginLogical => match op {
            StyleOp::MarginLogical { mask, .. } | StyleOp::MarginAutoLogical(mask) => mask & 0b11,
            _ => 0,
        },
        ThemeVarTarget::Gap => match op {
            StyleOp::Gap { mask, .. } => mask & 0b11,
            _ => 0,
        },
        ThemeVarTarget::Width => u8::from(matches!(op, StyleOp::Width(_))) * 0xFF,
        ThemeVarTarget::Height => u8::from(matches!(op, StyleOp::Height(_))) * 0xFF,
        ThemeVarTarget::MinWidth => u8::from(matches!(op, StyleOp::MinWidth(_))) * 0xFF,
        ThemeVarTarget::MaxWidth => u8::from(matches!(op, StyleOp::MaxWidth(_))) * 0xFF,
        ThemeVarTarget::MinHeight => u8::from(matches!(op, StyleOp::MinHeight(_))) * 0xFF,
        ThemeVarTarget::MaxHeight => u8::from(matches!(op, StyleOp::MaxHeight(_))) * 0xFF,
        ThemeVarTarget::InlineSize => u8::from(matches!(op, StyleOp::InlineSize(_))) * 0xFF,
        ThemeVarTarget::MinInlineSize => u8::from(matches!(op, StyleOp::MinInlineSize(_))) * 0xFF,
        ThemeVarTarget::MaxInlineSize => u8::from(matches!(op, StyleOp::MaxInlineSize(_))) * 0xFF,
        ThemeVarTarget::BlockSize => u8::from(matches!(op, StyleOp::BlockSize(_))) * 0xFF,
        ThemeVarTarget::MinBlockSize => u8::from(matches!(op, StyleOp::MinBlockSize(_))) * 0xFF,
        ThemeVarTarget::MaxBlockSize => u8::from(matches!(op, StyleOp::MaxBlockSize(_))) * 0xFF,
        ThemeVarTarget::BorderRadius => match op {
            StyleOp::BorderRadius { mask, .. } => mask & 0x0F,
            _ => 0,
        },
        ThemeVarTarget::BorderRadiusLogical => match op {
            StyleOp::BorderRadiusLogical { mask, .. } => mask & 0x0F,
            _ => 0,
        },
        ThemeVarTarget::BorderWidth => match op {
            StyleOp::BorderWidth { mask, .. } => mask & 0x0F,
            _ => 0,
        },
        ThemeVarTarget::BorderWidthLogical => match op {
            StyleOp::BorderWidthLogical { mask, .. } => mask & 0b11,
            _ => 0,
        },
        ThemeVarTarget::FontFamily => u8::from(matches!(
            op,
            StyleOp::FontFamily(_) | StyleOp::TextStrReset(TextStrSlot::FontFamilyCustom)
        )) * 0xFF,
        ThemeVarTarget::FontSize => u8::from(matches!(op, StyleOp::FontSize { .. })) * 0xFF,
        ThemeVarTarget::LineHeight => u8::from(matches!(op, StyleOp::LineHeight(_))) * 0xFF,
        ThemeVarTarget::LetterSpacing => u8::from(matches!(op, StyleOp::LetterSpacing(_))) * 0xFF,
        ThemeVarTarget::BoxShadow => {
            u8::from(matches!(op, StyleOp::Shadow(_) | StyleOp::ShadowCustom(_))) * 0xFF
        }
        ThemeVarTarget::InsetBoxShadow => {
            u8::from(matches!(
                op,
                StyleOp::InsetShadow(_) | StyleOp::InsetShadowCustom(_)
            )) * 0xFF
        }
        ThemeVarTarget::FilterBlur => {
            u8::from(matches!(op, StyleOp::FilterBlur(_) | StyleOp::FilterBlurNone | StyleOp::FilterNone))
                * 0xFF
        }
        ThemeVarTarget::BackdropBlur => {
            u8::from(matches!(
                op,
                StyleOp::BackdropBlur(_) | StyleOp::BackdropBlurNone | StyleOp::BackdropFilterNone
            )) * 0xFF
        }
        ThemeVarTarget::FilterSaturate => {
            u8::from(matches!(op, StyleOp::FilterSaturate(_) | StyleOp::FilterNone)) * 0xFF
        }
        ThemeVarTarget::BackdropSaturate => {
            u8::from(matches!(
                op,
                StyleOp::BackdropSaturate(_) | StyleOp::BackdropFilterNone
            )) * 0xFF
        }
        ThemeVarTarget::PosOffset => match op {
            StyleOp::PosTop(_) => 0b0001,
            StyleOp::PosRight(_) => 0b0010,
            StyleOp::PosBottom(_) => 0b0100,
            StyleOp::PosLeft(_) => 0b1000,
            _ => 0,
        },
        ThemeVarTarget::PosLogical => match op {
            StyleOp::InsetInlineStart(_) => 0b01,
            StyleOp::InsetInlineEnd(_) => 0b10,
            _ => 0,
        },
        ThemeVarTarget::Translate => match op {
            StyleOp::Translate(_) | StyleOp::TranslateNone => 0b11,
            StyleOp::TranslateX(_) => 0b01,
            StyleOp::TranslateY(_) => 0b10,
            _ => 0,
        },
        ThemeVarTarget::TransformOrigin => u8::from(matches!(
            op,
            StyleOp::TransformOriginPreset(_)
                | StyleOp::TransformOriginX(_)
                | StyleOp::TransformOriginY(_)
        )) * 0xFF,
        ThemeVarTarget::GridColsTemplate => u8::from(matches!(
            op,
            StyleOp::GridColsNone
                | StyleOp::GridColsSubgrid
                | StyleOp::GridColsRepeat(_)
                | StyleOp::GridColsResetTracks
        )) * 0xFF,
        ThemeVarTarget::GridRowsTemplate => u8::from(matches!(
            op,
            StyleOp::GridRowsNone
                | StyleOp::GridRowsSubgrid
                | StyleOp::GridRowsRepeat(_)
                | StyleOp::GridRowsResetTracks
        )) * 0xFF,
        ThemeVarTarget::TransitionTiming => u8::from(matches!(
            op,
            StyleOp::TransitionTiming(_) | StyleOp::TextStrReset(TextStrSlot::EaseCustom)
        )) * 0xFF,
        ThemeVarTarget::Animation => u8::from(matches!(
            op,
            StyleOp::Animation(_) | StyleOp::TextStrReset(TextStrSlot::AnimationCustom)
        )) * 0xFF,
        ThemeVarTarget::CustomProperty => 0,
        ThemeVarTarget::BgFromColor | ThemeVarTarget::BgViaColor | ThemeVarTarget::BgToColor => 0,
    }
}

/// Returns the bitmask of `target` overridden by a later base `ThemeVarPayload`.
fn theme_var_override_mask(later: &ThemeVarPayload, target: ThemeVarTarget) -> u8 {
    if later.target == target {
        return match target {
            ThemeVarTarget::Pad
            | ThemeVarTarget::Margin
            | ThemeVarTarget::PosOffset
            | ThemeVarTarget::BorderRadius
            | ThemeVarTarget::BorderRadiusLogical
            | ThemeVarTarget::BorderWidth
            | ThemeVarTarget::BorderSideColor => later.mask & 0x0F,
            ThemeVarTarget::PadLogical
            | ThemeVarTarget::MarginLogical
            | ThemeVarTarget::PosLogical
            | ThemeVarTarget::Translate
            | ThemeVarTarget::Gap
            | ThemeVarTarget::BorderWidthLogical
            | ThemeVarTarget::BorderSideColorLogical => later.mask & 0b11,
            ThemeVarTarget::CustomProperty => 0,
            _ => 0xFF,
        };
    }
    match (later.target, target) {
        (ThemeVarTarget::BorderColor, ThemeVarTarget::BorderSideColor) => 0x0F,
        (ThemeVarTarget::BorderColor, ThemeVarTarget::BorderSideColorLogical) => 0b11,
        (ThemeVarTarget::Pad, ThemeVarTarget::PadLogical)
            if (later.mask & 0b1010) == 0b1010 =>
        {
            0b11
        }
        (ThemeVarTarget::Margin, ThemeVarTarget::MarginLogical)
            if (later.mask & 0b1010) == 0b1010 =>
        {
            0b11
        }
        (ThemeVarTarget::BorderWidth, ThemeVarTarget::BorderWidthLogical)
            if (later.mask & 0b1010) == 0b1010 =>
        {
            0b11
        }
        (ThemeVarTarget::BorderRadius, ThemeVarTarget::BorderRadiusLogical)
            if (later.mask & 0x0F) == 0x0F =>
        {
            0x0F
        }
        _ => 0,
    }
}

/// Returns `true` when `later_op` is a concrete logical longhand of physical `target`,
/// meaning the physical `ThemeVar` shorthand must be placed BEFORE that logical property in CSS
/// rather than appended after it.
fn is_later_logical_op_for(later_op: crate::style::StyleOp, target: ThemeVarTarget) -> bool {
    use crate::style::StyleOp;
    match target {
        ThemeVarTarget::Pad => matches!(later_op, StyleOp::PadLogical { .. }),
        ThemeVarTarget::Margin => {
            matches!(later_op, StyleOp::MarginLogical { .. } | StyleOp::MarginAutoLogical(_))
        }
        ThemeVarTarget::BorderWidth => matches!(later_op, StyleOp::BorderWidthLogical { .. }),
        ThemeVarTarget::BorderRadius => matches!(later_op, StyleOp::BorderRadiusLogical { .. }),
        ThemeVarTarget::BorderColor | ThemeVarTarget::BorderSideColor => matches!(
            later_op,
            StyleOp::BorderSideColorLogical { .. } | StyleOp::BorderSideColorKeywordLogical { .. }
        ),
        _ => false,
    }
}

fn logical_css_prop_matches_target(decl: &str, target: ThemeVarTarget) -> bool {
    let prop = decl.split(':').next().unwrap_or("").trim();
    match target {
        ThemeVarTarget::Pad => matches!(prop, "padding-inline-start" | "padding-inline-end"),
        ThemeVarTarget::Margin => matches!(prop, "margin-inline-start" | "margin-inline-end"),
        ThemeVarTarget::BorderWidth => {
            matches!(prop, "border-inline-start-width" | "border-inline-end-width")
        }
        ThemeVarTarget::BorderRadius => matches!(
            prop,
            "border-start-start-radius"
                | "border-start-end-radius"
                | "border-end-end-radius"
                | "border-end-start-radius"
        ),
        ThemeVarTarget::BorderColor | ThemeVarTarget::BorderSideColor => {
            matches!(prop, "border-inline-start-color" | "border-inline-end-color")
        }
        _ => false,
    }
}

fn dead_prior_physical_prop(decl: &str, target: ThemeVarTarget, keep_mask: u8) -> bool {
    let prop = decl.split(':').next().unwrap_or("").trim();
    match target {
        ThemeVarTarget::Pad => match prop {
            "padding" => keep_mask == 0,
            "padding-top" => (keep_mask & 1) == 0,
            "padding-right" => (keep_mask & 2) == 0,
            "padding-bottom" => (keep_mask & 4) == 0,
            "padding-left" => (keep_mask & 8) == 0,
            _ => false,
        },
        ThemeVarTarget::Margin => match prop {
            "margin" => keep_mask == 0,
            "margin-top" => (keep_mask & 1) == 0,
            "margin-right" => (keep_mask & 2) == 0,
            "margin-bottom" => (keep_mask & 4) == 0,
            "margin-left" => (keep_mask & 8) == 0,
            _ => false,
        },
        ThemeVarTarget::BorderWidth => match prop {
            "border-width" => keep_mask == 0,
            "border-top-width" => (keep_mask & 1) == 0,
            "border-right-width" => (keep_mask & 2) == 0,
            "border-bottom-width" => (keep_mask & 4) == 0,
            "border-left-width" => (keep_mask & 8) == 0,
            _ => false,
        },
        ThemeVarTarget::BorderRadius => match prop {
            "border-radius" => keep_mask == 0,
            "border-top-left-radius" => (keep_mask & 1) == 0,
            "border-top-right-radius" => (keep_mask & 2) == 0,
            "border-bottom-right-radius" => (keep_mask & 4) == 0,
            "border-bottom-left-radius" => (keep_mask & 8) == 0,
            _ => false,
        },
        ThemeVarTarget::BorderColor => matches!(
            prop,
            "border-color"
                | "border-top-color"
                | "border-right-color"
                | "border-bottom-color"
                | "border-left-color"
        ),
        _ => false,
    }
}

impl<'a> StyleRef<'a> {
    /// Emits CSS declarations for all active unconditional base [`ThemeVarBinding`] entries,
    /// suppressing any binding (or masked side) overridden by a later base concrete [`StyleOp`]
    /// or later base [`ThemeVarPayload`] in canonical [`CascadeKey`] order.
    pub(super) fn emit_theme_var_css(&self, decls: &mut Vec<String>) {
        if !self.has_theme_tokens() {
            return;
        }
        let non_pseudo = self.non_pseudo_decls();
        let themes = self.theme_vars();
        let mut emitted_border_style =
            self.has_any_border_width_set() || self.border_style().is_some();
        for (idx, d) in non_pseudo.iter().enumerate() {
            if !d.is_base() || d.theme_idx == 0 {
                continue;
            }
            let Some(orig_b) = themes.get((d.theme_idx - 1) as usize).copied() else {
                continue;
            };
            let mut b = orig_b;
            let mut covered: u8 = 0;
            let mut has_later_logical = false;
            for later in &non_pseudo[(idx + 1)..] {
                if !later.is_base() {
                    continue;
                }
                if later.is_theme_var() {
                    if let Some(lb) = themes.get((later.theme_idx - 1) as usize) {
                        covered |= theme_var_override_mask(lb, b.target);
                    }
                } else {
                    covered |= concrete_op_override_mask(later.op, b.target);
                    if is_later_logical_op_for(later.op, b.target) {
                        has_later_logical = true;
                    }
                }
            }
            let is_masked = matches!(
                b.target,
                ThemeVarTarget::Pad
                    | ThemeVarTarget::PadLogical
                    | ThemeVarTarget::Margin
                    | ThemeVarTarget::MarginLogical
                    | ThemeVarTarget::PosOffset
                    | ThemeVarTarget::PosLogical
                    | ThemeVarTarget::Translate
                    | ThemeVarTarget::Gap
                    | ThemeVarTarget::BorderRadius
                    | ThemeVarTarget::BorderRadiusLogical
                    | ThemeVarTarget::BorderWidth
                    | ThemeVarTarget::BorderWidthLogical
                    | ThemeVarTarget::BorderSideColor
                    | ThemeVarTarget::BorderSideColorLogical
            );
            if is_masked {
                b.mask &= !covered;
                if b.mask == 0 {
                    continue;
                }
            } else if covered != 0 {
                continue;
            }
            let expr = b.to_css_expr();
            let mut emitted: Vec<String> = Vec::with_capacity(4);
            match b.target {
                ThemeVarTarget::Bg => emitted.push(format!("background-color: {expr}")),
                ThemeVarTarget::BgImage => emitted.push(format!("background-image: {expr}")),
                ThemeVarTarget::TextColor => emitted.push(format!("color: {expr}")),
                ThemeVarTarget::BorderColor => emitted.push(format!("border-color: {expr}")),
                ThemeVarTarget::BorderSideColor => {
                    if (b.mask & 1) != 0 { emitted.push(format!("border-top-color: {expr}")); }
                    if (b.mask & 2) != 0 { emitted.push(format!("border-right-color: {expr}")); }
                    if (b.mask & 4) != 0 { emitted.push(format!("border-bottom-color: {expr}")); }
                    if (b.mask & 8) != 0 { emitted.push(format!("border-left-color: {expr}")); }
                }
                ThemeVarTarget::BorderSideColorLogical => {
                    if (b.mask & 1) != 0 { emitted.push(format!("border-inline-start-color: {expr}")); }
                    if (b.mask & 2) != 0 { emitted.push(format!("border-inline-end-color: {expr}")); }
                }
                ThemeVarTarget::OutlineColor => emitted.push(format!("outline-color: {expr}")),
                ThemeVarTarget::RingColor => emitted.push(format!("--tw-ring-color: {expr}")),
                ThemeVarTarget::InsetRingColor => emitted.push(format!("--tw-inset-ring-color: {expr}")),
                ThemeVarTarget::DecorationColor => emitted.push(format!("text-decoration-color: {expr}")),
                ThemeVarTarget::BgFromColor
                | ThemeVarTarget::BgViaColor
                | ThemeVarTarget::BgToColor => {
                    // Handled inline inside `fmt_gradient_with_theme_vars` when a gradient is active.
                }
                ThemeVarTarget::ShadowColor => emitted.push(format!("--tw-shadow-color: {expr}")),
                ThemeVarTarget::InsetShadowColor => emitted.push(format!("--tw-inset-shadow-color: {expr}")),
                ThemeVarTarget::TextShadowColor => emitted.push(format!("--tw-text-shadow-color: {expr}")),
                ThemeVarTarget::DropShadowColor => emitted.push(format!("--tw-drop-shadow-color: {expr}")),
                ThemeVarTarget::SvgFill => emitted.push(format!("fill: {expr}")),
                ThemeVarTarget::SvgStroke => emitted.push(format!("stroke: {expr}")),
                ThemeVarTarget::AccentColor => emitted.push(format!("accent-color: {expr}")),
                ThemeVarTarget::CaretColor => emitted.push(format!("caret-color: {expr}")),
                ThemeVarTarget::ScrollbarThumb => emitted.push(format!("--iss-scrollbar-thumb: {expr}")),
                ThemeVarTarget::ScrollbarTrack => emitted.push(format!("--iss-scrollbar-track: {expr}")),
                ThemeVarTarget::DivideColor => emitted.push(format!("--iss-divide-color: {expr}")),
                ThemeVarTarget::Pad => {
                    if b.mask == 0b1111 {
                        emitted.push(format!("padding: {expr}"));
                    } else {
                        if (b.mask & 1) != 0 { emitted.push(format!("padding-top: {expr}")); }
                        if (b.mask & 2) != 0 { emitted.push(format!("padding-right: {expr}")); }
                        if (b.mask & 4) != 0 { emitted.push(format!("padding-bottom: {expr}")); }
                        if (b.mask & 8) != 0 { emitted.push(format!("padding-left: {expr}")); }
                    }
                }
                ThemeVarTarget::PadLogical => {
                    if (b.mask & 1) != 0 { emitted.push(format!("padding-inline-start: {expr}")); }
                    if (b.mask & 2) != 0 { emitted.push(format!("padding-inline-end: {expr}")); }
                }
                ThemeVarTarget::Margin => {
                    let sides = b.mask & 0b1111;
                    if sides == 0b1111 {
                        emitted.push(format!("margin: {expr}"));
                    } else {
                        if (sides & 1) != 0 { emitted.push(format!("margin-top: {expr}")); }
                        if (sides & 2) != 0 { emitted.push(format!("margin-right: {expr}")); }
                        if (sides & 4) != 0 { emitted.push(format!("margin-bottom: {expr}")); }
                        if (sides & 8) != 0 { emitted.push(format!("margin-left: {expr}")); }
                    }
                }
                ThemeVarTarget::MarginLogical => {
                    if (b.mask & 1) != 0 { emitted.push(format!("margin-inline-start: {expr}")); }
                    if (b.mask & 2) != 0 { emitted.push(format!("margin-inline-end: {expr}")); }
                }
                ThemeVarTarget::Gap => {
                    if b.mask == 0b11 {
                        emitted.push(format!("gap: {expr}"));
                    } else {
                        if (b.mask & 1) != 0 { emitted.push(format!("column-gap: {expr}")); }
                        if (b.mask & 2) != 0 { emitted.push(format!("row-gap: {expr}")); }
                    }
                }
                ThemeVarTarget::Width => emitted.push(format!("width: {expr}")),
                ThemeVarTarget::Height => emitted.push(format!("height: {expr}")),
                ThemeVarTarget::MinWidth => emitted.push(format!("min-width: {expr}")),
                ThemeVarTarget::MaxWidth => emitted.push(format!("max-width: {expr}")),
                ThemeVarTarget::MinHeight => emitted.push(format!("min-height: {expr}")),
                ThemeVarTarget::MaxHeight => emitted.push(format!("max-height: {expr}")),
                ThemeVarTarget::InlineSize => emitted.push(format!("inline-size: {expr}")),
                ThemeVarTarget::MinInlineSize => emitted.push(format!("min-inline-size: {expr}")),
                ThemeVarTarget::MaxInlineSize => emitted.push(format!("max-inline-size: {expr}")),
                ThemeVarTarget::BlockSize => emitted.push(format!("block-size: {expr}")),
                ThemeVarTarget::MinBlockSize => emitted.push(format!("min-block-size: {expr}")),
                ThemeVarTarget::MaxBlockSize => emitted.push(format!("max-block-size: {expr}")),
                ThemeVarTarget::BorderRadius => {
                    if b.mask == 0b1111 {
                        emitted.push(format!("border-radius: {expr}"));
                    } else {
                        if (b.mask & 1) != 0 { emitted.push(format!("border-top-left-radius: {expr}")); }
                        if (b.mask & 2) != 0 { emitted.push(format!("border-top-right-radius: {expr}")); }
                        if (b.mask & 4) != 0 { emitted.push(format!("border-bottom-right-radius: {expr}")); }
                        if (b.mask & 8) != 0 { emitted.push(format!("border-bottom-left-radius: {expr}")); }
                    }
                }
                ThemeVarTarget::BorderRadiusLogical => {
                    if (b.mask & 1) != 0 { emitted.push(format!("border-start-start-radius: {expr}")); }
                    if (b.mask & 2) != 0 { emitted.push(format!("border-start-end-radius: {expr}")); }
                    if (b.mask & 4) != 0 { emitted.push(format!("border-end-end-radius: {expr}")); }
                    if (b.mask & 8) != 0 { emitted.push(format!("border-end-start-radius: {expr}")); }
                }
                ThemeVarTarget::BorderWidth => {
                    if b.mask == 0b1111 {
                        emitted.push(format!("border-width: {expr}"));
                    } else {
                        if (b.mask & 1) != 0 { emitted.push(format!("border-top-width: {expr}")); }
                        if (b.mask & 2) != 0 { emitted.push(format!("border-right-width: {expr}")); }
                        if (b.mask & 4) != 0 { emitted.push(format!("border-bottom-width: {expr}")); }
                        if (b.mask & 8) != 0 { emitted.push(format!("border-left-width: {expr}")); }
                    }
                    if !emitted_border_style {
                        let bs = self.border_style().unwrap_or(BorderStyle::Solid);
                        emitted.push(format!("border-style: {}", fmt_border_style(bs)));
                        emitted_border_style = true;
                    }
                }
                ThemeVarTarget::BorderWidthLogical => {
                    if (b.mask & 1) != 0 { emitted.push(format!("border-inline-start-width: {expr}")); }
                    if (b.mask & 2) != 0 { emitted.push(format!("border-inline-end-width: {expr}")); }
                    if !emitted_border_style {
                        let bs = self.border_style().unwrap_or(BorderStyle::Solid);
                        emitted.push(format!("border-style: {}", fmt_border_style(bs)));
                        emitted_border_style = true;
                    }
                }
                ThemeVarTarget::FontFamily => emitted.push(format!("font-family: {expr}")),
                ThemeVarTarget::FontSize => emitted.push(format!("font-size: {expr}")),
                ThemeVarTarget::LineHeight => emitted.push(format!("line-height: {expr}")),
                ThemeVarTarget::LetterSpacing => emitted.push(format!("letter-spacing: {expr}")),
                ThemeVarTarget::BoxShadow => emitted.push(format!("box-shadow: {expr}")),
                ThemeVarTarget::InsetBoxShadow => emitted.push(format!("box-shadow: {expr}")),
                ThemeVarTarget::FilterBlur => emitted.push(format!("filter: blur({expr})")),
                ThemeVarTarget::BackdropBlur => {
                    emitted.push(format!("backdrop-filter: blur({expr})"));
                }
                ThemeVarTarget::FilterSaturate => {
                    emitted.push(format!("filter: saturate({expr})"));
                }
                ThemeVarTarget::BackdropSaturate => {
                    emitted.push(format!("backdrop-filter: saturate({expr})"));
                }
                ThemeVarTarget::PosOffset => {
                    if b.mask == 0b1111 {
                        emitted.push(format!("inset: {expr}"));
                    } else {
                        if (b.mask & 1) != 0 { emitted.push(format!("top: {expr}")); }
                        if (b.mask & 2) != 0 { emitted.push(format!("right: {expr}")); }
                        if (b.mask & 4) != 0 { emitted.push(format!("bottom: {expr}")); }
                        if (b.mask & 8) != 0 { emitted.push(format!("left: {expr}")); }
                    }
                }
                ThemeVarTarget::PosLogical => {
                    if (b.mask & 1) != 0 { emitted.push(format!("inset-inline-start: {expr}")); }
                    if (b.mask & 2) != 0 { emitted.push(format!("inset-inline-end: {expr}")); }
                }
                ThemeVarTarget::Translate => {
                    if b.mask == 0b11 {
                        emitted.push(format!("translate: {expr} {expr}"));
                    } else if (b.mask & 1) != 0 {
                        emitted.push(format!("translate: {expr} 0"));
                    } else if (b.mask & 2) != 0 {
                        emitted.push(format!("translate: 0 {expr}"));
                    }
                }
                ThemeVarTarget::TransformOrigin => {
                    emitted.push(format!("transform-origin: {expr}"));
                }
                ThemeVarTarget::GridColsTemplate => {
                    emitted.push(format!("grid-template-columns: {expr}"));
                }
                ThemeVarTarget::GridRowsTemplate => {
                    emitted.push(format!("grid-template-rows: {expr}"));
                }
                ThemeVarTarget::TransitionTiming => {
                    emitted.push(format!("transition-timing-function: {expr}"));
                }
                ThemeVarTarget::Animation => emitted.push(format!("animation: {expr}")),
                ThemeVarTarget::CustomProperty => {
                    emitted.push(format!("{}: {expr}", b.var_name_str()));
                }
            }
            if has_later_logical && !emitted.is_empty() {
                // Remove dead earlier physical declarations overridden by this ThemeVar, then
                // insert the shorthand ThemeVar BEFORE the later concrete logical longhand so
                // CSS cascade order matches runtime (e.g. `padding: var(--gap); padding-inline-start: 16px`).
                decls.retain(|existing| !dead_prior_physical_prop(existing, b.target, covered));
                if let Some(pos) = decls
                    .iter()
                    .position(|existing| logical_css_prop_matches_target(existing, b.target))
                {
                    decls.splice(pos..pos, emitted);
                } else {
                    decls.extend(emitted);
                }
            } else {
                decls.extend(emitted);
            }
        }
    }
}
