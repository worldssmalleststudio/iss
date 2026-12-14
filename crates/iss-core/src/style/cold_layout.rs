//! Layout, flexbox, CSS grid enums and out-of-line [`ColdGrid`] / [`ColdLayout`] slabs.

use crate::color::IssColor;
use super::{IssLength, OptF32};

/// Flex direction (`flex-row`, `flex-row-reverse`, `flex-col`, `flex-col-reverse`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum FlexDirection {
    Row = 1,
    RowReverse = 2,
    Col = 3,
    ColReverse = 4,
}

/// Flex line wrapping (`flex-nowrap`, `flex-wrap`, `flex-wrap-reverse`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum FlexWrap {
    Nowrap = 1,
    Wrap = 2,
    WrapReverse = 3,
}

/// Cross-axis alignment (`items-*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum AlignItems {
    Start = 1,
    End = 2,
    Center = 3,
    Baseline = 4,
    Stretch = 5,
}

/// Per-item cross-axis alignment (`self-*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum AlignSelf {
    Auto = 1,
    Start = 2,
    End = 3,
    Center = 4,
    Stretch = 5,
    Baseline = 6,
}

/// Multi-line / 2D cross-axis track distribution (`content-*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum AlignContent {
    Normal = 1,
    Center = 2,
    Start = 3,
    End = 4,
    Between = 5,
    Around = 6,
    Evenly = 7,
    Stretch = 8,
    Baseline = 9,
}

/// Main-axis / inline track justification (`justify-*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum JustifyContent {
    Normal = 1,
    Start = 2,
    End = 3,
    Center = 4,
    Between = 5,
    Around = 6,
    Evenly = 7,
    Stretch = 8,
}

/// Inline-axis item alignment inside grid cells (`justify-items-*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum JustifyItems {
    Start = 1,
    End = 2,
    Center = 3,
    Stretch = 4,
    Normal = 5,
}

/// Per-item inline-axis alignment inside a grid cell (`justify-self-*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum JustifySelf {
    Auto = 1,
    Start = 2,
    End = 3,
    Center = 4,
    Stretch = 5,
}

/// Maximum number of explicit custom tracks stored inline in a `Copy` [`GridTemplate`].
/// Note: `grid-cols-1..12` and `grid-rows-1..12` use [`GridTemplate::RepeatEqual`] and support all 12.
pub const MAX_GRID_TRACKS: usize = 6;

/// Bound used inside CSS `minmax(min, max)` grid track definitions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GridTrackBound {
    Auto,
    MinContent,
    MaxContent,
    Px(f32),
    Percent(f32),
    Fr(f32),
}

/// Single CSS Grid track sizing definition (`auto`, `min-content`, `max-content`, `<px>`, `<%>`, `<fr>`, `minmax(a, b)`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GridTrack {
    Auto,
    MinContent,
    MaxContent,
    Px(f32),
    Percent(f32),
    Fr(f32),
    MinMax(GridTrackBound, GridTrackBound),
}

/// Compact 12-byte representation of a [`GridTrack`] stored inside [`GridTemplate`] and [`super::StyleOp`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompactGridTrack {
    pub tag_a: u8,
    pub tag_b: u8,
    pub val_a: f32,
    pub val_b: f32,
}

impl CompactGridTrack {
    pub const AUTO: Self = Self {
        tag_a: 0,
        tag_b: 0,
        val_a: 0.0,
        val_b: 0.0,
    };

    const fn encode_bound(b: GridTrackBound) -> (u8, f32) {
        match b {
            GridTrackBound::Auto => (0, 0.0),
            GridTrackBound::MinContent => (1, 0.0),
            GridTrackBound::MaxContent => (2, 0.0),
            GridTrackBound::Px(v) => (3, v),
            GridTrackBound::Percent(p) => (4, p),
            GridTrackBound::Fr(f) => (5, f),
        }
    }

    const fn decode_bound(tag: u8, val: f32) -> GridTrackBound {
        match tag {
            1 => GridTrackBound::MinContent,
            2 => GridTrackBound::MaxContent,
            3 => GridTrackBound::Px(val),
            4 => GridTrackBound::Percent(val),
            5 => GridTrackBound::Fr(val),
            _ => GridTrackBound::Auto,
        }
    }

