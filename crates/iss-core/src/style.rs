//! Compact single-schema style IR for ISS:
//! - 4-byte NaN-sentinel [`OptF32`]
//! - 12-byte bitpacked [`StyleFlags`] + 4-byte [`FeatureFlags`]
//! - Stylo-style [`HotStyle`] (`<= 128 B`) / out-of-line [`ColdLayout`] split
//! - Single-schema [`StyleOp`] (`<= 16 B`) + sparse [`VariantEntry`] storage (no `StylePatch`)
//! - 8-byte `Copy` [`TwStyle`] handle backed by `.rodata` [`CompiledStyle`] and zero-copy [`StyleRef`]

use crate::color::IssColor;
use crate::palette;

/// Quiet NaN bit pattern reserved as the `None` sentinel for [`OptF32`].
const OPT_F32_NONE_BITS: u32 = 0x7FC0_0001;

/// Compact 4-byte optional `f32` using a reserved quiet NaN sentinel (`0x7FC0_0001`).
///
/// 100% safe `const fn` with zero `unsafe` code.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct OptF32(u32);

impl OptF32 {
    /// Empty (`None`) sentinel value.
    pub const NONE: Self = Self(OPT_F32_NONE_BITS);

    /// Wraps a finite `f32` value (normalizing `-0.0` to `+0.0`).
    #[inline]
    pub const fn some(v: f32) -> Self {
        let bits = v.to_bits();
        if bits == 0x8000_0000 {
            Self(0)
        } else if bits == OPT_F32_NONE_BITS {
            Self(0x7FC0_0000)
        } else {
            Self(bits)
        }
    }

    /// Converts an `Option<f32>` into an [`OptF32`].
    #[inline]
    pub const fn from_opt(v: Option<f32>) -> Self {
        match v {
            Some(x) => Self::some(x),
            None => Self::NONE,
        }
    }

    /// Constructs directly from raw IEEE-754 bits (used by `tw!()` `.rodata` emission).
    #[inline]
    pub const fn from_raw(bits: u32) -> Self {
        Self(bits)
    }

    /// Returns the underlying raw `u32` representation.
    #[inline]
    pub const fn to_raw(self) -> u32 {
        self.0
    }

    /// Returns `true` if a value is present.
    #[inline]
    pub const fn is_some(self) -> bool {
        self.0 != OPT_F32_NONE_BITS
    }

    /// Returns `true` if this slot is empty (`NONE`).
    #[inline]
    pub const fn is_none(self) -> bool {
        self.0 == OPT_F32_NONE_BITS
    }

    /// Extracts the contained `Option<f32>`.
    #[inline]
    pub const fn get(self) -> Option<f32> {
        if self.0 == OPT_F32_NONE_BITS {
            None
        } else {
            Some(f32::from_bits(self.0))
        }
    }

    /// Returns the contained value or `default` when empty.
    #[inline]
    pub const fn unwrap_or(self, default: f32) -> f32 {
        if self.0 == OPT_F32_NONE_BITS {
            default
        } else {
            f32::from_bits(self.0)
        }
    }
}

impl Default for OptF32 {
    #[inline]
    fn default() -> Self {
        Self::NONE
    }
}

impl core::fmt::Debug for OptF32 {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self.get() {
            Some(v) => write!(f, "Some({v:?})"),
            None => f.write_str("None"),
        }
    }
}

/// Sizing value for width/height/flex-basis utilities (`8 bytes`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum IssLength {
    /// Fixed pixel size (`w-32` -> `128.0`, `w-[180px]` -> `180.0`).
    Px(f32),
    /// `w-full` / `h-full` / `basis-full` (`100%`).
    Full,
    /// `w-auto` / `h-auto` / `basis-auto` (shrink-to-content / auto).
    Auto,
    /// Fractional size (`w-1/2`, `basis-1/3`, `basis-2/3`, `basis-3/4`).
    Fraction(u16, u16),
    /// Percentage size (`basis-[40%]` -> `40.0`, `flex-1` basis -> `0.0`).
    Percent(f32),
}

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

/// Compact 12-byte representation of a [`GridTrack`] stored inside [`GridTemplate`] and [`StyleOp`].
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

/// Font weight (`font-*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum FontWeight {
    Normal = 1,
    Medium = 2,
    Semibold = 3,
    Bold = 4,
}

/// Font family (`font-sans`, `font-mono`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum FontFamily {
    Sans = 1,
    Mono = 2,
}

/// Line-height value (`leading-*` or paired Tailwind v4 `text-*` default).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineHeight {
    /// Relative multiplier (`leading-none` -> `1.0`, `leading-normal` -> `1.5`).
    Relative(f32),
    /// Absolute pixel height (`text-sm` -> `20.0`, `leading-6` -> `24.0`, `leading-[20px]`).
    Absolute(f32),
}

/// Horizontal text alignment (`text-left`, `text-center`, `text-right`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TextAlign {
    Left = 1,
    Center = 2,
    Right = 3,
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

/// Tailwind CSS v4 responsive breakpoints (`sm`, `md`, `lg`, `xl`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Breakpoint {
    Base,
    Sm,
    Md,
    Lg,
    Xl,
}

impl Breakpoint {
    pub const SM_PX: f32 = 640.0;
    pub const MD_PX: f32 = 768.0;
    pub const LG_PX: f32 = 1024.0;
    pub const XL_PX: f32 = 1280.0;

    #[inline]
    pub fn from_width(viewport_width: f32) -> Self {
        if viewport_width >= Self::XL_PX {
            Self::Xl
        } else if viewport_width >= Self::LG_PX {
            Self::Lg
        } else if viewport_width >= Self::MD_PX {
            Self::Md
        } else if viewport_width >= Self::SM_PX {
            Self::Sm
        } else {
            Self::Base
        }
    }
}

/// Semantic Light/Dark theme token set for ISS desktop applications.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IssTheme {
    pub is_dark: bool,
    pub canvas: IssColor,
    pub surface: IssColor,
    pub surface_elevated: IssColor,
    pub surface_muted: IssColor,
    pub border: IssColor,
    pub border_subtle: IssColor,
    pub text_primary: IssColor,
    pub text_secondary: IssColor,
    pub text_muted: IssColor,
    pub accent: IssColor,
    pub accent_fg: IssColor,
}

impl IssTheme {
    pub const DARK: Self = Self {
        is_dark: true,
        canvas: palette::ZINC_950,
        surface: palette::ZINC_900,
        surface_elevated: palette::ZINC_800,
        surface_muted: IssColor::hex(0x141416),
        border: palette::ZINC_800,
        border_subtle: palette::ZINC_700,
        text_primary: palette::ZINC_100,
        text_secondary: palette::ZINC_300,
        text_muted: palette::ZINC_400,
        accent: IssColor::hex(0xF5E027),
        accent_fg: IssColor::hex(0x141416),
    };

    pub const LIGHT: Self = Self {
        is_dark: false,
        canvas: palette::ZINC_50,
        surface: palette::WHITE,
        surface_elevated: palette::ZINC_100,
        surface_muted: palette::ZINC_100,
        border: palette::ZINC_200,
        border_subtle: palette::ZINC_300,
        text_primary: palette::ZINC_900,
        text_secondary: palette::ZINC_700,
        text_muted: palette::ZINC_500,
        accent: IssColor::hex(0xF5E027),
        accent_fg: IssColor::hex(0x141416),
    };

    #[inline]
    pub const fn from_dark(is_dark: bool) -> Self {
        if is_dark {
            Self::DARK
        } else {
            Self::LIGHT
        }
    }

    /// Resolves `dark:` overrides on a style according to this theme's mode.
    #[inline]
    pub fn resolve<'a>(&self, style: impl Into<StyleRef<'a>>) -> StyleRef<'a> {
        style.into().resolve_dark(self.is_dark)
    }

    /// Resolves both responsive breakpoints and `dark:` overrides for a given viewport width.
    #[inline]
    pub fn resolve_at<'a>(&self, style: impl Into<StyleRef<'a>>, viewport_width: f32) -> StyleRef<'a> {
        style.into().resolve(viewport_width, self.is_dark)
    }
}

/// Tailwind v4 shadow scale (`shadow-*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ShadowPreset {
    None = 1,
    Xs = 2,
    Sm = 3,
    Md = 4,
    Lg = 5,
    Xl = 6,
}

impl ShadowPreset {
    pub const fn to_iced_params(self) -> (f32, f32, f32, f32) {
        match self {
            Self::None => (0.0, 0.0, 0.0, 0.0),
            Self::Xs => (0.0, 1.0, 2.0, 0.05),
            Self::Sm => (0.0, 1.0, 3.0, 0.10),
            Self::Md => (0.0, 4.0, 6.0, 0.10),
            Self::Lg => (0.0, 10.0, 15.0, 0.10),
            Self::Xl => (0.0, 20.0, 25.0, 0.10),
        }
    }

    pub const fn to_css(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Xs => "0 1px 2px 0 rgba(0, 0, 0, 0.05)",
            Self::Sm => "0 1px 3px 0 rgba(0, 0, 0, 0.1)",
            Self::Md => "0 4px 6px 0 rgba(0, 0, 0, 0.1)",
            Self::Lg => "0 10px 15px 0 rgba(0, 0, 0, 0.1)",
            Self::Xl => "0 20px 25px 0 rgba(0, 0, 0, 0.1)",
        }
    }
}

/// Default ring color when `ring` is specified without `ring-<color>` (`blue-500/50`).
pub const DEFAULT_RING_COLOR: IssColor = IssColor::rgba(59, 130, 246, 128);

/// Default border/divider color matching Tailwind v4 (`gray-200`: `#e5e7eb`).
pub const DEFAULT_BORDER_COLOR: IssColor = IssColor::rgba(229, 231, 235, 255);

/// Encodes paired Tailwind v4 `text-*` default line-height into a 3-bit index (`0..=6`).
#[inline]
pub const fn encode_paired_line_height(px: Option<f32>) -> u8 {
    match px {
        None => 0,
        Some(v) => {
            let b = v.to_bits();
            if b == 16.0_f32.to_bits() {
                1
            } else if b == 20.0_f32.to_bits() {
                2
            } else if b == 24.0_f32.to_bits() {
                3
            } else if b == 28.0_f32.to_bits() {
                4
            } else if b == 32.0_f32.to_bits() {
                5
            } else if b == 36.0_f32.to_bits() {
                6
            } else {
                0
            }
        }
    }
}

/// Decodes a 3-bit paired line-height index back into pixels.
#[inline]
pub const fn decode_paired_line_height(idx: u8) -> Option<f32> {
    match idx {
        1 => Some(16.0),
        2 => Some(20.0),
        3 => Some(24.0),
        4 => Some(28.0),
        5 => Some(32.0),
        6 => Some(36.0),
        _ => None,
    }
}

/// Bitpacked 12-byte storage for all small style enums, booleans, shadow, paired line-height,
/// and color presence flags (`96 bits`, 4-byte aligned, 100% safe `const fn`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct StyleFlags {
    pub w0: u32,
    pub w1: u32,
    pub w2: u32,
}

impl StyleFlags {
    pub const EMPTY: Self = Self { w0: 0, w1: 0, w2: 0 };

    #[inline]
    pub const fn from_raw(w0: u32, w1: u32, w2: u32) -> Self {
        Self { w0, w1, w2 }
    }

    #[inline]
    pub const fn is_empty(self) -> bool {
        self.w0 == 0 && self.w1 == 0 && self.w2 == 0
    }

    #[inline]
    const fn get_u32(word: u32, shift: u32, mask: u32) -> u8 {
        ((word >> shift) & mask) as u8
    }

    #[inline]
    const fn set_u32(word: u32, shift: u32, mask: u32, val: u8) -> u32 {
        (word & !(mask << shift)) | (((val as u32) & mask) << shift)
    }

    // --- Word 0 layout (32 bits exact) ---
    // 0..4   (4b): display
    // 4..6   (2b): box_sizing
    // 6..8   (2b): visibility
    // 8..10  (2b): isolation
    // 10..13 (3b): flex_direction
    // 13..15 (2b): flex_wrap
    // 15..18 (3b): align_items
    // 18..21 (3b): align_self
    // 21..25 (4b): align_content
    // 25..29 (4b): justify_content
    // 29..32 (3b): justify_items

