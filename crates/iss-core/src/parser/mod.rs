//! Strict Tailwind CSS v4 utility class parser over the single [`StyleOp`] schema.
//!
//! Also supports strictly opt-in **ISS Desktop Extensions** (`glass-sheet-dark/light`,
//! `glass-sidebar`, `glass-pane-dark/light`, `glass-card-dark/light`, `glass-input-dark/light`)
//! calibrated for `wgpu` linear-sRGB compositing.

mod arbitrary_props;
mod cursor;
mod filters;
mod helpers;
mod interactivity;
mod keywords_layout;
mod keywords_visual;
pub(crate) mod layout;
mod motion;
mod selectors;
mod theme_vars;
mod transforms;
mod typography;
mod visual;

pub use helpers::{parse_spacing_value, ParseError};

use crate::color::IssColor;
use crate::style::*;
use cursor::{ParseBudget, MAX_VARIANT_STEPS};
use helpers::split_variant_colon;

pub(crate) trait StyleSink {
    fn push_op(&mut self, op: StyleOp);
    #[inline]
    fn push_op_with_order(&mut self, op: StyleOp, _prop_order: PropertyOrder) {
        self.push_op(op);
    }
    fn push_variant_op(&mut self, key: VariantKey, op: StyleOp);
    fn push_theme_binding(&mut self, binding: ThemeVarBinding);

    #[inline]
    fn set_pad(&mut self, t: Option<f32>, r: Option<f32>, b: Option<f32>, l: Option<f32>) {
        if let (Some(tv), Some(rv), Some(bv), Some(lv)) = (t, r, b, l) {
            if tv == rv && rv == bv && bv == lv {
                self.push_op(StyleOp::Pad { mask: 0b1111, px: tv });
                return;
            }
        }
        if let (Some(tv), None, Some(bv), None) = (t, r, b, l) {
            if tv == bv {
                self.push_op(StyleOp::Pad { mask: 0b0101, px: tv });
                return;
            }
        }
        if let (None, Some(rv), None, Some(lv)) = (t, r, b, l) {
            if rv == lv {
                self.push_op(StyleOp::Pad { mask: 0b1010, px: rv });
                return;
            }
        }
        if let Some(v) = t { self.push_op(StyleOp::Pad { mask: 0b0001, px: v }); }
        if let Some(v) = r { self.push_op(StyleOp::Pad { mask: 0b0010, px: v }); }
        if let Some(v) = b { self.push_op(StyleOp::Pad { mask: 0b0100, px: v }); }
        if let Some(v) = l { self.push_op(StyleOp::Pad { mask: 0b1000, px: v }); }
    }

    #[inline]
    fn set_pad_logical(&mut self, start: Option<f32>, end: Option<f32>) {
        if let Some(v) = start { self.push_op(StyleOp::PadLogical { mask: 0b01, px: v }); }
        if let Some(v) = end { self.push_op(StyleOp::PadLogical { mask: 0b10, px: v }); }
    }

    #[inline]
    fn set_margin(
        &mut self,
        t: Option<f32>,
        r: Option<f32>,
        b: Option<f32>,
        l: Option<f32>,
        _clear_x_auto: bool,
    ) {
        if let (Some(tv), Some(rv), Some(bv), Some(lv)) = (t, r, b, l) {
            if tv == rv && rv == bv && bv == lv {
                self.push_op(StyleOp::Margin { mask: 0b1111, px: tv });
                return;
            }
        }
        if let (Some(tv), None, Some(bv), None) = (t, r, b, l) {
            if tv == bv {
                self.push_op(StyleOp::Margin { mask: 0b0101, px: tv });
                return;
            }
        }
        if let (None, Some(rv), None, Some(lv)) = (t, r, b, l) {
            if rv == lv {
                self.push_op(StyleOp::Margin { mask: 0b1010, px: rv });
                return;
            }
        }
        if let Some(v) = t { self.push_op(StyleOp::Margin { mask: 0b0001, px: v }); }
        if let Some(v) = r { self.push_op(StyleOp::Margin { mask: 0b0010, px: v }); }
        if let Some(v) = b { self.push_op(StyleOp::Margin { mask: 0b0100, px: v }); }
        if let Some(v) = l { self.push_op(StyleOp::Margin { mask: 0b1000, px: v }); }
    }

