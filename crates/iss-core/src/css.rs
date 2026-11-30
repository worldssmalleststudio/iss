//! Exact Tailwind CSS v4 inline CSS emitter for 1:1 HTML parity fixtures.

use crate::color::IssColor;
use crate::style::{
    AccentColor, AlignContent, AlignItems, AlignSelf, AnimationPreset, Appearance, AspectRatio,
    BgAttachment, BgClip, BgColorKeyword, BgCoord, BgImageKind, BgOrigin, BgRepeat, BgSize,
    BgSizeDim, BorderColorKeyword, BorderStyle, BoxDecorationBreak, BoxSizing, BreakEdge,
    BreakInside, CaretColor, Clear, ColdBackground, ColdEffects, ColorScheme, Columns,
    ContentValue, Cursor, DecorationColor, Display, DropShadowPreset, FieldSizing, FlexDirection,
    FlexWrap, Float, FontFamily, FontSmoothing, FontStretch, FontStyle, FontVariantNumeric,
    ForcedColorAdjust, GradientInterp, GridAutoFlow, GridLine, GridTemplate, GridTrack,
    GridTrackBound, Hyphens, InsetShadowPreset, Isolation, IssLength, IssOffset, IssStyle,
    JustifyContent, JustifyItems, JustifySelf, LetterSpacing, LineClamp, LineHeight,
    ListStyleImage, ListStylePosition, ListStyleType, ObjectFit, ObjectPosition, OutlineColor,
    OutlineStyle, Overflow, OverflowWrap, OverscrollBehavior, PointerEvents, Position,
    RadialExtent, RadialShape, Resize, ScrollBehavior, ScrollSnapAlign, ScrollSnapStop,
    ScrollSnapStrictness, ScrollSnapType, ScrollbarColorPart, ScrollbarGutter, ScrollbarWidth,
    ShadowColor, ShadowPreset, StepPosition, StyleRef, SvgPaint, TextAlign, TextColorKeyword,
    TextDecorationLine, TextDecorationStyle, TextDecorationThickness, TextOverflow,
    TextShadowPreset, TextTransform, TextUnderlineOffset, TextWrap, TransitionBehavior,
    TransitionProperty, TransitionTiming, UserSelect, VerticalAlign, Visibility, WhiteSpace,
    WillChange, WordBreak, ZIndex, DEFAULT_BORDER_COLOR,
};

