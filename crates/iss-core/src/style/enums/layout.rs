//! Layout, flexbox, and CSS grid leaf value enums.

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
    EndSafe = 6,
    CenterSafe = 7,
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
    EndSafe = 7,
    CenterSafe = 8,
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
    EndSafe = 10,
    CenterSafe = 11,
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
    EndSafe = 9,
    CenterSafe = 10,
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
    EndSafe = 6,
    CenterSafe = 7,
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
    EndSafe = 6,
    CenterSafe = 7,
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

/// Compact 12-byte representation of a [`GridTrack`] stored inside [`GridTemplate`].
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
    FlowRoot = 10,
    Table = 11,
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

/// CSS Shapes Level 1 `shape-outside` value (`none`, `circle(...)`, `ellipse(...)`, `margin-box`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ShapeOutside {
    #[default]
    None,
    /// Circular float wrap with radius in basis points of reference box min-dimension (`5000 = 50%`).
    Circle(u16),
    /// Elliptical float wrap inscribed in the reference box.
    Ellipse,
    /// Rectangular margin-box wrap.
    MarginBox,
}

impl ShapeOutside {
    /// Returns the circle radius fraction (`0.0..=1.0`, e.g. `0.5` for `circle(50%)`) when `Circle`.
    #[inline]
    pub fn circle_fraction(self) -> Option<f32> {
        match self {
            Self::Circle(bp) => Some((f32::from(bp) / 10000.0).clamp(0.0, 1.0)),
            _ => None,
        }
    }
}

/// CSS Writing Modes Level 4 `writing-mode` value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum WritingMode {
    #[default]
    HorizontalTb = 0,
    VerticalRl = 1,
    VerticalLr = 2,
    SidewaysRl = 3,
    SidewaysLr = 4,
}

impl WritingMode {
    /// Returns `true` when inline progression runs vertically (`vertical-*` or `sideways-*`).
    #[inline]
    pub const fn is_vertical(self) -> bool {
        !matches!(self, Self::HorizontalTb)
    }
}

/// CSS Writing Modes Level 4 `text-orientation` value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum TextOrientation {
    #[default]
    Mixed = 0,
    Upright = 1,
    Sideways = 2,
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

/// Single-axis CSS `<position>` coordinate (`Percent(f32)` or `Px(f32)`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PosAxis {
    /// Percentage along the axis (`0.0` = start, `50.0` = center, `100.0` = end).
    Percent(f32),
    /// Signed pixel offset along the axis.
    Px(f32),
}

impl PosAxis {
    /// Converts a [`super::BgCoord`] into a [`PosAxis`].
    #[inline]
    pub const fn from_bg_coord(coord: super::BgCoord) -> Self {
        match coord {
            super::BgCoord::Percent(p) => Self::Percent(p),
            super::BgCoord::Px(px) => Self::Px(px),
        }
    }

    /// Resolves CSS `<position>` offset along an axis of length `container_len` with item length `item_len`.
    #[inline]
    pub const fn resolve(self, container_len: f32, item_len: f32) -> f32 {
        match self {
            Self::Percent(p) => (container_len - item_len) * (p / 100.0),
            Self::Px(px) => px,
        }
    }
}

/// Typed 2D CSS `<position>` value (`Percent(f32) | Px(f32)` per axis) used for
/// `object-position` (`object-center`, `object-top-left`, `object-[15%_85%]`, `[object-position:100%_100%]`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Position2D {
    pub x: PosAxis,
    pub y: PosAxis,
}

impl Position2D {
    pub const CENTER: Self = Self::percent(50.0, 50.0);
    pub const TOP: Self = Self::percent(50.0, 0.0);
    pub const BOTTOM: Self = Self::percent(50.0, 100.0);
    pub const LEFT: Self = Self::percent(0.0, 50.0);
    pub const RIGHT: Self = Self::percent(100.0, 50.0);
    pub const TOP_LEFT: Self = Self::percent(0.0, 0.0);
    pub const TOP_RIGHT: Self = Self::percent(100.0, 0.0);
    pub const BOTTOM_LEFT: Self = Self::percent(0.0, 100.0);
    pub const BOTTOM_RIGHT: Self = Self::percent(100.0, 100.0);

    #[inline]
    pub const fn new(x: PosAxis, y: PosAxis) -> Self {
        Self { x, y }
    }

    #[inline]
    pub const fn percent(x: f32, y: f32) -> Self {
        Self {
            x: PosAxis::Percent(x),
            y: PosAxis::Percent(y),
        }
    }

    #[inline]
    pub const fn from_bg_coords(x: super::BgCoord, y: super::BgCoord) -> Self {
        Self {
            x: PosAxis::from_bg_coord(x),
            y: PosAxis::from_bg_coord(y),
        }
    }

    /// Resolves `(offset_x, offset_y)` for placing an item of `(item_w, item_h)` inside
    /// `(container_w, container_h)` per CSS Images L3 `object-position`.
    #[inline]
    pub const fn resolve(
        self,
        container_w: f32,
        container_h: f32,
        item_w: f32,
        item_h: f32,
    ) -> (f32, f32) {
        (
            self.x.resolve(container_w, item_w),
            self.y.resolve(container_h, item_h),
        )
    }

    /// Returns normalized `(align_x, align_y)` factors for percentage-based positions.
    #[inline]
    pub const fn alignment(self) -> (f32, f32) {
        let ax = match self.x {
            PosAxis::Percent(p) => p / 100.0,
            PosAxis::Px(_) => 0.0,
        };
        let ay = match self.y {
            PosAxis::Percent(p) => p / 100.0,
            PosAxis::Px(_) => 0.0,
        };
        (ax, ay)
    }
}

/// CSS replaced-element object-position alignment (`object-center`, `object-top-left`, `object-[15%_85%]`).
pub type ObjectPosition = Position2D;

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
    /// Combined CSS `columns: <count> <width>` shorthand (e.g. `[columns:2_40px]`).
    CountAndWidth(u16, f32),
}

/// CSS `column-fill` balancing mode (`[column-fill:balance]` | `[column-fill:auto]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ColumnFill {
    Balance = 1,
    Auto = 2,
}

/// CSS `column-span` spanning mode (`[column-span:none]` | `[column-span:all]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum ColumnSpan {
    #[default]
    None = 1,
    All = 2,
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

