//! Milestone 6 Flexbox & 2D CSS Grid layout engines for ISS:
//! - [`IssFlexGridMeta`] (child metadata carrying `flex-basis`, `flex-grow`, `flex-shrink`,
//!   `order`, `col-*`, `row-*`, `align-self`, `justify-self`, and sizing hints)
//! - [`IssFlex`] (full W3C CSS Flexible Box Level 1 engine: `row`, `row-reverse`, `col`,
//!   `col-reverse`, `nowrap`, `wrap`, `wrap-reverse`, `basis-*`, `flex-*`, `grow-*`, `shrink-*`,
//!   stable `order-*`, `gap-x/y`, all 8 `justify-*`, all 9 `content-*`, all 5 `items-*`, all 6 `self-*`)
//! - [`IssGrid`] (full W3C CSS Grid Level 1 engine: explicit `grid-cols-*`/`grid-rows-*` templates
//!   including custom tracks & `minmax`, `col-start/end/span/full`, `row-start/end/span/full`,
//!   true 2D occupancy-matrix auto-placement with `grid-flow-row/col/dense`, `auto-cols-*`,
//!   `auto-rows-*`, stable `order-*`, `gap-x/y`, and full 2D `justify-*`/`content-*`/`items-*`/`self-*`/`place-*`)

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::{event, mouse, Element, Event, Length, Point, Rectangle, Size, Vector};

use iss_core::{
    AlignContent, AlignItems, AlignSelf, FlexDirection, FlexWrap, GridAutoFlow, GridLine,
    GridTemplate, GridTrack, GridTrackBound, IssLength, JustifyContent, JustifyItems, JustifySelf,
    VerticalAlign,
};

use crate::decorators::{has_active_rounded_clip, ChildClampRadiusGuard};
use crate::iss_box::IssItemMeta;

/// Child item metadata stored inside [`IssItemMeta`] on [`crate::IssBox`] for [`IssFlex`] and [`IssGrid`].
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct FlexGridItemMeta {
    pub(crate) flex_basis: Option<IssLength>,
    pub(crate) flex_grow: Option<f32>,
    pub(crate) flex_shrink: Option<f32>,
    pub(crate) order: i32,
    pub(crate) grid_col_start: Option<GridLine>,
    pub(crate) grid_col_end: Option<GridLine>,
    pub(crate) grid_row_start: Option<GridLine>,
    pub(crate) grid_row_end: Option<GridLine>,
    pub(crate) align_self: Option<AlignSelf>,
    pub(crate) justify_self: Option<JustifySelf>,
    pub(crate) has_explicit_width: bool,
    pub(crate) has_explicit_height: bool,
    pub(crate) min_width: Option<IssLength>,
    pub(crate) max_width: Option<IssLength>,
    pub(crate) min_height: Option<IssLength>,
    pub(crate) max_height: Option<IssLength>,
    pub(crate) baseline_hint: Option<f32>,
    pub(crate) vertical_align: Option<VerticalAlign>,
    pub(crate) font_size: f32,
    pub(crate) min_box_x: f32,
    pub(crate) min_box_y: f32,
}

fn read_child_meta<Message, Theme, Renderer>(
    child: &Element<'_, Message, Theme, Renderer>,
    child_tree: &Tree,
) -> FlexGridItemMeta
where
    Renderer: iced::advanced::Renderer,
{
    if child_tree.tag == tree::Tag::of::<IssItemMeta>() {
        let meta = *child_tree.state.downcast_ref::<IssItemMeta>();
        if meta.has_flex_grid {
            return meta.flex_grid;
        }
    }
    let hint = child.as_widget().size();
    FlexGridItemMeta {
        has_explicit_width: !matches!(hint.width, Length::Shrink),
        has_explicit_height: !matches!(hint.height, Length::Shrink),
        ..Default::default()
    }
}

fn resolve_iss_length(len: Option<IssLength>, container_axis: f32) -> Option<f32> {
    match len? {
        IssLength::Px(px) => Some(px),
        IssLength::Full
        | IssLength::Screen
        | IssLength::Svw
        | IssLength::Lvw
        | IssLength::Dvw
        | IssLength::Svh
        | IssLength::Lvh
        | IssLength::Dvh
            if container_axis.is_finite() =>
        {
            Some(container_axis)
        }
        IssLength::Percent(p) if container_axis.is_finite() => Some(container_axis * (p / 100.0)),
        IssLength::Percent(0.0) => Some(0.0),
        IssLength::Fraction(n, d) if container_axis.is_finite() && d > 0 => {
            Some(container_axis * (f32::from(n) / f32::from(d)))
        }
        IssLength::Ch(c) => Some(c * 8.0),
        _ => None,
    }
}

