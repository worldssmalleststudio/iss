//! [`iced::advanced::Widget`] layout and drawing implementation for [`IssTable`].

use iced::advanced::image as adv_image;
use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::border::Border;
use iced::widget::image as widget_image;
use iced::{mouse, Background, Color, Element, Event, Length, Point, Rectangle, Shadow, Size, Vector};

use iss_core::{BorderCollapse, BorderStyle, CaptionSide, IssLength, TableLayout, TextAlign, VerticalAlign};

use crate::decorators::corners_to_radius;
use super::{CachedCollapsedSeg, CollapsedBorder, IssTable, TableLayoutState};


impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssTable<'a, Message, Theme, Renderer>
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<TableLayoutState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(TableLayoutState::default())
    }

    fn children(&self) -> Vec<Tree> {
        let mut kids = Vec::new();
        if let Some(cap) = &self.caption {
            kids.push(Tree::new(&cap.content));
        }
        for row in &self.rows {
            for cell in &row.cells {
                kids.push(Tree::new(&cell.content));
            }
        }
        kids
    }

    fn diff(&self, tree: &mut Tree) {
        let mut elems: Vec<&Element<'a, Message, Theme, Renderer>> = Vec::new();
        if let Some(cap) = &self.caption {
            elems.push(&cap.content);
        }
        for row in &self.rows {
            for cell in &row.cells {
                elems.push(&cell.content);
            }
        }
        tree.diff_children(&elems);
    }

    fn size(&self) -> Size<Length> {
        let w = match self.width {
            Some(IssLength::Full | IssLength::Screen | IssLength::Svw | IssLength::Lvw | IssLength::Dvw) => {
                Length::Fill
            }
            Some(IssLength::Px(px)) => Length::Fixed(px),
            _ => Length::Shrink,
        };
        let h = match self.height {
            Some(IssLength::Full | IssLength::Screen | IssLength::Svh | IssLength::Lvh | IssLength::Dvh) => {
                Length::Fill
            }
            Some(IssLength::Px(px)) => Length::Fixed(px),
            _ => Length::Shrink,
        };
        Size::new(w, h)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.resolve_live_styles();
        let is_rtl = crate::selector_ctx::is_current_direction_rtl();
        let num_rows = self.rows.len();
        let num_cols = self.num_cols();
        let max_size = limits.max();
        let definite_table_w = Self::resolve_explicit_len(self.width, max_size.width);
        let collapse = self.border_collapse == BorderCollapse::Collapse;

        let in_throwaway_probe =
            crate::frame_context::FrameContext::with(|fc| fc.throwaway_probe_depth.get() > 0);
        // Reuse TableLayoutState scratch Vecs in-place during real layout passes, while keeping
        // draw-time `tree.state` untouched during throwaway intrinsic probes.
        let mut st = if in_throwaway_probe {
            TableLayoutState::default()
        } else {
            std::mem::take(tree.state.downcast_mut::<TableLayoutState>())
        };

        if collapse {
            self.resolve_collapsed_borders_into(
                num_rows,
                num_cols,
                is_rtl,
                &mut st.v_edges,
                &mut st.h_edges,
                &mut st.col_max_v,
                &mut st.row_max_h,
            );
        } else {
            st.v_edges.clear();
            st.h_edges.clear();
            st.col_max_v.clear();
            st.row_max_h.clear();
            st.v_seam_center.clear();
            st.h_seam_center.clear();
        }

        let horiz_chrome: f32 = if collapse {
            st.col_max_v.iter().copied().sum()
        } else {
            self.border_widths[3]
                + self.border_widths[1]
                + self.spacing_x * ((num_cols + 1) as f32)
        };
        let vert_chrome: f32 = if collapse {
            st.row_max_h.iter().copied().sum()
        } else {
            self.border_widths[0]
                + self.border_widths[2]
                + self.spacing_y * ((num_rows + 1) as f32)
        };

        let target_table_w = definite_table_w.unwrap_or(max_size.width);
        let avail_cols_w = (target_table_w - horiz_chrome).max(0.0);

        st.col_widths.clear();
        st.col_widths.resize(num_cols, 0.0);
        let base_idx = self.child_offset();

        if num_cols > 0 {
            if self.table_layout == TableLayout::Fixed && target_table_w.is_finite() {
                // `table-fixed`: explicit widths from first row, remaining space split equally.
                st.scratch_explicit.clear();
                st.scratch_explicit.resize(num_cols, None);
                if let Some(first_row) = self.rows.first() {
                    for (c, cell) in first_row.cells.iter().enumerate() {
                        if let Some(ew) = Self::resolve_explicit_len(cell.cfg.width, avail_cols_w) {
                            let cw = if collapse {
                                let vc = if is_rtl { num_cols - 1 - c } else { c };
                                (ew - (st.col_max_v[vc] + st.col_max_v[vc + 1]) * 0.5).max(0.0)
                            } else {
                                ew
                            };
                            st.scratch_explicit[c] = Some(cw);
                        }
                    }
                }
                let mut used = 0.0f32;
                let mut auto_count = 0usize;
                for ew in &st.scratch_explicit {
                    if let Some(w) = ew {
                        used += *w;
                    } else {
                        auto_count += 1;
                    }
                }
                let rem = (avail_cols_w - used).max(0.0);
                let each = if auto_count > 0 {
                    rem / (auto_count as f32)
                } else {
                    0.0
                };
                for c in 0..num_cols {
                    st.col_widths[c] = st.scratch_explicit[c].unwrap_or(each);
                }
                // CSS 2.1 fixed layout: when every column is explicit and they undershoot the
                // table width, the surplus is shared across all columns proportionally; when they
                // overshoot, the table grows to the column sum instead of crushing the last column.
                if auto_count == 0 && used > 0.0 && used < avail_cols_w {
                    let scale = avail_cols_w / used;
                    for w in st.col_widths.iter_mut() {
                        *w *= scale;
                    }
                }
                let columns_total: f32 = st.col_widths.iter().sum();
                // Snap columns cleanly to integer pixels via cumulative rounding matching Blink.
                let mut prev_end = 0.0f32;
                let mut running = 0.0f32;
                for (c, w) in st.col_widths.iter_mut().enumerate() {
                    running += *w;
                    let end = if c + 1 == num_cols {
                        columns_total.round()
                    } else {
                        running.round()
                    };
                    *w = (end - prev_end).max(0.0);
                    prev_end = end;
                }
            } else {
                // `table-auto`: measure natural max-content width first; only run min-content
                // probing when `sum_max > avail_cols_w` on a definite-width table.
                st.scratch_max_w.clear();
                st.scratch_max_w.resize(num_cols, 0.0);
                st.scratch_explicit.clear();
                st.scratch_explicit.resize(num_cols, None);
                let probe_max = layout::Limits::new(Size::ZERO, Size::new(10000.0, 10000.0));
                // `table-auto` max-content measurement is a throwaway probe.
                let _max_probe_guard = crate::frame_context::ThrowawayProbeGuard::enter();
                let mut idx = base_idx;
                for row in &mut self.rows {
                    for (c, cell) in row.cells.iter_mut().enumerate() {
                        let cell_pad_x = cell.cfg.pad[3] + cell.cfg.pad[1];
                        let cell_bw_x = if collapse {
                            0.0
                        } else {
                            cell.cfg.border_widths[3] + cell.cfg.border_widths[1]
                        };
                        let n_max = cell.content.as_widget_mut().layout(
                            &mut tree.children[idx],
                            renderer,
                            &probe_max,
                        );
                        let nat = n_max.size().width.ceil() + cell_pad_x + cell_bw_x;
                        if nat > st.scratch_max_w[c] {
                            st.scratch_max_w[c] = nat;
                        }
                        if st.scratch_explicit[c].is_none()
                            && let Some(ew) =
                                Self::resolve_explicit_len(cell.cfg.width, avail_cols_w)
                            {
                                st.scratch_explicit[c] = Some(ew);
                            }
                        idx += 1;
                    }
                }
                for c in 0..num_cols {
                    if let Some(ew) = st.scratch_explicit[c] {
                        st.scratch_max_w[c] = st.scratch_max_w[c].max(ew);
                    }
                }

                let sum_max: f32 = st.scratch_max_w.iter().sum();

                if definite_table_w.is_some() && avail_cols_w.is_finite() {
                    if sum_max <= avail_cols_w && sum_max > 0.0 {
                        // CSS auto table layout: distribute extra width across auto-sized
                        // columns first; only expand explicit fixed-width columns if all columns
                        // have explicit widths.
                        let extra = avail_cols_w - sum_max;
                        let auto_count = (0..num_cols)
                            .filter(|&c| st.scratch_explicit[c].is_none())
                            .count();
                        if auto_count > 0 {
                            let auto_sum: f32 = (0..num_cols)
                                .filter(|&c| st.scratch_explicit[c].is_none())
                                .map(|c| st.scratch_max_w[c])
                                .sum();
                            for c in 0..num_cols {
                                if st.scratch_explicit[c].is_none() {
                                    let share = if auto_sum > 0.0 {
                                        st.scratch_max_w[c] / auto_sum
                                    } else {
                                        1.0 / (auto_count as f32)
                                    };
                                    st.col_widths[c] = st.scratch_max_w[c] + extra * share;
                                } else {
                                    st.col_widths[c] = st.scratch_max_w[c];
                                }
                            }
                        } else {
                            for c in 0..num_cols {
                                st.col_widths[c] =
                                    st.scratch_max_w[c] + extra * (st.scratch_max_w[c] / sum_max);
                            }
                        }
                    } else if sum_max > avail_cols_w {
                        st.scratch_min_w.clear();
                        st.scratch_min_w.resize(num_cols, 0.0);
                        let probe_min = layout::Limits::new(Size::ZERO, Size::new(1.0, 10000.0));
                        let _min_probe_guard = crate::frame_context::ThrowawayProbeGuard::enter();
                        let mut idx = base_idx;
                        for row in &mut self.rows {
                            for (c, cell) in row.cells.iter_mut().enumerate() {
                                let cell_pad_x = cell.cfg.pad[3] + cell.cfg.pad[1];
                                let cell_bw_x = if collapse {
                                    0.0
                                } else {
                                    cell.cfg.border_widths[3] + cell.cfg.border_widths[1]
                                };
                                let n_min = cell.content.as_widget_mut().layout(
                                    &mut tree.children[idx],
                                    renderer,
                                    &probe_min,
                                );
                                let mn = n_min.size().width.ceil() + cell_pad_x + cell_bw_x;
                                if mn > st.scratch_min_w[c] {
                                    st.scratch_min_w[c] = mn;
                                }
                                idx += 1;
                            }
                        }
                        for c in 0..num_cols {
                            if st.scratch_explicit[c].is_some() {
                                st.scratch_min_w[c] = st.scratch_min_w[c].min(st.scratch_max_w[c]);
                            }
                        }
                        let sum_min: f32 = st.scratch_min_w.iter().sum();
                        if sum_min < avail_cols_w && sum_max > sum_min {
                            let ratio = (avail_cols_w - sum_min) / (sum_max - sum_min);
                            for c in 0..num_cols {
                                st.col_widths[c] = st.scratch_min_w[c]
                                    + (st.scratch_max_w[c] - st.scratch_min_w[c]) * ratio;
                            }
                        } else if sum_max > 0.0 {
                            let scale = avail_cols_w / sum_max;
                            for c in 0..num_cols {
                                st.col_widths[c] = st.scratch_max_w[c] * scale;
                            }
                        }
                    } else {
                        let each = avail_cols_w / (num_cols as f32);
                        st.col_widths.fill(each);
                    }
                    Self::snap_auto_columns_largest_remainder(&mut st.col_widths, avail_cols_w);
                } else {
                    for c in 0..num_cols {
                        st.col_widths[c] = st.scratch_max_w[c].ceil();
                    }
                }
            }
        }

        let grid_w = if let Some(dw) = definite_table_w {
            dw.round()
        } else {
            (st.col_widths.iter().sum::<f32>() + horiz_chrome).round()
        };

        // Lay out caption (if present) at `grid_w`.
        let mut caption_node: Option<layout::Node> = None;
        let mut caption_outer_h = 0.0f32;
        let mut caption_box_h = 0.0f32;
        if let Some(cap) = &mut self.caption {
            let cap_inner_w = (grid_w - cap.pad[3] - cap.pad[1] - cap.margin[3] - cap.margin[1]).max(0.0);
            let cap_limits = layout::Limits::new(Size::ZERO, Size::new(cap_inner_w, max_size.height));
            let cn = cap
                .content
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &cap_limits);
            caption_box_h = (cn.size().height + cap.pad[0] + cap.pad[2]).ceil();
            caption_outer_h = caption_box_h + cap.margin[0] + cap.margin[2];
            caption_node = Some(cn);
        }

        // Measure all cells at their resolved column widths to compute row heights.
        st.row_heights.clear();
        st.row_heights.resize(num_rows, 0.0);
        let mut cell_nodes: Vec<layout::Node> = Vec::with_capacity(tree.children.len());
        let mut idx = base_idx;
        for (r_idx, row) in self.rows.iter_mut().enumerate() {
            let mut rh = 0.0f32;
            for (c_idx, cell) in row.cells.iter_mut().enumerate() {
                let cw = st.col_widths[c_idx];
                let cell_bw_x = if collapse {
                    0.0
                } else {
                    cell.cfg.border_widths[3] + cell.cfg.border_widths[1]
                };
                let cell_bw_y = if collapse {
                    0.0
                } else {
                    cell.cfg.border_widths[0] + cell.cfg.border_widths[2]
                };
                let content_w = (cw - cell_bw_x - cell.cfg.pad[3] - cell.cfg.pad[1]).max(0.0);
                let cell_limits =
                    layout::Limits::new(Size::ZERO, Size::new(content_w, max_size.height));
                let node = cell
                    .content
                    .as_widget_mut()
                    .layout(&mut tree.children[idx], renderer, &cell_limits);
                let mut ch = (node.size().height + cell.cfg.pad[0] + cell.cfg.pad[2] + cell_bw_y).ceil();
                if let Some(eh) = Self::resolve_explicit_len(cell.cfg.height, max_size.height) {
                    ch = ch.max(eh);
                }
                if ch > rh {
                    rh = ch;
                }
                cell_nodes.push(node);
                idx += 1;
            }
            st.row_heights[r_idx] = rh;
        }

        let grid_h = (st.row_heights.iter().sum::<f32>() + vert_chrome).round();
        let cap_side = self.effective_caption_side();
        let (caption_rect, grid_y) = if let Some(cap) = &self.caption {
            match cap_side {
                CaptionSide::Top => (
                    Some(Rectangle {
                        x: cap.margin[3],
                        y: cap.margin[0],
                        width: (grid_w - cap.margin[3] - cap.margin[1]).max(0.0),
                        height: caption_box_h,
                    }),
                    caption_outer_h,
                ),
                CaptionSide::Bottom => (
                    Some(Rectangle {
                        x: cap.margin[3],
                        y: grid_h + cap.margin[0],
                        width: (grid_w - cap.margin[3] - cap.margin[1]).max(0.0),
                        height: caption_box_h,
                    }),
                    0.0,
                ),
            }
        } else {
            (None, 0.0)
        };

        let total_h = grid_h + caption_outer_h;

        // Position all child layout nodes in final coordinates.
        let mut positioned: Vec<layout::Node> = Vec::with_capacity(tree.children.len());
        if let (Some(cap), Some(cn), Some(crect)) = (&self.caption, caption_node, caption_rect) {
            let inner_w = (crect.width - cap.pad[3] - cap.pad[1]).max(0.0);
            let cx = match cap.text_align {
                TextAlign::Center => {
                    crect.x + cap.pad[3] + ((inner_w - cn.size().width) * 0.5).max(0.0)
                }
                TextAlign::Right => crect.x + crect.width - cap.pad[1] - cn.size().width,
                TextAlign::Left => crect.x + cap.pad[3],
                TextAlign::Start => {
                    if is_rtl {
                        crect.x + crect.width - cap.pad[1] - cn.size().width
                    } else {
                        crect.x + cap.pad[3]
                    }
                }
                TextAlign::End => {
                    if is_rtl {
                        crect.x + cap.pad[3]
                    } else {
                        crect.x + crect.width - cap.pad[1] - cn.size().width
                    }
                }
                _ => crect.x + cap.pad[3],
            };
            let cy = crect.y + cap.pad[0];
            positioned.push(cn.move_to(Point::new(cx.round(), cy.round())));
        }

        // Precompute & cache grid-relative column/row origins and seam centers in `TableLayoutState`.
        // Always walk visual columns left-to-right so RTL physical border tracks align cleanly.
        st.col_x.clear();
        st.col_x.resize(num_cols, 0.0);
        if collapse {
            st.v_seam_center.clear();
            st.v_seam_center.resize(num_cols + 1, 0.0);
            let mut vx = 0.0f32;
            for vc in 0..num_cols {
                let c_log = if is_rtl { num_cols - 1 - vc } else { vc };
                st.v_seam_center[vc] = vx + st.col_max_v[vc] * 0.5;
                vx += st.col_max_v[vc];
                st.col_x[c_log] = vx;
                vx += st.col_widths[c_log];
            }
            if num_cols > 0 {
                st.v_seam_center[num_cols] = vx + st.col_max_v[num_cols] * 0.5;
            }
        } else if is_rtl {
            let mut cur_right = grid_w - self.border_widths[1] - self.spacing_x;
            for c in 0..num_cols {
                cur_right -= st.col_widths[c];
                st.col_x[c] = cur_right;
                cur_right -= self.spacing_x;
            }
        } else {
            let mut cx_acc = self.border_widths[3] + self.spacing_x;
            for c in 0..num_cols {
                st.col_x[c] = cx_acc;
                cx_acc += st.col_widths[c] + self.spacing_x;
            }
        }

        st.row_y.clear();
        st.row_y.resize(num_rows, 0.0);
        if collapse {
            st.h_seam_center.clear();
            st.h_seam_center.resize(num_rows + 1, 0.0);
            let mut ry_acc = 0.0f32;
            for r in 0..num_rows {
                st.h_seam_center[r] = ry_acc + st.row_max_h[r] * 0.5;
                ry_acc += st.row_max_h[r];
                st.row_y[r] = ry_acc;
                ry_acc += st.row_heights[r];
            }
            if num_rows > 0 {
                st.h_seam_center[num_rows] = ry_acc + st.row_max_h[num_rows] * 0.5;
            }
        } else {
            let mut ry_acc = self.border_widths[0] + self.spacing_y;
            for r in 0..num_rows {
                st.row_y[r] = ry_acc;
                ry_acc += st.row_heights[r] + self.spacing_y;
            }
        }

        let mut node_iter = cell_nodes.into_iter();
        for (r_idx, row) in self.rows.iter().enumerate() {
            let rh = st.row_heights[r_idx];
            for (c_idx, cell) in row.cells.iter().enumerate() {
                let cw = st.col_widths[c_idx];
                let node = node_iter.next().expect("cell node count matches");
                let bl = if collapse { 0.0 } else { cell.cfg.border_widths[3] };
                let br = if collapse { 0.0 } else { cell.cfg.border_widths[1] };
                let bt = if collapse { 0.0 } else { cell.cfg.border_widths[0] };
                let bb = if collapse { 0.0 } else { cell.cfg.border_widths[2] };

                let inner_w = (cw - bl - br - cell.cfg.pad[3] - cell.cfg.pad[1]).max(0.0);
                let inner_h = (rh - bt - bb - cell.cfg.pad[0] - cell.cfg.pad[2]).max(0.0);
                let ns = node.size();

                let align = cell.cfg.text_align.unwrap_or(if cell.cfg.is_header {
                    TextAlign::Center
                } else {
                    TextAlign::Start
                });
                let ox = match align {
                    TextAlign::Center => ((inner_w - ns.width) * 0.5).max(0.0),
                    TextAlign::Right => (inner_w - ns.width).max(0.0),
                    TextAlign::Left => 0.0,
                    TextAlign::Start => {
                        if is_rtl {
                            (inner_w - ns.width).max(0.0)
                        } else {
                            0.0
                        }
                    }
                    TextAlign::End => {
                        if is_rtl {
                            0.0
                        } else {
                            (inner_w - ns.width).max(0.0)
                        }
                    }
                    _ => 0.0,
                };
                let oy = match cell.cfg.vertical_align {
                    VerticalAlign::Top | VerticalAlign::TextTop => 0.0,
                    VerticalAlign::Bottom | VerticalAlign::TextBottom => (inner_h - ns.height).max(0.0),
                    _ => ((inner_h - ns.height) * 0.5).max(0.0),
                };

                let px = st.col_x[c_idx] + bl + cell.cfg.pad[3] + ox;
                let py = grid_y + st.row_y[r_idx] + bt + cell.cfg.pad[0] + oy;
                positioned.push(node.move_to(Point::new(px.round(), py.round())));
            }
        }

        st.num_cols = num_cols;
        st.num_rows = num_rows;
        st.grid_x = 0.0;
        st.grid_y = grid_y;
        st.grid_w = grid_w;
        st.grid_h = grid_h;
        st.caption_rect = caption_rect;
        st.is_rtl = is_rtl;
        st.collapsed_segs.clear();
        if collapse && !in_throwaway_probe && num_cols > 0 && num_rows > 0 {
            let nc = num_cols;
            let nr = num_rows;
            let v_stride = nc + 1;
            st.collapsed_segs.reserve((nr + 1) * nc + nr * v_stride);
            for r in 0..=nr {
                let cy = st.h_seam_center[r];
                for vc in 0..nc {
                    let b = st.h_edges[r * nc + vc];
                    if !b.is_active() {
                        continue;
                    }
                    let adj_v_l = {
                        let up = if r > 0 {
                            let e = st.v_edges[(r - 1) * v_stride + vc];
                            if e.is_active() { e.width } else { 0.0 }
                        } else {
                            0.0
                        };
                        let dn = if r < nr {
                            let e = st.v_edges[r * v_stride + vc];
                            if e.is_active() { e.width } else { 0.0 }
                        } else {
                            0.0
                        };
                        up.max(dn)
                    };
                    let adj_v_r = {
                        let up = if r > 0 {
                            let e = st.v_edges[(r - 1) * v_stride + vc + 1];
                            if e.is_active() { e.width } else { 0.0 }
                        } else {
                            0.0
                        };
                        let dn = if r < nr {
                            let e = st.v_edges[r * v_stride + vc + 1];
                            if e.is_active() { e.width } else { 0.0 }
                        } else {
                            0.0
                        };
                        up.max(dn)
                    };
                    let ext_l = b.width.min(adj_v_l) * 0.5;
                    let ext_r = b.width.min(adj_v_r) * 0.5;
                    st.collapsed_segs.push(CachedCollapsedSeg {
                        w_k: (b.width * 100.0).round() as u32,
                        rank: CollapsedBorder::style_rank(b.style),
                        orient: 0,
                        x0: st.v_seam_center[vc] - ext_l,
                        y0: cy - b.width * 0.5,
                        x1: st.v_seam_center[vc + 1] + ext_r,
                        y1: 0.0,
                        horizontal: true,
                        border: b,
                    });
                }
            }
            for r in 0..nr {
                for vc in 0..=nc {
                    let b = st.v_edges[r * v_stride + vc];
                    if !b.is_active() {
                        continue;
                    }
                    let cx = st.v_seam_center[vc];
                    let adj_h_t = {
                        let lf = if vc > 0 {
                            let e = st.h_edges[r * nc + vc - 1];
                            if e.is_active() { e.width } else { 0.0 }
                        } else {
                            0.0
                        };
                        let rt = if vc < nc {
                            let e = st.h_edges[r * nc + vc];
                            if e.is_active() { e.width } else { 0.0 }
                        } else {
                            0.0
                        };
                        lf.max(rt)
                    };
                    let adj_h_b = {
                        let lf = if vc > 0 {
                            let e = st.h_edges[(r + 1) * nc + vc - 1];
                            if e.is_active() { e.width } else { 0.0 }
                        } else {
                            0.0
                        };
                        let rt = if vc < nc {
                            let e = st.h_edges[(r + 1) * nc + vc];
                            if e.is_active() { e.width } else { 0.0 }
                        } else {
                            0.0
                        };
                        lf.max(rt)
                    };
                    let ext_t = b.width.min(adj_h_t) * 0.5;
                    let ext_b = b.width.min(adj_h_b) * 0.5;
                    st.collapsed_segs.push(CachedCollapsedSeg {
                        w_k: (b.width * 100.0).round() as u32,
                        rank: CollapsedBorder::style_rank(b.style),
                        orient: 1,
                        x0: cx - b.width * 0.5,
                        y0: st.h_seam_center[r] - ext_t,
                        x1: 0.0,
                        y1: st.h_seam_center[r + 1] + ext_b,
                        horizontal: false,
                        border: b,
                    });
                }
            }
            st.collapsed_segs
                .sort_by_key(|seg| (seg.w_k, seg.rank, seg.orient));
        }
        if !in_throwaway_probe {
            *tree.state.downcast_mut::<TableLayoutState>() = st;
        }

        layout::Node::with_children(Size::new(grid_w, total_h), positioned)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.traverse(&mut |operation| {
            let mut layouts = layout.children();
            let mut idx = 0;
            if let Some(cap) = &mut self.caption {
                if let Some(cl) = layouts.next() {
                    cap.content
                        .as_widget_mut()
                        .operate(&mut tree.children[idx], cl, renderer, operation);
                }
                idx += 1;
            }
            for row in &mut self.rows {
                for cell in &mut row.cells {
                    if let Some(cl) = layouts.next() {
                        cell.content
                            .as_widget_mut()
                            .operate(&mut tree.children[idx], cl, renderer, operation);
                    }
                    idx += 1;
                }
            }
        });
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if self.has_hover_styles() {
            let bounds = layout.bounds();
            let st = tree.state.downcast_mut::<TableLayoutState>();
            let mut next_row = None;
            let mut next_cell = None;
            if !matches!(event, Event::Mouse(mouse::Event::CursorLeft)) {
                let gx = bounds.x + st.grid_x;
                let gy = bounds.y + st.grid_y;
                for r_idx in 0..st.num_rows.min(self.rows.len()) {
                    let row_rect = Rectangle {
                        x: gx,
                        y: gy + st.row_y[r_idx],
                        width: st.grid_w,
                        height: st.row_heights[r_idx],
                    };
                    if cursor.is_over(row_rect) {
                        next_row = Some(r_idx);
                        for c_idx in 0..st.num_cols.min(self.rows[r_idx].cells.len()) {
                            let cell_rect = Rectangle {
                                x: gx + st.col_x[c_idx],
                                y: row_rect.y,
                                width: st.col_widths[c_idx],
                                height: row_rect.height,
                            };
                            if cursor.is_over(cell_rect) {
                                next_cell = Some((r_idx, c_idx));
                                break;
                            }
                        }
                        break;
                    }
                }
            }
            if st.hovered_row != next_row || st.hovered_cell != next_cell {
                st.hovered_row = next_row;
                st.hovered_cell = next_cell;
                shell.request_redraw();
            }
        }
        let mut layouts = layout.children();
        let mut idx = 0;
        if let Some(cap) = &mut self.caption {
            if let Some(cl) = layouts.next() {
                cap.content.as_widget_mut().update(
                    &mut tree.children[idx],
                    event,
                    cl,
                    cursor,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
            }
            idx += 1;
        }
        for row in &mut self.rows {
            for cell in &mut row.cells {
                if let Some(cl) = layouts.next() {
                    cell.content.as_widget_mut().update(
                        &mut tree.children[idx],
                        event,
                        cl,
                        cursor,
                        renderer,
                        clipboard,
                        shell,
                        viewport,
                    );
                }
                idx += 1;
            }
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let st = tree.state.downcast_ref::<TableLayoutState>();
        let table_text_color = self.text_color.unwrap_or(style.text_color);
        let collapse = self.border_collapse == BorderCollapse::Collapse;

        let grid_bounds = Rectangle {
            x: bounds.x + st.grid_x,
            y: bounds.y + st.grid_y,
            width: st.grid_w,
            height: st.grid_h,
        };

        // 1. Table background & (in separate mode) outer table border.
        let table_r = self
            .border_radius
            .resolve(grid_bounds.width, grid_bounds.height);
        if let Some(bg) = self.bg {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: grid_bounds,
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: corners_to_radius(table_r),
                    },
                    shadow: Shadow::default(),
                    snap: false,
                },
                Background::Color(bg),
            );
        }
        if !collapse && self.border_widths.iter().any(|&w| w > 0.0) {
            crate::borders::draw_borders(
                renderer,
                grid_bounds,
                self.border_widths,
                self.border_colors,
                iss_core::ResolvedEllipticalCorners::from_circular(table_r),
                iss_core::BorderStyles::uniform(self.border_style),
                viewport,
            );
        }

        let mut layouts = layout.children();
        let mut child_idx = 0;

        // 2. Caption background + content.
        if let Some(cap) = &self.caption {
            if let Some(crect) = st.caption_rect {
                let abs_rect = Rectangle {
                    x: bounds.x + crect.x,
                    y: bounds.y + crect.y,
                    width: crect.width,
                    height: crect.height,
                };
                if let Some(cbg) = cap.bg {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: abs_rect,
                            border: Border::default(),
                            shadow: Shadow::default(),
                            snap: false,
                        },
                        Background::Color(cbg),
                    );
                }
            }
            if let Some(cl) = layouts.next() {
                let cstyle = renderer::Style {
                    text_color: cap.text_color.unwrap_or(table_text_color),
                };
                cap.content.as_widget().draw(
                    &tree.children[child_idx],
                    renderer,
                    theme,
                    &cstyle,
                    cl,
                    cursor,
                    viewport,
                );
            }
            child_idx += 1;
        }

        // 3. Cells (background, separate border, and content) using cached zero-alloc coordinates.
        let has_hover = self.has_hover_styles();
        let live_draw_env = has_hover.then(|| {
            crate::selector_ctx::snapshot_current_selector_env_with_theme(
                iss_core::NodeStateFlags::NONE,
                &[],
                iss_core::NodeStateFlags::NONE,
                &[],
                false,
                0,
            )
        });
        let row_count = self.rows.len();
        for (r_idx, row) in self.rows.iter().enumerate() {
            let ry = grid_bounds.y + st.row_y[r_idx];
            let rh = st.row_heights[r_idx];
            let row_rect = Rectangle {
                x: grid_bounds.x,
                y: ry,
                width: grid_bounds.width,
                height: rh,
            };
            let row_over = has_hover && cursor.is_over(row_rect);
            let (eff_row_bg, eff_row_tc) = if row_over {
                if let (Some(rs), Some((bctx, dops, direct))) = (&row.selector_style, &live_draw_env)
                {
                    let mut rctx = bctx.clone();
                    rctx.child_pos = Some(iss_core::ChildPosition::new(r_idx, row_count));
                    rctx.self_states = rctx.self_states.union(iss_core::NodeStateFlags::HOVER);
                    let res = crate::selector_ctx::resolve_cascaded_style(rs, &rctx, dops, direct);
                    let sr = res.as_style_ref();
                    (
                        sr.bg()
                            .or_else(|| sr.bg_color_keyword().and_then(|_| sr.text_color()))
                            .map(crate::to_iced_color),
                        sr.text_color().map(crate::to_iced_color).unwrap_or(table_text_color),
                    )
                } else {
                    (row.bg, row.text_color.unwrap_or(table_text_color))
                }
            } else {
                (row.bg, row.text_color.unwrap_or(table_text_color))
            };
            let cell_count = row.cells.len();
            for (c_idx, cell) in row.cells.iter().enumerate() {
                let cell_rect = Rectangle {
                    x: grid_bounds.x + st.col_x[c_idx],
                    y: ry,
                    width: st.col_widths[c_idx],
                    height: rh,
                };
                let cell_r = if collapse {
                    iss_core::ResolvedCorners::ZERO
                } else {
                    cell.cfg
                        .border_radius
                        .resolve(cell_rect.width, cell_rect.height)
                };
                let (eff_cell_bg, eff_cell_tc) = if has_hover && cursor.is_over(cell_rect) {
                    if let (Some(cs), Some((bctx, dops, direct))) =
                        (&cell.selector_style, &live_draw_env)
                    {
                        let mut cctx = bctx.clone();
                        cctx.child_pos = Some(iss_core::ChildPosition::new(c_idx, cell_count));
                        cctx.self_states =
                            cctx.self_states.union(iss_core::NodeStateFlags::HOVER);
                        let res =
                            crate::selector_ctx::resolve_cascaded_style(cs, &cctx, dops, direct);
                        let sr = res.as_style_ref();
                        (
                            sr.bg()
                                .or_else(|| sr.bg_color_keyword().and_then(|_| sr.text_color()))
                                .map(crate::to_iced_color),
                            sr.text_color().map(crate::to_iced_color),
                        )
                    } else {
                        (cell.cfg.bg, cell.cfg.text_color)
                    }
                } else {
                    (cell.cfg.bg, cell.cfg.text_color)
                };
                let cell_bg = eff_cell_bg.or(eff_row_bg);
                let bg_rect = if collapse
                    && st.num_cols > 0
                    && st.num_rows > 0
                    && st.v_seam_center.len() == st.num_cols + 1
                    && st.h_seam_center.len() == st.num_rows + 1
                {
                    let vc = if st.is_rtl {
                        st.num_cols - 1 - c_idx
                    } else {
                        c_idx
                    };
                    let bx0 = grid_bounds.x + st.v_seam_center[vc];
                    let bx1 = grid_bounds.x + st.v_seam_center[vc + 1];
                    let by0 = grid_bounds.y + st.h_seam_center[r_idx];
                    let by1 = grid_bounds.y + st.h_seam_center[r_idx + 1];
                    Rectangle {
                        x: bx0,
                        y: by0,
                        width: (bx1 - bx0).max(0.0),
                        height: (by1 - by0).max(0.0),
                    }
                } else {
                    cell_rect
                };
                if let Some(bg) = cell_bg {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: bg_rect,
                            border: Border {
                                color: Color::TRANSPARENT,
                                width: 0.0,
                                radius: corners_to_radius(cell_r),
                            },
                            shadow: Shadow::default(),
                            snap: false,
                        },
                        Background::Color(bg),
                    );
                }

                if let Some(cl) = layouts.next() {
                    let cstyle = renderer::Style {
                        text_color: eff_cell_tc.unwrap_or(eff_row_tc),
                    };
                    if cell.cfg.clip_overflow {
                        if let Some(clip) = cell_rect.intersection(viewport) {
                            renderer.with_layer(clip, |r| {
                                cell.content.as_widget().draw(
                                    &tree.children[child_idx],
                                    r,
                                    theme,
                                    &cstyle,
                                    cl,
                                    cursor,
                                    &clip,
                                );
                            });
                        }
                    } else {
                        cell.content.as_widget().draw(
                            &tree.children[child_idx],
                            renderer,
                            theme,
                            &cstyle,
                            cl,
                            cursor,
                            viewport,
                        );
                    }
                }
                child_idx += 1;

                if !collapse && cell.cfg.border_widths.iter().any(|&w| w > 0.0) {
                    crate::borders::draw_borders(
                        renderer,
                        cell_rect,
                        cell.cfg.border_widths,
                        cell.cfg.border_colors,
                        iss_core::ResolvedEllipticalCorners::from_circular(cell_r),
                        iss_core::BorderStyles::uniform(cell.cfg.border_style),
                        viewport,
                    );
                }
            }
        }

        // 4. In `border-collapse` mode, paint shared 1x grid border lines cleanly (zero double seams)
        // honoring resolved CSS 2.1 Section 17.6.2.1 styles (`double > solid > dashed > dotted`, `hidden` omitted).
        if collapse && st.num_cols > 0 && st.num_rows > 0 {
            let paint_collapsed_line =
                |r: &mut Renderer, rect: Rectangle, horizontal: bool, b: CollapsedBorder| {
                    if b.width <= 0.0 || b.color.a <= 0.0 || matches!(b.style, BorderStyle::None | BorderStyle::Hidden) {
                        return;
                    }
                    match b.style {
                        BorderStyle::Solid
                        | BorderStyle::Groove
                        | BorderStyle::Ridge
                        | BorderStyle::Inset
                        | BorderStyle::Outset => {
                            r.fill_quad(
                                renderer::Quad {
                                    bounds: rect,
                                    border: Border::default(),
                                    shadow: Shadow::default(),
                                    snap: false,
                                },
                                Background::Color(b.color),
                            );
                        }
                        BorderStyle::Double if b.width >= 3.0 => {
                            let line_t = (b.width / 3.0).floor().max(1.0);
                            let (r1, r2) = if horizontal {
                                (
                                    Rectangle { height: line_t, ..rect },
                                    Rectangle { y: rect.y + b.width - line_t, height: line_t, ..rect },
                                )
                            } else {
                                (
                                    Rectangle { width: line_t, ..rect },
                                    Rectangle { x: rect.x + b.width - line_t, width: line_t, ..rect },
                                )
                            };
                            for seg in [r1, r2] {
                                r.fill_quad(
                                    renderer::Quad {
                                        bounds: seg,
                                        border: Border::default(),
                                        shadow: Shadow::default(),
                                        snap: false,
                                    },
                                    Background::Color(b.color),
                                );
                            }
                        }
                        BorderStyle::Dashed | BorderStyle::Dotted => {
                            let (dash, gap) = if b.style == BorderStyle::Dotted {
                                (b.width.max(1.0), b.width.max(1.0))
                            } else {
                                ((b.width * 3.0).max(3.0), (b.width * 2.0).max(2.0))
                            };
                            let step = dash + gap;
                            let len = if horizontal { rect.width } else { rect.height };
                            let mut pos = 0.0f32;
                            while pos < len {
                                let seg_len = dash.min(len - pos);
                                let seg = if horizontal {
                                    Rectangle { x: rect.x + pos, width: seg_len, ..rect }
                                } else {
                                    Rectangle { y: rect.y + pos, height: seg_len, ..rect }
                                };
                                r.fill_quad(
                                    renderer::Quad {
                                        bounds: seg,
                                        border: Border::default(),
                                        shadow: Shadow::default(),
                                        snap: false,
                                    },
                                    Background::Color(b.color),
                                );
                                pos += step;
                            }
                        }
                        _ => {
                            r.fill_quad(
                                renderer::Quad {
                                    bounds: rect,
                                    border: Border::default(),
                                    shadow: Shadow::default(),
                                    snap: false,
                                },
                                Background::Color(b.color),
                            );
                        }
                    }
                };

            // Paint pre-sorted collapsed border segments cached in `TableLayoutState`
            // (`(width, style_rank, orient)` ascending) with zero per-frame Vec alloc or sort.
            for seg in &st.collapsed_segs {
                let rect = if seg.horizontal {
                    let x0 = (grid_bounds.x + seg.x0).round();
                    let x1 = (grid_bounds.x + seg.x1).round();
                    let y0 = (grid_bounds.y + seg.y0).round();
                    Rectangle {
                        x: x0,
                        y: y0,
                        width: (x1 - x0).max(0.0),
                        height: seg.border.width,
                    }
                } else {
                    let x0 = (grid_bounds.x + seg.x0).round();
                    let y0 = (grid_bounds.y + seg.y0).round();
                    let y1 = (grid_bounds.y + seg.y1).round();
                    Rectangle {
                        x: x0,
                        y: y0,
                        width: seg.border.width,
                        height: (y1 - y0).max(0.0),
                    }
                };
                paint_collapsed_line(renderer, rect, seg.horizontal, seg.border);
            }
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let mut layouts = layout.children();
        let mut idx = 0;
        if let Some(cap) = &self.caption {
            if let Some(cl) = layouts.next() {
                let i = cap.content.as_widget().mouse_interaction(
                    &tree.children[idx],
                    cl,
                    cursor,
                    viewport,
                    renderer,
                );
                if i != mouse::Interaction::None {
                    return i;
                }
            }
            idx += 1;
        }
        for row in &self.rows {
            for cell in &row.cells {
                if let Some(cl) = layouts.next() {
                    let i = cell.content.as_widget().mouse_interaction(
                        &tree.children[idx],
                        cl,
                        cursor,
                        viewport,
                        renderer,
                    );
                    if i != mouse::Interaction::None {
                        return i;
                    }
                }
                idx += 1;
            }
        }
        mouse::Interaction::None
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let mut layouts = layout.children();
        let mut child_trees = tree.children.iter_mut();
        let mut overlays: Vec<overlay::Element<'b, Message, Theme, Renderer>> = Vec::new();
        if let Some(cap) = &mut self.caption
            && let (Some(ct), Some(cl)) = (child_trees.next(), layouts.next())
                && let Some(ov) =
                    cap.content
                        .as_widget_mut()
                        .overlay(ct, cl, renderer, viewport, translation)
                {
                    overlays.push(ov);
                }
        for row in &mut self.rows {
            for cell in &mut row.cells {
                if let (Some(ct), Some(cl)) = (child_trees.next(), layouts.next())
                    && let Some(ov) =
                        cell.content
                            .as_widget_mut()
                            .overlay(ct, cl, renderer, viewport, translation)
                    {
                        overlays.push(ov);
                    }
            }
        }
        if overlays.is_empty() {
            None
        } else {
            Some(overlay::Group::with_children(overlays).overlay())
        }
    }
}
