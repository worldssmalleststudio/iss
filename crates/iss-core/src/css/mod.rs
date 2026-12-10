//! Exact Tailwind CSS v4 inline CSS emitter for 1:1 HTML parity fixtures.

mod layout;
mod motion_interactivity;
mod selectors;
mod theme_vars;
mod typography;
mod visual;

pub use selectors::{
    escape_css_class_ident, format_selector_css, format_selector_css_with_theme_mode,
};

use crate::color::IssColor;
use crate::style::{
    BgColorKeyword, BgCoord, BgImageKind, BgSizeDim, BorderStyle, BreakEdge, BreakInside,
    ColdBackground, ColdEffects, GradientInterp, GridLine, GridTemplate, GridTrack, GridTrackBound,
    IssLength, IssOffset, IssStyle, IssThemeMode, Overflow, OverscrollBehavior, RadialExtent,
    RadialShape, ShadowColor, StyleRef,
};

pub(crate) fn fmt_num(v: f32) -> String {
    if (v - v.round()).abs() < 1e-4 {
        format!("{}", v.round() as i32)
    } else {
        let s = format!("{v:.4}");
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

pub(super) fn fmt_px(v: f32) -> String {
    format!("{}px", fmt_num(v))
}

pub(super) fn fmt_length_axis(len: IssLength, vertical: bool) -> String {
    match len {
        IssLength::Px(px) => fmt_px(px),
        IssLength::Full => String::from("100%"),
        IssLength::Auto => String::from("auto"),
        IssLength::Fraction(n, d) => {
            let pct = (f64::from(n) / f64::from(d)) * 100.0;
            if (pct - pct.round()).abs() < 1e-6 {
                format!("{}%", pct.round() as i32)
            } else {
                format!("{pct:.6}%")
            }
        }
        IssLength::Percent(p) => format!("{}%", fmt_num(p)),
        IssLength::MinContent => String::from("min-content"),
        IssLength::MaxContent => String::from("max-content"),
        IssLength::FitContent => String::from("fit-content"),
        IssLength::Screen => String::from(if vertical { "100vh" } else { "100vw" }),
        IssLength::Svw => String::from("100svw"),
        IssLength::Lvw => String::from("100lvw"),
        IssLength::Dvw => String::from("100dvw"),
        IssLength::Svh => String::from("100svh"),
        IssLength::Lvh => String::from("100lvh"),
        IssLength::Dvh => String::from("100dvh"),
        IssLength::Ch(c) => format!("{}ch", fmt_num(c)),
        IssLength::CalcLinear(pct_x100, px_x8) => {
            let pct = f32::from(pct_x100) * 0.01;
            let px = f32::from(px_x8) * 0.125;
            if px >= 0.0 {
                format!("calc({}% + {}px)", fmt_num(pct), fmt_num(px))
            } else {
                format!("calc({}% - {}px)", fmt_num(pct), fmt_num(-px))
            }
        }
    }
}

pub(super) fn fmt_length(len: IssLength) -> String {
    fmt_length_axis(len, false)
}

pub(super) fn fmt_grid_track_bound(b: GridTrackBound) -> String {
    match b {
        GridTrackBound::Auto => String::from("auto"),
        GridTrackBound::MinContent => String::from("min-content"),
        GridTrackBound::MaxContent => String::from("max-content"),
        GridTrackBound::Px(px) => fmt_px(px),
        GridTrackBound::Percent(p) => format!("{}%", fmt_num(p)),
        GridTrackBound::Fr(f) => format!("{}fr", fmt_num(f)),
    }
}

pub(super) fn fmt_grid_track(t: GridTrack) -> String {
    match t {
        GridTrack::Auto => String::from("auto"),
        GridTrack::MinContent => String::from("min-content"),
        GridTrack::MaxContent => String::from("max-content"),
        GridTrack::Px(px) => fmt_px(px),
        GridTrack::Percent(p) => format!("{}%", fmt_num(p)),
        GridTrack::Fr(f) => format!("{}fr", fmt_num(f)),
        GridTrack::MinMax(min_b, max_b) => {
            format!(
                "minmax({}, {})",
                fmt_grid_track_bound(min_b),
                fmt_grid_track_bound(max_b)
            )
        }
    }
}

pub(super) fn fmt_grid_template(tpl: GridTemplate) -> String {
    match tpl {
        GridTemplate::None => String::from("none"),
        GridTemplate::Subgrid => String::from("subgrid"),
        GridTemplate::RepeatEqual(n) => format!("repeat({n}, minmax(0, 1fr))"),
        GridTemplate::Tracks { .. } => {
            let count = tpl.track_count();
            (0..count)
                .filter_map(|i| tpl.track_at(i))
                .map(fmt_grid_track)
                .collect::<Vec<_>>()
                .join(" ")
        }
    }
}

pub(super) fn fmt_grid_line(line: GridLine) -> String {
    match line {
        GridLine::Auto => String::from("auto"),
        GridLine::Line(n) => format!("{n}"),
        GridLine::Span(n) => format!("span {n}"),
    }
}

pub(super) fn fmt_offset(off: IssOffset) -> String {
    match off {
        IssOffset::Px(px) => fmt_px(px),
        IssOffset::Auto => String::from("auto"),
        IssOffset::Fraction(n, d) => {
            let pct = (f64::from(n) / f64::from(d)) * 100.0;
            if (pct - pct.round()).abs() < 1e-6 {
                format!("{}%", pct.round() as i32)
            } else {
                format!("{pct:.6}%")
            }
        }
    }
}

pub(super) fn fmt_overflow(o: Overflow) -> &'static str {
    match o {
        Overflow::Visible => "visible",
        Overflow::Hidden => "hidden",
        Overflow::Clip => "clip",
        Overflow::Auto => "auto",
        Overflow::Scroll => "scroll",
    }
}

pub(super) fn fmt_overscroll(o: OverscrollBehavior) -> &'static str {
    match o {
        OverscrollBehavior::Auto => "auto",
        OverscrollBehavior::Contain => "contain",
        OverscrollBehavior::None => "none",
    }
}