    #[inline] fn set_margin_x_auto(&mut self) { self.push_op(StyleOp::MarginXAuto); }
    #[inline] fn set_margin_auto(&mut self, mask: u8) { self.push_op(StyleOp::MarginAuto(mask)); }
    #[inline] fn set_margin_auto_logical(&mut self, mask: u8) { self.push_op(StyleOp::MarginAutoLogical(mask)); }
    #[inline]
    fn set_margin_logical(&mut self, start: Option<f32>, end: Option<f32>, _clear_x_auto: bool) {
        if let Some(v) = start { self.push_op(StyleOp::MarginLogical { mask: 0b01, px: v }); }
        if let Some(v) = end { self.push_op(StyleOp::MarginLogical { mask: 0b10, px: v }); }
    }
    #[inline] fn set_space_x(&mut self, px: f32) { self.push_op(StyleOp::SpaceX(px)); }
    #[inline] fn set_space_y(&mut self, px: f32) { self.push_op(StyleOp::SpaceY(px)); }
    #[inline] fn set_space_x_reverse(&mut self) { self.push_op(StyleOp::SpaceXReverse); }
    #[inline] fn set_space_y_reverse(&mut self) { self.push_op(StyleOp::SpaceYReverse); }
    #[inline]
    fn set_gap(&mut self, x: Option<f32>, y: Option<f32>) {
        match (x, y) {
            (Some(xv), Some(yv)) if xv == yv => self.push_op(StyleOp::Gap { mask: 0b11, px: xv }),
            (gx, gy) => {
                if let Some(v) = gx { self.push_op(StyleOp::Gap { mask: 0b01, px: v }); }
                if let Some(v) = gy { self.push_op(StyleOp::Gap { mask: 0b10, px: v }); }
            }
        }
    }
    #[inline] fn set_width(&mut self, len: IssLength) { self.push_op(StyleOp::Width(len)); }
    #[inline] fn set_height(&mut self, len: IssLength) { self.push_op(StyleOp::Height(len)); }
    #[inline] fn set_min_width(&mut self, len: IssLength) { self.push_op(StyleOp::MinWidth(len)); }
    #[inline] fn set_max_width(&mut self, len: IssLength) { self.push_op(StyleOp::MaxWidth(len)); }
    #[inline] fn set_min_height(&mut self, len: IssLength) { self.push_op(StyleOp::MinHeight(len)); }
    #[inline] fn set_max_height(&mut self, len: IssLength) { self.push_op(StyleOp::MaxHeight(len)); }
    #[inline] fn set_inline_size(&mut self, len: IssLength) { self.push_op(StyleOp::InlineSize(len)); }
    #[inline] fn set_min_inline_size(&mut self, len: IssLength) { self.push_op(StyleOp::MinInlineSize(len)); }
    #[inline] fn set_max_inline_size(&mut self, len: IssLength) { self.push_op(StyleOp::MaxInlineSize(len)); }
    #[inline] fn set_block_size(&mut self, len: IssLength) { self.push_op(StyleOp::BlockSize(len)); }
    #[inline] fn set_min_block_size(&mut self, len: IssLength) { self.push_op(StyleOp::MinBlockSize(len)); }
    #[inline] fn set_max_block_size(&mut self, len: IssLength) { self.push_op(StyleOp::MaxBlockSize(len)); }
    #[inline] fn set_aspect_ratio(&mut self, ar: AspectRatio) { self.push_op(StyleOp::AspectRatio(ar)); }
    #[inline] fn set_columns(&mut self, cols: Columns) { self.push_op(StyleOp::Columns(cols)); }
    #[inline] fn set_break_before(&mut self, b: BreakEdge) { self.push_op(StyleOp::BreakBefore(b)); }
    #[inline] fn set_break_after(&mut self, b: BreakEdge) { self.push_op(StyleOp::BreakAfter(b)); }
    #[inline] fn set_break_inside(&mut self, b: BreakInside) { self.push_op(StyleOp::BreakInside(b)); }
    #[inline] fn set_box_decoration_break(&mut self, b: BoxDecorationBreak) { self.push_op(StyleOp::BoxDecorationBreak(b)); }
    #[inline] fn set_box_sizing(&mut self, b: BoxSizing) { self.push_op(StyleOp::BoxSizing(b)); }
    #[inline] fn set_display(&mut self, d: Display) { self.push_op(StyleOp::Display(d)); }
    #[inline] fn set_visibility(&mut self, v: Visibility) { self.push_op(StyleOp::Visibility(v)); }
    #[inline] fn set_float(&mut self, f: Float) { self.push_op(StyleOp::Float(f)); }
    #[inline] fn set_clear(&mut self, c: Clear) { self.push_op(StyleOp::Clear(c)); }
    #[inline] fn set_isolation(&mut self, i: Isolation) { self.push_op(StyleOp::Isolation(i)); }
    #[inline] fn set_object_fit(&mut self, f: ObjectFit) { self.push_op(StyleOp::ObjectFit(f)); }
    #[inline] fn set_object_position(&mut self, p: ObjectPosition) { self.push_op(StyleOp::ObjectPosition(p)); }
    #[inline] fn set_flex_direction(&mut self, dir: FlexDirection) { self.push_op(StyleOp::FlexDirection(dir)); }
    #[inline] fn set_flex_wrap(&mut self, wrap: FlexWrap) { self.push_op(StyleOp::FlexWrap(wrap)); }
    #[inline] fn set_flex_basis(&mut self, basis: IssLength) { self.push_op(StyleOp::FlexBasis(basis)); }
    #[inline] fn set_flex_grow(&mut self, grow: f32) { self.push_op(StyleOp::FlexGrow(grow)); }
    #[inline] fn set_flex_shrink(&mut self, shrink: f32) { self.push_op(StyleOp::FlexShrink(shrink)); }
    #[inline]
    fn set_flex_shorthand(&mut self, grow: f32, shrink: f32, basis: IssLength) {
        self.push_op(StyleOp::FlexGrow(grow));
        self.push_op(StyleOp::FlexShrink(shrink));
        self.push_op(StyleOp::FlexBasis(basis));
    }
    #[inline] fn set_order(&mut self, order: i32) { self.push_op(StyleOp::Order(order)); }
    #[inline]
    fn set_grid_template_columns(&mut self, tpl: GridTemplate) {
        match tpl {
            GridTemplate::None => self.push_op(StyleOp::GridColsNone),
            GridTemplate::Subgrid => self.push_op(StyleOp::GridColsSubgrid),
            GridTemplate::RepeatEqual(n) => self.push_op(StyleOp::GridColsRepeat(n)),
            GridTemplate::Tracks { tracks, len } => {
                self.push_op(StyleOp::GridColsResetTracks);
                for &tr in tracks.iter().take(len as usize) {
                    self.push_op(StyleOp::GridColsPushTrack(tr));
                }
            }
        }
    }
    #[inline]
    fn set_grid_template_rows(&mut self, tpl: GridTemplate) {
        match tpl {
            GridTemplate::None => self.push_op(StyleOp::GridRowsNone),
            GridTemplate::Subgrid => self.push_op(StyleOp::GridRowsSubgrid),
            GridTemplate::RepeatEqual(n) => self.push_op(StyleOp::GridRowsRepeat(n)),
            GridTemplate::Tracks { tracks, len } => {
                self.push_op(StyleOp::GridRowsResetTracks);
                for &tr in tracks.iter().take(len as usize) {
                    self.push_op(StyleOp::GridRowsPushTrack(tr));
                }
            }
        }
    }
    #[inline]
    fn set_grid_col(&mut self, start: Option<GridLine>, end: Option<GridLine>) {
        if let Some(s) = start { self.push_op(StyleOp::GridColStart(s)); }
        if let Some(e) = end { self.push_op(StyleOp::GridColEnd(e)); }
    }
    #[inline]
    fn set_grid_row(&mut self, start: Option<GridLine>, end: Option<GridLine>) {
        if let Some(s) = start { self.push_op(StyleOp::GridRowStart(s)); }
        if let Some(e) = end { self.push_op(StyleOp::GridRowEnd(e)); }
    }
    #[inline] fn set_grid_auto_flow(&mut self, flow: GridAutoFlow) { self.push_op(StyleOp::GridAutoFlow(flow)); }
    #[inline] fn set_grid_auto_columns(&mut self, track: GridTrack) { self.push_op(StyleOp::GridAutoColumns(CompactGridTrack::from_track(track))); }
    #[inline] fn set_grid_auto_rows(&mut self, track: GridTrack) { self.push_op(StyleOp::GridAutoRows(CompactGridTrack::from_track(track))); }
    #[inline] fn set_justify_content(&mut self, j: JustifyContent) { self.push_op(StyleOp::JustifyContent(j)); }
    #[inline] fn set_justify_items(&mut self, ji: JustifyItems) { self.push_op(StyleOp::JustifyItems(ji)); }
    #[inline] fn set_justify_self(&mut self, js: JustifySelf) { self.push_op(StyleOp::JustifySelf(js)); }
    #[inline] fn set_align_content(&mut self, ac: AlignContent) { self.push_op(StyleOp::AlignContent(ac)); }
    #[inline] fn set_align_items(&mut self, a: AlignItems) { self.push_op(StyleOp::AlignItems(a)); }
    #[inline] fn set_align_self(&mut self, aself: AlignSelf) { self.push_op(StyleOp::AlignSelf(aself)); }
    #[inline]
    fn set_overflow(&mut self, x: Option<Overflow>, y: Option<Overflow>) {
        if let Some(v) = x { self.push_op(StyleOp::OverflowX(v)); }
        if let Some(v) = y { self.push_op(StyleOp::OverflowY(v)); }
    }
    #[inline]
    fn set_overscroll(&mut self, x: Option<OverscrollBehavior>, y: Option<OverscrollBehavior>) {
        if let Some(v) = x { self.push_op(StyleOp::OverscrollX(v)); }
        if let Some(v) = y { self.push_op(StyleOp::OverscrollY(v)); }
    }
    #[inline] fn set_position(&mut self, p: Position) { self.push_op(StyleOp::Position(p)); }
    #[inline]
    fn set_pos(
        &mut self,
        t: Option<IssOffset>,
        r: Option<IssOffset>,
        b: Option<IssOffset>,
        l: Option<IssOffset>,
    ) {
        if let Some(v) = t { self.push_op(StyleOp::PosTop(v)); }
        if let Some(v) = r { self.push_op(StyleOp::PosRight(v)); }
        if let Some(v) = b { self.push_op(StyleOp::PosBottom(v)); }
        if let Some(v) = l { self.push_op(StyleOp::PosLeft(v)); }
    }
    #[inline] fn set_inset_inline_start(&mut self, v: IssOffset) { self.push_op(StyleOp::InsetInlineStart(v)); }
    #[inline] fn set_inset_inline_end(&mut self, v: IssOffset) { self.push_op(StyleOp::InsetInlineEnd(v)); }
    #[inline] fn set_z_index(&mut self, z: ZIndex) { self.push_op(StyleOp::ZIndex(z)); }
    #[inline] fn set_bg(&mut self, c: IssColor) { self.push_op(StyleOp::Bg(c)); }
    #[inline] fn set_bg_color_keyword(&mut self, kw: BgColorKeyword) { self.push_op(StyleOp::BgColorKeyword(kw)); }
    #[inline] fn set_bg_attachment(&mut self, a: BgAttachment) { self.push_op(StyleOp::BgAttachment(a)); }
    #[inline] fn set_bg_clip(&mut self, c: BgClip) { self.push_op(StyleOp::BgClip(c)); }
    #[inline] fn set_bg_origin(&mut self, o: BgOrigin) { self.push_op(StyleOp::BgOrigin(o)); }
    #[inline] fn set_bg_position_preset(&mut self, p: BgPositionPreset) { self.push_op(StyleOp::BgPositionPreset(p)); }
    #[inline] fn set_bg_position_coords(&mut self, x: BgCoord, y: BgCoord) {
        self.push_op(StyleOp::BgPosX(x));
        self.push_op(StyleOp::BgPosY(y));
    }
    #[inline] fn set_bg_repeat(&mut self, r: BgRepeat) { self.push_op(StyleOp::BgRepeat(r)); }
    #[inline] fn set_bg_size_preset(&mut self, p: BgSizePreset) { self.push_op(StyleOp::BgSizePreset(p)); }
    #[inline] fn set_bg_size_custom(&mut self, w: BgSizeDim, h: BgSizeDim) {
        self.push_op(StyleOp::BgSizeX(w));
        self.push_op(StyleOp::BgSizeY(h));
    }
    #[inline] fn set_bg_image_none(&mut self) { self.push_op(StyleOp::BgImageNone); }
    #[inline] fn set_bg_linear_dir(&mut self, d: GradientDirection) { self.push_op(StyleOp::BgLinearDir(d)); }
    #[inline] fn set_bg_linear_angle(&mut self, deg: f32) { self.push_op(StyleOp::BgLinearAngle(deg)); }
    #[inline] fn set_bg_radial(&mut self) { self.push_op(StyleOp::BgRadial); }
    #[inline] fn set_bg_radial_shape(&mut self, s: RadialShape) { self.push_op(StyleOp::BgRadialShape(s)); }
    #[inline] fn set_bg_radial_extent(&mut self, e: RadialExtent) { self.push_op(StyleOp::BgRadialExtent(e)); }
    #[inline] fn set_bg_grad_at(&mut self, x: BgCoord, y: BgCoord) {
        self.push_op(StyleOp::BgGradAtX(x));
        self.push_op(StyleOp::BgGradAtY(y));
    }
    #[inline] fn set_bg_conic(&mut self, deg: f32) { self.push_op(StyleOp::BgConic(deg)); }
    #[inline] fn set_bg_interp(&mut self, i: GradientInterp) { self.push_op(StyleOp::BgInterp(i)); }
    #[inline] fn set_bg_from_color(&mut self, c: IssColor) { self.push_op(StyleOp::BgFromColor(c)); }
    #[inline] fn set_bg_from_color_keyword(&mut self, kw: BgColorKeyword) { self.push_op(StyleOp::BgFromColorKeyword(kw)); }
    #[inline] fn set_bg_from_pos(&mut self, p: f32) { self.push_op(StyleOp::BgFromPos(p)); }
    #[inline] fn set_bg_via_color(&mut self, c: IssColor) { self.push_op(StyleOp::BgViaColor(c)); }
    #[inline] fn set_bg_via_color_keyword(&mut self, kw: BgColorKeyword) { self.push_op(StyleOp::BgViaColorKeyword(kw)); }
    #[inline] fn set_bg_via_pos(&mut self, p: f32) { self.push_op(StyleOp::BgViaPos(p)); }
    #[inline] fn set_bg_via_none(&mut self) { self.push_op(StyleOp::BgViaNone); }
    #[inline] fn set_bg_to_color(&mut self, c: IssColor) { self.push_op(StyleOp::BgToColor(c)); }
    #[inline] fn set_bg_to_color_keyword(&mut self, kw: BgColorKeyword) { self.push_op(StyleOp::BgToColorKeyword(kw)); }
    #[inline] fn set_bg_to_pos(&mut self, p: f32) { self.push_op(StyleOp::BgToPos(p)); }
    #[inline]
    fn set_bg_image_str(&mut self, value: &str) {
        self.push_op(StyleOp::BgImageStrReset);
        for chunk in value.as_bytes().chunks(10) {
            let mut bytes = [0u8; 10];
            bytes[..chunk.len()].copy_from_slice(chunk);
            self.push_op(StyleOp::BgImageStrChunk {
                len: chunk.len() as u8,
                bytes,
            });
        }
    }
    #[inline] fn set_opacity(&mut self, op: f32) { self.push_op(StyleOp::Opacity(op)); }
    #[inline]
    fn set_border_widths(&mut self, t: Option<f32>, r: Option<f32>, b: Option<f32>, l: Option<f32>) {
        if let (Some(tv), Some(rv), Some(bv), Some(lv)) = (t, r, b, l) {
            if tv == rv && rv == bv && bv == lv {
                self.push_op(StyleOp::BorderWidth { mask: 0b1111, px: tv });
                return;
            }
        }
        if let (Some(tv), None, Some(bv), None) = (t, r, b, l) {
            if tv == bv {
                self.push_op(StyleOp::BorderWidth { mask: 0b0101, px: tv });
                return;
            }
        }
        if let (None, Some(rv), None, Some(lv)) = (t, r, b, l) {
            if rv == lv {
                self.push_op(StyleOp::BorderWidth { mask: 0b1010, px: rv });
                return;
            }
        }
        if let Some(v) = t { self.push_op(StyleOp::BorderWidth { mask: 0b0001, px: v }); }
        if let Some(v) = r { self.push_op(StyleOp::BorderWidth { mask: 0b0010, px: v }); }
        if let Some(v) = b { self.push_op(StyleOp::BorderWidth { mask: 0b0100, px: v }); }
        if let Some(v) = l { self.push_op(StyleOp::BorderWidth { mask: 0b1000, px: v }); }
    }
    #[inline]
    fn set_border_width_logical(&mut self, mask: u8, px: f32) {
        self.push_op(StyleOp::BorderWidthLogical { mask, px });
    }
    #[inline] fn set_border_color(&mut self, c: IssColor) { self.push_op(StyleOp::BorderColor(c)); }
    #[inline] fn set_border_side_color(&mut self, mask: u8, color: IssColor) {
        self.push_op(StyleOp::BorderSideColor { mask, color });
    }
    #[inline] fn set_border_side_color_logical(&mut self, mask: u8, color: IssColor) {
        self.push_op(StyleOp::BorderSideColorLogical { mask, color });
    }
    #[inline] fn set_border_side_color_keyword(&mut self, mask: u8, kw: BorderColorKeyword) {
        self.push_op(StyleOp::BorderSideColorKeyword { mask, kw });
    }
    #[inline] fn set_border_side_color_keyword_logical(&mut self, mask: u8, kw: BorderColorKeyword) {
        self.push_op(StyleOp::BorderSideColorKeywordLogical { mask, kw });
    }
    #[inline] fn set_border_color_keyword(&mut self, kw: BorderColorKeyword) {
        self.push_op(StyleOp::BorderColorKeyword(kw));
    }
    #[inline] fn set_border_style(&mut self, s: BorderStyle) { self.push_op(StyleOp::BorderStyle(s)); }
    #[inline]
    fn set_border_radius_corners(&mut self, corners: [Option<f32>; 4]) {
        let mut mask = 0u8;
        let mut first_val: Option<f32> = None;
        let mut same = true;
        for (i, &opt) in corners.iter().enumerate() {
            if let Some(v) = opt {
                mask |= 1u8 << i;
                match first_val {
                    None => first_val = Some(v),
                    Some(fv) if (fv - v).abs() > 1e-5 => same = false,
                    _ => {}
                }
            }
        }
        if mask == 0 {
            return;
        }
        if same {
            if let Some(px) = first_val {
                self.push_op(StyleOp::BorderRadius { mask, px });
                return;
            }
        }
        for (i, &opt) in corners.iter().enumerate() {
            if let Some(px) = opt {
                self.push_op(StyleOp::BorderRadius { mask: 1u8 << i, px });
            }
        }
    }
    #[inline]
    fn set_border_radius_logical_corners(&mut self, corners: [Option<f32>; 4]) {
        let mut mask = 0u8;
        let mut first_val: Option<f32> = None;
        let mut same = true;
        for (i, &opt) in corners.iter().enumerate() {
            if let Some(v) = opt {
                mask |= 1u8 << i;
                match first_val {
                    None => first_val = Some(v),
                    Some(fv) if (fv - v).abs() > 1e-5 => same = false,
                    _ => {}
                }
            }
        }
        if mask == 0 {
            return;
        }
        if same {
            if let Some(px) = first_val {
                self.push_op(StyleOp::BorderRadiusLogical { mask, px });
                return;
            }
        }
        for (i, &opt) in corners.iter().enumerate() {
            if let Some(px) = opt {
                self.push_op(StyleOp::BorderRadiusLogical { mask: 1u8 << i, px });
            }
        }
    }
    #[inline] fn set_ring_width(&mut self, w: f32) { self.push_op(StyleOp::RingWidth(w)); }
    #[inline] fn set_ring_color(&mut self, c: IssColor) { self.push_op(StyleOp::RingColor(c)); }
    #[inline] fn set_divide_x(&mut self, w: f32) { self.push_op(StyleOp::DivideX(w)); }
    #[inline] fn set_divide_y(&mut self, w: f32) { self.push_op(StyleOp::DivideY(w)); }
    #[inline] fn set_divide_color(&mut self, c: IssColor) { self.push_op(StyleOp::DivideColor(c)); }
    #[inline] fn set_divide_color_keyword(&mut self, kw: BorderColorKeyword) { self.push_op(StyleOp::DivideColorKeyword(kw)); }
    #[inline] fn set_divide_style(&mut self, s: BorderStyle) { self.push_op(StyleOp::DivideStyle(s)); }
    #[inline] fn set_divide_x_reverse(&mut self) { self.push_op(StyleOp::DivideXReverse); }
    #[inline] fn set_divide_y_reverse(&mut self) { self.push_op(StyleOp::DivideYReverse); }
    #[inline] fn set_outline_width(&mut self, w: f32) { self.push_op(StyleOp::OutlineWidth(w)); }
    #[inline] fn set_outline_color(&mut self, c: OutlineColor) { self.push_op(StyleOp::OutlineColor(c)); }
    #[inline] fn set_outline_style(&mut self, s: OutlineStyle) { self.push_op(StyleOp::OutlineStyle(s)); }
    #[inline] fn set_outline_offset(&mut self, px: f32) { self.push_op(StyleOp::OutlineOffset(px)); }
    #[inline]
    fn set_font_size(&mut self, sz: f32, paired_lh: Option<f32>) {
        self.push_op(StyleOp::FontSize {
            px: sz,
            paired_lh_idx: encode_paired_line_height(paired_lh),
        });
    }
    #[inline] fn set_line_height(&mut self, lh: LineHeight) { self.push_op(StyleOp::LineHeight(lh)); }
    #[inline] fn set_font_weight(&mut self, fw: FontWeight) { self.push_op(StyleOp::FontWeight(fw)); }
    #[inline] fn set_font_family(&mut self, ff: FontFamily) { self.push_op(StyleOp::FontFamily(ff)); }
    #[inline] fn set_font_style(&mut self, fs: FontStyle) { self.push_op(StyleOp::FontStyle(fs)); }
    #[inline] fn set_font_smoothing(&mut self, fs: FontSmoothing) { self.push_op(StyleOp::FontSmoothing(fs)); }
    #[inline] fn set_font_stretch(&mut self, fs: FontStretch) { self.push_op(StyleOp::FontStretch(fs)); }
    #[inline] fn set_font_variant_numeric(&mut self, fvn: FontVariantNumeric) { self.push_op(StyleOp::FontVariantNumeric(fvn)); }
    #[inline] fn set_letter_spacing(&mut self, ls: LetterSpacing) { self.push_op(StyleOp::LetterSpacing(ls)); }
    #[inline] fn set_line_clamp(&mut self, lc: LineClamp) { self.push_op(StyleOp::LineClamp(lc)); }
    #[inline] fn set_list_style_type(&mut self, lst: ListStyleType) { self.push_op(StyleOp::ListStyleType(lst)); }
    #[inline] fn set_list_style_position(&mut self, lsp: ListStylePosition) { self.push_op(StyleOp::ListStylePosition(lsp)); }
    #[inline] fn set_list_style_image(&mut self, lsi: ListStyleImage) { self.push_op(StyleOp::ListStyleImage(lsi)); }
    #[inline] fn set_text_color(&mut self, c: IssColor) { self.push_op(StyleOp::TextColor(c)); }
    #[inline] fn set_text_color_keyword(&mut self, kw: TextColorKeyword) { self.push_op(StyleOp::TextColorKeyword(kw)); }
    #[inline] fn set_text_align(&mut self, ta: TextAlign) { self.push_op(StyleOp::TextAlign(ta)); }
    #[inline] fn set_decoration_line(&mut self, line: TextDecorationLine) { self.push_op(StyleOp::TextDecorationLine(line)); }
    #[inline] fn set_decoration_color(&mut self, c: DecorationColor) { self.push_op(StyleOp::TextDecorationColor(c)); }
    #[inline] fn set_decoration_style(&mut self, s: TextDecorationStyle) { self.push_op(StyleOp::TextDecorationStyle(s)); }
    #[inline] fn set_decoration_thickness(&mut self, t: TextDecorationThickness) { self.push_op(StyleOp::TextDecorationThickness(t)); }
    #[inline] fn set_underline_offset(&mut self, uo: TextUnderlineOffset) { self.push_op(StyleOp::TextUnderlineOffset(uo)); }
    #[inline] fn set_text_transform(&mut self, tt: TextTransform) { self.push_op(StyleOp::TextTransform(tt)); }
    #[inline] fn set_text_overflow(&mut self, to: TextOverflow) { self.push_op(StyleOp::TextOverflow(to)); }
    #[inline] fn set_text_wrap(&mut self, tw: TextWrap) { self.push_op(StyleOp::TextWrap(tw)); }
    #[inline] fn set_text_indent(&mut self, px: f32) { self.push_op(StyleOp::TextIndent(px)); }
    #[inline] fn set_tab_size(&mut self, n: u8) { self.push_op(StyleOp::TabSize(n)); }
    #[inline] fn set_vertical_align(&mut self, va: VerticalAlign) { self.push_op(StyleOp::VerticalAlign(va)); }
    #[inline] fn set_white_space(&mut self, ws: WhiteSpace) { self.push_op(StyleOp::WhiteSpace(ws)); }
    #[inline]
    fn set_truncate(&mut self) {
        self.push_op_with_order(StyleOp::OverflowX(Overflow::Hidden), PropertyOrder::OVERFLOW_ALL);
        self.push_op_with_order(StyleOp::OverflowY(Overflow::Hidden), PropertyOrder::OVERFLOW_ALL);
        self.push_op(StyleOp::Truncate);
    }
    #[inline] fn set_word_break(&mut self, wb: WordBreak) { self.push_op(StyleOp::WordBreak(wb)); }
    #[inline] fn set_overflow_wrap(&mut self, ow: OverflowWrap) { self.push_op(StyleOp::OverflowWrap(ow)); }
    #[inline] fn set_hyphens(&mut self, h: Hyphens) { self.push_op(StyleOp::Hyphens(h)); }
    #[inline] fn set_content_value(&mut self, cv: ContentValue) { self.push_op(StyleOp::ContentValue(cv)); }
    #[inline]
    fn set_text_str(&mut self, slot: TextStrSlot, value: &str) {
        self.push_op(StyleOp::TextStrReset(slot));
        for chunk in value.as_bytes().chunks(10) {
            let mut bytes = [0u8; 10];
            bytes[..chunk.len()].copy_from_slice(chunk);
            self.push_op(StyleOp::TextStrChunk {
                slot,
                len: chunk.len() as u8,
                bytes,
            });
        }
    }
    #[inline] fn set_shadow(&mut self, sh: ShadowPreset) { self.push_op(StyleOp::Shadow(sh)); }
    #[inline] fn set_shadow_color(&mut self, c: ShadowColor) { self.push_op(StyleOp::ShadowColor(c)); }
    #[inline] fn set_shadow_alpha(&mut self, a: f32) { self.push_op(StyleOp::ShadowAlpha(a)); }
    #[inline] fn set_shadow_custom(&mut self, s: CompactShadow) { self.push_op(StyleOp::ShadowCustom(s)); }
    #[inline] fn set_inset_shadow(&mut self, sh: InsetShadowPreset) { self.push_op(StyleOp::InsetShadow(sh)); }
    #[inline] fn set_inset_shadow_color(&mut self, c: ShadowColor) { self.push_op(StyleOp::InsetShadowColor(c)); }
    #[inline] fn set_inset_shadow_alpha(&mut self, a: f32) { self.push_op(StyleOp::InsetShadowAlpha(a)); }
    #[inline] fn set_inset_shadow_custom(&mut self, s: CompactShadow) { self.push_op(StyleOp::InsetShadowCustom(s)); }
    #[inline] fn set_ring_inset(&mut self) { self.push_op(StyleOp::RingInset); }
    #[inline] fn set_ring_color_keyword(&mut self, kw: BorderColorKeyword) { self.push_op(StyleOp::RingColorKeyword(kw)); }
    #[inline] fn set_inset_ring_width(&mut self, w: f32) { self.push_op(StyleOp::InsetRingWidth(w)); }
    #[inline] fn set_inset_ring_color(&mut self, c: ShadowColor) { self.push_op(StyleOp::InsetRingColor(c)); }
    #[inline] fn set_text_shadow(&mut self, sh: TextShadowPreset) { self.push_op(StyleOp::TextShadow(sh)); }
    #[inline] fn set_text_shadow_color(&mut self, c: ShadowColor) { self.push_op(StyleOp::TextShadowColor(c)); }
    #[inline] fn set_text_shadow_alpha(&mut self, a: f32) { self.push_op(StyleOp::TextShadowAlpha(a)); }
    #[inline] fn set_text_shadow_custom(&mut self, s: CompactShadow) { self.push_op(StyleOp::TextShadowCustom(s)); }
    #[inline] fn set_mix_blend_mode(&mut self, m: MixBlendMode) { self.push_op(StyleOp::MixBlendMode(m)); }
    #[inline] fn set_bg_blend_mode(&mut self, m: BgBlendMode) { self.push_op(StyleOp::BgBlendMode(m)); }
    #[inline] fn set_mask_clip(&mut self, c: MaskClip) { self.push_op(StyleOp::MaskClip(c)); }
    #[inline] fn set_mask_composite(&mut self, c: MaskComposite) { self.push_op(StyleOp::MaskComposite(c)); }
    #[inline] fn set_mask_mode(&mut self, m: MaskMode) { self.push_op(StyleOp::MaskMode(m)); }
    #[inline] fn set_mask_origin(&mut self, o: MaskOrigin) { self.push_op(StyleOp::MaskOrigin(o)); }
    #[inline] fn set_mask_pos_preset(&mut self, p: BgPositionPreset) { self.push_op(StyleOp::MaskPosPreset(p)); }
    #[inline] fn set_mask_pos_coords(&mut self, x: BgCoord, y: BgCoord) {
        self.push_op(StyleOp::MaskPosX(x));
        self.push_op(StyleOp::MaskPosY(y));
    }
    #[inline] fn set_mask_repeat(&mut self, r: MaskRepeat) { self.push_op(StyleOp::MaskRepeat(r)); }
    #[inline] fn set_mask_size_preset(&mut self, p: BgSizePreset) { self.push_op(StyleOp::MaskSizePreset(p)); }
    #[inline] fn set_mask_size_custom(&mut self, w: BgSizeDim, h: BgSizeDim) {
        self.push_op(StyleOp::MaskSizeX(w));
        self.push_op(StyleOp::MaskSizeY(h));
    }
    #[inline] fn set_mask_type(&mut self, t: MaskType) { self.push_op(StyleOp::MaskType(t)); }
    #[inline] fn set_mask_none(&mut self) { self.push_op(StyleOp::MaskNone); }
    #[inline] fn set_mask_linear_angle(&mut self, deg: f32) { self.push_op(StyleOp::MaskLinearAngle(deg)); }
    #[inline] fn set_mask_radial(&mut self) { self.push_op(StyleOp::MaskRadial); }
    #[inline] fn set_mask_radial_shape(&mut self, s: RadialShape) { self.push_op(StyleOp::MaskRadialShape(s)); }
    #[inline] fn set_mask_radial_extent(&mut self, e: RadialExtent) { self.push_op(StyleOp::MaskRadialExtent(e)); }
    #[inline] fn set_mask_radial_at(&mut self, x: BgCoord, y: BgCoord) {
        self.push_op(StyleOp::MaskRadialAtX(x));
        self.push_op(StyleOp::MaskRadialAtY(y));
    }
    #[inline] fn set_mask_conic_angle(&mut self, deg: f32) { self.push_op(StyleOp::MaskConicAngle(deg)); }
    #[inline] fn set_mask_stop_color(&mut self, mask: u8, is_to: bool, color: IssColor) {
        self.push_op(StyleOp::MaskStopColor { mask, is_to, color });
    }
    #[inline] fn set_mask_stop_pos(&mut self, mask: u8, is_to: bool, is_px: bool, val: f32) {
        self.push_op(StyleOp::MaskStopPos { mask, is_to, is_px, val });
    }
    #[inline] fn set_filter_none(&mut self) { self.push_op(StyleOp::FilterNone); }
    #[inline] fn set_filter_blur(&mut self, px: f32) { self.push_op(StyleOp::FilterBlur(px)); }
    #[inline] fn set_filter_blur_none(&mut self) { self.push_op(StyleOp::FilterBlurNone); }
    #[inline] fn set_filter_brightness(&mut self, f: f32) { self.push_op(StyleOp::FilterBrightness(f)); }
    #[inline] fn set_filter_contrast(&mut self, f: f32) { self.push_op(StyleOp::FilterContrast(f)); }
    #[inline] fn set_filter_drop_shadow(&mut self, p: DropShadowPreset) { self.push_op(StyleOp::FilterDropShadow(p)); }
    #[inline] fn set_filter_drop_shadow_color(&mut self, c: ShadowColor) { self.push_op(StyleOp::FilterDropShadowColor(c)); }
    #[inline] fn set_filter_drop_shadow_alpha(&mut self, a: f32) { self.push_op(StyleOp::FilterDropShadowAlpha(a)); }
    #[inline] fn set_filter_drop_shadow_custom(&mut self, s: CompactShadow) { self.push_op(StyleOp::FilterDropShadowCustom(s)); }
    #[inline] fn set_filter_grayscale(&mut self, f: f32) { self.push_op(StyleOp::FilterGrayscale(f)); }
    #[inline] fn set_filter_hue_rotate(&mut self, deg: f32) { self.push_op(StyleOp::FilterHueRotate(deg)); }
    #[inline] fn set_filter_invert(&mut self, f: f32) { self.push_op(StyleOp::FilterInvert(f)); }
    #[inline] fn set_filter_saturate(&mut self, f: f32) { self.push_op(StyleOp::FilterSaturate(f)); }
    #[inline] fn set_filter_sepia(&mut self, f: f32) { self.push_op(StyleOp::FilterSepia(f)); }
    #[inline] fn set_backdrop_filter_none(&mut self) { self.push_op(StyleOp::BackdropFilterNone); }
    #[inline] fn set_backdrop_blur(&mut self, px: f32) { self.push_op(StyleOp::BackdropBlur(px)); }
    #[inline] fn set_backdrop_blur_none(&mut self) { self.push_op(StyleOp::BackdropBlurNone); }
    #[inline] fn set_backdrop_brightness(&mut self, f: f32) { self.push_op(StyleOp::BackdropBrightness(f)); }
    #[inline] fn set_backdrop_contrast(&mut self, f: f32) { self.push_op(StyleOp::BackdropContrast(f)); }
    #[inline] fn set_backdrop_grayscale(&mut self, f: f32) { self.push_op(StyleOp::BackdropGrayscale(f)); }
    #[inline] fn set_backdrop_hue_rotate(&mut self, deg: f32) { self.push_op(StyleOp::BackdropHueRotate(deg)); }
    #[inline] fn set_backdrop_invert(&mut self, f: f32) { self.push_op(StyleOp::BackdropInvert(f)); }
    #[inline] fn set_backdrop_opacity(&mut self, f: f32) { self.push_op(StyleOp::BackdropOpacity(f)); }
    #[inline] fn set_backdrop_saturate(&mut self, f: f32) { self.push_op(StyleOp::BackdropSaturate(f)); }
    #[inline] fn set_backdrop_sepia(&mut self, f: f32) { self.push_op(StyleOp::BackdropSepia(f)); }
    #[inline]
    fn apply_glass(&mut self, preset: &str) -> bool {
        apply_glass_preset_sink(self, preset)
    }
}