    #[inline]
    pub const fn display(self) -> Option<Display> {
        match Self::get_u32(self.w0, 0, 0xF) {
            1 => Some(Display::Block),
            2 => Some(Display::InlineBlock),
            3 => Some(Display::Inline),
            4 => Some(Display::Flex),
            5 => Some(Display::InlineFlex),
            6 => Some(Display::Grid),
            7 => Some(Display::InlineGrid),
            8 => Some(Display::Contents),
            9 => Some(Display::None),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_display(&mut self, v: Option<Display>) {
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w0 = Self::set_u32(self.w0, 0, 0xF, code);
    }

    #[inline]
    pub const fn box_sizing(self) -> Option<BoxSizing> {
        match Self::get_u32(self.w0, 4, 0x3) {
            1 => Some(BoxSizing::Border),
            2 => Some(BoxSizing::Content),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_box_sizing(&mut self, v: Option<BoxSizing>) {
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w0 = Self::set_u32(self.w0, 4, 0x3, code);
    }

    #[inline]
    pub const fn visibility(self) -> Option<Visibility> {
        match Self::get_u32(self.w0, 6, 0x3) {
            1 => Some(Visibility::Visible),
            2 => Some(Visibility::Hidden),
            3 => Some(Visibility::Collapse),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_visibility(&mut self, v: Option<Visibility>) {
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w0 = Self::set_u32(self.w0, 6, 0x3, code);
    }

    #[inline]
    pub const fn isolation(self) -> Option<Isolation> {
        match Self::get_u32(self.w0, 8, 0x3) {
            1 => Some(Isolation::Auto),
            2 => Some(Isolation::Isolate),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_isolation(&mut self, v: Option<Isolation>) {
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w0 = Self::set_u32(self.w0, 8, 0x3, code);
    }

    #[inline]
    pub const fn flex_direction(self) -> Option<FlexDirection> {
        match Self::get_u32(self.w0, 10, 0x7) {
            1 => Some(FlexDirection::Row),
            2 => Some(FlexDirection::RowReverse),
            3 => Some(FlexDirection::Col),
            4 => Some(FlexDirection::ColReverse),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_flex_direction(&mut self, v: Option<FlexDirection>) {
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w0 = Self::set_u32(self.w0, 10, 0x7, code);
    }

    #[inline]
    pub const fn flex_wrap(self) -> Option<FlexWrap> {
        match Self::get_u32(self.w0, 13, 0x3) {
            1 => Some(FlexWrap::Nowrap),
            2 => Some(FlexWrap::Wrap),
            3 => Some(FlexWrap::WrapReverse),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_flex_wrap(&mut self, v: Option<FlexWrap>) {
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w0 = Self::set_u32(self.w0, 13, 0x3, code);
    }

    #[inline]
    pub const fn align_items(self) -> Option<AlignItems> {
        match Self::get_u32(self.w0, 15, 0x7) {
            1 => Some(AlignItems::Start),
            2 => Some(AlignItems::End),
            3 => Some(AlignItems::Center),
            4 => Some(AlignItems::Baseline),
            5 => Some(AlignItems::Stretch),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_align_items(&mut self, v: Option<AlignItems>) {
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w0 = Self::set_u32(self.w0, 15, 0x7, code);
    }

    #[inline]
    pub const fn align_self(self) -> Option<AlignSelf> {
        match Self::get_u32(self.w0, 18, 0x7) {
            1 => Some(AlignSelf::Auto),
            2 => Some(AlignSelf::Start),
            3 => Some(AlignSelf::End),
            4 => Some(AlignSelf::Center),
            5 => Some(AlignSelf::Stretch),
            6 => Some(AlignSelf::Baseline),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_align_self(&mut self, v: Option<AlignSelf>) {
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w0 = Self::set_u32(self.w0, 18, 0x7, code);
    }

    #[inline]
    pub const fn align_content(self) -> Option<AlignContent> {
        match Self::get_u32(self.w0, 21, 0xF) {
            1 => Some(AlignContent::Normal),
            2 => Some(AlignContent::Center),
            3 => Some(AlignContent::Start),
            4 => Some(AlignContent::End),
            5 => Some(AlignContent::Between),
            6 => Some(AlignContent::Around),
            7 => Some(AlignContent::Evenly),
            8 => Some(AlignContent::Stretch),
            9 => Some(AlignContent::Baseline),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_align_content(&mut self, v: Option<AlignContent>) {
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w0 = Self::set_u32(self.w0, 21, 0xF, code);
    }

    #[inline]
    pub const fn justify_content(self) -> Option<JustifyContent> {
        match Self::get_u32(self.w0, 25, 0xF) {
            1 => Some(JustifyContent::Normal),
            2 => Some(JustifyContent::Start),
            3 => Some(JustifyContent::End),
            4 => Some(JustifyContent::Center),
            5 => Some(JustifyContent::Between),
            6 => Some(JustifyContent::Around),
            7 => Some(JustifyContent::Evenly),
            8 => Some(JustifyContent::Stretch),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_justify_content(&mut self, v: Option<JustifyContent>) {
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w0 = Self::set_u32(self.w0, 25, 0xF, code);
    }

    #[inline]
    pub const fn justify_items(self) -> Option<JustifyItems> {
        match Self::get_u32(self.w0, 29, 0x7) {
            1 => Some(JustifyItems::Start),
            2 => Some(JustifyItems::End),
            3 => Some(JustifyItems::Center),
            4 => Some(JustifyItems::Stretch),
            5 => Some(JustifyItems::Normal),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_justify_items(&mut self, v: Option<JustifyItems>) {
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w0 = Self::set_u32(self.w0, 29, 0x7, code);
    }

    // --- Word 1 layout (32 bits exact) ---
    // 0..3   (3b): justify_self
    // 3..6   (3b): overflow_x
    // 6..9   (3b): overflow_y
    // 9..11  (2b): overscroll_x
    // 11..13 (2b): overscroll_y
    // 13..16 (3b): position
    // 16..19 (3b): float
    // 19..22 (3b): clear
    // 22..25 (3b): object_fit
    // 25..29 (4b): object_position
    // 29..31 (2b): font_family
    // 31     (1b): line_height_is_relative

    #[inline]
    pub const fn justify_self(self) -> Option<JustifySelf> {
        match Self::get_u32(self.w1, 0, 0x7) {
            1 => Some(JustifySelf::Auto),
            2 => Some(JustifySelf::Start),
            3 => Some(JustifySelf::End),
            4 => Some(JustifySelf::Center),
            5 => Some(JustifySelf::Stretch),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_justify_self(&mut self, v: Option<JustifySelf>) {
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w1 = Self::set_u32(self.w1, 0, 0x7, code);
    }

    #[inline]
    pub const fn overflow_x(self) -> Option<Overflow> {
        match Self::get_u32(self.w1, 3, 0x7) {
            1 => Some(Overflow::Visible),
            2 => Some(Overflow::Hidden),
            3 => Some(Overflow::Clip),
            4 => Some(Overflow::Auto),
            5 => Some(Overflow::Scroll),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_overflow_x(&mut self, v: Option<Overflow>) {
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w1 = Self::set_u32(self.w1, 3, 0x7, code);
    }

    #[inline]
    pub const fn overflow_y(self) -> Option<Overflow> {
        match Self::get_u32(self.w1, 6, 0x7) {
            1 => Some(Overflow::Visible),
            2 => Some(Overflow::Hidden),
            3 => Some(Overflow::Clip),
            4 => Some(Overflow::Auto),
            5 => Some(Overflow::Scroll),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_overflow_y(&mut self, v: Option<Overflow>) {
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w1 = Self::set_u32(self.w1, 6, 0x7, code);
    }

    #[inline]
    pub const fn overscroll_x(self) -> Option<OverscrollBehavior> {
        match Self::get_u32(self.w1, 9, 0x3) {
            1 => Some(OverscrollBehavior::Auto),
            2 => Some(OverscrollBehavior::Contain),
            3 => Some(OverscrollBehavior::None),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_overscroll_x(&mut self, v: Option<OverscrollBehavior>) {
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w1 = Self::set_u32(self.w1, 9, 0x3, code);
    }

    #[inline]
    pub const fn overscroll_y(self) -> Option<OverscrollBehavior> {
        match Self::get_u32(self.w1, 11, 0x3) {
            1 => Some(OverscrollBehavior::Auto),
            2 => Some(OverscrollBehavior::Contain),
            3 => Some(OverscrollBehavior::None),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_overscroll_y(&mut self, v: Option<OverscrollBehavior>) {
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w1 = Self::set_u32(self.w1, 11, 0x3, code);
    }

    #[inline]
    pub const fn position(self) -> Option<Position> {
        match Self::get_u32(self.w1, 13, 0x7) {
            1 => Some(Position::Static),
            2 => Some(Position::Relative),
            3 => Some(Position::Absolute),
            4 => Some(Position::Fixed),
            5 => Some(Position::Sticky),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_position(&mut self, v: Option<Position>) {
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w1 = Self::set_u32(self.w1, 13, 0x7, code);
    }

    #[inline]
    pub const fn float(self) -> Option<Float> {
        match Self::get_u32(self.w1, 16, 0x7) {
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
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w1 = Self::set_u32(self.w1, 16, 0x7, code);
    }

    #[inline]
    pub const fn clear(self) -> Option<Clear> {
        match Self::get_u32(self.w1, 19, 0x7) {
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
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w1 = Self::set_u32(self.w1, 19, 0x7, code);
    }

    #[inline]
    pub const fn object_fit(self) -> Option<ObjectFit> {
        match Self::get_u32(self.w1, 22, 0x7) {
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
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w1 = Self::set_u32(self.w1, 22, 0x7, code);
    }

    #[inline]
    pub const fn object_position(self) -> Option<ObjectPosition> {
        match Self::get_u32(self.w1, 25, 0xF) {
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
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w1 = Self::set_u32(self.w1, 25, 0xF, code);
    }

    #[inline]
    pub const fn font_family(self) -> Option<FontFamily> {
        match Self::get_u32(self.w1, 29, 0x3) {
            1 => Some(FontFamily::Sans),
            2 => Some(FontFamily::Mono),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_font_family(&mut self, v: Option<FontFamily>) {
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w1 = Self::set_u32(self.w1, 29, 0x3, code);
    }

    #[inline]
    pub const fn line_height_is_relative(self) -> bool {
        (self.w1 >> 31) != 0
    }
    #[inline]
    pub const fn set_line_height_is_relative(&mut self, rel: bool) {
        self.w1 = Self::set_u32(self.w1, 31, 1, rel as u8);
    }

    // --- Word 2 layout (21 bits used, 11 spare) ---
    // 0..3   (3b): font_weight
    // 3..5   (2b): text_align
    // 5..7   (2b): box_decoration_break
    // 7..10  (3b): shadow
    // 10..13 (3b): paired_line_height_idx
    // 13     (1b): margin_x_auto
    // 14     (1b): whitespace_nowrap
    // 15     (1b): truncate
    // 16     (1b): display_flex
    // 17     (1b): display_grid
    // 18     (1b): has_bg
    // 19     (1b): has_border_color
    // 20     (1b): has_text_color

    #[inline]
    pub const fn font_weight(self) -> Option<FontWeight> {
        match Self::get_u32(self.w2, 0, 0x7) {
            1 => Some(FontWeight::Normal),
            2 => Some(FontWeight::Medium),
            3 => Some(FontWeight::Semibold),
            4 => Some(FontWeight::Bold),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_font_weight(&mut self, v: Option<FontWeight>) {
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w2 = Self::set_u32(self.w2, 0, 0x7, code);
    }

    #[inline]
    pub const fn text_align(self) -> Option<TextAlign> {
        match Self::get_u32(self.w2, 3, 0x3) {
            1 => Some(TextAlign::Left),
            2 => Some(TextAlign::Center),
            3 => Some(TextAlign::Right),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_text_align(&mut self, v: Option<TextAlign>) {
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w2 = Self::set_u32(self.w2, 3, 0x3, code);
    }

    #[inline]
    pub const fn box_decoration_break(self) -> Option<BoxDecorationBreak> {
        match Self::get_u32(self.w2, 5, 0x3) {
            1 => Some(BoxDecorationBreak::Clone),
            2 => Some(BoxDecorationBreak::Slice),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_box_decoration_break(&mut self, v: Option<BoxDecorationBreak>) {
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w2 = Self::set_u32(self.w2, 5, 0x3, code);
    }

    #[inline]
    pub const fn shadow(self) -> Option<ShadowPreset> {
        match Self::get_u32(self.w2, 7, 0x7) {
            1 => Some(ShadowPreset::None),
            2 => Some(ShadowPreset::Xs),
            3 => Some(ShadowPreset::Sm),
            4 => Some(ShadowPreset::Md),
            5 => Some(ShadowPreset::Lg),
            6 => Some(ShadowPreset::Xl),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_shadow(&mut self, v: Option<ShadowPreset>) {
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w2 = Self::set_u32(self.w2, 7, 0x7, code);
    }

    #[inline]
    pub const fn paired_line_height_idx(self) -> u8 {
        Self::get_u32(self.w2, 10, 0x7)
    }
    #[inline]
    pub const fn set_paired_line_height_idx(&mut self, idx: u8) {
        self.w2 = Self::set_u32(self.w2, 10, 0x7, idx);
    }

    #[inline]
    pub const fn margin_x_auto(self) -> bool {
        ((self.w2 >> 13) & 1) != 0
    }
    #[inline]
    pub const fn set_margin_x_auto(&mut self, v: bool) {
        self.w2 = Self::set_u32(self.w2, 13, 1, v as u8);
    }

    #[inline]
    pub const fn whitespace_nowrap(self) -> bool {
        ((self.w2 >> 14) & 1) != 0
    }
    #[inline]
    pub const fn set_whitespace_nowrap(&mut self, v: bool) {
        self.w2 = Self::set_u32(self.w2, 14, 1, v as u8);
    }

    #[inline]
    pub const fn truncate(self) -> bool {
        ((self.w2 >> 15) & 1) != 0
    }
    #[inline]
    pub const fn set_truncate(&mut self, v: bool) {
        self.w2 = Self::set_u32(self.w2, 15, 1, v as u8);
    }

    #[inline]
    pub const fn display_flex(self) -> bool {
        ((self.w2 >> 16) & 1) != 0
    }
    #[inline]
    pub const fn set_display_flex(&mut self, v: bool) {
        self.w2 = Self::set_u32(self.w2, 16, 1, v as u8);
    }

    #[inline]
    pub const fn display_grid(self) -> bool {
        ((self.w2 >> 17) & 1) != 0
    }
    #[inline]
    pub const fn set_display_grid(&mut self, v: bool) {
        self.w2 = Self::set_u32(self.w2, 17, 1, v as u8);
    }

    #[inline]
    pub const fn has_bg(self) -> bool {
        ((self.w2 >> 18) & 1) != 0
    }
    #[inline]
    pub const fn set_has_bg(&mut self, v: bool) {
        self.w2 = Self::set_u32(self.w2, 18, 1, v as u8);
    }

    #[inline]
    pub const fn has_border_color(self) -> bool {
        ((self.w2 >> 19) & 1) != 0
    }
    #[inline]
    pub const fn set_has_border_color(&mut self, v: bool) {
        self.w2 = Self::set_u32(self.w2, 19, 1, v as u8);
    }

    #[inline]
    pub const fn has_text_color(self) -> bool {
        ((self.w2 >> 20) & 1) != 0
    }
    #[inline]
    pub const fn set_has_text_color(&mut self, v: bool) {
        self.w2 = Self::set_u32(self.w2, 20, 1, v as u8);
    }
}

/// Compile-time and runtime feature bitmask enabling the zero-overhead native Iced `Container`
/// fast path when [`FeatureFlags::NONE`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(transparent)]
pub struct FeatureFlags(pub u32);

impl FeatureFlags {
    pub const NONE: Self = Self(0);
    pub const HAS_MARGIN: Self = Self(1 << 0);
    pub const HAS_CLIP_OR_SCROLL: Self = Self(1 << 1);
    pub const HAS_PER_SIDE_BORDER: Self = Self(1 << 2);
    pub const HAS_CONCENTRIC_RADIUS_CLIP: Self = Self(1 << 3);
    pub const HAS_ASPECT_OR_SIZED: Self = Self(1 << 4);
    pub const HAS_RING: Self = Self(1 << 5);
    pub const HAS_VISIBILITY_OR_HIDDEN: Self = Self(1 << 6);
    pub const HAS_ISOLATION: Self = Self(1 << 7);
    pub const HAS_FLOAT_OR_CLEAR: Self = Self(1 << 8);
    pub const HAS_BREAK_META: Self = Self(1 << 9);
    pub const HAS_FLEX_GRID_META: Self = Self(1 << 10);
    pub const HAS_POSITION: Self = Self(1 << 11);
    pub const HAS_OVERFLOW_VISIBLE: Self = Self(1 << 12);
    pub const HAS_ALIGN_SNAP: Self = Self(1 << 13);

    #[inline]
    pub const fn is_none(self) -> bool {
        self.0 == 0
    }

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    #[inline]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    #[inline]
    pub const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
}

/// Stylo-style hot style block (`<= 128 bytes` hard memory budget) storing everyday properties.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HotStyle {
    /// `[top, right, bottom, left]` padding in px (`16 B`).
    pub pad: [OptF32; 4],
    /// `[top, right, bottom, left]` margin in px (`16 B`).
    pub margin: [OptF32; 4],
    /// `[gap_x, gap_y]` in px (`8 B`).
    pub gap: [OptF32; 2],
    /// Width (`8 B`).
    pub width: Option<IssLength>,
    /// Height (`8 B`).
    pub height: Option<IssLength>,
    /// `[top, right, bottom, left]` border widths in px (`16 B`).
    pub border_width: [OptF32; 4],
    /// `[top_left, top_right, bottom_right, bottom_left]` border radii in px (`16 B`).
    pub border_radius: [OptF32; 4],
    /// Background color (`4 B`, validity bit in `flags.has_bg()`).
    pub bg: IssColor,
    /// Border color (`4 B`, validity bit in `flags.has_border_color()`).
    pub border_color: IssColor,
    /// Text color (`4 B`, validity bit in `flags.has_text_color()`).
    pub text_color: IssColor,
    /// Font size in px (`4 B`).
    pub font_size: OptF32,
    /// Explicit `leading-*` value (`4 B`, relative/absolute bit in `flags`).
    pub line_height: OptF32,
    /// Opacity `0.0..=1.0` (`4 B`).
    pub opacity: OptF32,
    /// Bitpacked enums, booleans, shadow, paired line-height, and color presence (`12 B`).
    pub flags: StyleFlags,
    /// Precomputed fast-path feature flags (`4 B`).
    pub features: FeatureFlags,
}

impl Default for HotStyle {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl HotStyle {
    pub const EMPTY: Self = Self {
        pad: [OptF32::NONE; 4],
        margin: [OptF32::NONE; 4],
        gap: [OptF32::NONE; 2],
        width: None,
        height: None,
        border_width: [OptF32::NONE; 4],
        border_radius: [OptF32::NONE; 4],
        bg: IssColor::TRANSPARENT,
        border_color: IssColor::TRANSPARENT,
        text_color: IssColor::TRANSPARENT,
        font_size: OptF32::NONE,
        line_height: OptF32::NONE,
        opacity: OptF32::NONE,
        flags: StyleFlags::EMPTY,
        features: FeatureFlags::NONE,
    };

    #[inline]
    pub const fn bg_opt(&self) -> Option<IssColor> {
        if self.flags.has_bg() { Some(self.bg) } else { None }
    }

    #[inline]
    pub const fn border_color_opt(&self) -> Option<IssColor> {
        if self.flags.has_border_color() { Some(self.border_color) } else { None }
    }

    #[inline]
    pub const fn text_color_opt(&self) -> Option<IssColor> {
        if self.flags.has_text_color() { Some(self.text_color) } else { None }
    }

    #[inline]
    pub const fn line_height_opt(&self) -> Option<LineHeight> {
        match self.line_height.get() {
            Some(v) => {
                if self.flags.line_height_is_relative() {
                    Some(LineHeight::Relative(v))
                } else {
                    Some(LineHeight::Absolute(v))
                }
            }
            None => None,
        }
    }

    #[inline]
    pub const fn paired_line_height_opt(&self) -> Option<f32> {
        decode_paired_line_height(self.flags.paired_line_height_idx())
    }

    #[inline]
    pub const fn resolved_line_height(&self) -> Option<LineHeight> {
        if let Some(lh) = self.line_height_opt() {
            Some(lh)
        } else if let Some(plh) = self.paired_line_height_opt() {
            Some(LineHeight::Absolute(plh))
        } else {
            None
        }
    }

    #[inline]
    pub const fn resolved_padding(&self) -> [f32; 4] {
        [
            self.pad[0].unwrap_or(0.0),
            self.pad[1].unwrap_or(0.0),
            self.pad[2].unwrap_or(0.0),
            self.pad[3].unwrap_or(0.0),
        ]
    }

    #[inline]
    pub const fn has_padding(&self) -> bool {
        self.pad[0].is_some()
            || self.pad[1].is_some()
            || self.pad[2].is_some()
            || self.pad[3].is_some()
    }

    #[inline]
    pub const fn resolved_margin(&self) -> [f32; 4] {
        [
            self.margin[0].unwrap_or(0.0),
            self.margin[1].unwrap_or(0.0),
            self.margin[2].unwrap_or(0.0),
            self.margin[3].unwrap_or(0.0),
        ]
    }

    #[inline]
    pub const fn has_margin(&self) -> bool {
        self.margin[0].is_some()
            || self.margin[1].is_some()
            || self.margin[2].is_some()
            || self.margin[3].is_some()
    }

    #[inline]
    pub const fn resolved_border_widths(&self) -> [f32; 4] {
        [
            self.border_width[0].unwrap_or(0.0),
            self.border_width[1].unwrap_or(0.0),
            self.border_width[2].unwrap_or(0.0),
            self.border_width[3].unwrap_or(0.0),
        ]
    }

    #[inline]
    pub const fn has_any_border_width_set(&self) -> bool {
        self.border_width[0].is_some()
            || self.border_width[1].is_some()
            || self.border_width[2].is_some()
            || self.border_width[3].is_some()
    }

    #[inline]
    pub const fn has_border(&self) -> bool {
        let [t, r, b, l] = self.resolved_border_widths();
        t > 0.0 || r > 0.0 || b > 0.0 || l > 0.0
    }

    #[inline]
    pub const fn uniform_border_width(&self) -> Option<f32> {
        let [t, r, b, l] = self.resolved_border_widths();
        let tr = if t >= r { t - r } else { r - t };
        let rb = if r >= b { r - b } else { b - r };
        let bl = if b >= l { b - l } else { l - b };
        if tr < 1e-4 && rb < 1e-4 && bl < 1e-4 {
            Some(t)
        } else {
            None
        }
    }

    #[inline]
    pub const fn has_any_border_radius_set(&self) -> bool {
        self.border_radius[0].is_some()
            || self.border_radius[1].is_some()
            || self.border_radius[2].is_some()
            || self.border_radius[3].is_some()
    }

    #[inline]
    pub const fn border_radius_opt(&self) -> Option<[f32; 4]> {
        if self.has_any_border_radius_set() {
            Some(self.resolved_border_radius())
        } else {
            None
        }
    }

    #[inline]
    pub const fn resolved_border_radius(&self) -> [f32; 4] {
        [
            self.border_radius[0].unwrap_or(0.0),
            self.border_radius[1].unwrap_or(0.0),
            self.border_radius[2].unwrap_or(0.0),
            self.border_radius[3].unwrap_or(0.0),
        ]
    }

    #[inline]
    pub const fn has_border_radius(&self) -> bool {
        let [tl, tr, br, bl] = self.resolved_border_radius();
        tl > 0.0 || tr > 0.0 || br > 0.0 || bl > 0.0
    }

    #[inline]
    pub const fn is_scrollable(&self) -> bool {
        matches!(self.flags.overflow_x(), Some(Overflow::Auto | Overflow::Scroll))
            || matches!(self.flags.overflow_y(), Some(Overflow::Auto | Overflow::Scroll))
    }

    #[inline]
    pub const fn is_clipped(&self) -> bool {
        matches!(self.flags.overflow_x(), Some(Overflow::Hidden | Overflow::Clip))
            || matches!(self.flags.overflow_y(), Some(Overflow::Hidden | Overflow::Clip))
            || self.flags.truncate()
    }

    #[inline]
    pub const fn is_hidden(&self) -> bool {
        matches!(self.flags.display(), Some(Display::None))
    }
}

/// Out-of-line cold layout & decoration storage (0 bytes on simple widgets).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColdLayout {
    pub min_width: Option<IssLength>,
    pub max_width: Option<IssLength>,
    pub min_height: Option<IssLength>,
    pub max_height: Option<IssLength>,
    pub aspect_ratio: Option<AspectRatio>,
    pub columns: Option<Columns>,
    pub break_before: Option<BreakEdge>,
    pub break_after: Option<BreakEdge>,
    pub break_inside: Option<BreakInside>,
    pub flex_basis: Option<IssLength>,
    pub flex_grow: OptF32,
    pub flex_shrink: OptF32,
    pub order: Option<i32>,
    pub grid_template_columns: Option<GridTemplate>,
    pub grid_template_rows: Option<GridTemplate>,
    pub grid_col_start: Option<GridLine>,
    pub grid_col_end: Option<GridLine>,
    pub grid_row_start: Option<GridLine>,
    pub grid_row_end: Option<GridLine>,
    pub grid_auto_flow: Option<GridAutoFlow>,
    pub grid_auto_columns: Option<GridTrack>,
    pub grid_auto_rows: Option<GridTrack>,
    pub pos_top: Option<IssOffset>,
    pub pos_right: Option<IssOffset>,
    pub pos_bottom: Option<IssOffset>,
    pub pos_left: Option<IssOffset>,
    pub z_index: Option<ZIndex>,
    pub ring_width: OptF32,
    pub ring_color: Option<IssColor>,
    pub divide_x: OptF32,
    pub divide_y: OptF32,
    pub divide_color: Option<IssColor>,
}

impl Default for ColdLayout {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl ColdLayout {
    pub const EMPTY: Self = Self {
        min_width: None,
        max_width: None,
        min_height: None,
        max_height: None,
        aspect_ratio: None,
        columns: None,
        break_before: None,
        break_after: None,
        break_inside: None,
        flex_basis: None,
        flex_grow: OptF32::NONE,
        flex_shrink: OptF32::NONE,
        order: None,
        grid_template_columns: None,
        grid_template_rows: None,
        grid_col_start: None,
        grid_col_end: None,
        grid_row_start: None,
        grid_row_end: None,
        grid_auto_flow: None,
        grid_auto_columns: None,
        grid_auto_rows: None,
        pos_top: None,
        pos_right: None,
        pos_bottom: None,
        pos_left: None,
        z_index: None,
        ring_width: OptF32::NONE,
        ring_color: None,
        divide_x: OptF32::NONE,
        divide_y: OptF32::NONE,
        divide_color: None,
    };

    pub const fn is_empty(&self) -> bool {
        self.min_width.is_none()
            && self.max_width.is_none()
            && self.min_height.is_none()
            && self.max_height.is_none()
            && self.aspect_ratio.is_none()
            && self.columns.is_none()
            && self.break_before.is_none()
            && self.break_after.is_none()
            && self.break_inside.is_none()
            && self.flex_basis.is_none()
            && self.flex_grow.is_none()
            && self.flex_shrink.is_none()
            && self.order.is_none()
            && self.grid_template_columns.is_none()
            && self.grid_template_rows.is_none()
            && self.grid_col_start.is_none()
            && self.grid_col_end.is_none()
            && self.grid_row_start.is_none()
            && self.grid_row_end.is_none()
            && self.grid_auto_flow.is_none()
            && self.grid_auto_columns.is_none()
            && self.grid_auto_rows.is_none()
            && self.pos_top.is_none()
            && self.pos_right.is_none()
            && self.pos_bottom.is_none()
            && self.pos_left.is_none()
            && self.z_index.is_none()
            && self.ring_width.is_none()
            && self.ring_color.is_none()
            && self.divide_x.is_none()
            && self.divide_y.is_none()
            && self.divide_color.is_none()
    }
}

/// Computes the exact [`FeatureFlags`] bitmask for a `(HotStyle, Option<&ColdLayout>)` pair.
pub const fn compute_features(hot: &HotStyle, cold: Option<&ColdLayout>) -> FeatureFlags {
    let mut bits: u32 = 0;

    if hot.has_margin() || hot.flags.margin_x_auto() {
        bits |= FeatureFlags::HAS_MARGIN.0;
    }
    if hot.is_clipped() || hot.is_scrollable() {
        bits |= FeatureFlags::HAS_CLIP_OR_SCROLL.0;
        if hot.has_border_radius() {
            bits |= FeatureFlags::HAS_CONCENTRIC_RADIUS_CLIP.0;
        }
    }
    if hot.has_any_border_width_set() && hot.uniform_border_width().is_none() {
        bits |= FeatureFlags::HAS_PER_SIDE_BORDER.0;
    }

    let hot_sized = matches!(
        hot.width,
        Some(IssLength::Fraction(_, _) | IssLength::Percent(_))
    ) || matches!(
        hot.height,
        Some(IssLength::Fraction(_, _) | IssLength::Percent(_))
    ) || matches!(hot.flags.box_sizing(), Some(BoxSizing::Content));

    let cold_sized = match cold {
        Some(c) => {
            c.aspect_ratio.is_some()
                || c.min_width.is_some()
                || c.min_height.is_some()
                || c.max_height.is_some()
                || matches!(
                    c.max_width,
                    Some(IssLength::Full | IssLength::Fraction(_, _) | IssLength::Percent(_))
                )
        }
        None => false,
    };
    if hot_sized || cold_sized {
        bits |= FeatureFlags::HAS_ASPECT_OR_SIZED.0;
    }

    if let Some(c) = cold {
        if c.ring_width.is_some() && c.ring_width.unwrap_or(0.0) > 0.0 {
            bits |= FeatureFlags::HAS_RING.0;
        }
    }

    if hot.is_hidden()
        || matches!(
            hot.flags.visibility(),
            Some(Visibility::Hidden | Visibility::Collapse)
        )
    {
        bits |= FeatureFlags::HAS_VISIBILITY_OR_HIDDEN.0;
    }

    if matches!(hot.flags.isolation(), Some(Isolation::Isolate)) {
        bits |= FeatureFlags::HAS_ISOLATION.0;
    }

    if hot.flags.float().is_some() || hot.flags.clear().is_some() {
        bits |= FeatureFlags::HAS_FLOAT_OR_CLEAR.0;
    }

    let cold_breaks = match cold {
        Some(c) => {
            c.break_before.is_some() || c.break_after.is_some() || c.break_inside.is_some()
        }
        None => false,
    };
    if cold_breaks || hot.margin[2].unwrap_or(0.0) > 0.0 {
        bits |= FeatureFlags::HAS_BREAK_META.0;
    }

    let cold_flex_grid = match cold {
        Some(c) => {
            c.flex_basis.is_some()
                || c.flex_grow.is_some()
                || c.flex_shrink.is_some()
                || c.order.is_some()
                || c.grid_col_start.is_some()
                || c.grid_col_end.is_some()
                || c.grid_row_start.is_some()
                || c.grid_row_end.is_some()
        }
        None => false,
    };
    if cold_flex_grid || hot.flags.align_self().is_some() || hot.flags.justify_self().is_some() {
        bits |= FeatureFlags::HAS_FLEX_GRID_META.0;
    }

    let has_pos = match hot.flags.position() {
        Some(Position::Absolute | Position::Fixed) => true,
        Some(Position::Relative) => match cold {
            Some(c) => {
                c.pos_top.is_some()
                    || c.pos_right.is_some()
                    || c.pos_bottom.is_some()
                    || c.pos_left.is_some()
                    || c.z_index.is_some()
            }
            None => false,
        },
        _ => false,
    };
    if has_pos {
        bits |= FeatureFlags::HAS_POSITION.0;
    }

    if matches!(hot.flags.overflow_x(), Some(Overflow::Visible))
        || matches!(hot.flags.overflow_y(), Some(Overflow::Visible))
    {
        bits |= FeatureFlags::HAS_OVERFLOW_VISIBLE.0;
    }

    if matches!(
        hot.flags.justify_content(),
        Some(JustifyContent::Center | JustifyContent::End)
    ) || matches!(
        hot.flags.align_items(),
        Some(AlignItems::Center | AlignItems::End)
    ) {
        bits |= FeatureFlags::HAS_ALIGN_SNAP.0;
    }

    FeatureFlags(bits)
}

/// Zero-copy storage for out-of-line [`ColdLayout`].
#[derive(Debug, Clone, Default)]
pub enum ColdStorage {
    #[default]
    None,
    Static(&'static ColdLayout),
    Owned(Box<ColdLayout>),
}

impl ColdStorage {
    #[inline]
    pub fn as_ref(&self) -> Option<&ColdLayout> {
        match self {
            Self::None => None,
            Self::Static(s) => Some(s),
            Self::Owned(b) => Some(b),
        }
    }

    #[inline]
    pub fn make_mut(&mut self) -> &mut ColdLayout {
        match self {
            Self::None => {
                *self = Self::Owned(Box::new(ColdLayout::EMPTY));
                match self {
                    Self::Owned(b) => b,
                    _ => unreachable!(),
                }
            }
            Self::Static(s) => {
                let copy = **s;
                *self = Self::Owned(Box::new(copy));
                match self {
                    Self::Owned(b) => b,
                    _ => unreachable!(),
                }
            }
            Self::Owned(b) => b,
        }
    }
}

impl PartialEq for ColdStorage {
    fn eq(&self, other: &Self) -> bool {
        let a = self.as_ref().unwrap_or(&ColdLayout::EMPTY);
        let b = other.as_ref().unwrap_or(&ColdLayout::EMPTY);
        a == b
    }
}

/// Conditional variant bitmask (`sm:`, `md:`, `lg:`, `xl:`, `dark:`, `hover:`, `active:`, `focus:`, `disabled:`, and combinations).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(transparent)]
pub struct VariantKey(pub u16);

impl VariantKey {
    pub const BASE: Self = Self(0);
    pub const SM: Self = Self(1 << 0);
    pub const MD: Self = Self(1 << 1);
    pub const LG: Self = Self(1 << 2);
    pub const XL: Self = Self(1 << 3);
    pub const DARK: Self = Self(1 << 4);
    pub const HOVER: Self = Self(1 << 5);
    pub const ACTIVE: Self = Self(1 << 6);
    pub const FOCUS: Self = Self(1 << 7);
    pub const DISABLED: Self = Self(1 << 8);

    pub const BREAKPOINT_MASK: u16 = Self::SM.0 | Self::MD.0 | Self::LG.0 | Self::XL.0;
    pub const STATE_MASK: u16 = Self::HOVER.0 | Self::ACTIVE.0 | Self::FOCUS.0 | Self::DISABLED.0;
    pub const CONTEXT_MASK: u16 = Self::BREAKPOINT_MASK | Self::DARK.0;

    #[inline]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    #[inline]
    pub const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    #[inline]
    pub const fn has_breakpoints(self) -> bool {
        (self.0 & Self::BREAKPOINT_MASK) != 0
    }

    #[inline]
    pub const fn has_dark(self) -> bool {
        (self.0 & Self::DARK.0) != 0
    }

    #[inline]
    pub const fn has_states(self) -> bool {
        (self.0 & Self::STATE_MASK) != 0
    }

    #[inline]
    pub const fn state_bits(self) -> Self {
        Self(self.0 & Self::STATE_MASK)
    }

    /// Cascade precedence rank for responsive+dark replay (`base < sm < md < lg < xl`, then `dark` combos).
    #[inline]
    pub const fn cascade_rank(self) -> u8 {
        let dark_rank = if self.has_dark() { 5 } else { 0 };
        let bp_rank = if self.contains(Self::XL) {
            4
        } else if self.contains(Self::LG) {
            3
        } else if self.contains(Self::MD) {
            2
        } else if self.contains(Self::SM) {
            1
        } else {
            0
        };
        dark_rank + bp_rank
    }

    #[inline]
    pub fn matches_width(self, viewport_width: f32) -> bool {
        if self.contains(Self::SM) && viewport_width < Breakpoint::SM_PX {
            return false;
        }
        if self.contains(Self::MD) && viewport_width < Breakpoint::MD_PX {
            return false;
        }
        if self.contains(Self::LG) && viewport_width < Breakpoint::LG_PX {
            return false;
        }
        if self.contains(Self::XL) && viewport_width < Breakpoint::XL_PX {
            return false;
        }
        true
    }
}

/// Single-schema compact style operation (`<= 16 bytes`, `Copy`, `const`-constructible).
///
/// Replaces the duplicated 87-field `StylePatch` mirror completely.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StyleOp {
    /// Padding sides (`mask`: bit0=top, bit1=right, bit2=bottom, bit3=left).
    Pad { mask: u8, px: f32 },
    /// Margin sides (`mask`: bit0=top, bit1=right, bit2=bottom, bit3=left, bit4=clear_x_auto).
    Margin { mask: u8, px: f32 },
    MarginXAuto,
    /// Gap axes (`mask`: bit0=x, bit1=y).
    Gap { mask: u8, px: f32 },

    // Sizing
    Width(IssLength),
    Height(IssLength),
    MinWidth(IssLength),
    MaxWidth(IssLength),
    MinHeight(IssLength),
    MaxHeight(IssLength),
    AspectRatio(AspectRatio),

    // Multi-Column & Breaks
    Columns(Columns),
    BreakBefore(BreakEdge),
    BreakAfter(BreakEdge),
    BreakInside(BreakInside),
    BoxDecorationBreak(BoxDecorationBreak),

    // Box Model, Display, Visibility, Float/Clear, Isolation, Replaced Media
    BoxSizing(BoxSizing),
    Display(Display),
    Visibility(Visibility),
    Float(Float),
    Clear(Clear),
    Isolation(Isolation),
    ObjectFit(ObjectFit),
    ObjectPosition(ObjectPosition),

    // Flexbox
    FlexDirection(FlexDirection),
    FlexWrap(FlexWrap),
    FlexBasis(IssLength),
    FlexGrow(f32),
    FlexShrink(f32),
    Order(i32),

    // Grid
    GridColsNone,
    GridColsSubgrid,
    GridColsRepeat(u8),
    GridColsResetTracks,
    GridColsPushTrack(CompactGridTrack),
    GridRowsNone,
    GridRowsSubgrid,
    GridRowsRepeat(u8),
    GridRowsResetTracks,
    GridRowsPushTrack(CompactGridTrack),
    GridColStart(GridLine),
    GridColEnd(GridLine),
    GridRowStart(GridLine),
    GridRowEnd(GridLine),
    GridAutoFlow(GridAutoFlow),
    GridAutoColumns(CompactGridTrack),
    GridAutoRows(CompactGridTrack),

    // 2D Alignment
    JustifyContent(JustifyContent),
    JustifyItems(JustifyItems),
    JustifySelf(JustifySelf),
    AlignContent(AlignContent),
    AlignItems(AlignItems),
    AlignSelf(AlignSelf),

    // Overflow & Overscroll
    OverflowX(Overflow),
    OverflowY(Overflow),
    OverscrollX(OverscrollBehavior),
    OverscrollY(OverscrollBehavior),

    // Positioning & Stacking
    Position(Position),
    PosTop(IssOffset),
    PosRight(IssOffset),
    PosBottom(IssOffset),
    PosLeft(IssOffset),
    ZIndex(ZIndex),

    // Backgrounds & Opacity
    Bg(IssColor),
    Opacity(f32),

    // Borders, Radius, Ring, Divide
    BorderWidth { mask: u8, px: f32 },
    BorderColor(IssColor),
    BorderRadius { mask: u8, px: f32 },
    RingWidth(f32),
    RingColor(IssColor),
    DivideX(f32),
    DivideY(f32),
    DivideColor(IssColor),

    // Typography
    FontSize { px: f32, paired_lh_idx: u8 },
    LineHeight(LineHeight),
    FontWeight(FontWeight),
    FontFamily(FontFamily),
    TextColor(IssColor),
    TextAlign(TextAlign),
    WhitespaceNowrap,
    Truncate,

    // Shadow
    Shadow(ShadowPreset),
}

/// One sparse conditional style override entry (`VariantKey` + [`StyleOp`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VariantEntry {
    pub key: VariantKey,
    pub op: StyleOp,
}

/// Zero-copy out-of-line storage for conditional variant overrides (`sm:`, `md:`, `dark:`, `hover:`, etc.).
#[derive(Debug, Clone, Default)]
pub enum VariantStorage {
    #[default]
    None,
    Static(&'static [VariantEntry]),
    Owned(Vec<VariantEntry>),
}

impl VariantStorage {
    #[inline]
    pub fn as_slice(&self) -> &[VariantEntry] {
        match self {
            Self::None => &[],
            Self::Static(s) => s,
            Self::Owned(v) => v.as_slice(),
        }
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.as_slice().is_empty()
    }

    #[inline]
    pub fn push(&mut self, entry: VariantEntry) {
        match self {
            Self::None => *self = Self::Owned(vec![entry]),
            Self::Static(s) => {
                let mut v = Vec::with_capacity(s.len() + 1);
                v.extend_from_slice(s);
                v.push(entry);
                *self = Self::Owned(v);
            }
            Self::Owned(v) => v.push(entry),
        }
    }

    #[inline]
    pub fn extend_from_slice(&mut self, entries: &[VariantEntry]) {
        if entries.is_empty() {
            return;
        }
        match self {
            Self::None => *self = Self::Owned(entries.to_vec()),
            Self::Static(s) => {
                let mut v = Vec::with_capacity(s.len() + entries.len());
                v.extend_from_slice(s);
                v.extend_from_slice(entries);
                *self = Self::Owned(v);
            }
            Self::Owned(v) => v.extend_from_slice(entries),
        }
    }
}

/// Interactive state overrides extracted from `hover:*`, `active:*`, `focus:*`, `disabled:*` entries.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StateStyle {
    pub bg: Option<IssColor>,
    pub text_color: Option<IssColor>,
    pub border_color: Option<IssColor>,
    pub border_width: Option<f32>,
    pub border_radius: Option<[f32; 4]>,
    pub ring_width: Option<f32>,
    pub ring_color: Option<IssColor>,
    pub shadow: Option<ShadowPreset>,
    pub opacity: Option<f32>,
}

impl StateStyle {
    pub const EMPTY: Self = Self {
        bg: None,
        text_color: None,
        border_color: None,
        border_width: None,
        border_radius: None,
        ring_width: None,
        ring_color: None,
        shadow: None,
        opacity: None,
    };

    pub const fn is_empty(&self) -> bool {
        self.bg.is_none()
            && self.text_color.is_none()
            && self.border_color.is_none()
            && self.border_width.is_none()
            && self.border_radius.is_none()
            && self.ring_width.is_none()
            && self.ring_color.is_none()
            && self.shadow.is_none()
            && self.opacity.is_none()
    }

    pub fn merge(&self, overlay: &Self) -> Self {
        Self {
            bg: overlay.bg.or(self.bg),
            text_color: overlay.text_color.or(self.text_color),
            border_color: overlay.border_color.or(self.border_color),
            border_width: overlay.border_width.or(self.border_width),
            border_radius: overlay.border_radius.or(self.border_radius),
            ring_width: overlay.ring_width.or(self.ring_width),
            ring_color: overlay.ring_color.or(self.ring_color),
            shadow: overlay.shadow.or(self.shadow),
            opacity: overlay.opacity.or(self.opacity),
        }
    }

    /// Applies a single [`StyleOp`] into this interactive state overlay.
    pub fn apply_op(&mut self, op: StyleOp) {
        match op {
            StyleOp::Bg(c) => self.bg = Some(c),
            StyleOp::TextColor(c) => self.text_color = Some(c),
            StyleOp::BorderColor(c) => self.border_color = Some(c),
            StyleOp::BorderWidth { px, .. } => self.border_width = Some(px),
            StyleOp::BorderRadius { mask, px } => {
                let mut cur = self.border_radius.unwrap_or([0.0; 4]);
                if (mask & 1) != 0 { cur[0] = px; }
                if (mask & 2) != 0 { cur[1] = px; }
                if (mask & 4) != 0 { cur[2] = px; }
                if (mask & 8) != 0 { cur[3] = px; }
                self.border_radius = Some(cur);
            }
            StyleOp::RingWidth(w) => self.ring_width = Some(w),
            StyleOp::RingColor(c) => self.ring_color = Some(c),
            StyleOp::Shadow(sh) => self.shadow = Some(sh),
            StyleOp::Opacity(op) => self.opacity = Some(op),
            _ => {}
        }
    }
}

/// Pre-baked `.rodata` compiled style produced by `tw!("...")`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompiledStyle {
    pub hot: HotStyle,
    pub cold: Option<&'static ColdLayout>,
    pub variants: &'static [VariantEntry],
    pub features: FeatureFlags,
}

impl CompiledStyle {
    pub const EMPTY: Self = Self {
        hot: HotStyle::EMPTY,
        cold: None,
        variants: &[],
        features: FeatureFlags::NONE,
    };
}

/// Zero-overhead 8-byte `Copy` handle to a pre-baked `.rodata` [`CompiledStyle`] emitted by `tw!("...")`.
#[repr(transparent)]
#[derive(Debug, Clone, Copy)]
pub struct TwStyle(pub &'static CompiledStyle);

impl TwStyle {
    pub const EMPTY: Self = Self(&CompiledStyle::EMPTY);

    #[inline]
    pub const fn compiled(self) -> &'static CompiledStyle {
        self.0
    }

    #[inline]
    pub const fn hot(self) -> &'static HotStyle {
        &self.0.hot
    }

    #[inline]
    pub const fn cold(self) -> Option<&'static ColdLayout> {
        self.0.cold
    }

    #[inline]
    pub const fn variants(self) -> &'static [VariantEntry] {
        self.0.variants
    }

    #[inline]
    pub const fn features(self) -> FeatureFlags {
        self.0.features
    }

    #[inline]
    pub const fn as_style_ref(self) -> StyleRef<'static> {
        StyleRef::Static(self.0)
    }

    /// Converts into an owned [`IssStyle`] without allocating (cold & variants stay static pointers).
    #[inline]
    pub const fn to_style(self) -> IssStyle {
        IssStyle {
            hot: self.0.hot,
            cold: match self.0.cold {
                Some(c) => ColdStorage::Static(c),
                None => ColdStorage::None,
            },
            variants: if self.0.variants.is_empty() {
                VariantStorage::None
            } else {
                VariantStorage::Static(self.0.variants)
            },
        }
    }

    /// Resolves responsive breakpoints and `dark:` mode in **0 ns** when no responsive/dark variants exist.
    #[inline]
    pub fn resolve(self, viewport_width: f32, is_dark: bool) -> StyleRef<'static> {
        StyleRef::Static(self.0).resolve(viewport_width, is_dark)
    }

    /// Resolves responsive breakpoints only (`base -> sm -> md -> lg -> xl`).
    #[inline]
    pub fn resolve_for_width(self, viewport_width: f32) -> StyleRef<'static> {
        StyleRef::Static(self.0).resolve_for_width(viewport_width)
    }

    /// Resolves `dark:` overrides only.
    #[inline]
    pub fn resolve_dark(self, is_dark: bool) -> StyleRef<'static> {
        StyleRef::Static(self.0).resolve_dark(is_dark)
    }

    /// Overlays `other` on top of this static style, returning a composed [`IssStyle`].
    #[inline]
    pub fn mix<'a>(self, other: impl Into<StyleRef<'a>>) -> IssStyle {
        self.to_style().mix(other)
    }

    /// Alias for [`Self::mix`].
    #[inline]
    pub fn merge<'a>(self, other: impl Into<StyleRef<'a>>) -> IssStyle {
        self.mix(other)
    }

    /// Emits exact Tailwind CSS v4 inline declarations.
    #[inline]
    pub fn to_inline_css(self) -> String {
        self.as_style_ref().to_inline_css()
    }

    #[inline]
    pub const fn pad_top(self) -> Option<f32> {
        self.0.hot.pad[0].get()
    }

    #[inline]
    pub const fn width(self) -> Option<IssLength> {
        self.0.hot.width
    }

    #[inline]
    pub const fn height(self) -> Option<IssLength> {
        self.0.hot.height
    }

    #[inline]
    pub const fn bg(self) -> Option<IssColor> {
        self.0.hot.bg_opt()
    }
}

/// Zero-copy borrowed or static style reference avoiding kilobyte by-value copies.
#[derive(Debug, Clone)]
pub enum StyleRef<'a> {
    Static(&'static CompiledStyle),
    Borrowed(&'a IssStyle),
    Owned(IssStyle),
}

impl<'a> From<TwStyle> for StyleRef<'a> {
    #[inline]
    fn from(tw: TwStyle) -> Self {
        Self::Static(tw.0)
    }
}

impl<'a> From<&TwStyle> for StyleRef<'a> {
    #[inline]
    fn from(tw: &TwStyle) -> Self {
        Self::Static(tw.0)
    }
}

impl<'a> From<IssStyle> for StyleRef<'a> {
    #[inline]
    fn from(s: IssStyle) -> Self {
        Self::Owned(s)
    }
}

impl<'a> From<&'a IssStyle> for StyleRef<'a> {
    #[inline]
    fn from(s: &'a IssStyle) -> Self {
        Self::Borrowed(s)
    }
}

/// Compact runtime-mutable style (`<= 192 bytes`, Stylo-style hot/cold split + sparse variants).
#[derive(Debug, Clone)]
pub struct IssStyle {
    pub hot: HotStyle,
    pub cold: ColdStorage,
    pub variants: VariantStorage,
}

/// Alias representing a resolved [`IssStyle`] after folding active responsive breakpoints / dark mode.
pub type ResolvedStyle = IssStyle;

impl Default for IssStyle {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

fn variants_semantically_equal(a: &[VariantEntry], b: &[VariantEntry]) -> bool {
    if a.is_empty() && b.is_empty() {
        return true;
    }
    if a == b {
        return true;
    }
    let mut keys: Vec<VariantKey> = Vec::with_capacity(8);
    for e in a.iter().chain(b.iter()) {
        if !keys.contains(&e.key) {
            keys.push(e.key);
        }
    }
    for key in keys {
        let mut sa = IssStyle::EMPTY;
        for e in a {
            if e.key == key {
                sa.apply_op(e.op);
            }
        }
        let mut sb = IssStyle::EMPTY;
        for e in b {
            if e.key == key {
                sb.apply_op(e.op);
            }
        }
        if sa.hot != sb.hot || sa.cold != sb.cold {
            return false;
        }
    }
    true
}

impl PartialEq for IssStyle {
    fn eq(&self, other: &Self) -> bool {
        self.hot == other.hot
            && self.cold == other.cold
            && variants_semantically_equal(self.variants.as_slice(), other.variants.as_slice())
    }
}

impl PartialEq for TwStyle {
    fn eq(&self, other: &Self) -> bool {
        if core::ptr::eq(self.0, other.0) {
            return true;
        }
        self.0.hot == other.0.hot
            && self.0.cold.unwrap_or(&ColdLayout::EMPTY) == other.0.cold.unwrap_or(&ColdLayout::EMPTY)
            && variants_semantically_equal(self.0.variants, other.0.variants)
    }
}

impl PartialEq<IssStyle> for TwStyle {
    fn eq(&self, other: &IssStyle) -> bool {
        self.0.hot == other.hot
            && self.0.cold.unwrap_or(&ColdLayout::EMPTY) == other.cold.as_ref().unwrap_or(&ColdLayout::EMPTY)
            && variants_semantically_equal(self.0.variants, other.variants.as_slice())
    }
}

impl PartialEq<TwStyle> for IssStyle {
    fn eq(&self, other: &TwStyle) -> bool {
        other == self
    }
}

impl<'a> PartialEq<IssStyle> for StyleRef<'a> {
    fn eq(&self, other: &IssStyle) -> bool {
        self.hot() == &other.hot
            && self.cold().unwrap_or(&ColdLayout::EMPTY) == other.cold.as_ref().unwrap_or(&ColdLayout::EMPTY)
            && variants_semantically_equal(self.variants(), other.variants.as_slice())
    }
}

impl<'a> PartialEq<TwStyle> for StyleRef<'a> {
    fn eq(&self, other: &TwStyle) -> bool {
        self.hot() == &other.0.hot
            && self.cold().unwrap_or(&ColdLayout::EMPTY) == other.0.cold.unwrap_or(&ColdLayout::EMPTY)
            && variants_semantically_equal(self.variants(), other.0.variants)
    }
}

impl<'a, 'b> PartialEq<StyleRef<'b>> for StyleRef<'a> {
    fn eq(&self, other: &StyleRef<'b>) -> bool {
        self.hot() == other.hot()
            && self.cold().unwrap_or(&ColdLayout::EMPTY) == other.cold().unwrap_or(&ColdLayout::EMPTY)
            && variants_semantically_equal(self.variants(), other.variants())
    }
}

fn has_context_variants(variants: &[VariantEntry], check_bp: bool, check_dark: bool) -> bool {
    let mut mask: u16 = 0;
    if check_bp {
        mask |= VariantKey::BREAKPOINT_MASK;
    }
    if check_dark {
        mask |= VariantKey::DARK.0;
    }
    for e in variants {
        if (e.key.0 & mask) != 0 {
            return true;
        }
    }
    false
}

fn resolve_into_owned(
    hot: &HotStyle,
    cold: Option<&ColdLayout>,
    variants: &[VariantEntry],
    viewport_width: Option<f32>,
    is_dark: Option<bool>,
) -> IssStyle {
    let mut out = IssStyle {
        hot: *hot,
        cold: match cold {
            Some(c) => ColdStorage::Owned(Box::new(*c)),
            None => ColdStorage::None,
        },
        variants: VariantStorage::None,
    };

    // Replay matching non-state conditional entries in canonical Tailwind cascade order
    // (sm -> md -> lg -> xl -> dark -> sm+dark -> md+dark -> lg+dark -> xl+dark).
    for rank in 1u8..=9u8 {
        for entry in variants {
            if entry.key.has_states() {
                continue;
            }
            if entry.key.cascade_rank() != rank {
                continue;
            }
            let bp_ok = match viewport_width {
                Some(w) => entry.key.matches_width(w),
                None => !entry.key.has_breakpoints(),
            };
            let dark_ok = match is_dark {
                Some(dark) => !entry.key.has_dark() || dark,
                None => !entry.key.has_dark(),
            };
            if bp_ok && dark_ok {
                out.apply_op(entry.op);
            }
        }
    }

    // Preserve remaining unresolved variants (interactive states and unresolved context layers).
    for entry in variants {
        let mut remaining_key = entry.key;
        if let Some(w) = viewport_width {
            if !entry.key.matches_width(w) {
                continue;
            }
            remaining_key = VariantKey(remaining_key.0 & !VariantKey::BREAKPOINT_MASK);
        }
        if let Some(dark) = is_dark {
            if entry.key.has_dark() && !dark {
                continue;
            }
            remaining_key = remaining_key.without(VariantKey::DARK);
        }
        if remaining_key != VariantKey::BASE {
            out.variants.push(VariantEntry {
                key: remaining_key,
                op: entry.op,
            });
        }
    }

    out.recompute_features();
    out
}

impl<'a> StyleRef<'a> {
    #[inline]
    pub fn hot(&self) -> &HotStyle {
        match self {
            Self::Static(c) => &c.hot,
            Self::Borrowed(s) => &s.hot,
            Self::Owned(s) => &s.hot,
        }
    }

    #[inline]
    pub fn cold(&self) -> Option<&ColdLayout> {
        match self {
            Self::Static(c) => c.cold,
            Self::Borrowed(s) => s.cold.as_ref(),
            Self::Owned(s) => s.cold.as_ref(),
        }
    }

    #[inline]
    pub fn variants(&self) -> &[VariantEntry] {
        match self {
            Self::Static(c) => c.variants,
            Self::Borrowed(s) => s.variants.as_slice(),
            Self::Owned(s) => s.variants.as_slice(),
        }
    }

    #[inline]
    pub fn features(&self) -> FeatureFlags {
        match self {
            Self::Static(c) => c.features,
            Self::Borrowed(s) => s.hot.features,
            Self::Owned(s) => s.hot.features,
        }
    }

    #[inline]
    pub fn into_owned(self) -> IssStyle {
        match self {
            Self::Static(c) => TwStyle(c).to_style(),
            Self::Borrowed(s) => s.clone(),
            Self::Owned(s) => s,
        }
    }

    /// Zero-copy fast path: returns `self` unchanged in **0 ns** when no responsive/dark variants exist.
    #[inline]
    pub fn resolve(self, viewport_width: f32, is_dark: bool) -> StyleRef<'a> {
        let variants = self.variants();
        if variants.is_empty() || !has_context_variants(variants, true, true) {
            return self;
        }
        StyleRef::Owned(resolve_into_owned(
            self.hot(),
            self.cold(),
            variants,
            Some(viewport_width),
            Some(is_dark),
        ))
    }

    /// Resolves responsive breakpoints (`sm:`..`xl:`) in **0 ns** when no breakpoint variants exist.
    #[inline]
    pub fn resolve_for_width(self, viewport_width: f32) -> StyleRef<'a> {
        let variants = self.variants();
        if variants.is_empty() || !has_context_variants(variants, true, false) {
            return self;
        }
        StyleRef::Owned(resolve_into_owned(
            self.hot(),
            self.cold(),
            variants,
            Some(viewport_width),
            None,
        ))
    }

    /// Resolves `dark:` overrides in **0 ns** when no dark variants exist.
    #[inline]
    pub fn resolve_dark(self, is_dark: bool) -> StyleRef<'a> {
        let variants = self.variants();
        if variants.is_empty() || !has_context_variants(variants, false, true) {
            return self;
        }
        StyleRef::Owned(resolve_into_owned(
            self.hot(),
            self.cold(),
            variants,
            None,
            Some(is_dark),
        ))
    }

    #[inline]
    pub fn mix<'b>(self, other: impl Into<StyleRef<'b>>) -> IssStyle {
        self.into_owned().mix(other)
    }

    #[inline]
    pub fn merge<'b>(self, other: impl Into<StyleRef<'b>>) -> IssStyle {
        self.mix(other)
    }

    // --- Shared read-only accessors ---

    #[inline]
    pub fn pad_top(&self) -> Option<f32> { self.hot().pad[0].get() }
    #[inline]
    pub fn pad_right(&self) -> Option<f32> { self.hot().pad[1].get() }
    #[inline]
    pub fn pad_bottom(&self) -> Option<f32> { self.hot().pad[2].get() }
    #[inline]
    pub fn pad_left(&self) -> Option<f32> { self.hot().pad[3].get() }
    #[inline]
    pub fn margin_top(&self) -> Option<f32> { self.hot().margin[0].get() }
    #[inline]
    pub fn margin_right(&self) -> Option<f32> { self.hot().margin[1].get() }
    #[inline]
    pub fn margin_bottom(&self) -> Option<f32> { self.hot().margin[2].get() }
    #[inline]
    pub fn margin_left(&self) -> Option<f32> { self.hot().margin[3].get() }
    #[inline]
    pub fn margin_x_auto(&self) -> bool { self.hot().flags.margin_x_auto() }
    #[inline]
    pub fn gap_x(&self) -> Option<f32> { self.hot().gap[0].get() }
    #[inline]
    pub fn gap_y(&self) -> Option<f32> { self.hot().gap[1].get() }
    #[inline]
    pub fn width(&self) -> Option<IssLength> { self.hot().width }
    #[inline]
    pub fn height(&self) -> Option<IssLength> { self.hot().height }
    #[inline]
    pub fn min_width(&self) -> Option<IssLength> { self.cold().and_then(|c| c.min_width) }
    #[inline]
    pub fn max_width(&self) -> Option<IssLength> { self.cold().and_then(|c| c.max_width) }
    #[inline]
    pub fn min_height(&self) -> Option<IssLength> { self.cold().and_then(|c| c.min_height) }
    #[inline]
    pub fn max_height(&self) -> Option<IssLength> { self.cold().and_then(|c| c.max_height) }
    #[inline]
    pub fn aspect_ratio(&self) -> Option<AspectRatio> { self.cold().and_then(|c| c.aspect_ratio) }
    #[inline]
    pub fn columns(&self) -> Option<Columns> { self.cold().and_then(|c| c.columns) }
    #[inline]
    pub fn break_before(&self) -> Option<BreakEdge> { self.cold().and_then(|c| c.break_before) }
    #[inline]
    pub fn break_after(&self) -> Option<BreakEdge> { self.cold().and_then(|c| c.break_after) }
    #[inline]
    pub fn break_inside(&self) -> Option<BreakInside> { self.cold().and_then(|c| c.break_inside) }
    #[inline]
    pub fn box_decoration_break(&self) -> Option<BoxDecorationBreak> { self.hot().flags.box_decoration_break() }
    #[inline]
    pub fn box_sizing(&self) -> Option<BoxSizing> { self.hot().flags.box_sizing() }
    #[inline]
    pub fn display(&self) -> Option<Display> { self.hot().flags.display() }
    #[inline]
    pub fn visibility(&self) -> Option<Visibility> { self.hot().flags.visibility() }
    #[inline]
    pub fn float(&self) -> Option<Float> { self.hot().flags.float() }
    #[inline]
    pub fn clear(&self) -> Option<Clear> { self.hot().flags.clear() }
    #[inline]
    pub fn isolation(&self) -> Option<Isolation> { self.hot().flags.isolation() }
    #[inline]
    pub fn object_fit(&self) -> Option<ObjectFit> { self.hot().flags.object_fit() }
    #[inline]
    pub fn object_position(&self) -> Option<ObjectPosition> { self.hot().flags.object_position() }
    #[inline]
    pub fn display_flex(&self) -> bool { self.hot().flags.display_flex() }
    #[inline]
    pub fn flex_direction(&self) -> Option<FlexDirection> { self.hot().flags.flex_direction() }
    #[inline]
    pub fn flex_wrap(&self) -> Option<FlexWrap> { self.hot().flags.flex_wrap() }
    #[inline]
    pub fn flex_basis(&self) -> Option<IssLength> { self.cold().and_then(|c| c.flex_basis) }
    #[inline]
    pub fn flex_grow(&self) -> Option<f32> { self.cold().and_then(|c| c.flex_grow.get()) }
    #[inline]
    pub fn flex_shrink(&self) -> Option<f32> { self.cold().and_then(|c| c.flex_shrink.get()) }
    #[inline]
    pub fn order(&self) -> Option<i32> { self.cold().and_then(|c| c.order) }
    #[inline]
    pub fn display_grid(&self) -> bool { self.hot().flags.display_grid() }
    #[inline]
    pub fn grid_template_columns(&self) -> Option<GridTemplate> { self.cold().and_then(|c| c.grid_template_columns) }
    #[inline]
    pub fn grid_template_rows(&self) -> Option<GridTemplate> { self.cold().and_then(|c| c.grid_template_rows) }
    #[inline]
    pub fn grid_col_start(&self) -> Option<GridLine> { self.cold().and_then(|c| c.grid_col_start) }
    #[inline]
    pub fn grid_col_end(&self) -> Option<GridLine> { self.cold().and_then(|c| c.grid_col_end) }
    #[inline]
    pub fn grid_row_start(&self) -> Option<GridLine> { self.cold().and_then(|c| c.grid_row_start) }
    #[inline]
    pub fn grid_row_end(&self) -> Option<GridLine> { self.cold().and_then(|c| c.grid_row_end) }
    #[inline]
    pub fn grid_auto_flow(&self) -> Option<GridAutoFlow> { self.cold().and_then(|c| c.grid_auto_flow) }
    #[inline]
    pub fn grid_auto_columns(&self) -> Option<GridTrack> { self.cold().and_then(|c| c.grid_auto_columns) }
    #[inline]
    pub fn grid_auto_rows(&self) -> Option<GridTrack> { self.cold().and_then(|c| c.grid_auto_rows) }
    #[inline]
    pub fn justify_content(&self) -> Option<JustifyContent> { self.hot().flags.justify_content() }
    #[inline]
    pub fn justify_items(&self) -> Option<JustifyItems> { self.hot().flags.justify_items() }
    #[inline]
    pub fn justify_self(&self) -> Option<JustifySelf> { self.hot().flags.justify_self() }
    #[inline]
    pub fn align_content(&self) -> Option<AlignContent> { self.hot().flags.align_content() }
    #[inline]
    pub fn align_items(&self) -> Option<AlignItems> { self.hot().flags.align_items() }
    #[inline]
    pub fn align_self(&self) -> Option<AlignSelf> { self.hot().flags.align_self() }
    #[inline]
    pub fn overflow_x(&self) -> Option<Overflow> { self.hot().flags.overflow_x() }
    #[inline]
    pub fn overflow_y(&self) -> Option<Overflow> { self.hot().flags.overflow_y() }
    #[inline]
    pub fn overscroll_x(&self) -> Option<OverscrollBehavior> { self.hot().flags.overscroll_x() }
    #[inline]
    pub fn overscroll_y(&self) -> Option<OverscrollBehavior> { self.hot().flags.overscroll_y() }
    #[inline]
    pub fn position(&self) -> Option<Position> { self.hot().flags.position() }
    #[inline]
    pub fn pos_top(&self) -> Option<IssOffset> { self.cold().and_then(|c| c.pos_top) }
    #[inline]
    pub fn pos_right(&self) -> Option<IssOffset> { self.cold().and_then(|c| c.pos_right) }
    #[inline]
    pub fn pos_bottom(&self) -> Option<IssOffset> { self.cold().and_then(|c| c.pos_bottom) }
    #[inline]
    pub fn pos_left(&self) -> Option<IssOffset> { self.cold().and_then(|c| c.pos_left) }
    #[inline]
    pub fn z_index(&self) -> Option<ZIndex> { self.cold().and_then(|c| c.z_index) }
    #[inline]
    pub fn bg(&self) -> Option<IssColor> { self.hot().bg_opt() }
    #[inline]
    pub fn opacity(&self) -> Option<f32> { self.hot().opacity.get() }
    #[inline]
    pub fn border_color(&self) -> Option<IssColor> { self.hot().border_color_opt() }
    #[inline]
    pub fn border_radius(&self) -> Option<[f32; 4]> { self.hot().border_radius_opt() }
    #[inline]
    pub fn ring_width(&self) -> Option<f32> { self.cold().and_then(|c| c.ring_width.get()) }
    #[inline]
    pub fn ring_color(&self) -> Option<IssColor> { self.cold().and_then(|c| c.ring_color) }
    #[inline]
    pub fn divide_x(&self) -> Option<f32> { self.cold().and_then(|c| c.divide_x.get()) }
    #[inline]
    pub fn divide_y(&self) -> Option<f32> { self.cold().and_then(|c| c.divide_y.get()) }
    #[inline]
    pub fn divide_color(&self) -> Option<IssColor> { self.cold().and_then(|c| c.divide_color) }
    #[inline]
    pub fn font_size(&self) -> Option<f32> { self.hot().font_size.get() }
    #[inline]
    pub fn line_height(&self) -> Option<LineHeight> { self.hot().line_height_opt() }
    #[inline]
    pub fn resolved_line_height(&self) -> Option<LineHeight> { self.hot().resolved_line_height() }
    #[inline]
    pub fn font_weight(&self) -> Option<FontWeight> { self.hot().flags.font_weight() }
    #[inline]
    pub fn font_family(&self) -> Option<FontFamily> { self.hot().flags.font_family() }
    #[inline]
    pub fn text_color(&self) -> Option<IssColor> { self.hot().text_color_opt() }
    #[inline]
    pub fn text_align(&self) -> Option<TextAlign> { self.hot().flags.text_align() }
    #[inline]
    pub fn whitespace_nowrap(&self) -> bool { self.hot().flags.whitespace_nowrap() }
    #[inline]
    pub fn truncate(&self) -> bool { self.hot().flags.truncate() }
    #[inline]
    pub fn shadow(&self) -> Option<ShadowPreset> { self.hot().flags.shadow() }

    #[inline]
    pub fn resolved_padding(&self) -> [f32; 4] { self.hot().resolved_padding() }
    #[inline]
    pub fn has_padding(&self) -> bool { self.hot().has_padding() }
    #[inline]
    pub fn resolved_margin(&self) -> [f32; 4] { self.hot().resolved_margin() }
    #[inline]
    pub fn has_margin(&self) -> bool { self.hot().has_margin() }
    #[inline]
    pub fn resolved_border_widths(&self) -> [f32; 4] { self.hot().resolved_border_widths() }
    #[inline]
    pub fn has_any_border_width_set(&self) -> bool { self.hot().has_any_border_width_set() }
    #[inline]
    pub fn has_border(&self) -> bool { self.hot().has_border() }
    #[inline]
    pub fn uniform_border_width(&self) -> Option<f32> { self.hot().uniform_border_width() }
    #[inline]
    pub fn resolved_border_radius(&self) -> [f32; 4] { self.hot().resolved_border_radius() }
    #[inline]
    pub fn has_border_radius(&self) -> bool { self.hot().has_border_radius() }
    #[inline]
    pub fn is_scrollable(&self) -> bool { self.hot().is_scrollable() }
    #[inline]
    pub fn is_clipped(&self) -> bool { self.hot().is_clipped() }
    #[inline]
    pub fn is_hidden(&self) -> bool { self.hot().is_hidden() }
    #[inline]
    pub fn is_flex_grow(&self) -> bool { self.flex_grow().is_some_and(|g| g > 0.0) }
    #[inline]
    pub fn has_flex_grid_item_meta(&self) -> bool {
        self.features().contains(FeatureFlags::HAS_FLEX_GRID_META)
    }

    /// Extracts an interactive [`StateStyle`] matching `key` (e.g. `VariantKey::HOVER`).
    pub fn state_style(&self, key: VariantKey) -> StateStyle {
        let mut st = StateStyle::EMPTY;
        for entry in self.variants() {
            if entry.key == key {
                st.apply_op(entry.op);
            }
        }
        st
    }

    #[inline]
    pub fn hover_state(&self) -> StateStyle { self.state_style(VariantKey::HOVER) }
    #[inline]
    pub fn active_state(&self) -> StateStyle { self.state_style(VariantKey::ACTIVE) }
    #[inline]
    pub fn focus_state(&self) -> StateStyle { self.state_style(VariantKey::FOCUS) }
    #[inline]
    pub fn disabled_state(&self) -> StateStyle { self.state_style(VariantKey::DISABLED) }

    pub fn resolved_bg(&self, state: Option<&StateStyle>) -> Option<IssColor> {
        let base = state.and_then(|s| s.bg).or_else(|| self.bg())?;
        let op = state.and_then(|s| s.opacity).or_else(|| self.opacity());
        Some(match op {
            Some(o) => base.with_opacity(o),
            None => base,
        })
    }

    pub fn resolved_text_color(&self, state: Option<&StateStyle>) -> Option<IssColor> {
        let base = state.and_then(|s| s.text_color).or_else(|| self.text_color())?;
        let op = state.and_then(|s| s.opacity).or_else(|| self.opacity());
        Some(match op {
            Some(o) => base.with_opacity(o),
            None => base,
        })
    }

    pub fn resolved_border_color(&self, state: Option<&StateStyle>) -> Option<IssColor> {
        let base = state.and_then(|s| s.border_color).or_else(|| self.border_color())?;
        let op = state.and_then(|s| s.opacity).or_else(|| self.opacity());
        Some(match op {
            Some(o) => base.with_opacity(o),
            None => base,
        })
    }

    pub fn resolved_ring_color(&self, state: Option<&StateStyle>) -> IssColor {
        let base = state
            .and_then(|s| s.ring_color)
            .or_else(|| self.ring_color())
            .unwrap_or(DEFAULT_RING_COLOR);
        let op = state.and_then(|s| s.opacity).or_else(|| self.opacity());
        match op {
            Some(o) => base.with_opacity(o),
            None => base,
        }
    }

    pub fn resolved_divide_color(&self) -> IssColor {
        let base = self.divide_color().unwrap_or(DEFAULT_BORDER_COLOR);
        match self.opacity() {
            Some(o) => base.with_opacity(o),
            None => base,
        }
    }
}

impl IssStyle {
    pub const EMPTY: Self = Self {
        hot: HotStyle::EMPTY,
        cold: ColdStorage::None,
        variants: VariantStorage::None,
    };

    #[inline]
    pub const fn as_style_ref(&self) -> StyleRef<'_> {
        StyleRef::Borrowed(self)
    }

    #[inline]
    pub fn recompute_features(&mut self) {
        self.hot.features = compute_features(&self.hot, self.cold.as_ref());
    }

    /// Applies one single-schema [`StyleOp`] onto this style's base hot/cold storage.
    pub fn apply_op(&mut self, op: StyleOp) {
        match op {
            StyleOp::Pad { mask, px } => {
                let v = OptF32::some(px);
                if (mask & 1) != 0 { self.hot.pad[0] = v; }
                if (mask & 2) != 0 { self.hot.pad[1] = v; }
                if (mask & 4) != 0 { self.hot.pad[2] = v; }
                if (mask & 8) != 0 { self.hot.pad[3] = v; }
            }
            StyleOp::Margin { mask, px } => {
                let v = OptF32::some(px);
                if (mask & 1) != 0 { self.hot.margin[0] = v; }
                if (mask & 2) != 0 { self.hot.margin[1] = v; }
                if (mask & 4) != 0 { self.hot.margin[2] = v; }
                if (mask & 8) != 0 { self.hot.margin[3] = v; }
                if (mask & 16) != 0 { self.hot.flags.set_margin_x_auto(false); }
            }
            StyleOp::MarginXAuto => {
                self.hot.flags.set_margin_x_auto(true);
                self.hot.margin[1] = OptF32::NONE;
                self.hot.margin[3] = OptF32::NONE;
            }
            StyleOp::Gap { mask, px } => {
                let v = OptF32::some(px);
                if (mask & 1) != 0 { self.hot.gap[0] = v; }
                if (mask & 2) != 0 { self.hot.gap[1] = v; }
            }

            StyleOp::Width(l) => self.hot.width = Some(l),
            StyleOp::Height(l) => self.hot.height = Some(l),
            StyleOp::MinWidth(l) => self.cold.make_mut().min_width = Some(l),
            StyleOp::MaxWidth(l) => self.cold.make_mut().max_width = Some(l),
            StyleOp::MinHeight(l) => self.cold.make_mut().min_height = Some(l),
            StyleOp::MaxHeight(l) => self.cold.make_mut().max_height = Some(l),
            StyleOp::AspectRatio(ar) => self.cold.make_mut().aspect_ratio = Some(ar),

            StyleOp::Columns(c) => self.cold.make_mut().columns = Some(c),
            StyleOp::BreakBefore(b) => self.cold.make_mut().break_before = Some(b),
            StyleOp::BreakAfter(b) => self.cold.make_mut().break_after = Some(b),
            StyleOp::BreakInside(b) => self.cold.make_mut().break_inside = Some(b),
            StyleOp::BoxDecorationBreak(b) => self.hot.flags.set_box_decoration_break(Some(b)),

            StyleOp::BoxSizing(b) => self.hot.flags.set_box_sizing(Some(b)),
            StyleOp::Display(d) => {
                self.hot.flags.set_display(Some(d));
                self.hot.flags.set_display_flex(matches!(d, Display::Flex | Display::InlineFlex));
                self.hot.flags.set_display_grid(matches!(d, Display::Grid | Display::InlineGrid));
            }
            StyleOp::Visibility(v) => self.hot.flags.set_visibility(Some(v)),
            StyleOp::Float(f) => self.hot.flags.set_float(Some(f)),
            StyleOp::Clear(c) => self.hot.flags.set_clear(Some(c)),
            StyleOp::Isolation(i) => self.hot.flags.set_isolation(Some(i)),
            StyleOp::ObjectFit(f) => self.hot.flags.set_object_fit(Some(f)),
            StyleOp::ObjectPosition(p) => self.hot.flags.set_object_position(Some(p)),

            StyleOp::FlexDirection(dir) => {
                self.hot.flags.set_display_flex(true);
                self.hot.flags.set_flex_direction(Some(dir));
            }
            StyleOp::FlexWrap(w) => {
                self.hot.flags.set_display_flex(true);
                self.hot.flags.set_flex_wrap(Some(w));
            }
            StyleOp::FlexBasis(b) => self.cold.make_mut().flex_basis = Some(b),
            StyleOp::FlexGrow(g) => self.cold.make_mut().flex_grow = OptF32::some(g),
            StyleOp::FlexShrink(s) => self.cold.make_mut().flex_shrink = OptF32::some(s),
            StyleOp::Order(o) => self.cold.make_mut().order = Some(o),

            StyleOp::GridColsNone => {
                self.hot.flags.set_display_grid(true);
                self.cold.make_mut().grid_template_columns = Some(GridTemplate::None);
            }
            StyleOp::GridColsSubgrid => {
                self.hot.flags.set_display_grid(true);
                self.cold.make_mut().grid_template_columns = Some(GridTemplate::Subgrid);
            }
            StyleOp::GridColsRepeat(n) => {
                self.hot.flags.set_display_grid(true);
                self.cold.make_mut().grid_template_columns = Some(GridTemplate::RepeatEqual(n));
            }
            StyleOp::GridColsResetTracks => {
                self.hot.flags.set_display_grid(true);
                self.cold.make_mut().grid_template_columns = Some(GridTemplate::Tracks {
                    tracks: [CompactGridTrack::AUTO; MAX_GRID_TRACKS],
                    len: 0,
                });
            }
            StyleOp::GridColsPushTrack(tr) => {
                self.hot.flags.set_display_grid(true);
                let slot = self
                    .cold
                    .make_mut()
                    .grid_template_columns
                    .get_or_insert(GridTemplate::Tracks {
                        tracks: [CompactGridTrack::AUTO; MAX_GRID_TRACKS],
                        len: 0,
                    });
                slot.push_track(tr);
            }
            StyleOp::GridRowsNone => {
                self.hot.flags.set_display_grid(true);
                self.cold.make_mut().grid_template_rows = Some(GridTemplate::None);
            }
            StyleOp::GridRowsSubgrid => {
                self.hot.flags.set_display_grid(true);
                self.cold.make_mut().grid_template_rows = Some(GridTemplate::Subgrid);
            }
            StyleOp::GridRowsRepeat(n) => {
                self.hot.flags.set_display_grid(true);
                self.cold.make_mut().grid_template_rows = Some(GridTemplate::RepeatEqual(n));
            }
            StyleOp::GridRowsResetTracks => {
                self.hot.flags.set_display_grid(true);
                self.cold.make_mut().grid_template_rows = Some(GridTemplate::Tracks {
                    tracks: [CompactGridTrack::AUTO; MAX_GRID_TRACKS],
                    len: 0,
                });
            }
            StyleOp::GridRowsPushTrack(tr) => {
                self.hot.flags.set_display_grid(true);
                let slot = self
                    .cold
                    .make_mut()
                    .grid_template_rows
                    .get_or_insert(GridTemplate::Tracks {
                        tracks: [CompactGridTrack::AUTO; MAX_GRID_TRACKS],
                        len: 0,
                    });
                slot.push_track(tr);
            }
            StyleOp::GridColStart(l) => self.cold.make_mut().grid_col_start = Some(l),
            StyleOp::GridColEnd(l) => self.cold.make_mut().grid_col_end = Some(l),
            StyleOp::GridRowStart(l) => self.cold.make_mut().grid_row_start = Some(l),
            StyleOp::GridRowEnd(l) => self.cold.make_mut().grid_row_end = Some(l),
            StyleOp::GridAutoFlow(f) => self.cold.make_mut().grid_auto_flow = Some(f),
            StyleOp::GridAutoColumns(tr) => self.cold.make_mut().grid_auto_columns = Some(tr.to_track()),
            StyleOp::GridAutoRows(tr) => self.cold.make_mut().grid_auto_rows = Some(tr.to_track()),

            StyleOp::JustifyContent(j) => self.hot.flags.set_justify_content(Some(j)),
            StyleOp::JustifyItems(ji) => self.hot.flags.set_justify_items(Some(ji)),
            StyleOp::JustifySelf(js) => self.hot.flags.set_justify_self(Some(js)),
            StyleOp::AlignContent(ac) => self.hot.flags.set_align_content(Some(ac)),
            StyleOp::AlignItems(ai) => self.hot.flags.set_align_items(Some(ai)),
            StyleOp::AlignSelf(aself) => self.hot.flags.set_align_self(Some(aself)),

            StyleOp::OverflowX(o) => self.hot.flags.set_overflow_x(Some(o)),
            StyleOp::OverflowY(o) => self.hot.flags.set_overflow_y(Some(o)),
            StyleOp::OverscrollX(o) => self.hot.flags.set_overscroll_x(Some(o)),
            StyleOp::OverscrollY(o) => self.hot.flags.set_overscroll_y(Some(o)),

            StyleOp::Position(p) => self.hot.flags.set_position(Some(p)),
            StyleOp::PosTop(o) => self.cold.make_mut().pos_top = Some(o),
            StyleOp::PosRight(o) => self.cold.make_mut().pos_right = Some(o),
            StyleOp::PosBottom(o) => self.cold.make_mut().pos_bottom = Some(o),
            StyleOp::PosLeft(o) => self.cold.make_mut().pos_left = Some(o),
            StyleOp::ZIndex(z) => self.cold.make_mut().z_index = Some(z),

            StyleOp::Bg(c) => {
                self.hot.bg = c;
                self.hot.flags.set_has_bg(true);
            }
            StyleOp::Opacity(op) => self.hot.opacity = OptF32::some(op),

            StyleOp::BorderWidth { mask, px } => {
                let v = OptF32::some(px);
                if (mask & 1) != 0 { self.hot.border_width[0] = v; }
                if (mask & 2) != 0 { self.hot.border_width[1] = v; }
                if (mask & 4) != 0 { self.hot.border_width[2] = v; }
                if (mask & 8) != 0 { self.hot.border_width[3] = v; }
            }
            StyleOp::BorderColor(c) => {
                self.hot.border_color = c;
                self.hot.flags.set_has_border_color(true);
            }
            StyleOp::BorderRadius { mask, px } => {
                if !self.hot.has_any_border_radius_set() {
                    self.hot.border_radius = [OptF32::some(0.0); 4];
                }
                let v = OptF32::some(px);
                if (mask & 1) != 0 { self.hot.border_radius[0] = v; }
                if (mask & 2) != 0 { self.hot.border_radius[1] = v; }
                if (mask & 4) != 0 { self.hot.border_radius[2] = v; }
                if (mask & 8) != 0 { self.hot.border_radius[3] = v; }
            }
            StyleOp::RingWidth(w) => self.cold.make_mut().ring_width = OptF32::some(w),
            StyleOp::RingColor(c) => self.cold.make_mut().ring_color = Some(c),
            StyleOp::DivideX(w) => self.cold.make_mut().divide_x = OptF32::some(w),
            StyleOp::DivideY(w) => self.cold.make_mut().divide_y = OptF32::some(w),
            StyleOp::DivideColor(c) => self.cold.make_mut().divide_color = Some(c),

            StyleOp::FontSize { px, paired_lh_idx } => {
                self.hot.font_size = OptF32::some(px);
                self.hot.flags.set_paired_line_height_idx(paired_lh_idx);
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
            StyleOp::FontWeight(fw) => self.hot.flags.set_font_weight(Some(fw)),
            StyleOp::FontFamily(ff) => self.hot.flags.set_font_family(Some(ff)),
            StyleOp::TextColor(c) => {
                self.hot.text_color = c;
                self.hot.flags.set_has_text_color(true);
            }
            StyleOp::TextAlign(ta) => self.hot.flags.set_text_align(Some(ta)),
            StyleOp::WhitespaceNowrap => self.hot.flags.set_whitespace_nowrap(true),
            StyleOp::Truncate => {
                self.hot.flags.set_truncate(true);
                self.hot.flags.set_whitespace_nowrap(true);
            }
            StyleOp::Shadow(sh) => self.hot.flags.set_shadow(Some(sh)),
        }
        self.recompute_features();
    }

    /// Overlays another style (`TwStyle`, `&IssStyle`, `IssStyle`, or `StyleRef`) on top of `self`.
    pub fn mix<'a>(mut self, other: impl Into<StyleRef<'a>>) -> Self {
        let other = other.into();
        let oh = other.hot();

        for i in 0..4 {
            if oh.pad[i].is_some() { self.hot.pad[i] = oh.pad[i]; }
            if oh.margin[i].is_some() { self.hot.margin[i] = oh.margin[i]; }
            if oh.border_width[i].is_some() { self.hot.border_width[i] = oh.border_width[i]; }
        }
        if oh.flags.margin_x_auto() {
            self.hot.flags.set_margin_x_auto(true);
            self.hot.margin[1] = OptF32::NONE;
            self.hot.margin[3] = OptF32::NONE;
        }
        if oh.gap[0].is_some() { self.hot.gap[0] = oh.gap[0]; }
        if oh.gap[1].is_some() { self.hot.gap[1] = oh.gap[1]; }
        if oh.width.is_some() { self.hot.width = oh.width; }
        if oh.height.is_some() { self.hot.height = oh.height; }
        if oh.has_any_border_radius_set() {
            if !self.hot.has_any_border_radius_set() {
                self.hot.border_radius = [OptF32::some(0.0); 4];
            }
            for i in 0..4 {
                if oh.border_radius[i].is_some() {
                    self.hot.border_radius[i] = oh.border_radius[i];
                }
            }
        }
        if oh.flags.has_bg() {
            self.hot.bg = oh.bg;
            self.hot.flags.set_has_bg(true);
        }
        if oh.flags.has_border_color() {
            self.hot.border_color = oh.border_color;
            self.hot.flags.set_has_border_color(true);
        }
        if oh.flags.has_text_color() {
            self.hot.text_color = oh.text_color;
            self.hot.flags.set_has_text_color(true);
        }
        if oh.font_size.is_some() {
            self.hot.font_size = oh.font_size;
            self.hot.flags.set_paired_line_height_idx(oh.flags.paired_line_height_idx());
        }
        if let Some(lh) = oh.line_height_opt() {
            self.apply_op(StyleOp::LineHeight(lh));
        }
        if oh.opacity.is_some() { self.hot.opacity = oh.opacity; }

        if let Some(v) = oh.flags.display() { self.apply_op(StyleOp::Display(v)); }
        if let Some(v) = oh.flags.box_sizing() { self.hot.flags.set_box_sizing(Some(v)); }
        if let Some(v) = oh.flags.visibility() { self.hot.flags.set_visibility(Some(v)); }
        if let Some(v) = oh.flags.isolation() { self.hot.flags.set_isolation(Some(v)); }
        if let Some(v) = oh.flags.flex_direction() { self.apply_op(StyleOp::FlexDirection(v)); }
        if let Some(v) = oh.flags.flex_wrap() { self.apply_op(StyleOp::FlexWrap(v)); }
        if let Some(v) = oh.flags.align_items() { self.hot.flags.set_align_items(Some(v)); }
        if let Some(v) = oh.flags.align_self() { self.hot.flags.set_align_self(Some(v)); }
        if let Some(v) = oh.flags.align_content() { self.hot.flags.set_align_content(Some(v)); }
        if let Some(v) = oh.flags.justify_content() { self.hot.flags.set_justify_content(Some(v)); }
        if let Some(v) = oh.flags.justify_items() { self.hot.flags.set_justify_items(Some(v)); }
        if let Some(v) = oh.flags.justify_self() { self.hot.flags.set_justify_self(Some(v)); }
        if let Some(v) = oh.flags.overflow_x() { self.hot.flags.set_overflow_x(Some(v)); }
        if let Some(v) = oh.flags.overflow_y() { self.hot.flags.set_overflow_y(Some(v)); }
        if let Some(v) = oh.flags.overscroll_x() { self.hot.flags.set_overscroll_x(Some(v)); }
        if let Some(v) = oh.flags.overscroll_y() { self.hot.flags.set_overscroll_y(Some(v)); }
        if let Some(v) = oh.flags.position() { self.hot.flags.set_position(Some(v)); }
        if let Some(v) = oh.flags.float() { self.hot.flags.set_float(Some(v)); }
        if let Some(v) = oh.flags.clear() { self.hot.flags.set_clear(Some(v)); }
        if let Some(v) = oh.flags.object_fit() { self.hot.flags.set_object_fit(Some(v)); }
        if let Some(v) = oh.flags.object_position() { self.hot.flags.set_object_position(Some(v)); }
        if let Some(v) = oh.flags.font_family() { self.hot.flags.set_font_family(Some(v)); }
        if let Some(v) = oh.flags.font_weight() { self.hot.flags.set_font_weight(Some(v)); }
        if let Some(v) = oh.flags.text_align() { self.hot.flags.set_text_align(Some(v)); }
        if let Some(v) = oh.flags.box_decoration_break() { self.hot.flags.set_box_decoration_break(Some(v)); }
        if let Some(v) = oh.flags.shadow() { self.hot.flags.set_shadow(Some(v)); }
        if oh.flags.whitespace_nowrap() { self.hot.flags.set_whitespace_nowrap(true); }
        if oh.flags.truncate() { self.hot.flags.set_truncate(true); }
        if oh.flags.display_flex() { self.hot.flags.set_display_flex(true); }
        if oh.flags.display_grid() { self.hot.flags.set_display_grid(true); }

        if let Some(oc) = other.cold() {
            let c = self.cold.make_mut();
            if oc.min_width.is_some() { c.min_width = oc.min_width; }
            if oc.max_width.is_some() { c.max_width = oc.max_width; }
            if oc.min_height.is_some() { c.min_height = oc.min_height; }
            if oc.max_height.is_some() { c.max_height = oc.max_height; }
            if oc.aspect_ratio.is_some() { c.aspect_ratio = oc.aspect_ratio; }
            if oc.columns.is_some() { c.columns = oc.columns; }
            if oc.break_before.is_some() { c.break_before = oc.break_before; }
            if oc.break_after.is_some() { c.break_after = oc.break_after; }
            if oc.break_inside.is_some() { c.break_inside = oc.break_inside; }
            if oc.flex_basis.is_some() { c.flex_basis = oc.flex_basis; }
            if oc.flex_grow.is_some() { c.flex_grow = oc.flex_grow; }
            if oc.flex_shrink.is_some() { c.flex_shrink = oc.flex_shrink; }
            if oc.order.is_some() { c.order = oc.order; }
            if oc.grid_template_columns.is_some() { c.grid_template_columns = oc.grid_template_columns; }
            if oc.grid_template_rows.is_some() { c.grid_template_rows = oc.grid_template_rows; }
            if oc.grid_col_start.is_some() { c.grid_col_start = oc.grid_col_start; }
            if oc.grid_col_end.is_some() { c.grid_col_end = oc.grid_col_end; }
            if oc.grid_row_start.is_some() { c.grid_row_start = oc.grid_row_start; }
            if oc.grid_row_end.is_some() { c.grid_row_end = oc.grid_row_end; }
            if oc.grid_auto_flow.is_some() { c.grid_auto_flow = oc.grid_auto_flow; }
            if oc.grid_auto_columns.is_some() { c.grid_auto_columns = oc.grid_auto_columns; }
            if oc.grid_auto_rows.is_some() { c.grid_auto_rows = oc.grid_auto_rows; }
            if oc.pos_top.is_some() { c.pos_top = oc.pos_top; }
            if oc.pos_right.is_some() { c.pos_right = oc.pos_right; }
            if oc.pos_bottom.is_some() { c.pos_bottom = oc.pos_bottom; }
            if oc.pos_left.is_some() { c.pos_left = oc.pos_left; }
            if oc.z_index.is_some() { c.z_index = oc.z_index; }
            if oc.ring_width.is_some() { c.ring_width = oc.ring_width; }
            if oc.ring_color.is_some() { c.ring_color = oc.ring_color; }
            if oc.divide_x.is_some() { c.divide_x = oc.divide_x; }
            if oc.divide_y.is_some() { c.divide_y = oc.divide_y; }
            if oc.divide_color.is_some() { c.divide_color = oc.divide_color; }
        }

        self.variants.extend_from_slice(other.variants());
        self.recompute_features();
        self
    }

    /// Alias for [`Self::mix`].
    #[inline]
    pub fn merge<'a>(self, other: impl Into<StyleRef<'a>>) -> Self {
        self.mix(other)
    }

    /// Resolves responsive breakpoints (`base -> sm -> md -> lg -> xl`).
    pub fn resolve_for_width(&self, viewport_width: f32) -> ResolvedStyle {
        if !has_context_variants(self.variants.as_slice(), true, false) {
            return self.clone();
        }
        resolve_into_owned(
            &self.hot,
            self.cold.as_ref(),
            self.variants.as_slice(),
            Some(viewport_width),
            None,
        )
    }

    /// Resolves `dark:` overrides according to `is_dark`.
    pub fn resolve_dark(&self, is_dark: bool) -> ResolvedStyle {
        if !has_context_variants(self.variants.as_slice(), false, true) {
            return self.clone();
        }
        resolve_into_owned(
            &self.hot,
            self.cold.as_ref(),
            self.variants.as_slice(),
            None,
            Some(is_dark),
        )
    }

    /// Resolves both responsive breakpoints and `dark:` overrides in one pass.
    pub fn resolve(&self, viewport_width: f32, is_dark: bool) -> ResolvedStyle {
        if !has_context_variants(self.variants.as_slice(), true, true) {
            return self.clone();
        }
        resolve_into_owned(
            &self.hot,
            self.cold.as_ref(),
            self.variants.as_slice(),
            Some(viewport_width),
            Some(is_dark),
        )
    }

    #[inline]
    pub fn has_variants(&self) -> bool {
        !self.variants.is_empty()
    }

    // Convenience forwarding accessors delegating to `StyleRef` (using `get_*` where a fluent builder shares the name)
    #[inline] pub fn pad_top(&self) -> Option<f32> { self.as_style_ref().pad_top() }
    #[inline] pub fn pad_right(&self) -> Option<f32> { self.as_style_ref().pad_right() }
    #[inline] pub fn pad_bottom(&self) -> Option<f32> { self.as_style_ref().pad_bottom() }
    #[inline] pub fn pad_left(&self) -> Option<f32> { self.as_style_ref().pad_left() }
    #[inline] pub fn margin_top(&self) -> Option<f32> { self.as_style_ref().margin_top() }
    #[inline] pub fn margin_right(&self) -> Option<f32> { self.as_style_ref().margin_right() }
    #[inline] pub fn margin_bottom(&self) -> Option<f32> { self.as_style_ref().margin_bottom() }
    #[inline] pub fn margin_left(&self) -> Option<f32> { self.as_style_ref().margin_left() }
    #[inline] pub fn margin_x_auto(&self) -> bool { self.as_style_ref().margin_x_auto() }
    #[inline] pub fn get_gap_x(&self) -> Option<f32> { self.as_style_ref().gap_x() }
    #[inline] pub fn get_gap_y(&self) -> Option<f32> { self.as_style_ref().gap_y() }
    #[inline] pub fn width(&self) -> Option<IssLength> { self.as_style_ref().width() }
    #[inline] pub fn height(&self) -> Option<IssLength> { self.as_style_ref().height() }
    #[inline] pub fn min_width(&self) -> Option<IssLength> { self.as_style_ref().min_width() }
    #[inline] pub fn max_width(&self) -> Option<IssLength> { self.as_style_ref().max_width() }
    #[inline] pub fn min_height(&self) -> Option<IssLength> { self.as_style_ref().min_height() }
    #[inline] pub fn max_height(&self) -> Option<IssLength> { self.as_style_ref().max_height() }
    #[inline] pub fn get_aspect_ratio(&self) -> Option<AspectRatio> { self.as_style_ref().aspect_ratio() }
    #[inline] pub fn get_columns(&self) -> Option<Columns> { self.as_style_ref().columns() }
    #[inline] pub fn box_sizing(&self) -> Option<BoxSizing> { self.as_style_ref().box_sizing() }
    #[inline] pub fn display(&self) -> Option<Display> { self.as_style_ref().display() }
    #[inline] pub fn visibility(&self) -> Option<Visibility> { self.as_style_ref().visibility() }
    #[inline] pub fn isolation(&self) -> Option<Isolation> { self.as_style_ref().isolation() }
    #[inline] pub fn display_flex(&self) -> bool { self.as_style_ref().display_flex() }
    #[inline] pub fn flex_direction(&self) -> Option<FlexDirection> { self.as_style_ref().flex_direction() }
    #[inline] pub fn flex_basis(&self) -> Option<IssLength> { self.as_style_ref().flex_basis() }
    #[inline] pub fn flex_grow(&self) -> Option<f32> { self.as_style_ref().flex_grow() }
    #[inline] pub fn flex_shrink(&self) -> Option<f32> { self.as_style_ref().flex_shrink() }
    #[inline] pub fn display_grid(&self) -> bool { self.as_style_ref().display_grid() }
    #[inline] pub fn grid_template_columns(&self) -> Option<GridTemplate> { self.as_style_ref().grid_template_columns() }
    #[inline] pub fn align_items(&self) -> Option<AlignItems> { self.as_style_ref().align_items() }
    #[inline] pub fn justify_content(&self) -> Option<JustifyContent> { self.as_style_ref().justify_content() }
    #[inline] pub fn overflow_x(&self) -> Option<Overflow> { self.as_style_ref().overflow_x() }
    #[inline] pub fn overflow_y(&self) -> Option<Overflow> { self.as_style_ref().overflow_y() }
    #[inline] pub fn position(&self) -> Option<Position> { self.as_style_ref().position() }
    #[inline] pub fn pos_top(&self) -> Option<IssOffset> { self.as_style_ref().pos_top() }
    #[inline] pub fn pos_right(&self) -> Option<IssOffset> { self.as_style_ref().pos_right() }
    #[inline] pub fn pos_bottom(&self) -> Option<IssOffset> { self.as_style_ref().pos_bottom() }
    #[inline] pub fn pos_left(&self) -> Option<IssOffset> { self.as_style_ref().pos_left() }
    #[inline] pub fn z_index(&self) -> Option<ZIndex> { self.as_style_ref().z_index() }
    #[inline] pub fn get_bg(&self) -> Option<IssColor> { self.as_style_ref().bg() }
    #[inline] pub fn get_opacity(&self) -> Option<f32> { self.as_style_ref().opacity() }
    #[inline] pub fn get_border_color(&self) -> Option<IssColor> { self.as_style_ref().border_color() }
    #[inline] pub fn border_radius(&self) -> Option<[f32; 4]> { self.as_style_ref().border_radius() }
    #[inline] pub fn ring_width(&self) -> Option<f32> { self.as_style_ref().ring_width() }
    #[inline] pub fn get_ring_color(&self) -> Option<IssColor> { self.as_style_ref().ring_color() }
    #[inline] pub fn get_divide_x(&self) -> Option<f32> { self.as_style_ref().divide_x() }
    #[inline] pub fn get_divide_y(&self) -> Option<f32> { self.as_style_ref().divide_y() }
    #[inline] pub fn get_divide_color(&self) -> Option<IssColor> { self.as_style_ref().divide_color() }
    #[inline] pub fn font_size(&self) -> Option<f32> { self.as_style_ref().font_size() }
    #[inline] pub fn resolved_line_height(&self) -> Option<LineHeight> { self.as_style_ref().resolved_line_height() }
    #[inline] pub fn font_weight(&self) -> Option<FontWeight> { self.as_style_ref().font_weight() }
    #[inline] pub fn font_family(&self) -> Option<FontFamily> { self.as_style_ref().font_family() }
    #[inline] pub fn get_text_color(&self) -> Option<IssColor> { self.as_style_ref().text_color() }
    #[inline] pub fn text_align(&self) -> Option<TextAlign> { self.as_style_ref().text_align() }
    #[inline] pub fn is_whitespace_nowrap(&self) -> bool { self.as_style_ref().whitespace_nowrap() }
    #[inline] pub fn is_truncate(&self) -> bool { self.as_style_ref().truncate() }
    #[inline] pub fn shadow(&self) -> Option<ShadowPreset> { self.as_style_ref().shadow() }
    #[inline] pub fn resolved_padding(&self) -> [f32; 4] { self.hot.resolved_padding() }
    #[inline] pub fn has_padding(&self) -> bool { self.hot.has_padding() }
    #[inline] pub fn resolved_margin(&self) -> [f32; 4] { self.hot.resolved_margin() }
    #[inline] pub fn has_margin(&self) -> bool { self.hot.has_margin() }
    #[inline] pub fn resolved_border_widths(&self) -> [f32; 4] { self.hot.resolved_border_widths() }
    #[inline] pub fn has_any_border_width_set(&self) -> bool { self.hot.has_any_border_width_set() }
    #[inline] pub fn has_border(&self) -> bool { self.hot.has_border() }
    #[inline] pub fn uniform_border_width(&self) -> Option<f32> { self.hot.uniform_border_width() }
    #[inline] pub fn resolved_border_radius(&self) -> [f32; 4] { self.hot.resolved_border_radius() }
    #[inline] pub fn has_border_radius(&self) -> bool { self.hot.has_border_radius() }
    #[inline] pub fn is_scrollable(&self) -> bool { self.hot.is_scrollable() }
    #[inline] pub fn is_clipped(&self) -> bool { self.hot.is_clipped() }
    #[inline] pub fn is_hidden(&self) -> bool { self.hot.is_hidden() }
    #[inline] pub fn is_flex_grow(&self) -> bool { self.as_style_ref().is_flex_grow() }
    #[inline] pub fn has_flex_grid_item_meta(&self) -> bool { self.as_style_ref().has_flex_grid_item_meta() }
    #[inline] pub fn state_style(&self, key: VariantKey) -> StateStyle { self.as_style_ref().state_style(key) }
    #[inline] pub fn hover_state(&self) -> StateStyle { self.as_style_ref().hover_state() }
    #[inline] pub fn active_state(&self) -> StateStyle { self.as_style_ref().active_state() }
    #[inline] pub fn focus_state(&self) -> StateStyle { self.as_style_ref().focus_state() }
    #[inline] pub fn disabled_state(&self) -> StateStyle { self.as_style_ref().disabled_state() }
    #[inline] pub fn resolved_bg(&self, state: Option<&StateStyle>) -> Option<IssColor> { self.as_style_ref().resolved_bg(state) }
    #[inline] pub fn resolved_text_color(&self, state: Option<&StateStyle>) -> Option<IssColor> { self.as_style_ref().resolved_text_color(state) }
    #[inline] pub fn resolved_border_color(&self, state: Option<&StateStyle>) -> Option<IssColor> { self.as_style_ref().resolved_border_color(state) }
    #[inline] pub fn resolved_ring_color(&self, state: Option<&StateStyle>) -> IssColor { self.as_style_ref().resolved_ring_color(state) }
    #[inline] pub fn resolved_divide_color(&self) -> IssColor { self.as_style_ref().resolved_divide_color() }
}

// Ladybird-style hard compile-time memory-budget assertions.
const _: () = assert!(core::mem::size_of::<TwStyle>() == 8);
const _: () = assert!(core::mem::size_of::<OptF32>() == 4);
const _: () = assert!(core::mem::size_of::<StyleFlags>() == 12);
const _: () = assert!(core::mem::size_of::<FeatureFlags>() == 4);
const _: () = assert!(core::mem::size_of::<IssLength>() == 8);
const _: () = assert!(core::mem::size_of::<Option<IssLength>>() == 8);
const _: () = assert!(core::mem::size_of::<StyleOp>() <= 16);
const _: () = assert!(core::mem::size_of::<HotStyle>() <= 128);
const _: () = assert!(core::mem::size_of::<IssStyle>() <= 192);