    pub const fn from_track(t: GridTrack) -> Self {
        match t {
            GridTrack::Auto => Self::AUTO,
            GridTrack::MinContent => Self {
                tag_a: 1,
                tag_b: 0,
                val_a: 0.0,
                val_b: 0.0,
            },
            GridTrack::MaxContent => Self {
                tag_a: 2,
                tag_b: 0,
                val_a: 0.0,
                val_b: 0.0,
            },
            GridTrack::Px(v) => Self {
                tag_a: 3,
                tag_b: 0,
                val_a: v,
                val_b: 0.0,
            },
            GridTrack::Percent(p) => Self {
                tag_a: 4,
                tag_b: 0,
                val_a: p,
                val_b: 0.0,
            },
            GridTrack::Fr(f) => Self {
                tag_a: 5,
                tag_b: 0,
                val_a: f,
                val_b: 0.0,
            },
            GridTrack::MinMax(a, b) => {
                let (ta, va) = Self::encode_bound(a);
                let (tb, vb) = Self::encode_bound(b);
                Self {
                    tag_a: 6 + ta,
                    tag_b: tb,
                    val_a: va,
                    val_b: vb,
                }
            }
        }
    }

    pub const fn to_track(self) -> GridTrack {
        match self.tag_a {
            0 => GridTrack::Auto,
            1 => GridTrack::MinContent,
            2 => GridTrack::MaxContent,
            3 => GridTrack::Px(self.val_a),
            4 => GridTrack::Percent(self.val_a),
            5 => GridTrack::Fr(self.val_a),
            t => GridTrack::MinMax(
                Self::decode_bound(t - 6, self.val_a),
                Self::decode_bound(self.tag_b, self.val_b),
            ),
        }
    }
}

/// CSS `grid-template-columns` / `grid-template-rows` value (`Copy` & `const`-constructible).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GridTemplate {
    /// `grid-cols-none` / `grid-rows-none`.
    None,
    /// `grid-cols-subgrid` / `grid-rows-subgrid`.
    ///
    /// Parsed and emitted for CSS serialization (`to_inline_css`); Iced's isolated widget
    /// layout tree does not share ancestor track lists across nested widgets, so `IssGrid`
    /// falls back to implicit auto tracks at runtime.
    Subgrid,
    /// `grid-cols-1..12` / `grid-rows-1..12` (`repeat(N, minmax(0, 1fr))`).
    RepeatEqual(u8),
    /// Explicit track list from `grid-cols-[...]` / `grid-rows-[...]` (up to [`MAX_GRID_TRACKS`] tracks).
    Tracks {
        tracks: [CompactGridTrack; MAX_GRID_TRACKS],
        len: u8,
    },
}

impl GridTemplate {
    /// Constructs a `GridTemplate::Tracks` from a slice of up to [`MAX_GRID_TRACKS`] tracks.
    pub const fn from_tracks(slice: &[GridTrack]) -> Self {
        let mut tracks = [CompactGridTrack::AUTO; MAX_GRID_TRACKS];
        let len = if slice.len() > MAX_GRID_TRACKS {
            MAX_GRID_TRACKS
        } else {
            slice.len()
        };
        let mut i = 0;
        while i < len {
            tracks[i] = CompactGridTrack::from_track(slice[i]);
            i += 1;
        }
        Self::Tracks {
            tracks,
            len: len as u8,
        }
    }

    /// Pushes a single track onto a `Tracks` template (initializing `Tracks` if needed).
    pub fn push_track(&mut self, track: CompactGridTrack) {
        match self {
            Self::Tracks { tracks, len } => {
                if (*len as usize) < MAX_GRID_TRACKS {
                    tracks[*len as usize] = track;
                    *len += 1;
                }
            }
            _ => {
                let mut tracks = [CompactGridTrack::AUTO; MAX_GRID_TRACKS];
                tracks[0] = track;
                *self = Self::Tracks { tracks, len: 1 };
            }
        }
    }

    /// Returns the number of explicit tracks defined by this template.
    #[inline]
    pub const fn track_count(self) -> usize {
        match self {
            Self::None | Self::Subgrid => 0,
            Self::RepeatEqual(n) => n as usize,
            Self::Tracks { len, .. } => len as usize,
        }
    }

    /// Returns the track definition at 0-based index `idx`, if within the explicit template.
    #[inline]
    pub const fn track_at(self, idx: usize) -> Option<GridTrack> {
        match self {
            Self::None | Self::Subgrid => None,
            Self::RepeatEqual(n) => {
                if idx < n as usize {
                    Some(GridTrack::MinMax(
                        GridTrackBound::Px(0.0),
                        GridTrackBound::Fr(1.0),
                    ))
                } else {
                    None
                }
            }
            Self::Tracks { tracks, len } => {
                if idx < len as usize {
                    Some(tracks[idx].to_track())
                } else {
                    None
                }
            }
        }
    }
}

/// Grid line placement value for `grid-column-start/end` and `grid-row-start/end`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridLine {
    Auto,
    /// 1-based grid line (positive from start, negative from end like `-1`).
    Line(i16),
    /// `span N` (positive track span).
    Span(u16),
}

/// CSS `grid-auto-flow` placement algorithm mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridAutoFlow {
    Row,
    Col,
    Dense,
    RowDense,
    ColDense,
}