impl StyleSink for IssStyle {
    #[inline]
    fn push_op(&mut self, op: StyleOp) {
        self.push_op_with_order(op, op.property_order());
    }

    #[inline]
    fn push_op_with_order(&mut self, op: StyleOp, po: PropertyOrder) {
        self.decls
            .push_op_fluent(VariantKey::BASE, SelectorChain::EMPTY, op, Some(po));
        let eff_dir = if self.decls.resolved_rtl() {
            crate::style::IssDirection::Rtl
        } else {
            crate::style::IssDirection::Ltr
        };
        if self.decls.has_base_important_decls() {
            crate::style::evaluate_base_from_decls(self, eff_dir);
            self.recompute_features();
        } else {
            self.apply_op_dir(op, eff_dir);
            self.recompute_features();
        }
    }

    #[inline]
    fn push_variant_op(&mut self, key: VariantKey, op: StyleOp) {
        self.decls.push_op_fluent(key, SelectorChain::EMPTY, op, None);
        self.recompute_features();
    }

    #[inline]
    fn push_theme_binding(&mut self, binding: ThemeVarBinding) {
        let payload = crate::style::ThemeVarPayload::from_binding(&binding);
        self.decls
            .push_theme_var_fluent(binding.key, binding.chain, payload);
        self.recompute_features();
    }
}