fn compute_distribution(
    free_space: f32,
    count: usize,
    mode_kind: DistributionMode,
) -> (f32, f32) {
    let free = free_space.max(0.0);
    if count == 0 || free <= 0.0 {
        return (0.0, 0.0);
    }
    match mode_kind {
        DistributionMode::Start => (0.0, 0.0),
        DistributionMode::End => (free, 0.0),
        DistributionMode::Center => (free * 0.5, 0.0),
        DistributionMode::Between => {
            if count > 1 {
                (0.0, free / ((count - 1) as f32))
            } else {
                (0.0, 0.0)
            }
        }
        DistributionMode::Around => {
            // Match Chromium Blink `LayoutUnit` (1/64 px fixed-point): `FromFloatRound` on
            // `free / count` followed by integer `/ 2` for the leading half-slot.
            let between_lu = ((free / (count as f32)) * 64.0).round() as i64;
            let lead_lu = between_lu / 2;
            ((lead_lu as f32) / 64.0, (between_lu as f32) / 64.0)
        }
        DistributionMode::Evenly => {
            let slot = free / ((count + 1) as f32);
            (slot, slot)
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum DistributionMode {
    Start,
    End,
    Center,
    Between,
    Around,
    Evenly,
}

fn justify_to_distribution(j: JustifyContent) -> DistributionMode {
    match j {
        JustifyContent::Normal | JustifyContent::Start | JustifyContent::Stretch => {
            DistributionMode::Start
        }
        JustifyContent::End => DistributionMode::End,
        JustifyContent::Center => DistributionMode::Center,
        JustifyContent::Between => DistributionMode::Between,
        JustifyContent::Around => DistributionMode::Around,
        JustifyContent::Evenly => DistributionMode::Evenly,
    }
}

fn align_content_to_distribution(a: AlignContent) -> DistributionMode {
    match a {
        AlignContent::Normal
        | AlignContent::Start
        | AlignContent::Stretch
        | AlignContent::Baseline => DistributionMode::Start,
        AlignContent::End => DistributionMode::End,
        AlignContent::Center => DistributionMode::Center,
        AlignContent::Between => DistributionMode::Between,
        AlignContent::Around => DistributionMode::Around,
        AlignContent::Evenly => DistributionMode::Evenly,
    }
}

/// Full W3C CSS Flexible Box Level 1 container widget supporting multi-line wrapping,
/// reverse axes, `flex-basis`, `flex-grow`, `flex-shrink`, stable `order` reordering,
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
        }
    }

    #[inline]
    fn is_row(&self) -> bool {
        matches!(self.direction, FlexDirection::Row | FlexDirection::RowReverse)
    }

    #[inline]
    fn is_main_reverse(&self) -> bool {
        matches!(
            self.direction,
            FlexDirection::RowReverse | FlexDirection::ColReverse
        )
    }
}

#[derive(Debug, Clone, Default)]
struct FlexPaintOrderState {
    ordered_indices: Vec<usize>,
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
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let is_row = self.is_row();
        let main_reverse = self.is_main_reverse();
        let n = self.children.len();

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

        let gap_main = if is_row { self.gap_x } else { self.gap_y };
        let gap_cross = if is_row { self.gap_y } else { self.gap_x };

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

        // 1. Read child metadata and compute stable visual order (`order-*`).
        let metas: Vec<FlexGridItemMeta> = self
            .children
            .iter()
            .enumerate()
            .map(|(i, c)| read_child_meta(c, &tree.children[i]))
            .collect();

        let mut ordered: Vec<usize> = (0..n).collect();
        ordered.sort_by_key(|&i| metas[i].order);
        tree.state
            .downcast_mut::<FlexPaintOrderState>()
            .ordered_indices = ordered.clone();

        // 2. Compute each item's flex base size and hypothetical main size.
        let mut base_main = vec![0.0_f32; n];
        let mut hypo_main = vec![0.0_f32; n];
        let mut item_min_main = vec![0.0_f32; n];
        let mut item_max_main = vec![f32::INFINITY; n];

        for &i in &ordered {
            let m = metas[i];
            let child_size = self.children[i].as_widget().size();
            let (min_m_opt, max_m_opt, explicit_m, fixed_m) = if is_row {
                (
                    m.min_width,
                    m.max_width,
                    m.has_explicit_width,
                    match child_size.width {
                        Length::Fixed(px) => Some(px),
                        _ => None,
                    },
                )
            } else {
                (
                    m.min_height,
                    m.max_height,
                    m.has_explicit_height,
                    match child_size.height {
                        Length::Fixed(px) => Some(px),
                        _ => None,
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
                        layout::Limits::new(Size::ZERO, Size::new(pw, avail_cross))
                    } else {
                        let ph = if explicit_m && avail_main.is_finite() {
                            avail_main
                        } else {
                            f32::INFINITY
                        };
                        layout::Limits::new(Size::ZERO, Size::new(avail_cross, ph))
                    };
                    let probe = self.children[i].as_widget().layout(
                        &mut tree.children[i],
                        renderer,
                        &probe_limits,
                    );
                    if is_row {
                        probe.size().width
                    } else {
                        probe.size().height
                    }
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
                    layout::Limits::new(Size::ZERO, Size::new(pw, avail_cross))
                } else {
                    let ph = if explicit_m && avail_main.is_finite() {
                        avail_main
                    } else {
                        f32::INFINITY
                    };
                    layout::Limits::new(Size::ZERO, Size::new(avail_cross, ph))
                };
                let probe = self.children[i].as_widget().layout(
                    &mut tree.children[i],
                    renderer,
                    &probe_limits,
                );
                if is_row {
                    probe.size().width
                } else {
                    probe.size().height
                }
            };

            base_main[i] = base.max(0.0);
            hypo_main[i] = base_main[i].clamp(item_min_main[i], item_max_main[i]);
        }

