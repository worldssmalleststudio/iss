//! Core [`StyleOp`] application for hot layout, spacing, sizing, background, border, and typography ops.

use crate::color::IssColor;
use super::*;

impl IssStyle {
    /// Applies one single-schema [`StyleOp`] and updates `hot.features`.
    #[inline]
    pub fn apply_op(&mut self, op: StyleOp) {
        self.apply_op_raw(op);
        self.recompute_features();
    }

    /// Pushes an unconditional base [`StyleOp`] into `self.decls` AND applies it to the
    /// hot/cold snapshot, keeping `decls` and snapshot in sync for cascade resolution.
    #[inline]
    pub fn push_base_op(&mut self, op: StyleOp) {
        let dir = if self.decls.resolved_rtl() {
            IssDirection::Rtl
        } else {
            IssDirection::Ltr
        };
        self.decls
            .push_op(VariantKey::BASE, SelectorChain::EMPTY, op, None);
        self.apply_op_dir(op, dir);
        self.recompute_features();
    }

    /// Applies one single-schema [`StyleOp`] in LTR direction without recomputing `hot.features`
    /// (batch callers must invoke [`Self::recompute_features`] once after all ops are applied).
    #[inline]
    pub(crate) fn apply_op_raw(&mut self, op: StyleOp) {
        self.apply_op_dir(op, IssDirection::Ltr);
    }

