//! Multi-line CSS Flexbox layout widget ([`IssFlex`]).

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::{mouse, Element, Event, Length, Point, Rectangle, Size, Vector};

use iss_core::{
    AlignContent, AlignItems, FlexDirection, FlexWrap, IssLength, JustifyContent, VerticalAlign,
};

use crate::decorators::{has_active_rounded_clip, ChildClampRadiusGuard};
use crate::selector_ctx::{
    collect_preceding_peers, is_selector_tree, take_pending_direct_ops, ChildSelectorGuard,
};
use iss_core::ChildPosition;
use super::{
    align_content_to_distribution, compute_distribution, effective_align_items,
    justify_to_distribution, read_flex_child_meta, resolve_iss_length, FlexGridItemMeta,
};

/// `gap-x/y`, all 8 `justify-*`, all 9 `content-*`, all 5 `items-*`, and all 6 `self-*`.
pub struct IssFlex<'a, Message, Theme, Renderer> {
    children: Vec<Element<'a, Message, Theme, Renderer>>,
    direction: FlexDirection,
    wrap: FlexWrap,
    gap_x: f32,
    gap_y: f32,
    justify_content: JustifyContent,
    align_content: AlignContent,
    align_items: AlignItems,
    width: Length,
    height: Length,
    already_rtl_flipped: bool,
}