/// Reusable per-token op collector so `parse_classes` derives canonical [`PropertyOrder`]
/// directly from emitted [`StyleOp`] / [`ThemeVarBinding`] IR (zero string-prefix heuristics).
struct TokenCollector {
    ops: Vec<StyleOp>,
    sub_variants: Vec<(VariantKey, StyleOp)>,
    theme_bindings: Vec<ThemeVarBinding>,
}

impl TokenCollector {
    #[inline]
    fn new() -> Self {
        Self {
            ops: Vec::with_capacity(4),
            sub_variants: Vec::new(),
            theme_bindings: Vec::new(),
        }
    }

    #[inline]
    fn clear(&mut self) {
        self.ops.clear();
        self.sub_variants.clear();
        self.theme_bindings.clear();
    }
}

impl StyleSink for TokenCollector {
    #[inline]
    fn push_op(&mut self, op: StyleOp) {
        self.ops.push(op);
    }

    #[inline]
    fn push_variant_op(&mut self, key: VariantKey, op: StyleOp) {
        self.sub_variants.push((key, op));
    }

    #[inline]
    fn push_theme_binding(&mut self, binding: ThemeVarBinding) {
        self.theme_bindings.push(binding);
    }
}

/// Parses a whitespace-separated list of Tailwind CSS v4 utility classes into an [`IssStyle`].
///
/// Supports both Tailwind v4 trailing `!` (`bg-red-500!`, `md:p-4!`) and Tailwind v3 leading `!`
/// (`!bg-red-500`, `md:!p-4`) important modifiers, canonical Tailwind v4 [`PropertyOrder`]
/// shorthand-before-longhand cascade ordering, stacked responsive/dark/interactive/group/peer/
/// structural/child/relational variants across all 15 Tailwind CSS v4 sections, and bracket-safe
/// arbitrary values.
pub fn parse_classes(input: &str) -> Result<IssStyle, ParseError> {
    parse_classes_inner(input, None)
}

