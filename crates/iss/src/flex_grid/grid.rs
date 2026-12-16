//! 2D CSS Grid layout widget ([`IssGrid`]) with auto-placement, spanning, and dense flow.

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::{mouse, Element, Event, Length, Point, Rectangle, Size, Vector};

use iss_core::values::{
    GridAutoRepeatKind, ResolvedGridTemplate, ResolvedGridTrack, ResolvedGridTrackBound,
    ResolvedLength,
};
use iss_core::{
    AlignContent, AlignItems, GridAutoFlow, GridLine, GridTrack, GridTrackBound, JustifyContent,
    JustifyItems,
};

use crate::decorators::{has_active_rounded_clip, ChildClampRadiusGuard};
use super::flex::FlexPaintOrderState;
use super::{
    align_content_to_distribution, compute_appendix_e_paint_order, compute_distribution,
    effective_align_items, effective_justify_items, first_leaf_y_offset, justify_to_distribution,
    read_child_meta, FlexGridItemMeta,
};

/// 2D CSS Grid layout widget supporting arbitrary-length template tracks, `repeat(auto-fit/fill)`,
/// CSS Grid Level 2 `subgrid`, `minmax(...)`, `min-content`/`max-content`, explicit & spanning
/// placement (`col-*`, `row-*`), occupancy-matrix auto-placement (`grid-flow-row/col/dense`),
/// out-of-flow `position: absolute` children, canonical Appendix E z-index painting, and 2D alignment.
pub struct IssGrid<'a, Message, Theme, Renderer> {
    children: Vec<Element<'a, Message, Theme, Renderer>>,
    template_cols: Option<ResolvedGridTemplate>,
    template_rows: Option<ResolvedGridTemplate>,
    auto_flow: GridAutoFlow,
    auto_cols: GridTrack,
    auto_rows: GridTrack,
    gap_x: f32,
    gap_y: f32,
    has_explicit_gap_x: bool,
    has_explicit_gap_y: bool,
    justify_content: JustifyContent,
    align_content: AlignContent,
    justify_items: JustifyItems,
    align_items: AlignItems,
    width: Length,
    height: Length,
    #[cfg(feature = "wgpu")]
    surface_visual_hash: u64,
    has_backdrop_host_child: bool,
}

impl<'a, Message, Theme, Renderer> IssGrid<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        children: Vec<Element<'a, Message, Theme, Renderer>>,
        template_cols: Option<ResolvedGridTemplate>,
        template_rows: Option<ResolvedGridTemplate>,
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
        let has_backdrop_host_child = children
            .iter()
            .any(|c| super::flex::element_tag_may_need_backdrop_host(c.as_widget().tag()));
        Self {
            children,
            template_cols,
            template_rows,
            auto_flow,
            auto_cols,
            auto_rows,
            gap_x: gap_x.max(0.0),
            gap_y: gap_y.max(0.0),
            has_explicit_gap_x: false,
            has_explicit_gap_y: false,
            justify_content,
            align_content,
            justify_items,
            align_items,
            width,
            height,
            #[cfg(feature = "wgpu")]
            surface_visual_hash: 0,
            has_backdrop_host_child,
        }
    }
}

impl<'a, Message, Theme, Renderer> IssGrid<'a, Message, Theme, Renderer> {

    /// Marks whether `gap-x` / `gap-y` were explicitly authored on this grid (used by `subgrid`
    /// to inherit the parent grid's gutter when the subgrid does not specify its own gap).
    #[inline]
    pub(crate) fn with_explicit_gaps(mut self, has_x: bool, has_y: bool) -> Self {
        self.has_explicit_gap_x = has_x;
        self.has_explicit_gap_y = has_y;
        self
    }

    /// Records a compact 64-bit visual hash of a wrapping styled native `Container` surface
    /// (`grid_tw`) so GPU subtree caching differentiates styled grid delegates.
    #[inline]
    pub(crate) fn with_surface_visual_hash(self, hash: u64) -> Self {
        #[cfg(feature = "wgpu")]
        {
            let mut this = self;
            this.surface_visual_hash = hash;
            this
        }
        #[cfg(not(feature = "wgpu"))]
        {
            let _ = hash;
            self
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum AxisPlacement {
    Definite { start: usize, span: usize },
    Auto { span: usize },
}

const MAX_GRID_LINE: usize = 512;
const MAX_GRID_SPAN: usize = 512;

fn resolve_grid_line_index(line: i16, explicit_tracks: usize) -> usize {
    let idx = if line >= 1 {
        (line - 1) as usize
    } else if line <= -1 {
        let base = explicit_tracks.max(1) as isize + 1 + (line as isize);
        base.max(0) as usize
    } else {
        0
    };
    idx.min(MAX_GRID_LINE)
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
            let st = s0.min(e0).min(MAX_GRID_LINE);
            let sp = s0.abs_diff(e0).clamp(1, MAX_GRID_SPAN);
            AxisPlacement::Definite {
                start: st,
                span: sp,
            }
        }
        (Some(GridLine::Line(s)), Some(GridLine::Span(sp))) => AxisPlacement::Definite {
            start: resolve_grid_line_index(s, explicit_tracks),
            span: usize::from(sp).clamp(1, MAX_GRID_SPAN),
        },
        (Some(GridLine::Line(s)), Some(GridLine::Auto) | None) => AxisPlacement::Definite {
            start: resolve_grid_line_index(s, explicit_tracks),
            span: 1,
        },
        (Some(GridLine::Span(sp)), Some(GridLine::Line(e))) => {
            let e0 = resolve_grid_line_index(e, explicit_tracks);
            let span = usize::from(sp).clamp(1, MAX_GRID_SPAN);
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
            span: usize::from(sp).clamp(1, MAX_GRID_SPAN),
        },
        (_, Some(GridLine::Span(sp))) => AxisPlacement::Auto {
            span: usize::from(sp).clamp(1, MAX_GRID_SPAN),
        },
        _ => AxisPlacement::Auto { span: 1 },
    }
}

pub(crate) struct OccupancyGrid {
    words: Vec<u64>,
    stride_words: usize,
    rows: usize,
    cols: usize,
}

impl OccupancyGrid {
    pub(crate) fn new(rows: usize, cols: usize) -> Self {
        let r = rows.max(1);
        let c = cols.max(1);
        let stride_words = c.div_ceil(64);
        Self {
            words: vec![0u64; r * stride_words],
            stride_words,
            rows: r,
            cols: c,
        }
    }

    fn ensure_size(&mut self, rows: usize, cols: usize) {
        let target_cols = self.cols.max(cols);
        let target_rows = self.rows.max(rows);
        let new_stride = target_cols.div_ceil(64);
        if new_stride != self.stride_words {
            let mut next = vec![0u64; target_rows * new_stride];
            for r in 0..self.rows {
                let src_off = r * self.stride_words;
                let dst_off = r * new_stride;
                next[dst_off..dst_off + self.stride_words]
                    .copy_from_slice(&self.words[src_off..src_off + self.stride_words]);
            }
            self.words = next;
            self.stride_words = new_stride;
            self.rows = target_rows;
            self.cols = target_cols;
        } else {
            if target_rows > self.rows {
                self.words.resize(target_rows * self.stride_words, 0);
                self.rows = target_rows;
            }
            self.cols = target_cols;
        }
    }

    #[inline]
    pub(crate) fn is_free(&self, r0: usize, c0: usize, rspan: usize, cspan: usize) -> bool {
        let r_end = (r0 + rspan).min(self.rows);
        let c_end = (c0 + cspan).min(self.cols);
        if r0 >= r_end || c0 >= c_end {
            return true;
        }
        let first_word = c0 >> 6;
        let last_word = (c_end - 1) >> 6;
        let first_bit = c0 & 63;
        let last_bit = (c_end - 1) & 63;
        for r in r0..r_end {
            let row_off = r * self.stride_words;
            if first_word == last_word {
                let width = last_bit - first_bit + 1;
                let mask = if width == 64 {
                    u64::MAX
                } else {
                    ((1u64 << width) - 1) << first_bit
                };
                if (self.words[row_off + first_word] & mask) != 0 {
                    return false;
                }
            } else {
                let head_mask = u64::MAX << first_bit;
                if (self.words[row_off + first_word] & head_mask) != 0 {
                    return false;
                }
                for w in (first_word + 1)..last_word {
                    if self.words[row_off + w] != 0 {
                        return false;
                    }
                }
                let tail_mask = if last_bit == 63 {
                    u64::MAX
                } else {
                    (1u64 << (last_bit + 1)) - 1
                };
                if (self.words[row_off + last_word] & tail_mask) != 0 {
                    return false;
                }
            }
        }
        true
    }