pub(super) fn fmt_break_edge(b: BreakEdge) -> &'static str {
    match b {
        BreakEdge::Auto => "auto",
        BreakEdge::Avoid => "avoid",
        BreakEdge::All => "all",
        BreakEdge::AvoidPage => "avoid-page",
        BreakEdge::Page => "page",
        BreakEdge::Left => "left",
        BreakEdge::Right => "right",
        BreakEdge::Column => "column",
    }
}

pub(super) fn fmt_break_inside(b: BreakInside) -> &'static str {
    match b {
        BreakInside::Auto => "auto",
        BreakInside::Avoid => "avoid",
        BreakInside::AvoidPage => "avoid-page",
        BreakInside::AvoidColumn => "avoid-column",
    }
}

pub(super) fn fmt_bg_coord(c: BgCoord) -> String {
    match c {
        BgCoord::Percent(p) => format!("{}%", fmt_num(p)),
        BgCoord::Px(px) => fmt_px(px),
    }
}

pub(super) fn fmt_bg_size_dim(d: BgSizeDim) -> String {
    match d {
        BgSizeDim::Auto => String::from("auto"),
        BgSizeDim::Percent(p) => format!("{}%", fmt_num(p)),
        BgSizeDim::Px(px) => fmt_px(px),
    }
}

pub(super) fn fmt_border_style(s: BorderStyle) -> &'static str {
    match s {
        BorderStyle::Solid => "solid",
        BorderStyle::Dashed => "dashed",
        BorderStyle::Dotted => "dotted",
        BorderStyle::Double => "double",
        BorderStyle::Hidden => "hidden",
        BorderStyle::None => "none",
    }
}

pub(super) fn fmt_bg_kw(kw: BgColorKeyword) -> &'static str {
    match kw {
        BgColorKeyword::Inherit => "inherit",
        BgColorKeyword::Current => "currentColor",
    }
}

pub(super) fn fmt_gradient_stops(b: &ColdBackground) -> String {
    let from_c = if let Some(c) = b.from_color() {
        c.to_css()
    } else if let Some(kw) = b.from_color_keyword() {
        String::from(fmt_bg_kw(kw))
    } else {
        IssColor::TRANSPARENT.to_css()
    };
    let to_c = if let Some(c) = b.to_color() {
        c.to_css()
    } else if let Some(kw) = b.to_color_keyword() {
        String::from(fmt_bg_kw(kw))
    } else {
        IssColor::TRANSPARENT.to_css()
    };
    let via_opt = if let Some(vc) = b.via_color() {
        Some(vc.to_css())
    } else {
        b.via_color_keyword().map(|kw| String::from(fmt_bg_kw(kw)))
    };
    let mut parts: Vec<String> = Vec::with_capacity(3);
    if let Some(fp) = b.from_pos.get() {
        parts.push(format!("{from_c} {}%", fmt_num(fp)));
    } else {
        parts.push(from_c);
    }
    if let Some(vc) = via_opt {
        if let Some(vp) = b.via_pos.get() {
            parts.push(format!("{vc} {}%", fmt_num(vp)));
        } else {
            parts.push(vc);
        }
    }
    if let Some(tp) = b.to_pos.get() {
        parts.push(format!("{to_c} {}%", fmt_num(tp)));
    } else {
        parts.push(to_c);
    }
    parts.join(", ")
}

pub(super) fn fmt_background_image(b: &ColdBackground, custom_image: Option<&str>) -> Option<String> {
    let kind = b.image_kind?;
    let interp = b.interp.unwrap_or(GradientInterp::Oklab).to_css();
    match kind {
        BgImageKind::None => Some(String::from("none")),
        BgImageKind::LinearDir => {
            let dir = b.linear_dir?.to_css();
            let stops = fmt_gradient_stops(b);
            Some(format!("linear-gradient({dir} {interp}, {stops})"))
        }
        BgImageKind::LinearAngle => {
            let deg = b.angle_deg.unwrap_or(180.0);
            let stops = fmt_gradient_stops(b);
            Some(format!("linear-gradient({}deg {interp}, {stops})", fmt_num(deg)))
        }
        BgImageKind::Radial => {
            let mut head: Vec<String> = Vec::new();
            if let Some(sh) = b.radial_shape {
                head.push(match sh {
                    RadialShape::Circle => String::from("circle"),
                    RadialShape::Ellipse => String::from("ellipse"),
                });
            }
            if let Some(ex) = b.radial_extent {
                head.push(match ex {
                    RadialExtent::ClosestSide => String::from("closest-side"),
                    RadialExtent::FarthestSide => String::from("farthest-side"),
                    RadialExtent::ClosestCorner => String::from("closest-corner"),
                    RadialExtent::FarthestCorner => String::from("farthest-corner"),
                });
            }
            let gx = b.grad_at_x();
            let gy = b.grad_at_y();
            if gx.is_some() || gy.is_some() {
                let ax = gx.unwrap_or(BgCoord::Percent(50.0));
                let ay = gy.unwrap_or(BgCoord::Percent(50.0));
                head.push(format!("at {} {}", fmt_bg_coord(ax), fmt_bg_coord(ay)));
            }
            head.push(interp.to_owned());
            let stops = fmt_gradient_stops(b);
            Some(format!("radial-gradient({}, {stops})", head.join(" ")))
        }
        BgImageKind::Conic => {
            let deg = b.angle_deg.unwrap_or(0.0);
            let mut head: Vec<String> = Vec::new();
            if deg.abs() > 1e-4 {
                head.push(format!("from {}deg", fmt_num(deg)));
            }
            let gx = b.grad_at_x();
            let gy = b.grad_at_y();
            if gx.is_some() || gy.is_some() {
                let ax = gx.unwrap_or(BgCoord::Percent(50.0));
                let ay = gy.unwrap_or(BgCoord::Percent(50.0));
                head.push(format!("at {} {}", fmt_bg_coord(ax), fmt_bg_coord(ay)));
            }
            head.push(interp.to_owned());
            let stops = fmt_gradient_stops(b);
            Some(format!("conic-gradient({}, {stops})", head.join(" ")))
        }
        BgImageKind::Arbitrary => custom_image.map(str::to_owned),
    }
}