/// Parses Tailwind CSS v4 utility classes while recognizing custom `@theme` tokens registered on
/// `theme` (e.g. `bg-frost-shell`, `text-ink`, `border-hair`, `rounded-window`,
/// `shadow-window-frost`, `inset-shadow-edge-frost`, `backdrop-blur-frost`, `ease-out-quint`,
/// `animate-fade-up`, `text-meta`, `tracking-ui`), emitting dynamic [`ThemeVarBinding`]s.
pub fn parse_classes_with_theme(
    input: &str,
    theme: &crate::theme::IssTheme,
) -> Result<IssStyle, ParseError> {
    parse_classes_inner(input, Some(theme))
}

fn parse_classes_inner(
    input: &str,
    theme: Option<&crate::theme::IssTheme>,
) -> Result<IssStyle, ParseError> {
    let mut style = IssStyle::EMPTY;
    let mut set = crate::style::OwnedDeclSet::default();
    let mut collector = TokenCollector::new();

    for token in input.split_whitespace() {
        let (key, chain, util, important) = parse_token_header(token)?;

        if key == VariantKey::BASE && chain.is_empty() && !important {
            let mut probe = SelectorMarkers::EMPTY;
            if selectors::try_apply_selector_marker(&mut probe, util) {
                set.markers.merge(&probe);
                continue;
            }
        }

        collector.clear();
        if let Some(name) = util.strip_prefix("@container/") {
            if !name.is_empty()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                collector.push_op(StyleOp::ContainerType(ContainerType::InlineSize));
                collector.set_text_str(TextStrSlot::ContainerName, name);
            } else {
                return Err(ParseError::unknown(token));
            }
        } else if let Err(err) = apply_base_token(&mut collector, util, token) {
            if let Some(th) = theme {
                collector.clear();
                if !theme_vars::try_apply_named_theme_token(&mut collector, util, token, th)? {
                    return Err(err);
                }
            } else {
                return Err(err);
            }
        }

        let shorthand_override = PropertyOrder::shorthand_override_for_token_ops(&collector.ops);
        let eff_key = if important {
            key.union(VariantKey::IMPORTANT)
        } else {
            key
        };
        let chain_idx = set.intern_chain(chain);

        let is_truncate_bundle = matches!(
            collector.ops.as_slice(),
            [
                StyleOp::OverflowX(Overflow::Hidden),
                StyleOp::OverflowY(Overflow::Hidden),
                StyleOp::Truncate,
            ]
        );
        for &op in &collector.ops {
            let po = if is_truncate_bundle && !matches!(op, StyleOp::Truncate) {
                PropertyOrder::OVERFLOW_ALL
            } else {
                shorthand_override.unwrap_or_else(|| op.property_order())
            };
            let src = set.next_source_order;
            set.next_source_order = src.saturating_add(1);
            let cascade = crate::style::CascadeKey::from_variant(eff_key, &chain, po, src);
            set.decls
                .push(crate::style::Decl::concrete(eff_key, chain_idx, cascade, op));
        }
        for &(sub_key, op) in &collector.sub_variants {
            let combined_key = eff_key.union(sub_key);
            let src = set.next_source_order;
            set.next_source_order = src.saturating_add(1);
            let cascade = crate::style::CascadeKey::from_variant(
                combined_key,
                &chain,
                op.property_order(),
                src,
            );
            set.decls
                .push(crate::style::Decl::concrete(combined_key, chain_idx, cascade, op));
        }
        let theme_shorthand_override =
            PropertyOrder::shorthand_override_for_theme_bindings(&collector.theme_bindings);
        for &binding in &collector.theme_bindings {
            let payload = crate::style::ThemeVarPayload::from_binding(&binding);
            let theme_idx = set.intern_theme_var(payload);
            let po = theme_shorthand_override.unwrap_or_else(|| payload.property_order());
            let src = set.next_source_order;
            set.next_source_order = src.saturating_add(1);
            let cascade = crate::style::CascadeKey::from_variant(
                eff_key,
                &chain,
                po,
                src,
            );
            set.decls
                .push(crate::style::Decl::theme_var(eff_key, chain_idx, theme_idx, cascade));
        }
    }

    set.sort_canonical();

    for d in &set.decls {
        if d.is_base() && !d.is_theme_var() {
            style.apply_op_dir(d.op, crate::style::IssDirection::Ltr);
        }
    }

    if !set.decls.is_empty() || !set.markers.is_empty() {
        style.decls = crate::style::DeclStorage::Owned(Box::new(set));
    }

    style.recompute_features();
    Ok(style)
}

