//! Inline CSS serialization for layout, flexbox, grid, spacing, sizing, columns, and overflow.

use crate::style::GridLine;
use crate::style::{
    AlignContent, AlignItems, AlignSelf, AspectRatio, BoxDecorationBreak, BoxSizing, Clear,
    Columns, ContainerType, Display, FlexDirection, FlexWrap, Float, GridAutoFlow, IssLength,
    Isolation, JustifyContent, JustifyItems, JustifySelf, ObjectFit, ObjectPosition, Position,
    StyleRef, Visibility, ZIndex,
};
use super::{
    fmt_break_edge, fmt_break_inside, fmt_grid_line, fmt_grid_template, fmt_grid_track,
    fmt_length, fmt_length_axis, fmt_num, fmt_offset, fmt_overflow, fmt_overscroll, fmt_px,
};

impl<'a> StyleRef<'a> {
    pub(super) fn emit_layout_css(&self, decls: &mut Vec<String>) {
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
        match self.container_type() {
            ContainerType::InlineSize => {
                decls.push(String::from("container-type: inline-size"));
                if let Some(name) = self.container_name() {
                    decls.push(format!("container-name: {name}"));
                }
            }
            ContainerType::Normal => {
                decls.push(String::from("container-type: normal"));
            }
            ContainerType::None => {}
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
        let lbits = super::base_logical_css_mask(self);
        let mixed = super::base_mixed_logical_css(self);
        if let Some(t) = self.pos_top() {
            decls.push(format!("top: {}", fmt_offset(t)));
        }
        match (mixed.inset_end, mixed.inset_right) {
            (Some((se, ve)), Some((sr, vr))) => {
                if se <= sr {
                    decls.push(format!("inset-inline-end: {}", fmt_offset(ve)));
                    decls.push(format!("right: {}", fmt_offset(vr)));
                } else {
                    decls.push(format!("right: {}", fmt_offset(vr)));
                    decls.push(format!("inset-inline-end: {}", fmt_offset(ve)));
                }
            }
            (Some((_, ve)), None) => decls.push(format!("inset-inline-end: {}", fmt_offset(ve))),
            _ => {
                if let Some(r) = self.pos_right() {
                    if (lbits & super::CSS_LOG_INSET_END) != 0 {
                        decls.push(format!("inset-inline-end: {}", fmt_offset(r)));
                    } else {
                        decls.push(format!("right: {}", fmt_offset(r)));
                    }
                }
            }
        }
        if let Some(b) = self.pos_bottom() {
            decls.push(format!("bottom: {}", fmt_offset(b)));
        }
        match (mixed.inset_start, mixed.inset_left) {
            (Some((ss, vs)), Some((sl, vl))) => {
                if ss <= sl {
                    decls.push(format!("inset-inline-start: {}", fmt_offset(vs)));
                    decls.push(format!("left: {}", fmt_offset(vl)));
                } else {
                    decls.push(format!("left: {}", fmt_offset(vl)));
                    decls.push(format!("inset-inline-start: {}", fmt_offset(vs)));
                }
            }
            (Some((_, vs)), None) => decls.push(format!("inset-inline-start: {}", fmt_offset(vs))),
            _ => {
                if let Some(l) = self.pos_left() {
                    if (lbits & super::CSS_LOG_INSET_START) != 0 {
                        decls.push(format!("inset-inline-start: {}", fmt_offset(l)));
                    } else {
                        decls.push(format!("left: {}", fmt_offset(l)));
                    }
                }
            }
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
            let pad_logical = (lbits & (super::CSS_LOG_PAD_START | super::CSS_LOG_PAD_END)) != 0
                || mixed.pad_start.is_some()
                || mixed.pad_end.is_some();
            let pad_all_four = self.pad_top().is_some()
                && self.pad_right().is_some()
                && self.pad_bottom().is_some()
                && self.pad_left().is_some();
            if pad_logical || !pad_all_four {
                if let Some(t) = self.pad_top() {
                    decls.push(format!("padding-top: {}", fmt_px(t)));
                }
                if let Some(b) = self.pad_bottom() {
                    decls.push(format!("padding-bottom: {}", fmt_px(b)));
                }
                match (mixed.pad_start, mixed.pad_left) {
                    (Some((ss, vs)), Some((sl, vl))) => {
                        if ss <= sl {
                            decls.push(format!("padding-inline-start: {}", fmt_px(vs)));
                            decls.push(format!("padding-left: {}", fmt_px(vl)));
                        } else {
                            decls.push(format!("padding-left: {}", fmt_px(vl)));
                            decls.push(format!("padding-inline-start: {}", fmt_px(vs)));
                        }
                    }
                    (Some((_, vs)), None) => {
                        decls.push(format!("padding-inline-start: {}", fmt_px(vs)));
                    }
                    _ => {
                        if let Some(l) = self.pad_left() {
                            if (lbits & super::CSS_LOG_PAD_START) != 0 {
                                decls.push(format!("padding-inline-start: {}", fmt_px(l)));
                            } else {
                                decls.push(format!("padding-left: {}", fmt_px(l)));
                            }
                        }
                    }
                }
                match (mixed.pad_end, mixed.pad_right) {
                    (Some((se, ve)), Some((sr, vr))) => {
                        if se <= sr {
                            decls.push(format!("padding-inline-end: {}", fmt_px(ve)));
                            decls.push(format!("padding-right: {}", fmt_px(vr)));
                        } else {
                            decls.push(format!("padding-right: {}", fmt_px(vr)));
                            decls.push(format!("padding-inline-end: {}", fmt_px(ve)));
                        }
                    }
                    (Some((_, ve)), None) => {
                        decls.push(format!("padding-inline-end: {}", fmt_px(ve)));
                    }
                    _ => {
                        if let Some(r) = self.pad_right() {
                            if (lbits & super::CSS_LOG_PAD_END) != 0 {
                                decls.push(format!("padding-inline-end: {}", fmt_px(r)));
                            } else {
                                decls.push(format!("padding-right: {}", fmt_px(r)));
                            }
                        }
                    }
                }
            } else {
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
        }

        // Spacing: Margin
        let auto_mask = self.margin_auto_mask();
        let margin_logical =
            (lbits & (super::CSS_LOG_MARGIN_START | super::CSS_LOG_MARGIN_END)) != 0
                || mixed.margin_start.is_some()
                || mixed.margin_end.is_some();
        let margin_all_four = self.margin_top().is_some()
            && self.margin_right().is_some()
            && self.margin_bottom().is_some()
            && self.margin_left().is_some();
        if auto_mask != 0 || margin_logical || (self.has_margin() && !margin_all_four) {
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
            let fmt_m = |prop: &str, v: Option<f32>| match v {
                Some(px) => format!("{prop}: {}", fmt_px(px)),
                None => format!("{prop}: auto"),
            };
            match (mixed.margin_start, mixed.margin_left) {
                (Some((ss, vs)), Some((sl, vl))) => {
                    if ss <= sl {
                        decls.push(fmt_m("margin-inline-start", vs));
                        decls.push(fmt_m("margin-left", vl));
                    } else {
                        decls.push(fmt_m("margin-left", vl));
                        decls.push(fmt_m("margin-inline-start", vs));
                    }
                }
                (Some((_, vs)), None) => decls.push(fmt_m("margin-inline-start", vs)),
                _ => {
                    let l_prop = if (lbits & super::CSS_LOG_MARGIN_START) != 0 {
                        "margin-inline-start"
                    } else {
                        "margin-left"
                    };
                    if (auto_mask & 8) != 0 {
                        decls.push(format!("{l_prop}: auto"));
                    } else if let Some(l) = self.margin_left() {
                        decls.push(format!("{l_prop}: {}", fmt_px(l)));
                    }
                }
            }
            match (mixed.margin_end, mixed.margin_right) {
                (Some((se, ve)), Some((sr, vr))) => {
                    if se <= sr {
                        decls.push(fmt_m("margin-inline-end", ve));
                        decls.push(fmt_m("margin-right", vr));
                    } else {
                        decls.push(fmt_m("margin-right", vr));
                        decls.push(fmt_m("margin-inline-end", ve));
                    }
                }
                (Some((_, ve)), None) => decls.push(fmt_m("margin-inline-end", ve)),
                _ => {
                    let r_prop = if (lbits & super::CSS_LOG_MARGIN_END) != 0 {
                        "margin-inline-end"
                    } else {
                        "margin-right"
                    };
                    if (auto_mask & 2) != 0 {
                        decls.push(format!("{r_prop}: auto"));
                    } else if let Some(r) = self.margin_right() {
                        decls.push(format!("{r_prop}: {}", fmt_px(r)));
                    }
                }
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

        // Sizing (physical + logical, unified into width/height slots)
        if let Some(is) = self.inline_size() {
            decls.push(format!("inline-size: {}", fmt_length_axis(is, false)));
        } else if let Some(w) = self.width() {
            decls.push(format!("width: {}", fmt_length_axis(w, false)));
        }
        if let Some(bs) = self.block_size() {
            decls.push(format!("block-size: {}", fmt_length_axis(bs, true)));
        } else if let Some(h) = self.height() {
            decls.push(format!("height: {}", fmt_length_axis(h, true)));
        }
        if let Some(min_is) = self.min_inline_size() {
            decls.push(format!("min-inline-size: {}", fmt_length_axis(min_is, false)));
        } else if let Some(min_w) = self.min_width() {
            decls.push(format!("min-width: {}", fmt_length_axis(min_w, false)));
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
        } else if let Some(max_w) = self.max_width() {
            decls.push(format!(
                "max-width: {}",
                if matches!(max_w, IssLength::Auto) {
                    String::from("none")
                } else {
                    fmt_length_axis(max_w, false)
                }
            ));
        }
        if let Some(min_bs) = self.min_block_size() {
            decls.push(format!("min-block-size: {}", fmt_length_axis(min_bs, true)));
        } else if let Some(min_h) = self.min_height() {
            decls.push(format!("min-height: {}", fmt_length_axis(min_h, true)));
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
        } else if let Some(max_h) = self.max_height() {
            decls.push(format!(
                "max-height: {}",
                if matches!(max_h, IssLength::Auto) {
                    String::from("none")
                } else {
                    fmt_length_axis(max_h, true)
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
    }
}