/// Overflow behavior (`overflow-visible`, `overflow-hidden`, `overflow-clip`, `overflow-auto`, `overflow-scroll`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Overflow {
    Visible = 1,
    Hidden = 2,
    Clip = 3,
    Auto = 4,
    Scroll = 5,
}

/// Overscroll behavior (`overscroll-auto`, `overscroll-contain`, `overscroll-none`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum OverscrollBehavior {
    Auto = 1,
    Contain = 2,
    None = 3,
}

/// CSS box-sizing model (`box-border`, `box-content`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BoxSizing {
    Border = 1,
    Content = 2,
}

/// CSS display mode (`block`, `inline-block`, `inline`, `flex`, `inline-flex`, `grid`, `inline-grid`, `contents`, `hidden`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Display {
    Block = 1,
    InlineBlock = 2,
    Inline = 3,
    Flex = 4,
    InlineFlex = 5,
    Grid = 6,
    InlineGrid = 7,
    Contents = 8,
    None = 9,
}

/// CSS visibility mode (`visible`, `invisible`, `collapse`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Visibility {
    Visible = 1,
    Hidden = 2,
    Collapse = 3,
}

/// CSS float placement (`float-right`, `float-left`, `float-start`, `float-end`, `float-none`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Float {
    None = 1,
    Left = 2,
    Right = 3,
    Start = 4,
    End = 5,
}

/// CSS clear behavior (`clear-left`, `clear-right`, `clear-both`, `clear-start`, `clear-end`, `clear-none`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Clear {
    None = 1,
    Left = 2,
    Right = 3,
    Both = 4,
    Start = 5,
    End = 6,
}

/// CSS stacking-context isolation (`isolate`, `isolation-auto`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Isolation {
    Auto = 1,
    Isolate = 2,
}

/// CSS replaced-element object-fit mode (`object-contain`, `object-cover`, `object-fill`, `object-none`, `object-scale-down`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ObjectFit {
    Contain = 1,
    Cover = 2,
    Fill = 3,
    None = 4,
    ScaleDown = 5,
}

/// CSS replaced-element object-position alignment (`object-center`, `object-top-left`, etc.).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ObjectPosition {
    Center = 1,
    Top = 2,
    Bottom = 3,
    Left = 4,
    Right = 5,
    TopLeft = 6,
    TopRight = 7,
    BottomLeft = 8,
    BottomRight = 9,
}

impl ObjectPosition {
    /// Returns normalized `(align_x, align_y)` factors in `{0.0, 0.5, 1.0}`.
    #[inline]
    pub const fn alignment(self) -> (f32, f32) {
        match self {
            Self::TopLeft => (0.0, 0.0),
            Self::Top => (0.5, 0.0),
            Self::TopRight => (1.0, 0.0),
            Self::Left => (0.0, 0.5),
            Self::Center => (0.5, 0.5),
            Self::Right => (1.0, 0.5),
            Self::BottomLeft => (0.0, 1.0),
            Self::Bottom => (0.5, 1.0),
            Self::BottomRight => (1.0, 1.0),
        }
    }
}

/// CSS positioning mode (`static`, `relative`, `absolute`, `fixed`, `sticky`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Position {
    Static = 1,
    Relative = 2,
    Absolute = 3,
    Fixed = 4,
    Sticky = 5,
}

/// CSS positioning inset/offset value (`top-4`, `-top-1/2`, `inset-auto`, `left-[6px]`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum IssOffset {
    /// Fixed signed pixel offset (`top-4` -> `16.0`, `-top-1.5` -> `-6.0`).
    Px(f32),
    /// Signed fractional percentage offset (`top-1/2` -> `(1, 2)`, `-top-1/2` -> `(-1, 2)`).
    Fraction(i16, u16),
    /// `top-auto` / `inset-auto`.
    Auto,
}

impl IssOffset {
    /// Resolves this offset against a containing box axis length in pixels.
    #[inline]
    pub fn resolve(self, axis_len: f32) -> Option<f32> {
        match self {
            Self::Px(px) => Some(px),
            Self::Fraction(n, d) if d > 0 && axis_len.is_finite() => {
                Some(axis_len * (f32::from(n) / f32::from(d)))
            }
            Self::Fraction(_, _) | Self::Auto => None,
        }
    }

    /// Returns whether this offset is a definite non-`auto` anchor.
    #[inline]
    pub const fn is_definite(self) -> bool {
        !matches!(self, Self::Auto)
    }
}

/// CSS z-index stacking order (`z-auto`, `z-0`..`z-50`, `-z-10`, `z-[99]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZIndex {
    Auto,
    Value(i16),
}

/// Aspect ratio constraint (`aspect-square`, `aspect-video`, `aspect-auto`, `aspect-<w>/<h>`, `aspect-[<value>]`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AspectRatio {
    /// `aspect-auto` (`aspect-ratio: auto`).
    Auto,
    /// Fixed width-to-height ratio `w / h` (both positive finite values).
    Ratio(f32, f32),
}