pub(super) fn parse_variant_prefix(prefix: &str) -> Option<VariantKey> {
    match prefix {
        "sm" => Some(VariantKey::SM),
        "md" => Some(VariantKey::MD),
        "lg" => Some(VariantKey::LG),
        "xl" => Some(VariantKey::XL),
        "2xl" => Some(VariantKey::XXL),
        "dark" => Some(VariantKey::DARK),
        "hover" => Some(VariantKey::HOVER),
        "active" => Some(VariantKey::ACTIVE),
        "focus" => Some(VariantKey::FOCUS),
        "focus-visible" => Some(VariantKey::FOCUS_VISIBLE),
        "disabled" => Some(VariantKey::DISABLED),
        _ => None,
    }
}

pub(super) fn is_known_variant_prefix(prefix: &str) -> bool {
    parse_variant_prefix(prefix).is_some()
        || selectors::parse_extended_variant_prefix(prefix).is_some()
}

fn parse_token_header(
    raw_token: &str,
) -> Result<(VariantKey, SelectorChain, &str, bool), ParseError> {
    let mut key = VariantKey::BASE;
    let mut chain = SelectorChain::EMPTY;
    let mut rest = raw_token;
    let mut variant_budget = ParseBudget::with_fuel(MAX_VARIANT_STEPS);

    while let Some((prefix, next)) = split_variant_colon(rest) {
        if variant_budget.tick().is_none() {
            return Err(ParseError::invalid(
                raw_token,
                "too many stacked variant prefixes",
            ));
        }
        if next.is_empty() {
            return Err(ParseError::unknown(raw_token));
        }
        if let Some(flag) = parse_variant_prefix(prefix) {
            // Interactive state variants and `dark:` AFTER `*:` or `**:` target the child/descendant
            // element (e.g. `*:hover:text-white`, `*:dark:bg-slate-900`), whereas before `*:` they
            // target the parent (`hover:*:text-white`, `dark:*:bg-slate-900`).
            if (chain.contains_direct_child() || chain.contains_all_descendants())
                && ((flag.0 & VariantKey::STATE_MASK) != 0 || flag == VariantKey::DARK)
            {
                let st = match prefix {
                    "hover" => crate::style::SimpleState::Hover,
                    "active" => crate::style::SimpleState::Active,
                    "focus" => crate::style::SimpleState::Focus,
                    "focus-visible" => crate::style::SimpleState::FocusVisible,
                    "disabled" => crate::style::SimpleState::Disabled,
                    "dark" => crate::style::SimpleState::Dark,
                    _ => return Err(ParseError::unknown(raw_token)),
                };
                let Some(next_chain) = chain.push(crate::style::SelectorAtom::SelfState(st)) else {
                    return Err(ParseError::invalid(
                        raw_token,
                        "too many stacked extended selector variants (max 4)",
                    ));
                };
                chain = next_chain;
            } else {
                if key.contains(flag) {
                    return Err(ParseError::unknown(raw_token));
                }
                key = key.union(flag);
            }
        } else if let Some(atom) = selectors::parse_extended_variant_prefix(prefix) {
            let Some(next_chain) = chain.push(atom) else {
                return Err(ParseError::invalid(
                    raw_token,
                    "too many stacked extended selector variants (max 4)",
                ));
            };
            chain = next_chain;
        } else {
            return Err(ParseError::unknown(raw_token));
        }
        rest = next;
    }

    // Tailwind v4 trailing `!` (`bg-red-500!`, `md:p-4!`) or v3 leading `!` (`!bg-red-500`, `md:!p-4`).
    let (important, util) = if let Some(stripped) = rest.strip_suffix('!') {
        if stripped.is_empty() || stripped.starts_with('!') || stripped.ends_with('!') {
            return Err(ParseError::unknown(raw_token));
        }
        (true, stripped)
    } else if let Some(stripped) = rest.strip_prefix('!') {
        if stripped.is_empty() || stripped.starts_with('!') || stripped.ends_with('!') {
            return Err(ParseError::unknown(raw_token));
        }
        (true, stripped)
    } else {
        (false, rest)
    };

    Ok((key, chain, util, important))
}