impl<'a, Message, Theme, Renderer> IssFlex<'a, Message, Theme, Renderer> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        children: Vec<Element<'a, Message, Theme, Renderer>>,
        direction: FlexDirection,
        wrap: FlexWrap,
        gap_x: f32,
        gap_y: f32,
        justify_content: JustifyContent,
        align_content: AlignContent,
        align_items: AlignItems,
        width: Length,
        height: Length,
    ) -> Self {
        Self {
            children,
            direction,
            wrap,
            gap_x,
            gap_y,
            justify_content,
            align_content,
            align_items,
            width,
            height,
            already_rtl_flipped: false,
        }
    }

    /// Marks whether `direction` was already flipped for RTL by `StyleRef::resolve_viewport`.
    #[inline]
    pub fn with_rtl_flipped(mut self, flipped: bool) -> Self {
        self.already_rtl_flipped = flipped;
        self
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct FlexPaintOrderState {
    pub(super) ordered_indices: Vec<usize>,
}

#[cfg(feature = "wgpu")]
#[inline]
pub(crate) fn is_flex_grid_tree(tree: &Tree) -> bool {
    tree.tag == tree::Tag::of::<FlexPaintOrderState>()
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssFlex<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<FlexPaintOrderState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(FlexPaintOrderState::default())
    }

    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.children);
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let dyn_ov = crate::container_query::take_pending_layout_override();
        let eff_dir = dyn_ov.and_then(|o| o.flex_direction).unwrap_or(self.direction);
        let eff_wrap = dyn_ov.and_then(|o| o.flex_wrap).unwrap_or(self.wrap);
        let eff_gap_x = dyn_ov.and_then(|o| o.gap_x).unwrap_or(self.gap_x);
        let eff_gap_y = dyn_ov.and_then(|o| o.gap_y).unwrap_or(self.gap_y);
        let eff_justify = dyn_ov
            .and_then(|o| o.justify_content)
            .unwrap_or(self.justify_content);
        let eff_align_content = dyn_ov
            .and_then(|o| o.align_content)
            .unwrap_or(self.align_content);
        let eff_align_items = dyn_ov
            .and_then(|o| o.align_items)
            .unwrap_or(self.align_items);
        let eff_rtl_flipped = dyn_ov.map_or(self.already_rtl_flipped, |o| o.rtl_flipped);

        let is_row = matches!(eff_dir, FlexDirection::Row | FlexDirection::RowReverse);
        let tls_rtl = crate::selector_ctx::is_current_direction_rtl();
        let row_rtl_flip = is_row && tls_rtl && !eff_rtl_flipped;
        let col_rtl_cross = !is_row && (tls_rtl || eff_rtl_flipped);
        let main_reverse =
            matches!(eff_dir, FlexDirection::RowReverse | FlexDirection::ColReverse) ^ row_rtl_flip;
        let n = self.children.len();
        let direct_ops = take_pending_direct_ops();
        let peer_snaps = collect_preceding_peers(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(is_selector_tree);

        let (min_main, max_main, min_cross, max_cross, main_len_spec, cross_len_spec) = if is_row {
            (
                limits.min().width,
                limits.max().width,
                limits.min().height,
                limits.max().height,
                self.width,
                self.height,
            )
        } else {
            (
                limits.min().height,
                limits.max().height,
                limits.min().width,
                limits.max().width,
                self.height,
                self.width,
            )
        };

        if n == 0 {
            tree.state
                .downcast_mut::<FlexPaintOrderState>()
                .ordered_indices
                .clear();
            let resolved = limits.resolve(self.width, self.height, Size::ZERO);
            return layout::Node::new(resolved);
        }

        let gap_main = if is_row { eff_gap_x } else { eff_gap_y };
        let gap_cross = if is_row { eff_gap_y } else { eff_gap_x };

        let tight_main = max_main.is_finite() && (max_main - min_main).abs() < 1e-3 && max_main > 0.0;
        let tight_cross =
            max_cross.is_finite() && (max_cross - min_cross).abs() < 1e-3 && max_cross > 0.0;
        let definite_main = max_main.is_finite() && (!matches!(main_len_spec, Length::Shrink) || tight_main);
        let definite_cross =
            max_cross.is_finite() && (!matches!(cross_len_spec, Length::Shrink) || tight_cross);
        let avail_main = if max_main.is_finite() {
            max_main
        } else {
            f32::INFINITY
        };
        let avail_cross = if max_cross.is_finite() {
            max_cross
        } else {
            f32::INFINITY
        };

        // 1. Read child metadata and compute stable visual order (`order-*`),
        // skipping children dynamically hidden under `@container` / selector queries.
        let mut hidden_mask = vec![false; n];
        if need_sel {
            let probe_limits = layout::Limits::new(Size::ZERO, limits.max());
            for i in 0..n {
                if crate::selector_ctx::is_selector_tree_may_hide(&tree.children[i]) {
                    let peers = peer_snaps.as_ref().map_or(&[][..], |v| v[i].as_slice());
                    let _sel_guard =
                        ChildSelectorGuard::enter(ChildPosition::new(i, n), &direct_ops, peers);
                    let _ = self.children[i].as_widget_mut().layout(
                        &mut tree.children[i],
                        renderer,
                        &probe_limits,
                    );
                    if crate::selector_ctx::is_selector_tree_hidden(&tree.children[i]) {
                        hidden_mask[i] = true;
                    }
                }
            }
        }
        let metas: Vec<FlexGridItemMeta> = self
            .children
            .iter()
            .enumerate()
            .map(|(i, c)| read_flex_child_meta(c, &tree.children[i], is_row))
            .collect();

        let mut ordered: Vec<usize> = (0..n).filter(|&i| !hidden_mask[i]).collect();
        ordered.sort_by_key(|&i| metas[i].order);
        tree.state
            .downcast_mut::<FlexPaintOrderState>()
            .ordered_indices = ordered.clone();

        if ordered.is_empty() {
            let final_nodes = (0..n).map(|_| layout::Node::new(Size::ZERO)).collect();
            let resolved = limits.resolve(self.width, self.height, Size::ZERO);
            return layout::Node::with_children(resolved, final_nodes);
        }

        // 2. Compute each item's flex base size and hypothetical main size,
        // caching probe layout nodes so unshrunk/ungrown items skip redundant Pass 2 re-layout.
        let mut base_main = vec![0.0_f32; n];
        let mut hypo_main = vec![0.0_f32; n];
        let mut item_min_main = vec![0.0_f32; n];
        let mut item_max_main = vec![f32::INFINITY; n];
        let mut probe_nodes: Vec<Option<layout::Node>> = (0..n).map(|_| None).collect();
        let mut probe_stretched_to: Vec<Option<f32>> = vec![None; n];
        let single_line_definite_cross = eff_wrap == FlexWrap::Nowrap && definite_cross;

        for &i in &ordered {
            let m = metas[i];
            let child_size = self.children[i].as_widget().size();
            let dyn_selector_child = is_selector_tree(&tree.children[i])
                || crate::iss_box::downcast_box_tree_state(
                    crate::iss_box::unwrap_transparent_scopes(&tree.children[i]),
                )
                .is_some_and(|st| st.resize_state.as_deref().and_then(|r| r.size).is_some());
            let eff_align = effective_align_items(eff_align_items, m.align_self);
            let explicit_cross = if is_row {
                m.has_explicit_height || matches!(child_size.height, Length::Fixed(_))
            } else {
                m.has_explicit_width || matches!(child_size.width, Length::Fixed(_))
            };
            let pre_stretch_cross =
                single_line_definite_cross && eff_align == AlignItems::Stretch && !explicit_cross;
            let cross_min = if pre_stretch_cross { avail_cross } else { 0.0 };
            let (min_m_opt, max_m_opt, explicit_m, fixed_m) = if is_row {
                (
                    m.min_width,
                    m.max_width,
                    m.has_explicit_width,
                    if dyn_selector_child {
                        None
                    } else {
                        match child_size.width {
                            Length::Fixed(px) => Some(px),
                            _ => None,
                        }
                    },
                )
            } else {
                (
                    m.min_height,
                    m.max_height,
                    m.has_explicit_height,
                    if dyn_selector_child {
                        None
                    } else {
                        match child_size.height {
                            Length::Fixed(px) => Some(px),
                            _ => None,
                        }
                    },
                )
            };

            let imin = resolve_iss_length(min_m_opt, avail_main).unwrap_or(0.0);
            let imax = resolve_iss_length(max_m_opt, avail_main).unwrap_or(f32::INFINITY);
            item_min_main[i] = imin;
            item_max_main[i] = imax.max(imin);

            let min_box_m = if is_row { m.min_box_x } else { m.min_box_y };
            let base = if let Some(basis_len) = m.flex_basis {
                if let Some(resolved) = resolve_iss_length(Some(basis_len), avail_main) {
                    resolved.max(min_box_m)
                } else if let Some(fx) = fixed_m {
                    fx
                } else {
                    // `basis-auto`
                    let probe_limits = if is_row {
                        let pw = if explicit_m && avail_main.is_finite() {
                            avail_main
                        } else {
                            f32::INFINITY
                        };
                        layout::Limits::new(Size::new(0.0, cross_min), Size::new(pw, avail_cross))
                    } else {
                        let ph = if explicit_m && avail_main.is_finite() {
                            avail_main
                        } else {
                            f32::INFINITY
                        };
                        layout::Limits::new(Size::new(cross_min, 0.0), Size::new(avail_cross, ph))
                    };
                    let _sel_guard = need_sel.then(|| {
                        let peers = peer_snaps.as_ref().map_or(&[][..], |v| v[i].as_slice());
                        ChildSelectorGuard::enter(ChildPosition::new(i, n), &direct_ops, peers)
                    });
                    let probe = self.children[i].as_widget_mut().layout(
                        &mut tree.children[i],
                        renderer,
                        &probe_limits,
                    );
                    let pm = if is_row {
                        probe.size().width
                    } else {
                        probe.size().height
                    };
                    probe_nodes[i] = Some(probe);
                    if pre_stretch_cross {
                        probe_stretched_to[i] = Some(avail_cross);
                    }
                    pm
                }
            } else if let Some(fx) = fixed_m {
                fx
            } else {
                let probe_limits = if is_row {
                    let pw = if explicit_m && avail_main.is_finite() {
                        avail_main
                    } else {
                        f32::INFINITY
                    };
                    layout::Limits::new(Size::new(0.0, cross_min), Size::new(pw, avail_cross))
                } else {
                    let ph = if explicit_m && avail_main.is_finite() {
                        avail_main
                    } else {
                        f32::INFINITY
                    };
                    layout::Limits::new(Size::new(cross_min, 0.0), Size::new(avail_cross, ph))
                };
                let _sel_guard = need_sel.then(|| {
                    let peers = peer_snaps.as_ref().map_or(&[][..], |v| v[i].as_slice());
                    ChildSelectorGuard::enter(ChildPosition::new(i, n), &direct_ops, peers)
                });
                let probe = self.children[i].as_widget_mut().layout(
                    &mut tree.children[i],
                    renderer,
                    &probe_limits,
                );
                let pm = if is_row {
                    probe.size().width
                } else {
                    probe.size().height
                };
                probe_nodes[i] = Some(probe);
                if pre_stretch_cross {
                    probe_stretched_to[i] = Some(avail_cross);
                }
                pm
            };

            base_main[i] = base.max(0.0);
            hypo_main[i] = base_main[i].clamp(item_min_main[i], item_max_main[i]);
        }

        // 3. Collect items into flex lines (`nowrap` vs `wrap` / `wrap-reverse`).
        let mut lines: Vec<Vec<usize>> = Vec::new();
        if eff_wrap == FlexWrap::Nowrap || !avail_main.is_finite() {
            lines.push(ordered.clone());
        } else {
            let mut cur_line: Vec<usize> = Vec::new();
            let mut cur_main: f32 = 0.0;
            for &i in &ordered {
                let add = if cur_line.is_empty() {
                    hypo_main[i]
                } else {
                    gap_main + hypo_main[i]
                };
                if !cur_line.is_empty() && cur_main + add > avail_main + 0.05 {
                    lines.push(cur_line);
                    cur_line = vec![i];
                    cur_main = hypo_main[i];
                } else {
                    cur_line.push(i);
                    cur_main += add;
                }
            }
            if !cur_line.is_empty() {
                lines.push(cur_line);
            }
        }

        // Determine container main size.
        let max_line_hypo: f32 = lines
            .iter()
            .map(|line| {
                let sum: f32 = line.iter().map(|&i| hypo_main[i]).sum();
                sum + gap_main * (line.len().saturating_sub(1) as f32)
            })
            .fold(0.0_f32, f32::max);

        let container_main = if definite_main {
            avail_main
        } else {
            max_line_hypo.clamp(min_main, max_main)
        };

        // 4. Resolve flexible lengths per line (W3C CSS Flexbox Section 9.7).
        let mut final_main = hypo_main.clone();
        let mut shrunk_below_probe = vec![false; n];
        for line in &lines {
            let k = line.len();
            if k == 0 {
                continue;
            }
            let line_gaps = gap_main * ((k - 1) as f32);
            let sum_hypo: f32 = line.iter().map(|&i| hypo_main[i]).sum();
            let growing = container_main - line_gaps - sum_hypo > 0.0;

            let mut frozen = vec![false; k];
            let mut target = vec![0.0_f32; k];

            for (pos, &i) in line.iter().enumerate() {
                let g = metas[i].flex_grow.unwrap_or(0.0);
                let s = metas[i].flex_shrink.unwrap_or(1.0);
                let freeze_now = if growing {
                    g <= 0.0 || base_main[i] > hypo_main[i]
                } else {
                    !definite_main || s <= 0.0 || base_main[i] < hypo_main[i]
                };
                if freeze_now {
                    frozen[pos] = true;
                    target[pos] = hypo_main[i];
                } else {
                    target[pos] = base_main[i];
                }
            }

            for _ in 0..k {
                if frozen.iter().all(|&f| f) {
                    break;
                }
                let used: f32 = line
                    .iter()
                    .enumerate()
                    .map(|(pos, &i)| if frozen[pos] { target[pos] } else { base_main[i] })
                    .sum();
                let mut free = container_main - line_gaps - used;

                if growing {
                    let sum_grow: f32 = line
                        .iter()
                        .enumerate()
                        .filter(|&(pos, _)| !frozen[pos])
                        .map(|(_, &i)| metas[i].flex_grow.unwrap_or(0.0))
                        .sum();
                    if sum_grow <= 0.0 || free <= 0.0 {
                        for (pos, &i) in line.iter().enumerate() {
                            if !frozen[pos] {
                                target[pos] = hypo_main[i];
                                frozen[pos] = true;
                            }
                        }
                        break;
                    }
                    if sum_grow < 1.0 {
                        let initial_free = container_main - line_gaps - sum_hypo;
                        free = free.min(initial_free * sum_grow);
                    }
                    for (pos, &i) in line.iter().enumerate() {
                        if !frozen[pos] {
                            let g = metas[i].flex_grow.unwrap_or(0.0);
                            target[pos] = base_main[i] + free * (g / sum_grow);
                        }
                    }
                } else {
                    let sum_scaled: f32 = line
                        .iter()
                        .enumerate()
                        .filter(|&(pos, _)| !frozen[pos])
                        .map(|(_, &i)| {
                            let s = metas[i].flex_shrink.unwrap_or(1.0);
                            s * base_main[i]
                        })
                        .sum();
                    if sum_scaled <= 0.0 || free >= 0.0 {
                        for (pos, &i) in line.iter().enumerate() {
                            if !frozen[pos] {
                                target[pos] = hypo_main[i];
                                frozen[pos] = true;
                            }
                        }
                        break;
                    }
                    let sum_shrink: f32 = line
                        .iter()
                        .enumerate()
                        .filter(|&(pos, _)| !frozen[pos])
                        .map(|(_, &i)| metas[i].flex_shrink.unwrap_or(1.0))
                        .sum();
                    if sum_shrink < 1.0 {
                        let initial_free = container_main - line_gaps - sum_hypo;
                        free = free.max(initial_free * sum_shrink);
                    }
                    for (pos, &i) in line.iter().enumerate() {
                        if !frozen[pos] {
                            let s = metas[i].flex_shrink.unwrap_or(1.0);
                            let scaled = s * base_main[i];
                            target[pos] = (base_main[i] + free * (scaled / sum_scaled)).max(0.0);
                        }
                    }
                }

                // Clamp violations
                let mut total_violation: f32 = 0.0;
                let mut clamped = vec![0.0_f32; k];
                for (pos, &i) in line.iter().enumerate() {
                    if !frozen[pos] {
                        let c = target[pos].clamp(item_min_main[i], item_max_main[i]);
                        clamped[pos] = c;
                        total_violation += c - target[pos];
                    }
                }
                if total_violation.abs() < 1e-4 {
                    for pos in 0..k {
                        if !frozen[pos] {
                            target[pos] = clamped[pos];
                            frozen[pos] = true;
                        }
                    }
                    break;
                } else if total_violation > 0.0 {
                    for pos in 0..k {
                        if !frozen[pos] && clamped[pos] > target[pos] + 1e-4 {
                            target[pos] = clamped[pos];
                            frozen[pos] = true;
                        }
                    }
                } else {
                    for pos in 0..k {
                        if !frozen[pos] && clamped[pos] < target[pos] - 1e-4 {
                            target[pos] = clamped[pos];
                            frozen[pos] = true;
                        }
                    }
                }
            }

            for (pos, &i) in line.iter().enumerate() {
                final_main[i] = target[pos].max(0.0);
                if final_main[i] + 1e-3 < base_main[i] {
                    shrunk_below_probe[i] = true;
                }
            }
        }

        // 5. Measure each item's natural cross size at its resolved `final_main`,
        // reusing Pass 1 probe nodes whenever `final_main == base_main` (eliminates O(3^D) blowup).
        let mut nodes: Vec<Option<layout::Node>> = (0..n).map(|_| None).collect();
        let mut node_stretched_to: Vec<Option<f32>> = vec![None; n];
        let mut item_cross = vec![0.0_f32; n];
        let mut item_baseline = vec![0.0_f32; n];

        for line in &lines {
            for &i in line {
                let m = metas[i];
                let can_reuse_probe = probe_nodes[i].is_some()
                    && !shrunk_below_probe[i]
                    && (final_main[i] - base_main[i]).abs() < 1e-3;
                let node = if can_reuse_probe {
                    node_stretched_to[i] = probe_stretched_to[i];
                    probe_nodes[i].take().expect("checked")
                } else {
                    let child_size = self.children[i].as_widget().size();
                    let eff_align = effective_align_items(eff_align_items, m.align_self);
                    let explicit_cross = if is_row {
                        m.has_explicit_height || matches!(child_size.height, Length::Fixed(_))
                    } else {
                        m.has_explicit_width || matches!(child_size.width, Length::Fixed(_))
                    };
                    let pre_stretch_cross = single_line_definite_cross
                        && eff_align == AlignItems::Stretch
                        && !explicit_cross;
                    let cross_min = if pre_stretch_cross { avail_cross } else { 0.0 };
                    // Give a tiny 0.25px upper slack on unshrunk auto-sized items so f32 padding
                    // subtraction inside buttons/boxes never falsely wraps single-line text labels.
                    let has_explicit_basis = m
                        .flex_basis
                        .is_some_and(|b| !matches!(b, IssLength::Auto));
                    let slack = if !shrunk_below_probe[i]
                        && !has_explicit_basis
                        && (final_main[i] - base_main[i]).abs() < 1e-3
                    {
                        0.25
                    } else {
                        0.0
                    };
                    let c_limits = if is_row {
                        layout::Limits::new(
                            Size::new(final_main[i], cross_min),
                            Size::new(final_main[i] + slack, avail_cross),
                        )
                    } else {
                        layout::Limits::new(
                            Size::new(cross_min, final_main[i]),
                            Size::new(avail_cross, final_main[i] + slack),
                        )
                    };
                    let _sel_guard = need_sel.then(|| {
                        let peers = peer_snaps.as_ref().map_or(&[][..], |v| v[i].as_slice());
                        ChildSelectorGuard::enter(ChildPosition::new(i, n), &direct_ops, peers)
                    });
                    if pre_stretch_cross {
                        node_stretched_to[i] = Some(avail_cross);
                    }
                    self.children[i]
                        .as_widget_mut()
                        .layout(&mut tree.children[i], renderer, &c_limits)
                };
                let sz = node.size();
                let cr = if is_row { sz.height } else { sz.width };
                item_cross[i] = cr;
                item_baseline[i] = m.baseline_hint.unwrap_or(cr);
                nodes[i] = Some(node);
            }
        }

        // 6. Compute line cross sizes and `align-content` line positions.
        let mut line_cross: Vec<f32> = lines
            .iter()
            .map(|line| {
                let mut max_c: f32 = 0.0;
                let mut max_asc: f32 = 0.0;
                let mut max_desc: f32 = 0.0;
                let mut has_baseline = false;
                for &i in line {
                    let eff_align = effective_align_items(eff_align_items, metas[i].align_self);
                    if eff_align == AlignItems::Baseline && is_row {
                        has_baseline = true;
                        let asc = item_baseline[i];
                        let desc = (item_cross[i] - asc).max(0.0);
                        max_asc = max_asc.max(asc);
                        max_desc = max_desc.max(desc);
                    } else {
                        max_c = max_c.max(item_cross[i]);
                    }
                }
                if has_baseline {
                    max_c.max(max_asc + max_desc)
                } else {
                    max_c
                }
            })
            .collect();

        let num_lines = lines.len();
        let total_lines_cross: f32 =
            line_cross.iter().sum::<f32>() + gap_cross * (num_lines.saturating_sub(1) as f32);

        let container_cross = if definite_cross {
            avail_cross
        } else {
            total_lines_cross.clamp(min_cross, max_cross)
        };

        // Single-line `nowrap` expands line cross to container cross; multi-line or `wrap` applies `align-content`.
        let mut line_cross_pos = vec![0.0_f32; num_lines];
        if eff_wrap == FlexWrap::Nowrap && num_lines == 1 && definite_cross {
            line_cross[0] = container_cross;
            line_cross_pos[0] = 0.0;
        } else if definite_cross {
            let free_cross = (container_cross - total_lines_cross).max(0.0);
            if matches!(eff_align_content, AlignContent::Normal | AlignContent::Stretch)
                && free_cross > 0.0
                && num_lines > 0
            {
                let add = free_cross / (num_lines as f32);
                for lc in &mut line_cross {
                    *lc += add;
                }
                let mut cur = 0.0;
                for l in 0..num_lines {
                    line_cross_pos[l] = cur;
                    cur += line_cross[l] + gap_cross;
                }
            } else {
                let (lead, between) = compute_distribution(
                    free_cross,
                    num_lines,
                    align_content_to_distribution(eff_align_content),
                );
                let mut cur = lead;
                for l in 0..num_lines {
                    line_cross_pos[l] = cur;
                    cur += line_cross[l] + gap_cross + between;
                }
            }
        } else {
            let mut cur = 0.0;
            for l in 0..num_lines {
                line_cross_pos[l] = cur;
                cur += line_cross[l] + gap_cross;
            }
        }

        if eff_wrap == FlexWrap::WrapReverse {
            for l in 0..num_lines {
                line_cross_pos[l] = (container_cross - line_cross_pos[l] - line_cross[l]).max(0.0);
            }
        }

        // 7. Re-layout stretched items and place every child at its exact (x, y).
        let mut placed: Vec<Option<layout::Node>> = (0..n).map(|_| None).collect();

        for (l_idx, line) in lines.iter().enumerate() {
            let k = line.len();
            let lc = line_cross[l_idx];
            let lpos = line_cross_pos[l_idx];

            // Compute line baseline for `items-baseline` / `self-baseline` / `vertical-align` in row flex.
            let line_max_baseline: f32 = if is_row {
                line.iter()
                    .filter(|&&i| {
                        effective_align_items(eff_align_items, metas[i].align_self)
                            == AlignItems::Baseline
                            || matches!(metas[i].vertical_align, Some(VerticalAlign::Baseline))
                    })
                    .map(|&i| item_baseline[i])
                    .fold(0.0_f32, f32::max)
            } else {
                0.0
            };

            let used_main: f32 =
                line.iter().map(|&i| final_main[i]).sum::<f32>() + gap_main * (k.saturating_sub(1) as f32);
            let free_main = (container_main - used_main).max(0.0);
            let (lead_main, between_main) =
                compute_distribution(free_main, k, justify_to_distribution(eff_justify));

            // Precompute effective CSS line-box bottom when vertical-align items (e.g. `align-sub`)
            // extend below the nominal line cross size `lc`.
            let mut effective_lc = lc;
            if is_row {
                let base_y = if line_max_baseline > 0.0 {
                    line_max_baseline
                } else {
                    lc * 0.72
                };
                for &idx in line {
                    let m = metas[idx];
                    if let Some(va) = m.vertical_align {
                        if let Some(ref nd) = nodes[idx] {
                            let h = nd.size().height;
                            let off = match va {
                                VerticalAlign::Sub => (base_y - item_baseline[idx] + 4.0).round(),
                                VerticalAlign::Baseline => (base_y - item_baseline[idx]).round().max(0.0),
                                VerticalAlign::Px(px) => (base_y - item_baseline[idx] - px).round(),
                                _ => 0.0,
                            };
                            effective_lc = effective_lc.max(off + h);
                        }
                    }
                }
            }

            let mut cur_main = lead_main;
            for &i in line {
                let m = metas[i];
                let eff_align = effective_align_items(eff_align_items, m.align_self);
                let explicit_cross = if is_row {
                    m.has_explicit_height
                        || matches!(self.children[i].as_widget().size().height, Length::Fixed(_))
                } else {
                    m.has_explicit_width
                        || matches!(self.children[i].as_widget().size().width, Length::Fixed(_))
                };

                let already_stretched = node_stretched_to[i]
                    .is_some_and(|s| (s - lc).abs() < 1e-3)
                    || (item_cross[i] - lc).abs() < 1e-3;
                let node = if eff_align == AlignItems::Stretch && !explicit_cross && !already_stretched {
                    let stretch_limits = if is_row {
                        layout::Limits::new(
                            Size::new(final_main[i], lc),
                            Size::new(final_main[i], lc),
                        )
                    } else {
                        layout::Limits::new(
                            Size::new(lc, final_main[i]),
                            Size::new(lc, final_main[i]),
                        )
                    };
                    let _sel_guard = need_sel.then(|| {
                        let peers = peer_snaps.as_ref().map_or(&[][..], |v| v[i].as_slice());
                        ChildSelectorGuard::enter(ChildPosition::new(i, n), &direct_ops, peers)
                    });
                    self.children[i].as_widget_mut().layout(
                        &mut tree.children[i],
                        renderer,
                        &stretch_limits,
                    )
                } else {
                    nodes[i].take().unwrap()
                };

                let actual_cross = if is_row {
                    node.size().height
                } else {
                    node.size().width
                };

                let cross_off = if let (true, Some(va)) = (is_row, m.vertical_align) {
                    let ref_fs = if m.font_size > 0.0 { m.font_size } else { 16.0 };
                    let base_y = if line_max_baseline > 0.0 {
                        line_max_baseline
                    } else {
                        effective_lc * 0.72
                    };
                    match va {
                        VerticalAlign::Top | VerticalAlign::TextTop => 0.0,
                        VerticalAlign::Middle => {
                            if line_max_baseline > 0.0 {
                                (base_y - ref_fs * 0.25 - actual_cross * 0.5).round().max(0.0)
                            } else {
                                ((effective_lc - actual_cross) * 0.5).round()
                            }
                        }
                        VerticalAlign::Bottom | VerticalAlign::TextBottom => (effective_lc - actual_cross).max(0.0),
                        VerticalAlign::Baseline => (base_y - item_baseline[i]).round().max(0.0),
                        VerticalAlign::Sub => (base_y - item_baseline[i] + 4.0).round(),
                        VerticalAlign::Super => (base_y - item_baseline[i] - 6.0).round(),
                        VerticalAlign::Px(px) => (base_y - item_baseline[i] - px).round(),
                    }
                } else {
                    let cross_rev = (eff_wrap == FlexWrap::WrapReverse) ^ col_rtl_cross;
                    match eff_align {
                        AlignItems::Start | AlignItems::Stretch => {
                            if cross_rev {
                                (lc - actual_cross).max(0.0)
                            } else {
                                0.0
                            }
                        }
                        AlignItems::End => {
                            if cross_rev {
                                0.0
                            } else {
                                (lc - actual_cross).max(0.0)
                            }
                        }
                        AlignItems::Center => {
                            let off = ((lc - actual_cross) * 0.5).max(0.0);
                            if is_row { off.round() } else { off }
                        }
                        AlignItems::Baseline => {
                            if is_row {
                                (line_max_baseline - item_baseline[i]).max(0.0)
                            } else {
                                0.0
                            }
                        }
                    }
                };

                let raw_main_coord = if main_reverse {
                    container_main - cur_main - final_main[i]
                } else {
                    cur_main
                };
                let main_coord = if matches!(
                    eff_justify,
                    JustifyContent::Center
                        | JustifyContent::End
                        | JustifyContent::Around
                        | JustifyContent::Evenly
                ) {
                    raw_main_coord.round()
                } else {
                    raw_main_coord
                };
                let cross_coord = lpos + cross_off;

                let pt = if is_row {
                    Point::new(main_coord, cross_coord)
                } else {
                    Point::new(cross_coord, main_coord)
                };
                placed[i] = Some(node.move_to(pt));
                cur_main += final_main[i] + gap_main + between_main;
            }
        }

        let final_nodes: Vec<layout::Node> = placed
            .into_iter()
            .map(|opt| opt.unwrap_or_else(|| layout::Node::new(Size::ZERO)))
            .collect();
        let final_size = if is_row {
            Size::new(container_main, container_cross)
        } else {
            Size::new(container_cross, container_main)
        };
        let resolved = limits.resolve(self.width, self.height, final_size);
        layout::Node::with_children(resolved, final_nodes)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.traverse(&mut |operation| {
            for ((child, child_tree), child_layout) in self
                .children
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
            {
                child
                    .as_widget_mut()
                    .operate(child_tree, child_layout, renderer, operation);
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
        let layouts: Vec<Layout<'_>> = layout.children().collect();
        let order = tree
            .state
            .downcast_ref::<FlexPaintOrderState>()
            .ordered_indices
            .clone();
        for &idx in order.iter().rev() {
            if idx < self.children.len() && idx < layouts.len() {
                self.children[idx].as_widget_mut().update(
                    &mut tree.children[idx],
                    event,
                    layouts[idx],
                    cursor,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
                if shell.is_event_captured() {
                    return;
                }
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
        let layouts: Vec<Layout<'_>> = layout.children().collect();
        let order = &tree
            .state
            .downcast_ref::<FlexPaintOrderState>()
            .ordered_indices;
        let clip_active = has_active_rounded_clip();
        let n = self.children.len();
        let direct_ops = take_pending_direct_ops();
        let peer_snaps = collect_preceding_peers(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(is_selector_tree);
        for &idx in order {
            if idx < self.children.len() && idx < layouts.len() {
                let _sel_guard = need_sel.then(|| {
                    let peers = peer_snaps.as_ref().map_or(&[][..], |v| v[idx].as_slice());
                    ChildSelectorGuard::enter(ChildPosition::new(idx, n), &direct_ops, peers)
                });
                let _r = if clip_active {
                    Some(ChildClampRadiusGuard::set_for_bounds(layouts[idx].bounds()))
                } else {
                    None
                };
                self.children[idx].as_widget().draw(
                    &tree.children[idx],
                    renderer,
                    theme,
                    style,
                    layouts[idx],
                    cursor,
                    viewport,
                );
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
        let layouts: Vec<Layout<'_>> = layout.children().collect();
        let order = &tree
            .state
            .downcast_ref::<FlexPaintOrderState>()
            .ordered_indices;
        for &idx in order.iter().rev() {
            if idx < self.children.len() && idx < layouts.len() {
                let inter = self.children[idx].as_widget().mouse_interaction(
                    &tree.children[idx],
                    layouts[idx],
                    cursor,
                    viewport,
                    renderer,
                );
                if inter != mouse::Interaction::None {
                    return inter;
                }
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
        overlay::from_children(&mut self.children, tree, layout, renderer, viewport, translation)
    }
}

impl<'a, Message, Theme, Renderer> From<IssFlex<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(flex: IssFlex<'a, Message, Theme, Renderer>) -> Self {
        Element::new(flex)
    }
}