    /// Applies one single-schema [`StyleOp`] directly for writing direction `dir` (LTR or RTL),
    /// routing logical inline/corner properties directly to physical edges without bitmasks.
    pub(crate) fn apply_op_dir(&mut self, op: StyleOp, dir: IssDirection) {
        match op {
            StyleOp::Pad { mask, px } => {
                Sides::apply_opt_f32_mask(&mut self.hot.pad, mask, px);
            }
            StyleOp::PadLogical { mask, px } => {
                let (start_idx, end_idx) = if dir.is_rtl() { (1, 3) } else { (3, 1) };
                let v = OptF32::some(px);
                if (mask & 1) != 0 {
                    self.hot.pad[start_idx] = v;
                }
                if (mask & 2) != 0 {
                    self.hot.pad[end_idx] = v;
                }
            }
            StyleOp::Margin { mask, px } => {
                let v = OptF32::some(px);
                let mut auto_mask = self.hot.flags.margin_auto_mask();
                if (mask & 1) != 0 { self.hot.margin[0] = v; auto_mask &= !1; }
                if (mask & 2) != 0 { self.hot.margin[1] = v; auto_mask &= !2; }
                if (mask & 4) != 0 { self.hot.margin[2] = v; auto_mask &= !4; }
                if (mask & 8) != 0 { self.hot.margin[3] = v; auto_mask &= !8; }
                self.hot.flags.set_margin_auto_mask(auto_mask);
            }
            StyleOp::MarginLogical { mask, px } => {
                let (start_idx, start_bit, end_idx, end_bit) = if dir.is_rtl() {
                    (1, 2u8, 3, 8u8)
                } else {
                    (3, 8u8, 1, 2u8)
                };
                let v = OptF32::some(px);
                let mut auto_mask = self.hot.flags.margin_auto_mask();
                if (mask & 1) != 0 {
                    self.hot.margin[start_idx] = v;
                    auto_mask &= !start_bit;
                }
                if (mask & 2) != 0 {
                    self.hot.margin[end_idx] = v;
                    auto_mask &= !end_bit;
                }
                self.hot.flags.set_margin_auto_mask(auto_mask);
            }
            StyleOp::MarginAuto(mask) => {
                let next = self.hot.flags.margin_auto_mask() | (mask & 0xF);
                self.hot.flags.set_margin_auto_mask(next);
                if (mask & 1) != 0 { self.hot.margin[0] = OptF32::NONE; }
                if (mask & 2) != 0 { self.hot.margin[1] = OptF32::NONE; }
                if (mask & 4) != 0 { self.hot.margin[2] = OptF32::NONE; }
                if (mask & 8) != 0 { self.hot.margin[3] = OptF32::NONE; }
            }
            StyleOp::MarginAutoLogical(mask) => {
                let (start_idx, start_bit, end_idx, end_bit) = if dir.is_rtl() {
                    (1, 2u8, 3, 8u8)
                } else {
                    (3, 8u8, 1, 2u8)
                };
                let mut phys = 0u8;
                if (mask & 1) != 0 {
                    phys |= start_bit;
                    self.hot.margin[start_idx] = OptF32::NONE;
                }
                if (mask & 2) != 0 {
                    phys |= end_bit;
                    self.hot.margin[end_idx] = OptF32::NONE;
                }
                let next = self.hot.flags.margin_auto_mask() | phys;
                self.hot.flags.set_margin_auto_mask(next);
            }
            StyleOp::MarginXAuto => {
                self.hot.flags.set_margin_x_auto(true);
                self.hot.margin[1] = OptF32::NONE;
                self.hot.margin[3] = OptF32::NONE;
            }
            StyleOp::SpaceX(px) => self.cold.make_mut().space_x = OptF32::some(px),
            StyleOp::SpaceY(px) => self.cold.make_mut().space_y = OptF32::some(px),
            StyleOp::SpaceXReverse => self.cold.make_mut().set_space_x_reverse(true),
            StyleOp::SpaceYReverse => self.cold.make_mut().set_space_y_reverse(true),
            StyleOp::Gap { mask, px } => {
                Axes::apply_opt_f32_mask(&mut self.hot.gap, mask, px);
            }

            StyleOp::Width(l) | StyleOp::InlineSize(l) => self.hot.width = Some(l),
            StyleOp::Height(l) | StyleOp::BlockSize(l) => self.hot.height = Some(l),
            StyleOp::MinWidth(l) | StyleOp::MinInlineSize(l) => self.cold.make_mut().min_width = Some(l),
            StyleOp::MaxWidth(l) | StyleOp::MaxInlineSize(l) => self.cold.make_mut().max_width = Some(l),
            StyleOp::MinHeight(l) | StyleOp::MinBlockSize(l) => self.cold.make_mut().min_height = Some(l),
            StyleOp::MaxHeight(l) | StyleOp::MaxBlockSize(l) => self.cold.make_mut().max_height = Some(l),
            StyleOp::AspectRatio(ar) => self.cold.make_mut().aspect_ratio = Some(ar),

            StyleOp::Columns(c) => self.cold.make_mut().columns = Some(c),
            StyleOp::BreakBefore(b) => self.cold.make_mut().set_break_before(Some(b)),
            StyleOp::BreakAfter(b) => self.cold.make_mut().set_break_after(Some(b)),
            StyleOp::BreakInside(b) => self.cold.make_mut().set_break_inside(Some(b)),
            StyleOp::BoxDecorationBreak(b) => self.cold.make_mut().set_box_decoration_break(Some(b)),

            StyleOp::BoxSizing(b) => self.cold.make_mut().set_box_sizing(Some(b)),
            StyleOp::Display(d) => {
                self.hot.flags.set_display(Some(d));
                self.hot.flags.set_display_flex(matches!(d, Display::Flex | Display::InlineFlex));
                self.hot.flags.set_display_grid(matches!(d, Display::Grid | Display::InlineGrid));
            }
            StyleOp::Visibility(v) => self.cold.make_mut().set_visibility(Some(v)),
            StyleOp::Float(f) => {
                let resolved = if dir.is_rtl() {
                    match f {
                        Float::Start => Float::Right,
                        Float::End => Float::Left,
                        other => other,
                    }
                } else {
                    f
                };
                self.cold.make_mut().set_float(Some(resolved));
            }
            StyleOp::Clear(c) => {
                let resolved = if dir.is_rtl() {
                    match c {
                        Clear::Start => Clear::Right,
                        Clear::End => Clear::Left,
                        other => other,
                    }
                } else {
                    c
                };
                self.cold.make_mut().set_clear(Some(resolved));
            }
            StyleOp::Isolation(i) => self.cold.make_mut().set_isolation(Some(i)),
            StyleOp::ContainerType(ct) => {
                self.cold.make_mut().set_container_type_override(ct);
                self.clear_text_str_slot(TextStrSlot::ContainerName);
            }
            StyleOp::ObjectFit(f) => self.cold.make_mut().set_object_fit(Some(f)),
            StyleOp::ObjectPosition(p) => self.cold.make_mut().set_object_position(Some(p)),

            StyleOp::FlexDirection(fd) => {
                let resolved = if dir.is_rtl() {
                    match fd {
                        FlexDirection::Row => FlexDirection::RowReverse,
                        FlexDirection::RowReverse => FlexDirection::Row,
                        other => other,
                    }
                } else {
                    fd
                };
                self.hot.flags.set_display_flex(true);
                self.hot.flags.set_flex_direction(Some(resolved));
            }
            StyleOp::FlexWrap(w) => {
                self.hot.flags.set_display_flex(true);
                self.hot.flags.set_flex_wrap(Some(w));
            }
            StyleOp::FlexBasis(b) => self.cold.make_mut().flex_basis = Some(b),
            StyleOp::FlexGrow(g) => self.cold.make_mut().flex_grow = OptF32::some(g),
            StyleOp::FlexShrink(s) => self.cold.make_mut().flex_shrink = OptF32::some(s),
            StyleOp::Order(o) => self.cold.make_mut().set_order(Some(o)),

            StyleOp::GridColsNone => {
                self.hot.flags.set_display_grid(true);
                self.cold.make_mut_grid().grid_template_columns = Some(GridTemplate::None);
            }
            StyleOp::GridColsSubgrid => {
                self.hot.flags.set_display_grid(true);
                self.cold.make_mut_grid().grid_template_columns = Some(GridTemplate::Subgrid);
            }
            StyleOp::GridColsRepeat(n) => {
                self.hot.flags.set_display_grid(true);
                self.cold.make_mut_grid().grid_template_columns = Some(GridTemplate::RepeatEqual(n));
            }
            StyleOp::GridColsResetTracks => {
                self.hot.flags.set_display_grid(true);
                self.cold.make_mut_grid().grid_template_columns = Some(GridTemplate::Tracks {
                    tracks: [CompactGridTrack::AUTO; MAX_GRID_TRACKS],
                    len: 0,
                });
            }
            StyleOp::GridColsPushTrack(tr) => {
                self.hot.flags.set_display_grid(true);
                let slot = self
                    .cold
                    .make_mut_grid()
                    .grid_template_columns
                    .get_or_insert(GridTemplate::Tracks {
                        tracks: [CompactGridTrack::AUTO; MAX_GRID_TRACKS],
                        len: 0,
                    });
                slot.push_track(tr);
            }
            StyleOp::GridRowsNone => {
                self.hot.flags.set_display_grid(true);
                self.cold.make_mut_grid().grid_template_rows = Some(GridTemplate::None);
            }
            StyleOp::GridRowsSubgrid => {
                self.hot.flags.set_display_grid(true);
                self.cold.make_mut_grid().grid_template_rows = Some(GridTemplate::Subgrid);
            }
            StyleOp::GridRowsRepeat(n) => {
                self.hot.flags.set_display_grid(true);
                self.cold.make_mut_grid().grid_template_rows = Some(GridTemplate::RepeatEqual(n));
            }
            StyleOp::GridRowsResetTracks => {
                self.hot.flags.set_display_grid(true);
                self.cold.make_mut_grid().grid_template_rows = Some(GridTemplate::Tracks {
                    tracks: [CompactGridTrack::AUTO; MAX_GRID_TRACKS],
                    len: 0,
                });
            }
            StyleOp::GridRowsPushTrack(tr) => {
                self.hot.flags.set_display_grid(true);
                let slot = self
                    .cold
                    .make_mut_grid()
                    .grid_template_rows
                    .get_or_insert(GridTemplate::Tracks {
                        tracks: [CompactGridTrack::AUTO; MAX_GRID_TRACKS],
                        len: 0,
                    });
                slot.push_track(tr);
            }
            StyleOp::GridColStart(l) => self.cold.make_mut_grid().grid_col_start = Some(l),
            StyleOp::GridColEnd(l) => self.cold.make_mut_grid().grid_col_end = Some(l),
            StyleOp::GridRowStart(l) => self.cold.make_mut_grid().grid_row_start = Some(l),
            StyleOp::GridRowEnd(l) => self.cold.make_mut_grid().grid_row_end = Some(l),
            StyleOp::GridAutoFlow(f) => self.cold.make_mut_grid().grid_auto_flow = Some(f),
            StyleOp::GridAutoColumns(tr) => self.cold.make_mut_grid().set_grid_auto_columns(Some(tr)),
            StyleOp::GridAutoRows(tr) => self.cold.make_mut_grid().set_grid_auto_rows(Some(tr)),

            StyleOp::JustifyContent(j) => self.hot.flags.set_justify_content(Some(j)),
            StyleOp::JustifyItems(ji) => self.hot.flags.set_justify_items(Some(ji)),
            StyleOp::JustifySelf(js) => self.hot.flags.set_justify_self(Some(js)),
            StyleOp::AlignContent(ac) => self.hot.flags.set_align_content(Some(ac)),
            StyleOp::AlignItems(ai) => self.hot.flags.set_align_items(Some(ai)),
            StyleOp::AlignSelf(aself) => self.hot.flags.set_align_self(Some(aself)),

            StyleOp::OverflowX(o) => self.hot.flags.set_overflow_x(Some(o)),
            StyleOp::OverflowY(o) => self.hot.flags.set_overflow_y(Some(o)),
            StyleOp::OverscrollX(o) => self.cold.make_mut().set_overscroll_x(Some(o)),
            StyleOp::OverscrollY(o) => self.cold.make_mut().set_overscroll_y(Some(o)),

            StyleOp::Position(p) => self.hot.flags.set_position(Some(p)),
            StyleOp::PosTop(o) => self.cold.make_mut().pos_top = Some(o),
            StyleOp::PosRight(o) => self.cold.make_mut().pos_right = Some(o),
            StyleOp::PosBottom(o) => self.cold.make_mut().pos_bottom = Some(o),
            StyleOp::PosLeft(o) => self.cold.make_mut().pos_left = Some(o),
            StyleOp::InsetInlineStart(o) => {
                if dir.is_rtl() {
                    self.cold.make_mut().pos_right = Some(o);
                } else {
                    self.cold.make_mut().pos_left = Some(o);
                }
            }
            StyleOp::InsetInlineEnd(o) => {
                if dir.is_rtl() {
                    self.cold.make_mut().pos_left = Some(o);
                } else {
                    self.cold.make_mut().pos_right = Some(o);
                }
            }
            StyleOp::ZIndex(z) => self.cold.make_mut().z_index = Some(z),

            StyleOp::Bg(c) => {
                self.hot.bg = c;
                self.hot.flags.set_has_bg(true);
                if self.cold.bg_ref().is_some_and(|b| b.color_keyword.is_some()) {
                    self.cold.make_mut_bg().color_keyword = None;
                }
            }
            StyleOp::BgColorKeyword(kw) => {
                self.hot.flags.set_has_bg(false);
                self.hot.bg = IssColor::TRANSPARENT;
                self.cold.make_mut_bg().color_keyword = Some(kw);
            }
            StyleOp::BgAttachment(a) => self.cold.make_mut_bg().attachment = Some(a),
            StyleOp::BgClip(c) => self.cold.make_mut_bg().clip = Some(c),
            StyleOp::BgOrigin(o) => self.cold.make_mut_bg().origin = Some(o),
            StyleOp::BgPositionPreset(p) => {
                let (x, y) = p.to_coords();
                let b = self.cold.make_mut_bg();
                b.set_position_x(Some(x));
                b.set_position_y(Some(y));
            }
            StyleOp::BgPosX(x) => self.cold.make_mut_bg().set_position_x(Some(x)),
            StyleOp::BgPosY(y) => self.cold.make_mut_bg().set_position_y(Some(y)),
            StyleOp::BgRepeat(r) => self.cold.make_mut_bg().repeat = Some(r),
            StyleOp::BgSizePreset(p) => {
                let sz = match p {
                    BgSizePreset::Auto => BgSize::Auto,
                    BgSizePreset::Cover => BgSize::Cover,
                    BgSizePreset::Contain => BgSize::Contain,
                };
                self.cold.make_mut_bg().set_size(Some(sz));
            }
            StyleOp::BgSizeX(dx) => {
                let b = self.cold.make_mut_bg();
                let dy = match b.size() {
                    Some(BgSize::Custom(_, y)) => y,
                    _ => BgSizeDim::Auto,
                };
                b.set_size(Some(BgSize::Custom(dx, dy)));
            }
            StyleOp::BgSizeY(dy) => {
                let b = self.cold.make_mut_bg();
                let dx = match b.size() {
                    Some(BgSize::Custom(x, _)) => x,
                    _ => BgSizeDim::Auto,
                };
                b.set_size(Some(BgSize::Custom(dx, dy)));
            }
            StyleOp::BgImageNone => {
                let b = self.cold.make_mut_bg();
                b.image_kind = Some(BgImageKind::None);
                b.linear_dir = None;
                b.angle_deg = OptF32::NONE;
                b.radial_shape = None;
                b.radial_extent = None;
                b.set_grad_at_x(None);
                b.set_grad_at_y(None);
                b.interp = None;
                self.clear_text_str_slot(TextStrSlot::BgImageCustom);
            }
            StyleOp::BgLinearDir(dir) => {
                let b = self.cold.make_mut_bg();
                b.image_kind = Some(BgImageKind::LinearDir);
                b.linear_dir = Some(dir);
                b.angle_deg = OptF32::NONE;
                b.radial_shape = None;
                b.radial_extent = None;
                b.set_grad_at_x(None);
                b.set_grad_at_y(None);
                self.clear_text_str_slot(TextStrSlot::BgImageCustom);
            }
            StyleOp::BgLinearAngle(deg) => {
                let b = self.cold.make_mut_bg();
                b.image_kind = Some(BgImageKind::LinearAngle);
                b.linear_dir = None;
                b.angle_deg = OptF32::some(deg);
                b.radial_shape = None;
                b.radial_extent = None;
                b.set_grad_at_x(None);
                b.set_grad_at_y(None);
                self.clear_text_str_slot(TextStrSlot::BgImageCustom);
            }
            StyleOp::BgRadial => {
                let b = self.cold.make_mut_bg();
                b.image_kind = Some(BgImageKind::Radial);
                b.linear_dir = None;
                b.angle_deg = OptF32::NONE;
                b.radial_shape = None;
                b.radial_extent = None;
                b.set_grad_at_x(None);
                b.set_grad_at_y(None);
                self.clear_text_str_slot(TextStrSlot::BgImageCustom);
            }
            StyleOp::BgRadialShape(sh) => {
                let b = self.cold.make_mut_bg();
                b.image_kind = Some(BgImageKind::Radial);
                b.radial_shape = Some(sh);
            }
            StyleOp::BgRadialExtent(ex) => {
                let b = self.cold.make_mut_bg();
                b.image_kind = Some(BgImageKind::Radial);
                b.radial_extent = Some(ex);
            }
            StyleOp::BgGradAtX(x) => self.cold.make_mut_bg().set_grad_at_x(Some(x)),
            StyleOp::BgGradAtY(y) => self.cold.make_mut_bg().set_grad_at_y(Some(y)),
            StyleOp::BgConic(deg) => {
                let b = self.cold.make_mut_bg();
                b.image_kind = Some(BgImageKind::Conic);
                b.linear_dir = None;
                b.angle_deg = OptF32::some(deg);
                b.radial_shape = None;
                b.radial_extent = None;
                b.set_grad_at_x(None);
                b.set_grad_at_y(None);
                self.clear_text_str_slot(TextStrSlot::BgImageCustom);
            }
            StyleOp::BgInterp(interp) => self.cold.make_mut_bg().interp = Some(interp),
            StyleOp::BgFromColor(c) => self.cold.make_mut_bg().set_from_color(Some(c)),
            StyleOp::BgFromColorKeyword(kw) => self.cold.make_mut_bg().set_from_color_keyword(Some(kw)),
            StyleOp::BgFromPos(p) => self.cold.make_mut_bg().from_pos = OptF32::some(p),
            StyleOp::BgViaColor(c) => self.cold.make_mut_bg().set_via_color(Some(c)),
            StyleOp::BgViaColorKeyword(kw) => self.cold.make_mut_bg().set_via_color_keyword(Some(kw)),
            StyleOp::BgViaPos(p) => self.cold.make_mut_bg().via_pos = OptF32::some(p),
            StyleOp::BgViaNone => self.cold.make_mut_bg().clear_via(),
            StyleOp::BgToColor(c) => self.cold.make_mut_bg().set_to_color(Some(c)),
            StyleOp::BgToColorKeyword(kw) => self.cold.make_mut_bg().set_to_color_keyword(Some(kw)),
            StyleOp::BgToPos(p) => self.cold.make_mut_bg().to_pos = OptF32::some(p),
            StyleOp::BgImageStrReset => {
                let b = self.cold.make_mut_bg();
                b.image_kind = Some(BgImageKind::Arbitrary);
                b.linear_dir = None;
                b.angle_deg = OptF32::NONE;
                b.radial_shape = None;
                b.radial_extent = None;
                b.set_grad_at_x(None);
                b.set_grad_at_y(None);
                self.typo.make_mut_with_strings().1.clear_slot(TextStrSlot::BgImageCustom);
            }
            StyleOp::BgImageStrChunk { len, bytes } => {
                let slice = &bytes[..(len as usize).min(bytes.len())];
                self.typo.make_mut_with_strings().1.push_bytes(TextStrSlot::BgImageCustom, slice);
            }
            StyleOp::Opacity(op) => self.hot.opacity = OptF32::some(op),

            StyleOp::BorderWidth { mask, px } => {
                Sides::apply_opt_f32_mask(&mut self.hot.border_width, mask, px);
            }
            StyleOp::BorderWidthLogical { mask, px } => {
                let (start_idx, end_idx) = if dir.is_rtl() { (1, 3) } else { (3, 1) };
                let v = OptF32::some(px);
                if (mask & 1) != 0 {
                    self.hot.border_width[start_idx] = v;
                }
                if (mask & 2) != 0 {
                    self.hot.border_width[end_idx] = v;
                }
            }
            StyleOp::BorderColor(c) => {
                self.hot.border_color = c;
                self.hot.flags.set_has_border_color(true);
                if self.cold.border_ref().is_some_and(|b| b.has_per_side_colors() || b.border_color_keyword.is_some()) {
                    let b = self.cold.make_mut_border();
                    b.clear_side_colors();
                    b.border_color_keyword = None;
                }
            }
            StyleOp::BorderSideColor { mask, color } => {
                if mask == 0b1111 {
                    self.hot.border_color = color;
                    self.hot.flags.set_has_border_color(true);
                    if self.cold.border_ref().is_some_and(|b| b.has_per_side_colors() || b.border_color_keyword.is_some()) {
                        let b = self.cold.make_mut_border();
                        b.clear_side_colors();
                        b.border_color_keyword = None;
                    }
                } else {
                    self.cold.make_mut_border().set_side_color(mask, color);
                }
            }
            StyleOp::BorderSideColorLogical { mask, color } => {
                let (start_bit, end_bit) = if dir.is_rtl() {
                    (0b0010u8, 0b1000u8)
                } else {
                    (0b1000u8, 0b0010u8)
                };
                let mut phys = 0u8;
                if (mask & 1) != 0 { phys |= start_bit; }
                if (mask & 2) != 0 { phys |= end_bit; }
                if phys != 0 {
                    self.cold.make_mut_border().set_side_color(phys, color);
                }
            }
            StyleOp::BorderSideColorKeyword { mask, kw } => {
                if mask == 0b1111 {
                    self.hot.flags.set_has_border_color(false);
                    self.hot.border_color = IssColor::TRANSPARENT;
                    let b = self.cold.make_mut_border();
                    b.clear_side_colors();
                    b.border_color_keyword = Some(kw);
                } else {
                    self.cold.make_mut_border().set_side_color_keyword(mask, kw);
                }
            }
            StyleOp::BorderSideColorKeywordLogical { mask, kw } => {
                let (start_bit, end_bit) = if dir.is_rtl() {
                    (0b0010u8, 0b1000u8)
                } else {
                    (0b1000u8, 0b0010u8)
                };
                let mut phys = 0u8;
                if (mask & 1) != 0 { phys |= start_bit; }
                if (mask & 2) != 0 { phys |= end_bit; }
                if phys != 0 {
                    self.cold.make_mut_border().set_side_color_keyword(phys, kw);
                }
            }
            StyleOp::BorderColorKeyword(kw) => {
                self.hot.flags.set_has_border_color(false);
                self.hot.border_color = IssColor::TRANSPARENT;
                let b = self.cold.make_mut_border();
                b.clear_side_colors();
                b.border_color_keyword = Some(kw);
            }
            StyleOp::BorderStyle(bs) => self.cold.make_mut_border().border_style = Some(bs),
            StyleOp::BorderRadius { mask, px } => {
                Corners::apply_opt_f32_mask(&mut self.hot.border_radius, mask, px);
            }
            StyleOp::BorderRadiusLogical { mask, px } => {
                let phys_mask = if dir.is_rtl() {
                    let mut m = 0u8;
                    if (mask & 1) != 0 { m |= 0b0010; } // ss -> TR
                    if (mask & 2) != 0 { m |= 0b0001; } // se -> TL
                    if (mask & 4) != 0 { m |= 0b1000; } // ee -> BL
                    if (mask & 8) != 0 { m |= 0b0100; } // es -> BR
                    m
                } else {
                    mask & 0x0F
                };
                Corners::apply_opt_f32_mask(&mut self.hot.border_radius, phys_mask, px);
            }
            StyleOp::RingWidth(w) => self.cold.make_mut().ring_width = OptF32::some(w),
            StyleOp::RingColor(c) => {
                self.cold.make_mut().set_ring_color(Some(c));
                if self.cold.effects_ref().is_some_and(|e| e.ring_color_keyword().is_some()) {
                    self.cold.make_mut_effects().set_ring_color_keyword(None);
                }
            }
            StyleOp::DivideX(w) => self.cold.make_mut().divide_x = OptF32::some(w),
            StyleOp::DivideY(w) => self.cold.make_mut().divide_y = OptF32::some(w),
            StyleOp::DivideColor(c) => {
                self.cold.make_mut().set_divide_color(Some(c));
                if self.cold.border_ref().is_some_and(|b| b.divide_color_keyword.is_some()) {
                    self.cold.make_mut_border().divide_color_keyword = None;
                }
            }
            StyleOp::DivideColorKeyword(kw) => {
                if self.cold.as_ref().is_some_and(|c| c.divide_color().is_some()) {
                    self.cold.make_mut().set_divide_color(None);
                }
                self.cold.make_mut_border().divide_color_keyword = Some(kw);
            }
            StyleOp::DivideStyle(ds) => self.cold.make_mut_border().divide_style = Some(ds),
            StyleOp::DivideXReverse => self.cold.make_mut_border().divide_x_reverse = true,
            StyleOp::DivideYReverse => self.cold.make_mut_border().divide_y_reverse = true,
            StyleOp::OutlineWidth(w) => self.cold.make_mut_border().outline_width = OptF32::some(w),
            StyleOp::OutlineColor(c) => self.cold.make_mut_border().outline_color = Some(c),
            StyleOp::OutlineStyle(s) => self.cold.make_mut_border().outline_style = Some(s),
            StyleOp::OutlineOffset(px) => self.cold.make_mut_border().outline_offset = OptF32::some(px),

            StyleOp::FontSize { px, paired_lh_idx } => {
                self.hot.font_size = OptF32::some(px);
                self.hot.flags.set_paired_line_height_idx(paired_lh_idx);
                if paired_lh_idx != 0 {
                    self.hot.line_height = OptF32::NONE;
                    self.hot.flags.set_line_height_is_relative(false);
                }
            }
            StyleOp::LineHeight(lh) => match lh {
                LineHeight::Relative(r) => {
                    self.hot.line_height = OptF32::some(r);
                    self.hot.flags.set_line_height_is_relative(true);
                }
                LineHeight::Absolute(px) => {
                    self.hot.line_height = OptF32::some(px);
                    self.hot.flags.set_line_height_is_relative(false);
                }
            },
            StyleOp::FontWeight(fw) => {
                self.hot.flags.set_font_weight(Some(fw));
                match fw {
                    FontWeight::Custom(w) => {
                        self.typo.make_mut().font_weight_custom = Some(w);
                    }
                    _ => {
                        if self.typo.as_ref().is_some_and(|t| t.font_weight_custom.is_some()) {
                            self.typo.make_mut().font_weight_custom = None;
                        }
                    }
                }
            }
            StyleOp::FontFamily(ff) => {
                self.hot.flags.set_font_family(Some(ff));
                self.clear_text_str_slot(TextStrSlot::FontFamilyCustom);
            }
            StyleOp::FontStyle(fs) => self.hot.flags.set_font_style(Some(fs)),
            StyleOp::FontSmoothing(fs) => self.typo.make_mut().font_smoothing = Some(fs),
            StyleOp::FontStretch(fs) => self.typo.make_mut().font_stretch = Some(fs),
            StyleOp::FontVariantNumeric(fvn) => {
                let t = self.typo.make_mut();
                t.font_variant_numeric = t.font_variant_numeric.apply(fvn);
            }
            StyleOp::LetterSpacing(ls) => self.typo.make_mut().letter_spacing = Some(ls),
            StyleOp::LineClamp(lc) => self.typo.make_mut().line_clamp = Some(lc),
            StyleOp::ListStyleType(lst) => {
                self.typo.make_mut().list_style_type = Some(lst);
                if lst != ListStyleType::Custom {
                    self.clear_text_str_slot(TextStrSlot::ListStyleTypeCustom);
                }
            }
            StyleOp::ListStylePosition(lsp) => self.typo.make_mut().list_style_position = Some(lsp),
            StyleOp::ListStyleImage(lsi) => {
                self.typo.make_mut().list_style_image = Some(lsi);
                if lsi != ListStyleImage::Custom {
                    self.clear_text_str_slot(TextStrSlot::ListStyleImage);
                }
            }
            StyleOp::TextColor(c) => {
                self.hot.text_color = c;
                self.hot.flags.set_has_text_color(true);
                if self.typo.as_ref().is_some_and(|t| t.text_color_keyword.is_some()) {
                    self.typo.make_mut().text_color_keyword = None;
                }
            }
            StyleOp::TextColorKeyword(kw) => {
                self.hot.flags.set_has_text_color(false);
                self.hot.text_color = IssColor::TRANSPARENT;
                self.typo.make_mut().text_color_keyword = Some(kw);
            }
            StyleOp::TextAlign(ta) => {
                let resolved = if dir.is_rtl() {
                    match ta {
                        TextAlign::Start => TextAlign::Right,
                        TextAlign::End => TextAlign::Left,
                        other => other,
                    }
                } else {
                    ta
                };
                self.hot.flags.set_text_align(Some(resolved));
            }
            StyleOp::TextDecorationLine(line) => {
                let t = self.typo.make_mut();
                t.decoration_line = t.decoration_line.apply(line);
            }
            StyleOp::TextDecorationColor(dc) => self.typo.make_mut().decoration_color = Some(dc),
            StyleOp::TextDecorationStyle(ds) => self.typo.make_mut().decoration_style = Some(ds),
            StyleOp::TextDecorationThickness(dt) => self.typo.make_mut().decoration_thickness = Some(dt),
            StyleOp::TextUnderlineOffset(uo) => self.typo.make_mut().underline_offset = Some(uo),
            StyleOp::TextTransform(tt) => self.typo.make_mut().text_transform = Some(tt),
            StyleOp::TextOverflow(to) => {
                self.typo.make_mut().text_overflow = Some(to);
                if to == TextOverflow::Clip {
                    self.hot.flags.set_truncate(false);
                }
            }
            StyleOp::TextWrap(tw) => self.typo.make_mut().text_wrap = Some(tw),
            StyleOp::TextIndent(px) => self.typo.make_mut().text_indent = OptF32::some(px),
            StyleOp::TabSize(n) => self.typo.make_mut().tab_size = Some(n),
            StyleOp::VerticalAlign(va) => self.typo.make_mut().vertical_align = Some(va),
            StyleOp::WhiteSpace(ws) => {
                self.hot.flags.set_white_space(Some(ws));
                if ws != WhiteSpace::Nowrap {
                    self.hot.flags.set_truncate(false);
                }
            }
            StyleOp::WhitespaceNowrap => self.hot.flags.set_white_space(Some(WhiteSpace::Nowrap)),
            StyleOp::Truncate => {
                self.hot.flags.set_truncate(true);
                if self.typo.as_ref().is_some_and(|t| t.text_overflow.is_some()) {
                    self.typo.make_mut().text_overflow = Some(TextOverflow::Ellipsis);
                }
                if self.hot.flags.overflow_x().is_none() {
                    self.hot.flags.set_overflow_x(Some(Overflow::Hidden));
                }
                if self.hot.flags.overflow_y().is_none() {
                    self.hot.flags.set_overflow_y(Some(Overflow::Hidden));
                }
                self.hot.flags.set_white_space(Some(WhiteSpace::Nowrap));
            }
            StyleOp::WordBreak(wb) => self.typo.make_mut().word_break = Some(wb),
            StyleOp::OverflowWrap(ow) => self.typo.make_mut().overflow_wrap = Some(ow),
            StyleOp::Hyphens(h) => self.typo.make_mut().hyphens = Some(h),
            StyleOp::ContentValue(cv) => {
                self.hot.flags.set_content_value(Some(cv));
                if cv != ContentValue::Text {
                    self.clear_text_str_slot(TextStrSlot::Content);
                }
            }
            StyleOp::TextStrReset(slot) => {
                let (t, s) = self.typo.make_mut_with_strings();
                match slot {
                    TextStrSlot::FontFamilyCustom => {
                        self.hot.flags.set_font_family(None);
                    }
                    TextStrSlot::FontFeatureSettings => {}
                    TextStrSlot::ListStyleTypeCustom => {
                        t.list_style_type = Some(ListStyleType::Custom);
                    }
                    TextStrSlot::ListStyleImage => {
                        t.list_style_image = Some(ListStyleImage::Custom);
                    }
                    TextStrSlot::Content => {
                        self.hot.flags.set_content_value(Some(ContentValue::Text));
                    }
                    TextStrSlot::MaskImageCustom => {
                        let e = self.cold.make_mut_effects();
                        e.mask_flags = ColdEffects::MASK_ARBITRARY;
                    }
                    TextStrSlot::FilterCustom => {
                        let fi = self.cold.make_mut_filters();
                        fi.set_filter_none();
                        fi.filter_flags = ColdFilters::HAS_ARBITRARY_FILTER;
                    }
                    TextStrSlot::BackdropFilterCustom => {
                        let fi = self.cold.make_mut_filters();
                        fi.set_backdrop_filter_none();
                        fi.backdrop_flags = ColdFilters::HAS_ARBITRARY_BACKDROP;
                    }
                    TextStrSlot::BgImageCustom => {
                        let b = self.cold.make_mut_bg();
                        b.image_kind = Some(BgImageKind::Arbitrary);
                    }
                    TextStrSlot::TransformCustom => {
                        let tr = self.cold.make_mut_transforms();
                        tr.set_transform_none();
                        tr.flags &= !ColdTransforms::TRANSFORM_NONE;
                        tr.flags2 |= ColdTransforms::HAS_ARBITRARY_TRANSFORM;
                    }
                    TextStrSlot::TransitionPropertyCustom => {
                        self.cold
                            .make_mut_motion()
                            .set_transition_property(Some(TransitionProperty::Custom));
                    }
                    TextStrSlot::DurationCustom => {
                        self.cold.make_mut_motion().set_duration_custom();
                    }
                    TextStrSlot::EaseCustom => {
                        self.cold
                            .make_mut_motion()
                            .set_timing(Some(TransitionTiming::Custom));
                    }
                    TextStrSlot::DelayCustom => {
                        self.cold.make_mut_motion().set_delay_custom();
                    }
                    TextStrSlot::AnimationCustom => {
                        self.cold
                            .make_mut_motion()
                            .set_animation(Some(AnimationPreset::Custom));
                    }
                    TextStrSlot::AccentColorCustom => {
                        self.cold
                            .make_mut_interactivity()
                            .set_accent_color(Some(AccentColor::Custom));
                    }
                    TextStrSlot::CaretColorCustom => {
                        self.cold
                            .make_mut_interactivity()
                            .set_caret_color(Some(CaretColor::Custom));
                    }
                    TextStrSlot::CursorCustom => {
                        self.cold
                            .make_mut_interactivity()
                            .set_cursor(Some(Cursor::Custom));
                    }
                    TextStrSlot::ScrollbarColorCustom => {
                        let ia = self.cold.make_mut_interactivity();
                        ia.set_scrollbar_thumb(Some(ScrollbarColorPart::Custom));
                        ia.set_scrollbar_track(None);
                    }
                    TextStrSlot::WillChangeCustom => {
                        self.cold
                            .make_mut_interactivity()
                            .set_will_change(Some(WillChange::Custom));
                    }
                    TextStrSlot::ContainerName | TextStrSlot::CustomVars | TextStrSlot::ClipPath => {}
                }
                s.clear_slot(slot);
            }
            StyleOp::TextStrChunk { slot, len, bytes } => {
                let slice = &bytes[..(len as usize).min(bytes.len())];
                self.typo.make_mut_with_strings().1.push_bytes(slot, slice);
            }
            other => self.apply_op_cold(other, dir),
        }
    }
}
