//! Full CSS Flexbox ([`IssFlex`]) and 2D CSS Grid ([`IssGrid`]) layout containers.

mod flex;
mod grid;
mod inline_line;

pub use flex::IssFlex;
pub(crate) use flex::InlineFormatting;
pub(crate) use flex::{
    element_tag_may_need_backdrop_host, is_backdrop_host_flex_tag, is_block_flex_tag,
    IssFlexDivider,
};
#[cfg(feature = "wgpu")]
pub(crate) use flex::{flex_grid_divider_hash, flex_grid_surface_hash, is_flex_grid_tree};
pub use grid::IssGrid;
#[cfg(test)]
pub(crate) use grid::OccupancyGrid;

use iced::advanced::widget::tree::Tree;
use iced::{Element, Length};

use iss_core::{
    AlignContent, AlignItems, AlignSelf, GridLine, IssLength, JustifyContent, JustifyItems,
    JustifySelf, VerticalAlign,
};

use crate::iss_box::read_iss_item_meta;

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
    pub(crate) has_dynamic_width: bool,
    pub(crate) has_dynamic_height: bool,
    pub(crate) min_width: Option<IssLength>,
    pub(crate) max_width: Option<IssLength>,
    pub(crate) min_height: Option<IssLength>,
    pub(crate) max_height: Option<IssLength>,
    pub(crate) baseline_hint: Option<f32>,
    pub(crate) vertical_align: Option<VerticalAlign>,
    pub(crate) font_size: f32,
    pub(crate) min_box_x: f32,
    pub(crate) min_box_y: f32,
    /// Padding + border added to definite sizes / `flex-basis` / `min`/`max` under `box-sizing: content-box`.
    pub(crate) content_extra_x: f32,
    pub(crate) content_extra_y: f32,
    /// Bitmask of CSS `margin: auto` edges: bit 0 = top, bit 1 = right, bit 2 = bottom, bit 3 = left.
    pub(crate) margin_auto_mask: u8,
}

pub(super) fn read_child_meta<Message, Theme, Renderer>(
    child: &Element<'_, Message, Theme, Renderer>,
    child_tree: &Tree,
) -> FlexGridItemMeta
where
    Renderer: iced::advanced::Renderer,
{
    if let Some(meta) = read_iss_item_meta(child_tree) {
        if meta.has_flex_grid {
            return meta.flex_grid;
        }
        let hint = child.as_widget().size();
        return FlexGridItemMeta {
            has_explicit_width: meta.flex_grid.has_explicit_width
                || !matches!(hint.width, Length::Shrink),
            has_explicit_height: meta.flex_grid.has_explicit_height
                || !matches!(hint.height, Length::Shrink),
            has_dynamic_width: meta.flex_grid.has_dynamic_width,
            has_dynamic_height: meta.flex_grid.has_dynamic_height,
            margin_auto_mask: meta.flex_grid.margin_auto_mask,
            content_extra_x: meta.flex_grid.content_extra_x,
            content_extra_y: meta.flex_grid.content_extra_y,
            vertical_align: meta.flex_grid.vertical_align,
            ..Default::default()
        };
    }
    let hint = child.as_widget().size();
    FlexGridItemMeta {
        has_explicit_width: !matches!(hint.width, Length::Shrink),
        has_explicit_height: !matches!(hint.height, Length::Shrink),
        ..Default::default()
    }
}

/// Flex-aware variant of [`read_child_meta`] that maps native Iced `Length::Fill` /
/// `Length::FillPortion(p)` widgets (such as `input_tw(..., tw!("flex-1 ..."))`, which returns
/// a native `TextInput` without an `IssBox` wrapper) to CSS `flex-grow: p; flex-basis: 0px`
/// on the main axis so `gap_main` is reserved cleanly with 0.0px overflow.
pub(super) fn read_flex_child_meta<Message, Theme, Renderer>(
    child: &Element<'_, Message, Theme, Renderer>,
    child_tree: &Tree,
    is_row: bool,
) -> FlexGridItemMeta
where
    Renderer: iced::advanced::Renderer,
{
    if let Some(meta) = read_iss_item_meta(child_tree) {
        if meta.has_flex_grid {
            return meta.flex_grid;
        }
        let hint = child.as_widget().size();
        return FlexGridItemMeta {
            has_explicit_width: meta.flex_grid.has_explicit_width
                || !matches!(hint.width, Length::Shrink),
            has_explicit_height: meta.flex_grid.has_explicit_height
                || !matches!(hint.height, Length::Shrink),
            has_dynamic_width: meta.flex_grid.has_dynamic_width,
            has_dynamic_height: meta.flex_grid.has_dynamic_height,
            margin_auto_mask: meta.flex_grid.margin_auto_mask,
            content_extra_x: meta.flex_grid.content_extra_x,
            content_extra_y: meta.flex_grid.content_extra_y,
            vertical_align: meta.flex_grid.vertical_align,
            ..Default::default()
        };
    }
    let hint = child.as_widget().size();
    let main_len = if is_row { hint.width } else { hint.height };
    let (flex_grow, flex_basis) = match main_len {
        Length::Fill => (Some(1.0), Some(IssLength::Px(0.0))),
        Length::FillPortion(p) => (Some(f32::from(p)), Some(IssLength::Px(0.0))),
        _ => (None, None),
    };
    FlexGridItemMeta {
        flex_grow,
        flex_basis,
        has_explicit_width: !matches!(hint.width, Length::Shrink),
        has_explicit_height: !matches!(hint.height, Length::Shrink),
        ..Default::default()
    }
}