        // 3. Collect items into flex lines (`nowrap` vs `wrap` / `wrap-reverse`).
        let mut lines: Vec<Vec<usize>> = Vec::new();
        if self.wrap == FlexWrap::Nowrap || !avail_main.is_finite() {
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

        // 5. Measure each item's natural cross size at its resolved `final_main`.
        let mut nodes: Vec<Option<layout::Node>> = (0..n).map(|_| None).collect();
        let mut item_cross = vec![0.0_f32; n];
        let mut item_baseline = vec![0.0_f32; n];

        for line in &lines {
            for &i in line {
                let m = metas[i];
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
                        Size::new(final_main[i], 0.0),
                        Size::new(final_main[i] + slack, avail_cross),
                    )
                } else {
                    layout::Limits::new(
                        Size::new(0.0, final_main[i]),
                        Size::new(avail_cross, final_main[i] + slack),
                    )
                };
                let node =
                    self.children[i]
                        .as_widget()
                        .layout(&mut tree.children[i], renderer, &c_limits);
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
                    let eff_align = effective_align_items(self.align_items, metas[i].align_self);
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
        if self.wrap == FlexWrap::Nowrap && num_lines == 1 && definite_cross {
            line_cross[0] = container_cross;
            line_cross_pos[0] = 0.0;
        } else if definite_cross {
            let free_cross = (container_cross - total_lines_cross).max(0.0);
            if matches!(self.align_content, AlignContent::Normal | AlignContent::Stretch)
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
                    align_content_to_distribution(self.align_content),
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

        if self.wrap == FlexWrap::WrapReverse {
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
                        effective_align_items(self.align_items, metas[i].align_self)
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
                compute_distribution(free_main, k, justify_to_distribution(self.justify_content));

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
                let eff_align = effective_align_items(self.align_items, m.align_self);
                let explicit_cross = if is_row {
                    m.has_explicit_height
                        || matches!(self.children[i].as_widget().size().height, Length::Fixed(_))
                } else {
                    m.has_explicit_width
                        || matches!(self.children[i].as_widget().size().width, Length::Fixed(_))
                };

                let node = if eff_align == AlignItems::Stretch && !explicit_cross {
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
                    self.children[i].as_widget().layout(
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
                    match eff_align {
                        AlignItems::Start | AlignItems::Stretch => {
                            if self.wrap == FlexWrap::WrapReverse {
                                (lc - actual_cross).max(0.0)
                            } else {
                                0.0
                            }
                        }
                        AlignItems::End => {
                            if self.wrap == FlexWrap::WrapReverse {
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
                    self.justify_content,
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

        let final_nodes: Vec<layout::Node> = placed.into_iter().map(Option::unwrap).collect();
        let final_size = if is_row {
            Size::new(container_main, container_cross)
        } else {
            Size::new(container_cross, container_main)
        };
        let resolved = limits.resolve(self.width, self.height, final_size);
        layout::Node::with_children(resolved, final_nodes)
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        for ((child, child_tree), child_layout) in self
            .children
            .iter()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            child
                .as_widget()
                .operate(child_tree, child_layout, renderer, operation);
        }
    }

    fn on_event(
        &mut self,
        tree: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) -> event::Status {
        let layouts: Vec<Layout<'_>> = layout.children().collect();
        let order = tree
            .state
            .downcast_ref::<FlexPaintOrderState>()
            .ordered_indices
            .clone();
        for &idx in order.iter().rev() {
            if idx < self.children.len() && idx < layouts.len() {
                let status = self.children[idx].as_widget_mut().on_event(
                    &mut tree.children[idx],
                    event.clone(),
                    layouts[idx],
                    cursor,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
                if status == event::Status::Captured {
                    return status;
                }
            }
        }
        event::Status::Ignored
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
        for &idx in order {
            if idx < self.children.len() && idx < layouts.len() {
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
        layout: Layout<'_>,
        renderer: &Renderer,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        overlay::from_children(&mut self.children, tree, layout, renderer, translation)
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

fn effective_align_items(container: AlignItems, item_self: Option<AlignSelf>) -> AlignItems {
    match item_self {
        None | Some(AlignSelf::Auto) => container,
        Some(AlignSelf::Start) => AlignItems::Start,
        Some(AlignSelf::End) => AlignItems::End,
        Some(AlignSelf::Center) => AlignItems::Center,
        Some(AlignSelf::Stretch) => AlignItems::Stretch,
        Some(AlignSelf::Baseline) => AlignItems::Baseline,
    }
}

fn effective_justify_items(container: JustifyItems, item_self: Option<JustifySelf>) -> JustifyItems {
    match item_self {
        None | Some(JustifySelf::Auto) => container,
        Some(JustifySelf::Start) => JustifyItems::Start,
        Some(JustifySelf::End) => JustifyItems::End,
        Some(JustifySelf::Center) => JustifyItems::Center,
        Some(JustifySelf::Stretch) => JustifyItems::Stretch,
    }
}

// ================================================================================================
// Full W3C CSS 2D Grid Layout Engine (`IssGrid`)
// ================================================================================================

/// Full W3C CSS Grid Level 1 container widget supporting explicit 2D templates (`grid-cols-*`,
/// `grid-rows-*`, custom tracks, `minmax`), explicit & spanning item placement (`col-*`, `row-*`),
/// occupancy-matrix auto-placement with `grid-flow-row/col/dense`, `auto-cols-*`/`auto-rows-*`,
/// stable `order-*`, `gap-x/y`, and full 2D `justify-*`/`content-*`/`items-*`/`self-*`/`place-*`.
pub struct IssGrid<'a, Message, Theme, Renderer> {
    children: Vec<Element<'a, Message, Theme, Renderer>>,
    template_cols: Option<GridTemplate>,
    template_rows: Option<GridTemplate>,
    auto_flow: GridAutoFlow,
    auto_cols: GridTrack,
    auto_rows: GridTrack,
    gap_x: f32,
    gap_y: f32,
    justify_content: JustifyContent,
    align_content: AlignContent,
    justify_items: JustifyItems,
    align_items: AlignItems,
    width: Length,
    height: Length,
}

impl<'a, Message, Theme, Renderer> IssGrid<'a, Message, Theme, Renderer> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        children: Vec<Element<'a, Message, Theme, Renderer>>,
        template_cols: Option<GridTemplate>,
        template_rows: Option<GridTemplate>,
        auto_flow: GridAutoFlow,
        auto_cols: GridTrack,
        auto_rows: GridTrack,
        gap_x: f32,
        gap_y: f32,
        justify_content: JustifyContent,
        align_content: AlignContent,
        justify_items: JustifyItems,
        align_items: AlignItems,
        width: Length,
        height: Length,
    ) -> Self {
        Self {
            children,
            template_cols,
            template_rows,
            auto_flow,
            auto_cols,
            auto_rows,
            gap_x: gap_x.max(0.0),
            gap_y: gap_y.max(0.0),
            justify_content,
            align_content,
            justify_items,
            align_items,
            width,
            height,
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum AxisPlacement {
    Definite { start: usize, span: usize },
    Auto { span: usize },
}

fn resolve_grid_line_index(line: i16, explicit_tracks: usize) -> usize {
    if line >= 1 {
        (line - 1) as usize
    } else if line <= -1 {
        let base = explicit_tracks.max(1) as isize + 1 + (line as isize);
        base.max(0) as usize
    } else {
        0
    }
}

fn parse_axis_placement(
    start: Option<GridLine>,
    end: Option<GridLine>,
    explicit_tracks: usize,
) -> AxisPlacement {
    match (start, end) {
        (Some(GridLine::Line(s)), Some(GridLine::Line(e))) => {
            let s0 = resolve_grid_line_index(s, explicit_tracks);
            let e0 = resolve_grid_line_index(e, explicit_tracks);
            let st = s0.min(e0);
            let sp = s0.abs_diff(e0).max(1);
            AxisPlacement::Definite {
                start: st,
                span: sp,
            }
        }
        (Some(GridLine::Line(s)), Some(GridLine::Span(sp))) => AxisPlacement::Definite {
            start: resolve_grid_line_index(s, explicit_tracks),
            span: usize::from(sp.max(1)),
        },
        (Some(GridLine::Line(s)), Some(GridLine::Auto) | None) => AxisPlacement::Definite {
            start: resolve_grid_line_index(s, explicit_tracks),
            span: 1,
        },
        (Some(GridLine::Span(sp)), Some(GridLine::Line(e))) => {
            let e0 = resolve_grid_line_index(e, explicit_tracks);
            let span = usize::from(sp.max(1));
            AxisPlacement::Definite {
                start: e0.saturating_sub(span),
                span,
            }
        }
        (Some(GridLine::Auto) | None, Some(GridLine::Line(e))) => {
            let e0 = resolve_grid_line_index(e, explicit_tracks);
            AxisPlacement::Definite {
                start: e0.saturating_sub(1),
                span: 1,
            }
        }
        (Some(GridLine::Span(sp)), _) => AxisPlacement::Auto {
            span: usize::from(sp.max(1)),
        },
        (_, Some(GridLine::Span(sp))) => AxisPlacement::Auto {
            span: usize::from(sp.max(1)),
        },
        _ => AxisPlacement::Auto { span: 1 },
    }
}

struct OccupancyGrid {
    cells: Vec<Vec<bool>>,
    rows: usize,
    cols: usize,
}

impl OccupancyGrid {
    fn new(rows: usize, cols: usize) -> Self {
        let r = rows.max(1);
        let c = cols.max(1);
        Self {
            cells: vec![vec![false; c]; r],
            rows: r,
            cols: c,
        }
    }

    fn ensure_size(&mut self, rows: usize, cols: usize) {
        if cols > self.cols {
            for row in &mut self.cells {
                row.resize(cols, false);
            }
            self.cols = cols;
        }
        if rows > self.rows {
            self.cells.resize_with(rows, || vec![false; self.cols]);
            self.rows = rows;
        }
    }

    fn is_free(&self, r0: usize, c0: usize, rspan: usize, cspan: usize) -> bool {
        for r in r0..(r0 + rspan) {
            if r >= self.rows {
                continue;
            }
            for c in c0..(c0 + cspan) {
                if c < self.cols && self.cells[r][c] {
                    return false;
                }
            }
        }
        true
    }

    fn occupy(&mut self, r0: usize, c0: usize, rspan: usize, cspan: usize) {
        self.ensure_size(r0 + rspan, c0 + cspan);
        for r in r0..(r0 + rspan) {
            for c in c0..(c0 + cspan) {
                self.cells[r][c] = true;
            }
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct PlacedCell {
    row: usize,
    col: usize,
    rspan: usize,
    cspan: usize,
}

fn resolve_grid_tracks(
    track_defs: &[GridTrack],
    intrinsic_single: &[f32],
    avail_axis: f32,
    definite_axis: bool,
    gap: f32,
    stretch_auto: bool,
) -> Vec<f32> {
    let count = track_defs.len();
    if count == 0 {
        return Vec::new();
    }
    let total_gaps = gap * ((count - 1) as f32);
    let free_budget = if avail_axis.is_finite() {
        (avail_axis - total_gaps).max(0.0)
    } else {
        f32::INFINITY
    };

    let mut sizes = vec![0.0_f32; count];
    let mut min_sizes = vec![0.0_f32; count];
    let mut fr_weights = vec![0.0_f32; count];
    let mut is_auto = vec![false; count];

    let resolve_bound = |b: GridTrackBound, intrinsic: f32| -> f32 {
        match b {
            GridTrackBound::Px(px) => px.max(0.0),
            GridTrackBound::Percent(p) if avail_axis.is_finite() => {
                (avail_axis * (p / 100.0)).max(0.0)
            }
            GridTrackBound::Auto
            | GridTrackBound::MinContent
            | GridTrackBound::MaxContent
            | GridTrackBound::Percent(_) => intrinsic.max(0.0),
            GridTrackBound::Fr(_) => 0.0,
        }
    };

    for i in 0..count {
        let intr = intrinsic_single[i];
        match track_defs[i] {
            GridTrack::Px(px) => {
                sizes[i] = px.max(0.0);
                min_sizes[i] = sizes[i];
            }
            GridTrack::Percent(p) => {
                sizes[i] = if avail_axis.is_finite() {
                    (avail_axis * (p / 100.0)).max(0.0)
                } else {
                    intr
                };
                min_sizes[i] = sizes[i];
            }
            GridTrack::MinContent | GridTrack::MaxContent => {
                sizes[i] = intr;
                min_sizes[i] = intr;
            }
            GridTrack::Auto => {
                sizes[i] = intr;
                min_sizes[i] = intr;
                is_auto[i] = true;
            }
            GridTrack::Fr(f) => {
                min_sizes[i] = intr;
                sizes[i] = intr;
                fr_weights[i] = f.max(0.0);
            }
            GridTrack::MinMax(min_b, max_b) => {
                let mn = resolve_bound(min_b, intr);
                min_sizes[i] = mn;
                match max_b {
                    GridTrackBound::Fr(f) => {
                        sizes[i] = mn;
                        fr_weights[i] = f.max(0.0);
                    }
                    other => {
                        let mx = resolve_bound(other, intr).max(mn);
                        sizes[i] = mx;
                    }
                }
            }
        }
    }

    let total_fr: f32 = fr_weights.iter().sum();
    if total_fr > 0.0 {
        if definite_axis && free_budget.is_finite() {
            // Iterative CSS Grid flexible track distribution honoring `minmax(min, Nfr)` floors.
            let mut frozen: Vec<bool> = fr_weights.iter().map(|&f| f <= 0.0).collect();
            for _ in 0..count {
                let frozen_sum: f32 = (0..count)
                    .filter(|&i| frozen[i])
                    .map(|i| sizes[i])
                    .sum();
                let rem_fr: f32 = (0..count)
                    .filter(|&i| !frozen[i])
                    .map(|i| fr_weights[i])
                    .sum();
                if rem_fr <= 0.0 {
                    break;
                }
                let rem_space = (free_budget - frozen_sum).max(0.0);
                let fr_unit = rem_space / rem_fr.max(1.0);
                let mut any_clamped = false;
                for i in 0..count {
                    if !frozen[i] {
                        let candidate = fr_unit * fr_weights[i];
                        if candidate < min_sizes[i] - 1e-4 {
                            sizes[i] = min_sizes[i];
                            frozen[i] = true;
                            any_clamped = true;
                        }
                    }
                }
                if !any_clamped {
                    for i in 0..count {
                        if !frozen[i] {
                            sizes[i] = (fr_unit * fr_weights[i]).max(min_sizes[i]);
                            frozen[i] = true;
                        }
                    }
                    break;
                }
            }
        } else {
            // Indefinite container size: CSS Grid flex fraction = max(intrinsic / fr).
            let fr_unit = (0..count)
                .filter(|&i| fr_weights[i] > 0.0)
                .map(|i| intrinsic_single[i].max(min_sizes[i]) / fr_weights[i])
                .fold(0.0_f32, f32::max);
            for i in 0..count {
                if fr_weights[i] > 0.0 {
                    sizes[i] = (fr_unit * fr_weights[i]).max(min_sizes[i]);
                }
            }
        }
    } else if definite_axis && free_budget.is_finite() && stretch_auto {
        let auto_count = is_auto.iter().filter(|&&a| a).count();
        if auto_count > 0 {
            let used: f32 = sizes.iter().sum();
            let rem = (free_budget - used).max(0.0);
            if rem > 0.0 {
                let add = rem / (auto_count as f32);
                for i in 0..count {
                    if is_auto[i] {
                        sizes[i] += add;
                    }
                }
            }
        }
    }

    sizes
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssGrid<'a, Message, Theme, Renderer>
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
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let n = self.children.len();
        let max_w = limits.max().width;
        let min_w = limits.min().width;
        let max_h = limits.max().height;
        let min_h = limits.min().height;

        let tight_w = max_w.is_finite() && (max_w - min_w).abs() < 1e-3 && max_w > 0.0;
        let tight_h = max_h.is_finite() && (max_h - min_h).abs() < 1e-3 && max_h > 0.0;
        let definite_w = max_w.is_finite() && (!matches!(self.width, Length::Shrink) || tight_w);
        let definite_h = max_h.is_finite() && (!matches!(self.height, Length::Shrink) || tight_h);

        if n == 0 {
            tree.state
                .downcast_mut::<FlexPaintOrderState>()
                .ordered_indices
                .clear();
            let resolved = limits.resolve(self.width, self.height, Size::ZERO);
            return layout::Node::new(resolved);
        }

        // 1. Read child metadata and compute stable visual order (`order-*`).
        let metas: Vec<FlexGridItemMeta> = self
            .children
            .iter()
            .enumerate()
            .map(|(i, c)| read_child_meta(c, &tree.children[i]))
            .collect();

        let mut ordered: Vec<usize> = (0..n).collect();
        ordered.sort_by_key(|&i| metas[i].order);
        tree.state
            .downcast_mut::<FlexPaintOrderState>()
            .ordered_indices = ordered.clone();

        // 2. Explicit grid counts & W3C CSS Grid auto-placement algorithm with occupancy matrix.
        let explicit_cols = self
            .template_cols
            .map_or(0, GridTemplate::track_count);
        let explicit_rows = self
            .template_rows
            .map_or(0, GridTemplate::track_count);

        let col_specs: Vec<AxisPlacement> = (0..n)
            .map(|i| {
                parse_axis_placement(
                    metas[i].grid_col_start,
                    metas[i].grid_col_end,
                    explicit_cols,
                )
            })
            .collect();
        let row_specs: Vec<AxisPlacement> = (0..n)
            .map(|i| {
                parse_axis_placement(
                    metas[i].grid_row_start,
                    metas[i].grid_row_end,
                    explicit_rows,
                )
            })
            .collect();

        let is_col_flow = matches!(self.auto_flow, GridAutoFlow::Col | GridAutoFlow::ColDense);
        let is_dense = matches!(
            self.auto_flow,
            GridAutoFlow::Dense | GridAutoFlow::RowDense | GridAutoFlow::ColDense
        );

        let mut occ = OccupancyGrid::new(explicit_rows.max(1), explicit_cols.max(1));
        let mut cells = vec![PlacedCell::default(); n];
        let mut is_placed = vec![false; n];

        // Step 8.5.1: Place items with BOTH definite row and definite col.
        for &i in &ordered {
            if let (
                AxisPlacement::Definite {
                    start: r0,
                    span: rspan,
                },
                AxisPlacement::Definite {
                    start: c0,
                    span: cspan,
                },
            ) = (row_specs[i], col_specs[i])
            {
                occ.occupy(r0, c0, rspan, cspan);
                cells[i] = PlacedCell {
                    row: r0,
                    col: c0,
                    rspan,
                    cspan,
                };
                is_placed[i] = true;
            }
        }

        // Step 8.5.2: Place items locked to primary axis (row in row-flow, col in col-flow).
        if !is_col_flow {
            let mut row_cursors: Vec<usize> = Vec::new();
            for &i in &ordered {
                if is_placed[i] {
                    continue;
                }
                if let (
                    AxisPlacement::Definite {
                        start: r0,
                        span: rspan,
                    },
                    AxisPlacement::Auto { span: cspan },
                ) = (row_specs[i], col_specs[i])
                {
                    if row_cursors.len() <= r0 {
                        row_cursors.resize(r0 + 1, 0);
                    }
                    let mut c = if is_dense { 0 } else { row_cursors[r0] };
                    while !occ.is_free(r0, c, rspan, cspan) {
                        c += 1;
                    }
                    occ.occupy(r0, c, rspan, cspan);
                    cells[i] = PlacedCell {
                        row: r0,
                        col: c,
                        rspan,
                        cspan,
                    };
                    is_placed[i] = true;
                    if !is_dense {
                        row_cursors[r0] = c + cspan;
                    }
                }
            }
        } else {
            let mut col_cursors: Vec<usize> = Vec::new();
            for &i in &ordered {
                if is_placed[i] {
                    continue;
                }
                if let (
                    AxisPlacement::Auto { span: rspan },
                    AxisPlacement::Definite {
                        start: c0,
                        span: cspan,
                    },
                ) = (row_specs[i], col_specs[i])
                {
                    if col_cursors.len() <= c0 {
                        col_cursors.resize(c0 + 1, 0);
                    }
                    let mut r = if is_dense { 0 } else { col_cursors[c0] };
                    while !occ.is_free(r, c0, rspan, cspan) {
                        r += 1;
                    }
                    occ.occupy(r, c0, rspan, cspan);
                    cells[i] = PlacedCell {
                        row: r,
                        col: c0,
                        rspan,
                        cspan,
                    };
                    is_placed[i] = true;
                    if !is_dense {
                        col_cursors[c0] = r + rspan;
                    }
                }
            }
        }

        // Step 8.5.3: Determine minor-axis track budget before auto-placement.
        if !is_col_flow {
            let max_cspan = ordered
                .iter()
                .map(|&i| match col_specs[i] {
                    AxisPlacement::Definite { start, span } => start + span,
                    AxisPlacement::Auto { span } => span,
                })
                .max()
                .unwrap_or(1);
            let grid_cols_limit = occ.cols.max(explicit_cols).max(max_cspan).max(1);
            occ.ensure_size(occ.rows, grid_cols_limit);

            // Step 8.5.4 (row-flow)
            let mut cur_r: usize = 0;
            let mut cur_c: usize = 0;
            for &i in &ordered {
                if is_placed[i] {
                    continue;
                }
                match (row_specs[i], col_specs[i]) {
                    (
                        AxisPlacement::Auto { span: rspan },
                        AxisPlacement::Definite {
                            start: c0,
                            span: cspan,
                        },
                    ) => {
                        let mut r = if is_dense {
                            0
                        } else if c0 < cur_c {
                            cur_r + 1
                        } else {
                            cur_r
                        };
                        while !occ.is_free(r, c0, rspan, cspan) {
                            r += 1;
                        }
                        occ.occupy(r, c0, rspan, cspan);
                        cells[i] = PlacedCell {
                            row: r,
                            col: c0,
                            rspan,
                            cspan,
                        };
                        is_placed[i] = true;
                        if !is_dense {
                            cur_r = r;
                            cur_c = c0 + cspan;
                            if cur_c >= grid_cols_limit {
                                cur_r += 1;
                                cur_c = 0;
                            }
                        }
                    }
                    (AxisPlacement::Auto { span: rspan }, AxisPlacement::Auto { span: cspan }) => {
                        let (mut r, mut c) = if is_dense { (0, 0) } else { (cur_r, cur_c) };
                        loop {
                            if c + cspan > grid_cols_limit {
                                r += 1;
                                c = 0;
                            }
                            if occ.is_free(r, c, rspan, cspan) {
                                occ.occupy(r, c, rspan, cspan);
                                cells[i] = PlacedCell {
                                    row: r,
                                    col: c,
                                    rspan,
                                    cspan,
                                };
                                is_placed[i] = true;
                                if !is_dense {
                                    cur_r = r;
                                    cur_c = c + cspan;
                                    if cur_c >= grid_cols_limit {
                                        cur_r += 1;
                                        cur_c = 0;
                                    }
                                }
                                break;
                            }
                            c += 1;
                        }
                    }
                    _ => {}
                }
            }
        } else {
            let max_rspan = ordered
                .iter()
                .map(|&i| match row_specs[i] {
                    AxisPlacement::Definite { start, span } => start + span,
                    AxisPlacement::Auto { span } => span,
                })
                .max()
                .unwrap_or(1);
            let grid_rows_limit = occ.rows.max(explicit_rows).max(max_rspan).max(1);
            occ.ensure_size(grid_rows_limit, occ.cols);

            // Step 8.5.4 (column-flow)
            let mut cur_r: usize = 0;
            let mut cur_c: usize = 0;
            for &i in &ordered {
                if is_placed[i] {
                    continue;
                }
                match (row_specs[i], col_specs[i]) {
                    (
                        AxisPlacement::Definite {
                            start: r0,
                            span: rspan,
                        },
                        AxisPlacement::Auto { span: cspan },
                    ) => {
                        let mut c = if is_dense {
                            0
                        } else if r0 < cur_r {
                            cur_c + 1
                        } else {
                            cur_c
                        };
                        while !occ.is_free(r0, c, rspan, cspan) {
                            c += 1;
                        }
                        occ.occupy(r0, c, rspan, cspan);
                        cells[i] = PlacedCell {
                            row: r0,
                            col: c,
                            rspan,
                            cspan,
                        };
                        is_placed[i] = true;
                        if !is_dense {
                            cur_c = c;
                            cur_r = r0 + rspan;
                            if cur_r >= grid_rows_limit {
                                cur_c += 1;
                                cur_r = 0;
                            }
                        }
                    }
                    (AxisPlacement::Auto { span: rspan }, AxisPlacement::Auto { span: cspan }) => {
                        let (mut r, mut c) = if is_dense { (0, 0) } else { (cur_r, cur_c) };
                        loop {
                            if r + rspan > grid_rows_limit {
                                c += 1;
                                r = 0;
                            }
                            if occ.is_free(r, c, rspan, cspan) {
                                occ.occupy(r, c, rspan, cspan);
                                cells[i] = PlacedCell {
                                    row: r,
                                    col: c,
                                    rspan,
                                    cspan,
                                };
                                is_placed[i] = true;
                                if !is_dense {
                                    cur_c = c;
                                    cur_r = r + rspan;
                                    if cur_r >= grid_rows_limit {
                                        cur_c += 1;
                                        cur_r = 0;
                                    }
                                }
                                break;
                            }
                            r += 1;
                        }
                    }
                    _ => {}
                }
            }
        }

        let total_cols = occ.cols.max(explicit_cols).max(1);
        let total_rows = occ.rows.max(explicit_rows).max(1);

        // 3. Build track definitions for every column and row.
        let col_defs: Vec<GridTrack> = (0..total_cols)
            .map(|c| {
                self.template_cols
                    .and_then(|tpl| tpl.track_at(c))
                    .unwrap_or(self.auto_cols)
            })
            .collect();
        let row_defs: Vec<GridTrack> = (0..total_rows)
            .map(|r| {
                self.template_rows
                    .and_then(|tpl| tpl.track_at(r))
                    .unwrap_or(self.auto_rows)
            })
            .collect();

        // 4. Resolve column track widths.
        let needs_col_intrinsic = col_defs.iter().any(|t| {
            matches!(
                t,
                GridTrack::Auto
                    | GridTrack::MinContent
                    | GridTrack::MaxContent
                    | GridTrack::Fr(_)
                    | GridTrack::MinMax(
                        GridTrackBound::Auto
                            | GridTrackBound::MinContent
                            | GridTrackBound::MaxContent,
                        _
                    )
            )
        });
        let mut col_intrinsics = vec![0.0_f32; total_cols];
        if needs_col_intrinsic {
            let probe_limits = layout::Limits::new(Size::ZERO, Size::new(f32::INFINITY, f32::INFINITY));
            for &i in &ordered {
                let cell = cells[i];
                let node = self.children[i].as_widget().layout(
                    &mut tree.children[i],
                    renderer,
                    &probe_limits,
                );
                let w = node.size().width;
                if !w.is_finite() {
                    continue;
                }
                if cell.cspan == 1 {
                    col_intrinsics[cell.col] = col_intrinsics[cell.col].max(w);
                } else {
                    let per = (w - self.gap_x * ((cell.cspan - 1) as f32)).max(0.0)
                        / (cell.cspan as f32);
                    for c in cell.col..(cell.col + cell.cspan) {
                        if matches!(
                            col_defs[c],
                            GridTrack::Auto | GridTrack::MinContent | GridTrack::MaxContent
                        ) {
                            col_intrinsics[c] = col_intrinsics[c].max(per);
                        }
                    }
                }
            }
        }

        let stretch_auto_cols =
            matches!(self.justify_content, JustifyContent::Normal | JustifyContent::Stretch);
        let col_widths = resolve_grid_tracks(
            &col_defs,
            &col_intrinsics,
            max_w,
            definite_w,
            self.gap_x,
            stretch_auto_cols,
        );

        let total_cols_w: f32 =
            col_widths.iter().sum::<f32>() + self.gap_x * (total_cols.saturating_sub(1) as f32);
        let container_w = if definite_w {
            max_w
        } else {
            total_cols_w.clamp(min_w, max_w)
        };

        let free_w = (container_w - total_cols_w).max(0.0);
        let (lead_x, extra_gap_x) =
            compute_distribution(free_w, total_cols, justify_to_distribution(self.justify_content));
        let mut col_x = vec![0.0_f32; total_cols];
        {
            let mut cur = lead_x;
            for c in 0..total_cols {
                col_x[c] = cur;
                cur += col_widths[c] + self.gap_x + extra_gap_x;
            }
        }

        // 5. Measure each item's natural height at its resolved cell width for row track sizing.
        let mut row_intrinsics = vec![0.0_f32; total_rows];
        let mut multi_row_reqs: Vec<(usize, usize, f32)> = Vec::new();

        for &i in &ordered {
            let cell = cells[i];
            let area_w = (col_x[cell.col + cell.cspan - 1] + col_widths[cell.col + cell.cspan - 1])
                - col_x[cell.col];
            let jx = effective_justify_items(self.justify_items, metas[i].justify_self);
            let stretch_x = matches!(jx, JustifyItems::Stretch | JustifyItems::Normal)
                && !metas[i].has_explicit_width
                && !matches!(self.children[i].as_widget().size().width, Length::Fixed(_));
            let probe_limits = layout::Limits::new(
                Size::new(if stretch_x { area_w } else { 0.0 }, 0.0),
                Size::new(area_w, f32::INFINITY),
            );
            let node = self.children[i].as_widget().layout(
                &mut tree.children[i],
                renderer,
                &probe_limits,
            );
            let h = node.size().height;
            if !h.is_finite() {
                continue;
            }
            if cell.rspan == 1 {
                row_intrinsics[cell.row] = row_intrinsics[cell.row].max(h);
            } else {
                multi_row_reqs.push((cell.row, cell.rspan, h));
            }
        }

        // Distribute spanning items' extra height across spanned intrinsic rows.
        for (r0, rspan, req_h) in multi_row_reqs {
            let gaps = self.gap_y * ((rspan - 1) as f32);
            let cur_sum: f32 = (r0..(r0 + rspan)).map(|r| row_intrinsics[r]).sum::<f32>() + gaps;
            if req_h > cur_sum {
                let excess = req_h - cur_sum;
                let auto_rows_in_span: Vec<usize> = (r0..(r0 + rspan))
                    .filter(|&r| {
                        matches!(
                            row_defs[r],
                            GridTrack::Auto | GridTrack::MinContent | GridTrack::MaxContent
                        )
                    })
                    .collect();
                if !auto_rows_in_span.is_empty() {
                    let add = excess / (auto_rows_in_span.len() as f32);
                    for r in auto_rows_in_span {
                        row_intrinsics[r] += add;
                    }
                }
            }
        }

        let stretch_auto_rows =
            matches!(self.align_content, AlignContent::Normal | AlignContent::Stretch);
        let row_heights = resolve_grid_tracks(
            &row_defs,
            &row_intrinsics,
            max_h,
            definite_h,
            self.gap_y,
            stretch_auto_rows,
        );

        let total_rows_h: f32 =
            row_heights.iter().sum::<f32>() + self.gap_y * (total_rows.saturating_sub(1) as f32);
        let container_h = if definite_h {
            max_h
        } else {
            total_rows_h.clamp(min_h, max_h)
        };

        let free_h = (container_h - total_rows_h).max(0.0);
        let (lead_y, extra_gap_y) = compute_distribution(
            free_h,
            total_rows,
            align_content_to_distribution(self.align_content),
        );
        let mut row_y = vec![0.0_f32; total_rows];
        {
            let mut cur = lead_y;
            for r in 0..total_rows {
                row_y[r] = cur;
                cur += row_heights[r] + self.gap_y + extra_gap_y;
            }
        }

        // 6. Final layout and 2D alignment (`justify-items`/`justify-self` & `align-items`/`align-self`).
        let mut placed: Vec<Option<layout::Node>> = (0..n).map(|_| None).collect();

        for &i in &ordered {
            let cell = cells[i];
            let m = metas[i];
            let raw_x0 = col_x[cell.col];
            let raw_x1 = col_x[cell.col + cell.cspan - 1] + col_widths[cell.col + cell.cspan - 1];
            let area_x = raw_x0.round();
            let area_w = (raw_x1.round() - area_x).max(0.0);

            let raw_y0 = row_y[cell.row];
            let raw_y1 = row_y[cell.row + cell.rspan - 1] + row_heights[cell.row + cell.rspan - 1];
            let area_y = raw_y0.round();
            let area_h = (raw_y1.round() - area_y).max(0.0);

            let jx = effective_justify_items(self.justify_items, m.justify_self);
            let ay = effective_align_items(self.align_items, m.align_self);

            let child_size = self.children[i].as_widget().size();
            let stretch_x = matches!(jx, JustifyItems::Stretch | JustifyItems::Normal)
                && !m.has_explicit_width
                && !matches!(child_size.width, Length::Fixed(_));
            let stretch_y = matches!(ay, AlignItems::Stretch)
                && !m.has_explicit_height
                && !matches!(child_size.height, Length::Fixed(_));

            let item_limits = layout::Limits::new(
                Size::new(
                    if stretch_x { area_w } else { 0.0 },
                    if stretch_y { area_h } else { 0.0 },
                ),
                Size::new(area_w, area_h),
            );
            let node = self.children[i].as_widget().layout(
                &mut tree.children[i],
                renderer,
                &item_limits,
            );
            let sz = node.size();

            let raw_w = raw_x1 - raw_x0;
            let raw_h = raw_y1 - raw_y0;
            let pos_x = match jx {
                JustifyItems::Start | JustifyItems::Normal | JustifyItems::Stretch => area_x,
                JustifyItems::Center => (raw_x0 + ((raw_w - sz.width) * 0.5).max(0.0)).round(),
                JustifyItems::End => (raw_x1 - sz.width).max(raw_x0).round(),
            };
            let pos_y = match ay {
                AlignItems::Start | AlignItems::Stretch | AlignItems::Baseline => area_y,
                AlignItems::Center => (raw_y0 + ((raw_h - sz.height) * 0.5).max(0.0)).round(),
                AlignItems::End => (raw_y1 - sz.height).max(raw_y0).round(),
            };

            placed[i] = Some(node.move_to(Point::new(pos_x, pos_y)));
        }

        let final_nodes: Vec<layout::Node> = placed.into_iter().map(Option::unwrap).collect();
        let resolved = limits.resolve(self.width, self.height, Size::new(container_w, container_h));
        layout::Node::with_children(resolved, final_nodes)
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        for ((child, child_tree), child_layout) in self
            .children
            .iter()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            child
                .as_widget()
                .operate(child_tree, child_layout, renderer, operation);
        }
    }

    fn on_event(
        &mut self,
        tree: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) -> event::Status {
        let layouts: Vec<Layout<'_>> = layout.children().collect();
        let order = tree
            .state
            .downcast_ref::<FlexPaintOrderState>()
            .ordered_indices
            .clone();
        for &idx in order.iter().rev() {
            if idx < self.children.len() && idx < layouts.len() {
                let status = self.children[idx].as_widget_mut().on_event(
                    &mut tree.children[idx],
                    event.clone(),
                    layouts[idx],
                    cursor,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
                if status == event::Status::Captured {
                    return status;
                }
            }
        }
        event::Status::Ignored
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
        for &idx in order {
            if idx < self.children.len() && idx < layouts.len() {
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
        layout: Layout<'_>,
        renderer: &Renderer,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        overlay::from_children(&mut self.children, tree, layout, renderer, translation)
    }
}

impl<'a, Message, Theme, Renderer> From<IssGrid<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(grid: IssGrid<'a, Message, Theme, Renderer>) -> Self {
        Element::new(grid)
    }
}