pub(super) fn fmt_shadow_color_css(
    sc: Option<ShadowColor>,
    alpha_override: Option<f32>,
    default_alpha: f32,
) -> String {
    match sc {
        Some(ShadowColor::Color(c)) => match alpha_override {
            Some(a) => c.with_opacity(a).to_css(),
            None => c.to_css(),
        },
        Some(ShadowColor::Current) => match alpha_override {
            Some(a) => format!(
                "color-mix(in oklab, currentColor {}%, transparent)",
                fmt_num(a * 100.0)
            ),
            None => String::from("currentColor"),
        },
        Some(ShadowColor::Inherit) => String::from("inherit"),
        None | Some(ShadowColor::Initial) => {
            format!("rgb(0 0 0 / {})", fmt_num(alpha_override.unwrap_or(default_alpha)))
        }
    }
}

pub(super) fn fmt_mask_stop_color_css(c: IssColor) -> String {
    if c == IssColor::BLACK {
        String::from("black")
    } else if c == IssColor::WHITE {
        String::from("white")
    } else if c.a == 0 {
        String::from("transparent")
    } else {
        c.to_css()
    }
}

pub(super) fn fmt_mask_stops_css(e: &ColdEffects, layer: usize) -> String {
    let from_c = fmt_mask_stop_color_css(e.mask_stop_from_color(layer));
    let to_c = fmt_mask_stop_color_css(e.mask_stop_to_color(layer));
    let from_p = e
        .mask_stop_from_pos(layer)
        .unwrap_or(BgCoord::Percent(0.0));
    let to_p = e
        .mask_stop_to_pos(layer)
        .unwrap_or(BgCoord::Percent(100.0));
    format!(
        "{from_c} {}, {to_c} {}",
        fmt_bg_coord(from_p),
        fmt_bg_coord(to_p)
    )
}

pub(super) fn fmt_mask_image_layers(e: &ColdEffects, custom: Option<&str>) -> Option<(String, bool)> {
    if (e.mask_flags & ColdEffects::MASK_NONE) != 0 {
        return Some((String::from("none"), false));
    }
    if (e.mask_flags & ColdEffects::MASK_ARBITRARY) != 0 {
        return custom.map(|s| (s.to_owned(), false));
    }
    let mut layers: Vec<String> = Vec::new();
    if (e.mask_flags & ColdEffects::MASK_LINEAR) != 0 {
        let deg = e.mask_linear_angle().unwrap_or(0.0);
        layers.push(format!(
            "linear-gradient({}deg, {})",
            fmt_num(deg),
            fmt_mask_stops_css(e, 4)
        ));
    } else {
        for &(idx, dir) in &[(3usize, "left"), (1, "right"), (2, "bottom"), (0, "top")] {
            if (e.mask_flags & (1u16 << idx)) != 0 {
                layers.push(format!(
                    "linear-gradient(to {dir}, {})",
                    fmt_mask_stops_css(e, idx)
                ));
            }
        }
    }
    if (e.mask_flags & ColdEffects::MASK_RADIAL) != 0 {
        let sh = match e.mask_radial_shape().unwrap_or(RadialShape::Ellipse) {
            RadialShape::Circle => "circle",
            RadialShape::Ellipse => "ellipse",
        };
        let ex = match e.mask_radial_extent().unwrap_or(RadialExtent::FarthestCorner) {
            RadialExtent::ClosestSide => "closest-side",
            RadialExtent::FarthestSide => "farthest-side",
            RadialExtent::ClosestCorner => "closest-corner",
            RadialExtent::FarthestCorner => "farthest-corner",
        };
        let ax = e.mask_radial_at_x().unwrap_or(BgCoord::Percent(50.0));
        let ay = e.mask_radial_at_y().unwrap_or(BgCoord::Percent(50.0));
        layers.push(format!(
            "radial-gradient({sh} {ex} at {} {}, {})",
            fmt_bg_coord(ax),
            fmt_bg_coord(ay),
            fmt_mask_stops_css(e, 5)
        ));
    }
    if (e.mask_flags & ColdEffects::MASK_CONIC) != 0 {
        let deg = e.mask_conic_angle().unwrap_or(0.0);
        layers.push(format!(
            "conic-gradient(from {}deg, {})",
            fmt_num(deg),
            fmt_mask_stops_css(e, 6)
        ));
    }
    if layers.is_empty() {
        None
    } else {
        Some((layers.join(", "), true))
    }
}

pub(super) const CSS_LOG_PAD_START: u32 = 1 << 0;
pub(super) const CSS_LOG_PAD_END: u32 = 1 << 1;
pub(super) const CSS_LOG_MARGIN_START: u32 = 1 << 2;
pub(super) const CSS_LOG_MARGIN_END: u32 = 1 << 3;
pub(super) const CSS_LOG_INSET_START: u32 = 1 << 4;
pub(super) const CSS_LOG_INSET_END: u32 = 1 << 5;
pub(super) const CSS_LOG_BORDER_START: u32 = 1 << 6;
pub(super) const CSS_LOG_BORDER_END: u32 = 1 << 7;
pub(super) const CSS_LOG_BCOLOR_START: u32 = 1 << 8;
pub(super) const CSS_LOG_BCOLOR_END: u32 = 1 << 9;
pub(super) const CSS_LOG_RAD_SS: u32 = 1 << 10;
pub(super) const CSS_LOG_RAD_SE: u32 = 1 << 11;
pub(super) const CSS_LOG_RAD_EE: u32 = 1 << 12;
pub(super) const CSS_LOG_RAD_ES: u32 = 1 << 13;
pub(super) const CSS_LOG_SCROLL_M_START: u32 = 1 << 14;
pub(super) const CSS_LOG_SCROLL_M_END: u32 = 1 << 15;
pub(super) const CSS_LOG_SCROLL_P_START: u32 = 1 << 16;
pub(super) const CSS_LOG_SCROLL_P_END: u32 = 1 << 17;