pub(super) fn resolve_iss_length(len: Option<IssLength>, container_axis: f32) -> Option<f32> {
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
        IssLength::CalcLinear(p, x) if container_axis.is_finite() => {
            Some(IssLength::eval_calc_linear(p, x, container_axis))
        }
        IssLength::Fraction(n, d) if container_axis.is_finite() && d > 0 => {
            Some(container_axis * (f32::from(n) / f32::from(d)))
        }
        IssLength::Ch(c) => Some(c * 8.0),
        _ => None,
    }
}

pub(super) fn compute_distribution(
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
pub(super) enum DistributionMode {
    Start,
    End,
    Center,
    Between,
    Around,
    Evenly,
}

pub(super) fn justify_to_distribution(j: JustifyContent) -> DistributionMode {
    match j {
        JustifyContent::Normal | JustifyContent::Start | JustifyContent::Stretch => {
            DistributionMode::Start
        }
        JustifyContent::End | JustifyContent::EndSafe => DistributionMode::End,
        JustifyContent::Center | JustifyContent::CenterSafe => DistributionMode::Center,
        JustifyContent::Between => DistributionMode::Between,
        JustifyContent::Around => DistributionMode::Around,
        JustifyContent::Evenly => DistributionMode::Evenly,
    }
}

pub(super) fn align_content_to_distribution(a: AlignContent) -> DistributionMode {
    match a {
        AlignContent::Normal
        | AlignContent::Start
        | AlignContent::Stretch
        | AlignContent::Baseline => DistributionMode::Start,
        AlignContent::End | AlignContent::EndSafe => DistributionMode::End,
        AlignContent::Center | AlignContent::CenterSafe => DistributionMode::Center,
        AlignContent::Between => DistributionMode::Between,
        AlignContent::Around => DistributionMode::Around,
        AlignContent::Evenly => DistributionMode::Evenly,
    }
}

pub(super) fn effective_align_items(container: AlignItems, item_self: Option<AlignSelf>) -> AlignItems {
    match item_self {
        None | Some(AlignSelf::Auto) => container,
        Some(AlignSelf::Start) => AlignItems::Start,
        Some(AlignSelf::End) => AlignItems::End,
        Some(AlignSelf::EndSafe) => AlignItems::EndSafe,
        Some(AlignSelf::Center) => AlignItems::Center,
        Some(AlignSelf::CenterSafe) => AlignItems::CenterSafe,
        Some(AlignSelf::Stretch) => AlignItems::Stretch,
        Some(AlignSelf::Baseline) => AlignItems::Baseline,
    }
}

pub(super) fn effective_justify_items(container: JustifyItems, item_self: Option<JustifySelf>) -> JustifyItems {
    match item_self {
        None | Some(JustifySelf::Auto) => container,
        Some(JustifySelf::Start) => JustifyItems::Start,
        Some(JustifySelf::End) => JustifyItems::End,
        Some(JustifySelf::EndSafe) => JustifyItems::EndSafe,
        Some(JustifySelf::Center) => JustifyItems::Center,
        Some(JustifySelf::CenterSafe) => JustifyItems::CenterSafe,
        Some(JustifySelf::Stretch) => JustifyItems::Stretch,
    }
}

/// Accumulates top `y` offsets down the first-child chain of a laid-out `layout::Node` so
/// baseline alignment adds outer borders/padding above the first nested text leaf.
pub(super) fn first_leaf_y_offset(node: &iced::advanced::layout::Node) -> f32 {
    let mut y = 0.0_f32;
    let mut cur = node;
    while let Some(first) = cur.children().first() {
        y += first.bounds().y;
        cur = first;
    }
    y
}

/// Computes canonical W3C CSS 2.2 Appendix E painting order across direct children of
/// [`IssFlex`], [`IssGrid`], or [`crate::decorators::IssStack`].
///
/// Buckets:
/// - `0`: explicit negative `z-index` (`z < 0`), ascending `(z, seq)`
/// - `1`: non-positioned static items without explicit `z-index` (flow order)
/// - `2`: positioned items with `z-index: auto` or explicit `z == 0` (plus flex/grid items
///   with explicit `z == 0` per CSS Flexbox L1 Section 4.1 / Grid L1 Section 5.4)
/// - `3`: explicit positive `z-index` (`z > 0`), ascending `(z, seq)`
pub(crate) fn compute_appendix_e_paint_order(
    ordered_indices: &[usize],
    child_trees: &[Tree],
    is_flex_or_grid: bool,
) -> Vec<usize> {
    let mut keyed: Vec<(u8, i16, usize, usize)> = Vec::with_capacity(ordered_indices.len());
    for (seq, &idx) in ordered_indices.iter().enumerate() {
        let meta = child_trees.get(idx).and_then(read_iss_item_meta);
        let (bucket, z_key) = match meta {
            Some(m) => {
                let z_active = m.z_explicit && (m.has_position || is_flex_or_grid);
                if z_active && m.z_index < 0 {
                    (0u8, m.z_index)
                } else if z_active && m.z_index > 0 {
                    (3u8, m.z_index)
                } else if m.has_position || z_active {
                    (2u8, 0i16)
                } else {
                    (1u8, 0i16)
                }
            }
            None => (1u8, 0i16),
        };
        keyed.push((bucket, z_key, seq, idx));
    }
    keyed.sort_by_key(|&(bucket, z_key, seq, _)| (bucket, z_key, seq));
    keyed.into_iter().map(|(_, _, _, idx)| idx).collect()
}