impl AspectRatio {
    /// Returns `Some(w / h)` for explicit ratios, or `None` for `Auto`.
    #[inline]
    pub fn ratio(self) -> Option<f32> {
        match self {
            Self::Auto => None,
            Self::Ratio(w, h) if w > 0.0 && h > 0.0 => Some(w / h),
            Self::Ratio(_, _) => None,
        }
    }
}

/// CSS Multi-column layout specification (`columns-<N>`, `columns-3xs`..`columns-7xl`, `columns-auto`, `columns-[<value>]`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Columns {
    /// `columns-auto` (`columns: auto`).
    Auto,
    /// Fixed column count (`columns-1`..`columns-12`, `columns-[N]`).
    Count(u16),
    /// Ideal column width in pixels (`columns-3xs`..`columns-7xl`, `columns-[140px]`).
    Width(f32),
}

/// Column/page break behavior before or after an element (`break-before-*`, `break-after-*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakEdge {
    Auto,
    Avoid,
    All,
    AvoidPage,
    Page,
    Left,
    Right,
    Column,
}

/// Column/page break behavior inside an element (`break-inside-*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakInside {
    Auto,
    Avoid,
    AvoidPage,
    AvoidColumn,
}

/// Box fragment decoration across line/column breaks (`box-decoration-clone`, `box-decoration-slice`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BoxDecorationBreak {
    Clone = 1,
    Slice = 2,
}


/// Out-of-line cold CSS Grid storage (`<= 208 bytes`, 0 bytes on non-grid widgets).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColdGrid {
    pub grid_template_columns: Option<GridTemplate>,
    pub grid_template_rows: Option<GridTemplate>,
    pub grid_auto_columns_raw: CompactGridTrack,
    pub grid_auto_rows_raw: CompactGridTrack,
    pub grid_col_start: Option<GridLine>,
    pub grid_col_end: Option<GridLine>,
    pub grid_row_start: Option<GridLine>,
    pub grid_row_end: Option<GridLine>,
    pub grid_auto_flow: Option<GridAutoFlow>,
    /// Presence bits: bit 0 = `has_auto_cols`, bit 1 = `has_auto_rows`.
    pub flags: u8,
}

impl Default for ColdGrid {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl ColdGrid {
    pub const HAS_AUTO_COLS: u8 = 1 << 0;
    pub const HAS_AUTO_ROWS: u8 = 1 << 1;

    pub const EMPTY: Self = Self {
        grid_template_columns: None,
        grid_template_rows: None,
        grid_auto_columns_raw: CompactGridTrack::AUTO,
        grid_auto_rows_raw: CompactGridTrack::AUTO,
        grid_col_start: None,
        grid_col_end: None,
        grid_row_start: None,
        grid_row_end: None,
        grid_auto_flow: None,
        flags: 0,
    };

    #[inline]
    pub const fn grid_auto_columns(&self) -> Option<GridTrack> {
        if (self.flags & Self::HAS_AUTO_COLS) != 0 {
            Some(self.grid_auto_columns_raw.to_track())
        } else {
            None
        }
    }

    #[inline]
    pub const fn set_grid_auto_columns(&mut self, tr: Option<CompactGridTrack>) {
        match tr {
            Some(c) => {
                self.grid_auto_columns_raw = c;
                self.flags |= Self::HAS_AUTO_COLS;
            }
            None => {
                self.grid_auto_columns_raw = CompactGridTrack::AUTO;
                self.flags &= !Self::HAS_AUTO_COLS;
            }
        }
    }

    #[inline]
    pub const fn grid_auto_rows(&self) -> Option<GridTrack> {
        if (self.flags & Self::HAS_AUTO_ROWS) != 0 {
            Some(self.grid_auto_rows_raw.to_track())
        } else {
            None
        }
    }

    #[inline]
    pub const fn set_grid_auto_rows(&mut self, tr: Option<CompactGridTrack>) {
        match tr {
            Some(c) => {
                self.grid_auto_rows_raw = c;
                self.flags |= Self::HAS_AUTO_ROWS;
            }
            None => {
                self.grid_auto_rows_raw = CompactGridTrack::AUTO;
                self.flags &= !Self::HAS_AUTO_ROWS;
            }
        }
    }

    pub const fn is_empty(&self) -> bool {
        self.grid_template_columns.is_none()
            && self.grid_template_rows.is_none()
            && self.grid_col_start.is_none()
            && self.grid_col_end.is_none()
            && self.grid_row_start.is_none()
            && self.grid_row_end.is_none()
            && self.grid_auto_flow.is_none()
            && self.flags == 0
    }