/// Derives on-demand which base edges/corners were last written by W3C logical utilities
/// (`ps`/`pe`, `ms`/`me`, `start`/`end`, `border-s`/`e`, `rounded-s`/`e`, `scroll-ms`/`me`/`ps`/`pe`)
/// so `to_inline_css()` emits W3C logical property names without storing any bitmasks on `ColdLayout`.
pub(super) fn base_logical_css_mask(style: &StyleRef<'_>) -> u32 {
    if style.rtl_flipped()
        || !style
            .features()
            .contains(crate::style::FeatureFlags::HAS_LOGICAL_PROPS)
    {
        return 0;
    }
    let mut bits: u32 = 0;
    for d in style.non_pseudo_decls() {
        if !d.is_base() || d.is_theme_var() {
            continue;
        }
        use crate::style::StyleOp;
        match d.op {
            StyleOp::Pad { mask, .. } => {
                if (mask & 8) != 0 { bits &= !CSS_LOG_PAD_START; }
                if (mask & 2) != 0 { bits &= !CSS_LOG_PAD_END; }
            }
            StyleOp::PadLogical { mask, .. } => {
                if (mask & 1) != 0 { bits |= CSS_LOG_PAD_START; }
                if (mask & 2) != 0 { bits |= CSS_LOG_PAD_END; }
            }
            StyleOp::Margin { mask, .. } | StyleOp::MarginAuto(mask) => {
                if (mask & 8) != 0 { bits &= !CSS_LOG_MARGIN_START; }
                if (mask & 2) != 0 { bits &= !CSS_LOG_MARGIN_END; }
            }
            StyleOp::MarginXAuto => {
                bits &= !(CSS_LOG_MARGIN_START | CSS_LOG_MARGIN_END);
            }
            StyleOp::MarginLogical { mask, .. } | StyleOp::MarginAutoLogical(mask) => {
                if (mask & 1) != 0 { bits |= CSS_LOG_MARGIN_START; }
                if (mask & 2) != 0 { bits |= CSS_LOG_MARGIN_END; }
            }
            StyleOp::PosLeft(_) => bits &= !CSS_LOG_INSET_START,
            StyleOp::PosRight(_) => bits &= !CSS_LOG_INSET_END,
            StyleOp::InsetInlineStart(_) => bits |= CSS_LOG_INSET_START,
            StyleOp::InsetInlineEnd(_) => bits |= CSS_LOG_INSET_END,
            StyleOp::BorderWidth { mask, .. } => {
                if (mask & 8) != 0 { bits &= !CSS_LOG_BORDER_START; }
                if (mask & 2) != 0 { bits &= !CSS_LOG_BORDER_END; }
            }
            StyleOp::BorderWidthLogical { mask, .. } => {
                if (mask & 1) != 0 { bits |= CSS_LOG_BORDER_START; }
                if (mask & 2) != 0 { bits |= CSS_LOG_BORDER_END; }
            }
            StyleOp::BorderColor(_) | StyleOp::BorderColorKeyword(_) => {
                bits &= !(CSS_LOG_BCOLOR_START | CSS_LOG_BCOLOR_END);
            }
            StyleOp::BorderSideColor { mask, .. } | StyleOp::BorderSideColorKeyword { mask, .. } => {
                if (mask & 8) != 0 { bits &= !CSS_LOG_BCOLOR_START; }
                if (mask & 2) != 0 { bits &= !CSS_LOG_BCOLOR_END; }
            }
            StyleOp::BorderSideColorLogical { mask, .. }
            | StyleOp::BorderSideColorKeywordLogical { mask, .. } => {
                if (mask & 1) != 0 { bits |= CSS_LOG_BCOLOR_START; }
                if (mask & 2) != 0 { bits |= CSS_LOG_BCOLOR_END; }
            }
            StyleOp::BorderRadius { mask, .. } => {
                if (mask & 1) != 0 { bits &= !CSS_LOG_RAD_SS; }
                if (mask & 2) != 0 { bits &= !CSS_LOG_RAD_SE; }
                if (mask & 4) != 0 { bits &= !CSS_LOG_RAD_EE; }
                if (mask & 8) != 0 { bits &= !CSS_LOG_RAD_ES; }
            }
            StyleOp::BorderRadiusLogical { mask, .. } => {
                if (mask & 1) != 0 { bits |= CSS_LOG_RAD_SS; }
                if (mask & 2) != 0 { bits |= CSS_LOG_RAD_SE; }
                if (mask & 4) != 0 { bits |= CSS_LOG_RAD_EE; }
                if (mask & 8) != 0 { bits |= CSS_LOG_RAD_ES; }
            }
            StyleOp::ScrollMargin { mask, .. } => {
                if (mask & 0x10) != 0 { bits |= CSS_LOG_SCROLL_M_START; }
                else if (mask & 8) != 0 { bits &= !CSS_LOG_SCROLL_M_START; }
                if (mask & 0x20) != 0 { bits |= CSS_LOG_SCROLL_M_END; }
                else if (mask & 2) != 0 { bits &= !CSS_LOG_SCROLL_M_END; }
            }
            StyleOp::ScrollPadding { mask, .. } => {
                if (mask & 0x10) != 0 { bits |= CSS_LOG_SCROLL_P_START; }
                else if (mask & 8) != 0 { bits &= !CSS_LOG_SCROLL_P_START; }
                if (mask & 0x20) != 0 { bits |= CSS_LOG_SCROLL_P_END; }
                else if (mask & 2) != 0 { bits &= !CSS_LOG_SCROLL_P_END; }
            }
            _ => {}
        }
    }
    bits
}

#[derive(Debug, Clone, Copy)]
pub(super) enum BorderColorCssVal {
    Color(crate::color::IssColor),
    Keyword(crate::style::BorderColorKeyword),
}