/// Applies ISS Desktop Extension glass presets (calibrated for `wgpu` linear-sRGB compositing).
pub(crate) fn apply_glass_preset_sink<T: StyleSink + ?Sized>(sink: &mut T, preset: &str) -> bool {
    match preset {
        "glass-sheet-dark" => {
            sink.push_op(StyleOp::Bg(IssColor::rgba(8, 10, 18, 143)));
            true
        }
        "glass-sheet-light" => {
            sink.push_op(StyleOp::Bg(IssColor::rgba(255, 255, 255, 6)));
            true
        }
        "glass-sidebar" => {
            sink.push_op(StyleOp::Bg(IssColor::rgba(4, 6, 14, 87)));
            sink.push_op(StyleOp::BorderRadius { mask: 0b1111, px: 16.0 });
            true
        }
        "glass-pane-dark" => {
            sink.push_op(StyleOp::Bg(IssColor::rgba(220, 228, 255, 8)));
            sink.push_op(StyleOp::BorderRadius { mask: 0b1111, px: 16.0 });
            true
        }
        "glass-pane-light" => {
            sink.push_op(StyleOp::Bg(IssColor::rgba(255, 255, 255, 29)));
            sink.push_op(StyleOp::BorderRadius { mask: 0b1111, px: 16.0 });
            true
        }
        "glass-card-dark" => {
            sink.push_op(StyleOp::Bg(IssColor::rgba(220, 228, 255, 10)));
            sink.push_op(StyleOp::BorderWidth { mask: 0b1111, px: 1.0 });
            sink.push_op(StyleOp::BorderColor(IssColor::rgba(255, 255, 255, 26)));
            sink.push_op(StyleOp::BorderRadius { mask: 0b1111, px: 12.0 });
            true
        }
        "glass-card-light" => {
            sink.push_op(StyleOp::Bg(IssColor::rgba(255, 255, 255, 36)));
            sink.push_op(StyleOp::BorderWidth { mask: 0b1111, px: 1.0 });
            sink.push_op(StyleOp::BorderColor(IssColor::rgba(20, 20, 26, 23)));
            sink.push_op(StyleOp::BorderRadius { mask: 0b1111, px: 12.0 });
            true
        }
        "glass-input-dark" => {
            sink.push_op(StyleOp::Bg(IssColor::rgba(6, 8, 14, 87)));
            sink.push_op(StyleOp::BorderWidth { mask: 0b1111, px: 1.0 });
            sink.push_op(StyleOp::BorderColor(IssColor::rgba(255, 255, 255, 36)));
            sink.push_op(StyleOp::BorderRadius { mask: 0b1111, px: 10.0 });
            sink.push_op(StyleOp::TextColor(IssColor::rgba(245, 245, 248, 255)));
            sink.push_variant_op(VariantKey::HOVER, StyleOp::Bg(IssColor::rgba(6, 8, 14, 107)));
            sink.push_variant_op(VariantKey::HOVER, StyleOp::BorderColor(IssColor::rgba(255, 255, 255, 56)));
            sink.push_variant_op(VariantKey::FOCUS, StyleOp::Bg(IssColor::rgba(6, 8, 14, 122)));
            sink.push_variant_op(VariantKey::FOCUS, StyleOp::BorderWidth { mask: 0b1111, px: 1.25 });
            sink.push_variant_op(VariantKey::FOCUS, StyleOp::BorderColor(IssColor::rgba(245, 224, 39, 166)));
            sink.push_variant_op(VariantKey::DISABLED, StyleOp::Bg(IssColor::rgba(6, 8, 14, 56)));
            sink.push_variant_op(VariantKey::DISABLED, StyleOp::BorderColor(IssColor::rgba(255, 255, 255, 20)));
            true
        }
        "glass-input-light" => {
            sink.push_op(StyleOp::Bg(IssColor::rgba(255, 255, 255, 46)));
            sink.push_op(StyleOp::BorderWidth { mask: 0b1111, px: 1.0 });
            sink.push_op(StyleOp::BorderColor(IssColor::rgba(20, 20, 26, 31)));
            sink.push_op(StyleOp::BorderRadius { mask: 0b1111, px: 10.0 });
            sink.push_op(StyleOp::TextColor(IssColor::rgba(20, 20, 26, 255)));
            sink.push_variant_op(VariantKey::HOVER, StyleOp::Bg(IssColor::rgba(255, 255, 255, 71)));
            sink.push_variant_op(VariantKey::HOVER, StyleOp::BorderColor(IssColor::rgba(20, 20, 26, 46)));
            sink.push_variant_op(VariantKey::FOCUS, StyleOp::Bg(IssColor::rgba(255, 255, 255, 92)));
            sink.push_variant_op(VariantKey::FOCUS, StyleOp::BorderColor(IssColor::rgba(20, 20, 26, 66)));
            sink.push_variant_op(VariantKey::DISABLED, StyleOp::Bg(IssColor::rgba(255, 255, 255, 31)));
            sink.push_variant_op(VariantKey::DISABLED, StyleOp::BorderColor(IssColor::rgba(20, 20, 26, 20)));
            true
        }
        _ => false,
    }
}