    pub(crate) fn overlay_from(&mut self, src: &Self) {
        if *self == Self::EMPTY {
            *self = *src;
            return;
        }
        if src.grid_template_columns.is_some() {
            self.grid_template_columns = src.grid_template_columns;
        }
        if src.grid_template_rows.is_some() {
            self.grid_template_rows = src.grid_template_rows;
        }
        if (src.flags & Self::HAS_AUTO_COLS) != 0 {
            self.set_grid_auto_columns(Some(src.grid_auto_columns_raw));
        }
        if (src.flags & Self::HAS_AUTO_ROWS) != 0 {
            self.set_grid_auto_rows(Some(src.grid_auto_rows_raw));
        }
        if src.grid_col_start.is_some() {
            self.grid_col_start = src.grid_col_start;
        }
        if src.grid_col_end.is_some() {
            self.grid_col_end = src.grid_col_end;
        }
        if src.grid_row_start.is_some() {
            self.grid_row_start = src.grid_row_start;
        }
        if src.grid_row_end.is_some() {
            self.grid_row_end = src.grid_row_end;
        }
        if src.grid_auto_flow.is_some() {
            self.grid_auto_flow = src.grid_auto_flow;
        }
    }
}

/// Out-of-line cold layout & decoration storage (`<= 256 bytes`, 0 bytes on simple or typography-only widgets).
/// CSS Grid templates and placements live separately in [`ColdGrid`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColdLayout {
    pub min_width: Option<IssLength>,
    pub max_width: Option<IssLength>,
    pub min_height: Option<IssLength>,
    pub max_height: Option<IssLength>,
    pub flex_basis: Option<IssLength>,
    pub pos_top: Option<IssOffset>,
    pub pos_right: Option<IssOffset>,
    pub pos_bottom: Option<IssOffset>,
    pub pos_left: Option<IssOffset>,
    pub space_x: OptF32,
    pub space_y: OptF32,
    pub flex_grow: OptF32,
    pub flex_shrink: OptF32,
    pub ring_width: OptF32,
    pub divide_x: OptF32,
    pub divide_y: OptF32,
    pub aspect_ratio: Option<AspectRatio>,
    pub columns: Option<Columns>,
    /// Bitpacked layout enums and presence flags (41/64 bits used):
    /// - bits `0..4`:   `break_before` (`BreakEdge` `1..=8`, `0 = None`)
    /// - bits `4..8`:   `break_after` (`BreakEdge` `1..=8`, `0 = None`)
    /// - bits `8..11`:  `break_inside` (`BreakInside` `1..=4`, `0 = None`)
    /// - bits `11..13`: `box_decoration_break` (`1..=2`, `0 = None`)
    /// - bits `13..15`: `box_sizing` (`1..=2`, `0 = None`)
    /// - bits `15..17`: `visibility` (`1..=3`, `0 = None`)
    /// - bits `17..19`: `isolation` (`1..=2`, `0 = None`)
    /// - bits `19..21`: `overscroll_x` (`1..=3`, `0 = None`)
    /// - bits `21..23`: `overscroll_y` (`1..=3`, `0 = None`)
    /// - bits `23..26`: `float` (`1..=5`, `0 = None`)
    /// - bits `26..29`: `clear` (`1..=6`, `0 = None`)
    /// - bits `29..32`: `object_fit` (`1..=5`, `0 = None`)
    /// - bits `32..36`: `object_position` (`1..=9`, `0 = None`)
    /// - bit `36`: `space_x_reverse`
    /// - bit `37`: `space_y_reverse`
    /// - bit `38`: `has_ring_color`
    /// - bit `39`: `has_divide_color`
    /// - bit `40`: `has_order`
    pub flags: u64,
    pub ring_color_raw: IssColor,
    pub divide_color_raw: IssColor,
    pub z_index: Option<ZIndex>,
    pub order_raw: i16,
}

impl Default for ColdLayout {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl ColdLayout {
    const BREAK_BEFORE_SHIFT: u32 = 0;
    const BREAK_AFTER_SHIFT: u32 = 4;
    const BREAK_INSIDE_SHIFT: u32 = 8;
    const BOX_DEC_SHIFT: u32 = 11;
    const BOX_SIZING_SHIFT: u32 = 13;
    const VISIBILITY_SHIFT: u32 = 15;
    const ISOLATION_SHIFT: u32 = 17;
    const OVERSCROLL_X_SHIFT: u32 = 19;
    const OVERSCROLL_Y_SHIFT: u32 = 21;
    const FLOAT_SHIFT: u32 = 23;
    const CLEAR_SHIFT: u32 = 26;
    const OBJECT_FIT_SHIFT: u32 = 29;
    const OBJECT_POS_SHIFT: u32 = 32;
    const SPACE_X_REV_BIT: u64 = 1u64 << 36;
    const SPACE_Y_REV_BIT: u64 = 1u64 << 37;
    const HAS_RING_COLOR_BIT: u64 = 1u64 << 38;
    const HAS_DIVIDE_COLOR_BIT: u64 = 1u64 << 39;
    const HAS_ORDER_BIT: u64 = 1u64 << 40;