impl BorderColorCssVal {
    pub(super) fn to_css(self) -> String {
        match self {
            Self::Color(c) => c.to_css(),
            Self::Keyword(crate::style::BorderColorKeyword::Inherit) => String::from("inherit"),
            Self::Keyword(crate::style::BorderColorKeyword::Current) => {
                String::from("currentColor")
            }
        }
    }
}

/// Separate physical + logical inline values tracked from the base declaration stream so mixed
/// pairs (`ps-4 pl-2`, `ms-4 ml-2`, `start-4 left-2`, `border-s-4 border-r-2`,
/// `border-s-4 border-l-2`, `border-s-red-500 border-r-blue-500`, `rounded-ss-lg rounded-tr-sm`)
/// emit exact physical and logical CSS properties in declaration order without corruption.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct MixedLogicalCss {
    pub pad_start: Option<(u32, f32)>,
    pub pad_end: Option<(u32, f32)>,
    pub pad_left: Option<(u32, f32)>,
    pub pad_right: Option<(u32, f32)>,
    pub margin_start: Option<(u32, Option<f32>)>,
    pub margin_end: Option<(u32, Option<f32>)>,
    pub margin_left: Option<(u32, Option<f32>)>,
    pub margin_right: Option<(u32, Option<f32>)>,
    pub inset_start: Option<(u32, crate::style::IssOffset)>,
    pub inset_end: Option<(u32, crate::style::IssOffset)>,
    pub inset_left: Option<(u32, crate::style::IssOffset)>,
    pub inset_right: Option<(u32, crate::style::IssOffset)>,
    pub bw_start: Option<(u32, f32)>,
    pub bw_end: Option<(u32, f32)>,
    pub bw_left: Option<(u32, f32)>,
    pub bw_right: Option<(u32, f32)>,
    pub bc_start: Option<(u32, BorderColorCssVal)>,
    pub bc_end: Option<(u32, BorderColorCssVal)>,
    pub bc_left: Option<(u32, BorderColorCssVal)>,
    pub bc_right: Option<(u32, BorderColorCssVal)>,
    pub rad_ss: Option<(u32, f32)>,
    pub rad_se: Option<(u32, f32)>,
    pub rad_ee: Option<(u32, f32)>,
    pub rad_es: Option<(u32, f32)>,
    pub rad_tl: Option<(u32, f32)>,
    pub rad_tr: Option<(u32, f32)>,
    pub rad_br: Option<(u32, f32)>,
    pub rad_bl: Option<(u32, f32)>,
    pub scroll_m_start: Option<(u32, f32)>,
    pub scroll_m_end: Option<(u32, f32)>,
    pub scroll_m_left: Option<(u32, f32)>,
    pub scroll_m_right: Option<(u32, f32)>,
    pub scroll_p_start: Option<(u32, f32)>,
    pub scroll_p_end: Option<(u32, f32)>,
    pub scroll_p_left: Option<(u32, f32)>,
    pub scroll_p_right: Option<(u32, f32)>,
}