fn apply_base_token<T: StyleSink>(
    style: &mut T,
    token: &str,
    raw_token: &str,
) -> Result<(), ParseError> {
    if token.starts_with('[')
        && token.ends_with(']')
        && arbitrary_props::try_apply_arbitrary_property(style, token, raw_token)?
    {
        return Ok(());
    }

    if (token.contains("(--")
        || token.contains("var(--")
        || token.contains(":--")
        || token.contains('['))
        && theme_vars::try_apply_theme_var_token(style, token, raw_token)?
    {
        return Ok(());
    }

    if style.apply_glass(token) {
        return Ok(());
    }

    if keywords_layout::try_apply_layout_keyword(style, token) {
        return Ok(());
    }

    if keywords_visual::try_apply_visual_keyword(style, token) {
        return Ok(());
    }

    if layout::try_apply_layout_grid_prefix(style, token, raw_token)? {
        return Ok(());
    }

    let (neg_offset, pos_tok) = match token.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, token),
    };

    if visual::try_apply_signed_effects_and_bg_prefix(style, token, pos_tok, neg_offset, raw_token)? {
        return Ok(());
    }

    if layout::try_apply_spacing_sizing_offset_prefix(style, token, pos_tok, neg_offset, raw_token)? {
        return Ok(());
    }

    if visual::try_apply_bg_border_outline_prefix(style, token, raw_token)? {
        return Ok(());
    }

    if typography::try_apply_typography_prefix(style, token, raw_token)? {
        return Ok(());
    }

    if filters::try_apply_filter_token(style, token, raw_token)? {
        return Ok(());
    }

    if transforms::try_apply_table_transform_token(style, token, raw_token)? {
        return Ok(());
    }

    if motion::try_apply_motion_svg_a11y_token(style, token, raw_token)? {
        return Ok(());
    }

    if interactivity::try_apply_interactivity_token(style, token, raw_token)? {
        return Ok(());
    }

    Err(ParseError::unknown(raw_token))
}