    pub const EMPTY: Self = Self {
        min_width: None,
        max_width: None,
        min_height: None,
        max_height: None,
        flex_basis: None,
        pos_top: None,
        pos_right: None,
        pos_bottom: None,
        pos_left: None,
        space_x: OptF32::NONE,
        space_y: OptF32::NONE,
        flex_grow: OptF32::NONE,
        flex_shrink: OptF32::NONE,
        ring_width: OptF32::NONE,
        divide_x: OptF32::NONE,
        divide_y: OptF32::NONE,
        aspect_ratio: None,
        columns: None,
        flags: 0,
        ring_color_raw: IssColor::TRANSPARENT,
        divide_color_raw: IssColor::TRANSPARENT,
        z_index: None,
        order_raw: 0,
    };

    #[inline]
    const fn encode_break_edge(v: Option<BreakEdge>) -> u64 {
        match v {
            None => 0,
            Some(BreakEdge::Auto) => 1,
            Some(BreakEdge::Avoid) => 2,
            Some(BreakEdge::All) => 3,
            Some(BreakEdge::AvoidPage) => 4,
            Some(BreakEdge::Page) => 5,
            Some(BreakEdge::Left) => 6,
            Some(BreakEdge::Right) => 7,
            Some(BreakEdge::Column) => 8,
        }
    }

    #[inline]
    const fn decode_break_edge(code: u64) -> Option<BreakEdge> {
        match code {
            1 => Some(BreakEdge::Auto),
            2 => Some(BreakEdge::Avoid),
            3 => Some(BreakEdge::All),
            4 => Some(BreakEdge::AvoidPage),
            5 => Some(BreakEdge::Page),
            6 => Some(BreakEdge::Left),
            7 => Some(BreakEdge::Right),
            8 => Some(BreakEdge::Column),
            _ => None,
        }
    }

    #[inline]
    pub const fn break_before(&self) -> Option<BreakEdge> {
        Self::decode_break_edge((self.flags >> Self::BREAK_BEFORE_SHIFT) & 0xF)
    }

    #[inline]
    pub const fn set_break_before(&mut self, v: Option<BreakEdge>) {
        self.flags = (self.flags & !(0xFu64 << Self::BREAK_BEFORE_SHIFT))
            | (Self::encode_break_edge(v) << Self::BREAK_BEFORE_SHIFT);
    }

    #[inline]
    pub const fn break_after(&self) -> Option<BreakEdge> {
        Self::decode_break_edge((self.flags >> Self::BREAK_AFTER_SHIFT) & 0xF)
    }

    #[inline]
    pub const fn set_break_after(&mut self, v: Option<BreakEdge>) {
        self.flags = (self.flags & !(0xFu64 << Self::BREAK_AFTER_SHIFT))
            | (Self::encode_break_edge(v) << Self::BREAK_AFTER_SHIFT);
    }

