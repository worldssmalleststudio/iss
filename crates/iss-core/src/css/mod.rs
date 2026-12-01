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

impl<'a> StyleRef<'a> {
    /// Emits exact inline CSS declarations matching Tailwind CSS v4 utilities for 1:1 browser parity.
    pub fn to_inline_css(&self) -> String {
        let mut decls: Vec<String> = Vec::new();
        self.emit_layout_css(&mut decls);
        self.emit_visual_base_css(&mut decls);
        self.emit_typography_css(&mut decls);
        self.emit_effects_and_filters_css(&mut decls);
        self.emit_motion_and_interactivity_css(&mut decls);
        self.emit_theme_var_css(&mut decls);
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
        let vars = self.variants();
        let ext = self.extended_variants();
        let tb = self.theme_bindings();
        let has_cond_tb = tb
            .iter()
            .any(|b| b.key != crate::style::VariantKey::BASE || !b.chain.is_empty());
        if vars.is_empty() && ext.is_empty() && !has_cond_tb {
            return Vec::new();
        }
        let mut groups: Vec<(crate::style::VariantKey, crate::style::SelectorChain)> = Vec::new();
        for e in vars {
            if e.key == crate::style::VariantKey::BASE {
                continue;
            }
            let pair = (e.key, crate::style::SelectorChain::EMPTY);
            if !groups.contains(&pair) {
                groups.push(pair);
            }
        }
        for e in ext {
            let pair = (e.key, e.chain);
            if !groups.contains(&pair) {
                groups.push(pair);
            }
        }
        if has_cond_tb {
            for b in tb {
                if b.key == crate::style::VariantKey::BASE && b.chain.is_empty() {
                    continue;
                }
                let pair = (b.key, b.chain);
                if !groups.contains(&pair) {
                    groups.push(pair);
                }
            }
        }
        groups.sort_by_key(|(k, c)| crate::style::query_cascade_key(*k, c));
        let mut rules = Vec::with_capacity(groups.len());
        for (key, chain) in groups {
            let mut sub = IssStyle::EMPTY;
            if chain.is_empty() {
                for e in vars {
                    if e.key == key {
                        sub.apply_op_raw(e.op);
                    }
                }
            } else {
                for e in ext {
                    if e.key == key && e.chain == chain {
                        sub.apply_op_raw(e.op);
                    }
                }
            }
            if has_cond_tb {
                let mut added_tb = false;
                for &b in tb {
                    if b.key == key && b.chain == chain {
                        sub.variants.push_theme_binding(b.with_variant(
                            crate::style::VariantKey::BASE,
                            crate::style::SelectorChain::EMPTY,
                        ));
                        added_tb = true;
                    }
                }
                if added_tb {
                    sub.recompute_features();
                }
            }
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
                decls
                    .split("; ")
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
        let c = self.resolved_divide_color().to_css();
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