pub(super) fn base_mixed_logical_css(style: &StyleRef<'_>) -> MixedLogicalCss {
    let mut out = MixedLogicalCss::default();
    if style.rtl_flipped()
        || !style
            .features()
            .contains(crate::style::FeatureFlags::HAS_LOGICAL_PROPS)
    {
        return out;
    }
    let mut seq: u32 = 0;
    for d in style.non_pseudo_decls() {
        if !d.is_base() || d.is_theme_var() {
            continue;
        }
        seq += 1;
        use crate::style::StyleOp;
        match d.op {
            StyleOp::Pad { mask, px } => {
                if (mask & 0b1010) == 0b1010 {
                    out.pad_start = None;
                    out.pad_end = None;
                }
                if (mask & 8) != 0 { out.pad_left = Some((seq, px)); }
                if (mask & 2) != 0 { out.pad_right = Some((seq, px)); }
            }
            StyleOp::PadLogical { mask, px } => {
                if (mask & 1) != 0 { out.pad_start = Some((seq, px)); }
                if (mask & 2) != 0 { out.pad_end = Some((seq, px)); }
            }
            StyleOp::Margin { mask, px } => {
                if (mask & 0b1010) == 0b1010 {
                    out.margin_start = None;
                    out.margin_end = None;
                }
                if (mask & 8) != 0 { out.margin_left = Some((seq, Some(px))); }
                if (mask & 2) != 0 { out.margin_right = Some((seq, Some(px))); }
            }
            StyleOp::MarginAuto(mask) => {
                if (mask & 0b1010) == 0b1010 {
                    out.margin_start = None;
                    out.margin_end = None;
                }
                if (mask & 8) != 0 { out.margin_left = Some((seq, None)); }
                if (mask & 2) != 0 { out.margin_right = Some((seq, None)); }
            }
            StyleOp::MarginXAuto => {
                out.margin_start = None;
                out.margin_end = None;
                out.margin_left = Some((seq, None));
                out.margin_right = Some((seq, None));
            }
            StyleOp::MarginLogical { mask, px } => {
                if (mask & 1) != 0 { out.margin_start = Some((seq, Some(px))); }
                if (mask & 2) != 0 { out.margin_end = Some((seq, Some(px))); }
            }
            StyleOp::MarginAutoLogical(mask) => {
                if (mask & 1) != 0 { out.margin_start = Some((seq, None)); }
                if (mask & 2) != 0 { out.margin_end = Some((seq, None)); }
            }
            StyleOp::PosLeft(off) => out.inset_left = Some((seq, off)),
            StyleOp::PosRight(off) => out.inset_right = Some((seq, off)),
            StyleOp::InsetInlineStart(off) => out.inset_start = Some((seq, off)),
            StyleOp::InsetInlineEnd(off) => out.inset_end = Some((seq, off)),
            StyleOp::BorderWidth { mask, px } => {
                if (mask & 0b1010) == 0b1010 {
                    out.bw_start = None;
                    out.bw_end = None;
                }
                if (mask & 8) != 0 { out.bw_left = Some((seq, px)); }
                if (mask & 2) != 0 { out.bw_right = Some((seq, px)); }
            }
            StyleOp::BorderWidthLogical { mask, px } => {
                if (mask & 1) != 0 { out.bw_start = Some((seq, px)); }
                if (mask & 2) != 0 { out.bw_end = Some((seq, px)); }
            }
            StyleOp::BorderColor(color) => {
                out.bc_start = None;
                out.bc_end = None;
                out.bc_left = Some((seq, BorderColorCssVal::Color(color)));
                out.bc_right = Some((seq, BorderColorCssVal::Color(color)));
            }
            StyleOp::BorderColorKeyword(kw) => {
                out.bc_start = None;
                out.bc_end = None;
                out.bc_left = Some((seq, BorderColorCssVal::Keyword(kw)));
                out.bc_right = Some((seq, BorderColorCssVal::Keyword(kw)));
            }
            StyleOp::BorderSideColor { mask, color } => {
                if (mask & 0b1010) == 0b1010 {
                    out.bc_start = None;
                    out.bc_end = None;
                }
                if (mask & 8) != 0 { out.bc_left = Some((seq, BorderColorCssVal::Color(color))); }
                if (mask & 2) != 0 { out.bc_right = Some((seq, BorderColorCssVal::Color(color))); }
            }
            StyleOp::BorderSideColorKeyword { mask, kw } => {
                if (mask & 0b1010) == 0b1010 {
                    out.bc_start = None;
                    out.bc_end = None;
                }
                if (mask & 8) != 0 { out.bc_left = Some((seq, BorderColorCssVal::Keyword(kw))); }
                if (mask & 2) != 0 { out.bc_right = Some((seq, BorderColorCssVal::Keyword(kw))); }
            }
            StyleOp::BorderSideColorLogical { mask, color } => {
                if (mask & 1) != 0 { out.bc_start = Some((seq, BorderColorCssVal::Color(color))); }
                if (mask & 2) != 0 { out.bc_end = Some((seq, BorderColorCssVal::Color(color))); }
            }
            StyleOp::BorderSideColorKeywordLogical { mask, kw } => {
                if (mask & 1) != 0 { out.bc_start = Some((seq, BorderColorCssVal::Keyword(kw))); }
                if (mask & 2) != 0 { out.bc_end = Some((seq, BorderColorCssVal::Keyword(kw))); }
            }
            StyleOp::BorderRadius { mask, px } => {
                if (mask & 0x0F) == 0x0F {
                    out.rad_ss = None;
                    out.rad_se = None;
                    out.rad_ee = None;
                    out.rad_es = None;
                }
                if (mask & 1) != 0 { out.rad_tl = Some((seq, px)); }
                if (mask & 2) != 0 { out.rad_tr = Some((seq, px)); }
                if (mask & 4) != 0 { out.rad_br = Some((seq, px)); }
                if (mask & 8) != 0 { out.rad_bl = Some((seq, px)); }
            }
            StyleOp::BorderRadiusLogical { mask, px } => {
                if (mask & 1) != 0 { out.rad_ss = Some((seq, px)); }
                if (mask & 2) != 0 { out.rad_se = Some((seq, px)); }
                if (mask & 4) != 0 { out.rad_ee = Some((seq, px)); }
                if (mask & 8) != 0 { out.rad_es = Some((seq, px)); }
            }
            StyleOp::ScrollMargin { mask, px } => {
                if (mask & 0b1010) == 0b1010 {
                    out.scroll_m_start = None;
                    out.scroll_m_end = None;
                }
                if (mask & 0x10) != 0 { out.scroll_m_start = Some((seq, px)); }
                if (mask & 0x20) != 0 { out.scroll_m_end = Some((seq, px)); }
                if (mask & 8) != 0 { out.scroll_m_left = Some((seq, px)); }
                if (mask & 2) != 0 { out.scroll_m_right = Some((seq, px)); }
            }
            StyleOp::ScrollPadding { mask, px } => {
                if (mask & 0b1010) == 0b1010 {
                    out.scroll_p_start = None;
                    out.scroll_p_end = None;
                }
                if (mask & 0x10) != 0 { out.scroll_p_start = Some((seq, px)); }
                if (mask & 0x20) != 0 { out.scroll_p_end = Some((seq, px)); }
                if (mask & 8) != 0 { out.scroll_p_left = Some((seq, px)); }
                if (mask & 2) != 0 { out.scroll_p_right = Some((seq, px)); }
            }
            _ => {}
        }
    }
    out
}

/// Builds a helper `IssStyle` from a canonical-ordered subset of declarations, preserving
/// each declaration's exact `merge_layer` and `prop_order` (including shorthand overrides like
/// `SIZE_SHORTHAND`) and replaying concrete ops in `eff_dir`.
fn build_css_sub_style(
    decls_iter: impl Iterator<Item = crate::style::Decl>,
    themes: &[crate::style::ThemeVarPayload],
    eff_dir: crate::style::IssDirection,
) -> IssStyle {
    let mut sub = IssStyle::EMPTY;
    let mut set = crate::style::OwnedDeclSet {
        resolved_rtl: eff_dir.is_rtl(),
        ..Default::default()
    };
    for d in decls_iter {
        let src = set.next_source_order;
        set.next_source_order = src.saturating_add(1);
        let mut ck = crate::style::CascadeKey::from_variant(
            crate::style::VariantKey::BASE,
            &crate::style::SelectorChain::EMPTY,
            d.cascade.prop_order,
            src,
        );
        ck.merge_layer = d.cascade.merge_layer;
        if ck.merge_layer > set.max_layer {
            set.max_layer = ck.merge_layer;
        }
        if d.theme_idx != 0 {
            if let Some(&payload) = themes.get((d.theme_idx - 1) as usize) {
                let tidx = set.intern_theme_var(payload);
                set.decls.push(crate::style::Decl::theme_var(
                    crate::style::VariantKey::BASE,
                    0,
                    tidx,
                    ck,
                ));
            }
        } else {
            set.decls.push(crate::style::Decl::concrete(
                crate::style::VariantKey::BASE,
                0,
                ck,
                d.op,
            ));
            sub.apply_op_dir(d.op, eff_dir);
        }
    }
    if !set.decls.is_empty() {
        set.sort_canonical();
        sub.decls = crate::style::DeclStorage::Owned(Box::new(set));
    } else if eff_dir.is_rtl() {
        sub.decls = crate::style::DeclStorage::ResolvedRtl;
    }
    sub.recompute_features();
    sub
}