    #[inline]
    pub const fn break_inside(&self) -> Option<BreakInside> {
        match (self.flags >> Self::BREAK_INSIDE_SHIFT) & 0x7 {
            1 => Some(BreakInside::Auto),
            2 => Some(BreakInside::Avoid),
            3 => Some(BreakInside::AvoidPage),
            4 => Some(BreakInside::AvoidColumn),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_break_inside(&mut self, v: Option<BreakInside>) {
        let code: u64 = match v {
            None => 0,
            Some(BreakInside::Auto) => 1,
            Some(BreakInside::Avoid) => 2,
            Some(BreakInside::AvoidPage) => 3,
            Some(BreakInside::AvoidColumn) => 4,
        };
        self.flags = (self.flags & !(0x7u64 << Self::BREAK_INSIDE_SHIFT))
            | (code << Self::BREAK_INSIDE_SHIFT);
    }

    #[inline]
    pub const fn box_decoration_break(&self) -> Option<BoxDecorationBreak> {
        match (self.flags >> Self::BOX_DEC_SHIFT) & 0x3 {
            1 => Some(BoxDecorationBreak::Clone),
            2 => Some(BoxDecorationBreak::Slice),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_box_decoration_break(&mut self, v: Option<BoxDecorationBreak>) {
        let code: u64 = match v {
            None => 0,
            Some(b) => b as u64,
        };
        self.flags = (self.flags & !(0x3u64 << Self::BOX_DEC_SHIFT)) | (code << Self::BOX_DEC_SHIFT);
    }

    #[inline]
    pub const fn box_sizing(&self) -> Option<BoxSizing> {
        match (self.flags >> Self::BOX_SIZING_SHIFT) & 0x3 {
            1 => Some(BoxSizing::Border),
            2 => Some(BoxSizing::Content),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_box_sizing(&mut self, v: Option<BoxSizing>) {
        let code: u64 = match v {
            None => 0,
            Some(b) => b as u64,
        };
        self.flags =
            (self.flags & !(0x3u64 << Self::BOX_SIZING_SHIFT)) | (code << Self::BOX_SIZING_SHIFT);
    }

    #[inline]
    pub const fn visibility(&self) -> Option<Visibility> {
        match (self.flags >> Self::VISIBILITY_SHIFT) & 0x3 {
            1 => Some(Visibility::Visible),
            2 => Some(Visibility::Hidden),
            3 => Some(Visibility::Collapse),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_visibility(&mut self, v: Option<Visibility>) {
        let code: u64 = match v {
            None => 0,
            Some(vis) => vis as u64,
        };
        self.flags =
            (self.flags & !(0x3u64 << Self::VISIBILITY_SHIFT)) | (code << Self::VISIBILITY_SHIFT);
    }

    #[inline]
    pub const fn isolation(&self) -> Option<Isolation> {
        match (self.flags >> Self::ISOLATION_SHIFT) & 0x3 {
            1 => Some(Isolation::Auto),
            2 => Some(Isolation::Isolate),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_isolation(&mut self, v: Option<Isolation>) {
        let code: u64 = match v {
            None => 0,
            Some(iso) => iso as u64,
        };
        self.flags =
            (self.flags & !(0x3u64 << Self::ISOLATION_SHIFT)) | (code << Self::ISOLATION_SHIFT);
    }

    #[inline]
    const fn decode_overscroll(code: u64) -> Option<OverscrollBehavior> {
        match code {
            1 => Some(OverscrollBehavior::Auto),
            2 => Some(OverscrollBehavior::Contain),
            3 => Some(OverscrollBehavior::None),
            _ => None,
        }
    }

    #[inline]
    pub const fn overscroll_x(&self) -> Option<OverscrollBehavior> {
        Self::decode_overscroll((self.flags >> Self::OVERSCROLL_X_SHIFT) & 0x3)
    }

    #[inline]
    pub const fn set_overscroll_x(&mut self, v: Option<OverscrollBehavior>) {
        let code: u64 = match v {
            None => 0,
            Some(o) => o as u64,
        };
        self.flags = (self.flags & !(0x3u64 << Self::OVERSCROLL_X_SHIFT))
            | (code << Self::OVERSCROLL_X_SHIFT);
    }

    #[inline]
    pub const fn overscroll_y(&self) -> Option<OverscrollBehavior> {
        Self::decode_overscroll((self.flags >> Self::OVERSCROLL_Y_SHIFT) & 0x3)
    }

    #[inline]
    pub const fn set_overscroll_y(&mut self, v: Option<OverscrollBehavior>) {
        let code: u64 = match v {
            None => 0,
            Some(o) => o as u64,
        };
        self.flags = (self.flags & !(0x3u64 << Self::OVERSCROLL_Y_SHIFT))
            | (code << Self::OVERSCROLL_Y_SHIFT);
    }

    #[inline]
    pub const fn float(&self) -> Option<Float> {
        match (self.flags >> Self::FLOAT_SHIFT) & 0x7 {
            1 => Some(Float::None),
            2 => Some(Float::Left),
            3 => Some(Float::Right),
            4 => Some(Float::Start),
            5 => Some(Float::End),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_float(&mut self, v: Option<Float>) {
        let code: u64 = match v {
            None => 0,
            Some(fl) => fl as u64,
        };
        self.flags = (self.flags & !(0x7u64 << Self::FLOAT_SHIFT)) | (code << Self::FLOAT_SHIFT);
    }

    #[inline]
    pub const fn clear(&self) -> Option<Clear> {
        match (self.flags >> Self::CLEAR_SHIFT) & 0x7 {
            1 => Some(Clear::None),
            2 => Some(Clear::Left),
            3 => Some(Clear::Right),
            4 => Some(Clear::Both),
            5 => Some(Clear::Start),
            6 => Some(Clear::End),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_clear(&mut self, v: Option<Clear>) {
        let code: u64 = match v {
            None => 0,
            Some(cl) => cl as u64,
        };
        self.flags = (self.flags & !(0x7u64 << Self::CLEAR_SHIFT)) | (code << Self::CLEAR_SHIFT);
    }

    #[inline]
    pub const fn object_fit(&self) -> Option<ObjectFit> {
        match (self.flags >> Self::OBJECT_FIT_SHIFT) & 0x7 {
            1 => Some(ObjectFit::Contain),
            2 => Some(ObjectFit::Cover),
            3 => Some(ObjectFit::Fill),
            4 => Some(ObjectFit::None),
            5 => Some(ObjectFit::ScaleDown),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_object_fit(&mut self, v: Option<ObjectFit>) {
        let code: u64 = match v {
            None => 0,
            Some(of) => of as u64,
        };
        self.flags =
            (self.flags & !(0x7u64 << Self::OBJECT_FIT_SHIFT)) | (code << Self::OBJECT_FIT_SHIFT);
    }

    #[inline]
    pub const fn object_position(&self) -> Option<ObjectPosition> {
        match (self.flags >> Self::OBJECT_POS_SHIFT) & 0xF {
            1 => Some(ObjectPosition::Center),
            2 => Some(ObjectPosition::Top),
            3 => Some(ObjectPosition::Bottom),
            4 => Some(ObjectPosition::Left),
            5 => Some(ObjectPosition::Right),
            6 => Some(ObjectPosition::TopLeft),
            7 => Some(ObjectPosition::TopRight),
            8 => Some(ObjectPosition::BottomLeft),
            9 => Some(ObjectPosition::BottomRight),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_object_position(&mut self, v: Option<ObjectPosition>) {
        let code: u64 = match v {
            None => 0,
            Some(op) => op as u64,
        };
        self.flags =
            (self.flags & !(0xFu64 << Self::OBJECT_POS_SHIFT)) | (code << Self::OBJECT_POS_SHIFT);
    }

    #[inline]
    pub const fn space_x_reverse(&self) -> bool {
        (self.flags & Self::SPACE_X_REV_BIT) != 0
    }

    #[inline]
    pub const fn set_space_x_reverse(&mut self, v: bool) {
        if v {
            self.flags |= Self::SPACE_X_REV_BIT;
        } else {
            self.flags &= !Self::SPACE_X_REV_BIT;
        }
    }

    #[inline]
    pub const fn space_y_reverse(&self) -> bool {
        (self.flags & Self::SPACE_Y_REV_BIT) != 0
    }

    #[inline]
    pub const fn set_space_y_reverse(&mut self, v: bool) {
        if v {
            self.flags |= Self::SPACE_Y_REV_BIT;
        } else {
            self.flags &= !Self::SPACE_Y_REV_BIT;
        }
    }

    #[inline]
    pub const fn ring_color(&self) -> Option<IssColor> {
        if (self.flags & Self::HAS_RING_COLOR_BIT) != 0 {
            Some(self.ring_color_raw)
        } else {
            None
        }
    }

    #[inline]
    pub const fn set_ring_color(&mut self, c: Option<IssColor>) {
        match c {
            Some(col) => {
                self.ring_color_raw = col;
                self.flags |= Self::HAS_RING_COLOR_BIT;
            }
            None => {
                self.ring_color_raw = IssColor::TRANSPARENT;
                self.flags &= !Self::HAS_RING_COLOR_BIT;
            }
        }
    }

    #[inline]
    pub const fn divide_color(&self) -> Option<IssColor> {
        if (self.flags & Self::HAS_DIVIDE_COLOR_BIT) != 0 {
            Some(self.divide_color_raw)
        } else {
            None
        }
    }

    #[inline]
    pub const fn set_divide_color(&mut self, c: Option<IssColor>) {
        match c {
            Some(col) => {
                self.divide_color_raw = col;
                self.flags |= Self::HAS_DIVIDE_COLOR_BIT;
            }
            None => {
                self.divide_color_raw = IssColor::TRANSPARENT;
                self.flags &= !Self::HAS_DIVIDE_COLOR_BIT;
            }
        }
    }

    #[inline]
    pub const fn order(&self) -> Option<i32> {
        if (self.flags & Self::HAS_ORDER_BIT) != 0 {
            Some(self.order_raw as i32)
        } else {
            None
        }
    }

    #[inline]
    pub const fn set_order(&mut self, o: Option<i32>) {
        match o {
            Some(v) => {
                self.order_raw = if v > i16::MAX as i32 {
                    i16::MAX
                } else if v < i16::MIN as i32 {
                    i16::MIN
                } else {
                    v as i16
                };
                self.flags |= Self::HAS_ORDER_BIT;
            }
            None => {
                self.order_raw = 0;
                self.flags &= !Self::HAS_ORDER_BIT;
            }
        }
    }

    pub const fn is_empty(&self) -> bool {
        self.min_width.is_none()
            && self.max_width.is_none()
            && self.min_height.is_none()
            && self.max_height.is_none()
            && self.flex_basis.is_none()
            && self.pos_top.is_none()
            && self.pos_right.is_none()
            && self.pos_bottom.is_none()
            && self.pos_left.is_none()
            && self.space_x.is_none()
            && self.space_y.is_none()
            && self.flex_grow.is_none()
            && self.flex_shrink.is_none()
            && self.ring_width.is_none()
            && self.divide_x.is_none()
            && self.divide_y.is_none()
            && self.aspect_ratio.is_none()
            && self.columns.is_none()
            && self.flags == 0
            && self.z_index.is_none()
    }
}
