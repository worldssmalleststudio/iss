//! Exact Tailwind CSS v4 inline CSS emitter for 1:1 HTML parity fixtures.

use crate::style::{
    AlignContent, AlignItems, AlignSelf, AspectRatio, BoxDecorationBreak, BoxSizing, BreakEdge,
    BreakInside, Clear, Columns, Display, FlexDirection, FlexWrap, Float, FontFamily, FontWeight,
    GridAutoFlow, GridLine, GridTemplate, GridTrack, GridTrackBound, Isolation, IssLength,
    IssOffset, IssStyle, JustifyContent, JustifyItems, JustifySelf, LineHeight, ObjectFit,
    ObjectPosition, Overflow, OverscrollBehavior, Position, ShadowPreset, StyleRef, TextAlign,
    Visibility, ZIndex, DEFAULT_BORDER_COLOR,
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

fn fmt_length(len: IssLength) -> String {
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
    }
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

impl<'a> StyleRef<'a> {
    /// Emits exact standard CSS declarations matching Tailwind CSS v4 specifications.
    pub fn to_inline_css(&self) -> String {
        let mut decls: Vec<String> = Vec::new();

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
        if self.margin_x_auto() {
            if let Some(t) = self.margin_top() {
                decls.push(format!("margin-top: {}", fmt_px(t)));
            }
            if let Some(b) = self.margin_bottom() {
                decls.push(format!("margin-bottom: {}", fmt_px(b)));
            }
            decls.push(String::from("margin-left: auto"));
            decls.push(String::from("margin-right: auto"));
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

        // Sizing
        if let Some(w) = self.width() {
            decls.push(format!("width: {}", fmt_length(w)));
        }
        if let Some(h) = self.height() {
            decls.push(format!("height: {}", fmt_length(h)));
        }
        if let Some(min_w) = self.min_width() {
            decls.push(format!("min-width: {}", fmt_length(min_w)));
        }
        if let Some(max_w) = self.max_width() {
            decls.push(format!(
                "max-width: {}",
                if matches!(max_w, IssLength::Auto) {
                    String::from("none")
                } else {
                    fmt_length(max_w)
                }
            ));
        }
        if let Some(min_h) = self.min_height() {
            decls.push(format!("min-height: {}", fmt_length(min_h)));
        }
        if let Some(max_h) = self.max_height() {
            decls.push(format!(
                "max-height: {}",
                if matches!(max_h, IssLength::Auto) {
                    String::from("none")
                } else {
                    fmt_length(max_h)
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
        }
        if let Some(op) = self.opacity() {
            decls.push(format!("opacity: {}", fmt_num(op)));
        }

        // Borders (uniform or per-side)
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
            decls.push(String::from("border-style: solid"));
            let bc = self.border_color().unwrap_or(DEFAULT_BORDER_COLOR);
            decls.push(format!("border-color: {}", bc.to_css()));
        } else if let Some(bc) = self.border_color() {
            decls.push(format!("border-color: {}", bc.to_css()));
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
            decls.push(match fw {
                FontWeight::Normal => String::from("font-weight: 400"),
                FontWeight::Medium => String::from("font-weight: 500"),
                FontWeight::Semibold => String::from("font-weight: 600"),
                FontWeight::Bold => String::from("font-weight: 700"),
            });
        }
        if let Some(ff) = self.font_family() {
            decls.push(match ff {
                FontFamily::Sans => String::from("font-family: 'Inter', sans-serif"),
                FontFamily::Mono => String::from("font-family: 'Liberation Mono', monospace"),
            });
        }
        if let Some(tc) = self.text_color() {
            decls.push(format!("color: {}", tc.to_css()));
        }
        if let Some(ta) = self.text_align() {
            decls.push(match ta {
                TextAlign::Left => String::from("text-align: left"),
                TextAlign::Center => String::from("text-align: center"),
                TextAlign::Right => String::from("text-align: right"),
            });
        }
        if self.truncate() {
            decls.push(String::from("overflow: hidden"));
            decls.push(String::from("text-overflow: ellipsis"));
            decls.push(String::from("white-space: nowrap"));
        } else if self.whitespace_nowrap() {
            decls.push(String::from("white-space: nowrap"));
        }

        // Ring + Shadow combined into CSS `box-shadow`
        let mut shadows: Vec<String> = Vec::new();
        if let Some(rw) = self.ring_width() {
            if rw > 0.0 {
                let rc = self.resolved_ring_color(None);
                shadows.push(format!("0 0 0 {} {}", fmt_px(rw), rc.to_css()));
            }
        }
        if let Some(sh) = self.shadow() {
            if sh != ShadowPreset::None {
                shadows.push(sh.to_css().to_owned());
            } else if shadows.is_empty() {
                shadows.push(String::from("none"));
            }
        }
        if !shadows.is_empty() {
            decls.push(format!("box-shadow: {}", shadows.join(", ")));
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
        let c = self.resolved_divide_color().to_css();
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