impl<'a> StyleRef<'a> {
    fn emit_base_css_decls(&self) -> Vec<String> {
        let mut decls: Vec<String> = Vec::new();
        self.emit_layout_css(&mut decls);
        self.emit_visual_base_css(&mut decls);
        self.emit_typography_css(&mut decls);
        self.emit_effects_and_filters_css(&mut decls);
        self.emit_motion_and_interactivity_css(&mut decls);
        self.emit_theme_var_css(&mut decls);
        decls
    }

    /// Emits exact inline CSS declarations matching Tailwind CSS v4 utilities for 1:1 browser parity.
    pub fn to_inline_css(&self) -> String {
        let mut decls = self.emit_base_css_decls();
        let all_decls = self.non_pseudo_decls();
        let themes = self.theme_vars();
        let has_base_imp = all_decls.iter().any(|d| d.is_base() && d.is_important());
        if has_base_imp {
            let eff_dir = if self.rtl_flipped() {
                crate::style::IssDirection::Rtl
            } else {
                crate::style::IssDirection::Ltr
            };
            let imp_sub = build_css_sub_style(
                all_decls
                    .iter()
                    .copied()
                    .filter(|d| d.is_base() && d.is_important()),
                themes,
                eff_dir,
            );
            let imp_ref = imp_sub.as_style_ref();
            let imp_has_border_style = imp_ref.border_style().is_some();
            let imp_has_border_color = imp_ref.border_color().is_some()
                || imp_ref.border_color_keyword().is_some()
                || theme_vars::has_base_binding(&imp_ref, crate::style::ThemeVarTarget::BorderColor);
            let imp_decls = imp_ref.emit_base_css_decls();
            for imp_d in imp_decls {
                let imp_prop = imp_d.split(':').next().unwrap_or("").trim();
                // Do not let synthetic `border-style: solid` or `border-color: currentColor`
                // defaults from an important `border-t-2!` clobber base border style/color.
                if imp_prop == "border-style" && !imp_has_border_style {
                    continue;
                }
                if imp_prop == "border-color" && !imp_has_border_color {
                    continue;
                }
                let imp_formatted = format!("{imp_d} !important");
                // Deduplicate all prior declarations for the same property (e.g. concrete
                // `background-color` + base `var(--my-bg)` when `bg-(--my-bg)!` wins).
                let mut replaced = false;
                let mut i = 0;
                while i < decls.len() {
                    if decls[i].split(':').next().unwrap_or("").trim() == imp_prop {
                        if !replaced {
                            decls[i] = imp_formatted.clone();
                            replaced = true;
                            i += 1;
                        } else {
                            decls.remove(i);
                        }
                    } else {
                        i += 1;
                    }
                }
                if !replaced {
                    decls.push(imp_formatted);
                }
            }
        }
        decls.join("; ")
    }

    /// Emits exact CSS stylesheet rules for all conditional variants (`sm:`..`2xl:`, `max-*`,
    /// `min-[...]`, `@container` queries, `dark:`, `hover:`, `group-*`, `peer-*`, structural,
    /// `*:*`, `**:*`, `has-*`, `not-*`, `in-*`, pseudo-elements) scoped to `scope_selector`
    /// using [`IssThemeMode::System`].
    pub fn to_css_rules(&self, scope_selector: &str) -> Vec<String> {
        self.to_css_rules_with_theme_mode(scope_selector, IssThemeMode::System)
    }