    pub(crate) fn occupy(&mut self, r0: usize, c0: usize, rspan: usize, cspan: usize) {
        if rspan == 0 || cspan == 0 {
            return;
        }
        self.ensure_size(r0 + rspan, c0 + cspan);
        let r_end = r0 + rspan;
        let c_end = c0 + cspan;
        let first_word = c0 >> 6;
        let last_word = (c_end - 1) >> 6;
        let first_bit = c0 & 63;
        let last_bit = (c_end - 1) & 63;
        for r in r0..r_end {
            let row_off = r * self.stride_words;
            if first_word == last_word {
                let width = last_bit - first_bit + 1;
                let mask = if width == 64 {
                    u64::MAX
                } else {
                    ((1u64 << width) - 1) << first_bit
                };
                self.words[row_off + first_word] |= mask;
            } else {
                self.words[row_off + first_word] |= u64::MAX << first_bit;
                for w in (first_word + 1)..last_word {
                    self.words[row_off + w] = u64::MAX;
                }
                let tail_mask = if last_bit == 63 {
                    u64::MAX
                } else {
                    (1u64 << (last_bit + 1)) - 1
                };
                self.words[row_off + last_word] |= tail_mask;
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

fn resolved_bound_to_grid_bound(b: &ResolvedGridTrackBound, avail: f32) -> GridTrackBound {
    match b {
        ResolvedGridTrackBound::Auto => GridTrackBound::Auto,
        ResolvedGridTrackBound::MinContent => GridTrackBound::MinContent,
        ResolvedGridTrackBound::MaxContent => GridTrackBound::MaxContent,
        ResolvedGridTrackBound::Fr(f) => GridTrackBound::Fr(*f),
        ResolvedGridTrackBound::Length(ResolvedLength::Px(px)) => GridTrackBound::Px(*px),
        ResolvedGridTrackBound::Length(ResolvedLength::Percent(p)) => GridTrackBound::Percent(*p),
        ResolvedGridTrackBound::Length(other) => {
            GridTrackBound::Px(other.resolve_px(if avail.is_finite() { avail } else { 0.0 }))
        }
    }
}

fn resolved_track_to_grid_track(t: &ResolvedGridTrack, avail: f32) -> GridTrack {
    match t {
        ResolvedGridTrack::Auto => GridTrack::Auto,
        ResolvedGridTrack::MinContent => GridTrack::MinContent,
        ResolvedGridTrack::MaxContent => GridTrack::MaxContent,
        ResolvedGridTrack::Fr(f) => GridTrack::Fr(*f),
        ResolvedGridTrack::Length(ResolvedLength::Px(px)) => GridTrack::Px(*px),
        ResolvedGridTrack::Length(ResolvedLength::Percent(p)) => GridTrack::Percent(*p),
        ResolvedGridTrack::Length(other) => {
            GridTrack::Px(other.resolve_px(if avail.is_finite() { avail } else { 0.0 }))
        }
        ResolvedGridTrack::MinMax { min, max } => GridTrack::MinMax(
            resolved_bound_to_grid_bound(min, avail),
            resolved_bound_to_grid_bound(max, avail),
        ),
    }
}

fn track_definite_min_for_repeat(track: GridTrack, avail_axis: f32) -> f32 {
    let bound_px = |b: GridTrackBound| -> Option<f32> {
        match b {
            GridTrackBound::Px(px) => Some(px.max(0.0)),
            GridTrackBound::Percent(p) if avail_axis.is_finite() => {
                Some((avail_axis * (p / 100.0)).max(0.0))
            }
            _ => None,
        }
    };
    match track {
        GridTrack::Px(px) => px.max(0.0),
        GridTrack::Percent(p) if avail_axis.is_finite() => (avail_axis * (p / 100.0)).max(0.0),
        GridTrack::MinMax(min_b, max_b) => bound_px(min_b).or_else(|| bound_px(max_b)).unwrap_or(0.0),
        _ => 0.0,
    }
}

struct ExpandedAxisTemplate {
    subgrid_sizes: Option<Vec<f32>>,
    explicit_tracks: Vec<GridTrack>,
    auto_repeat_kind: Option<GridAutoRepeatKind>,
    subgrid_gap: Option<f32>,
}

fn expand_axis_template(
    tpl: Option<&ResolvedGridTemplate>,
    avail_axis: f32,
    gap: f32,
    subgrid_ctx: Option<&crate::frame_context::SubgridAxisCtx>,
    start_inset: f32,
    end_inset: f32,
) -> ExpandedAxisTemplate {
    match tpl {
        None | Some(ResolvedGridTemplate::None) => ExpandedAxisTemplate {
            subgrid_sizes: None,
            explicit_tracks: Vec::new(),
            auto_repeat_kind: None,
            subgrid_gap: None,
        },
        Some(ResolvedGridTemplate::Subgrid) => {
            if let Some(ctx) = subgrid_ctx.filter(|c| !c.tracks.is_empty()) {
                let mut tracks = ctx.tracks.clone();
                let len = tracks.len();
                if len == 1 {
                    tracks[0] = (tracks[0] - start_inset - end_inset).max(0.0);
                } else {
                    tracks[0] = (tracks[0] - start_inset).max(0.0);
                    tracks[len - 1] = (tracks[len - 1] - end_inset).max(0.0);
                }
                ExpandedAxisTemplate {
                    subgrid_sizes: Some(tracks),
                    explicit_tracks: Vec::new(),
                    auto_repeat_kind: None,
                    subgrid_gap: Some(ctx.gap),
                }
            } else {
                ExpandedAxisTemplate {
                    subgrid_sizes: None,
                    explicit_tracks: Vec::new(),
                    auto_repeat_kind: None,
                    subgrid_gap: None,
                }
            }
        }
        Some(ResolvedGridTemplate::RepeatEqual(n)) => {
            let count = usize::from(*n).min(MAX_GRID_LINE);
            ExpandedAxisTemplate {
                subgrid_sizes: None,
                explicit_tracks: vec![
                    GridTrack::MinMax(GridTrackBound::Px(0.0), GridTrackBound::Fr(1.0));
                    count
                ],
                auto_repeat_kind: None,
                subgrid_gap: None,
            }
        }
        Some(ResolvedGridTemplate::Tracks(tracks)) => ExpandedAxisTemplate {
            subgrid_sizes: None,
            explicit_tracks: tracks
                .iter()
                .map(|t| resolved_track_to_grid_track(t, avail_axis))
                .collect(),
            auto_repeat_kind: None,
            subgrid_gap: None,
        },
        Some(ResolvedGridTemplate::AutoRepeat { kind, tracks }) => {
            let pat_tracks: Vec<GridTrack> = tracks
                .iter()
                .map(|t| resolved_track_to_grid_track(t, avail_axis))
                .collect();
            if pat_tracks.is_empty() {
                return ExpandedAxisTemplate {
                    subgrid_sizes: None,
                    explicit_tracks: Vec::new(),
                    auto_repeat_kind: None,
                    subgrid_gap: None,
                };
            }
            let pat_len = pat_tracks.len();
            let pat_min: f32 = pat_tracks
                .iter()
                .map(|&t| track_definite_min_for_repeat(t, avail_axis))
                .sum::<f32>()
                + gap * (pat_len.saturating_sub(1) as f32);
            let reps = if avail_axis.is_finite() && pat_min > 0.0 {
                let denom = pat_min + gap;
                let k = ((avail_axis + gap + 1e-3) / denom).floor().max(1.0) as usize;
                k.min(MAX_GRID_LINE / pat_len.max(1)).max(1)
            } else {
                1
            };
            let mut expanded = Vec::with_capacity(reps * pat_len);
            for _ in 0..reps {
                expanded.extend_from_slice(&pat_tracks);
            }
            ExpandedAxisTemplate {
                subgrid_sizes: None,
                explicit_tracks: expanded,
                auto_repeat_kind: Some(*kind),
                subgrid_gap: None,
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn resolve_grid_tracks(
    track_defs: &[GridTrack],
    min_intrinsic: &[f32],
    max_intrinsic: &[f32],
    avail_axis: f32,
    definite_axis: bool,
    gap: f32,
    stretch_auto: bool,
    collapsed: &[bool],
) -> Vec<f32> {
    let count = track_defs.len();
    if count == 0 {
        return Vec::new();
    }
    let active_count = (0..count).filter(|&i| !collapsed[i]).count();
    let total_gaps = gap * (active_count.saturating_sub(1) as f32);
    let free_budget = if avail_axis.is_finite() {
        (avail_axis - total_gaps).max(0.0)
    } else {
        f32::INFINITY
    };

    let mut sizes = vec![0.0_f32; count];
    let mut min_sizes = vec![0.0_f32; count];
    let mut growth_limits = vec![0.0_f32; count];
    let mut fr_weights = vec![0.0_f32; count];
    let mut is_auto = vec![false; count];

    let resolve_bound = |b: GridTrackBound, min_intr: f32, max_intr: f32| -> f32 {
        match b {
            GridTrackBound::Px(px) => px.max(0.0),
            GridTrackBound::Percent(p) if avail_axis.is_finite() => {
                (avail_axis * (p / 100.0)).max(0.0)
            }
            GridTrackBound::MinContent => min_intr.max(0.0),
            GridTrackBound::MaxContent => max_intr.max(0.0),
            GridTrackBound::Auto | GridTrackBound::Percent(_) => min_intr.max(0.0),
            GridTrackBound::Fr(_) => 0.0,
        }
    };

    for i in 0..count {
        if collapsed[i] {
            continue;
        }
        let mn_i = min_intrinsic[i].max(0.0);
        let mx_i = max_intrinsic[i].max(mn_i);
        match track_defs[i] {
            GridTrack::Px(px) => {
                let v = px.max(0.0);
                sizes[i] = v;
                min_sizes[i] = v;
                growth_limits[i] = v;
            }
            GridTrack::Percent(p) => {
                let v = if avail_axis.is_finite() {
                    (avail_axis * (p / 100.0)).max(0.0)
                } else {
                    mx_i
                };
                sizes[i] = v;
                min_sizes[i] = v;
                growth_limits[i] = v;
            }
            GridTrack::MinContent => {
                sizes[i] = mn_i;
                min_sizes[i] = mn_i;
                growth_limits[i] = mn_i;
            }
            GridTrack::MaxContent => {
                sizes[i] = mx_i;
                min_sizes[i] = mx_i;
                growth_limits[i] = mx_i;
            }
            GridTrack::Auto => {
                sizes[i] = mn_i;
                min_sizes[i] = mn_i;
                growth_limits[i] = mx_i;
                is_auto[i] = true;
            }
            GridTrack::Fr(f) => {
                // CSS Grid §7.2.3: `<flex>` is `minmax(auto, <flex>)`, so its automatic minimum
                // size is the min-content contribution (`mn_i`), not max-content.
                min_sizes[i] = mn_i;
                sizes[i] = mn_i;
                growth_limits[i] = f32::INFINITY;
                fr_weights[i] = f.max(0.0);
            }
            GridTrack::MinMax(min_b, max_b) => {
                let mn = resolve_bound(min_b, mn_i, mx_i);
                min_sizes[i] = mn;
                match max_b {
                    GridTrackBound::Fr(f) => {
                        sizes[i] = mn;
                        growth_limits[i] = f32::INFINITY;
                        fr_weights[i] = f.max(0.0);
                    }
                    other => {
                        let mx = match other {
                            GridTrackBound::Auto => mx_i,
                            _ => resolve_bound(other, mn_i, mx_i),
                        }
                        .max(mn);
                        // CSS Grid §12.5-12.6: base size starts at `min_b` and grows up to `mx`
                        // only during Maximize Tracks from available free space.
                        sizes[i] = mn;
                        growth_limits[i] = mx;
                    }
                }
            }
        }
    }

    // CSS Grid §12.6 Maximize Tracks: grow bounded non-fr tracks from base size up to
    // `growth_limits[i]` using remaining `free_budget`.
    if definite_axis && free_budget.is_finite() {
        let mut growable: Vec<usize> = (0..count)
            .filter(|&i| {
                !collapsed[i]
                    && fr_weights[i] <= 0.0
                    && growth_limits[i].is_finite()
                    && sizes[i] + 1e-4 < growth_limits[i]
            })
            .collect();
        while !growable.is_empty() {
            let used: f32 = sizes.iter().sum();
            let free = (free_budget - used).max(0.0);
            if free <= 1e-4 {
                break;
            }
            let share = free / (growable.len() as f32);
            let mut any_capped = false;
            for &i in &growable {
                let room = growth_limits[i] - sizes[i];
                if share >= room - 1e-4 {
                    sizes[i] = growth_limits[i];
                    any_capped = true;
                }
            }
            if !any_capped {
                for &i in &growable {
                    sizes[i] = (sizes[i] + share).min(growth_limits[i]);
                }
                break;
            }
            growable.retain(|&i| sizes[i] + 1e-4 < growth_limits[i]);
        }
    } else {
        for i in 0..count {
            if !collapsed[i] && fr_weights[i] <= 0.0 && growth_limits[i].is_finite() {
                sizes[i] = growth_limits[i];
            }
        }
    }

    let total_fr: f32 = fr_weights.iter().sum();
    if total_fr > 0.0 {
        if definite_axis && free_budget.is_finite() {
            // Iterative CSS Grid flexible track distribution honoring `minmax(min, Nfr)` floors.
            let mut frozen: Vec<bool> = (0..count)
                .map(|i| collapsed[i] || fr_weights[i] <= 0.0)
                .collect();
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
                .filter(|&i| !collapsed[i] && fr_weights[i] > 0.0)
                .map(|i| max_intrinsic[i].max(min_sizes[i]) / fr_weights[i])
                .fold(0.0_f32, f32::max);
            for i in 0..count {
                if !collapsed[i] && fr_weights[i] > 0.0 {
                    sizes[i] = (fr_unit * fr_weights[i]).max(min_sizes[i]);
                }
            }
        }
    } else if definite_axis && free_budget.is_finite() && stretch_auto {
        let auto_count = (0..count).filter(|&i| !collapsed[i] && is_auto[i]).count();
        if auto_count > 0 {
            let used: f32 = sizes.iter().sum();
            let rem = (free_budget - used).max(0.0);
            if rem > 0.0 {
                let add = rem / (auto_count as f32);
                for i in 0..count {
                    if !collapsed[i] && is_auto[i] {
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
        if self.has_backdrop_host_child {
            tree::Tag::of::<super::flex::IssBackdropHostFlexTag>()
        } else {
            tree::Tag::of::<FlexPaintOrderState>()
        }
    }

    fn state(&self) -> tree::State {
        tree::State::new(FlexPaintOrderState {
            #[cfg(feature = "wgpu")]
            surface_visual_hash: self.surface_visual_hash,
            ..FlexPaintOrderState::default()
        })
    }

    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.children);
        let flags = crate::iss_box::SubtreeFlags::aggregate_children(&tree.children);
        let st = tree.state.downcast_mut::<FlexPaintOrderState>();
        st.subtree_flags = flags;
        #[cfg(feature = "wgpu")]
        {
            st.surface_visual_hash = self.surface_visual_hash;
        }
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
        let delegate_insets = crate::frame_context::FrameContext::with(|fc| {
            fc.delegate_insets.take().unwrap_or_default()
        });
        let eff_template_cols = dyn_ov
            .as_ref()
            .and_then(|o| o.grid_template_columns.as_ref())
            .or(self.template_cols.as_ref());
        let eff_template_rows = dyn_ov
            .as_ref()
            .and_then(|o| o.grid_template_rows.as_ref())
            .or(self.template_rows.as_ref());
        let eff_auto_flow = dyn_ov
            .as_ref()
            .and_then(|o| o.grid_auto_flow)
            .unwrap_or(self.auto_flow);
        let eff_auto_cols = dyn_ov
            .as_ref()
            .and_then(|o| o.grid_auto_columns)
            .unwrap_or(self.auto_cols);
        let eff_auto_rows = dyn_ov
            .as_ref()
            .and_then(|o| o.grid_auto_rows)
            .unwrap_or(self.auto_rows);
        let has_dyn_gap_x = dyn_ov.as_ref().is_some_and(|o| o.gap_x.is_some());
        let has_dyn_gap_y = dyn_ov.as_ref().is_some_and(|o| o.gap_y.is_some());
        let mut eff_gap_x = dyn_ov
            .as_ref()
            .and_then(|o| o.gap_x)
            .unwrap_or(self.gap_x)
            .max(0.0);
        let mut eff_gap_y = dyn_ov
            .as_ref()
            .and_then(|o| o.gap_y)
            .unwrap_or(self.gap_y)
            .max(0.0);
        let eff_justify_content = dyn_ov
            .as_ref()
            .and_then(|o| o.justify_content)
            .unwrap_or(self.justify_content);
        let eff_align_content = dyn_ov
            .as_ref()
            .and_then(|o| o.align_content)
            .unwrap_or(self.align_content);
        let eff_justify_items = dyn_ov
            .as_ref()
            .and_then(|o| o.justify_items)
            .unwrap_or(self.justify_items);
        let eff_align_items = dyn_ov
            .as_ref()
            .and_then(|o| o.align_items)
            .unwrap_or(self.align_items);

        let n = self.children.len();
        let direct_ops = crate::selector_ctx::take_pending_direct_ops();
        let peer_snaps = crate::selector_ctx::collect_preceding_peers_flat(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(crate::selector_ctx::is_selector_tree);

        let max_w = limits.max().width;
        let min_w = limits.min().width;
        let max_h = limits.max().height;
        let min_h = limits.min().height;

        let tight_w = max_w.is_finite() && (max_w - min_w).abs() < 1e-3 && max_w > 0.0;
        let tight_h = max_h.is_finite() && (max_h - min_h).abs() < 1e-3 && max_h > 0.0;
        let definite_w = max_w.is_finite() && (!matches!(self.width, Length::Shrink) || tight_w);
        let definite_h = max_h.is_finite() && (!matches!(self.height, Length::Shrink) || tight_h);

        let u_pad = delegate_insets.user_pad;
        let b_pad = delegate_insets.border_pad;
        let pad_h = u_pad.left + u_pad.right;
        let pad_v = u_pad.top + u_pad.bottom;

        if n == 0 {
            let st = tree.state.downcast_mut::<FlexPaintOrderState>();
            st.ordered_indices.clear();
            st.sr_only_indices.clear();
            st.is_identity_order = true;
            st.needs_layered_paint = false;
            st.subtree_flags = crate::iss_box::SubtreeFlags::populated_empty();
            let rw = if self.width.is_fill() && !limits.max().width.is_finite() {
                Length::Shrink
            } else {
                self.width
            };
            let rh = if self.height.is_fill() && !limits.max().height.is_finite() {
                Length::Shrink
            } else {
                self.height
            };
            let resolved = limits.resolve(rw, rh, Size::ZERO);
            return layout::Node::new(resolved);
        }

        // 1. Read child metadata and compute stable visual order (`order-*`),
        // skipping any children that resolve to `hidden` under live container/selector queries
        // and treating `sr-only` children (`position: absolute; 1x1`) as out-of-flow.
        let mut hidden_mask = vec![false; n];
        if need_sel || crate::selector_ctx::has_active_inherited_ops() {
            let probe_limits = layout::Limits::new(Size::ZERO, limits.max());
            for (i, slot) in hidden_mask.iter_mut().enumerate() {
                if crate::selector_ctx::is_selector_tree_may_hide(&tree.children[i]) {
                    let _sel_guard = crate::selector_ctx::ChildSelectorGuard::enter(
                        iss_core::ChildPosition::new(i, n),
                        &direct_ops,
                        peer_snaps.as_ref().map(|p| (p, i)),
                    );
                    let _ = self.children[i].as_widget_mut().layout(
                        &mut tree.children[i],
                        renderer,
                        &probe_limits,
                    );
                    if crate::selector_ctx::is_selector_tree_hidden(&tree.children[i]) {
                        *slot = true;
                    }
                }
            }
        }
        let sr_only_mask: Vec<bool> = (0..n)
            .map(|i| !hidden_mask[i] && crate::iss_box::is_sr_only_tree(&tree.children[i]))
            .collect();
        let abs_mask: Vec<bool> = (0..n)
            .map(|i| {
                !hidden_mask[i]
                    && !sr_only_mask[i]
                    && crate::iss_box::read_iss_item_meta(&tree.children[i])
                        .is_some_and(|m| m.is_absolute)
            })
            .collect();
        let metas: Vec<FlexGridItemMeta> = self
            .children
            .iter()
            .enumerate()
            .map(|(i, c)| read_child_meta(c, &tree.children[i]))
            .collect();

        let mut ordered: Vec<usize> = (0..n)
            .filter(|&i| !hidden_mask[i] && !sr_only_mask[i] && !abs_mask[i])
            .collect();
        ordered.sort_by_key(|&i| metas[i].order);

        let mut paint_candidates: Vec<usize> = Vec::with_capacity(n);
        let mut in_flow_iter = ordered.iter().copied().peekable();
        for i in 0..n {
            if hidden_mask[i] || sr_only_mask[i] {
                continue;
            }
            if abs_mask[i] {
                paint_candidates.push(i);
            } else if let Some(nxt) = in_flow_iter.next() {
                paint_candidates.push(nxt);
            }
        }
        paint_candidates.extend(in_flow_iter);
        let paint_order = compute_appendix_e_paint_order(&paint_candidates, &tree.children, true);
        let is_identity_order = paint_order.len() == n
            && paint_order.iter().enumerate().all(|(pos, &idx)| pos == idx);
        let needs_layered_paint = paint_order.iter().any(|&idx| {
            crate::iss_box::read_iss_item_meta(&tree.children[idx])
                .is_some_and(|m| m.has_position || m.z_explicit)
        });
        {
            let st = tree.state.downcast_mut::<FlexPaintOrderState>();
            st.is_identity_order = is_identity_order;
            st.needs_layered_paint = needs_layered_paint;
            st.sr_only_indices.clear();
            for (i, &is_sr) in sr_only_mask.iter().enumerate() {
                if is_sr {
                    st.sr_only_indices.push(i);
                }
            }
            if is_identity_order {
                st.ordered_indices.clear();
            } else {
                st.ordered_indices = paint_order;
            }
        }

        let resolve_w = if self.width.is_fill() && !limits.max().width.is_finite() {
            Length::Shrink
        } else {
            self.width
        };
        let resolve_h = if self.height.is_fill() && !limits.max().height.is_finite() {
            Length::Shrink
        } else {
            self.height
        };
        if ordered.is_empty() {
            let resolved = limits.resolve(resolve_w, resolve_h, Size::ZERO);
            let self_cb = Size::new(
                (resolved.width + pad_h).max(0.0),
                (resolved.height + pad_v).max(0.0),
            );
            let (abs_cb_size, abs_off) = if delegate_insets.host_is_abs_cb {
                (self_cb, Point::new(-u_pad.left, -u_pad.top))
            } else {
                let anc_cb = crate::frame_context::FrameContext::with(|fc| {
                    fc.layout_cb_stack.borrow().last().copied()
                });
                (anc_cb.unwrap_or(self_cb), Point::ORIGIN)
            };
            let abs_limits = layout::Limits::new(abs_cb_size, abs_cb_size);
            let sr_limits = layout::Limits::new(Size::ZERO, Size::new(1.0, 1.0));
            let final_nodes = (0..n)
                .map(|i| {
                    if abs_mask[i] {
                        let _sel_guard = need_sel.then(|| {
                            crate::selector_ctx::ChildSelectorGuard::enter(
                                iss_core::ChildPosition::new(i, n),
                                &direct_ops,
                                peer_snaps.as_ref().map(|p| (p, i)),
                            )
                        });
                        self.children[i]
                            .as_widget_mut()
                            .layout(&mut tree.children[i], renderer, &abs_limits)
                            .move_to(abs_off)
                    } else if sr_only_mask[i] {
                        self.children[i].as_widget_mut().layout(
                            &mut tree.children[i],
                            renderer,
                            &sr_limits,
                        )
                    } else {
                        layout::Node::new(Size::ZERO)
                    }
                })
                .collect();
            let flags = crate::iss_box::SubtreeFlags::aggregate_children(&tree.children);
            tree.state
                .downcast_mut::<FlexPaintOrderState>()
                .subtree_flags = flags;
            return layout::Node::with_children(resolved, final_nodes);
        }

        // 2. Expand explicit templates (`Tracks`, `AutoRepeat`, `Subgrid`) & run W3C auto-placement.
        let subgrid_cols_ctx = if matches!(eff_template_cols, Some(ResolvedGridTemplate::Subgrid)) {
            crate::frame_context::FrameContext::with(|fc| fc.subgrid_cols_stack.borrow().last().cloned())
        } else {
            None
        };
        let subgrid_rows_ctx = if matches!(eff_template_rows, Some(ResolvedGridTemplate::Subgrid)) {
            crate::frame_context::FrameContext::with(|fc| {
                fc.subgrid_rows_reads.set(fc.subgrid_rows_reads.get().wrapping_add(1));
                fc.subgrid_rows_stack.borrow().last().cloned()
            })
        } else {
            None
        };
        let exp_cols = expand_axis_template(
            eff_template_cols,
            max_w,
            eff_gap_x,
            subgrid_cols_ctx.as_ref(),
            b_pad.left + u_pad.left,
            b_pad.right + u_pad.right,
        );
        let exp_rows = expand_axis_template(
            eff_template_rows,
            max_h,
            eff_gap_y,
            subgrid_rows_ctx.as_ref(),
            b_pad.top + u_pad.top,
            b_pad.bottom + u_pad.bottom,
        );
        if let Some(sg) = exp_cols.subgrid_gap
            && !self.has_explicit_gap_x && !has_dyn_gap_x {
                eff_gap_x = sg;
            }
        if let Some(sg) = exp_rows.subgrid_gap
            && !self.has_explicit_gap_y && !has_dyn_gap_y {
                eff_gap_y = sg;
            }
        let explicit_cols = exp_cols
            .subgrid_sizes
            .as_ref()
            .map_or(exp_cols.explicit_tracks.len(), Vec::len);
        let explicit_rows = exp_rows
            .subgrid_sizes
            .as_ref()
            .map_or(exp_rows.explicit_tracks.len(), Vec::len);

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

        let is_col_flow = matches!(eff_auto_flow, GridAutoFlow::Col | GridAutoFlow::ColDense);
        let is_dense = matches!(
            eff_auto_flow,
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

        // Collapse empty `repeat(auto-fit, ...)` tracks per CSS Grid §7.2.3.2.
        let mut collapsed_cols = vec![false; total_cols];
        if exp_cols.auto_repeat_kind == Some(GridAutoRepeatKind::AutoFit) {
            let mut occupied_col = vec![false; total_cols];
            for &i in &ordered {
                let c = cells[i];
                for occ in occupied_col
                    .iter_mut()
                    .take((c.col + c.cspan).min(total_cols))
                    .skip(c.col)
                {
                    *occ = true;
                }
            }
            for c in 0..explicit_cols.min(total_cols) {
                if !occupied_col[c] {
                    collapsed_cols[c] = true;
                }
            }
        }
        let mut collapsed_rows = vec![false; total_rows];
        if exp_rows.auto_repeat_kind == Some(GridAutoRepeatKind::AutoFit) {
            let mut occupied_row = vec![false; total_rows];
            for &i in &ordered {
                let c = cells[i];
                for occ in occupied_row
                    .iter_mut()
                    .take((c.row + c.rspan).min(total_rows))
                    .skip(c.row)
                {
                    *occ = true;
                }
            }
            for r in 0..explicit_rows.min(total_rows) {
                if !occupied_row[r] {
                    collapsed_rows[r] = true;
                }
            }
        }

        // 3. Build track definitions for every column and row.
        let col_defs: Vec<GridTrack> = (0..total_cols)
            .map(|c| {
                exp_cols
                    .explicit_tracks
                    .get(c)
                    .copied()
                    .unwrap_or(eff_auto_cols)
            })
            .collect();
        let row_defs: Vec<GridTrack> = (0..total_rows)
            .map(|r| {
                exp_rows
                    .explicit_tracks
                    .get(r)
                    .copied()
                    .unwrap_or(eff_auto_rows)
            })
            .collect();

        // 4. Resolve column track widths (using subgrid tracks directly when active).
        let is_rtl = crate::selector_ctx::is_current_direction_rtl()
            || dyn_ov.as_ref().is_some_and(|o| o.resolved_rtl);
        let col_widths = if let Some(ref sg_cols) = exp_cols.subgrid_sizes {
            let mut w = vec![0.0_f32; total_cols];
            for (c, slot) in w.iter_mut().enumerate().take(total_cols) {
                *slot = sg_cols.get(c).copied().unwrap_or(0.0);
            }
            w
        } else {
            let needs_col_max = col_defs.iter().any(|t| {
                matches!(
                    t,
                    GridTrack::Auto
                        | GridTrack::MaxContent
                        | GridTrack::Fr(_)
                        | GridTrack::MinMax(GridTrackBound::MaxContent, _)
                        | GridTrack::MinMax(_, GridTrackBound::Auto | GridTrackBound::MaxContent)
                )
            });
            let needs_col_min = col_defs.iter().any(|t| {
                matches!(
                    t,
                    GridTrack::Auto
                        | GridTrack::MinContent
                        | GridTrack::Fr(_)
                        | GridTrack::MinMax(
                            GridTrackBound::Auto | GridTrackBound::MinContent,
                            _
                        )
                        | GridTrack::MinMax(_, GridTrackBound::MinContent)
                )
            });
            let mut col_min_intr = vec![0.0_f32; total_cols];
            let mut col_max_intr = vec![0.0_f32; total_cols];
            if needs_col_max || needs_col_min {
                let probe_limits =
                    layout::Limits::new(Size::ZERO, Size::new(f32::INFINITY, f32::INFINITY));
                for &i in &ordered {
                    let cell = cells[i];
                    let _sel_guard = need_sel.then(|| {
                        crate::selector_ctx::ChildSelectorGuard::enter(
                            iss_core::ChildPosition::new(i, n),
                            &direct_ops,
                            peer_snaps.as_ref().map(|p| (p, i)),
                        )
                    });
                    if needs_col_max {
                        // `max-content` probes are throwaway: children must not persist state.
                        let _throwaway = crate::frame_context::ThrowawayProbeGuard::enter();
                        let node = self.children[i].as_widget_mut().layout(
                            &mut tree.children[i],
                            renderer,
                            &probe_limits,
                        );
                        let w = node.size().width;
                        if w.is_finite() {
                            if cell.cspan == 1 {
                                col_max_intr[cell.col] = col_max_intr[cell.col].max(w);
                            } else {
                                let per = (w - eff_gap_x * ((cell.cspan - 1) as f32)).max(0.0)
                                    / (cell.cspan as f32);
                                for c in cell.col..(cell.col + cell.cspan) {
                                    if matches!(
                                        col_defs[c],
                                        GridTrack::Auto
                                            | GridTrack::MinContent
                                            | GridTrack::MaxContent
                                    ) {
                                        col_max_intr[c] = col_max_intr[c].max(per);
                                    }
                                }
                            }
                        }
                    }
                    if needs_col_min {
                        let _probe_g = crate::frame_context::LayoutProbeGuard::enter(
                            crate::frame_context::LayoutProbeMode::MinContentWidth,
                        );
                        let node = self.children[i].as_widget_mut().layout(
                            &mut tree.children[i],
                            renderer,
                            &probe_limits,
                        );
                        let w = node.size().width;
                        if w.is_finite() {
                            if cell.cspan == 1 {
                                col_min_intr[cell.col] = col_min_intr[cell.col].max(w);
                            } else {
                                let per = (w - eff_gap_x * ((cell.cspan - 1) as f32)).max(0.0)
                                    / (cell.cspan as f32);
                                for c in cell.col..(cell.col + cell.cspan) {
                                    if matches!(
                                        col_defs[c],
                                        GridTrack::Auto
                                            | GridTrack::MinContent
                                            | GridTrack::MaxContent
                                    ) {
                                        col_min_intr[c] = col_min_intr[c].max(per);
                                    }
                                }
                            }
                        }
                    }
                }
            }

            let stretch_auto_cols =
                matches!(eff_justify_content, JustifyContent::Normal | JustifyContent::Stretch);
            resolve_grid_tracks(
                &col_defs,
                &col_min_intr,
                &col_max_intr,
                max_w,
                definite_w,
                eff_gap_x,
                stretch_auto_cols,
                &collapsed_cols,
            )
        };

        let active_cols = (0..total_cols).filter(|&c| !collapsed_cols[c]).count();
        let total_cols_w: f32 =
            col_widths.iter().sum::<f32>() + eff_gap_x * (active_cols.saturating_sub(1) as f32);
        let container_w = if definite_w {
            max_w
        } else {
            total_cols_w.clamp(min_w, max_w)
        };

        let free_w = (container_w - total_cols_w).max(0.0);
        let (lead_x, extra_gap_x) = compute_distribution(
            free_w,
            active_cols.max(1),
            justify_to_distribution(eff_justify_content),
        );
        let mut col_x = vec![0.0_f32; total_cols];
        if is_rtl {
            let mut cur_right = container_w - lead_x;
            for c in 0..total_cols {
                if collapsed_cols[c] {
                    col_x[c] = cur_right;
                } else {
                    cur_right -= col_widths[c];
                    col_x[c] = cur_right;
                    cur_right -= eff_gap_x + extra_gap_x;
                }
            }
        } else {
            let mut cur = lead_x;
            for c in 0..total_cols {
                col_x[c] = cur;
                if !collapsed_cols[c] {
                    cur += col_widths[c] + eff_gap_x + extra_gap_x;
                }
            }
        }

        // 5. Measure each item's natural height at its resolved cell width for row track sizing,
        // pushing `SubgridColsGuard` so nested `grid-cols-subgrid` children inherit exact columns.
        let mut row_intrinsics = vec![0.0_f32; total_rows];
        let mut multi_row_reqs: Vec<(usize, usize, f32)> = Vec::new();
        let mut row_nodes: Vec<Option<layout::Node>> = (0..n).map(|_| None).collect();
        let mut item_baseline = vec![0.0_f32; n];
        let mut row_max_baseline = vec![0.0_f32; total_rows];
        let mut row_max_descent = vec![0.0_f32; total_rows];
        let mut row_has_baseline = vec![false; total_rows];

        for &i in &ordered {
            let cell = cells[i];
            let (raw_x0, raw_x1) = if is_rtl {
                (
                    col_x[cell.col + cell.cspan - 1],
                    col_x[cell.col] + col_widths[cell.col],
                )
            } else {
                (
                    col_x[cell.col],
                    col_x[cell.col + cell.cspan - 1] + col_widths[cell.col + cell.cspan - 1],
                )
            };
            let area_w = (raw_x1.round() - raw_x0.round()).max(0.0);
            let jx = effective_justify_items(eff_justify_items, metas[i].justify_self);
            let ay = effective_align_items(eff_align_items, metas[i].align_self);
            let child_size_hint = self.children[i].as_widget().size();
            let has_fixed_w = matches!(child_size_hint.width, Length::Fixed(_));
            let stretch_x = matches!(jx, JustifyItems::Stretch | JustifyItems::Normal)
                && !metas[i].has_explicit_width
                && !has_fixed_w;
            let allow_overflow_w = has_fixed_w && (metas[i].margin_auto_mask & 0b1010) == 0;
            let probe_max_w = if allow_overflow_w {
                f32::INFINITY
            } else {
                area_w
            };
            let probe_limits = layout::Limits::new(
                Size::new(if stretch_x { area_w } else { 0.0 }, 0.0),
                Size::new(probe_max_w, f32::INFINITY),
            );
            let _subgrid_cols_guard = crate::frame_context::SubgridColsGuard::enter(
                crate::frame_context::SubgridAxisCtx {
                    tracks: col_widths[cell.col..(cell.col + cell.cspan).min(total_cols)].to_vec(),
                    gap: eff_gap_x + extra_gap_x,
                },
            );
            let _sel_guard = need_sel.then(|| {
                crate::selector_ctx::ChildSelectorGuard::enter(
                    iss_core::ChildPosition::new(i, n),
                    &direct_ops,
                    peer_snaps.as_ref().map(|p| (p, i)),
                )
            });
            let bl_guard =
                (ay == AlignItems::Baseline).then(crate::frame_context::FirstBaselineProbeGuard::enter);
            let subgrid_reads_before =
                crate::frame_context::FrameContext::with(|fc| fc.subgrid_rows_reads.get());
            let node = self.children[i].as_widget_mut().layout(
                &mut tree.children[i],
                renderer,
                &probe_limits,
            );
            // A child that consumed an inherited row-track context was measured against tracks
            // that are not final yet; it must be re-laid out in Pass 6 under `SubgridRowsGuard`.
            let measured_subgrid_rows = crate::frame_context::FrameContext::with(|fc| {
                fc.subgrid_rows_reads.get() != subgrid_reads_before
            });
            let h = node.size().height;
            if let Some(ref g) = bl_guard {
                let bl = g
                    .take_local_baseline()
                    .map(|local_bl| first_leaf_y_offset(&node) + local_bl)
                    .or(metas[i].baseline_hint)
                    .unwrap_or(h);
                item_baseline[i] = bl;
                if cell.rspan == 1 && h.is_finite() {
                    row_has_baseline[cell.row] = true;
                    row_max_baseline[cell.row] = row_max_baseline[cell.row].max(bl);
                    row_max_descent[cell.row] = row_max_descent[cell.row].max((h - bl).max(0.0));
                }
            }
            drop(bl_guard);
            row_nodes[i] = (!measured_subgrid_rows).then_some(node);
            if !h.is_finite() {
                continue;
            }
            if cell.rspan == 1 {
                row_intrinsics[cell.row] = row_intrinsics[cell.row].max(h);
            } else {
                multi_row_reqs.push((cell.row, cell.rspan, h));
            }
        }
        for r in 0..total_rows {
            if row_has_baseline[r] {
                row_intrinsics[r] =
                    row_intrinsics[r].max(row_max_baseline[r] + row_max_descent[r]);
            }
        }

        // Distribute spanning items' extra height across spanned intrinsic rows.
        for (r0, rspan, req_h) in multi_row_reqs {
            let gaps = eff_gap_y * ((rspan - 1) as f32);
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
            matches!(eff_align_content, AlignContent::Normal | AlignContent::Stretch);
        let row_heights = if let Some(ref sg_rows) = exp_rows.subgrid_sizes {
            let mut h = vec![0.0_f32; total_rows];
            for (r, slot) in h.iter_mut().enumerate().take(total_rows) {
                *slot = sg_rows.get(r).copied().unwrap_or(0.0);
            }
            h
        } else {
            resolve_grid_tracks(
                &row_defs,
                &row_intrinsics,
                &row_intrinsics,
                max_h,
                definite_h,
                eff_gap_y,
                stretch_auto_rows,
                &collapsed_rows,
            )
        };

        let active_rows = (0..total_rows).filter(|&r| !collapsed_rows[r]).count();
        let total_rows_h: f32 =
            row_heights.iter().sum::<f32>() + eff_gap_y * (active_rows.saturating_sub(1) as f32);
        let container_h = if definite_h {
            max_h
        } else {
            total_rows_h.clamp(min_h, max_h)
        };

        let free_h = (container_h - total_rows_h).max(0.0);
        let (lead_y, extra_gap_y) = compute_distribution(
            free_h,
            active_rows.max(1),
            align_content_to_distribution(eff_align_content),
        );
        let mut row_y = vec![0.0_f32; total_rows];
        {
            let mut cur = lead_y;
            for r in 0..total_rows {
                row_y[r] = cur;
                if !collapsed_rows[r] {
                    cur += row_heights[r] + eff_gap_y + extra_gap_y;
                }
            }
        }

        // 6. Final layout and 2D alignment (`justify-items`/`justify-self` & `align-items`/`align-self`).
        let mut placed: Vec<Option<layout::Node>> = (0..n).map(|_| None).collect();

        for &i in &ordered {
            let cell = cells[i];
            let m = metas[i];
            let (raw_x0, raw_x1) = if is_rtl {
                (
                    col_x[cell.col + cell.cspan - 1],
                    col_x[cell.col] + col_widths[cell.col],
                )
            } else {
                (
                    col_x[cell.col],
                    col_x[cell.col + cell.cspan - 1] + col_widths[cell.col + cell.cspan - 1],
                )
            };
            let area_x = raw_x0.round();
            let area_w = (raw_x1.round() - area_x).max(0.0);

            let raw_y0 = row_y[cell.row];
            let raw_y1 = row_y[cell.row + cell.rspan - 1] + row_heights[cell.row + cell.rspan - 1];
            let area_y = raw_y0.round();
            let area_h = (raw_y1.round() - area_y).max(0.0);

            let jx = effective_justify_items(eff_justify_items, m.justify_self);
            let ay = effective_align_items(eff_align_items, m.align_self);

            let child_size = self.children[i].as_widget().size();
            let stretch_x = matches!(jx, JustifyItems::Stretch | JustifyItems::Normal)
                && !m.has_explicit_width
                && !matches!(child_size.width, Length::Fixed(_));
            let stretch_y = matches!(ay, AlignItems::Stretch)
                && !m.has_explicit_height
                && !matches!(child_size.height, Length::Fixed(_));

            let has_relative_height = (m.has_explicit_height
                && !matches!(child_size.height, Length::Fixed(_)))
                || matches!(
                    m.min_height,
                    Some(
                        iss_core::IssLength::Percent(_)
                            | iss_core::IssLength::Fraction(_, _)
                            | iss_core::IssLength::CalcLinear(_, _)
                            | iss_core::IssLength::Full
                    )
                )
                || matches!(
                    m.max_height,
                    Some(
                        iss_core::IssLength::Percent(_)
                            | iss_core::IssLength::Fraction(_, _)
                            | iss_core::IssLength::CalcLinear(_, _)
                            | iss_core::IssLength::Full
                    )
                );
            let can_reuse_row_node = !child_size.height.is_fill()
                && !has_relative_height
                && row_nodes[i].as_ref().is_some_and(|rn| {
                    let rh = rn.size().height;
                    if stretch_y {
                        (rh - area_h).abs() < 1e-3
                    } else {
                        rh <= area_h + 1e-3
                    }
                });
            let node = if can_reuse_row_node {
                row_nodes[i].take().expect("checked")
            } else {
                let item_max_w = if matches!(child_size.width, Length::Fixed(_))
                    && (m.margin_auto_mask & 0b1010) == 0
                {
                    f32::INFINITY
                } else {
                    area_w
                };
                let item_max_h = if matches!(child_size.height, Length::Fixed(_))
                    && (m.margin_auto_mask & 0b0101) == 0
                {
                    f32::INFINITY
                } else {
                    area_h
                };
                let item_limits = layout::Limits::new(
                    Size::new(
                        if stretch_x { area_w } else { 0.0 },
                        if stretch_y { area_h } else { 0.0 },
                    ),
                    Size::new(item_max_w, item_max_h),
                );
                let _subgrid_cols_guard = crate::frame_context::SubgridColsGuard::enter(
                    crate::frame_context::SubgridAxisCtx {
                        tracks: col_widths[cell.col..(cell.col + cell.cspan).min(total_cols)]
                            .to_vec(),
                        gap: eff_gap_x + extra_gap_x,
                    },
                );
                let _subgrid_rows_guard = crate::frame_context::SubgridRowsGuard::enter(
                    crate::frame_context::SubgridAxisCtx {
                        tracks: row_heights[cell.row..(cell.row + cell.rspan).min(total_rows)]
                            .to_vec(),
                        gap: eff_gap_y + extra_gap_y,
                    },
                );
                let _sel_guard = need_sel.then(|| {
                    crate::selector_ctx::ChildSelectorGuard::enter(
                        iss_core::ChildPosition::new(i, n),
                        &direct_ops,
                        peer_snaps.as_ref().map(|p| (p, i)),
                    )
                });
                self.children[i].as_widget_mut().layout(
                    &mut tree.children[i],
                    renderer,
                    &item_limits,
                )
            };
            let sz = node.size();

            let raw_w = raw_x1 - raw_x0;
            let raw_h = raw_y1 - raw_y0;
            let pos_x = match jx {
                JustifyItems::Start | JustifyItems::Normal | JustifyItems::Stretch => {
                    if is_rtl {
                        (raw_x1 - sz.width).round()
                    } else {
                        area_x
                    }
                }
                JustifyItems::Center => (raw_x0 + (raw_w - sz.width) * 0.5).round(),
                JustifyItems::CenterSafe => (raw_x0 + ((raw_w - sz.width) * 0.5).max(0.0)).round(),
                JustifyItems::End => {
                    if is_rtl {
                        area_x
                    } else {
                        (raw_x1 - sz.width).round()
                    }
                }
                JustifyItems::EndSafe => {
                    if is_rtl {
                        area_x
                    } else {
                        (raw_x1 - sz.width).max(raw_x0).round()
                    }
                }
            };
            let pos_y = match ay {
                AlignItems::Start | AlignItems::Stretch => area_y,
                AlignItems::Baseline => {
                    (area_y + (row_max_baseline[cell.row] - item_baseline[i]).max(0.0)).round()
                }
                AlignItems::Center => (raw_y0 + (raw_h - sz.height) * 0.5).round(),
                AlignItems::CenterSafe => (raw_y0 + ((raw_h - sz.height) * 0.5).max(0.0)).round(),
                AlignItems::End => (raw_y1 - sz.height).round(),
                AlignItems::EndSafe => (raw_y1 - sz.height).max(raw_y0).round(),
            };

            placed[i] = Some(node.move_to(Point::new(pos_x, pos_y)));
        }

        let resolved = limits.resolve(resolve_w, resolve_h, Size::new(container_w, container_h));
        let self_cb = Size::new(
            (resolved.width + pad_h).max(0.0),
            (resolved.height + pad_v).max(0.0),
        );
        let (abs_cb_size, abs_off) = if delegate_insets.host_is_abs_cb {
            (self_cb, Point::new(-u_pad.left, -u_pad.top))
        } else {
            let anc_cb = crate::frame_context::FrameContext::with(|fc| {
                fc.layout_cb_stack.borrow().last().copied()
            });
            (anc_cb.unwrap_or(self_cb), Point::ORIGIN)
        };
        let abs_limits = layout::Limits::new(abs_cb_size, abs_cb_size);
        let sr_limits = layout::Limits::new(Size::ZERO, Size::new(1.0, 1.0));
        let final_nodes: Vec<layout::Node> = placed
            .into_iter()
            .enumerate()
            .map(|(i, opt)| {
                opt.unwrap_or_else(|| {
                    if abs_mask[i] {
                        let _sel_guard = need_sel.then(|| {
                            crate::selector_ctx::ChildSelectorGuard::enter(
                                iss_core::ChildPosition::new(i, n),
                                &direct_ops,
                                peer_snaps.as_ref().map(|p| (p, i)),
                            )
                        });
                        self.children[i]
                            .as_widget_mut()
                            .layout(&mut tree.children[i], renderer, &abs_limits)
                            .move_to(abs_off)
                    } else if sr_only_mask[i] {
                        self.children[i].as_widget_mut().layout(
                            &mut tree.children[i],
                            renderer,
                            &sr_limits,
                        )
                    } else {
                        layout::Node::new(Size::ZERO)
                    }
                })
            })
            .collect();
        let flags = crate::iss_box::SubtreeFlags::aggregate_children(&tree.children);
        tree.state
            .downcast_mut::<FlexPaintOrderState>()
            .subtree_flags = flags;
        layout::Node::with_children(resolved, final_nodes)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let n = self.children.len();
        let direct_ops = crate::selector_ctx::take_pending_direct_ops();
        let peer_snaps = crate::selector_ctx::collect_preceding_peers_flat(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(crate::selector_ctx::is_selector_tree);
        operation.traverse(&mut |operation| {
            for (idx, ((child, child_tree), child_layout)) in self
                .children
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
                .enumerate()
            {
                let _sel_guard = need_sel.then(|| {
                    crate::selector_ctx::ChildSelectorGuard::enter(
                        iss_core::ChildPosition::new(idx, n),
                        &direct_ops,
                        peer_snaps.as_ref().map(|p| (p, idx)),
                    )
                });
                child
                    .as_widget_mut()
                    .operate(child_tree, child_layout, renderer, operation);
            }
        });
        let flags = crate::iss_box::SubtreeFlags::aggregate_children(&tree.children);
        tree.state
            .downcast_mut::<FlexPaintOrderState>()
            .subtree_flags = flags;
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
        if crate::frame_context::FrameContext::with(|fc| fc.record_input_modality(event)) {
            shell.request_redraw();
        }
        let n = self.children.len();
        let direct_ops = crate::selector_ctx::take_pending_direct_ops();
        let peer_snaps = crate::selector_ctx::collect_preceding_peers_flat(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(crate::selector_ctx::is_selector_tree);
        let is_identity = tree
            .state
            .downcast_ref::<FlexPaintOrderState>()
            .is_identity_order;
        let layout_len = layout.children().len();
        if is_identity {
            let count = n.min(tree.children.len()).min(layout_len);
            for idx in (0..count).rev() {
                let _sel_guard = need_sel.then(|| {
                    crate::selector_ctx::ChildSelectorGuard::enter(
                        iss_core::ChildPosition::new(idx, n),
                        &direct_ops,
                        peer_snaps.as_ref().map(|p| (p, idx)),
                    )
                });
                self.children[idx].as_widget_mut().update(
                    &mut tree.children[idx],
                    event,
                    layout.child(idx),
                    cursor,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
            }
            let flags = crate::iss_box::SubtreeFlags::aggregate_children(&tree.children);
            tree.state
                .downcast_mut::<FlexPaintOrderState>()
                .subtree_flags = flags;
            return;
        }
        let (order, sr_only) = {
            let st = tree.state.downcast_ref::<FlexPaintOrderState>();
            (st.ordered_indices.clone(), st.sr_only_indices.clone())
        };
        for &idx in order.iter().rev() {
            if idx < n && idx < tree.children.len() && idx < layout_len {
                let _sel_guard = need_sel.then(|| {
                    crate::selector_ctx::ChildSelectorGuard::enter(
                        iss_core::ChildPosition::new(idx, n),
                        &direct_ops,
                        peer_snaps.as_ref().map(|p| (p, idx)),
                    )
                });
                self.children[idx].as_widget_mut().update(
                    &mut tree.children[idx],
                    event,
                    layout.child(idx),
                    cursor,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
            }
        }
        // Keep `sr-only` children reachable in `update()` for keyboard/focus events (e.g. `sr-only focus:not-sr-only`).
        for &idx in sr_only.iter().rev() {
            if idx < n && idx < tree.children.len() && idx < layout_len {
                let _sel_guard = need_sel.then(|| {
                    crate::selector_ctx::ChildSelectorGuard::enter(
                        iss_core::ChildPosition::new(idx, n),
                        &direct_ops,
                        peer_snaps.as_ref().map(|p| (p, idx)),
                    )
                });
                self.children[idx].as_widget_mut().update(
                    &mut tree.children[idx],
                    event,
                    layout.child(idx),
                    cursor,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
            }
        }
        let flags = crate::iss_box::SubtreeFlags::aggregate_children(&tree.children);
        tree.state
            .downcast_mut::<FlexPaintOrderState>()
            .subtree_flags = flags;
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
        let st = tree.state.downcast_ref::<FlexPaintOrderState>();
        let clip_active = has_active_rounded_clip();
        let n = self.children.len();
        let direct_ops = crate::selector_ctx::take_pending_direct_ops();
        let peer_snaps = crate::selector_ctx::collect_preceding_peers_flat(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(crate::selector_ctx::is_selector_tree);
        let draw_one = |idx: usize, child_layout: Layout<'_>, renderer: &mut Renderer| {
            let _sel_guard = need_sel.then(|| {
                crate::selector_ctx::ChildSelectorGuard::enter(
                    iss_core::ChildPosition::new(idx, n),
                    &direct_ops,
                    peer_snaps.as_ref().map(|p| (p, idx)),
                )
            });
            let _r = if clip_active {
                Some(ChildClampRadiusGuard::set_for_bounds(child_layout.bounds()))
            } else {
                None
            };
            self.children[idx].as_widget().draw(
                &tree.children[idx],
                renderer,
                theme,
                style,
                child_layout,
                cursor,
                viewport,
            );
        };
        if st.is_identity_order {
            let mut drawn = false;
            for (idx, child_layout) in layout.children().enumerate() {
                if idx >= self.children.len() {
                    break;
                }
                if st.needs_layered_paint && drawn {
                    #[cfg(feature = "wgpu")]
                    let _bclip = crate::gpu::GpuBackdropClipGuard::push(*viewport);
                    #[cfg(feature = "tiny-skia")]
                    let _sbclip = crate::effects::SkiaBackdropClipGuard::push(*viewport);
                    renderer.with_layer(*viewport, |r| draw_one(idx, child_layout, r));
                } else {
                    draw_one(idx, child_layout, renderer);
                }
                drawn = true;
            }
        } else {
            let layout_len = layout.children().len();
            let mut drawn = false;
            for &idx in &st.ordered_indices {
                if idx < self.children.len() && idx < layout_len {
                    let child_layout = layout.child(idx);
                    if st.needs_layered_paint && drawn {
                        #[cfg(feature = "wgpu")]
                        let _bclip = crate::gpu::GpuBackdropClipGuard::push(*viewport);
                        #[cfg(feature = "tiny-skia")]
                        let _sbclip = crate::effects::SkiaBackdropClipGuard::push(*viewport);
                        renderer.with_layer(*viewport, |r| draw_one(idx, child_layout, r));
                    } else {
                        draw_one(idx, child_layout, renderer);
                    }
                    drawn = true;
                }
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
        let st = tree.state.downcast_ref::<FlexPaintOrderState>();
        let n = self.children.len();
        let direct_ops = crate::selector_ctx::take_pending_direct_ops();
        let peer_snaps = crate::selector_ctx::collect_preceding_peers_flat(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(crate::selector_ctx::is_selector_tree);
        let layout_len = layout.children().len();
        if st.is_identity_order {
            let count = n.min(tree.children.len()).min(layout_len);
            for idx in (0..count).rev() {
                let _sel_guard = need_sel.then(|| {
                    crate::selector_ctx::ChildSelectorGuard::enter(
                        iss_core::ChildPosition::new(idx, n),
                        &direct_ops,
                        peer_snaps.as_ref().map(|p| (p, idx)),
                    )
                });
                let inter = self.children[idx].as_widget().mouse_interaction(
                    &tree.children[idx],
                    layout.child(idx),
                    cursor,
                    viewport,
                    renderer,
                );
                if inter != mouse::Interaction::None {
                    return inter;
                }
            }
            return mouse::Interaction::None;
        }
        for &idx in st.ordered_indices.iter().rev() {
            if idx < n && idx < tree.children.len() && idx < layout_len {
                let _sel_guard = need_sel.then(|| {
                    crate::selector_ctx::ChildSelectorGuard::enter(
                        iss_core::ChildPosition::new(idx, n),
                        &direct_ops,
                        peer_snaps.as_ref().map(|p| (p, idx)),
                    )
                });
                let inter = self.children[idx].as_widget().mouse_interaction(
                    &tree.children[idx],
                    layout.child(idx),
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
        let n = self.children.len();
        let direct_ops = crate::selector_ctx::take_pending_direct_ops();
        let peer_snaps = crate::selector_ctx::collect_preceding_peers_flat(&tree.children);
        let need_sel = !direct_ops.is_empty()
            || peer_snaps.is_some()
            || tree.children.iter().any(crate::selector_ctx::is_selector_tree);
        if !need_sel {
            return overlay::from_children(
                &mut self.children,
                tree,
                layout,
                renderer,
                viewport,
                translation,
            );
        }
        let overlays: Vec<overlay::Element<'b, Message, Theme, Renderer>> = self
            .children
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
            .enumerate()
            .filter_map(|(idx, ((child, child_tree), child_layout))| {
                let _sel_guard = crate::selector_ctx::ChildSelectorGuard::enter(
                    iss_core::ChildPosition::new(idx, n),
                    &direct_ops,
                    peer_snaps.as_ref().map(|p| (p, idx)),
                );
                child.as_widget_mut().overlay(
                    child_tree,
                    child_layout,
                    renderer,
                    viewport,
                    translation,
                )
            })
            .collect();
        if overlays.is_empty() {
            None
        } else {
            Some(overlay::Group::with_children(overlays).overlay())
        }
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