fn fmt_num(v: f32) -> String {
    if (v - v.round()).abs() < 1e-4 {
        format!("{}", v.round() as i32)
    } else {
        let s = format!("{v:.4}");
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

fn fmt_px(v: f32) -> String {
    format!("{}px", fmt_num(v))
}

fn fmt_length_axis(len: IssLength, vertical: bool) -> String {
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

fn fmt_length(len: IssLength) -> String {
    fmt_length_axis(len, false)
}

fn fmt_grid_track_bound(b: GridTrackBound) -> String {
    match b {
        GridTrackBound::Auto => String::from("auto"),
        GridTrackBound::MinContent => String::from("min-content"),
        GridTrackBound::MaxContent => String::from("max-content"),
        GridTrackBound::Px(px) => fmt_px(px),
        GridTrackBound::Percent(p) => format!("{}%", fmt_num(p)),
        GridTrackBound::Fr(f) => format!("{}fr", fmt_num(f)),
    }
}

fn fmt_grid_track(t: GridTrack) -> String {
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

fn fmt_grid_template(tpl: GridTemplate) -> String {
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

fn fmt_grid_line(line: GridLine) -> String {
    match line {
        GridLine::Auto => String::from("auto"),
        GridLine::Line(n) => format!("{n}"),
        GridLine::Span(n) => format!("span {n}"),
    }
}

fn fmt_offset(off: IssOffset) -> String {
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

fn fmt_overflow(o: Overflow) -> &'static str {
    match o {
        Overflow::Visible => "visible",
        Overflow::Hidden => "hidden",
        Overflow::Clip => "clip",
        Overflow::Auto => "auto",
        Overflow::Scroll => "scroll",
    }
}

fn fmt_overscroll(o: OverscrollBehavior) -> &'static str {
    match o {
        OverscrollBehavior::Auto => "auto",
        OverscrollBehavior::Contain => "contain",
        OverscrollBehavior::None => "none",
    }
}

fn fmt_break_edge(b: BreakEdge) -> &'static str {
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

fn fmt_break_inside(b: BreakInside) -> &'static str {
    match b {
        BreakInside::Auto => "auto",
        BreakInside::Avoid => "avoid",
        BreakInside::AvoidPage => "avoid-page",
        BreakInside::AvoidColumn => "avoid-column",
    }
}

fn fmt_bg_coord(c: BgCoord) -> String {
    match c {
        BgCoord::Percent(p) => format!("{}%", fmt_num(p)),
        BgCoord::Px(px) => fmt_px(px),
    }
}

fn fmt_bg_size_dim(d: BgSizeDim) -> String {
    match d {
        BgSizeDim::Auto => String::from("auto"),
        BgSizeDim::Percent(p) => format!("{}%", fmt_num(p)),
        BgSizeDim::Px(px) => fmt_px(px),
    }
}

fn fmt_border_style(s: BorderStyle) -> &'static str {
    match s {
        BorderStyle::Solid => "solid",
        BorderStyle::Dashed => "dashed",
        BorderStyle::Dotted => "dotted",
        BorderStyle::Double => "double",
        BorderStyle::Hidden => "hidden",
        BorderStyle::None => "none",
    }
}

fn fmt_bg_kw(kw: BgColorKeyword) -> &'static str {
    match kw {
        BgColorKeyword::Inherit => "inherit",
        BgColorKeyword::Current => "currentColor",
    }
}

fn fmt_gradient_stops(b: &ColdBackground) -> String {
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

fn fmt_background_image(b: &ColdBackground, custom_image: Option<&str>) -> Option<String> {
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

fn fmt_shadow_color_css(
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

fn fmt_mask_stop_color_css(c: IssColor) -> String {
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

fn fmt_mask_stops_css(e: &ColdEffects, layer: usize) -> String {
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

fn fmt_mask_image_layers(e: &ColdEffects, custom: Option<&str>) -> Option<(String, bool)> {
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
    /// Emits exact standard CSS declarations matching Tailwind CSS v4 specifications.
    pub fn to_inline_css(&self) -> String {
        let mut decls: Vec<String> = Vec::new();

        // Emit `not-sr-only` reset declarations first so explicit spacing/sizing/position
        // utilities on the same element are preserved identically to Iced.
        if self.is_not_sr_only() {
            decls.push(String::from("position: static"));
            decls.push(String::from("width: auto"));
            decls.push(String::from("height: auto"));
            decls.push(String::from("padding: 0"));
            decls.push(String::from("margin: 0"));
            decls.push(String::from("overflow: visible"));
            decls.push(String::from("clip-path: none"));
            decls.push(String::from("white-space: normal"));
        }

        // Box Sizing, Visibility, Float, Clear, Isolation, Object Fit & Object Position
        if let Some(bs) = self.box_sizing() {
            decls.push(match bs {
                BoxSizing::Border => String::from("box-sizing: border-box"),
                BoxSizing::Content => String::from("box-sizing: content-box"),
            });
        }
        if let Some(vis) = self.visibility() {
            decls.push(match vis {
                Visibility::Visible => String::from("visibility: visible"),
                Visibility::Hidden => String::from("visibility: hidden"),
                Visibility::Collapse => String::from("visibility: collapse"),
            });
        }
        if let Some(fl) = self.float() {
            decls.push(match fl {
                Float::None => String::from("float: none"),
                Float::Left => String::from("float: left"),
                Float::Right => String::from("float: right"),
                Float::Start => String::from("float: inline-start"),
                Float::End => String::from("float: inline-end"),
            });
        }
        if let Some(cl) = self.clear() {
            decls.push(match cl {
                Clear::None => String::from("clear: none"),
                Clear::Left => String::from("clear: left"),
                Clear::Right => String::from("clear: right"),
                Clear::Both => String::from("clear: both"),
                Clear::Start => String::from("clear: inline-start"),
                Clear::End => String::from("clear: inline-end"),
            });
        }
        if let Some(iso) = self.isolation() {
            decls.push(match iso {
                Isolation::Auto => String::from("isolation: auto"),
                Isolation::Isolate => String::from("isolation: isolate"),
            });
        }
        if let Some(of) = self.object_fit() {
            decls.push(match of {
                ObjectFit::Contain => String::from("object-fit: contain"),
                ObjectFit::Cover => String::from("object-fit: cover"),
                ObjectFit::Fill => String::from("object-fit: fill"),
                ObjectFit::None => String::from("object-fit: none"),
                ObjectFit::ScaleDown => String::from("object-fit: scale-down"),
            });
        }
        if let Some(op) = self.object_position() {
            decls.push(match op {
                ObjectPosition::Center => String::from("object-position: center"),
                ObjectPosition::Top => String::from("object-position: top"),
                ObjectPosition::Bottom => String::from("object-position: bottom"),
                ObjectPosition::Left => String::from("object-position: left"),
                ObjectPosition::Right => String::from("object-position: right"),
                ObjectPosition::TopLeft => String::from("object-position: left top"),
                ObjectPosition::TopRight => String::from("object-position: right top"),
                ObjectPosition::BottomLeft => String::from("object-position: left bottom"),
                ObjectPosition::BottomRight => String::from("object-position: right bottom"),
            });
        }

        // Positioning & Stacking
        if let Some(pos) = self.position() {
            decls.push(match pos {
                Position::Static => String::from("position: static"),
                Position::Relative => String::from("position: relative"),
                Position::Absolute => String::from("position: absolute"),
                Position::Fixed => String::from("position: fixed"),
                Position::Sticky => String::from("position: sticky"),
            });
        }
        if let Some(t) = self.pos_top() {
            decls.push(format!("top: {}", fmt_offset(t)));
        }
        if let Some(r) = self.pos_right() {
            decls.push(format!("right: {}", fmt_offset(r)));
        }
        if let Some(b) = self.pos_bottom() {
            decls.push(format!("bottom: {}", fmt_offset(b)));
        }
        if let Some(l) = self.pos_left() {
            decls.push(format!("left: {}", fmt_offset(l)));
        }
        if let Some(z) = self.z_index() {
            match z {
                ZIndex::Auto => decls.push(String::from("z-index: auto")),
                ZIndex::Value(v) => decls.push(format!("z-index: {v}")),
            }
        }

        // Display: explicit display utility, Grid, or Flexbox
        if let Some(disp) = self.display() {
            decls.push(match disp {
                Display::Block => String::from("display: block"),
                Display::InlineBlock => String::from("display: inline-block"),
                Display::Inline => String::from("display: inline"),
                Display::Flex => String::from("display: flex"),
                Display::InlineFlex => String::from("display: inline-flex"),
                Display::Grid => String::from("display: grid"),
                Display::InlineGrid => String::from("display: inline-grid"),
                Display::Contents => String::from("display: contents"),
                Display::None => String::from("display: none"),
            });
            if disp != Display::None {
                if let Some(cols) = self.grid_template_columns() {
                    decls.push(format!("grid-template-columns: {}", fmt_grid_template(cols)));
                }
                if let Some(rows) = self.grid_template_rows() {
                    decls.push(format!("grid-template-rows: {}", fmt_grid_template(rows)));
                }
            }
        } else if self.display_grid()
            || self.grid_template_columns().is_some()
            || self.grid_template_rows().is_some()
        {
            decls.push(String::from("display: grid"));
            if let Some(cols) = self.grid_template_columns() {
                decls.push(format!("grid-template-columns: {}", fmt_grid_template(cols)));
            }
            if let Some(rows) = self.grid_template_rows() {
                decls.push(format!("grid-template-rows: {}", fmt_grid_template(rows)));
            }
        } else if self.display_flex()
            || self.flex_direction().is_some()
            || self.flex_wrap().is_some()
        {
            decls.push(String::from("display: flex"));
        }

        if let Some(dir) = self.flex_direction() {
            decls.push(match dir {
                FlexDirection::Row => String::from("flex-direction: row"),
                FlexDirection::RowReverse => String::from("flex-direction: row-reverse"),
                FlexDirection::Col => String::from("flex-direction: column"),
                FlexDirection::ColReverse => String::from("flex-direction: column-reverse"),
            });
        }
        if let Some(wrap) = self.flex_wrap() {
            decls.push(match wrap {
                FlexWrap::Nowrap => String::from("flex-wrap: nowrap"),
                FlexWrap::Wrap => String::from("flex-wrap: wrap"),
                FlexWrap::WrapReverse => String::from("flex-wrap: wrap-reverse"),
            });
        }
        if let Some(grow) = self.flex_grow() {
            decls.push(format!("flex-grow: {}", fmt_num(grow)));
        }
        if let Some(shrink) = self.flex_shrink() {
            decls.push(format!("flex-shrink: {}", fmt_num(shrink)));
        }
        if let Some(basis) = self.flex_basis() {
            decls.push(format!("flex-basis: {}", fmt_length(basis)));
        }
        if let Some(order) = self.order() {
            decls.push(format!("order: {order}"));
        }

        // Grid item placement & auto-flow/auto-tracks
        match (self.grid_col_start(), self.grid_col_end()) {
            (Some(s), Some(e)) => {
                if s == GridLine::Auto && e == GridLine::Auto {
                    decls.push(String::from("grid-column: auto"));
                } else {
                    decls.push(format!(
                        "grid-column: {} / {}",
                        fmt_grid_line(s),
                        fmt_grid_line(e)
                    ));
                }
            }
            (Some(s), None) => decls.push(format!("grid-column-start: {}", fmt_grid_line(s))),
            (None, Some(e)) => decls.push(format!("grid-column-end: {}", fmt_grid_line(e))),
            (None, None) => {}
        }
        match (self.grid_row_start(), self.grid_row_end()) {
            (Some(s), Some(e)) => {
                if s == GridLine::Auto && e == GridLine::Auto {
                    decls.push(String::from("grid-row: auto"));
                } else {
                    decls.push(format!(
                        "grid-row: {} / {}",
                        fmt_grid_line(s),
                        fmt_grid_line(e)
                    ));
                }
            }
            (Some(s), None) => decls.push(format!("grid-row-start: {}", fmt_grid_line(s))),
            (None, Some(e)) => decls.push(format!("grid-row-end: {}", fmt_grid_line(e))),
            (None, None) => {}
        }
        if let Some(flow) = self.grid_auto_flow() {
            decls.push(match flow {
                GridAutoFlow::Row => String::from("grid-auto-flow: row"),
                GridAutoFlow::Col => String::from("grid-auto-flow: column"),
                GridAutoFlow::Dense => String::from("grid-auto-flow: dense"),
                GridAutoFlow::RowDense => String::from("grid-auto-flow: row dense"),
                GridAutoFlow::ColDense => String::from("grid-auto-flow: column dense"),
            });
        }
        if let Some(ac) = self.grid_auto_columns() {
            decls.push(format!("grid-auto-columns: {}", fmt_grid_track(ac)));
        }
        if let Some(ar) = self.grid_auto_rows() {
            decls.push(format!("grid-auto-rows: {}", fmt_grid_track(ar)));
        }

        // 2D Alignment
        if let Some(justify) = self.justify_content() {
            decls.push(match justify {
                JustifyContent::Normal => String::from("justify-content: normal"),
                JustifyContent::Start => String::from("justify-content: flex-start"),
                JustifyContent::End => String::from("justify-content: flex-end"),
                JustifyContent::Center => String::from("justify-content: center"),
                JustifyContent::Between => String::from("justify-content: space-between"),
                JustifyContent::Around => String::from("justify-content: space-around"),
                JustifyContent::Evenly => String::from("justify-content: space-evenly"),
                JustifyContent::Stretch => String::from("justify-content: stretch"),
            });
        }
        if let Some(ji) = self.justify_items() {
            decls.push(match ji {
                JustifyItems::Start => String::from("justify-items: start"),
                JustifyItems::End => String::from("justify-items: end"),
                JustifyItems::Center => String::from("justify-items: center"),
                JustifyItems::Stretch => String::from("justify-items: stretch"),
                JustifyItems::Normal => String::from("justify-items: normal"),
            });
        }
        if let Some(js) = self.justify_self() {
            decls.push(match js {
                JustifySelf::Auto => String::from("justify-self: auto"),
                JustifySelf::Start => String::from("justify-self: start"),
                JustifySelf::End => String::from("justify-self: end"),
                JustifySelf::Center => String::from("justify-self: center"),
                JustifySelf::Stretch => String::from("justify-self: stretch"),
            });
        }
        if let Some(ac) = self.align_content() {
            decls.push(match ac {
                AlignContent::Normal => String::from("align-content: normal"),
                AlignContent::Center => String::from("align-content: center"),
                AlignContent::Start => String::from("align-content: flex-start"),
                AlignContent::End => String::from("align-content: flex-end"),
                AlignContent::Between => String::from("align-content: space-between"),
                AlignContent::Around => String::from("align-content: space-around"),
                AlignContent::Evenly => String::from("align-content: space-evenly"),
                AlignContent::Stretch => String::from("align-content: stretch"),
                AlignContent::Baseline => String::from("align-content: baseline"),
            });
        }
        if let Some(align) = self.align_items() {
            decls.push(match align {
                AlignItems::Start => String::from("align-items: flex-start"),
                AlignItems::End => String::from("align-items: flex-end"),
                AlignItems::Center => String::from("align-items: center"),
                AlignItems::Baseline => String::from("align-items: baseline"),
                AlignItems::Stretch => String::from("align-items: stretch"),
            });
        }
        if let Some(aself) = self.align_self() {
            decls.push(match aself {
                AlignSelf::Auto => String::from("align-self: auto"),
                AlignSelf::Start => String::from("align-self: flex-start"),
                AlignSelf::End => String::from("align-self: flex-end"),
                AlignSelf::Center => String::from("align-self: center"),
                AlignSelf::Stretch => String::from("align-self: stretch"),
                AlignSelf::Baseline => String::from("align-self: baseline"),
            });
        }

        // Spacing: Padding
        if self.has_padding() {
            let [t, r, b, l] = self.resolved_padding();
            if t == r && r == b && b == l {
                decls.push(format!("padding: {}", fmt_px(t)));
            } else if t == b && l == r {
                decls.push(format!("padding: {} {}", fmt_px(t), fmt_px(r)));
            } else {
                decls.push(format!(
                    "padding: {} {} {} {}",
                    fmt_px(t),
                    fmt_px(r),
                    fmt_px(b),
                    fmt_px(l)
                ));
            }
        }

        // Spacing: Margin
        let auto_mask = self.margin_auto_mask();
        if auto_mask != 0 {
            if (auto_mask & 1) != 0 {
                decls.push(String::from("margin-top: auto"));
            } else if let Some(t) = self.margin_top() {
                decls.push(format!("margin-top: {}", fmt_px(t)));
            }
            if (auto_mask & 4) != 0 {
                decls.push(String::from("margin-bottom: auto"));
            } else if let Some(b) = self.margin_bottom() {
                decls.push(format!("margin-bottom: {}", fmt_px(b)));
            }
            if (auto_mask & 8) != 0 {
                decls.push(String::from("margin-left: auto"));
            } else if let Some(l) = self.margin_left() {
                decls.push(format!("margin-left: {}", fmt_px(l)));
            }
            if (auto_mask & 2) != 0 {
                decls.push(String::from("margin-right: auto"));
            } else if let Some(r) = self.margin_right() {
                decls.push(format!("margin-right: {}", fmt_px(r)));
            }
        } else if self.has_margin() {
            let [t, r, b, l] = self.resolved_margin();
            if t == r && r == b && b == l {
                decls.push(format!("margin: {}", fmt_px(t)));
            } else if t == b && l == r {
                decls.push(format!("margin: {} {}", fmt_px(t), fmt_px(r)));
            } else {
                decls.push(format!(
                    "margin: {} {} {} {}",
                    fmt_px(t),
                    fmt_px(r),
                    fmt_px(b),
                    fmt_px(l)
                ));
            }
        }

        // Spacing: Gap
        match (self.gap_x(), self.gap_y()) {
            (Some(gx), Some(gy)) if (gx - gy).abs() < 1e-4 => {
                decls.push(format!("gap: {}", fmt_px(gx)));
            }
            (gx, gy) => {
                if let Some(x) = gx {
                    decls.push(format!("column-gap: {}", fmt_px(x)));
                }
                if let Some(y) = gy {
                    decls.push(format!("row-gap: {}", fmt_px(y)));
                }
            }
        }

        // Sizing (physical + logical)
        if let Some(w) = self.width() {
            decls.push(format!("width: {}", fmt_length_axis(w, false)));
        }
        if let Some(h) = self.height() {
            decls.push(format!("height: {}", fmt_length_axis(h, true)));
        }
        if let Some(min_w) = self.min_width() {
            decls.push(format!("min-width: {}", fmt_length_axis(min_w, false)));
        }
        if let Some(max_w) = self.max_width() {
            decls.push(format!(
                "max-width: {}",
                if matches!(max_w, IssLength::Auto) {
                    String::from("none")
                } else {
                    fmt_length_axis(max_w, false)
                }
            ));
        }
        if let Some(min_h) = self.min_height() {
            decls.push(format!("min-height: {}", fmt_length_axis(min_h, true)));
        }
        if let Some(max_h) = self.max_height() {
            decls.push(format!(
                "max-height: {}",
                if matches!(max_h, IssLength::Auto) {
                    String::from("none")
                } else {
                    fmt_length_axis(max_h, true)
                }
            ));
        }
        if let Some(is) = self.inline_size() {
            decls.push(format!("inline-size: {}", fmt_length_axis(is, false)));
        }
        if let Some(min_is) = self.min_inline_size() {
            decls.push(format!("min-inline-size: {}", fmt_length_axis(min_is, false)));
        }
        if let Some(max_is) = self.max_inline_size() {
            decls.push(format!(
                "max-inline-size: {}",
                if matches!(max_is, IssLength::Auto) {
                    String::from("none")
                } else {
                    fmt_length_axis(max_is, false)
                }
            ));
        }
        if let Some(bs) = self.block_size() {
            decls.push(format!("block-size: {}", fmt_length_axis(bs, true)));
        }
        if let Some(min_bs) = self.min_block_size() {
            decls.push(format!("min-block-size: {}", fmt_length_axis(min_bs, true)));
        }
        if let Some(max_bs) = self.max_block_size() {
            decls.push(format!(
                "max-block-size: {}",
                if matches!(max_bs, IssLength::Auto) {
                    String::from("none")
                } else {
                    fmt_length_axis(max_bs, true)
                }
            ));
        }

        // Aspect Ratio
        if let Some(ar) = self.aspect_ratio() {
            match ar {
                AspectRatio::Auto => decls.push(String::from("aspect-ratio: auto")),
                AspectRatio::Ratio(w, h) => {
                    decls.push(format!("aspect-ratio: {} / {}", fmt_num(w), fmt_num(h)));
                }
            }
        }

        // Multi-Column Layout & Column/Page Breaks
        if let Some(cols) = self.columns() {
            match cols {
                Columns::Auto => decls.push(String::from("columns: auto")),
                Columns::Count(n) => decls.push(format!("columns: {n}")),
                Columns::Width(px) => decls.push(format!("columns: {}", fmt_px(px))),
            }
        }
        if let Some(bb) = self.break_before() {
            decls.push(format!("break-before: {}", fmt_break_edge(bb)));
        }
        if let Some(ba) = self.break_after() {
            decls.push(format!("break-after: {}", fmt_break_edge(ba)));
        }
        if let Some(bi) = self.break_inside() {
            decls.push(format!("break-inside: {}", fmt_break_inside(bi)));
        }

        // Box Decoration Break
        if let Some(bdb) = self.box_decoration_break() {
            match bdb {
                BoxDecorationBreak::Clone => {
                    decls.push(String::from("-webkit-box-decoration-break: clone"));
                    decls.push(String::from("box-decoration-break: clone"));
                }
                BoxDecorationBreak::Slice => {
                    decls.push(String::from("-webkit-box-decoration-break: slice"));
                    decls.push(String::from("box-decoration-break: slice"));
                }
            }
        }

        // Overflow
        match (self.overflow_x(), self.overflow_y()) {
            (Some(ox), Some(oy)) if ox == oy => {
                decls.push(format!("overflow: {}", fmt_overflow(ox)));
            }
            (ox, oy) => {
                if let Some(x) = ox {
                    decls.push(format!("overflow-x: {}", fmt_overflow(x)));
                }
                if let Some(y) = oy {
                    decls.push(format!("overflow-y: {}", fmt_overflow(y)));
                }
            }
        }

        // Overscroll Behavior
        match (self.overscroll_x(), self.overscroll_y()) {
            (Some(ox), Some(oy)) if ox == oy => {
                decls.push(format!("overscroll-behavior: {}", fmt_overscroll(ox)));
            }
            (ox, oy) => {
                if let Some(x) = ox {
                    decls.push(format!("overscroll-behavior-x: {}", fmt_overscroll(x)));
                }
                if let Some(y) = oy {
                    decls.push(format!("overscroll-behavior-y: {}", fmt_overscroll(y)));
                }
            }
        }

        // Background & Opacity
        if let Some(bg) = self.bg() {
            decls.push(format!("background-color: {}", bg.to_css()));
        } else if let Some(kw) = self.bg_color_keyword() {
            decls.push(match kw {
                BgColorKeyword::Inherit => String::from("background-color: inherit"),
                BgColorKeyword::Current => String::from("background-color: currentColor"),
            });
        }
        if let Some(cb) = self.cold_bg() {
            if let Some(img) = fmt_background_image(cb, self.bg_arbitrary_image()) {
                decls.push(format!("background-image: {img}"));
            }
            if let Some(att) = cb.attachment {
                decls.push(match att {
                    BgAttachment::Fixed => String::from("background-attachment: fixed"),
                    BgAttachment::Local => String::from("background-attachment: local"),
                    BgAttachment::Scroll => String::from("background-attachment: scroll"),
                });
            }
            if let Some(clip) = cb.clip {
                match clip {
                    BgClip::Border => decls.push(String::from("background-clip: border-box")),
                    BgClip::Padding => decls.push(String::from("background-clip: padding-box")),
                    BgClip::Content => decls.push(String::from("background-clip: content-box")),
                    BgClip::Text => {
                        decls.push(String::from("-webkit-background-clip: text"));
                        decls.push(String::from("background-clip: text"));
                    }
                }
            }
            if let Some(orig) = cb.origin {
                decls.push(match orig {
                    BgOrigin::Border => String::from("background-origin: border-box"),
                    BgOrigin::Padding => String::from("background-origin: padding-box"),
                    BgOrigin::Content => String::from("background-origin: content-box"),
                });
            }
            let pos_x = cb.position_x();
            let pos_y = cb.position_y();
            if pos_x.is_some() || pos_y.is_some() {
                let px = pos_x.unwrap_or(BgCoord::Percent(50.0));
                let py = pos_y.unwrap_or(BgCoord::Percent(50.0));
                decls.push(format!(
                    "background-position: {} {}",
                    fmt_bg_coord(px),
                    fmt_bg_coord(py)
                ));
            }
            if let Some(rep) = cb.repeat {
                decls.push(match rep {
                    BgRepeat::Repeat => String::from("background-repeat: repeat"),
                    BgRepeat::NoRepeat => String::from("background-repeat: no-repeat"),
                    BgRepeat::RepeatX => String::from("background-repeat: repeat-x"),
                    BgRepeat::RepeatY => String::from("background-repeat: repeat-y"),
                    BgRepeat::Space => String::from("background-repeat: space"),
                    BgRepeat::Round => String::from("background-repeat: round"),
                });
            }
            if let Some(sz) = cb.size() {
                match sz {
                    BgSize::Auto => decls.push(String::from("background-size: auto")),
                    BgSize::Cover => decls.push(String::from("background-size: cover")),
                    BgSize::Contain => decls.push(String::from("background-size: contain")),
                    BgSize::Custom(w, h) => decls.push(format!(
                        "background-size: {} {}",
                        fmt_bg_size_dim(w),
                        fmt_bg_size_dim(h)
                    )),
                }
            }
        }
        if let Some(op) = self.opacity() {
            decls.push(format!("opacity: {}", fmt_num(op)));
        }

        // Borders (uniform or per-side widths, styles, and per-side colors/keywords)
        let side_colors = self.border_side_colors();
        let side_kws = self.border_side_color_keywords();
        let has_side_colors =
            side_colors.iter().any(Option::is_some) || side_kws.iter().any(Option::is_some);
        let fmt_side_color = |idx: usize, fallback: Option<&str>| -> Option<String> {
            if let Some(c) = side_colors[idx] {
                Some(c.to_css())
            } else if let Some(kw) = side_kws[idx] {
                Some(String::from(match kw {
                    BorderColorKeyword::Inherit => "inherit",
                    BorderColorKeyword::Current => "currentColor",
                }))
            } else {
                fallback.map(str::to_owned)
            }
        };
        if self.has_any_border_width_set() {
            let [bt, br, bb, bl] = self.resolved_border_widths();
            if let Some(bw) = self.uniform_border_width() {
                decls.push(format!("border-width: {}", fmt_px(bw)));
            } else {
                decls.push(format!("border-top-width: {}", fmt_px(bt)));
                decls.push(format!("border-right-width: {}", fmt_px(br)));
                decls.push(format!("border-bottom-width: {}", fmt_px(bb)));
                decls.push(format!("border-left-width: {}", fmt_px(bl)));
            }
            let bs = self.border_style().unwrap_or(BorderStyle::Solid);
            decls.push(format!("border-style: {}", fmt_border_style(bs)));
            if has_side_colors {
                let fallback_css = if let Some(kw) = self.border_color_keyword() {
                    String::from(match kw {
                        BorderColorKeyword::Inherit => "inherit",
                        BorderColorKeyword::Current => "currentColor",
                    })
                } else {
                    self.border_color().unwrap_or(DEFAULT_BORDER_COLOR).to_css()
                };
                decls.push(format!(
                    "border-top-color: {}",
                    fmt_side_color(0, Some(&fallback_css)).unwrap()
                ));
                decls.push(format!(
                    "border-right-color: {}",
                    fmt_side_color(1, Some(&fallback_css)).unwrap()
                ));
                decls.push(format!(
                    "border-bottom-color: {}",
                    fmt_side_color(2, Some(&fallback_css)).unwrap()
                ));
                decls.push(format!(
                    "border-left-color: {}",
                    fmt_side_color(3, Some(&fallback_css)).unwrap()
                ));
            } else if let Some(kw) = self.border_color_keyword() {
                decls.push(match kw {
                    BorderColorKeyword::Inherit => String::from("border-color: inherit"),
                    BorderColorKeyword::Current => String::from("border-color: currentColor"),
                });
            } else {
                let bc = self.border_color().unwrap_or(DEFAULT_BORDER_COLOR);
                decls.push(format!("border-color: {}", bc.to_css()));
            }
        } else {
            if let Some(bs) = self.border_style() {
                decls.push(format!("border-style: {}", fmt_border_style(bs)));
            }
            if has_side_colors {
                if let Some(c) = fmt_side_color(0, None) { decls.push(format!("border-top-color: {c}")); }
                if let Some(c) = fmt_side_color(1, None) { decls.push(format!("border-right-color: {c}")); }
                if let Some(c) = fmt_side_color(2, None) { decls.push(format!("border-bottom-color: {c}")); }
                if let Some(c) = fmt_side_color(3, None) { decls.push(format!("border-left-color: {c}")); }
            } else if let Some(bc) = self.border_color() {
                decls.push(format!("border-color: {}", bc.to_css()));
            } else if let Some(kw) = self.border_color_keyword() {
                decls.push(match kw {
                    BorderColorKeyword::Inherit => String::from("border-color: inherit"),
                    BorderColorKeyword::Current => String::from("border-color: currentColor"),
                });
            }
        }

        // Outlines (#102..#105)
        // Per Tailwind CSS v4 docs (`tailwindcss.com/docs/outline-style`):
        // - `outline-none` -> `outline-style: none`
        // - `outline-hidden` -> `outline-style: none` (plus `@media (forced-colors: active)` fallback)
        if let Some(bo) = self.cold_border() {
            match bo.outline_style {
                Some(OutlineStyle::Hidden | OutlineStyle::None) => {
                    decls.push(String::from("outline-style: none"));
                    if let Some(ow) = bo.outline_width.get() {
                        decls.push(format!("outline-width: {}", fmt_px(ow)));
                    }
                    if let Some(off) = bo.outline_offset.get() {
                        decls.push(format!("outline-offset: {}", fmt_px(off)));
                    }
                }
                other => {
                    let eff_style = other.or_else(|| bo.outline_width.is_some().then_some(OutlineStyle::Solid));
                    if let Some(os) = eff_style {
                        decls.push(match os {
                            OutlineStyle::Solid => String::from("outline-style: solid"),
                            OutlineStyle::Dashed => String::from("outline-style: dashed"),
                            OutlineStyle::Dotted => String::from("outline-style: dotted"),
                            OutlineStyle::Double => String::from("outline-style: double"),
                            OutlineStyle::None => String::from("outline-style: none"),
                            OutlineStyle::Hidden => String::from("outline-style: solid"),
                        });
                    }
                    if let Some(ow) = bo.outline_width.get() {
                        decls.push(format!("outline-width: {}", fmt_px(ow)));
                    }
                    if let Some(oc) = bo.outline_color {
                        decls.push(match oc {
                            OutlineColor::Color(c) => format!("outline-color: {}", c.to_css()),
                            OutlineColor::Inherit => String::from("outline-color: inherit"),
                            OutlineColor::Current => String::from("outline-color: currentColor"),
                        });
                    }
                    if let Some(off) = bo.outline_offset.get() {
                        decls.push(format!("outline-offset: {}", fmt_px(off)));
                    }
                }
            }
        }

        // Per-Corner Border Radius
        if let Some([tl, tr, br, bl]) = self.border_radius() {
            if (tl - tr).abs() < 1e-4 && (tr - br).abs() < 1e-4 && (br - bl).abs() < 1e-4 {
                decls.push(format!("border-radius: {}", fmt_px(tl)));
            } else {
                decls.push(format!("border-top-left-radius: {}", fmt_px(tl)));
                decls.push(format!("border-top-right-radius: {}", fmt_px(tr)));
                decls.push(format!("border-bottom-right-radius: {}", fmt_px(br)));
                decls.push(format!("border-bottom-left-radius: {}", fmt_px(bl)));
            }
        }

        // Typography
        if let Some(sz) = self.font_size() {
            decls.push(format!("font-size: {}", fmt_px(sz)));
        }
        if let Some(lh) = self.resolved_line_height() {
            match lh {
                LineHeight::Relative(r) => decls.push(format!("line-height: {}", fmt_num(r))),
                LineHeight::Absolute(px) => decls.push(format!("line-height: {}", fmt_px(px))),
            }
        }
        if let Some(fw) = self.font_weight() {
            decls.push(format!("font-weight: {}", fw.numeric()));
        }
        if let Some(custom_ff) = self.font_family_custom() {
            if custom_ff.contains(' ') && !custom_ff.contains(',') && !custom_ff.starts_with('\'') && !custom_ff.starts_with('"') {
                decls.push(format!("font-family: '{custom_ff}'"));
            } else {
                decls.push(format!("font-family: {custom_ff}"));
            }
        } else if let Some(ff) = self.font_family() {
            decls.push(match ff {
                FontFamily::Sans => String::from("font-family: 'Inter', sans-serif"),
                FontFamily::Serif => String::from("font-family: 'Liberation Serif', Georgia, serif"),
                FontFamily::Mono => String::from("font-family: 'Liberation Mono', monospace"),
            });
        }
        if let Some(fs) = self.font_style() {
            decls.push(match fs {
                FontStyle::Normal => String::from("font-style: normal"),
                FontStyle::Italic => String::from("font-style: italic"),
            });
        }
        if let Some(sm) = self.font_smoothing() {
            match sm {
                FontSmoothing::Antialiased => {
                    decls.push(String::from("-webkit-font-smoothing: antialiased"));
                    decls.push(String::from("-moz-osx-font-smoothing: grayscale"));
                }
                FontSmoothing::Subpixel => {
                    decls.push(String::from("-webkit-font-smoothing: auto"));
                    decls.push(String::from("-moz-osx-font-smoothing: auto"));
                }
            }
        }
        if let Some(st) = self.font_stretch() {
            decls.push(match st {
                FontStretch::UltraCondensed => String::from("font-stretch: ultra-condensed"),
                FontStretch::ExtraCondensed => String::from("font-stretch: extra-condensed"),
                FontStretch::Condensed => String::from("font-stretch: condensed"),
                FontStretch::SemiCondensed => String::from("font-stretch: semi-condensed"),
                FontStretch::Normal => String::from("font-stretch: normal"),
                FontStretch::SemiExpanded => String::from("font-stretch: semi-expanded"),
                FontStretch::Expanded => String::from("font-stretch: expanded"),
                FontStretch::ExtraExpanded => String::from("font-stretch: extra-expanded"),
                FontStretch::UltraExpanded => String::from("font-stretch: ultra-expanded"),
                FontStretch::Percent(p) => format!("font-stretch: {p}%"),
            });
        }
        let fvn = self.font_variant_numeric();
        if !fvn.is_empty() {
            if fvn.contains(FontVariantNumeric::NORMAL) {
                decls.push(String::from("font-variant-numeric: normal"));
            } else {
                let mut parts: Vec<&'static str> = Vec::new();
                if fvn.contains(FontVariantNumeric::ORDINAL) { parts.push("ordinal"); }
                if fvn.contains(FontVariantNumeric::SLASHED_ZERO) { parts.push("slashed-zero"); }
                if fvn.contains(FontVariantNumeric::LINING_NUMS) { parts.push("lining-nums"); }
                if fvn.contains(FontVariantNumeric::OLDSTYLE_NUMS) { parts.push("oldstyle-nums"); }
                if fvn.contains(FontVariantNumeric::PROPORTIONAL_NUMS) { parts.push("proportional-nums"); }
                if fvn.contains(FontVariantNumeric::TABULAR_NUMS) { parts.push("tabular-nums"); }
                if fvn.contains(FontVariantNumeric::DIAGONAL_FRACTIONS) { parts.push("diagonal-fractions"); }
                if fvn.contains(FontVariantNumeric::STACKED_FRACTIONS) { parts.push("stacked-fractions"); }
                if !parts.is_empty() {
                    decls.push(format!("font-variant-numeric: {}", parts.join(" ")));
                }
            }
        }
        if let Some(ffs) = self.font_feature_settings() {
            decls.push(format!("font-feature-settings: {ffs}"));
        }
        if let Some(ls) = self.letter_spacing() {
            match ls {
                LetterSpacing::Em(e) => decls.push(format!("letter-spacing: {}em", fmt_num(e))),
                LetterSpacing::Px(px) => decls.push(format!("letter-spacing: {}", fmt_px(px))),
            }
        }
        if let Some(lc) = self.line_clamp() {
            match lc {
                LineClamp::None => {
                    decls.push(String::from("overflow: visible"));
                    decls.push(String::from("display: block"));
                    decls.push(String::from("-webkit-box-orient: horizontal"));
                    decls.push(String::from("-webkit-line-clamp: none"));
                }
                LineClamp::Lines(n) => {
                    decls.push(String::from("overflow: hidden"));
                    decls.push(String::from("display: -webkit-box"));
                    decls.push(String::from("-webkit-box-orient: vertical"));
                    decls.push(format!("-webkit-line-clamp: {n}"));
                }
            }
        }
        if let Some(lst) = self.list_style_type() {
            match lst {
                ListStyleType::None => decls.push(String::from("list-style-type: none")),
                ListStyleType::Disc => decls.push(String::from("list-style-type: disc")),
                ListStyleType::Decimal => decls.push(String::from("list-style-type: decimal")),
                ListStyleType::Custom => {
                    if let Some(custom) = self.list_style_type_custom() {
                        decls.push(format!("list-style-type: {custom}"));
                    }
                }
            }
        }
        if let Some(lsp) = self.list_style_position() {
            decls.push(match lsp {
                ListStylePosition::Inside => String::from("list-style-position: inside"),
                ListStylePosition::Outside => String::from("list-style-position: outside"),
            });
        }
        if let Some(lsi) = self.list_style_image() {
            match lsi {
                ListStyleImage::None => decls.push(String::from("list-style-image: none")),
                ListStyleImage::Custom => {
                    if let Some(custom) = self.list_style_image_custom() {
                        decls.push(format!("list-style-image: {custom}"));
                    }
                }
            }
        }
        if let Some(tc) = self.text_color() {
            decls.push(format!("color: {}", tc.to_css()));
        } else if let Some(kw) = self.text_color_keyword() {
            decls.push(match kw {
                TextColorKeyword::Inherit => String::from("color: inherit"),
                TextColorKeyword::Current => String::from("color: currentColor"),
            });
        }
        if let Some(ta) = self.text_align() {
            decls.push(match ta {
                TextAlign::Left => String::from("text-align: left"),
                TextAlign::Center => String::from("text-align: center"),
                TextAlign::Right => String::from("text-align: right"),
                TextAlign::Justify => String::from("text-align: justify"),
                TextAlign::Start => String::from("text-align: start"),
                TextAlign::End => String::from("text-align: end"),
            });
        }
        let dline = self.decoration_line();
        if !dline.is_empty() {
            if dline.contains(TextDecorationLine::NONE) {
                decls.push(String::from("text-decoration-line: none"));
            } else {
                let mut parts: Vec<&'static str> = Vec::new();
                if dline.contains(TextDecorationLine::UNDERLINE) { parts.push("underline"); }
                if dline.contains(TextDecorationLine::OVERLINE) { parts.push("overline"); }
                if dline.contains(TextDecorationLine::LINE_THROUGH) { parts.push("line-through"); }
                if !parts.is_empty() {
                    decls.push(format!("text-decoration-line: {}", parts.join(" ")));
                }
            }
        }
        if let Some(dc) = self.decoration_color() {
            decls.push(match dc {
                DecorationColor::Color(c) => format!("text-decoration-color: {}", c.to_css()),
                DecorationColor::Inherit => String::from("text-decoration-color: inherit"),
                DecorationColor::Current => String::from("text-decoration-color: currentColor"),
            });
        }
        if let Some(ds) = self.decoration_style() {
            decls.push(match ds {
                TextDecorationStyle::Solid => String::from("text-decoration-style: solid"),
                TextDecorationStyle::Double => String::from("text-decoration-style: double"),
                TextDecorationStyle::Dotted => String::from("text-decoration-style: dotted"),
                TextDecorationStyle::Dashed => String::from("text-decoration-style: dashed"),
                TextDecorationStyle::Wavy => String::from("text-decoration-style: wavy"),
            });
        }
        if let Some(dt) = self.decoration_thickness() {
            decls.push(match dt {
                TextDecorationThickness::Auto => String::from("text-decoration-thickness: auto"),
                TextDecorationThickness::FromFont => String::from("text-decoration-thickness: from-font"),
                TextDecorationThickness::Px(px) => format!("text-decoration-thickness: {}", fmt_px(px)),
            });
        }
        if let Some(uo) = self.underline_offset() {
            decls.push(match uo {
                TextUnderlineOffset::Auto => String::from("text-underline-offset: auto"),
                TextUnderlineOffset::Px(px) => format!("text-underline-offset: {}", fmt_px(px)),
            });
        }
        if let Some(tt) = self.text_transform() {
            decls.push(match tt {
                TextTransform::None => String::from("text-transform: none"),
                TextTransform::Uppercase => String::from("text-transform: uppercase"),
                TextTransform::Lowercase => String::from("text-transform: lowercase"),
                TextTransform::Capitalize => String::from("text-transform: capitalize"),
            });
        }
        if self.truncate() {
            decls.push(String::from("overflow: hidden"));
            decls.push(String::from("text-overflow: ellipsis"));
            decls.push(String::from("white-space: nowrap"));
        } else {
            if let Some(to) = self.text_overflow() {
                decls.push(match to {
                    TextOverflow::Clip => String::from("text-overflow: clip"),
                    TextOverflow::Ellipsis => String::from("text-overflow: ellipsis"),
                });
            }
            if let Some(ws) = self.white_space() {
                decls.push(match ws {
                    WhiteSpace::Normal => String::from("white-space: normal"),
                    WhiteSpace::Nowrap => String::from("white-space: nowrap"),
                    WhiteSpace::Pre => String::from("white-space: pre"),
                    WhiteSpace::PreLine => String::from("white-space: pre-line"),
                    WhiteSpace::PreWrap => String::from("white-space: pre-wrap"),
                    WhiteSpace::BreakSpaces => String::from("white-space: break-spaces"),
                });
            }
        }
        if let Some(tw) = self.text_wrap() {
            decls.push(match tw {
                TextWrap::Wrap => String::from("text-wrap: wrap"),
                TextWrap::Nowrap => String::from("text-wrap: nowrap"),
                TextWrap::Balance => String::from("text-wrap: balance"),
                TextWrap::Pretty => String::from("text-wrap: pretty"),
            });
        }
        if let Some(ind) = self.text_indent() {
            decls.push(format!("text-indent: {}", fmt_px(ind)));
        }
        if let Some(ts) = self.tab_size() {
            decls.push(format!("tab-size: {ts}"));
        }
        if let Some(va) = self.vertical_align() {
            decls.push(match va {
                VerticalAlign::Baseline => String::from("vertical-align: baseline"),
                VerticalAlign::Top => String::from("vertical-align: top"),
                VerticalAlign::Middle => String::from("vertical-align: middle"),
                VerticalAlign::Bottom => String::from("vertical-align: bottom"),
                VerticalAlign::TextTop => String::from("vertical-align: text-top"),
                VerticalAlign::TextBottom => String::from("vertical-align: text-bottom"),
                VerticalAlign::Sub => String::from("vertical-align: sub"),
                VerticalAlign::Super => String::from("vertical-align: super"),
                VerticalAlign::Px(px) => format!("vertical-align: {}", fmt_px(px)),
            });
        }
        if let Some(wb) = self.word_break() {
            decls.push(match wb {
                WordBreak::Normal => String::from("word-break: normal"),
                WordBreak::All => String::from("word-break: break-all"),
                WordBreak::Keep => String::from("word-break: keep-all"),
            });
        }
        if let Some(ow) = self.overflow_wrap() {
            decls.push(match ow {
                OverflowWrap::Normal => String::from("overflow-wrap: normal"),
                OverflowWrap::BreakWord => String::from("overflow-wrap: break-word"),
                OverflowWrap::Anywhere => String::from("overflow-wrap: anywhere"),
            });
        }
        if let Some(h) = self.hyphens() {
            decls.push(match h {
                Hyphens::None => String::from("hyphens: none"),
                Hyphens::Manual => String::from("hyphens: manual"),
                Hyphens::Auto => String::from("hyphens: auto"),
            });
        }
        if let Some(cv) = self.content_value() {
            match cv {
                ContentValue::None => decls.push(String::from("content: none")),
                ContentValue::Text => {
                    let s = self.content_str().unwrap_or("");
                    let escaped = s.replace('\\', "\\\\").replace('\'', "\\'");
                    decls.push(format!("content: '{escaped}'"));
                }
            }
        }

        // Section 8: Effects (#106..#119)
        // Inset Shadow + Inset Ring + Ring + Outer Shadow combined in Tailwind v4 canonical order
        let mut shadows: Vec<String> = Vec::new();
        if let Some(ish) = self.inset_shadow() {
            match ish {
                InsetShadowPreset::None => {}
                InsetShadowPreset::Custom => {
                    if let Some(cs) = self.inset_shadow_custom() {
                        let col = match self.inset_shadow_color() {
                            Some(ShadowColor::Color(c)) => match self.inset_shadow_alpha() {
                                Some(a) => c.with_opacity(a).to_css(),
                                None => c.to_css(),
                            },
                            Some(ShadowColor::Current) => String::from("currentColor"),
                            Some(ShadowColor::Inherit) => String::from("inherit"),
                            None | Some(ShadowColor::Initial) => match self.inset_shadow_alpha() {
                                Some(a) => cs.color.with_opacity(a).to_css(),
                                None => cs.color.to_css(),
                            },
                        };
                        shadows.push(format!(
                            "inset {} {} {} {} {col}",
                            fmt_px(cs.dx()),
                            fmt_px(cs.dy()),
                            fmt_px(cs.blur()),
                            fmt_px(cs.spread()),
                        ));
                    }
                }
                preset => {
                    let sc = self.inset_shadow_color();
                    let sa = self.inset_shadow_alpha();
                    for &(dx, dy, blur, spread, def_a) in preset.layers() {
                        let col = fmt_shadow_color_css(sc, sa, def_a);
                        shadows.push(format!(
                            "inset {} {} {} {} {col}",
                            fmt_px(dx),
                            fmt_px(dy),
                            fmt_px(blur),
                            fmt_px(spread),
                        ));
                    }
                }
            }
        }
        if let Some(irw) = self.inset_ring_width() {
            if irw > 0.0 {
                let col = match self.inset_ring_color() {
                    Some(ShadowColor::Color(c)) => c.to_css(),
                    Some(ShadowColor::Inherit) => String::from("inherit"),
                    Some(ShadowColor::Current) | Some(ShadowColor::Initial) | None => {
                        String::from("currentColor")
                    }
                };
                shadows.push(format!("inset 0 0 0 {} {col}", fmt_px(irw)));
            }
        }
        if let Some(rw) = self.ring_width() {
            if rw > 0.0 {
                let inset_prefix = if self.ring_inset() { "inset " } else { "" };
                let rc = if let Some(c) = self.ring_color() {
                    c.to_css()
                } else if let Some(kw) = self.ring_color_keyword() {
                    match kw {
                        BorderColorKeyword::Inherit => String::from("inherit"),
                        BorderColorKeyword::Current => String::from("currentColor"),
                    }
                } else {
                    crate::style::DEFAULT_RING_COLOR.to_css()
                };
                shadows.push(format!("{inset_prefix}0 0 0 {} {rc}", fmt_px(rw)));
            }
        }
        if let Some(sh) = self.shadow() {
            match sh {
                ShadowPreset::None => {
                    if shadows.is_empty() {
                        shadows.push(String::from("none"));
                    }
                }
                ShadowPreset::Custom => {
                    if let Some(cs) = self.shadow_custom() {
                        let col = match self.shadow_color() {
                            Some(ShadowColor::Color(c)) => match self.shadow_alpha() {
                                Some(a) => c.with_opacity(a).to_css(),
                                None => c.to_css(),
                            },
                            Some(ShadowColor::Current) => String::from("currentColor"),
                            Some(ShadowColor::Inherit) => String::from("inherit"),
                            None | Some(ShadowColor::Initial) => match self.shadow_alpha() {
                                Some(a) => cs.color.with_opacity(a).to_css(),
                                None => cs.color.to_css(),
                            },
                        };
                        shadows.push(format!(
                            "{} {} {} {} {col}",
                            fmt_px(cs.dx()),
                            fmt_px(cs.dy()),
                            fmt_px(cs.blur()),
                            fmt_px(cs.spread()),
                        ));
                    }
                }
                preset => {
                    let sc = self.shadow_color();
                    let sa = self.shadow_alpha();
                    if matches!(sc, None | Some(ShadowColor::Initial)) && sa.is_none() {
                        shadows.push(preset.to_css().to_owned());
                    } else {
                        for &(dx, dy, blur, spread, def_a) in preset.layers() {
                            let col = fmt_shadow_color_css(sc, sa, def_a);
                            shadows.push(format!(
                                "{} {} {} {} {col}",
                                fmt_px(dx),
                                fmt_px(dy),
                                fmt_px(blur),
                                fmt_px(spread),
                            ));
                        }
                    }
                }
            }
        } else if self.inset_shadow() == Some(InsetShadowPreset::None) && shadows.is_empty() {
            shadows.push(String::from("none"));
        }
        if !shadows.is_empty() {
            decls.push(format!("box-shadow: {}", shadows.join(", ")));
        }

        // Text Shadow (#107)
        if let Some(tsh) = self.text_shadow() {
            match tsh {
                TextShadowPreset::None => decls.push(String::from("text-shadow: none")),
                TextShadowPreset::Custom => {
                    if let Some(cs) = self.text_shadow_custom() {
                        let col = match self.text_shadow_color() {
                            Some(ShadowColor::Color(c)) => match self.text_shadow_alpha() {
                                Some(a) => c.with_opacity(a).to_css(),
                                None => c.to_css(),
                            },
                            Some(ShadowColor::Current) => String::from("currentColor"),
                            Some(ShadowColor::Inherit) => String::from("inherit"),
                            None | Some(ShadowColor::Initial) => match self.text_shadow_alpha() {
                                Some(a) => cs.color.with_opacity(a).to_css(),
                                None => cs.color.to_css(),
                            },
                        };
                        decls.push(format!(
                            "text-shadow: {} {} {} {col}",
                            fmt_px(cs.dx()),
                            fmt_px(cs.dy()),
                            fmt_px(cs.blur()),
                        ));
                    }
                }
                preset => {
                    let sc = self.text_shadow_color();
                    let sa = self.text_shadow_alpha();
                    let layers: Vec<String> = preset
                        .layers()
                        .iter()
                        .map(|&(dx, dy, blur, def_a)| {
                            let col = fmt_shadow_color_css(sc, sa, def_a);
                            format!("{} {} {} {col}", fmt_px(dx), fmt_px(dy), fmt_px(blur))
                        })
                        .collect();
                    if !layers.is_empty() {
                        decls.push(format!("text-shadow: {}", layers.join(", ")));
                    }
                }
            }
        }

        // Blend Modes (#109..#110)
        if let Some(mbm) = self.mix_blend_mode() {
            decls.push(format!("mix-blend-mode: {}", mbm.to_css()));
        }
        if let Some(bbm) = self.bg_blend_mode() {
            decls.push(format!("background-blend-mode: {}", bbm.to_css()));
        }

        // Masking (#111..#119)
        if let Some(ef) = self.cold_effects() {
            let mut emitted_composite = false;
            if let Some((mask_img, is_grad_mask)) =
                fmt_mask_image_layers(ef, self.mask_arbitrary_image())
            {
                decls.push(format!("mask-image: {mask_img}"));
                if is_grad_mask {
                    let comp = ef
                        .mask_composite()
                        .unwrap_or(crate::style::MaskComposite::Intersect);
                    decls.push(format!("mask-composite: {}", comp.to_css()));
                    emitted_composite = true;
                }
            }
            if !emitted_composite {
                if let Some(mc) = ef.mask_composite() {
                    decls.push(format!("mask-composite: {}", mc.to_css()));
                }
            }
            if let Some(mc) = ef.mask_clip() {
                decls.push(format!("mask-clip: {}", mc.to_css()));
            }
            if let Some(mm) = ef.mask_mode() {
                decls.push(format!("mask-mode: {}", mm.to_css()));
            }
            if let Some(mo) = ef.mask_origin() {
                decls.push(format!("mask-origin: {}", mo.to_css()));
            }
            let mpx = ef.mask_position_x();
            let mpy = ef.mask_position_y();
            if mpx.is_some() || mpy.is_some() {
                let x = mpx.unwrap_or(BgCoord::Percent(50.0));
                let y = mpy.unwrap_or(BgCoord::Percent(50.0));
                decls.push(format!(
                    "mask-position: {} {}",
                    fmt_bg_coord(x),
                    fmt_bg_coord(y)
                ));
            }
            if let Some(mr) = ef.mask_repeat() {
                decls.push(format!("mask-repeat: {}", mr.to_css()));
            }
            if let Some(ms) = ef.mask_size() {
                match ms {
                    BgSize::Auto => decls.push(String::from("mask-size: auto")),
                    BgSize::Cover => decls.push(String::from("mask-size: cover")),
                    BgSize::Contain => decls.push(String::from("mask-size: contain")),
                    BgSize::Custom(w, h) => decls.push(format!(
                        "mask-size: {} {}",
                        fmt_bg_size_dim(w),
                        fmt_bg_size_dim(h)
                    )),
                }
            }
            if let Some(mt) = ef.mask_type() {
                decls.push(format!("mask-type: {}", mt.to_css()));
            }
        }

        // Section 9: Element Filters (#120..#129) and Backdrop Filters (#130..#139)
        if let Some(fi) = self.cold_filters() {
            if fi.filter_none() {
                decls.push(String::from("filter: none"));
            } else if let Some(raw) = self.filter_arbitrary() {
                decls.push(format!("filter: {raw}"));
            } else {
                let mut fns: Vec<String> = Vec::new();
                if let Some(b) = fi.blur() {
                    fns.push(format!("blur({})", fmt_px(b)));
                }
                if let Some(v) = fi.brightness() {
                    fns.push(format!("brightness({}%)", fmt_num(v * 100.0)));
                }
                if let Some(v) = fi.contrast() {
                    fns.push(format!("contrast({}%)", fmt_num(v * 100.0)));
                }
                if let Some(v) = fi.grayscale() {
                    fns.push(format!("grayscale({}%)", fmt_num(v * 100.0)));
                }
                if let Some(deg) = fi.hue_rotate() {
                    fns.push(format!("hue-rotate({}deg)", fmt_num(deg)));
                }
                if let Some(v) = fi.invert() {
                    fns.push(format!("invert({}%)", fmt_num(v * 100.0)));
                }
                if let Some(v) = fi.saturate() {
                    fns.push(format!("saturate({}%)", fmt_num(v * 100.0)));
                }
                if let Some(v) = fi.sepia() {
                    fns.push(format!("sepia({}%)", fmt_num(v * 100.0)));
                }
                if let Some(ds) = fi.drop_shadow() {
                    match ds {
                        DropShadowPreset::None => {}
                        DropShadowPreset::Custom => {
                            let cs = fi.drop_shadow_custom;
                            let col = match fi.drop_shadow_color() {
                                Some(ShadowColor::Color(c)) => match fi.drop_shadow_alpha() {
                                    Some(a) => c.with_opacity(a).to_css(),
                                    None => c.to_css(),
                                },
                                Some(ShadowColor::Current) => String::from("currentColor"),
                                Some(ShadowColor::Inherit) => String::from("inherit"),
                                None | Some(ShadowColor::Initial) => match fi.drop_shadow_alpha() {
                                    Some(a) => cs.color.with_opacity(a).to_css(),
                                    None => cs.color.to_css(),
                                },
                            };
                            fns.push(format!(
                                "drop-shadow({} {} {} {col})",
                                fmt_px(cs.dx()),
                                fmt_px(cs.dy()),
                                fmt_px(cs.blur()),
                            ));
                        }
                        preset => {
                            if let Some((dx, dy, blur, def_a)) = preset.layer() {
                                let col = fmt_shadow_color_css(
                                    fi.drop_shadow_color(),
                                    fi.drop_shadow_alpha(),
                                    def_a,
                                );
                                fns.push(format!(
                                    "drop-shadow({} {} {} {col})",
                                    fmt_px(dx),
                                    fmt_px(dy),
                                    fmt_px(blur),
                                ));
                            }
                        }
                    }
                }
                if !fns.is_empty() {
                    decls.push(format!("filter: {}", fns.join(" ")));
                } else if fi.blur_none() || fi.drop_shadow() == Some(DropShadowPreset::None) {
                    decls.push(String::from("filter: none"));
                }
            }

            if fi.backdrop_filter_none() {
                decls.push(String::from("backdrop-filter: none"));
            } else if let Some(raw) = self.backdrop_filter_arbitrary() {
                decls.push(format!("backdrop-filter: {raw}"));
            } else {
                let mut bfns: Vec<String> = Vec::new();
                if let Some(b) = fi.backdrop_blur() {
                    bfns.push(format!("blur({})", fmt_px(b)));
                }
                if let Some(v) = fi.backdrop_brightness() {
                    bfns.push(format!("brightness({}%)", fmt_num(v * 100.0)));
                }
                if let Some(v) = fi.backdrop_contrast() {
                    bfns.push(format!("contrast({}%)", fmt_num(v * 100.0)));
                }
                if let Some(v) = fi.backdrop_grayscale() {
                    bfns.push(format!("grayscale({}%)", fmt_num(v * 100.0)));
                }
                if let Some(deg) = fi.backdrop_hue_rotate() {
                    bfns.push(format!("hue-rotate({}deg)", fmt_num(deg)));
                }
                if let Some(v) = fi.backdrop_invert() {
                    bfns.push(format!("invert({}%)", fmt_num(v * 100.0)));
                }
                if let Some(v) = fi.backdrop_opacity() {
                    bfns.push(format!("opacity({}%)", fmt_num(v * 100.0)));
                }
                if let Some(v) = fi.backdrop_saturate() {
                    bfns.push(format!("saturate({}%)", fmt_num(v * 100.0)));
                }
                if let Some(v) = fi.backdrop_sepia() {
                    bfns.push(format!("sepia({}%)", fmt_num(v * 100.0)));
                }
                if !bfns.is_empty() {
                    decls.push(format!("backdrop-filter: {}", bfns.join(" ")));
                } else if fi.backdrop_blur_none() {
                    decls.push(String::from("backdrop-filter: none"));
                }
            }
        }

        // Section 10: Tables (#140..#143) & Section 12: Transforms + Zoom (#150..#160)
        if let Some(tr) = self.cold_transforms() {
            if let Some(bc) = tr.border_collapse() {
                decls.push(format!("border-collapse: {}", bc.to_css()));
            }
            if tr.border_spacing_x().is_some() || tr.border_spacing_y().is_some() {
                let sx = tr.border_spacing_x().unwrap_or(0.0);
                let sy = tr.border_spacing_y().unwrap_or(0.0);
                decls.push(format!("border-spacing: {} {}", fmt_px(sx), fmt_px(sy)));
            }
            if let Some(tl) = tr.table_layout() {
                decls.push(format!("table-layout: {}", tl.to_css()));
            }
            if let Some(cs) = tr.caption_side() {
                decls.push(format!("caption-side: {}", cs.to_css()));
            }

            if let Some(bv) = tr.backface_visibility() {
                decls.push(format!("backface-visibility: {}", bv.to_css()));
            }
            if tr.perspective_none() {
                decls.push(String::from("perspective: none"));
            } else if let Some(p) = tr.perspective() {
                decls.push(format!("perspective: {}", fmt_px(p)));
            }
            if tr.perspective_origin_x().is_some() || tr.perspective_origin_y().is_some() {
                let px = tr.perspective_origin_x().unwrap_or(BgCoord::Percent(50.0));
                let py = tr.perspective_origin_y().unwrap_or(BgCoord::Percent(50.0));
                decls.push(format!(
                    "perspective-origin: {} {}",
                    fmt_bg_coord(px),
                    fmt_bg_coord(py)
                ));
            }
            if let Some(ts) = tr.transform_style() {
                decls.push(format!("transform-style: {}", ts.to_css()));
            }
            if tr.origin_x().is_some() || tr.origin_y().is_some() || tr.origin_z().is_some() {
                let ox = tr.origin_x().unwrap_or(BgCoord::Percent(50.0));
                let oy = tr.origin_y().unwrap_or(BgCoord::Percent(50.0));
                if let Some(oz) = tr.origin_z() {
                    decls.push(format!(
                        "transform-origin: {} {} {}",
                        fmt_bg_coord(ox),
                        fmt_bg_coord(oy),
                        fmt_px(oz)
                    ));
                } else {
                    decls.push(format!(
                        "transform-origin: {} {}",
                        fmt_bg_coord(ox),
                        fmt_bg_coord(oy)
                    ));
                }
            }
            if tr.translate_none() {
                decls.push(String::from("translate: none"));
            } else if tr.translate_x().is_some()
                || tr.translate_y().is_some()
                || tr.translate_z().is_some()
                || tr.translate_3d()
            {
                let tx = tr.translate_x().unwrap_or(BgCoord::Px(0.0));
                let ty = tr.translate_y().unwrap_or(BgCoord::Px(0.0));
                if tr.translate_z().is_some() || tr.translate_3d() {
                    let tz = tr.translate_z().unwrap_or(0.0);
                    decls.push(format!(
                        "translate: {} {} {}",
                        fmt_bg_coord(tx),
                        fmt_bg_coord(ty),
                        fmt_px(tz)
                    ));
                } else {
                    decls.push(format!(
                        "translate: {} {}",
                        fmt_bg_coord(tx),
                        fmt_bg_coord(ty)
                    ));
                }
            }
            if tr.rotate_none() {
                decls.push(String::from("rotate: none"));
            } else if let Some(deg) = tr.rotate() {
                decls.push(format!("rotate: {}deg", fmt_num(deg)));
            }
            if tr.scale_none() {
                decls.push(String::from("scale: none"));
            } else if tr.scale_x().is_some()
                || tr.scale_y().is_some()
                || tr.scale_z().is_some()
                || tr.scale_3d()
            {
                let sx = tr.scale_x().unwrap_or(1.0) * 100.0;
                let sy = tr.scale_y().unwrap_or(1.0) * 100.0;
                if tr.scale_z().is_some() || tr.scale_3d() {
                    let sz = tr.scale_z().unwrap_or(1.0) * 100.0;
                    decls.push(format!(
                        "scale: {}% {}% {}%",
                        fmt_num(sx),
                        fmt_num(sy),
                        fmt_num(sz)
                    ));
                } else {
                    decls.push(format!("scale: {}% {}%", fmt_num(sx), fmt_num(sy)));
                }
            }
            if tr.transform_none() {
                decls.push(String::from("transform: none"));
            } else if let Some(raw) = self.transform_arbitrary() {
                decls.push(format!("transform: {raw}"));
            } else {
                let mut tfns: Vec<String> = Vec::new();
                if tr.transform_gpu() {
                    tfns.push(String::from("translateZ(0)"));
                }
                if let Some(rx) = tr.rotate_x() {
                    tfns.push(format!("rotateX({}deg)", fmt_num(rx)));
                }
                if let Some(ry) = tr.rotate_y() {
                    tfns.push(format!("rotateY({}deg)", fmt_num(ry)));
                }
                if let Some(rz) = tr.rotate_z() {
                    tfns.push(format!("rotateZ({}deg)", fmt_num(rz)));
                }
                if let Some(kx) = tr.skew_x() {
                    tfns.push(format!("skewX({}deg)", fmt_num(kx)));
                }
                if let Some(ky) = tr.skew_y() {
                    tfns.push(format!("skewY({}deg)", fmt_num(ky)));
                }
                if !tfns.is_empty() {
                    decls.push(format!("transform: {}", tfns.join(" ")));
                }
            }
            if tr.zoom_normal() {
                decls.push(String::from("zoom: normal"));
            } else if let Some(z) = tr.zoom() {
                decls.push(format!("zoom: {}%", fmt_num(z * 100.0)));
            }
        }

        // Section 11 Transitions & Animation (#144..#149), Section 14 SVG (#181..#183), Section 15 A11y (#184 + sr-only)
        if let Some(m) = self.cold_motion() {
            let mut has_active_transition = false;
            if let Some(tp) = m.transition_property() {
                match tp {
                    TransitionProperty::Default => {
                        decls.push(String::from(
                            "transition-property: color, background-color, border-color, outline-color, text-decoration-color, fill, stroke, --tw-gradient-from, --tw-gradient-via, --tw-gradient-to, opacity, box-shadow, transform, translate, scale, rotate, filter, -webkit-backdrop-filter, backdrop-filter",
                        ));
                        has_active_transition = true;
                    }
                    TransitionProperty::All => {
                        decls.push(String::from("transition-property: all"));
                        has_active_transition = true;
                    }
                    TransitionProperty::Colors => {
                        decls.push(String::from(
                            "transition-property: color, background-color, border-color, outline-color, text-decoration-color, fill, stroke, --tw-gradient-from, --tw-gradient-via, --tw-gradient-to",
                        ));
                        has_active_transition = true;
                    }
                    TransitionProperty::Opacity => {
                        decls.push(String::from("transition-property: opacity"));
                        has_active_transition = true;
                    }
                    TransitionProperty::Shadow => {
                        decls.push(String::from("transition-property: box-shadow"));
                        has_active_transition = true;
                    }
                    TransitionProperty::Transform => {
                        decls.push(String::from("transition-property: transform, translate, scale, rotate"));
                        has_active_transition = true;
                    }
                    TransitionProperty::None => {
                        decls.push(String::from("transition-property: none"));
                    }
                    TransitionProperty::Custom => {
                        if let Some(custom) = self.transition_property_custom() {
                            decls.push(format!("transition-property: {custom}"));
                            has_active_transition = true;
                        }
                    }
                }
            }
            if let Some(tb) = m.transition_behavior() {
                let s = match tb {
                    TransitionBehavior::Normal => "normal",
                    TransitionBehavior::Discrete => "allow-discrete",
                };
                decls.push(format!("transition-behavior: {s}"));
            }
            if let Some(tt) = m.timing() {
                match tt {
                    TransitionTiming::Linear => decls.push(String::from("transition-timing-function: linear")),
                    TransitionTiming::In => decls.push(String::from("transition-timing-function: cubic-bezier(0.4, 0, 1, 1)")),
                    TransitionTiming::Out => decls.push(String::from("transition-timing-function: cubic-bezier(0, 0, 0.2, 1)")),
                    TransitionTiming::InOut => decls.push(String::from("transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1)")),
                    TransitionTiming::Initial => decls.push(String::from("transition-timing-function: initial")),
                    TransitionTiming::CubicBezier => {
                        let [x1, y1, x2, y2] = m.bezier;
                        decls.push(format!(
                            "transition-timing-function: cubic-bezier({}, {}, {}, {})",
                            fmt_num(x1),
                            fmt_num(y1),
                            fmt_num(x2),
                            fmt_num(y2)
                        ));
                    }
                    TransitionTiming::Steps => {
                        if let Some((cnt, pos)) = m.timing_steps() {
                            let pos_str = match pos {
                                StepPosition::JumpEnd => "jump-end",
                                StepPosition::JumpStart => "jump-start",
                                StepPosition::JumpNone => "jump-none",
                                StepPosition::JumpBoth => "jump-both",
                            };
                            decls.push(format!("transition-timing-function: steps({cnt}, {pos_str})"));
                        }
                    }
                    TransitionTiming::Custom => {
                        if let Some(custom) = self.transition_timing_custom() {
                            decls.push(format!("transition-timing-function: {custom}"));
                        }
                    }
                }
            } else if has_active_transition {
                decls.push(String::from(
                    "transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1)",
                ));
            }
            if let Some(ms) = m.duration_ms() {
                decls.push(format!("transition-duration: {}ms", fmt_num(ms)));
            } else if m.duration_initial() {
                decls.push(String::from("transition-duration: initial"));
            } else if m.duration_is_custom() {
                if let Some(custom) = self.transition_duration_custom() {
                    decls.push(format!("transition-duration: {custom}"));
                }
            } else if has_active_transition {
                decls.push(String::from("transition-duration: 150ms"));
            }
            if let Some(ms) = m.delay_ms() {
                decls.push(format!("transition-delay: {}ms", fmt_num(ms)));
            } else if m.delay_is_custom() {
                if let Some(custom) = self.transition_delay_custom() {
                    decls.push(format!("transition-delay: {custom}"));
                }
            }
            if let Some(anim) = m.animation() {
                match anim {
                    AnimationPreset::None => decls.push(String::from("animation: none")),
                    AnimationPreset::Spin => decls.push(String::from("animation: spin 1s linear infinite")),
                    AnimationPreset::Ping => decls.push(String::from("animation: ping 1s cubic-bezier(0, 0, 0.2, 1) infinite")),
                    AnimationPreset::Pulse => decls.push(String::from("animation: pulse 2s cubic-bezier(0.4, 0, 0.6, 1) infinite")),
                    AnimationPreset::Bounce => decls.push(String::from("animation: bounce 1s infinite")),
                    AnimationPreset::Custom => {
                        if let Some(custom) = self.animation_custom() {
                            decls.push(format!("animation: {custom}"));
                        }
                    }
                }
            }
            if let Some(fill) = m.fill() {
                match fill {
                    SvgPaint::None => decls.push(String::from("fill: none")),
                    SvgPaint::Inherit => decls.push(String::from("fill: inherit")),
                    SvgPaint::Current => decls.push(String::from("fill: currentColor")),
                    SvgPaint::Color(c) => decls.push(format!("fill: {}", c.to_css())),
                }
            }
            if let Some(stroke) = m.stroke() {
                match stroke {
                    SvgPaint::None => decls.push(String::from("stroke: none")),
                    SvgPaint::Inherit => decls.push(String::from("stroke: inherit")),
                    SvgPaint::Current => decls.push(String::from("stroke: currentColor")),
                    SvgPaint::Color(c) => decls.push(format!("stroke: {}", c.to_css())),
                }
            }
            if let Some(sw) = m.stroke_width() {
                if m.stroke_width_is_px() {
                    decls.push(format!("stroke-width: {}px", fmt_num(sw)));
                } else {
                    decls.push(format!("stroke-width: {}", fmt_num(sw)));
                }
            }
            if let Some(fca) = m.forced_color_adjust() {
                let s = match fca {
                    ForcedColorAdjust::Auto => "auto",
                    ForcedColorAdjust::None => "none",
                };
                decls.push(format!("forced-color-adjust: {s}"));
            }
            if m.is_sr_only() {
                decls.push(String::from("position: absolute"));
                decls.push(String::from("width: 1px"));
                decls.push(String::from("height: 1px"));
                decls.push(String::from("padding: 0"));
                decls.push(String::from("margin: -1px"));
                decls.push(String::from("overflow: hidden"));
                decls.push(String::from("clip-path: inset(50%)"));
                decls.push(String::from("white-space: nowrap"));
                decls.push(String::from("border-width: 0"));
            }
        }

        // Section 13: Interactivity (#161..#180)
        if let Some(ia) = self.cold_interactivity() {
            if let Some(ac) = ia.accent_color() {
                match ac {
                    AccentColor::Auto => decls.push(String::from("accent-color: auto")),
                    AccentColor::Inherit => decls.push(String::from("accent-color: inherit")),
                    AccentColor::Current => decls.push(String::from("accent-color: currentColor")),
                    AccentColor::Color(c) => decls.push(format!("accent-color: {}", c.to_css())),
                    AccentColor::Custom => {
                        if let Some(custom) = self.accent_color_custom() {
                            decls.push(format!("accent-color: {custom}"));
                        }
                    }
                }
            }
            if let Some(ap) = ia.appearance() {
                let s = match ap {
                    Appearance::None => "none",
                    Appearance::Auto => "auto",
                };
                decls.push(format!("appearance: {s}"));
            }
            if let Some(cc) = ia.caret_color() {
                match cc {
                    CaretColor::Auto => decls.push(String::from("caret-color: auto")),
                    CaretColor::Inherit => decls.push(String::from("caret-color: inherit")),
                    CaretColor::Current => decls.push(String::from("caret-color: currentColor")),
                    CaretColor::Color(c) => decls.push(format!("caret-color: {}", c.to_css())),
                    CaretColor::Custom => {
                        if let Some(custom) = self.caret_color_custom() {
                            decls.push(format!("caret-color: {custom}"));
                        }
                    }
                }
            }
            if let Some(cs) = ia.color_scheme() {
                let s = match cs {
                    ColorScheme::Normal => "normal",
                    ColorScheme::Dark => "dark",
                    ColorScheme::Light => "light",
                    ColorScheme::LightDark => "light dark",
                    ColorScheme::OnlyDark => "only dark",
                    ColorScheme::OnlyLight => "only light",
                };
                decls.push(format!("color-scheme: {s}"));
            }
            if let Some(cur) = ia.cursor() {
                match cur {
                    Cursor::Custom => {
                        if let Some(custom) = self.cursor_custom() {
                            decls.push(format!("cursor: {custom}"));
                        }
                    }
                    other => decls.push(format!("cursor: {}", other.to_css())),
                }
            }
            if let Some(fs) = ia.field_sizing() {
                let s = match fs {
                    FieldSizing::Fixed => "fixed",
                    FieldSizing::Content => "content",
                };
                decls.push(format!("field-sizing: {s}"));
            }
            if let Some(pe) = ia.pointer_events() {
                let s = match pe {
                    PointerEvents::None => "none",
                    PointerEvents::Auto => "auto",
                };
                decls.push(format!("pointer-events: {s}"));
            }
            if let Some(r) = ia.resize() {
                let s = match r {
                    Resize::None => "none",
                    Resize::Both => "both",
                    Resize::Vertical => "vertical",
                    Resize::Horizontal => "horizontal",
                };
                decls.push(format!("resize: {s}"));
            }
            if let Some(sb) = ia.scroll_behavior() {
                let s = match sb {
                    ScrollBehavior::Auto => "auto",
                    ScrollBehavior::Smooth => "smooth",
                };
                decls.push(format!("scroll-behavior: {s}"));
            }
            let thumb = ia.scrollbar_thumb();
            let track = ia.scrollbar_track();
            if thumb.is_some() || track.is_some() {
                if thumb == Some(ScrollbarColorPart::Custom) {
                    if let Some(custom) = self.scrollbar_color_custom() {
                        decls.push(format!("scrollbar-color: {custom}"));
                    }
                } else if (thumb == Some(ScrollbarColorPart::Auto) && track.is_none())
                    || (track == Some(ScrollbarColorPart::Auto) && thumb.is_none())
                    || (thumb == Some(ScrollbarColorPart::Auto) && track == Some(ScrollbarColorPart::Auto))
                {
                    decls.push(String::from("scrollbar-color: auto"));
                } else if (thumb == Some(ScrollbarColorPart::Inherit) && matches!(track, None | Some(ScrollbarColorPart::Inherit | ScrollbarColorPart::Auto)))
                    || (track == Some(ScrollbarColorPart::Inherit) && matches!(thumb, None | Some(ScrollbarColorPart::Inherit | ScrollbarColorPart::Auto)))
                {
                    // CSS Scrollbars Level 1: `inherit` is only valid as a CSS-wide keyword for the entire property.
                    decls.push(String::from("scrollbar-color: inherit"));
                } else {
                    let fmt_part = |p: Option<ScrollbarColorPart>, default_css: &str| -> String {
                        match p {
                            Some(ScrollbarColorPart::Auto | ScrollbarColorPart::Inherit | ScrollbarColorPart::Custom) | None => {
                                String::from(default_css)
                            }
                            Some(ScrollbarColorPart::Current) => String::from("currentColor"),
                            Some(ScrollbarColorPart::Color(c)) => c.to_css(),
                        }
                    };
                    let th_s = fmt_part(thumb, "currentColor");
                    let tr_s = fmt_part(track, "transparent");
                    decls.push(format!("scrollbar-color: {th_s} {tr_s}"));
                }
            }
            if let Some(sw) = ia.scrollbar_width() {
                let s = match sw {
                    ScrollbarWidth::Auto => "auto",
                    ScrollbarWidth::Thin => "thin",
                    ScrollbarWidth::None => "none",
                };
                decls.push(format!("scrollbar-width: {s}"));
            }
            if let Some(sg) = ia.scrollbar_gutter() {
                let s = match sg {
                    ScrollbarGutter::Auto => "auto",
                    ScrollbarGutter::Stable => "stable",
                    ScrollbarGutter::StableBothEdges => "stable both-edges",
                };
                decls.push(format!("scrollbar-gutter: {s}"));
            }
            if ia.has_scroll_margin() {
                let sm = ia.scroll_margin_px();
                if let Some(v) = sm[0] {
                    decls.push(format!("scroll-margin-top: {}", fmt_px(v)));
                }
                if let Some(v) = sm[1] {
                    decls.push(format!("scroll-margin-right: {}", fmt_px(v)));
                }
                if let Some(v) = sm[2] {
                    decls.push(format!("scroll-margin-bottom: {}", fmt_px(v)));
                }
                if let Some(v) = sm[3] {
                    decls.push(format!("scroll-margin-left: {}", fmt_px(v)));
                }
            }
            if ia.has_scroll_padding() {
                let sp = ia.scroll_padding_px();
                if let Some(v) = sp[0] {
                    decls.push(format!("scroll-padding-top: {}", fmt_px(v)));
                }
                if let Some(v) = sp[1] {
                    decls.push(format!("scroll-padding-right: {}", fmt_px(v)));
                }
                if let Some(v) = sp[2] {
                    decls.push(format!("scroll-padding-bottom: {}", fmt_px(v)));
                }
                if let Some(v) = sp[3] {
                    decls.push(format!("scroll-padding-left: {}", fmt_px(v)));
                }
            }
            if let Some(ssa) = ia.scroll_snap_align() {
                let s = match ssa {
                    ScrollSnapAlign::Start => "start",
                    ScrollSnapAlign::End => "end",
                    ScrollSnapAlign::Center => "center",
                    ScrollSnapAlign::None => "none",
                };
                decls.push(format!("scroll-snap-align: {s}"));
            }
            if let Some(sss) = ia.scroll_snap_stop() {
                let s = match sss {
                    ScrollSnapStop::Normal => "normal",
                    ScrollSnapStop::Always => "always",
                };
                decls.push(format!("scroll-snap-stop: {s}"));
            }
            if let Some(sst) = ia.scroll_snap_type() {
                match sst {
                    ScrollSnapType::None => decls.push(String::from("scroll-snap-type: none")),
                    axis => {
                        let axis_s = match axis {
                            ScrollSnapType::X => "x",
                            ScrollSnapType::Y => "y",
                            ScrollSnapType::Both => "both",
                            ScrollSnapType::None => unreachable!(),
                        };
                        let strict_s = match ia.scroll_snap_strictness() {
                            Some(ScrollSnapStrictness::Mandatory) => "mandatory",
                            Some(ScrollSnapStrictness::Proximity) | None => "proximity",
                        };
                        decls.push(format!("scroll-snap-type: {axis_s} {strict_s}"));
                    }
                }
            }
            let ta = ia.touch_action();
            if !ta.is_empty() {
                if let Some(excl) = ta.exclusive_css() {
                    decls.push(format!("touch-action: {excl}"));
                } else {
                    let mut parts: Vec<&'static str> = Vec::with_capacity(3);
                    if let Some(px) = ta.pan_x_css() {
                        parts.push(px);
                    }
                    if let Some(py) = ta.pan_y_css() {
                        parts.push(py);
                    }
                    if ta.has_pinch_zoom() {
                        parts.push("pinch-zoom");
                    }
                    if !parts.is_empty() {
                        decls.push(format!("touch-action: {}", parts.join(" ")));
                    }
                }
            }
            if let Some(us) = ia.user_select() {
                let s = match us {
                    UserSelect::None => "none",
                    UserSelect::Text => "text",
                    UserSelect::All => "all",
                    UserSelect::Auto => "auto",
                };
                decls.push(format!("user-select: {s}"));
            }
            if let Some(wc) = ia.will_change() {
                match wc {
                    WillChange::Auto => decls.push(String::from("will-change: auto")),
                    WillChange::Scroll => decls.push(String::from("will-change: scroll-position")),
                    WillChange::Contents => decls.push(String::from("will-change: contents")),
                    WillChange::Transform => decls.push(String::from("will-change: transform")),
                    WillChange::Custom => {
                        if let Some(custom) = self.will_change_custom() {
                            decls.push(format!("will-change: {custom}"));
                        }
                    }
                }
            }
        }

        decls.join("; ")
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

    /// Returns inline CSS border rule applied between children for `divide-y` or `divide-x`.
    #[inline]
    pub fn divide_separator_css(&self, vertical_stack: bool) -> Option<(f32, String)> {
        self.as_style_ref().divide_separator_css(vertical_stack)
    }
}