    /// Emits exact CSS stylesheet rules for all conditional variants using the specified
    /// [`IssThemeMode`] (`System`, `Class`, or `DataAttribute`) for `dark:*` rules.
    pub fn to_css_rules_with_theme_mode(
        &self,
        scope_selector: &str,
        theme_mode: IssThemeMode,
    ) -> Vec<String> {
        let all_decls = self.decls();
        let chains = self.chains();
        let themes = self.theme_vars();
        let mut groups: Vec<(crate::style::VariantKey, crate::style::SelectorChain)> = Vec::new();
        for d in all_decls {
            if d.chain_idx == 0 && d.key == crate::style::VariantKey::BASE {
                continue;
            }
            let ch = if d.chain_idx == 0 {
                crate::style::SelectorChain::EMPTY
            } else {
                chains
                    .get((d.chain_idx - 1) as usize)
                    .copied()
                    .unwrap_or(crate::style::SelectorChain::EMPTY)
            };
            let pair = (d.key, ch);
            if !groups.contains(&pair) {
                groups.push(pair);
            }
        }
        if groups.is_empty() {
            return Vec::new();
        }
        groups.sort_by_key(|(k, c)| crate::style::CascadeKey::for_selector_group(*k, c));
        let eff_dir = if self.rtl_flipped() {
            crate::style::IssDirection::Rtl
        } else {
            crate::style::IssDirection::Ltr
        };
        let mut rules = Vec::with_capacity(groups.len());
        for (key, chain) in groups {
            let mut sub = build_css_sub_style(
                all_decls.iter().copied().filter(|d| {
                    if d.key != key {
                        return false;
                    }
                    let ch = if d.chain_idx == 0 {
                        crate::style::SelectorChain::EMPTY
                    } else {
                        chains
                            .get((d.chain_idx - 1) as usize)
                            .copied()
                            .unwrap_or(crate::style::SelectorChain::EMPTY)
                    };
                    ch == chain
                }),
                themes,
                eff_dir,
            );
            // If a conditional rule sets a border width without its own border color,
            // inherit the base element's border color so CSS doesn't clobber it with
            // `DEFAULT_BORDER_COLOR` (`#e5e7eb`).
            if sub.as_style_ref().has_any_border_width_set()
                && sub.as_style_ref().border_color().is_none()
                && sub.as_style_ref().border_color_keyword().is_none()
            {
                if let Some(bc) = self.border_color() {
                    sub.apply_op_raw(crate::style::StyleOp::BorderColor(bc));
                } else if let Some(kw) = self.border_color_keyword() {
                    sub.apply_op_raw(crate::style::StyleOp::BorderColorKeyword(kw));
                }
            }
            let mut decls = sub.to_inline_css();
            if decls.is_empty() {
                continue;
            }
            // Tailwind CSS v4 automatically sets `content: ""` on `before:` / `after:` unless
            // explicitly overridden (e.g. `before:content-['...']` or `before:content-none`).
            if matches!(
                chain.pseudo_element(),
                Some(crate::style::PseudoElement::Before | crate::style::PseudoElement::After)
            ) && sub.as_style_ref().content_value().is_none()
            {
                decls = format!(r#"content: ""; {decls}"#);
            }
            let sel =
                format_selector_css_with_theme_mode(scope_selector, key, &chain, theme_mode);
            let body = if key.has_important() {
                split_css_decls_quote_aware(&decls)
                    .into_iter()
                    .map(|d| format!("{d} !important"))
                    .collect::<Vec<_>>()
                    .join("; ")
            } else {
                decls
            };
            let mut rule = format!("{sel} {{ {body}; }}");
            for at_rule in selectors::collect_at_rules(key, &chain, theme_mode)
                .into_iter()
                .rev()
            {
                rule = format!("{at_rule} {{ {rule} }}");
            }
            rules.push(rule);
        }
        rules
    }

    /// Returns inline CSS border rule applied between children for `divide-y` or `divide-x`.
    pub fn divide_separator_css(&self, vertical_stack: bool) -> Option<(f32, String)> {
        let w = if vertical_stack {
            self.divide_y()?
        } else {
            self.divide_x()?
        };
        if w <= 0.0 {
            return None;
        }
        let dstyle = self.divide_style();
        if matches!(dstyle, Some(BorderStyle::None | BorderStyle::Hidden)) {
            return None;
        }
        let c = if let Some(dc) = self.divide_color() {
            match self.opacity() {
                Some(o) => dc.with_opacity(o).to_css(),
                None => dc.to_css(),
            }
        } else if let Some(kw) = self.divide_color_keyword() {
            String::from(match kw {
                crate::style::BorderColorKeyword::Inherit => "inherit",
                crate::style::BorderColorKeyword::Current => "currentColor",
            })
        } else {
            String::from("currentColor")
        };
        match dstyle {
            None | Some(BorderStyle::Solid) => {
                if vertical_stack {
                    Some((
                        w,
                        format!(
                            "width: 100%; height: {}; background-color: {c}; flex-shrink: 0;",
                            fmt_px(w)
                        ),
                    ))
                } else {
                    Some((
                        w,
                        format!(
                            "width: {}; align-self: stretch; background-color: {c}; flex-shrink: 0;",
                            fmt_px(w)
                        ),
                    ))
                }
            }
            Some(st) => {
                let st_css = fmt_border_style(st);
                if vertical_stack {
                    Some((
                        w,
                        format!(
                            "width: 100%; height: 0; border-top: {} {st_css} {c}; flex-shrink: 0;",
                            fmt_px(w)
                        ),
                    ))
                } else {
                    Some((
                        w,
                        format!(
                            "width: 0; align-self: stretch; border-left: {} {st_css} {c}; flex-shrink: 0;",
                            fmt_px(w)
                        ),
                    ))
                }
            }
        }
    }
}

/// Splits a `"; "`-joined CSS declaration list into individual declarations while ignoring
/// semicolons inside single- or double-quoted strings (e.g. `content: "a; b"`).
fn split_css_decls_quote_aware(decls: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = decls.as_bytes();
    let mut start = 0usize;
    let mut quote: u8 = 0;
    let mut escaped = false;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if escaped {
            escaped = false;
            i += 1;
            continue;
        }
        if quote != 0 {
            if b == b'\\' {
                escaped = true;
            } else if b == quote {
                quote = 0;
            }
            i += 1;
            continue;
        }
        if b == b'"' || b == b'\'' {
            quote = b;
            i += 1;
            continue;
        }
        if b == b';' {
            let seg = decls[start..i].trim();
            if !seg.is_empty() {
                out.push(seg);
            }
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            start = i;
            continue;
        }
        i += 1;
    }
    let tail = decls[start..].trim();
    if !tail.is_empty() {
        out.push(tail);
    }
    out
}

impl IssStyle {
    /// Emits exact standard CSS declarations matching Tailwind CSS v4 specifications.
    #[inline]
    pub fn to_inline_css(&self) -> String {
        self.as_style_ref().to_inline_css()
    }

    /// Emits exact CSS stylesheet rules for conditional variants scoped to `scope_selector`.
    #[inline]
    pub fn to_css_rules(&self, scope_selector: &str) -> Vec<String> {
        self.as_style_ref().to_css_rules(scope_selector)
    }

    /// Emits exact CSS stylesheet rules using the requested [`IssThemeMode`] for `dark:*` variants.
    #[inline]
    pub fn to_css_rules_with_theme_mode(
        &self,
        scope_selector: &str,
        theme_mode: IssThemeMode,
    ) -> Vec<String> {
        self.as_style_ref()
            .to_css_rules_with_theme_mode(scope_selector, theme_mode)
    }

    /// Returns inline CSS border rule applied between children for `divide-y` or `divide-x`.
    #[inline]
    pub fn divide_separator_css(&self, vertical_stack: bool) -> Option<(f32, String)> {
        self.as_style_ref().divide_separator_css(vertical_stack)
    }
}
