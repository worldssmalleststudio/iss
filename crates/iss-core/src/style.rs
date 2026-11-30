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

/// Sizing value for width/height/inline-size/block-size/flex-basis utilities (`8 bytes`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum IssLength {
    /// Fixed pixel size (`w-32` -> `128.0`, `w-[180px]` -> `180.0`).
    Px(f32),
    /// `w-full` / `h-full` / `basis-full` (`100%`).
    Full,
    /// `w-auto` / `h-auto` / `basis-auto` (shrink-to-content / auto).
    Auto,
    /// Fractional size (`w-1/2`, `basis-1/3`, `basis-2/3`, `basis-3/4`, `w-5/12`).
    Fraction(u16, u16),
    /// Percentage size (`basis-[40%]` -> `40.0`, `flex-1` basis -> `0.0`).
    Percent(f32),
    /// `w-min` / `h-min` (`min-content`).
    MinContent,
    /// `w-max` / `h-max` (`max-content`).
    MaxContent,
    /// `w-fit` / `h-fit` (`fit-content`).
    FitContent,
    /// `w-screen` (`100vw`) / `h-screen` (`100vh`).
    Screen,
    /// `w-svw` (`100svw`).
    Svw,
    /// `w-lvw` (`100lvw`).
    Lvw,
    /// `w-dvw` (`100dvw`).
    Dvw,
    /// `h-svh` (`100svh`).
    Svh,
    /// `h-lvh` (`100lvh`).
    Lvh,
    /// `h-dvh` (`100dvh`).
    Dvh,
    /// Character-width measure (`max-w-prose` -> `65ch`, `w-[40ch]`).
    Ch(f32),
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

/// Font weight (`font-thin`..`font-black`, arbitrary `font-[550]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontWeight {
    Thin,
    ExtraLight,
    Light,
    Normal,
    Medium,
    Semibold,
    Bold,
    ExtraBold,
    Black,
    Custom(u16),
}

impl FontWeight {
    #[inline]
    pub const fn numeric(self) -> u16 {
        match self {
            Self::Thin => 100,
            Self::ExtraLight => 200,
            Self::Light => 300,
            Self::Normal => 400,
            Self::Medium => 500,
            Self::Semibold => 600,
            Self::Bold => 700,
            Self::ExtraBold => 800,
            Self::Black => 900,
            Self::Custom(w) => w,
        }
    }
}

/// Font family (`font-sans`, `font-serif`, `font-mono`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum FontFamily {
    Sans = 1,
    Mono = 2,
    Serif = 3,
}

/// Font style (`italic`, `not-italic`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum FontStyle {
    Normal = 1,
    Italic = 2,
}

/// Font smoothing (`antialiased`, `subpixel-antialiased`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum FontSmoothing {
    Antialiased = 1,
    Subpixel = 2,
}

/// Font stretch (`font-stretch-*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontStretch {
    UltraCondensed,
    ExtraCondensed,
    Condensed,
    SemiCondensed,
    Normal,
    SemiExpanded,
    Expanded,
    ExtraExpanded,
    UltraExpanded,
    Percent(u16),
}

/// Combinable CSS `font-variant-numeric` bitflags (`normal-nums`, `tabular-nums`, etc.).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(transparent)]
pub struct FontVariantNumeric(pub u16);

impl FontVariantNumeric {
    pub const EMPTY: Self = Self(0);
    pub const NORMAL: Self = Self(1 << 0);
    pub const ORDINAL: Self = Self(1 << 1);
    pub const SLASHED_ZERO: Self = Self(1 << 2);
    pub const LINING_NUMS: Self = Self(1 << 3);
    pub const OLDSTYLE_NUMS: Self = Self(1 << 4);
    pub const PROPORTIONAL_NUMS: Self = Self(1 << 5);
    pub const TABULAR_NUMS: Self = Self(1 << 6);
    pub const DIAGONAL_FRACTIONS: Self = Self(1 << 7);
    pub const STACKED_FRACTIONS: Self = Self(1 << 8);

    #[inline]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    #[inline]
    pub const fn apply(self, flag: Self) -> Self {
        if flag.0 == Self::NORMAL.0 {
            return Self::NORMAL;
        }
        let mut bits = self.0 & !Self::NORMAL.0;
        if flag.0 == Self::LINING_NUMS.0 {
            bits &= !Self::OLDSTYLE_NUMS.0;
        } else if flag.0 == Self::OLDSTYLE_NUMS.0 {
            bits &= !Self::LINING_NUMS.0;
        } else if flag.0 == Self::PROPORTIONAL_NUMS.0 {
            bits &= !Self::TABULAR_NUMS.0;
        } else if flag.0 == Self::TABULAR_NUMS.0 {
            bits &= !Self::PROPORTIONAL_NUMS.0;
        } else if flag.0 == Self::DIAGONAL_FRACTIONS.0 {
            bits &= !Self::STACKED_FRACTIONS.0;
        } else if flag.0 == Self::STACKED_FRACTIONS.0 {
            bits &= !Self::DIAGONAL_FRACTIONS.0;
        }
        Self(bits | flag.0)
    }

    #[inline]
    pub const fn merge(self, other: Self) -> Self {
        if other.0 == 0 {
            return self;
        }
        if other.0 == Self::NORMAL.0 {
            return Self::NORMAL;
        }
        let mut bits = self.0 & !Self::NORMAL.0;
        if (other.0 & Self::LINING_NUMS.0) != 0 {
            bits &= !Self::OLDSTYLE_NUMS.0;
        }
        if (other.0 & Self::OLDSTYLE_NUMS.0) != 0 {
            bits &= !Self::LINING_NUMS.0;
        }
        if (other.0 & Self::PROPORTIONAL_NUMS.0) != 0 {
            bits &= !Self::TABULAR_NUMS.0;
        }
        if (other.0 & Self::TABULAR_NUMS.0) != 0 {
            bits &= !Self::PROPORTIONAL_NUMS.0;
        }
        if (other.0 & Self::DIAGONAL_FRACTIONS.0) != 0 {
            bits &= !Self::STACKED_FRACTIONS.0;
        }
        if (other.0 & Self::STACKED_FRACTIONS.0) != 0 {
            bits &= !Self::DIAGONAL_FRACTIONS.0;
        }
        Self(bits | other.0)
    }
}

/// Letter spacing (`tracking-*`, `-tracking-*`, `tracking-[...]`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LetterSpacing {
    /// Em-relative tracking (`tracking-wide` -> `0.025`).
    Em(f32),
    /// Fixed pixel tracking (`tracking-[2px]` -> `2.0`).
    Px(f32),
}

impl LetterSpacing {
    #[inline]
    pub const fn resolve_px(self, font_size: f32) -> f32 {
        match self {
            Self::Em(e) => e * font_size,
            Self::Px(px) => px,
        }
    }
}

/// Line clamp (`line-clamp-1`..`line-clamp-6`, `line-clamp-none`, `line-clamp-[n]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineClamp {
    None,
    Lines(u16),
}

/// List style type (`list-none`, `list-disc`, `list-decimal`, `list-[...]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ListStyleType {
    None = 1,
    Disc = 2,
    Decimal = 3,
    Custom = 4,
}

/// List style position (`list-inside`, `list-outside`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ListStylePosition {
    Inside = 1,
    Outside = 2,
}

/// List style image (`list-image-none`, `list-image-[...]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ListStyleImage {
    None = 1,
    Custom = 2,
}

/// Text color keyword (`text-inherit`, `text-current`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TextColorKeyword {
    Inherit = 1,
    Current = 2,
}

/// Text decoration line bitflags (`underline`, `overline`, `line-through`, `no-underline`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(transparent)]
pub struct TextDecorationLine(pub u8);

impl TextDecorationLine {
    pub const EMPTY: Self = Self(0);
    pub const NONE: Self = Self(1 << 0);
    pub const UNDERLINE: Self = Self(1 << 1);
    pub const OVERLINE: Self = Self(1 << 2);
    pub const LINE_THROUGH: Self = Self(1 << 3);

    #[inline]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    #[inline]
    pub const fn has_any_line(self) -> bool {
        (self.0 & (Self::UNDERLINE.0 | Self::OVERLINE.0 | Self::LINE_THROUGH.0)) != 0
    }

    #[inline]
    pub const fn apply(self, flag: Self) -> Self {
        if flag.0 == Self::NONE.0 {
            Self::NONE
        } else {
            Self((self.0 & !Self::NONE.0) | flag.0)
        }
    }
}

/// Text decoration color (`decoration-<color>`, `decoration-inherit`, `decoration-current`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecorationColor {
    Color(IssColor),
    Inherit,
    Current,
}

/// Text decoration style (`decoration-solid/double/dotted/dashed/wavy`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TextDecorationStyle {
    Solid = 1,
    Double = 2,
    Dotted = 3,
    Dashed = 4,
    Wavy = 5,
}

/// Text decoration thickness (`decoration-auto/from-font/0/1/2/4/8/[...]`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TextDecorationThickness {
    Auto,
    FromFont,
    Px(f32),
}

/// Text underline offset (`underline-offset-auto/0/1/2/4/8/-*/[...]`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TextUnderlineOffset {
    Auto,
    Px(f32),
}

/// Text transform (`uppercase`, `lowercase`, `capitalize`, `normal-case`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TextTransform {
    None = 1,
    Uppercase = 2,
    Lowercase = 3,
    Capitalize = 4,
}

/// Text overflow (`text-ellipsis`, `text-clip`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TextOverflow {
    Clip = 1,
    Ellipsis = 2,
}

/// Text wrap (`text-wrap`, `text-nowrap`, `text-balance`, `text-pretty`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TextWrap {
    Wrap = 1,
    Nowrap = 2,
    Balance = 3,
    Pretty = 4,
}

/// Vertical alignment (`align-baseline/top/middle/bottom/text-top/text-bottom/sub/super/[...]`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VerticalAlign {
    Baseline,
    Top,
    Middle,
    Bottom,
    TextTop,
    TextBottom,
    Sub,
    Super,
    Px(f32),
}

/// White space mode (`whitespace-normal/nowrap/pre/pre-line/pre-wrap/break-spaces`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum WhiteSpace {
    Normal = 1,
    Nowrap = 2,
    Pre = 3,
    PreLine = 4,
    PreWrap = 5,
    BreakSpaces = 6,
}

/// Word break (`break-normal`, `break-all`, `break-keep`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum WordBreak {
    Normal = 1,
    All = 2,
    Keep = 3,
}

/// Overflow wrap (`wrap-normal`, `wrap-break-word`, `wrap-anywhere`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum OverflowWrap {
    Normal = 1,
    BreakWord = 2,
    Anywhere = 3,
}

/// Hyphens (`hyphens-none`, `hyphens-manual`, `hyphens-auto`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Hyphens {
    None = 1,
    Manual = 2,
    Auto = 3,
}

/// CSS `content` property (`content-none`, `content-['...']`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ContentValue {
    None = 1,
    Text = 2,
}

// --- Section 6: Backgrounds (#90..#97) ---

/// CSS `background-attachment` (`bg-fixed`, `bg-local`, `bg-scroll`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BgAttachment {
    Fixed = 1,
    Local = 2,
    Scroll = 3,
}

/// CSS `background-clip` (`bg-clip-border`, `bg-clip-padding`, `bg-clip-content`, `bg-clip-text`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BgClip {
    Border = 1,
    Padding = 2,
    Content = 3,
    Text = 4,
}

/// CSS `background-origin` (`bg-origin-border`, `bg-origin-padding`, `bg-origin-content`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BgOrigin {
    Border = 1,
    Padding = 2,
    Content = 3,
}

/// CSS `background-color` keyword (`bg-inherit`, `bg-current`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BgColorKeyword {
    Inherit = 1,
    Current = 2,
}

/// Single axis coordinate for `background-position` or gradient center (`%` or `px`, `8 bytes`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BgCoord {
    Percent(f32),
    Px(f32),
}

impl BgCoord {
    /// Resolves CSS `background-position` along an axis of length `area_len` with tile length `tile_len`.
    #[inline]
    pub fn resolve_position(self, area_len: f32, tile_len: f32) -> f32 {
        match self {
            Self::Percent(p) => (area_len - tile_len) * (p / 100.0),
            Self::Px(px) => px,
        }
    }

    /// Resolves CSS gradient origin (`at <x> <y>`) along a box axis of length `axis_len`.
    #[inline]
    pub fn resolve_origin(self, axis_len: f32) -> f32 {
        match self {
            Self::Percent(p) => axis_len * (p / 100.0),
            Self::Px(px) => px,
        }
    }
}

/// Named 9-point `background-position` presets (`bg-top-left`..`bg-bottom-right`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BgPositionPreset {
    TopLeft = 1,
    Top = 2,
    TopRight = 3,
    Left = 4,
    Center = 5,
    Right = 6,
    BottomLeft = 7,
    Bottom = 8,
    BottomRight = 9,
}

impl BgPositionPreset {
    #[inline]
    pub const fn to_coords(self) -> (BgCoord, BgCoord) {
        match self {
            Self::TopLeft => (BgCoord::Percent(0.0), BgCoord::Percent(0.0)),
            Self::Top => (BgCoord::Percent(50.0), BgCoord::Percent(0.0)),
            Self::TopRight => (BgCoord::Percent(100.0), BgCoord::Percent(0.0)),
            Self::Left => (BgCoord::Percent(0.0), BgCoord::Percent(50.0)),
            Self::Center => (BgCoord::Percent(50.0), BgCoord::Percent(50.0)),
            Self::Right => (BgCoord::Percent(100.0), BgCoord::Percent(50.0)),
            Self::BottomLeft => (BgCoord::Percent(0.0), BgCoord::Percent(100.0)),
            Self::Bottom => (BgCoord::Percent(50.0), BgCoord::Percent(100.0)),
            Self::BottomRight => (BgCoord::Percent(100.0), BgCoord::Percent(100.0)),
        }
    }
}

/// CSS `background-repeat` (`bg-repeat`, `bg-no-repeat`, `bg-repeat-x`, `bg-repeat-y`, `bg-repeat-space`, `bg-repeat-round`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BgRepeat {
    Repeat = 1,
    NoRepeat = 2,
    RepeatX = 3,
    RepeatY = 4,
    Space = 5,
    Round = 6,
}

/// Single axis dimension for arbitrary `bg-size-[w_h]` (`8 bytes`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BgSizeDim {
    Auto,
    Percent(f32),
    Px(f32),
}

/// Preset keyword for `background-size` (`bg-auto`, `bg-cover`, `bg-contain`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BgSizePreset {
    Auto = 1,
    Cover = 2,
    Contain = 3,
}

/// Complete CSS `background-size` value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BgSize {
    Auto,
    Cover,
    Contain,
    Custom(BgSizeDim, BgSizeDim),
}

/// Named directional linear gradient (`bg-linear-to-t`..`bg-linear-to-tl` & v3 `bg-gradient-to-*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum GradientDirection {
    ToT = 1,
    ToTr = 2,
    ToR = 3,
    ToBr = 4,
    ToB = 5,
    ToBl = 6,
    ToL = 7,
    ToTl = 8,
}

impl GradientDirection {
    #[inline]
    pub const fn to_css(self) -> &'static str {
        match self {
            Self::ToT => "to top",
            Self::ToTr => "to top right",
            Self::ToR => "to right",
            Self::ToBr => "to bottom right",
            Self::ToB => "to bottom",
            Self::ToBl => "to bottom left",
            Self::ToL => "to left",
            Self::ToTl => "to top left",
        }
    }
}

/// Radial gradient shape (`ellipse` default, or `circle`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum RadialShape {
    Ellipse = 1,
    Circle = 2,
}

/// Radial gradient extent keyword (`farthest-corner` default, `closest-side`, `farthest-side`, `closest-corner`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum RadialExtent {
    ClosestSide = 1,
    FarthestSide = 2,
    ClosestCorner = 3,
    FarthestCorner = 4,
}

/// CSS Color 4 gradient interpolation color space & hue mode
/// (`/oklab`, `/srgb`, `/oklch`, `/hsl`, `/longer`, `/shorter`, `/increasing`, `/decreasing`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum GradientInterp {
    Oklab = 1,
    Oklch = 2,
    Srgb = 3,
    Hsl = 4,
    OklchLonger = 5,
    OklchShorter = 6,
    HslLonger = 7,
    HslShorter = 8,
    OklchIncreasing = 9,
    OklchDecreasing = 10,
    HslIncreasing = 11,
    HslDecreasing = 12,
}

impl GradientInterp {
    #[inline]
    pub const fn to_css(self) -> &'static str {
        match self {
            Self::Oklab => "in oklab",
            Self::Oklch => "in oklch",
            Self::Srgb => "in srgb",
            Self::Hsl => "in hsl",
            Self::OklchLonger => "in oklch longer hue",
            Self::OklchShorter => "in oklch shorter hue",
            Self::HslLonger => "in hsl longer hue",
            Self::HslShorter => "in hsl shorter hue",
            Self::OklchIncreasing => "in oklch increasing hue",
            Self::OklchDecreasing => "in oklch decreasing hue",
            Self::HslIncreasing => "in hsl increasing hue",
            Self::HslDecreasing => "in hsl decreasing hue",
        }
    }
}

/// Active `background-image` kind inside [`ColdBackground`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BgImageKind {
    None = 1,
    LinearDir = 2,
    LinearAngle = 3,
    Radial = 4,
    Conic = 5,
    Arbitrary = 6,
}

// --- Section 7: Borders & Outlines (#98..#105) ---

/// CSS `border-style` (`border-solid`, `border-dashed`, `border-dotted`, `border-double`, `border-hidden`, `border-none`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BorderStyle {
    Solid = 1,
    Dashed = 2,
    Dotted = 3,
    Double = 4,
    Hidden = 5,
    None = 6,
}

/// CSS `outline-style` (`outline-solid`, `outline-dashed`, `outline-dotted`, `outline-double`, `outline-none`, `outline-hidden`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum OutlineStyle {
    Solid = 1,
    Dashed = 2,
    Dotted = 3,
    Double = 4,
    None = 5,
    Hidden = 6,
}

/// CSS `outline-color` (`outline-<color>`, `outline-inherit`, `outline-current`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutlineColor {
    Color(IssColor),
    Inherit,
    Current,
}

/// CSS `border-color` / `divide-color` keyword (`inherit`, `currentColor`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BorderColorKeyword {
    Inherit = 1,
    Current = 2,
}

/// Slot selector for compact cold string payloads inside [`ColdTextStrings`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TextStrSlot {
    FontFamilyCustom = 0,
    FontFeatureSettings = 1,
    ListStyleTypeCustom = 2,
    ListStyleImage = 3,
    Content = 4,
    MaskImageCustom = 5,
    FilterCustom = 6,
    BackdropFilterCustom = 7,
    BgImageCustom = 8,
    TransformCustom = 9,
    TransitionPropertyCustom = 10,
    DurationCustom = 11,
    EaseCustom = 12,
    DelayCustom = 13,
    AnimationCustom = 14,
    AccentColorCustom = 15,
    CaretColorCustom = 16,
    CursorCustom = 17,
    ScrollbarColorCustom = 18,
    WillChangeCustom = 19,
}

impl TextStrSlot {
    pub const ALL: [Self; 20] = [
        Self::FontFamilyCustom,
        Self::FontFeatureSettings,
        Self::ListStyleTypeCustom,
        Self::ListStyleImage,
        Self::Content,
        Self::MaskImageCustom,
        Self::FilterCustom,
        Self::BackdropFilterCustom,
        Self::BgImageCustom,
        Self::TransformCustom,
        Self::TransitionPropertyCustom,
        Self::DurationCustom,
        Self::EaseCustom,
        Self::DelayCustom,
        Self::AnimationCustom,
        Self::AccentColorCustom,
        Self::CaretColorCustom,
        Self::CursorCustom,
        Self::ScrollbarColorCustom,
        Self::WillChangeCustom,
    ];
}

/// Fixed-capacity `Copy` & `const`-constructible inline UTF-8 string stored inside [`ColdTypography`].
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct InlineStr<const N: usize> {
    pub bytes: [u8; N],
    pub len: u8,
}

impl<const N: usize> InlineStr<N> {
    pub const EMPTY: Self = Self {
        bytes: [0; N],
        len: 0,
    };

    pub const fn from_str(s: &str) -> Self {
        let mut out = Self::EMPTY;
        let src = s.as_bytes();
        let cap = if src.len() > N { N } else { src.len() };
        let mut i = 0;
        while i < cap {
            out.bytes[i] = src[i];
            i += 1;
        }
        out.len = cap as u8;
        out
    }

    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[inline]
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len as usize]).unwrap_or("")
    }

    #[inline]
    pub fn clear(&mut self) {
        self.bytes = [0; N];
        self.len = 0;
    }

    pub fn push_bytes(&mut self, src: &[u8]) {
        let start = self.len as usize;
        let avail = N.saturating_sub(start);
        let take = src.len().min(avail);
        let mut i = 0;
        while i < take {
            self.bytes[start + i] = src[i];
            i += 1;
        }
        self.len = (start + take) as u8;
    }
}

impl<const N: usize> Default for InlineStr<N> {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl<const N: usize> core::fmt::Debug for InlineStr<N> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{:?}", self.as_str())
    }
}

/// Line-height value (`leading-*` or paired Tailwind v4 `text-*` default).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineHeight {
    /// Relative multiplier (`leading-none` -> `1.0`, `leading-normal` -> `1.5`).
    Relative(f32),
    /// Absolute pixel height (`text-sm` -> `20.0`, `leading-6` -> `24.0`, `leading-[20px]`).
    Absolute(f32),
}

/// Horizontal text alignment (`text-left`, `text-center`, `text-right`, `text-justify`, `text-start`, `text-end`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TextAlign {
    Left = 1,
    Center = 2,
    Right = 3,
    Justify = 4,
    Start = 5,
    End = 6,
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

/// Tailwind CSS v4 responsive breakpoints (`sm`, `md`, `lg`, `xl`, `2xl`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Breakpoint {
    Base,
    Sm,
    Md,
    Lg,
    Xl,
    Xxl,
}

impl Breakpoint {
    pub const SM_PX: f32 = 640.0;
    pub const MD_PX: f32 = 768.0;
    pub const LG_PX: f32 = 1024.0;
    pub const XL_PX: f32 = 1280.0;
    pub const XXL_PX: f32 = 1536.0;

    #[inline]
    pub fn from_width(viewport_width: f32) -> Self {
        if viewport_width >= Self::XXL_PX {
            Self::Xxl
        } else if viewport_width >= Self::XL_PX {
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

/// Tailwind v4 outer box-shadow scale (`shadow-2xs`..`shadow-2xl`, `shadow-none`, `shadow-[...]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ShadowPreset {
    None = 1,
    TwoXs = 2,
    Xs = 3,
    Sm = 4,
    Md = 5,
    Lg = 6,
    Xl = 7,
    TwoXl = 8,
    Custom = 9,
}

impl ShadowPreset {
    pub const fn to_iced_params(self) -> (f32, f32, f32, f32) {
        match self {
            Self::None | Self::Custom => (0.0, 0.0, 0.0, 0.0),
            Self::TwoXs => (0.0, 1.0, 0.0, 0.05),
            Self::Xs => (0.0, 1.0, 2.0, 0.05),
            Self::Sm => (0.0, 1.0, 3.0, 0.10),
            // Tailwind v4 `shadow-md` stacks two negative-spread layers whose combined peak alpha
            // directly under the bottom border edge is ~0.12; `iced_tiny_skia`'s native `Quad.shadow`
            // clamps SDF distance >= 0 (max alpha = `0.5 * a`) and evaluates at pixel corner (+0.5px X),
            // so `(-0.5, 2.0, 5.5, 0.172)` matches all four edges while keeping `FeatureFlags::NONE`.
            Self::Md => (-0.5, 2.0, 5.5, 0.172),
            Self::Lg => (0.0, 10.0, 15.0, 0.10),
            Self::Xl => (0.0, 20.0, 25.0, 0.10),
            Self::TwoXl => (0.0, 25.0, 50.0, 0.25),
        }
    }

    /// Exact Tailwind CSS v4 drop shadow layers `(offset_x, offset_y, blur, spread, default_alpha)`.
    pub const fn layers(self) -> &'static [(f32, f32, f32, f32, f32)] {
        match self {
            Self::None | Self::Custom => &[],
            Self::TwoXs => &[(0.0, 1.0, 0.0, 0.0, 0.05)],
            Self::Xs => &[(0.0, 1.0, 2.0, 0.0, 0.05)],
            Self::Sm => &[(0.0, 1.0, 3.0, 0.0, 0.10), (0.0, 1.0, 2.0, -1.0, 0.10)],
            Self::Md => &[(0.0, 4.0, 6.0, -1.0, 0.10), (0.0, 2.0, 4.0, -2.0, 0.10)],
            Self::Lg => &[(0.0, 10.0, 15.0, -3.0, 0.10), (0.0, 4.0, 6.0, -4.0, 0.10)],
            Self::Xl => &[(0.0, 20.0, 25.0, -5.0, 0.10), (0.0, 8.0, 10.0, -6.0, 0.10)],
            Self::TwoXl => &[(0.0, 25.0, 50.0, -12.0, 0.25)],
        }
    }

    pub const fn to_css(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::TwoXs => "0 1px rgb(0 0 0 / 0.05)",
            Self::Xs => "0 1px 2px 0 rgb(0 0 0 / 0.05)",
            Self::Sm => "0 1px 3px 0 rgb(0 0 0 / 0.1), 0 1px 2px -1px rgb(0 0 0 / 0.1)",
            Self::Md => "0 4px 6px -1px rgb(0 0 0 / 0.1), 0 2px 4px -2px rgb(0 0 0 / 0.1)",
            Self::Lg => "0 10px 15px -3px rgb(0 0 0 / 0.1), 0 4px 6px -4px rgb(0 0 0 / 0.1)",
            Self::Xl => "0 20px 25px -5px rgb(0 0 0 / 0.1), 0 8px 10px -6px rgb(0 0 0 / 0.1)",
            Self::TwoXl => "0 25px 50px -12px rgb(0 0 0 / 0.25)",
            Self::Custom => "none",
        }
    }
}

// --- Section 8: Effects (#106..#119) ---

/// Compact 12-byte arbitrary shadow layer (`dx, dy, blur, spread` in 1/16 px fixed-point + `IssColor`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompactShadow {
    pub dx_q: i16,
    pub dy_q: i16,
    pub blur_q: i16,
    pub spread_q: i16,
    pub color: IssColor,
}

impl CompactShadow {
    pub const ZERO: Self = Self {
        dx_q: 0,
        dy_q: 0,
        blur_q: 0,
        spread_q: 0,
        color: IssColor::TRANSPARENT,
    };

    #[inline]
    pub fn from_px(dx: f32, dy: f32, blur: f32, spread: f32, color: IssColor) -> Self {
        let q = |v: f32| (v * 16.0).round().clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16;
        Self {
            dx_q: q(dx),
            dy_q: q(dy),
            blur_q: q(blur.max(0.0)),
            spread_q: q(spread),
            color,
        }
    }

    #[inline]
    pub const fn dx(self) -> f32 {
        (self.dx_q as f32) / 16.0
    }

    #[inline]
    pub const fn dy(self) -> f32 {
        (self.dy_q as f32) / 16.0
    }

    #[inline]
    pub const fn blur(self) -> f32 {
        (self.blur_q as f32) / 16.0
    }

    #[inline]
    pub const fn spread(self) -> f32 {
        (self.spread_q as f32) / 16.0
    }
}

/// Color or CSS keyword for `shadow-*`, `inset-shadow-*`, `text-shadow-*`, `ring-*`, and `inset-ring-*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShadowColor {
    Color(IssColor),
    Inherit,
    Current,
    Initial,
}

/// Tailwind v4 inset box-shadow scale (`inset-shadow-2xs`, `inset-shadow-xs`, `inset-shadow-sm`, `inset-shadow-none`, `inset-shadow-[...]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum InsetShadowPreset {
    None = 1,
    TwoXs = 2,
    Xs = 3,
    Sm = 4,
    Custom = 5,
}

impl InsetShadowPreset {
    /// Exact Tailwind CSS v4 inset shadow layers `(offset_x, offset_y, blur, spread, default_alpha)`.
    pub const fn layers(self) -> &'static [(f32, f32, f32, f32, f32)] {
        match self {
            Self::None | Self::Custom => &[],
            Self::TwoXs => &[(0.0, 1.0, 0.0, 0.0, 0.05)],
            Self::Xs => &[(0.0, 1.0, 1.0, 0.0, 0.05)],
            Self::Sm => &[(0.0, 2.0, 4.0, 0.0, 0.05)],
        }
    }
}

/// Tailwind v4.1 text-shadow scale (`text-shadow-2xs`..`text-shadow-lg`, `text-shadow-none`, `text-shadow-[...]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TextShadowPreset {
    None = 1,
    TwoXs = 2,
    Xs = 3,
    Sm = 4,
    Md = 5,
    Lg = 6,
    Custom = 7,
}

impl TextShadowPreset {
    /// Exact Tailwind CSS v4.1 text shadow layers `(offset_x, offset_y, blur, default_alpha)`.
    pub const fn layers(self) -> &'static [(f32, f32, f32, f32)] {
        match self {
            Self::None | Self::Custom => &[],
            Self::TwoXs => &[(0.0, 1.0, 0.0, 0.15)],
            Self::Xs => &[(0.0, 1.0, 1.0, 0.20)],
            Self::Sm => &[
                (0.0, 1.0, 0.0, 0.075),
                (0.0, 1.0, 1.0, 0.075),
                (0.0, 2.0, 2.0, 0.075),
            ],
            Self::Md => &[
                (0.0, 1.0, 1.0, 0.10),
                (0.0, 1.0, 2.0, 0.10),
                (0.0, 2.0, 4.0, 0.10),
            ],
            Self::Lg => &[
                (0.0, 1.0, 2.0, 0.10),
                (0.0, 3.0, 2.0, 0.10),
                (0.0, 4.0, 8.0, 0.10),
            ],
        }
    }
}

/// Tailwind CSS v4 drop-shadow scale (`drop-shadow-xs`..`drop-shadow-2xl`, `drop-shadow-none`, `drop-shadow-[...]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum DropShadowPreset {
    None = 1,
    Xs = 2,
    Sm = 3,
    Md = 4,
    Lg = 5,
    Xl = 6,
    TwoXl = 7,
    Custom = 8,
}

impl DropShadowPreset {
    /// Exact Tailwind CSS v4 `--drop-shadow-*` tuple `(offset_x, offset_y, blur_radius, default_alpha)`.
    pub const fn layer(self) -> Option<(f32, f32, f32, f32)> {
        match self {
            Self::None | Self::Custom => None,
            Self::Xs => Some((0.0, 1.0, 1.0, 0.05)),
            Self::Sm => Some((0.0, 1.0, 2.0, 0.15)),
            Self::Md => Some((0.0, 3.0, 3.0, 0.12)),
            Self::Lg => Some((0.0, 4.0, 4.0, 0.15)),
            Self::Xl => Some((0.0, 9.0, 7.0, 0.10)),
            Self::TwoXl => Some((0.0, 25.0, 25.0, 0.15)),
        }
    }
}

/// CSS `mix-blend-mode` (all 18 Tailwind CSS v4 utilities).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MixBlendMode {
    Normal = 1,
    Multiply = 2,
    Screen = 3,
    Overlay = 4,
    Darken = 5,
    Lighten = 6,
    ColorDodge = 7,
    ColorBurn = 8,
    HardLight = 9,
    SoftLight = 10,
    Difference = 11,
    Exclusion = 12,
    Hue = 13,
    Saturation = 14,
    Color = 15,
    Luminosity = 16,
    PlusDarker = 17,
    PlusLighter = 18,
}

impl MixBlendMode {
    #[inline]
    pub const fn to_css(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Multiply => "multiply",
            Self::Screen => "screen",
            Self::Overlay => "overlay",
            Self::Darken => "darken",
            Self::Lighten => "lighten",
            Self::ColorDodge => "color-dodge",
            Self::ColorBurn => "color-burn",
            Self::HardLight => "hard-light",
            Self::SoftLight => "soft-light",
            Self::Difference => "difference",
            Self::Exclusion => "exclusion",
            Self::Hue => "hue",
            Self::Saturation => "saturation",
            Self::Color => "color",
            Self::Luminosity => "luminosity",
            Self::PlusDarker => "plus-darker",
            Self::PlusLighter => "plus-lighter",
        }
    }
}

/// CSS `background-blend-mode` (all 16 Tailwind CSS v4 utilities).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BgBlendMode {
    Normal = 1,
    Multiply = 2,
    Screen = 3,
    Overlay = 4,
    Darken = 5,
    Lighten = 6,
    ColorDodge = 7,
    ColorBurn = 8,
    HardLight = 9,
    SoftLight = 10,
    Difference = 11,
    Exclusion = 12,
    Hue = 13,
    Saturation = 14,
    Color = 15,
    Luminosity = 16,
}

impl BgBlendMode {
    #[inline]
    pub const fn to_css(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Multiply => "multiply",
            Self::Screen => "screen",
            Self::Overlay => "overlay",
            Self::Darken => "darken",
            Self::Lighten => "lighten",
            Self::ColorDodge => "color-dodge",
            Self::ColorBurn => "color-burn",
            Self::HardLight => "hard-light",
            Self::SoftLight => "soft-light",
            Self::Difference => "difference",
            Self::Exclusion => "exclusion",
            Self::Hue => "hue",
            Self::Saturation => "saturation",
            Self::Color => "color",
            Self::Luminosity => "luminosity",
        }
    }
}

/// CSS `mask-clip` (#111).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MaskClip {
    Border = 1,
    Padding = 2,
    Content = 3,
    Fill = 4,
    Stroke = 5,
    View = 6,
    NoClip = 7,
}

impl MaskClip {
    #[inline]
    pub const fn to_css(self) -> &'static str {
        match self {
            Self::Border => "border-box",
            Self::Padding => "padding-box",
            Self::Content => "content-box",
            Self::Fill => "fill-box",
            Self::Stroke => "stroke-box",
            Self::View => "view-box",
            Self::NoClip => "no-clip",
        }
    }
}

/// CSS `mask-composite` (#112).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MaskComposite {
    Add = 1,
    Subtract = 2,
    Intersect = 3,
    Exclude = 4,
}

impl MaskComposite {
    #[inline]
    pub const fn to_css(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Subtract => "subtract",
            Self::Intersect => "intersect",
            Self::Exclude => "exclude",
        }
    }
}

/// CSS `mask-mode` (#114).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MaskMode {
    Alpha = 1,
    Luminance = 2,
    MatchSource = 3,
}

impl MaskMode {
    #[inline]
    pub const fn to_css(self) -> &'static str {
        match self {
            Self::Alpha => "alpha",
            Self::Luminance => "luminance",
            Self::MatchSource => "match-source",
        }
    }
}

/// CSS `mask-origin` (#115).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MaskOrigin {
    Border = 1,
    Padding = 2,
    Content = 3,
    Fill = 4,
    Stroke = 5,
    View = 6,
}

impl MaskOrigin {
    #[inline]
    pub const fn to_css(self) -> &'static str {
        match self {
            Self::Border => "border-box",
            Self::Padding => "padding-box",
            Self::Content => "content-box",
            Self::Fill => "fill-box",
            Self::Stroke => "stroke-box",
            Self::View => "view-box",
        }
    }
}

/// CSS `mask-repeat` (#117).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MaskRepeat {
    Repeat = 1,
    NoRepeat = 2,
    RepeatX = 3,
    RepeatY = 4,
    Space = 5,
    Round = 6,
}

impl MaskRepeat {
    #[inline]
    pub const fn to_css(self) -> &'static str {
        match self {
            Self::Repeat => "repeat",
            Self::NoRepeat => "no-repeat",
            Self::RepeatX => "repeat-x",
            Self::RepeatY => "repeat-y",
            Self::Space => "space",
            Self::Round => "round",
        }
    }
}

/// CSS `mask-type` (#119).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MaskType {
    Alpha = 1,
    Luminance = 2,
}

impl MaskType {
    #[inline]
    pub const fn to_css(self) -> &'static str {
        match self {
            Self::Alpha => "alpha",
            Self::Luminance => "luminance",
        }
    }
}

/// Compact 12-byte stop pair for one Tailwind v4.1 mask layer (`top`, `right`, `bottom`, `left`, `linear`, `radial`, `conic`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaskStops {
    pub from_color: IssColor,
    pub to_color: IssColor,
    /// Fixed-point 1/16 value (`i16::MIN` = unset; unit bit lives in `ColdEffects::mask_stop_units`).
    pub from_pos_q: i16,
    /// Fixed-point 1/16 value (`i16::MIN` = unset; unit bit lives in `ColdEffects::mask_stop_units`).
    pub to_pos_q: i16,
}

impl MaskStops {
    pub const UNSET_POS: i16 = i16::MIN;
    pub const EMPTY: Self = Self {
        from_color: IssColor::BLACK,
        to_color: IssColor::TRANSPARENT,
        from_pos_q: Self::UNSET_POS,
        to_pos_q: Self::UNSET_POS,
    };

    #[inline]
    pub fn encode_pos(v: f32) -> i16 {
        let q = (v * 16.0).round().clamp(f32::from(i16::MIN + 1), f32::from(i16::MAX)) as i16;
        if q == Self::UNSET_POS { i16::MIN + 1 } else { q }
    }

    #[inline]
    pub const fn decode_pos(q: i16) -> Option<f32> {
        if q == Self::UNSET_POS {
            None
        } else {
            Some((q as f32) / 16.0)
        }
    }
}

/// Default ring color when `ring` is specified without `ring-<color>` (`blue-500/50`).
pub const DEFAULT_RING_COLOR: IssColor = IssColor::rgba(59, 130, 246, 128);

/// Default border/divider color matching Tailwind v4 (`gray-200`: `#e5e7eb`).
pub const DEFAULT_BORDER_COLOR: IssColor = IssColor::rgba(229, 231, 235, 255);

/// Encodes paired Tailwind v4 `text-*` default line-height into a 4-bit index (`0..=8`).
/// `1..=7` = absolute px (`16, 20, 24, 28, 32, 36, 40`), `8` = relative `1.0` (`text-5xl`..`text-9xl`).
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
            } else if b == 40.0_f32.to_bits() {
                7
            } else if b == (-1.0_f32).to_bits() {
                8
            } else {
                0
            }
        }
    }
}

/// Decodes a 4-bit paired line-height index back into a [`LineHeight`].
#[inline]
pub const fn decode_paired_line_height_value(idx: u8) -> Option<LineHeight> {
    match idx {
        1 => Some(LineHeight::Absolute(16.0)),
        2 => Some(LineHeight::Absolute(20.0)),
        3 => Some(LineHeight::Absolute(24.0)),
        4 => Some(LineHeight::Absolute(28.0)),
        5 => Some(LineHeight::Absolute(32.0)),
        6 => Some(LineHeight::Absolute(36.0)),
        7 => Some(LineHeight::Absolute(40.0)),
        8 => Some(LineHeight::Relative(1.0)),
        _ => None,
    }
}

/// Decodes a 4-bit paired line-height index back into absolute pixels (for legacy callers).
#[inline]
pub const fn decode_paired_line_height(idx: u8) -> Option<f32> {
    match idx {
        1 => Some(16.0),
        2 => Some(20.0),
        3 => Some(24.0),
        4 => Some(28.0),
        5 => Some(32.0),
        6 => Some(36.0),
        7 => Some(40.0),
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

    /// Total number of active flag bits across `w0` (26b) + `w1` (19b) + `w2` (26b).
    pub const USED_BITS: u32 = 26 + 19 + 26;
    /// Free headroom bits remaining inside the 12-byte (`96-bit`) `StyleFlags` block.
    pub const FREE_BITS: u32 = 96 - Self::USED_BITS;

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

    // --- Word 0 layout (26 bits used, 6 spare) ---
    // 0..4   (4b): display
    // 4..7   (3b): flex_direction
    // 7..9   (2b): flex_wrap
    // 9..12  (3b): align_items
    // 12..15 (3b): align_self
    // 15..19 (4b): align_content
    // 19..23 (4b): justify_content
    // 23..26 (3b): justify_items
    // 26..32 (6b): spare headroom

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
    pub const fn flex_direction(self) -> Option<FlexDirection> {
        match Self::get_u32(self.w0, 4, 0x7) {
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
        self.w0 = Self::set_u32(self.w0, 4, 0x7, code);
    }

    #[inline]
    pub const fn flex_wrap(self) -> Option<FlexWrap> {
        match Self::get_u32(self.w0, 7, 0x3) {
            1 => Some(FlexWrap::Nowrap),
            2 => Some(FlexWrap::Wrap),
            3 => Some(FlexWrap::WrapReverse),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_flex_wrap(&mut self, v: Option<FlexWrap>) {
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w0 = Self::set_u32(self.w0, 7, 0x3, code);
    }

    #[inline]
    pub const fn align_items(self) -> Option<AlignItems> {
        match Self::get_u32(self.w0, 9, 0x7) {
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
        self.w0 = Self::set_u32(self.w0, 9, 0x7, code);
    }

    #[inline]
    pub const fn align_self(self) -> Option<AlignSelf> {
        match Self::get_u32(self.w0, 12, 0x7) {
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
        self.w0 = Self::set_u32(self.w0, 12, 0x7, code);
    }

    #[inline]
    pub const fn align_content(self) -> Option<AlignContent> {
        match Self::get_u32(self.w0, 15, 0xF) {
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
        self.w0 = Self::set_u32(self.w0, 15, 0xF, code);
    }

    #[inline]
    pub const fn justify_content(self) -> Option<JustifyContent> {
        match Self::get_u32(self.w0, 19, 0xF) {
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
        self.w0 = Self::set_u32(self.w0, 19, 0xF, code);
    }

    #[inline]
    pub const fn justify_items(self) -> Option<JustifyItems> {
        match Self::get_u32(self.w0, 23, 0x7) {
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
        self.w0 = Self::set_u32(self.w0, 23, 0x7, code);
    }

    // --- Word 1 layout (19 bits used, 13 spare) ---
    // 0..3   (3b): justify_self
    // 3..6   (3b): overflow_x
    // 6..9   (3b): overflow_y
    // 9..12  (3b): position
    // 12..14 (2b): font_family
    // 14     (1b): line_height_is_relative
    // 15..19 (4b): shadow (1..=9)
    // 19..32 (13b): spare headroom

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
    pub const fn position(self) -> Option<Position> {
        match Self::get_u32(self.w1, 9, 0x7) {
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
        self.w1 = Self::set_u32(self.w1, 9, 0x7, code);
    }

    #[inline]
    pub const fn font_family(self) -> Option<FontFamily> {
        match Self::get_u32(self.w1, 12, 0x3) {
            1 => Some(FontFamily::Sans),
            2 => Some(FontFamily::Mono),
            3 => Some(FontFamily::Serif),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_font_family(&mut self, v: Option<FontFamily>) {
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w1 = Self::set_u32(self.w1, 12, 0x3, code);
    }

    #[inline]
    pub const fn line_height_is_relative(self) -> bool {
        ((self.w1 >> 14) & 1) != 0
    }
    #[inline]
    pub const fn set_line_height_is_relative(&mut self, rel: bool) {
        self.w1 = Self::set_u32(self.w1, 14, 1, rel as u8);
    }

    // --- Word 2 layout (26 bits used, 6 spare) ---
    // 0..4   (4b): font_weight_code (0=None, 1..=9=Thin..Black, 10=Custom)
    // 4..7   (3b): text_align (1..=6)
    // 7..10  (3b): spare (formerly 3-bit shadow, moved to w1[15..19])
    // 10..14 (4b): paired_line_height_idx (0..=8)
    // 14..17 (3b): white_space (1..=6)
    // 17..19 (2b): font_style (1=Normal, 2=Italic)
    // 19..23 (4b): margin_auto_mask (bit0=top, bit1=right, bit2=bottom, bit3=left)
    // 23     (1b): truncate
    // 24     (1b): display_flex
    // 25     (1b): display_grid
    // 26     (1b): has_bg
    // 27     (1b): has_border_color
    // 28     (1b): has_text_color
    // 29..32 (3b): spare headroom

    #[inline]
    pub const fn font_weight_code(self) -> u8 {
        Self::get_u32(self.w2, 0, 0xF)
    }
    #[inline]
    pub const fn set_font_weight_code(&mut self, code: u8) {
        self.w2 = Self::set_u32(self.w2, 0, 0xF, code);
    }

    #[inline]
    pub const fn font_weight(self) -> Option<FontWeight> {
        match Self::get_u32(self.w2, 0, 0xF) {
            1 => Some(FontWeight::Thin),
            2 => Some(FontWeight::ExtraLight),
            3 => Some(FontWeight::Light),
            4 => Some(FontWeight::Normal),
            5 => Some(FontWeight::Medium),
            6 => Some(FontWeight::Semibold),
            7 => Some(FontWeight::Bold),
            8 => Some(FontWeight::ExtraBold),
            9 => Some(FontWeight::Black),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_font_weight(&mut self, v: Option<FontWeight>) {
        let code = match v {
            None => 0,
            Some(FontWeight::Thin) => 1,
            Some(FontWeight::ExtraLight) => 2,
            Some(FontWeight::Light) => 3,
            Some(FontWeight::Normal) => 4,
            Some(FontWeight::Medium) => 5,
            Some(FontWeight::Semibold) => 6,
            Some(FontWeight::Bold) => 7,
            Some(FontWeight::ExtraBold) => 8,
            Some(FontWeight::Black) => 9,
            Some(FontWeight::Custom(_)) => 10,
        };
        self.w2 = Self::set_u32(self.w2, 0, 0xF, code);
    }

    #[inline]
    pub const fn text_align(self) -> Option<TextAlign> {
        match Self::get_u32(self.w2, 4, 0x7) {
            1 => Some(TextAlign::Left),
            2 => Some(TextAlign::Center),
            3 => Some(TextAlign::Right),
            4 => Some(TextAlign::Justify),
            5 => Some(TextAlign::Start),
            6 => Some(TextAlign::End),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_text_align(&mut self, v: Option<TextAlign>) {
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w2 = Self::set_u32(self.w2, 4, 0x7, code);
    }

    #[inline]
    pub const fn shadow(self) -> Option<ShadowPreset> {
        match Self::get_u32(self.w1, 15, 0xF) {
            1 => Some(ShadowPreset::None),
            2 => Some(ShadowPreset::TwoXs),
            3 => Some(ShadowPreset::Xs),
            4 => Some(ShadowPreset::Sm),
            5 => Some(ShadowPreset::Md),
            6 => Some(ShadowPreset::Lg),
            7 => Some(ShadowPreset::Xl),
            8 => Some(ShadowPreset::TwoXl),
            9 => Some(ShadowPreset::Custom),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_shadow(&mut self, v: Option<ShadowPreset>) {
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w1 = Self::set_u32(self.w1, 15, 0xF, code);
    }

    #[inline]
    pub const fn paired_line_height_idx(self) -> u8 {
        Self::get_u32(self.w2, 10, 0xF)
    }
    #[inline]
    pub const fn set_paired_line_height_idx(&mut self, idx: u8) {
        self.w2 = Self::set_u32(self.w2, 10, 0xF, idx);
    }

    #[inline]
    pub const fn white_space(self) -> Option<WhiteSpace> {
        match Self::get_u32(self.w2, 14, 0x7) {
            1 => Some(WhiteSpace::Normal),
            2 => Some(WhiteSpace::Nowrap),
            3 => Some(WhiteSpace::Pre),
            4 => Some(WhiteSpace::PreLine),
            5 => Some(WhiteSpace::PreWrap),
            6 => Some(WhiteSpace::BreakSpaces),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_white_space(&mut self, v: Option<WhiteSpace>) {
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w2 = Self::set_u32(self.w2, 14, 0x7, code);
    }

    #[inline]
    pub const fn font_style(self) -> Option<FontStyle> {
        match Self::get_u32(self.w2, 17, 0x3) {
            1 => Some(FontStyle::Normal),
            2 => Some(FontStyle::Italic),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_font_style(&mut self, v: Option<FontStyle>) {
        let code = match v { Some(x) => x as u8, None => 0 };
        self.w2 = Self::set_u32(self.w2, 17, 0x3, code);
    }

    /// 4-bit auto-margin mask: bit0=top, bit1=right, bit2=bottom, bit3=left.
    #[inline]
    pub const fn margin_auto_mask(self) -> u8 {
        Self::get_u32(self.w2, 19, 0xF)
    }
    #[inline]
    pub const fn set_margin_auto_mask(&mut self, mask: u8) {
        self.w2 = Self::set_u32(self.w2, 19, 0xF, mask);
    }

    #[inline]
    pub const fn margin_x_auto(self) -> bool {
        (self.margin_auto_mask() & 0b1010) == 0b1010
    }
    #[inline]
    pub const fn set_margin_x_auto(&mut self, v: bool) {
        let cur = self.margin_auto_mask();
        let next = if v { cur | 0b1010 } else { cur & !0b1010 };
        self.set_margin_auto_mask(next);
    }

    #[inline]
    pub const fn whitespace_nowrap(self) -> bool {
        matches!(self.white_space(), Some(WhiteSpace::Nowrap)) || self.truncate()
    }
    #[inline]
    pub const fn set_whitespace_nowrap(&mut self, v: bool) {
        if v {
            self.set_white_space(Some(WhiteSpace::Nowrap));
        } else if matches!(self.white_space(), Some(WhiteSpace::Nowrap)) {
            self.set_white_space(None);
        }
    }

    #[inline]
    pub const fn truncate(self) -> bool {
        ((self.w2 >> 23) & 1) != 0
    }
    #[inline]
    pub const fn set_truncate(&mut self, v: bool) {
        self.w2 = Self::set_u32(self.w2, 23, 1, v as u8);
    }

    #[inline]
    pub const fn display_flex(self) -> bool {
        ((self.w2 >> 24) & 1) != 0
    }
    #[inline]
    pub const fn set_display_flex(&mut self, v: bool) {
        self.w2 = Self::set_u32(self.w2, 24, 1, v as u8);
    }

    #[inline]
    pub const fn display_grid(self) -> bool {
        ((self.w2 >> 25) & 1) != 0
    }
    #[inline]
    pub const fn set_display_grid(&mut self, v: bool) {
        self.w2 = Self::set_u32(self.w2, 25, 1, v as u8);
    }

    #[inline]
    pub const fn has_bg(self) -> bool {
        ((self.w2 >> 26) & 1) != 0
    }
    #[inline]
    pub const fn set_has_bg(&mut self, v: bool) {
        self.w2 = Self::set_u32(self.w2, 26, 1, v as u8);
    }

    #[inline]
    pub const fn has_border_color(self) -> bool {
        ((self.w2 >> 27) & 1) != 0
    }
    #[inline]
    pub const fn set_has_border_color(&mut self, v: bool) {
        self.w2 = Self::set_u32(self.w2, 27, 1, v as u8);
    }

    #[inline]
    pub const fn has_text_color(self) -> bool {
        ((self.w2 >> 28) & 1) != 0
    }
    #[inline]
    pub const fn set_has_text_color(&mut self, v: bool) {
        self.w2 = Self::set_u32(self.w2, 28, 1, v as u8);
    }
}

/// Compile-time and runtime feature bitmask enabling the zero-overhead native Iced `Container`
/// and `Text` fast paths when relevant bits are unset.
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
    /// Extended typography features requiring `IssText` custom layout/rendering
    /// (decoration, tracking, line-clamp, text-indent, tab-size, white-space transforms,
    /// text-transform, vertical-align, tabular-nums, hyphens, text-overflow, content, etc.).
    pub const HAS_EXTENDED_TYPOGRAPHY: Self = Self(1 << 14);
    /// Child-spacing utilities (`space-x-*`, `space-y-*`).
    pub const HAS_SPACE_BETWEEN: Self = Self(1 << 15);
    /// List styling utilities (`list-*`).
    pub const HAS_LIST_STYLE: Self = Self(1 << 16);
    /// Advanced background features (gradients, `bg-clip-padding/content`, `bg-size`, `bg-position`, `bg-repeat`, `bg-origin`).
    pub const HAS_BG_EFFECTS: Self = Self(1 << 17);
    /// Advanced border & outline features (non-solid `border-style`, per-side border colors, `outline-*`).
    pub const HAS_BORDER_OUTLINE: Self = Self(1 << 18);
    /// Section 8 Effects requiring `IssBox` + `effects.rs` (colored/inset/custom shadows, inset rings,
    /// subtree `opacity < 1`, `mix-blend-mode`, `background-blend-mode`, and `mask-*`).
    pub const HAS_EFFECTS: Self = Self(1 << 19);
    /// Section 9 Filters requiring `IssBox` + `filters.rs` (element `filter` and `backdrop-filter`).
    pub const HAS_FILTERS: Self = Self(1 << 20);
    /// Section 12 Transforms & Zoom requiring `IssBox` + `transforms.rs` (2D/3D transforms,
    /// perspective, `transform-3d`, `backface-hidden`, and CSS `zoom`).
    pub const HAS_TRANSFORMS: Self = Self(1 << 21);
    /// Section 11 Active keyframe animations (`animate-spin`, `animate-ping`, `animate-pulse`,
    /// `animate-bounce`) evaluated against the active animation clock.
    pub const HAS_ANIMATION: Self = Self(1 << 22);
    /// Section 13 Interactivity features requiring `IssBox` (`cursor-*`, `pointer-events-*`,
    /// `scrollbar-gutter-*`, `scrollbar-width`/`scrollbar-color`, `scroll-snap-*`).
    pub const HAS_INTERACTIVITY: Self = Self(1 << 23);

    /// Container-affecting feature bits (simple boxes ignore typography/list flags on fast path).
    pub const CONTAINER_MASK: u32 = !(Self::HAS_EXTENDED_TYPOGRAPHY.0 | Self::HAS_LIST_STYLE.0);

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
        } else {
            decode_paired_line_height_value(self.flags.paired_line_height_idx())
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

/// Out-of-line extended typography storage (0 bytes on layout-only or simple widgets;
/// rare custom string payloads live separately in [`ColdTextStrings`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColdTypography {
    pub font_weight_custom: Option<u16>,
    pub font_smoothing: Option<FontSmoothing>,
    pub font_stretch: Option<FontStretch>,
    pub font_variant_numeric: FontVariantNumeric,
    pub letter_spacing: Option<LetterSpacing>,
    pub line_clamp: Option<LineClamp>,
    pub list_style_type: Option<ListStyleType>,
    pub list_style_position: Option<ListStylePosition>,
    pub list_style_image: Option<ListStyleImage>,
    pub text_color_keyword: Option<TextColorKeyword>,
    pub decoration_line: TextDecorationLine,
    pub decoration_color: Option<DecorationColor>,
    pub decoration_style: Option<TextDecorationStyle>,
    pub decoration_thickness: Option<TextDecorationThickness>,
    pub underline_offset: Option<TextUnderlineOffset>,
    pub text_transform: Option<TextTransform>,
    pub text_overflow: Option<TextOverflow>,
    pub text_wrap: Option<TextWrap>,
    pub text_indent: OptF32,
    pub tab_size: Option<u8>,
    pub vertical_align: Option<VerticalAlign>,
    pub word_break: Option<WordBreak>,
    pub overflow_wrap: Option<OverflowWrap>,
    pub hyphens: Option<Hyphens>,
    pub content: Option<ContentValue>,
}

impl Default for ColdTypography {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl ColdTypography {
    pub const EMPTY: Self = Self {
        font_weight_custom: None,
        font_smoothing: None,
        font_stretch: None,
        font_variant_numeric: FontVariantNumeric::EMPTY,
        letter_spacing: None,
        line_clamp: None,
        list_style_type: None,
        list_style_position: None,
        list_style_image: None,
        text_color_keyword: None,
        decoration_line: TextDecorationLine::EMPTY,
        decoration_color: None,
        decoration_style: None,
        decoration_thickness: None,
        underline_offset: None,
        text_transform: None,
        text_overflow: None,
        text_wrap: None,
        text_indent: OptF32::NONE,
        tab_size: None,
        vertical_align: None,
        word_break: None,
        overflow_wrap: None,
        hyphens: None,
        content: None,
    };

    pub const fn is_empty(&self) -> bool {
        self.font_weight_custom.is_none()
            && self.font_smoothing.is_none()
            && self.font_stretch.is_none()
            && self.font_variant_numeric.is_empty()
            && self.letter_spacing.is_none()
            && self.line_clamp.is_none()
            && self.list_style_type.is_none()
            && self.list_style_position.is_none()
            && self.list_style_image.is_none()
            && self.text_color_keyword.is_none()
            && self.decoration_line.is_empty()
            && self.decoration_color.is_none()
            && self.decoration_style.is_none()
            && self.decoration_thickness.is_none()
            && self.underline_offset.is_none()
            && self.text_transform.is_none()
            && self.text_overflow.is_none()
            && self.text_wrap.is_none()
            && self.text_indent.is_none()
            && self.tab_size.is_none()
            && self.vertical_align.is_none()
            && self.word_break.is_none()
            && self.overflow_wrap.is_none()
            && self.hyphens.is_none()
            && self.content.is_none()
    }

    /// Returns `true` if any feature requires the extended `IssText` rendering path
    /// instead of the zero-overhead native Iced `Text` fast path.
    pub const fn needs_extended_text(&self) -> bool {
        self.decoration_line.has_any_line()
            || self.letter_spacing.is_some()
            || matches!(self.line_clamp, Some(LineClamp::Lines(_)))
            || self.text_indent.is_some()
            || self.tab_size.is_some()
            || matches!(
                self.text_transform,
                Some(TextTransform::Uppercase | TextTransform::Lowercase | TextTransform::Capitalize)
            )
            || self.vertical_align.is_some()
            || self.font_variant_numeric.contains(FontVariantNumeric::TABULAR_NUMS)
            || matches!(self.text_overflow, Some(TextOverflow::Ellipsis | TextOverflow::Clip))
            || matches!(self.text_wrap, Some(TextWrap::Balance | TextWrap::Pretty))
            || matches!(self.hyphens, Some(Hyphens::Manual | Hyphens::Auto))
            || matches!(self.content, Some(ContentValue::None | ContentValue::Text))
    }
}

/// Rare arbitrary inline UTF-8 string payloads for custom font families, OpenType feature settings,
/// Rare custom text/CSS string payloads (0 bytes on styles without custom strings).
///
/// Uses a zero-`unsafe` 16-byte `Static | Owned` representation (`<= 160 B` hard `const` budget):
/// - Compile-time `tw!()` stores ONLY non-empty slots in `.rodata` via `Static(&'static [(TextStrSlot, &'static str)])`.
/// - Runtime `parse_classes` / `IssStyle` stores arbitrary-length UTF-8 payloads dynamically with zero truncation cap.
#[derive(Debug, Clone)]
pub enum ColdTextStrings {
    Static(&'static [(TextStrSlot, &'static str)]),
    Owned(Box<Vec<(TextStrSlot, Vec<u8>)>>),
}

impl Default for ColdTextStrings {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl PartialEq for ColdTextStrings {
    fn eq(&self, other: &Self) -> bool {
        for slot in TextStrSlot::ALL {
            if self.get(slot) != other.get(slot) {
                return false;
            }
        }
        true
    }
}

impl Eq for ColdTextStrings {}

impl ColdTextStrings {
    pub const EMPTY: Self = Self::Static(&[]);

    #[inline]
    pub const fn from_static(entries: &'static [(TextStrSlot, &'static str)]) -> Self {
        Self::Static(entries)
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        match self {
            Self::Static(entries) => entries.iter().all(|(_, s)| s.is_empty()),
            Self::Owned(entries) => entries.iter().all(|(_, b)| b.is_empty()),
        }
    }

    #[inline]
    pub fn get(&self, slot: TextStrSlot) -> Option<&str> {
        match self {
            Self::Static(entries) => entries
                .iter()
                .rev()
                .find(|(k, _)| *k == slot)
                .map(|(_, s)| *s)
                .filter(|s| !s.is_empty()),
            Self::Owned(entries) => entries
                .iter()
                .rev()
                .find(|(k, _)| *k == slot)
                .and_then(|(_, b)| core::str::from_utf8(b).ok())
                .filter(|s| !s.is_empty()),
        }
    }

    #[inline]
    pub fn has(&self, slot: TextStrSlot) -> bool {
        self.get(slot).is_some()
    }

    fn ensure_owned(&mut self) -> &mut Vec<(TextStrSlot, Vec<u8>)> {
        if let Self::Static(entries) = *self {
            let mut vec = Vec::with_capacity(entries.len());
            for &(slot, s) in entries {
                if !s.is_empty() {
                    vec.push((slot, s.as_bytes().to_vec()));
                }
            }
            *self = Self::Owned(Box::new(vec));
        }
        match self {
            Self::Owned(v) => v,
            Self::Static(_) => unreachable!(),
        }
    }

    pub fn set(&mut self, slot: TextStrSlot, value: &str) {
        if value.is_empty() {
            self.clear_slot(slot);
            return;
        }
        let vec = self.ensure_owned();
        if let Some((_, existing)) = vec.iter_mut().find(|(k, _)| *k == slot) {
            existing.clear();
            existing.extend_from_slice(value.as_bytes());
        } else {
            vec.push((slot, value.as_bytes().to_vec()));
        }
    }

    pub fn clear_slot(&mut self, slot: TextStrSlot) {
        match self {
            Self::Static(entries) => {
                if !entries.iter().any(|(k, s)| *k == slot && !s.is_empty()) {
                    return;
                }
                let vec = self.ensure_owned();
                vec.retain(|(k, _)| *k != slot);
            }
            Self::Owned(vec) => {
                vec.retain(|(k, _)| *k != slot);
            }
        }
    }

    pub fn push_bytes(&mut self, slot: TextStrSlot, slice: &[u8]) {
        if slice.is_empty() {
            return;
        }
        let vec = self.ensure_owned();
        if let Some((_, existing)) = vec.iter_mut().find(|(k, _)| *k == slot) {
            existing.extend_from_slice(slice);
        } else {
            vec.push((slot, slice.to_vec()));
        }
    }
}

/// Combined cold typography + rare string payload bundle allocated only when custom text strings are used.
#[derive(Debug, Clone, PartialEq)]
pub struct ColdTypoWithStrings {
    pub typo: ColdTypography,
    pub strings: ColdTextStrings,
}

impl Default for ColdTypoWithStrings {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl ColdTypoWithStrings {
    pub const EMPTY: Self = Self {
        typo: ColdTypography::EMPTY,
        strings: ColdTextStrings::EMPTY,
    };
}

/// Static `.rodata` typography handle stored inside [`CompiledStyle`] (`Copy`, `const`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StaticTypo {
    None,
    Basic(&'static ColdTypography),
    WithStrings(&'static ColdTypoWithStrings),
}

impl StaticTypo {
    #[inline]
    pub const fn typo(self) -> Option<&'static ColdTypography> {
        match self {
            Self::None => None,
            Self::Basic(t) => Some(t),
            Self::WithStrings(w) => Some(&w.typo),
        }
    }

    #[inline]
    pub const fn strings(self) -> Option<&'static ColdTextStrings> {
        match self {
            Self::None | Self::Basic(_) => None,
            Self::WithStrings(w) => Some(&w.strings),
        }
    }
}

/// Zero-copy storage for out-of-line [`ColdTypography`] (and optional rare [`ColdTextStrings`]).
/// Single-pointer payload variants keep `size_of::<ColdTypoStorage>() == 16 B`.
#[derive(Debug, Clone, Default)]
pub enum ColdTypoStorage {
    #[default]
    None,
    Static(&'static ColdTypography),
    StaticWithStrings(&'static ColdTypoWithStrings),
    Owned(Box<ColdTypography>),
    OwnedWithStrings(Box<ColdTypoWithStrings>),
}

impl ColdTypoStorage {
    #[inline]
    pub fn as_ref(&self) -> Option<&ColdTypography> {
        match self {
            Self::None => None,
            Self::Static(t) => Some(t),
            Self::StaticWithStrings(w) => Some(&w.typo),
            Self::Owned(b) => Some(b),
            Self::OwnedWithStrings(b) => Some(&b.typo),
        }
    }

    #[inline]
    pub fn strings_ref(&self) -> Option<&ColdTextStrings> {
        match self {
            Self::None | Self::Static(_) | Self::Owned(_) => None,
            Self::StaticWithStrings(w) => Some(&w.strings),
            Self::OwnedWithStrings(b) => Some(&b.strings),
        }
    }

    #[inline]
    pub fn make_mut(&mut self) -> &mut ColdTypography {
        match self {
            Self::None => {
                *self = Self::Owned(Box::new(ColdTypography::EMPTY));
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
            Self::StaticWithStrings(w) => {
                let copy = (*w).clone();
                *self = Self::OwnedWithStrings(Box::new(copy));
                match self {
                    Self::OwnedWithStrings(b) => &mut b.typo,
                    _ => unreachable!(),
                }
            }
            Self::Owned(b) => b,
            Self::OwnedWithStrings(b) => &mut b.typo,
        }
    }

    #[inline]
    pub fn make_mut_with_strings(&mut self) -> (&mut ColdTypography, &mut ColdTextStrings) {
        match self {
            Self::None => {
                *self = Self::OwnedWithStrings(Box::new(ColdTypoWithStrings::EMPTY));
                match self {
                    Self::OwnedWithStrings(b) => (&mut b.typo, &mut b.strings),
                    _ => unreachable!(),
                }
            }
            Self::Static(s) => {
                let typo = **s;
                *self = Self::OwnedWithStrings(Box::new(ColdTypoWithStrings {
                    typo,
                    strings: ColdTextStrings::EMPTY,
                }));
                match self {
                    Self::OwnedWithStrings(b) => (&mut b.typo, &mut b.strings),
                    _ => unreachable!(),
                }
            }
            Self::StaticWithStrings(w) => {
                let copy = (*w).clone();
                *self = Self::OwnedWithStrings(Box::new(copy));
                match self {
                    Self::OwnedWithStrings(b) => (&mut b.typo, &mut b.strings),
                    _ => unreachable!(),
                }
            }
            Self::Owned(b) => {
                let typo = **b;
                *self = Self::OwnedWithStrings(Box::new(ColdTypoWithStrings {
                    typo,
                    strings: ColdTextStrings::EMPTY,
                }));
                match self {
                    Self::OwnedWithStrings(bw) => (&mut bw.typo, &mut bw.strings),
                    _ => unreachable!(),
                }
            }
            Self::OwnedWithStrings(b) => (&mut b.typo, &mut b.strings),
        }
    }
}

impl PartialEq for ColdTypoStorage {
    fn eq(&self, other: &Self) -> bool {
        let ta = self.as_ref().unwrap_or(&ColdTypography::EMPTY);
        let tb = other.as_ref().unwrap_or(&ColdTypography::EMPTY);
        let sa = self.strings_ref().unwrap_or(&ColdTextStrings::EMPTY);
        let sb = other.strings_ref().unwrap_or(&ColdTextStrings::EMPTY);
        ta == tb && sa == sb
    }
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
}

/// Out-of-line cold layout & decoration storage (`<= 256 bytes`, 0 bytes on simple or typography-only widgets).
/// CSS Grid templates and placements live separately in [`ColdGrid`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColdLayout {
    pub min_width: Option<IssLength>,
    pub max_width: Option<IssLength>,
    pub min_height: Option<IssLength>,
    pub max_height: Option<IssLength>,
    pub inline_size: Option<IssLength>,
    pub min_inline_size: Option<IssLength>,
    pub max_inline_size: Option<IssLength>,
    pub block_size: Option<IssLength>,
    pub min_block_size: Option<IssLength>,
    pub max_block_size: Option<IssLength>,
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
        inline_size: None,
        min_inline_size: None,
        max_inline_size: None,
        block_size: None,
        min_block_size: None,
        max_block_size: None,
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
            && self.inline_size.is_none()
            && self.min_inline_size.is_none()
            && self.max_inline_size.is_none()
            && self.block_size.is_none()
            && self.min_block_size.is_none()
            && self.max_block_size.is_none()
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

/// Out-of-line background & gradient storage (`<= 72 bytes`, 0 bytes on simple or solid-color widgets).
/// Rare arbitrary `bg-[url(...)]` string payloads live out-of-line in [`ColdTextStrings::bg_image_custom`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColdBackground {
    pub pos_x_val: OptF32,
    pub pos_y_val: OptF32,
    pub size_x_val: OptF32,
    pub size_y_val: OptF32,
    pub angle_deg: OptF32,
    pub grad_at_x_val: OptF32,
    pub grad_at_y_val: OptF32,
    pub from_pos: OptF32,
    pub via_pos: OptF32,
    pub to_pos: OptF32,
    pub from_color_raw: IssColor,
    pub via_color_raw: IssColor,
    pub to_color_raw: IssColor,
    pub attachment: Option<BgAttachment>,
    pub clip: Option<BgClip>,
    pub origin: Option<BgOrigin>,
    pub color_keyword: Option<BgColorKeyword>,
    pub repeat: Option<BgRepeat>,
    pub image_kind: Option<BgImageKind>,
    pub linear_dir: Option<GradientDirection>,
    pub radial_shape: Option<RadialShape>,
    pub radial_extent: Option<RadialExtent>,
    pub interp: Option<GradientInterp>,
    /// Bitflags for `BgCoord` unit (`0 = Percent`, `1 = Px`):
    /// bit 0: `pos_x`, bit 1: `pos_y`, bit 2: `grad_at_x`, bit 3: `grad_at_y`.
    pub coord_units: u8,
    /// Encodes `Option<BgSize>`:
    /// bits 0..3: kind (`0=None, 1=Auto, 2=Cover, 3=Contain, 4=Custom`)
    /// bits 3..5: custom width dim (`0=Auto, 1=Percent, 2=Px`)
    /// bits 5..7: custom height dim (`0=Auto, 1=Percent, 2=Px`)
    pub size_meta: u8,
    /// Bitflags for gradient stop colors:
    /// bit 0: `has_from`, bit 1: `has_via`, bit 2: `has_to`, bit 3: `via_cleared`.
    pub color_mask: u8,
    /// Packed stop color keywords (`0=none/color, 1=inherit, 2=current`):
    /// bits `0..2`: `from`, bits `2..4`: `via`, bits `4..6`: `to`.
    pub stop_keywords: u8,
}

impl Default for ColdBackground {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl ColdBackground {
    const COORD_POS_X_PX: u8 = 1 << 0;
    const COORD_POS_Y_PX: u8 = 1 << 1;
    const COORD_AT_X_PX: u8 = 1 << 2;
    const COORD_AT_Y_PX: u8 = 1 << 3;

    const COLOR_FROM: u8 = 1 << 0;
    const COLOR_VIA: u8 = 1 << 1;
    const COLOR_TO: u8 = 1 << 2;
    const COLOR_VIA_CLEARED: u8 = 1 << 3;

    pub const EMPTY: Self = Self {
        pos_x_val: OptF32::NONE,
        pos_y_val: OptF32::NONE,
        size_x_val: OptF32::NONE,
        size_y_val: OptF32::NONE,
        angle_deg: OptF32::NONE,
        grad_at_x_val: OptF32::NONE,
        grad_at_y_val: OptF32::NONE,
        from_pos: OptF32::NONE,
        via_pos: OptF32::NONE,
        to_pos: OptF32::NONE,
        from_color_raw: IssColor::TRANSPARENT,
        via_color_raw: IssColor::TRANSPARENT,
        to_color_raw: IssColor::TRANSPARENT,
        attachment: None,
        clip: None,
        origin: None,
        color_keyword: None,
        repeat: None,
        image_kind: None,
        linear_dir: None,
        radial_shape: None,
        radial_extent: None,
        interp: None,
        coord_units: 0,
        size_meta: 0,
        color_mask: 0,
        stop_keywords: 0,
    };

    #[inline]
    const fn decode_stop_kw(code: u8) -> Option<BgColorKeyword> {
        match code {
            1 => Some(BgColorKeyword::Inherit),
            2 => Some(BgColorKeyword::Current),
            _ => None,
        }
    }

    #[inline]
    const fn encode_stop_kw(kw: Option<BgColorKeyword>) -> u8 {
        match kw {
            None => 0,
            Some(BgColorKeyword::Inherit) => 1,
            Some(BgColorKeyword::Current) => 2,
        }
    }

    #[inline]
    pub const fn from_color_keyword(&self) -> Option<BgColorKeyword> {
        Self::decode_stop_kw(self.stop_keywords & 0x3)
    }

    #[inline]
    pub const fn set_from_color_keyword(&mut self, kw: Option<BgColorKeyword>) {
        self.stop_keywords = (self.stop_keywords & !0x3) | Self::encode_stop_kw(kw);
        if kw.is_some() {
            self.from_color_raw = IssColor::TRANSPARENT;
            self.color_mask &= !Self::COLOR_FROM;
        }
    }

    #[inline]
    pub const fn via_color_keyword(&self) -> Option<BgColorKeyword> {
        Self::decode_stop_kw((self.stop_keywords >> 2) & 0x3)
    }

    #[inline]
    pub const fn set_via_color_keyword(&mut self, kw: Option<BgColorKeyword>) {
        self.stop_keywords = (self.stop_keywords & !(0x3 << 2)) | (Self::encode_stop_kw(kw) << 2);
        if kw.is_some() {
            self.via_color_raw = IssColor::TRANSPARENT;
            self.color_mask &= !(Self::COLOR_VIA | Self::COLOR_VIA_CLEARED);
        }
    }

    #[inline]
    pub const fn to_color_keyword(&self) -> Option<BgColorKeyword> {
        Self::decode_stop_kw((self.stop_keywords >> 4) & 0x3)
    }

    #[inline]
    pub const fn set_to_color_keyword(&mut self, kw: Option<BgColorKeyword>) {
        self.stop_keywords = (self.stop_keywords & !(0x3 << 4)) | (Self::encode_stop_kw(kw) << 4);
        if kw.is_some() {
            self.to_color_raw = IssColor::TRANSPARENT;
            self.color_mask &= !Self::COLOR_TO;
        }
    }

    #[inline]
    const fn decode_coord(val: OptF32, is_px: bool) -> Option<BgCoord> {
        match val.get() {
            Some(v) => {
                if is_px {
                    Some(BgCoord::Px(v))
                } else {
                    Some(BgCoord::Percent(v))
                }
            }
            None => None,
        }
    }

    #[inline]
    const fn encode_coord(coord: Option<BgCoord>) -> (OptF32, bool) {
        match coord {
            Some(BgCoord::Percent(v)) => (OptF32::some(v), false),
            Some(BgCoord::Px(v)) => (OptF32::some(v), true),
            None => (OptF32::NONE, false),
        }
    }

    #[inline]
    pub const fn position_x(&self) -> Option<BgCoord> {
        Self::decode_coord(self.pos_x_val, (self.coord_units & Self::COORD_POS_X_PX) != 0)
    }

    #[inline]
    pub const fn set_position_x(&mut self, v: Option<BgCoord>) {
        let (val, is_px) = Self::encode_coord(v);
        self.pos_x_val = val;
        if is_px {
            self.coord_units |= Self::COORD_POS_X_PX;
        } else {
            self.coord_units &= !Self::COORD_POS_X_PX;
        }
    }

    #[inline]
    pub const fn position_y(&self) -> Option<BgCoord> {
        Self::decode_coord(self.pos_y_val, (self.coord_units & Self::COORD_POS_Y_PX) != 0)
    }

    #[inline]
    pub const fn set_position_y(&mut self, v: Option<BgCoord>) {
        let (val, is_px) = Self::encode_coord(v);
        self.pos_y_val = val;
        if is_px {
            self.coord_units |= Self::COORD_POS_Y_PX;
        } else {
            self.coord_units &= !Self::COORD_POS_Y_PX;
        }
    }

    #[inline]
    pub const fn grad_at_x(&self) -> Option<BgCoord> {
        Self::decode_coord(self.grad_at_x_val, (self.coord_units & Self::COORD_AT_X_PX) != 0)
    }

    #[inline]
    pub const fn set_grad_at_x(&mut self, v: Option<BgCoord>) {
        let (val, is_px) = Self::encode_coord(v);
        self.grad_at_x_val = val;
        if is_px {
            self.coord_units |= Self::COORD_AT_X_PX;
        } else {
            self.coord_units &= !Self::COORD_AT_X_PX;
        }
    }

    #[inline]
    pub const fn grad_at_y(&self) -> Option<BgCoord> {
        Self::decode_coord(self.grad_at_y_val, (self.coord_units & Self::COORD_AT_Y_PX) != 0)
    }

    #[inline]
    pub const fn set_grad_at_y(&mut self, v: Option<BgCoord>) {
        let (val, is_px) = Self::encode_coord(v);
        self.grad_at_y_val = val;
        if is_px {
            self.coord_units |= Self::COORD_AT_Y_PX;
        } else {
            self.coord_units &= !Self::COORD_AT_Y_PX;
        }
    }

    #[inline]
    const fn decode_size_dim(code: u8, val: OptF32) -> BgSizeDim {
        match code {
            1 => BgSizeDim::Percent(val.unwrap_or(0.0)),
            2 => BgSizeDim::Px(val.unwrap_or(0.0)),
            _ => BgSizeDim::Auto,
        }
    }

    #[inline]
    const fn encode_size_dim(dim: BgSizeDim) -> (u8, OptF32) {
        match dim {
            BgSizeDim::Auto => (0, OptF32::NONE),
            BgSizeDim::Percent(v) => (1, OptF32::some(v)),
            BgSizeDim::Px(v) => (2, OptF32::some(v)),
        }
    }

    #[inline]
    pub const fn size(&self) -> Option<BgSize> {
        match self.size_meta & 0x7 {
            1 => Some(BgSize::Auto),
            2 => Some(BgSize::Cover),
            3 => Some(BgSize::Contain),
            4 => {
                let w = Self::decode_size_dim((self.size_meta >> 3) & 0x3, self.size_x_val);
                let h = Self::decode_size_dim((self.size_meta >> 5) & 0x3, self.size_y_val);
                Some(BgSize::Custom(w, h))
            }
            _ => None,
        }
    }

    #[inline]
    pub const fn set_size(&mut self, v: Option<BgSize>) {
        match v {
            None => {
                self.size_meta = 0;
                self.size_x_val = OptF32::NONE;
                self.size_y_val = OptF32::NONE;
            }
            Some(BgSize::Auto) => {
                self.size_meta = 1;
                self.size_x_val = OptF32::NONE;
                self.size_y_val = OptF32::NONE;
            }
            Some(BgSize::Cover) => {
                self.size_meta = 2;
                self.size_x_val = OptF32::NONE;
                self.size_y_val = OptF32::NONE;
            }
            Some(BgSize::Contain) => {
                self.size_meta = 3;
                self.size_x_val = OptF32::NONE;
                self.size_y_val = OptF32::NONE;
            }
            Some(BgSize::Custom(w, h)) => {
                let (wc, wv) = Self::encode_size_dim(w);
                let (hc, hv) = Self::encode_size_dim(h);
                self.size_meta = 4 | ((wc & 0x3) << 3) | ((hc & 0x3) << 5);
                self.size_x_val = wv;
                self.size_y_val = hv;
            }
        }
    }

    #[inline]
    pub const fn from_color(&self) -> Option<IssColor> {
        if (self.color_mask & Self::COLOR_FROM) != 0 {
            Some(self.from_color_raw)
        } else {
            None
        }
    }

    #[inline]
    pub const fn set_from_color(&mut self, v: Option<IssColor>) {
        match v {
            Some(c) => {
                self.from_color_raw = c;
                self.color_mask |= Self::COLOR_FROM;
                self.stop_keywords &= !0x3;
            }
            None => {
                self.from_color_raw = IssColor::TRANSPARENT;
                self.color_mask &= !Self::COLOR_FROM;
            }
        }
    }

    #[inline]
    pub const fn via_color(&self) -> Option<IssColor> {
        if (self.color_mask & Self::COLOR_VIA) != 0 {
            Some(self.via_color_raw)
        } else {
            None
        }
    }

    #[inline]
    pub const fn set_via_color(&mut self, v: Option<IssColor>) {
        match v {
            Some(c) => {
                self.via_color_raw = c;
                self.color_mask = (self.color_mask | Self::COLOR_VIA) & !Self::COLOR_VIA_CLEARED;
                self.stop_keywords &= !(0x3 << 2);
            }
            None => {
                self.via_color_raw = IssColor::TRANSPARENT;
                self.color_mask &= !Self::COLOR_VIA;
            }
        }
    }

    #[inline]
    pub const fn clear_via(&mut self) {
        self.via_color_raw = IssColor::TRANSPARENT;
        self.via_pos = OptF32::NONE;
        self.color_mask = (self.color_mask & !Self::COLOR_VIA) | Self::COLOR_VIA_CLEARED;
        self.stop_keywords &= !(0x3 << 2);
    }

    #[inline]
    pub const fn via_cleared(&self) -> bool {
        (self.color_mask & Self::COLOR_VIA_CLEARED) != 0
    }

    #[inline]
    pub const fn to_color(&self) -> Option<IssColor> {
        if (self.color_mask & Self::COLOR_TO) != 0 {
            Some(self.to_color_raw)
        } else {
            None
        }
    }

    #[inline]
    pub const fn set_to_color(&mut self, v: Option<IssColor>) {
        match v {
            Some(c) => {
                self.to_color_raw = c;
                self.color_mask |= Self::COLOR_TO;
                self.stop_keywords &= !(0x3 << 4);
            }
            None => {
                self.to_color_raw = IssColor::TRANSPARENT;
                self.color_mask &= !Self::COLOR_TO;
            }
        }
    }

    pub const fn is_empty(&self) -> bool {
        self.attachment.is_none()
            && self.clip.is_none()
            && self.origin.is_none()
            && self.color_keyword.is_none()
            && self.pos_x_val.is_none()
            && self.pos_y_val.is_none()
            && self.repeat.is_none()
            && (self.size_meta & 0x7) == 0
            && self.image_kind.is_none()
            && self.linear_dir.is_none()
            && self.angle_deg.is_none()
            && self.radial_shape.is_none()
            && self.radial_extent.is_none()
            && self.grad_at_x_val.is_none()
            && self.grad_at_y_val.is_none()
            && self.interp.is_none()
            && self.color_mask == 0
            && self.stop_keywords == 0
            && self.from_pos.is_none()
            && self.via_pos.is_none()
            && self.to_pos.is_none()
    }

    #[inline]
    pub const fn has_gradient(&self) -> bool {
        matches!(
            self.image_kind,
            Some(
                BgImageKind::LinearDir
                    | BgImageKind::LinearAngle
                    | BgImageKind::Radial
                    | BgImageKind::Conic
            )
        )
    }

    #[inline]
    pub const fn needs_bg_effects(&self) -> bool {
        self.has_gradient()
            || matches!(self.clip, Some(BgClip::Padding | BgClip::Content | BgClip::Text))
            || self.origin.is_some()
            || (self.size_meta & 0x7) != 0
            || self.pos_x_val.is_some()
            || self.pos_y_val.is_some()
            || self.repeat.is_some()
    }
}

/// Out-of-line per-side border color, border style, divide style, and outline storage
/// (`<= 40 bytes`, 0 bytes on simple or uniform solid-border widgets).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColdBorderOutline {
    /// Per-side border color payloads `[top, right, bottom, left]`.
    pub side_colors_raw: [IssColor; 4],
    /// 2-bit per-side state (`0=none, 1=color, 2=current, 3=inherit`):
    /// bits `0..2` top, `2..4` right, `4..6` bottom, `6..8` left.
    pub side_color_meta: u8,
    pub border_color_keyword: Option<BorderColorKeyword>,
    pub border_style: Option<BorderStyle>,
    pub divide_style: Option<BorderStyle>,
    pub divide_color_keyword: Option<BorderColorKeyword>,
    pub divide_x_reverse: bool,
    pub divide_y_reverse: bool,
    pub outline_width: OptF32,
    pub outline_color: Option<OutlineColor>,
    pub outline_style: Option<OutlineStyle>,
    pub outline_offset: OptF32,
}

impl Default for ColdBorderOutline {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl ColdBorderOutline {
    pub const EMPTY: Self = Self {
        side_colors_raw: [IssColor::TRANSPARENT; 4],
        side_color_meta: 0,
        border_color_keyword: None,
        border_style: None,
        divide_style: None,
        divide_color_keyword: None,
        divide_x_reverse: false,
        divide_y_reverse: false,
        outline_width: OptF32::NONE,
        outline_color: None,
        outline_style: None,
        outline_offset: OptF32::NONE,
    };

    #[inline]
    pub const fn side_color(&self, side: usize) -> Option<IssColor> {
        if ((self.side_color_meta >> (side * 2)) & 0x3) == 1 {
            Some(self.side_colors_raw[side])
        } else {
            None
        }
    }

    #[inline]
    pub const fn side_color_keyword(&self, side: usize) -> Option<BorderColorKeyword> {
        match (self.side_color_meta >> (side * 2)) & 0x3 {
            2 => Some(BorderColorKeyword::Current),
            3 => Some(BorderColorKeyword::Inherit),
            _ => None,
        }
    }

    #[inline]
    pub const fn side_colors(&self) -> [Option<IssColor>; 4] {
        [
            self.side_color(0),
            self.side_color(1),
            self.side_color(2),
            self.side_color(3),
        ]
    }

    #[inline]
    pub const fn side_color_keywords(&self) -> [Option<BorderColorKeyword>; 4] {
        [
            self.side_color_keyword(0),
            self.side_color_keyword(1),
            self.side_color_keyword(2),
            self.side_color_keyword(3),
        ]
    }

    #[inline]
    pub const fn set_side_color(&mut self, mask: u8, color: IssColor) {
        let mut i = 0;
        while i < 4 {
            if (mask & (1u8 << i)) != 0 {
                self.side_colors_raw[i] = color;
                let shift = i * 2;
                self.side_color_meta = (self.side_color_meta & !(0x3 << shift)) | (1 << shift);
            }
            i += 1;
        }
    }

    #[inline]
    pub const fn set_side_color_keyword(&mut self, mask: u8, kw: BorderColorKeyword) {
        let code: u8 = match kw {
            BorderColorKeyword::Current => 2,
            BorderColorKeyword::Inherit => 3,
        };
        let mut i = 0;
        while i < 4 {
            if (mask & (1u8 << i)) != 0 {
                self.side_colors_raw[i] = IssColor::TRANSPARENT;
                let shift = i * 2;
                self.side_color_meta = (self.side_color_meta & !(0x3 << shift)) | (code << shift);
            }
            i += 1;
        }
    }

    #[inline]
    pub const fn clear_side_colors(&mut self) {
        self.side_colors_raw = [IssColor::TRANSPARENT; 4];
        self.side_color_meta = 0;
    }

    pub const fn is_empty(&self) -> bool {
        self.side_color_meta == 0
            && self.border_color_keyword.is_none()
            && self.border_style.is_none()
            && self.divide_style.is_none()
            && self.divide_color_keyword.is_none()
            && !self.divide_x_reverse
            && !self.divide_y_reverse
            && self.outline_width.is_none()
            && self.outline_color.is_none()
            && self.outline_style.is_none()
            && self.outline_offset.is_none()
    }

    #[inline]
    pub const fn has_per_side_colors(&self) -> bool {
        self.side_color_meta != 0
    }

    #[inline]
    pub const fn has_visible_outline(&self) -> bool {
        if matches!(
            self.outline_style,
            Some(OutlineStyle::None | OutlineStyle::Hidden)
        ) {
            return false;
        }
        if self.outline_width.is_some() {
            return self.outline_width.unwrap_or(0.0) > 0.0;
        }
        matches!(
            self.outline_style,
            Some(
                OutlineStyle::Solid
                    | OutlineStyle::Dashed
                    | OutlineStyle::Dotted
                    | OutlineStyle::Double
            )
        )
    }

    #[inline]
    pub const fn needs_border_outline(&self) -> bool {
        self.has_per_side_colors()
            || matches!(
                self.border_style,
                Some(
                    BorderStyle::Dashed
                        | BorderStyle::Dotted
                        | BorderStyle::Double
                        | BorderStyle::Hidden
                        | BorderStyle::None
                )
            )
            || self.has_visible_outline()
    }
}

/// Out-of-line Section 8 Effects storage (`<= 128 bytes`, 0 bytes on simple widgets):
/// colored/custom/inset box-shadows, inset rings, text-shadows, blend modes, and full CSS masking.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColdEffects {
    /// Bitpacked enums and mask metadata (`[word0, word1]`):
    /// - `word0`: `0..3` inset_shadow, `3..6` text_shadow, `6..11` mix_blend_mode,
    ///   `11..16` bg_blend_mode, `16..19` mask_clip, `19..22` mask_composite,
    ///   `22..24` mask_mode, `24..27` mask_origin, `27..30` mask_repeat, `30..32` mask_type.
    /// - `word1`: `0..7` mask_size_meta, `7..9` mask_radial_shape, `9..12` mask_radial_extent,
    ///   `12..20` mask_extra_flags, `20..32` free.
    pub packed_meta: [u32; 2],
    pub outer_shadow_custom: CompactShadow,
    pub inset_shadow_custom: CompactShadow,
    pub text_shadow_custom: CompactShadow,
    /// Fixed-point `[from_pos_q, to_pos_q]` for `[Top, Right, Bottom, Left, Linear, Radial, Conic]`.
    pub mask_stop_pos: [[i16; 2]; 7],
    /// `inset-ring-*` width in 1/16 px (`0xFFFF` = unset).
    pub inset_ring_width_q: u16,
    /// Bitpacked color kinds & ring-inset flags:
    /// `0..3`: outer shadow color kind, `3..6`: inset shadow color kind, `6..8`: inset ring color kind,
    /// `8`: ring_inset, `9..11`: ring color keyword, `11..14`: text shadow color kind.
    pub shadow_flags: u16,
    /// Fixed-point alpha modifier `0..=10000` (`0xFFFF` = unset) for `shadow-*/<alpha>`.
    pub shadow_alpha_q: u16,
    /// Fixed-point alpha modifier `0..=10000` (`0xFFFF` = unset) for `inset-shadow-*/<alpha>`.
    pub inset_shadow_alpha_q: u16,
    /// Fixed-point alpha modifier `0..=10000` (`0xFFFF` = unset) for `text-shadow-*/<alpha>`.
    pub text_shadow_alpha_q: u16,
    /// Active mask layer flags: bits `0..7` = `T,R,B,L,Linear,Radial,Conic`, bit 7 = `mask-none`, bit 8 = `arbitrary`.
    pub mask_flags: u16,
    /// Unit bits for `mask_stop_pos` (`bit 2*i = from is_px`, `bit 2*i+1 = to is_px`).
    pub mask_stop_units: u16,
    /// Explicit color-set bits for mask stops (`bit 2*i = from_color set`, `bit 2*i+1 = to_color set`).
    pub mask_stop_color_set: u16,
    /// `mask-linear-<angle>` in 1/16 deg (`i16::MIN` = unset).
    pub mask_linear_angle_q: i16,
    /// `mask-conic-<angle>` in 1/16 deg (`i16::MIN` = unset).
    pub mask_conic_angle_q: i16,
    pub mask_pos_x_q: i16,
    pub mask_pos_y_q: i16,
    pub mask_size_x_q: i16,
    pub mask_size_y_q: i16,
    pub mask_radial_at_x_q: i16,
    pub mask_radial_at_y_q: i16,
    pub shadow_color_raw: IssColor,
    pub inset_shadow_color_raw: IssColor,
    pub inset_ring_color_raw: IssColor,
    pub text_shadow_color_raw: IssColor,
    pub mask_from_color: IssColor,
    pub mask_to_color: IssColor,
}

impl Default for ColdEffects {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl ColdEffects {
    pub const ALPHA_UNSET: u16 = 0xFFFF;
    pub const WIDTH_UNSET: u16 = 0xFFFF;
    pub const ANGLE_UNSET: i16 = i16::MIN;

    pub const MASK_TOP: u16 = 1 << 0;
    pub const MASK_RIGHT: u16 = 1 << 1;
    pub const MASK_BOTTOM: u16 = 1 << 2;
    pub const MASK_LEFT: u16 = 1 << 3;
    pub const MASK_LINEAR: u16 = 1 << 4;
    pub const MASK_RADIAL: u16 = 1 << 5;
    pub const MASK_CONIC: u16 = 1 << 6;
    pub const MASK_NONE: u16 = 1 << 7;
    pub const MASK_ARBITRARY: u16 = 1 << 8;
    pub const MASK_GRADIENT_BITS: u16 = 0x007F;

    pub const EXTRA_POS_X_SET: u8 = 1 << 0;
    pub const EXTRA_POS_X_PX: u8 = 1 << 1;
    pub const EXTRA_POS_Y_SET: u8 = 1 << 2;
    pub const EXTRA_POS_Y_PX: u8 = 1 << 3;
    pub const EXTRA_RAD_AT_X_SET: u8 = 1 << 4;
    pub const EXTRA_RAD_AT_X_PX: u8 = 1 << 5;
    pub const EXTRA_RAD_AT_Y_SET: u8 = 1 << 6;
    pub const EXTRA_RAD_AT_Y_PX: u8 = 1 << 7;

    pub const EMPTY_STOP_POS: [[i16; 2]; 7] = [[MaskStops::UNSET_POS; 2]; 7];

    pub const EMPTY: Self = Self {
        packed_meta: [0, 0],
        outer_shadow_custom: CompactShadow::ZERO,
        inset_shadow_custom: CompactShadow::ZERO,
        text_shadow_custom: CompactShadow::ZERO,
        mask_stop_pos: Self::EMPTY_STOP_POS,
        inset_ring_width_q: Self::WIDTH_UNSET,
        shadow_flags: 0,
        shadow_alpha_q: Self::ALPHA_UNSET,
        inset_shadow_alpha_q: Self::ALPHA_UNSET,
        text_shadow_alpha_q: Self::ALPHA_UNSET,
        mask_flags: 0,
        mask_stop_units: 0,
        mask_stop_color_set: 0,
        mask_linear_angle_q: Self::ANGLE_UNSET,
        mask_conic_angle_q: Self::ANGLE_UNSET,
        mask_pos_x_q: 0,
        mask_pos_y_q: 0,
        mask_size_x_q: 0,
        mask_size_y_q: 0,
        mask_radial_at_x_q: 0,
        mask_radial_at_y_q: 0,
        shadow_color_raw: IssColor::TRANSPARENT,
        inset_shadow_color_raw: IssColor::TRANSPARENT,
        inset_ring_color_raw: IssColor::TRANSPARENT,
        text_shadow_color_raw: IssColor::TRANSPARENT,
        mask_from_color: IssColor::BLACK,
        mask_to_color: IssColor::TRANSPARENT,
    };

    #[inline]
    pub fn encode_alpha(a: f32) -> u16 {
        (a.clamp(0.0, 1.0) * 10000.0).round() as u16
    }

    #[inline]
    pub const fn decode_alpha(q: u16) -> Option<f32> {
        if q == Self::ALPHA_UNSET { None } else { Some((q as f32) / 10000.0) }
    }

    #[inline]
    pub fn encode_width_q16(w: f32) -> u16 {
        let q = (w.max(0.0) * 16.0).round().clamp(0.0, f32::from(u16::MAX - 1)) as u16;
        if q == Self::WIDTH_UNSET { u16::MAX - 1 } else { q }
    }

    #[inline]
    pub const fn inset_ring_width(&self) -> Option<f32> {
        if self.inset_ring_width_q == Self::WIDTH_UNSET {
            None
        } else {
            Some((self.inset_ring_width_q as f32) / 16.0)
        }
    }

    #[inline]
    pub fn set_inset_ring_width(&mut self, w: Option<f32>) {
        self.inset_ring_width_q = match w {
            None => Self::WIDTH_UNSET,
            Some(v) => Self::encode_width_q16(v),
        };
    }

    #[inline]
    pub fn encode_q16(v: f32) -> i16 {
        let q = (v * 16.0).round().clamp(f32::from(i16::MIN + 1), f32::from(i16::MAX)) as i16;
        if q == Self::ANGLE_UNSET { i16::MIN + 1 } else { q }
    }

    #[inline]
    pub const fn decode_q16(q: i16) -> f32 {
        (q as f32) / 16.0
    }

    // --- Packed enum getters/setters (`packed_meta[0]` & `packed_meta[1]`) ---

    #[inline]
    pub const fn inset_shadow(&self) -> Option<InsetShadowPreset> {
        match self.packed_meta[0] & 0x7 {
            1 => Some(InsetShadowPreset::None),
            2 => Some(InsetShadowPreset::TwoXs),
            3 => Some(InsetShadowPreset::Xs),
            4 => Some(InsetShadowPreset::Sm),
            5 => Some(InsetShadowPreset::Custom),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_inset_shadow(&mut self, v: Option<InsetShadowPreset>) {
        let bits = match v { Some(p) => p as u32, None => 0 };
        self.packed_meta[0] = (self.packed_meta[0] & !0x7) | (bits & 0x7);
    }

    #[inline]
    pub const fn text_shadow(&self) -> Option<TextShadowPreset> {
        match (self.packed_meta[0] >> 3) & 0x7 {
            1 => Some(TextShadowPreset::None),
            2 => Some(TextShadowPreset::TwoXs),
            3 => Some(TextShadowPreset::Xs),
            4 => Some(TextShadowPreset::Sm),
            5 => Some(TextShadowPreset::Md),
            6 => Some(TextShadowPreset::Lg),
            7 => Some(TextShadowPreset::Custom),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_text_shadow(&mut self, v: Option<TextShadowPreset>) {
        let bits = match v { Some(p) => p as u32, None => 0 };
        self.packed_meta[0] = (self.packed_meta[0] & !(0x7 << 3)) | ((bits & 0x7) << 3);
    }

    #[inline]
    pub const fn mix_blend_mode(&self) -> Option<MixBlendMode> {
        match (self.packed_meta[0] >> 6) & 0x1F {
            1 => Some(MixBlendMode::Normal),
            2 => Some(MixBlendMode::Multiply),
            3 => Some(MixBlendMode::Screen),
            4 => Some(MixBlendMode::Overlay),
            5 => Some(MixBlendMode::Darken),
            6 => Some(MixBlendMode::Lighten),
            7 => Some(MixBlendMode::ColorDodge),
            8 => Some(MixBlendMode::ColorBurn),
            9 => Some(MixBlendMode::HardLight),
            10 => Some(MixBlendMode::SoftLight),
            11 => Some(MixBlendMode::Difference),
            12 => Some(MixBlendMode::Exclusion),
            13 => Some(MixBlendMode::Hue),
            14 => Some(MixBlendMode::Saturation),
            15 => Some(MixBlendMode::Color),
            16 => Some(MixBlendMode::Luminosity),
            17 => Some(MixBlendMode::PlusDarker),
            18 => Some(MixBlendMode::PlusLighter),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_mix_blend_mode(&mut self, v: Option<MixBlendMode>) {
        let bits = match v { Some(m) => m as u32, None => 0 };
        self.packed_meta[0] = (self.packed_meta[0] & !(0x1F << 6)) | ((bits & 0x1F) << 6);
    }

    #[inline]
    pub const fn bg_blend_mode(&self) -> Option<BgBlendMode> {
        match (self.packed_meta[0] >> 11) & 0x1F {
            1 => Some(BgBlendMode::Normal),
            2 => Some(BgBlendMode::Multiply),
            3 => Some(BgBlendMode::Screen),
            4 => Some(BgBlendMode::Overlay),
            5 => Some(BgBlendMode::Darken),
            6 => Some(BgBlendMode::Lighten),
            7 => Some(BgBlendMode::ColorDodge),
            8 => Some(BgBlendMode::ColorBurn),
            9 => Some(BgBlendMode::HardLight),
            10 => Some(BgBlendMode::SoftLight),
            11 => Some(BgBlendMode::Difference),
            12 => Some(BgBlendMode::Exclusion),
            13 => Some(BgBlendMode::Hue),
            14 => Some(BgBlendMode::Saturation),
            15 => Some(BgBlendMode::Color),
            16 => Some(BgBlendMode::Luminosity),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_bg_blend_mode(&mut self, v: Option<BgBlendMode>) {
        let bits = match v { Some(m) => m as u32, None => 0 };
        self.packed_meta[0] = (self.packed_meta[0] & !(0x1F << 11)) | ((bits & 0x1F) << 11);
    }

    #[inline]
    pub const fn mask_clip(&self) -> Option<MaskClip> {
        match (self.packed_meta[0] >> 16) & 0x7 {
            1 => Some(MaskClip::Border),
            2 => Some(MaskClip::Padding),
            3 => Some(MaskClip::Content),
            4 => Some(MaskClip::Fill),
            5 => Some(MaskClip::Stroke),
            6 => Some(MaskClip::View),
            7 => Some(MaskClip::NoClip),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_mask_clip(&mut self, v: Option<MaskClip>) {
        let bits = match v { Some(c) => c as u32, None => 0 };
        self.packed_meta[0] = (self.packed_meta[0] & !(0x7 << 16)) | ((bits & 0x7) << 16);
    }

    #[inline]
    pub const fn mask_composite(&self) -> Option<MaskComposite> {
        match (self.packed_meta[0] >> 19) & 0x7 {
            1 => Some(MaskComposite::Add),
            2 => Some(MaskComposite::Subtract),
            3 => Some(MaskComposite::Intersect),
            4 => Some(MaskComposite::Exclude),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_mask_composite(&mut self, v: Option<MaskComposite>) {
        let bits = match v { Some(c) => c as u32, None => 0 };
        self.packed_meta[0] = (self.packed_meta[0] & !(0x7 << 19)) | ((bits & 0x7) << 19);
    }

    #[inline]
    pub const fn mask_mode(&self) -> Option<MaskMode> {
        match (self.packed_meta[0] >> 22) & 0x3 {
            1 => Some(MaskMode::Alpha),
            2 => Some(MaskMode::Luminance),
            3 => Some(MaskMode::MatchSource),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_mask_mode(&mut self, v: Option<MaskMode>) {
        let bits = match v { Some(m) => m as u32, None => 0 };
        self.packed_meta[0] = (self.packed_meta[0] & !(0x3 << 22)) | ((bits & 0x3) << 22);
    }

    #[inline]
    pub const fn mask_origin(&self) -> Option<MaskOrigin> {
        match (self.packed_meta[0] >> 24) & 0x7 {
            1 => Some(MaskOrigin::Border),
            2 => Some(MaskOrigin::Padding),
            3 => Some(MaskOrigin::Content),
            4 => Some(MaskOrigin::Fill),
            5 => Some(MaskOrigin::Stroke),
            6 => Some(MaskOrigin::View),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_mask_origin(&mut self, v: Option<MaskOrigin>) {
        let bits = match v { Some(o) => o as u32, None => 0 };
        self.packed_meta[0] = (self.packed_meta[0] & !(0x7 << 24)) | ((bits & 0x7) << 24);
    }

    #[inline]
    pub const fn mask_repeat(&self) -> Option<MaskRepeat> {
        match (self.packed_meta[0] >> 27) & 0x7 {
            1 => Some(MaskRepeat::Repeat),
            2 => Some(MaskRepeat::NoRepeat),
            3 => Some(MaskRepeat::RepeatX),
            4 => Some(MaskRepeat::RepeatY),
            5 => Some(MaskRepeat::Space),
            6 => Some(MaskRepeat::Round),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_mask_repeat(&mut self, v: Option<MaskRepeat>) {
        let bits = match v { Some(r) => r as u32, None => 0 };
        self.packed_meta[0] = (self.packed_meta[0] & !(0x7 << 27)) | ((bits & 0x7) << 27);
    }

    #[inline]
    pub const fn mask_type(&self) -> Option<MaskType> {
        match (self.packed_meta[0] >> 30) & 0x3 {
            1 => Some(MaskType::Alpha),
            2 => Some(MaskType::Luminance),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_mask_type(&mut self, v: Option<MaskType>) {
        let bits = match v { Some(t) => t as u32, None => 0 };
        self.packed_meta[0] = (self.packed_meta[0] & !(0x3 << 30)) | ((bits & 0x3) << 30);
    }

    #[inline]
    pub const fn mask_size_meta(&self) -> u8 {
        (self.packed_meta[1] & 0x7F) as u8
    }

    #[inline]
    const fn set_mask_size_meta(&mut self, meta: u8) {
        self.packed_meta[1] = (self.packed_meta[1] & !0x7F) | ((meta as u32) & 0x7F);
    }

    #[inline]
    pub const fn mask_radial_shape(&self) -> Option<RadialShape> {
        match (self.packed_meta[1] >> 7) & 0x3 {
            1 => Some(RadialShape::Ellipse),
            2 => Some(RadialShape::Circle),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_mask_radial_shape(&mut self, v: Option<RadialShape>) {
        let bits = match v { Some(s) => s as u32, None => 0 };
        self.packed_meta[1] = (self.packed_meta[1] & !(0x3 << 7)) | ((bits & 0x3) << 7);
    }

    #[inline]
    pub const fn mask_radial_extent(&self) -> Option<RadialExtent> {
        match (self.packed_meta[1] >> 9) & 0x7 {
            1 => Some(RadialExtent::ClosestSide),
            2 => Some(RadialExtent::FarthestSide),
            3 => Some(RadialExtent::ClosestCorner),
            4 => Some(RadialExtent::FarthestCorner),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_mask_radial_extent(&mut self, v: Option<RadialExtent>) {
        let bits = match v { Some(ex) => ex as u32, None => 0 };
        self.packed_meta[1] = (self.packed_meta[1] & !(0x7 << 9)) | ((bits & 0x7) << 9);
    }

    #[inline]
    pub const fn mask_extra_flags(&self) -> u8 {
        ((self.packed_meta[1] >> 12) & 0xFF) as u8
    }

    #[inline]
    const fn set_mask_extra_flags(&mut self, f: u8) {
        self.packed_meta[1] = (self.packed_meta[1] & !(0xFF << 12)) | ((f as u32) << 12);
    }

    #[inline]
    pub const fn mask_stop_from_color(&self, layer: usize) -> IssColor {
        if (self.mask_stop_color_set & (1u16 << (layer * 2))) != 0 {
            self.mask_from_color
        } else {
            IssColor::BLACK
        }
    }

    #[inline]
    pub const fn mask_stop_to_color(&self, layer: usize) -> IssColor {
        if (self.mask_stop_color_set & (1u16 << (layer * 2 + 1))) != 0 {
            self.mask_to_color
        } else {
            IssColor::TRANSPARENT
        }
    }

    #[inline]
    const fn decode_shadow_color(kind: u16, raw: IssColor) -> Option<ShadowColor> {
        match kind {
            1 => Some(ShadowColor::Color(raw)),
            2 => Some(ShadowColor::Inherit),
            3 => Some(ShadowColor::Current),
            4 => Some(ShadowColor::Initial),
            _ => None,
        }
    }

    #[inline]
    const fn encode_shadow_color(c: Option<ShadowColor>) -> (u16, IssColor) {
        match c {
            None => (0, IssColor::TRANSPARENT),
            Some(ShadowColor::Color(col)) => (1, col),
            Some(ShadowColor::Inherit) => (2, IssColor::TRANSPARENT),
            Some(ShadowColor::Current) => (3, IssColor::TRANSPARENT),
            Some(ShadowColor::Initial) => (4, IssColor::TRANSPARENT),
        }
    }

    #[inline]
    pub const fn shadow_color(&self) -> Option<ShadowColor> {
        Self::decode_shadow_color(self.shadow_flags & 0x7, self.shadow_color_raw)
    }

    #[inline]
    pub const fn set_shadow_color(&mut self, c: Option<ShadowColor>) {
        let (k, raw) = Self::encode_shadow_color(c);
        self.shadow_flags = (self.shadow_flags & !0x7) | k;
        self.shadow_color_raw = raw;
    }

    #[inline]
    pub const fn inset_shadow_color(&self) -> Option<ShadowColor> {
        Self::decode_shadow_color((self.shadow_flags >> 3) & 0x7, self.inset_shadow_color_raw)
    }

    #[inline]
    pub const fn set_inset_shadow_color(&mut self, c: Option<ShadowColor>) {
        let (k, raw) = Self::encode_shadow_color(c);
        self.shadow_flags = (self.shadow_flags & !(0x7 << 3)) | (k << 3);
        self.inset_shadow_color_raw = raw;
    }

    #[inline]
    pub const fn inset_ring_color(&self) -> Option<ShadowColor> {
        match (self.shadow_flags >> 6) & 0x3 {
            1 => Some(ShadowColor::Color(self.inset_ring_color_raw)),
            2 => Some(ShadowColor::Inherit),
            3 => Some(ShadowColor::Current),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_inset_ring_color(&mut self, c: Option<ShadowColor>) {
        let (k, raw) = match c {
            None | Some(ShadowColor::Initial) => (0u16, IssColor::TRANSPARENT),
            Some(ShadowColor::Color(col)) => (1, col),
            Some(ShadowColor::Inherit) => (2, IssColor::TRANSPARENT),
            Some(ShadowColor::Current) => (3, IssColor::TRANSPARENT),
        };
        self.shadow_flags = (self.shadow_flags & !(0x3 << 6)) | (k << 6);
        self.inset_ring_color_raw = raw;
    }

    #[inline]
    pub const fn ring_inset(&self) -> bool {
        ((self.shadow_flags >> 8) & 1) != 0
    }

    #[inline]
    pub const fn set_ring_inset(&mut self, v: bool) {
        if v {
            self.shadow_flags |= 1 << 8;
        } else {
            self.shadow_flags &= !(1 << 8);
        }
    }

    #[inline]
    pub const fn ring_color_keyword(&self) -> Option<BorderColorKeyword> {
        match (self.shadow_flags >> 9) & 0x3 {
            1 => Some(BorderColorKeyword::Inherit),
            2 => Some(BorderColorKeyword::Current),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_ring_color_keyword(&mut self, kw: Option<BorderColorKeyword>) {
        let k: u16 = match kw {
            None => 0,
            Some(BorderColorKeyword::Inherit) => 1,
            Some(BorderColorKeyword::Current) => 2,
        };
        self.shadow_flags = (self.shadow_flags & !(0x3 << 9)) | (k << 9);
    }

    #[inline]
    pub const fn text_shadow_color(&self) -> Option<ShadowColor> {
        Self::decode_shadow_color((self.shadow_flags >> 11) & 0x7, self.text_shadow_color_raw)
    }

    #[inline]
    pub const fn set_text_shadow_color(&mut self, c: Option<ShadowColor>) {
        let (k, raw) = Self::encode_shadow_color(c);
        self.shadow_flags = (self.shadow_flags & !(0x7 << 11)) | (k << 11);
        self.text_shadow_color_raw = raw;
    }

    #[inline]
    pub const fn shadow_alpha(&self) -> Option<f32> {
        Self::decode_alpha(self.shadow_alpha_q)
    }

    #[inline]
    pub const fn inset_shadow_alpha(&self) -> Option<f32> {
        Self::decode_alpha(self.inset_shadow_alpha_q)
    }

    #[inline]
    pub const fn text_shadow_alpha(&self) -> Option<f32> {
        Self::decode_alpha(self.text_shadow_alpha_q)
    }

    #[inline]
    pub const fn mask_position_x(&self) -> Option<BgCoord> {
        let ef = self.mask_extra_flags();
        if (ef & Self::EXTRA_POS_X_SET) == 0 {
            return None;
        }
        let v = Self::decode_q16(self.mask_pos_x_q);
        if (ef & Self::EXTRA_POS_X_PX) != 0 {
            Some(BgCoord::Px(v))
        } else {
            Some(BgCoord::Percent(v))
        }
    }

    #[inline]
    pub fn set_mask_position_x(&mut self, c: Option<BgCoord>) {
        let mut ef = self.mask_extra_flags();
        match c {
            None => {
                ef &= !(Self::EXTRA_POS_X_SET | Self::EXTRA_POS_X_PX);
                self.mask_pos_x_q = 0;
            }
            Some(BgCoord::Percent(p)) => {
                ef = (ef | Self::EXTRA_POS_X_SET) & !Self::EXTRA_POS_X_PX;
                self.mask_pos_x_q = Self::encode_q16(p);
            }
            Some(BgCoord::Px(px)) => {
                ef |= Self::EXTRA_POS_X_SET | Self::EXTRA_POS_X_PX;
                self.mask_pos_x_q = Self::encode_q16(px);
            }
        }
        self.set_mask_extra_flags(ef);
    }

    #[inline]
    pub const fn mask_position_y(&self) -> Option<BgCoord> {
        let ef = self.mask_extra_flags();
        if (ef & Self::EXTRA_POS_Y_SET) == 0 {
            return None;
        }
        let v = Self::decode_q16(self.mask_pos_y_q);
        if (ef & Self::EXTRA_POS_Y_PX) != 0 {
            Some(BgCoord::Px(v))
        } else {
            Some(BgCoord::Percent(v))
        }
    }

    #[inline]
    pub fn set_mask_position_y(&mut self, c: Option<BgCoord>) {
        let mut ef = self.mask_extra_flags();
        match c {
            None => {
                ef &= !(Self::EXTRA_POS_Y_SET | Self::EXTRA_POS_Y_PX);
                self.mask_pos_y_q = 0;
            }
            Some(BgCoord::Percent(p)) => {
                ef = (ef | Self::EXTRA_POS_Y_SET) & !Self::EXTRA_POS_Y_PX;
                self.mask_pos_y_q = Self::encode_q16(p);
            }
            Some(BgCoord::Px(px)) => {
                ef |= Self::EXTRA_POS_Y_SET | Self::EXTRA_POS_Y_PX;
                self.mask_pos_y_q = Self::encode_q16(px);
            }
        }
        self.set_mask_extra_flags(ef);
    }

    #[inline]
    pub const fn mask_radial_at_x(&self) -> Option<BgCoord> {
        let ef = self.mask_extra_flags();
        if (ef & Self::EXTRA_RAD_AT_X_SET) == 0 {
            return None;
        }
        let v = Self::decode_q16(self.mask_radial_at_x_q);
        if (ef & Self::EXTRA_RAD_AT_X_PX) != 0 {
            Some(BgCoord::Px(v))
        } else {
            Some(BgCoord::Percent(v))
        }
    }

    #[inline]
    pub fn set_mask_radial_at_x(&mut self, c: Option<BgCoord>) {
        let mut ef = self.mask_extra_flags();
        match c {
            None => {
                ef &= !(Self::EXTRA_RAD_AT_X_SET | Self::EXTRA_RAD_AT_X_PX);
                self.mask_radial_at_x_q = 0;
            }
            Some(BgCoord::Percent(p)) => {
                ef = (ef | Self::EXTRA_RAD_AT_X_SET) & !Self::EXTRA_RAD_AT_X_PX;
                self.mask_radial_at_x_q = Self::encode_q16(p);
            }
            Some(BgCoord::Px(px)) => {
                ef |= Self::EXTRA_RAD_AT_X_SET | Self::EXTRA_RAD_AT_X_PX;
                self.mask_radial_at_x_q = Self::encode_q16(px);
            }
        }
        self.set_mask_extra_flags(ef);
    }

    #[inline]
    pub const fn mask_radial_at_y(&self) -> Option<BgCoord> {
        let ef = self.mask_extra_flags();
        if (ef & Self::EXTRA_RAD_AT_Y_SET) == 0 {
            return None;
        }
        let v = Self::decode_q16(self.mask_radial_at_y_q);
        if (ef & Self::EXTRA_RAD_AT_Y_PX) != 0 {
            Some(BgCoord::Px(v))
        } else {
            Some(BgCoord::Percent(v))
        }
    }

    #[inline]
    pub fn set_mask_radial_at_y(&mut self, c: Option<BgCoord>) {
        let mut ef = self.mask_extra_flags();
        match c {
            None => {
                ef &= !(Self::EXTRA_RAD_AT_Y_SET | Self::EXTRA_RAD_AT_Y_PX);
                self.mask_radial_at_y_q = 0;
            }
            Some(BgCoord::Percent(p)) => {
                ef = (ef | Self::EXTRA_RAD_AT_Y_SET) & !Self::EXTRA_RAD_AT_Y_PX;
                self.mask_radial_at_y_q = Self::encode_q16(p);
            }
            Some(BgCoord::Px(px)) => {
                ef |= Self::EXTRA_RAD_AT_Y_SET | Self::EXTRA_RAD_AT_Y_PX;
                self.mask_radial_at_y_q = Self::encode_q16(px);
            }
        }
        self.set_mask_extra_flags(ef);
    }

    #[inline]
    pub const fn mask_size(&self) -> Option<BgSize> {
        let meta = self.mask_size_meta();
        match meta & 0x7 {
            1 => Some(BgSize::Auto),
            2 => Some(BgSize::Cover),
            3 => Some(BgSize::Contain),
            4 => {
                let w = match (meta >> 3) & 0x3 {
                    1 => BgSizeDim::Percent(Self::decode_q16(self.mask_size_x_q)),
                    2 => BgSizeDim::Px(Self::decode_q16(self.mask_size_x_q)),
                    _ => BgSizeDim::Auto,
                };
                let h = match (meta >> 5) & 0x3 {
                    1 => BgSizeDim::Percent(Self::decode_q16(self.mask_size_y_q)),
                    2 => BgSizeDim::Px(Self::decode_q16(self.mask_size_y_q)),
                    _ => BgSizeDim::Auto,
                };
                Some(BgSize::Custom(w, h))
            }
            _ => None,
        }
    }

    #[inline]
    pub fn set_mask_size(&mut self, v: Option<BgSize>) {
        match v {
            None => {
                self.set_mask_size_meta(0);
                self.mask_size_x_q = 0;
                self.mask_size_y_q = 0;
            }
            Some(BgSize::Auto) => {
                self.set_mask_size_meta(1);
                self.mask_size_x_q = 0;
                self.mask_size_y_q = 0;
            }
            Some(BgSize::Cover) => {
                self.set_mask_size_meta(2);
                self.mask_size_x_q = 0;
                self.mask_size_y_q = 0;
            }
            Some(BgSize::Contain) => {
                self.set_mask_size_meta(3);
                self.mask_size_x_q = 0;
                self.mask_size_y_q = 0;
            }
            Some(BgSize::Custom(w, h)) => {
                let (wc, wv) = match w {
                    BgSizeDim::Auto => (0u8, 0i16),
                    BgSizeDim::Percent(p) => (1, Self::encode_q16(p)),
                    BgSizeDim::Px(px) => (2, Self::encode_q16(px)),
                };
                let (hc, hv) = match h {
                    BgSizeDim::Auto => (0u8, 0i16),
                    BgSizeDim::Percent(p) => (1, Self::encode_q16(p)),
                    BgSizeDim::Px(px) => (2, Self::encode_q16(px)),
                };
                self.set_mask_size_meta(4 | ((wc & 0x3) << 3) | ((hc & 0x3) << 5));
                self.mask_size_x_q = wv;
                self.mask_size_y_q = hv;
            }
        }
    }

    #[inline]
    pub const fn mask_linear_angle(&self) -> Option<f32> {
        if self.mask_linear_angle_q == Self::ANGLE_UNSET {
            None
        } else {
            Some(Self::decode_q16(self.mask_linear_angle_q))
        }
    }

    #[inline]
    pub const fn mask_conic_angle(&self) -> Option<f32> {
        if self.mask_conic_angle_q == Self::ANGLE_UNSET {
            None
        } else {
            Some(Self::decode_q16(self.mask_conic_angle_q))
        }
    }

    #[inline]
    pub const fn mask_stop_from_pos(&self, layer: usize) -> Option<BgCoord> {
        let Some(v) = MaskStops::decode_pos(self.mask_stop_pos[layer][0]) else {
            return None;
        };
        if (self.mask_stop_units & (1u16 << (layer * 2))) != 0 {
            Some(BgCoord::Px(v))
        } else {
            Some(BgCoord::Percent(v))
        }
    }

    #[inline]
    pub const fn mask_stop_to_pos(&self, layer: usize) -> Option<BgCoord> {
        let Some(v) = MaskStops::decode_pos(self.mask_stop_pos[layer][1]) else {
            return None;
        };
        if (self.mask_stop_units & (1u16 << (layer * 2 + 1))) != 0 {
            Some(BgCoord::Px(v))
        } else {
            Some(BgCoord::Percent(v))
        }
    }

    #[inline]
    pub const fn has_active_mask(&self) -> bool {
        (self.mask_flags & Self::MASK_NONE) == 0
            && (self.mask_flags & (Self::MASK_GRADIENT_BITS | Self::MASK_ARBITRARY)) != 0
    }

    #[inline]
    pub const fn has_active_text_shadow(&self) -> bool {
        matches!(
            self.text_shadow(),
            Some(
                TextShadowPreset::TwoXs
                    | TextShadowPreset::Xs
                    | TextShadowPreset::Sm
                    | TextShadowPreset::Md
                    | TextShadowPreset::Lg
                    | TextShadowPreset::Custom
            )
        )
    }

    #[inline]
    pub const fn needs_container_effects(&self) -> bool {
        let has_shadow_color = (self.shadow_flags & 0x7) != 0 && (self.shadow_flags & 0x7) != 4;
        has_shadow_color
            || self.shadow_alpha_q != Self::ALPHA_UNSET
            || matches!(
                self.inset_shadow(),
                Some(
                    InsetShadowPreset::TwoXs
                        | InsetShadowPreset::Xs
                        | InsetShadowPreset::Sm
                        | InsetShadowPreset::Custom
                )
            )
            || (self.inset_ring_width_q != Self::WIDTH_UNSET && self.inset_ring_width_q > 0)
            || self.ring_inset()
            || (self.mix_blend_mode().is_some()
                && !matches!(self.mix_blend_mode(), Some(MixBlendMode::Normal)))
            || (self.bg_blend_mode().is_some()
                && !matches!(self.bg_blend_mode(), Some(BgBlendMode::Normal)))
            || self.has_active_mask()
    }

    pub const fn is_empty(&self) -> bool {
        self.packed_meta[0] == 0
            && self.packed_meta[1] == 0
            && self.shadow_flags == 0
            && self.shadow_alpha_q == Self::ALPHA_UNSET
            && self.inset_shadow_alpha_q == Self::ALPHA_UNSET
            && self.text_shadow_alpha_q == Self::ALPHA_UNSET
            && self.inset_ring_width_q == Self::WIDTH_UNSET
            && self.mask_flags == 0
            && self.mask_linear_angle_q == Self::ANGLE_UNSET
            && self.mask_conic_angle_q == Self::ANGLE_UNSET
            && self.outer_shadow_custom.dx_q == 0
            && self.outer_shadow_custom.dy_q == 0
            && self.outer_shadow_custom.blur_q == 0
            && self.outer_shadow_custom.spread_q == 0
            && self.outer_shadow_custom.color.a == 0
            && self.inset_shadow_custom.dx_q == 0
            && self.inset_shadow_custom.dy_q == 0
            && self.inset_shadow_custom.blur_q == 0
            && self.inset_shadow_custom.spread_q == 0
            && self.inset_shadow_custom.color.a == 0
            && self.text_shadow_custom.dx_q == 0
            && self.text_shadow_custom.dy_q == 0
            && self.text_shadow_custom.blur_q == 0
            && self.text_shadow_custom.color.a == 0
    }
}

/// Out-of-line Section 9 Filters & Backdrop Filters storage (`<= 96 bytes`, 0 bytes on simple widgets):
/// element `filter` (`blur`, `brightness`, `contrast`, `drop-shadow` + color/alpha, `grayscale`,
/// `hue-rotate`, `invert`, `saturate`, `sepia`, `filter-none`, `filter-[...]`) and all 10
/// `backdrop-filter` counterparts (`backdrop-blur`, `backdrop-brightness`, `backdrop-contrast`,
/// `backdrop-grayscale`, `backdrop-hue-rotate`, `backdrop-invert`, `backdrop-opacity`,
/// `backdrop-saturate`, `backdrop-sepia`, `backdrop-filter-none`, `backdrop-filter-[...]`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColdFilters {
    /// Element filter bitflags + packed `DropShadowPreset` (bits 11..15) + `ShadowColor` kind (bits 15..18).
    pub filter_flags: u32,
    /// Backdrop filter bitflags.
    pub backdrop_flags: u32,
    /// Custom arbitrary `drop-shadow-[...]` layer (`12 B`).
    pub drop_shadow_custom: CompactShadow,
    /// Explicit color for colored `drop-shadow-<color>` (`4 B`).
    pub drop_shadow_color_raw: IssColor,
    /// Fixed-point alpha modifier `0..=10000` (`0xFFFF` = unset) for `drop-shadow-*/<alpha>`.
    pub drop_shadow_alpha_q: u16,
    /// Element `blur` radius in 1/16 px.
    pub blur_q: u16,
    /// Element `brightness` factor in 1/1000 (`1000` = 100%).
    pub brightness_q: u16,
    /// Element `contrast` factor in 1/1000 (`1000` = 100%).
    pub contrast_q: u16,
    /// Element `grayscale` factor in 1/1000 (`1000` = 100%).
    pub grayscale_q: u16,
    /// Element `hue-rotate` angle in 1/16 deg (signed).
    pub hue_rotate_q: i16,
    /// Element `invert` factor in 1/1000 (`1000` = 100%).
    pub invert_q: u16,
    /// Element `saturate` factor in 1/1000 (`1000` = 100%).
    pub saturate_q: u16,
    /// Element `sepia` factor in 1/1000 (`1000` = 100%).
    pub sepia_q: u16,
    /// Backdrop `backdrop-blur` radius in 1/16 px.
    pub backdrop_blur_q: u16,
    /// Backdrop `backdrop-brightness` factor in 1/1000.
    pub backdrop_brightness_q: u16,
    /// Backdrop `backdrop-contrast` factor in 1/1000.
    pub backdrop_contrast_q: u16,
    /// Backdrop `backdrop-grayscale` factor in 1/1000.
    pub backdrop_grayscale_q: u16,
    /// Backdrop `backdrop-hue-rotate` angle in 1/16 deg (signed).
    pub backdrop_hue_rotate_q: i16,
    /// Backdrop `backdrop-invert` factor in 1/1000.
    pub backdrop_invert_q: u16,
    /// Backdrop `backdrop-opacity` factor in 1/1000 (`1000` = 100%).
    pub backdrop_opacity_q: u16,
    /// Backdrop `backdrop-saturate` factor in 1/1000.
    pub backdrop_saturate_q: u16,
    /// Backdrop `backdrop-sepia` factor in 1/1000.
    pub backdrop_sepia_q: u16,
}

impl Default for ColdFilters {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl ColdFilters {
    pub const ALPHA_UNSET: u16 = 0xFFFF;

    // Element filter flag bits
    pub const FILTER_NONE: u32 = 1 << 0;
    pub const HAS_BLUR: u32 = 1 << 1;
    pub const HAS_BRIGHTNESS: u32 = 1 << 2;
    pub const HAS_CONTRAST: u32 = 1 << 3;
    pub const HAS_GRAYSCALE: u32 = 1 << 4;
    pub const HAS_HUE_ROTATE: u32 = 1 << 5;
    pub const HAS_INVERT: u32 = 1 << 6;
    pub const HAS_SATURATE: u32 = 1 << 7;
    pub const HAS_SEPIA: u32 = 1 << 8;
    pub const HAS_ARBITRARY_FILTER: u32 = 1 << 9;
    pub const FILTER_BLUR_NONE: u32 = 1 << 10;
    const DS_PRESET_SHIFT: u32 = 11;
    const DS_PRESET_MASK: u32 = 0xF << Self::DS_PRESET_SHIFT;
    const DS_COLOR_SHIFT: u32 = 15;
    const DS_COLOR_MASK: u32 = 0x7 << Self::DS_COLOR_SHIFT;

    // Backdrop filter flag bits
    pub const BACKDROP_NONE: u32 = 1 << 0;
    pub const HAS_BACKDROP_BLUR: u32 = 1 << 1;
    pub const HAS_BACKDROP_BRIGHTNESS: u32 = 1 << 2;
    pub const HAS_BACKDROP_CONTRAST: u32 = 1 << 3;
    pub const HAS_BACKDROP_GRAYSCALE: u32 = 1 << 4;
    pub const HAS_BACKDROP_HUE_ROTATE: u32 = 1 << 5;
    pub const HAS_BACKDROP_INVERT: u32 = 1 << 6;
    pub const HAS_BACKDROP_OPACITY: u32 = 1 << 7;
    pub const HAS_BACKDROP_SATURATE: u32 = 1 << 8;
    pub const HAS_BACKDROP_SEPIA: u32 = 1 << 9;
    pub const HAS_ARBITRARY_BACKDROP: u32 = 1 << 10;
    pub const BACKDROP_BLUR_NONE: u32 = 1 << 11;

    pub const EMPTY: Self = Self {
        filter_flags: 0,
        backdrop_flags: 0,
        drop_shadow_custom: CompactShadow::ZERO,
        drop_shadow_color_raw: IssColor::TRANSPARENT,
        drop_shadow_alpha_q: Self::ALPHA_UNSET,
        blur_q: 0,
        brightness_q: 1000,
        contrast_q: 1000,
        grayscale_q: 0,
        hue_rotate_q: 0,
        invert_q: 0,
        saturate_q: 1000,
        sepia_q: 0,
        backdrop_blur_q: 0,
        backdrop_brightness_q: 1000,
        backdrop_contrast_q: 1000,
        backdrop_grayscale_q: 0,
        backdrop_hue_rotate_q: 0,
        backdrop_invert_q: 0,
        backdrop_opacity_q: 1000,
        backdrop_saturate_q: 1000,
        backdrop_sepia_q: 0,
    };

    #[inline]
    pub fn encode_blur_q16(px: f32) -> u16 {
        (px.max(0.0) * 16.0).round().clamp(0.0, f32::from(u16::MAX)) as u16
    }

    #[inline]
    pub const fn decode_blur_q16(q: u16) -> f32 {
        (q as f32) / 16.0
    }

    #[inline]
    pub fn encode_factor_q1000(factor: f32) -> u16 {
        (factor.max(0.0) * 1000.0)
            .round()
            .clamp(0.0, f32::from(u16::MAX)) as u16
    }

    #[inline]
    pub const fn decode_factor_q1000(q: u16) -> f32 {
        (q as f32) / 1000.0
    }

    #[inline]
    pub fn encode_deg_q16(deg: f32) -> i16 {
        (deg * 16.0)
            .round()
            .clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16
    }

    #[inline]
    pub const fn decode_deg_q16(q: i16) -> f32 {
        (q as f32) / 16.0
    }

    #[inline]
    pub const fn filter_none(&self) -> bool {
        (self.filter_flags & Self::FILTER_NONE) != 0
    }

    #[inline]
    pub fn set_filter_none(&mut self) {
        self.filter_flags = Self::FILTER_NONE;
        self.drop_shadow_custom = CompactShadow::ZERO;
        self.drop_shadow_color_raw = IssColor::TRANSPARENT;
        self.drop_shadow_alpha_q = Self::ALPHA_UNSET;
        self.blur_q = 0;
        self.brightness_q = 1000;
        self.contrast_q = 1000;
        self.grayscale_q = 0;
        self.hue_rotate_q = 0;
        self.invert_q = 0;
        self.saturate_q = 1000;
        self.sepia_q = 0;
    }

    #[inline]
    pub const fn backdrop_filter_none(&self) -> bool {
        (self.backdrop_flags & Self::BACKDROP_NONE) != 0
    }

    #[inline]
    pub fn set_backdrop_filter_none(&mut self) {
        self.backdrop_flags = Self::BACKDROP_NONE;
        self.backdrop_blur_q = 0;
        self.backdrop_brightness_q = 1000;
        self.backdrop_contrast_q = 1000;
        self.backdrop_grayscale_q = 0;
        self.backdrop_hue_rotate_q = 0;
        self.backdrop_invert_q = 0;
        self.backdrop_opacity_q = 1000;
        self.backdrop_saturate_q = 1000;
        self.backdrop_sepia_q = 0;
    }

    // --- Element Filter Getters & Setters ---

    #[inline]
    pub const fn blur(&self) -> Option<f32> {
        if (self.filter_flags & Self::HAS_BLUR) != 0 {
            Some(Self::decode_blur_q16(self.blur_q))
        } else {
            None
        }
    }

    #[inline]
    pub const fn blur_none(&self) -> bool {
        (self.filter_flags & Self::FILTER_BLUR_NONE) != 0
    }

    #[inline]
    pub fn set_blur(&mut self, px: f32) {
        self.filter_flags = (self.filter_flags
            & !(Self::FILTER_NONE | Self::HAS_ARBITRARY_FILTER | Self::FILTER_BLUR_NONE))
            | Self::HAS_BLUR;
        self.blur_q = Self::encode_blur_q16(px);
    }

    #[inline]
    pub fn set_blur_none(&mut self) {
        self.filter_flags = (self.filter_flags
            & !(Self::FILTER_NONE | Self::HAS_ARBITRARY_FILTER | Self::HAS_BLUR))
            | Self::FILTER_BLUR_NONE;
        self.blur_q = 0;
    }

    #[inline]
    pub const fn brightness(&self) -> Option<f32> {
        if (self.filter_flags & Self::HAS_BRIGHTNESS) != 0 {
            Some(Self::decode_factor_q1000(self.brightness_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_brightness(&mut self, factor: f32) {
        self.filter_flags =
            (self.filter_flags & !(Self::FILTER_NONE | Self::HAS_ARBITRARY_FILTER))
                | Self::HAS_BRIGHTNESS;
        self.brightness_q = Self::encode_factor_q1000(factor);
    }

    #[inline]
    pub const fn contrast(&self) -> Option<f32> {
        if (self.filter_flags & Self::HAS_CONTRAST) != 0 {
            Some(Self::decode_factor_q1000(self.contrast_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_contrast(&mut self, factor: f32) {
        self.filter_flags =
            (self.filter_flags & !(Self::FILTER_NONE | Self::HAS_ARBITRARY_FILTER))
                | Self::HAS_CONTRAST;
        self.contrast_q = Self::encode_factor_q1000(factor);
    }

    #[inline]
    pub const fn grayscale(&self) -> Option<f32> {
        if (self.filter_flags & Self::HAS_GRAYSCALE) != 0 {
            Some(Self::decode_factor_q1000(self.grayscale_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_grayscale(&mut self, factor: f32) {
        self.filter_flags =
            (self.filter_flags & !(Self::FILTER_NONE | Self::HAS_ARBITRARY_FILTER))
                | Self::HAS_GRAYSCALE;
        self.grayscale_q = Self::encode_factor_q1000(factor.clamp(0.0, 1.0));
    }

    #[inline]
    pub const fn hue_rotate(&self) -> Option<f32> {
        if (self.filter_flags & Self::HAS_HUE_ROTATE) != 0 {
            Some(Self::decode_deg_q16(self.hue_rotate_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_hue_rotate(&mut self, deg: f32) {
        self.filter_flags =
            (self.filter_flags & !(Self::FILTER_NONE | Self::HAS_ARBITRARY_FILTER))
                | Self::HAS_HUE_ROTATE;
        self.hue_rotate_q = Self::encode_deg_q16(deg);
    }

    #[inline]
    pub const fn invert(&self) -> Option<f32> {
        if (self.filter_flags & Self::HAS_INVERT) != 0 {
            Some(Self::decode_factor_q1000(self.invert_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_invert(&mut self, factor: f32) {
        self.filter_flags =
            (self.filter_flags & !(Self::FILTER_NONE | Self::HAS_ARBITRARY_FILTER))
                | Self::HAS_INVERT;
        self.invert_q = Self::encode_factor_q1000(factor.clamp(0.0, 1.0));
    }

    #[inline]
    pub const fn saturate(&self) -> Option<f32> {
        if (self.filter_flags & Self::HAS_SATURATE) != 0 {
            Some(Self::decode_factor_q1000(self.saturate_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_saturate(&mut self, factor: f32) {
        self.filter_flags =
            (self.filter_flags & !(Self::FILTER_NONE | Self::HAS_ARBITRARY_FILTER))
                | Self::HAS_SATURATE;
        self.saturate_q = Self::encode_factor_q1000(factor);
    }

    #[inline]
    pub const fn sepia(&self) -> Option<f32> {
        if (self.filter_flags & Self::HAS_SEPIA) != 0 {
            Some(Self::decode_factor_q1000(self.sepia_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_sepia(&mut self, factor: f32) {
        self.filter_flags =
            (self.filter_flags & !(Self::FILTER_NONE | Self::HAS_ARBITRARY_FILTER))
                | Self::HAS_SEPIA;
        self.sepia_q = Self::encode_factor_q1000(factor.clamp(0.0, 1.0));
    }

    #[inline]
    pub const fn drop_shadow(&self) -> Option<DropShadowPreset> {
        match (self.filter_flags >> Self::DS_PRESET_SHIFT) & 0xF {
            1 => Some(DropShadowPreset::None),
            2 => Some(DropShadowPreset::Xs),
            3 => Some(DropShadowPreset::Sm),
            4 => Some(DropShadowPreset::Md),
            5 => Some(DropShadowPreset::Lg),
            6 => Some(DropShadowPreset::Xl),
            7 => Some(DropShadowPreset::TwoXl),
            8 => Some(DropShadowPreset::Custom),
            _ => None,
        }
    }

    #[inline]
    pub fn set_drop_shadow(&mut self, preset: Option<DropShadowPreset>) {
        let code = match preset {
            Some(p) => p as u32,
            None => 0,
        };
        self.filter_flags = (self.filter_flags
            & !(Self::FILTER_NONE | Self::HAS_ARBITRARY_FILTER | Self::DS_PRESET_MASK))
            | ((code & 0xF) << Self::DS_PRESET_SHIFT);
        // Changing or clearing drop-shadow preset resets any prior `/<alpha>` modifier
        // (matching Tailwind CSS v4 `--tw-drop-shadow-alpha: 100%`).
        self.drop_shadow_alpha_q = Self::ALPHA_UNSET;
    }

    #[inline]
    pub const fn drop_shadow_color(&self) -> Option<ShadowColor> {
        match (self.filter_flags >> Self::DS_COLOR_SHIFT) & 0x7 {
            1 => Some(ShadowColor::Color(self.drop_shadow_color_raw)),
            2 => Some(ShadowColor::Inherit),
            3 => Some(ShadowColor::Current),
            4 => Some(ShadowColor::Initial),
            _ => None,
        }
    }

    #[inline]
    pub fn set_drop_shadow_color(&mut self, color: Option<ShadowColor>) {
        let code = match color {
            None => 0,
            Some(ShadowColor::Color(c)) => {
                self.drop_shadow_color_raw = c;
                1
            }
            Some(ShadowColor::Inherit) => 2,
            Some(ShadowColor::Current) => 3,
            Some(ShadowColor::Initial) => 4,
        };
        self.filter_flags =
            (self.filter_flags & !Self::DS_COLOR_MASK) | ((code & 0x7) << Self::DS_COLOR_SHIFT);
    }

    #[inline]
    pub const fn drop_shadow_alpha(&self) -> Option<f32> {
        ColdEffects::decode_alpha(self.drop_shadow_alpha_q)
    }

    #[inline]
    pub fn set_drop_shadow_alpha(&mut self, a: f32) {
        self.drop_shadow_alpha_q = ColdEffects::encode_alpha(a);
    }

    // --- Backdrop Filter Getters & Setters ---

    #[inline]
    pub const fn backdrop_blur(&self) -> Option<f32> {
        if (self.backdrop_flags & Self::HAS_BACKDROP_BLUR) != 0 {
            Some(Self::decode_blur_q16(self.backdrop_blur_q))
        } else {
            None
        }
    }

    #[inline]
    pub const fn backdrop_blur_none(&self) -> bool {
        (self.backdrop_flags & Self::BACKDROP_BLUR_NONE) != 0
    }

    #[inline]
    pub fn set_backdrop_blur(&mut self, px: f32) {
        self.backdrop_flags = (self.backdrop_flags
            & !(Self::BACKDROP_NONE | Self::HAS_ARBITRARY_BACKDROP | Self::BACKDROP_BLUR_NONE))
            | Self::HAS_BACKDROP_BLUR;
        self.backdrop_blur_q = Self::encode_blur_q16(px);
    }

    #[inline]
    pub fn set_backdrop_blur_none(&mut self) {
        self.backdrop_flags = (self.backdrop_flags
            & !(Self::BACKDROP_NONE | Self::HAS_ARBITRARY_BACKDROP | Self::HAS_BACKDROP_BLUR))
            | Self::BACKDROP_BLUR_NONE;
        self.backdrop_blur_q = 0;
    }

    #[inline]
    pub const fn backdrop_brightness(&self) -> Option<f32> {
        if (self.backdrop_flags & Self::HAS_BACKDROP_BRIGHTNESS) != 0 {
            Some(Self::decode_factor_q1000(self.backdrop_brightness_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_backdrop_brightness(&mut self, factor: f32) {
        self.backdrop_flags =
            (self.backdrop_flags & !(Self::BACKDROP_NONE | Self::HAS_ARBITRARY_BACKDROP))
                | Self::HAS_BACKDROP_BRIGHTNESS;
        self.backdrop_brightness_q = Self::encode_factor_q1000(factor);
    }

    #[inline]
    pub const fn backdrop_contrast(&self) -> Option<f32> {
        if (self.backdrop_flags & Self::HAS_BACKDROP_CONTRAST) != 0 {
            Some(Self::decode_factor_q1000(self.backdrop_contrast_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_backdrop_contrast(&mut self, factor: f32) {
        self.backdrop_flags =
            (self.backdrop_flags & !(Self::BACKDROP_NONE | Self::HAS_ARBITRARY_BACKDROP))
                | Self::HAS_BACKDROP_CONTRAST;
        self.backdrop_contrast_q = Self::encode_factor_q1000(factor);
    }

    #[inline]
    pub const fn backdrop_grayscale(&self) -> Option<f32> {
        if (self.backdrop_flags & Self::HAS_BACKDROP_GRAYSCALE) != 0 {
            Some(Self::decode_factor_q1000(self.backdrop_grayscale_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_backdrop_grayscale(&mut self, factor: f32) {
        self.backdrop_flags =
            (self.backdrop_flags & !(Self::BACKDROP_NONE | Self::HAS_ARBITRARY_BACKDROP))
                | Self::HAS_BACKDROP_GRAYSCALE;
        self.backdrop_grayscale_q = Self::encode_factor_q1000(factor.clamp(0.0, 1.0));
    }

    #[inline]
    pub const fn backdrop_hue_rotate(&self) -> Option<f32> {
        if (self.backdrop_flags & Self::HAS_BACKDROP_HUE_ROTATE) != 0 {
            Some(Self::decode_deg_q16(self.backdrop_hue_rotate_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_backdrop_hue_rotate(&mut self, deg: f32) {
        self.backdrop_flags =
            (self.backdrop_flags & !(Self::BACKDROP_NONE | Self::HAS_ARBITRARY_BACKDROP))
                | Self::HAS_BACKDROP_HUE_ROTATE;
        self.backdrop_hue_rotate_q = Self::encode_deg_q16(deg);
    }

    #[inline]
    pub const fn backdrop_invert(&self) -> Option<f32> {
        if (self.backdrop_flags & Self::HAS_BACKDROP_INVERT) != 0 {
            Some(Self::decode_factor_q1000(self.backdrop_invert_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_backdrop_invert(&mut self, factor: f32) {
        self.backdrop_flags =
            (self.backdrop_flags & !(Self::BACKDROP_NONE | Self::HAS_ARBITRARY_BACKDROP))
                | Self::HAS_BACKDROP_INVERT;
        self.backdrop_invert_q = Self::encode_factor_q1000(factor.clamp(0.0, 1.0));
    }

    #[inline]
    pub const fn backdrop_opacity(&self) -> Option<f32> {
        if (self.backdrop_flags & Self::HAS_BACKDROP_OPACITY) != 0 {
            Some(Self::decode_factor_q1000(self.backdrop_opacity_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_backdrop_opacity(&mut self, factor: f32) {
        self.backdrop_flags =
            (self.backdrop_flags & !(Self::BACKDROP_NONE | Self::HAS_ARBITRARY_BACKDROP))
                | Self::HAS_BACKDROP_OPACITY;
        self.backdrop_opacity_q = Self::encode_factor_q1000(factor.clamp(0.0, 1.0));
    }

    #[inline]
    pub const fn backdrop_saturate(&self) -> Option<f32> {
        if (self.backdrop_flags & Self::HAS_BACKDROP_SATURATE) != 0 {
            Some(Self::decode_factor_q1000(self.backdrop_saturate_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_backdrop_saturate(&mut self, factor: f32) {
        self.backdrop_flags =
            (self.backdrop_flags & !(Self::BACKDROP_NONE | Self::HAS_ARBITRARY_BACKDROP))
                | Self::HAS_BACKDROP_SATURATE;
        self.backdrop_saturate_q = Self::encode_factor_q1000(factor);
    }

    #[inline]
    pub const fn backdrop_sepia(&self) -> Option<f32> {
        if (self.backdrop_flags & Self::HAS_BACKDROP_SEPIA) != 0 {
            Some(Self::decode_factor_q1000(self.backdrop_sepia_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_backdrop_sepia(&mut self, factor: f32) {
        self.backdrop_flags =
            (self.backdrop_flags & !(Self::BACKDROP_NONE | Self::HAS_ARBITRARY_BACKDROP))
                | Self::HAS_BACKDROP_SEPIA;
        self.backdrop_sepia_q = Self::encode_factor_q1000(factor.clamp(0.0, 1.0));
    }

    /// Returns `true` when at least one non-identity element filter requires pixel processing.
    #[inline]
    pub const fn has_active_element_filter(&self) -> bool {
        if (self.filter_flags & Self::FILTER_NONE) != 0 {
            return false;
        }
        if (self.filter_flags & Self::HAS_BLUR) != 0 && self.blur_q > 0 {
            return true;
        }
        if (self.filter_flags & Self::HAS_BRIGHTNESS) != 0 && self.brightness_q != 1000 {
            return true;
        }
        if (self.filter_flags & Self::HAS_CONTRAST) != 0 && self.contrast_q != 1000 {
            return true;
        }
        if (self.filter_flags & Self::HAS_GRAYSCALE) != 0 && self.grayscale_q > 0 {
            return true;
        }
        if (self.filter_flags & Self::HAS_HUE_ROTATE) != 0 && (self.hue_rotate_q % (360 * 16)) != 0
        {
            return true;
        }
        if (self.filter_flags & Self::HAS_INVERT) != 0 && self.invert_q > 0 {
            return true;
        }
        if (self.filter_flags & Self::HAS_SATURATE) != 0 && self.saturate_q != 1000 {
            return true;
        }
        if (self.filter_flags & Self::HAS_SEPIA) != 0 && self.sepia_q > 0 {
            return true;
        }
        let ds_code = (self.filter_flags >> Self::DS_PRESET_SHIFT) & 0xF;
        ds_code >= 2 && ds_code <= 8
    }

    /// Returns `true` when at least one non-identity backdrop filter requires backdrop capture.
    #[inline]
    pub const fn has_active_backdrop_filter(&self) -> bool {
        if (self.backdrop_flags & Self::BACKDROP_NONE) != 0 {
            return false;
        }
        if (self.backdrop_flags & Self::HAS_BACKDROP_BLUR) != 0 && self.backdrop_blur_q > 0 {
            return true;
        }
        if (self.backdrop_flags & Self::HAS_BACKDROP_BRIGHTNESS) != 0
            && self.backdrop_brightness_q != 1000
        {
            return true;
        }
        if (self.backdrop_flags & Self::HAS_BACKDROP_CONTRAST) != 0
            && self.backdrop_contrast_q != 1000
        {
            return true;
        }
        if (self.backdrop_flags & Self::HAS_BACKDROP_GRAYSCALE) != 0
            && self.backdrop_grayscale_q > 0
        {
            return true;
        }
        if (self.backdrop_flags & Self::HAS_BACKDROP_HUE_ROTATE) != 0
            && (self.backdrop_hue_rotate_q % (360 * 16)) != 0
        {
            return true;
        }
        if (self.backdrop_flags & Self::HAS_BACKDROP_INVERT) != 0 && self.backdrop_invert_q > 0 {
            return true;
        }
        if (self.backdrop_flags & Self::HAS_BACKDROP_OPACITY) != 0
            && self.backdrop_opacity_q < 1000
        {
            return true;
        }
        if (self.backdrop_flags & Self::HAS_BACKDROP_SATURATE) != 0
            && self.backdrop_saturate_q != 1000
        {
            return true;
        }
        if (self.backdrop_flags & Self::HAS_BACKDROP_SEPIA) != 0 && self.backdrop_sepia_q > 0 {
            return true;
        }
        false
    }

    #[inline]
    pub const fn needs_container_filters(&self) -> bool {
        self.has_active_element_filter() || self.has_active_backdrop_filter()
    }

    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.filter_flags == 0
            && self.backdrop_flags == 0
            && self.drop_shadow_alpha_q == Self::ALPHA_UNSET
            && self.drop_shadow_custom.dx_q == 0
            && self.drop_shadow_custom.dy_q == 0
            && self.drop_shadow_custom.blur_q == 0
            && self.drop_shadow_custom.color.a == 0
    }
}

/// CSS `border-collapse` (#140: `border-collapse`, `border-separate`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BorderCollapse {
    Collapse = 1,
    Separate = 2,
}

impl BorderCollapse {
    #[inline]
    pub const fn to_css(self) -> &'static str {
        match self {
            Self::Collapse => "collapse",
            Self::Separate => "separate",
        }
    }
}

/// CSS `table-layout` (#142: `table-auto`, `table-fixed`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TableLayout {
    Auto = 1,
    Fixed = 2,
}

impl TableLayout {
    #[inline]
    pub const fn to_css(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Fixed => "fixed",
        }
    }
}

/// CSS `caption-side` (#143: `caption-top`, `caption-bottom`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum CaptionSide {
    Top = 1,
    Bottom = 2,
}

impl CaptionSide {
    #[inline]
    pub const fn to_css(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Bottom => "bottom",
        }
    }
}

/// CSS `backface-visibility` (#150: `backface-visible`, `backface-hidden`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BackfaceVisibility {
    Visible = 1,
    Hidden = 2,
}

impl BackfaceVisibility {
    #[inline]
    pub const fn to_css(self) -> &'static str {
        match self {
            Self::Visible => "visible",
            Self::Hidden => "hidden",
        }
    }
}

/// CSS `transform-style` (#158: `transform-flat`, `transform-3d`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TransformStyle {
    Flat = 1,
    Preserve3d = 2,
}

impl TransformStyle {
    #[inline]
    pub const fn to_css(self) -> &'static str {
        match self {
            Self::Flat => "flat",
            Self::Preserve3d => "preserve-3d",
        }
    }
}

/// Compact out-of-line storage (`64 B`, single CPU cache line, hard budget `<= 64 B`) for
/// Section 10 Tables (`#140..#143`) and Section 12 Transforms & Zoom (`#150..#160`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColdTransforms {
    /// Bitpacked table enums, backface/transform-style, perspective, rotate/scale/skew/transform flags.
    pub flags: u32,
    /// Bitpacked origin, translate, 3D, and zoom flags.
    pub flags2: u32,
    /// Independent `translate` X (px or % per `TRANSLATE_X_IS_PCT`).
    pub translate_x: f32,
    /// Independent `translate` Y (px or % per `TRANSLATE_Y_IS_PCT`).
    pub translate_y: f32,
    /// Independent `translate` Z (px).
    pub translate_z: f32,
    /// `transform-origin` X (% or px per `ORIGIN_X_IS_PX`, default 50%).
    pub origin_x: f32,
    /// `transform-origin` Y (% or px per `ORIGIN_Y_IS_PX`, default 50%).
    pub origin_y: f32,
    /// `perspective-origin` X (% or px per `PERSP_ORIGIN_X_IS_PX`, default 50%).
    pub persp_origin_x: f32,
    /// `perspective-origin` Y (% or px per `PERSP_ORIGIN_Y_IS_PX`, default 50%).
    pub persp_origin_y: f32,
    /// Independent `rotate` angle in 1/16 deg.
    pub rotate_q: i16,
    /// `transform` `rotateX(...)` angle in 1/16 deg.
    pub rotate_x_q: i16,
    /// `transform` `rotateY(...)` angle in 1/16 deg.
    pub rotate_y_q: i16,
    /// `transform` `rotateZ(...)` angle in 1/16 deg.
    pub rotate_z_q: i16,
    /// Independent `scale` X in 1/1000 (`1000` = 100%, signed for `-scale-*`).
    pub scale_x_q: i16,
    /// Independent `scale` Y in 1/1000.
    pub scale_y_q: i16,
    /// Independent `scale` Z in 1/1000.
    pub scale_z_q: i16,
    /// `transform` `skewX(...)` angle in 1/16 deg.
    pub skew_x_q: i16,
    /// `transform` `skewY(...)` angle in 1/16 deg.
    pub skew_y_q: i16,
    /// `transform-origin` Z in 1/16 px.
    pub origin_z_q: i16,
    /// `perspective` distance in 1/4 px (`0..16383.75 px`, exact for all Tailwind presets & 0.25px steps).
    pub perspective_q: u16,
    /// Table `border-spacing` X in 1/16 px.
    pub border_spacing_x_q: u16,
    /// Table `border-spacing` Y in 1/16 px.
    pub border_spacing_y_q: u16,
    /// CSS `zoom` factor in 1/1000 (`1000` = 100% / `normal`).
    pub zoom_q: u16,
}

impl Default for ColdTransforms {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl ColdTransforms {
    // flags bit layout (32 bits)
    const BORDER_COLLAPSE_SHIFT: u32 = 0;
    const BORDER_COLLAPSE_MASK: u32 = 0x3 << Self::BORDER_COLLAPSE_SHIFT;
    const TABLE_LAYOUT_SHIFT: u32 = 2;
    const TABLE_LAYOUT_MASK: u32 = 0x3 << Self::TABLE_LAYOUT_SHIFT;
    const CAPTION_SIDE_SHIFT: u32 = 4;
    const CAPTION_SIDE_MASK: u32 = 0x3 << Self::CAPTION_SIDE_SHIFT;
    pub const HAS_BORDER_SPACING_X: u32 = 1 << 6;
    pub const HAS_BORDER_SPACING_Y: u32 = 1 << 7;
    const BACKFACE_SHIFT: u32 = 8;
    const BACKFACE_MASK: u32 = 0x3 << Self::BACKFACE_SHIFT;
    const TRANSFORM_STYLE_SHIFT: u32 = 10;
    const TRANSFORM_STYLE_MASK: u32 = 0x3 << Self::TRANSFORM_STYLE_SHIFT;
    pub const HAS_PERSPECTIVE: u32 = 1 << 12;
    pub const PERSPECTIVE_NONE: u32 = 1 << 13;
    pub const HAS_PERSP_ORIGIN_X: u32 = 1 << 14;
    pub const HAS_PERSP_ORIGIN_Y: u32 = 1 << 15;
    pub const PERSP_ORIGIN_X_IS_PX: u32 = 1 << 16;
    pub const PERSP_ORIGIN_Y_IS_PX: u32 = 1 << 17;
    pub const HAS_ROTATE: u32 = 1 << 18;
    pub const ROTATE_NONE: u32 = 1 << 19;
    pub const HAS_ROTATE_X: u32 = 1 << 20;
    pub const HAS_ROTATE_Y: u32 = 1 << 21;
    pub const HAS_ROTATE_Z: u32 = 1 << 22;
    pub const HAS_SCALE_X: u32 = 1 << 23;
    pub const HAS_SCALE_Y: u32 = 1 << 24;
    pub const HAS_SCALE_Z: u32 = 1 << 25;
    pub const SCALE_3D: u32 = 1 << 26;
    pub const SCALE_NONE: u32 = 1 << 27;
    pub const HAS_SKEW_X: u32 = 1 << 28;
    pub const HAS_SKEW_Y: u32 = 1 << 29;
    pub const TRANSFORM_NONE: u32 = 1 << 30;
    pub const TRANSFORM_GPU: u32 = 1 << 31;

    // flags2 bit layout
    pub const TRANSFORM_CPU: u32 = 1 << 0;
    pub const HAS_ARBITRARY_TRANSFORM: u32 = 1 << 1;
    pub const HAS_ORIGIN_X: u32 = 1 << 2;
    pub const HAS_ORIGIN_Y: u32 = 1 << 3;
    pub const HAS_ORIGIN_Z: u32 = 1 << 4;
    pub const ORIGIN_X_IS_PX: u32 = 1 << 5;
    pub const ORIGIN_Y_IS_PX: u32 = 1 << 6;
    pub const HAS_TRANSLATE_X: u32 = 1 << 7;
    pub const HAS_TRANSLATE_Y: u32 = 1 << 8;
    pub const HAS_TRANSLATE_Z: u32 = 1 << 9;
    pub const TRANSLATE_X_IS_PCT: u32 = 1 << 10;
    pub const TRANSLATE_Y_IS_PCT: u32 = 1 << 11;
    pub const TRANSLATE_3D: u32 = 1 << 12;
    pub const TRANSLATE_NONE: u32 = 1 << 13;
    pub const HAS_ZOOM: u32 = 1 << 14;
    pub const ZOOM_NORMAL: u32 = 1 << 15;

    pub const EMPTY: Self = Self {
        flags: 0,
        flags2: 0,
        translate_x: 0.0,
        translate_y: 0.0,
        translate_z: 0.0,
        origin_x: 50.0,
        origin_y: 50.0,
        persp_origin_x: 50.0,
        persp_origin_y: 50.0,
        rotate_q: 0,
        rotate_x_q: 0,
        rotate_y_q: 0,
        rotate_z_q: 0,
        scale_x_q: 1000,
        scale_y_q: 1000,
        scale_z_q: 1000,
        skew_x_q: 0,
        skew_y_q: 0,
        origin_z_q: 0,
        perspective_q: 0,
        border_spacing_x_q: 0,
        border_spacing_y_q: 0,
        zoom_q: 1000,
    };

    #[inline]
    pub fn encode_perspective_q4(px: f32) -> u16 {
        (px.max(0.0) * 4.0).round().clamp(0.0, f32::from(u16::MAX)) as u16
    }

    #[inline]
    pub const fn decode_perspective_q4(q: u16) -> f32 {
        (q as f32) * 0.25
    }

    #[inline]
    pub fn encode_q16_i16(v: f32) -> i16 {
        (v * 16.0).round().clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16
    }

    #[inline]
    pub const fn decode_q16_i16(q: i16) -> f32 {
        (q as f32) / 16.0
    }

    #[inline]
    pub fn encode_q16_u16(v: f32) -> u16 {
        (v.max(0.0) * 16.0).round().clamp(0.0, f32::from(u16::MAX)) as u16
    }

    #[inline]
    pub const fn decode_q16_u16(q: u16) -> f32 {
        (q as f32) / 16.0
    }

    #[inline]
    pub fn encode_scale_q1000(v: f32) -> i16 {
        (v * 1000.0).round().clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16
    }

    #[inline]
    pub const fn decode_scale_q1000(q: i16) -> f32 {
        (q as f32) / 1000.0
    }

    #[inline]
    pub fn encode_zoom_q1000(v: f32) -> u16 {
        (v.max(0.0) * 1000.0).round().clamp(0.0, f32::from(u16::MAX)) as u16
    }

    #[inline]
    pub const fn decode_zoom_q1000(q: u16) -> f32 {
        (q as f32) / 1000.0
    }

    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.flags == 0 && self.flags2 == 0
    }

    // --- Section 10: Tables (#140..#143) ---

    #[inline]
    pub const fn border_collapse(&self) -> Option<BorderCollapse> {
        match (self.flags >> Self::BORDER_COLLAPSE_SHIFT) & 0x3 {
            1 => Some(BorderCollapse::Collapse),
            2 => Some(BorderCollapse::Separate),
            _ => None,
        }
    }

    #[inline]
    pub fn set_border_collapse(&mut self, v: Option<BorderCollapse>) {
        let bits = match v {
            Some(bc) => bc as u32,
            None => 0,
        };
        self.flags = (self.flags & !Self::BORDER_COLLAPSE_MASK) | (bits << Self::BORDER_COLLAPSE_SHIFT);
    }

    #[inline]
    pub const fn table_layout(&self) -> Option<TableLayout> {
        match (self.flags >> Self::TABLE_LAYOUT_SHIFT) & 0x3 {
            1 => Some(TableLayout::Auto),
            2 => Some(TableLayout::Fixed),
            _ => None,
        }
    }

    #[inline]
    pub fn set_table_layout(&mut self, v: Option<TableLayout>) {
        let bits = match v {
            Some(tl) => tl as u32,
            None => 0,
        };
        self.flags = (self.flags & !Self::TABLE_LAYOUT_MASK) | (bits << Self::TABLE_LAYOUT_SHIFT);
    }

    #[inline]
    pub const fn caption_side(&self) -> Option<CaptionSide> {
        match (self.flags >> Self::CAPTION_SIDE_SHIFT) & 0x3 {
            1 => Some(CaptionSide::Top),
            2 => Some(CaptionSide::Bottom),
            _ => None,
        }
    }

    #[inline]
    pub fn set_caption_side(&mut self, v: Option<CaptionSide>) {
        let bits = match v {
            Some(cs) => cs as u32,
            None => 0,
        };
        self.flags = (self.flags & !Self::CAPTION_SIDE_MASK) | (bits << Self::CAPTION_SIDE_SHIFT);
    }

    #[inline]
    pub const fn border_spacing_x(&self) -> Option<f32> {
        if (self.flags & Self::HAS_BORDER_SPACING_X) != 0 {
            Some(Self::decode_q16_u16(self.border_spacing_x_q))
        } else {
            None
        }
    }

    #[inline]
    pub const fn border_spacing_y(&self) -> Option<f32> {
        if (self.flags & Self::HAS_BORDER_SPACING_Y) != 0 {
            Some(Self::decode_q16_u16(self.border_spacing_y_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_border_spacing_x(&mut self, px: f32) {
        self.flags |= Self::HAS_BORDER_SPACING_X;
        self.border_spacing_x_q = Self::encode_q16_u16(px);
    }

    #[inline]
    pub fn set_border_spacing_y(&mut self, px: f32) {
        self.flags |= Self::HAS_BORDER_SPACING_Y;
        self.border_spacing_y_q = Self::encode_q16_u16(px);
    }

    #[inline]
    pub fn set_border_spacing(&mut self, px: f32) {
        let q = Self::encode_q16_u16(px);
        self.flags |= Self::HAS_BORDER_SPACING_X | Self::HAS_BORDER_SPACING_Y;
        self.border_spacing_x_q = q;
        self.border_spacing_y_q = q;
    }

    // --- Section 12: Transforms (#150..#160) ---

    #[inline]
    pub const fn backface_visibility(&self) -> Option<BackfaceVisibility> {
        match (self.flags >> Self::BACKFACE_SHIFT) & 0x3 {
            1 => Some(BackfaceVisibility::Visible),
            2 => Some(BackfaceVisibility::Hidden),
            _ => None,
        }
    }

    #[inline]
    pub fn set_backface_visibility(&mut self, v: Option<BackfaceVisibility>) {
        let bits = match v {
            Some(bv) => bv as u32,
            None => 0,
        };
        self.flags = (self.flags & !Self::BACKFACE_MASK) | (bits << Self::BACKFACE_SHIFT);
    }

    #[inline]
    pub const fn transform_style(&self) -> Option<TransformStyle> {
        match (self.flags >> Self::TRANSFORM_STYLE_SHIFT) & 0x3 {
            1 => Some(TransformStyle::Flat),
            2 => Some(TransformStyle::Preserve3d),
            _ => None,
        }
    }

    #[inline]
    pub fn set_transform_style(&mut self, v: Option<TransformStyle>) {
        let bits = match v {
            Some(ts) => ts as u32,
            None => 0,
        };
        self.flags = (self.flags & !Self::TRANSFORM_STYLE_MASK) | (bits << Self::TRANSFORM_STYLE_SHIFT);
    }

    #[inline]
    pub const fn perspective(&self) -> Option<f32> {
        if (self.flags & Self::HAS_PERSPECTIVE) != 0 {
            Some(Self::decode_perspective_q4(self.perspective_q))
        } else {
            None
        }
    }

    #[inline]
    pub const fn perspective_none(&self) -> bool {
        (self.flags & Self::PERSPECTIVE_NONE) != 0
    }

    #[inline]
    pub fn set_perspective(&mut self, px: f32) {
        self.flags = (self.flags & !Self::PERSPECTIVE_NONE) | Self::HAS_PERSPECTIVE;
        self.perspective_q = Self::encode_perspective_q4(px);
    }

    #[inline]
    pub fn set_perspective_none(&mut self) {
        self.flags = (self.flags & !Self::HAS_PERSPECTIVE) | Self::PERSPECTIVE_NONE;
        self.perspective_q = 0;
    }

    #[inline]
    pub const fn perspective_origin_x(&self) -> Option<BgCoord> {
        if (self.flags & Self::HAS_PERSP_ORIGIN_X) != 0 {
            if (self.flags & Self::PERSP_ORIGIN_X_IS_PX) != 0 {
                Some(BgCoord::Px(self.persp_origin_x))
            } else {
                Some(BgCoord::Percent(self.persp_origin_x))
            }
        } else {
            None
        }
    }

    #[inline]
    pub const fn perspective_origin_y(&self) -> Option<BgCoord> {
        if (self.flags & Self::HAS_PERSP_ORIGIN_Y) != 0 {
            if (self.flags & Self::PERSP_ORIGIN_Y_IS_PX) != 0 {
                Some(BgCoord::Px(self.persp_origin_y))
            } else {
                Some(BgCoord::Percent(self.persp_origin_y))
            }
        } else {
            None
        }
    }

    #[inline]
    pub fn set_perspective_origin_x(&mut self, coord: BgCoord) {
        self.flags |= Self::HAS_PERSP_ORIGIN_X;
        match coord {
            BgCoord::Px(v) => {
                self.flags |= Self::PERSP_ORIGIN_X_IS_PX;
                self.persp_origin_x = v;
            }
            BgCoord::Percent(v) => {
                self.flags &= !Self::PERSP_ORIGIN_X_IS_PX;
                self.persp_origin_x = v;
            }
        }
    }

    #[inline]
    pub fn set_perspective_origin_y(&mut self, coord: BgCoord) {
        self.flags |= Self::HAS_PERSP_ORIGIN_Y;
        match coord {
            BgCoord::Px(v) => {
                self.flags |= Self::PERSP_ORIGIN_Y_IS_PX;
                self.persp_origin_y = v;
            }
            BgCoord::Percent(v) => {
                self.flags &= !Self::PERSP_ORIGIN_Y_IS_PX;
                self.persp_origin_y = v;
            }
        }
    }

    #[inline]
    pub const fn rotate(&self) -> Option<f32> {
        if (self.flags & Self::HAS_ROTATE) != 0 {
            Some(Self::decode_q16_i16(self.rotate_q))
        } else {
            None
        }
    }

    #[inline]
    pub const fn rotate_none(&self) -> bool {
        (self.flags & Self::ROTATE_NONE) != 0
    }

    #[inline]
    pub fn set_rotate(&mut self, deg: f32) {
        self.flags = (self.flags & !Self::ROTATE_NONE) | Self::HAS_ROTATE;
        self.rotate_q = Self::encode_q16_i16(deg);
    }

    #[inline]
    pub fn set_rotate_none(&mut self) {
        self.flags = (self.flags & !Self::HAS_ROTATE) | Self::ROTATE_NONE;
        self.rotate_q = 0;
    }

    #[inline]
    pub const fn rotate_x(&self) -> Option<f32> {
        if (self.flags & Self::HAS_ROTATE_X) != 0 {
            Some(Self::decode_q16_i16(self.rotate_x_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_rotate_x(&mut self, deg: f32) {
        self.flags = (self.flags & !Self::TRANSFORM_NONE) | Self::HAS_ROTATE_X;
        self.flags2 &= !Self::HAS_ARBITRARY_TRANSFORM;
        self.rotate_x_q = Self::encode_q16_i16(deg);
    }

    #[inline]
    pub const fn rotate_y(&self) -> Option<f32> {
        if (self.flags & Self::HAS_ROTATE_Y) != 0 {
            Some(Self::decode_q16_i16(self.rotate_y_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_rotate_y(&mut self, deg: f32) {
        self.flags = (self.flags & !Self::TRANSFORM_NONE) | Self::HAS_ROTATE_Y;
        self.flags2 &= !Self::HAS_ARBITRARY_TRANSFORM;
        self.rotate_y_q = Self::encode_q16_i16(deg);
    }

    #[inline]
    pub const fn rotate_z(&self) -> Option<f32> {
        if (self.flags & Self::HAS_ROTATE_Z) != 0 {
            Some(Self::decode_q16_i16(self.rotate_z_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_rotate_z(&mut self, deg: f32) {
        self.flags = (self.flags & !Self::TRANSFORM_NONE) | Self::HAS_ROTATE_Z;
        self.flags2 &= !Self::HAS_ARBITRARY_TRANSFORM;
        self.rotate_z_q = Self::encode_q16_i16(deg);
    }

    #[inline]
    pub const fn scale_x(&self) -> Option<f32> {
        if (self.flags & Self::HAS_SCALE_X) != 0 {
            Some(Self::decode_scale_q1000(self.scale_x_q))
        } else {
            None
        }
    }

    #[inline]
    pub const fn scale_y(&self) -> Option<f32> {
        if (self.flags & Self::HAS_SCALE_Y) != 0 {
            Some(Self::decode_scale_q1000(self.scale_y_q))
        } else {
            None
        }
    }

    #[inline]
    pub const fn scale_z(&self) -> Option<f32> {
        if (self.flags & Self::HAS_SCALE_Z) != 0 {
            Some(Self::decode_scale_q1000(self.scale_z_q))
        } else {
            None
        }
    }

    #[inline]
    pub const fn scale_3d(&self) -> bool {
        (self.flags & Self::SCALE_3D) != 0
    }

    #[inline]
    pub const fn scale_none(&self) -> bool {
        (self.flags & Self::SCALE_NONE) != 0
    }

    #[inline]
    pub fn set_scale(&mut self, factor: f32) {
        let q = Self::encode_scale_q1000(factor);
        self.flags = (self.flags & !Self::SCALE_NONE) | Self::HAS_SCALE_X | Self::HAS_SCALE_Y;
        self.scale_x_q = q;
        self.scale_y_q = q;
    }

    #[inline]
    pub fn set_scale_x(&mut self, factor: f32) {
        self.flags = (self.flags & !Self::SCALE_NONE) | Self::HAS_SCALE_X;
        self.scale_x_q = Self::encode_scale_q1000(factor);
    }

    #[inline]
    pub fn set_scale_y(&mut self, factor: f32) {
        self.flags = (self.flags & !Self::SCALE_NONE) | Self::HAS_SCALE_Y;
        self.scale_y_q = Self::encode_scale_q1000(factor);
    }

    #[inline]
    pub fn set_scale_z(&mut self, factor: f32) {
        self.flags = (self.flags & !Self::SCALE_NONE) | Self::HAS_SCALE_Z | Self::SCALE_3D;
        self.scale_z_q = Self::encode_scale_q1000(factor);
    }

    #[inline]
    pub fn set_scale_3d(&mut self) {
        self.flags = (self.flags & !Self::SCALE_NONE) | Self::SCALE_3D;
    }

    #[inline]
    pub fn set_scale_none(&mut self) {
        self.flags = (self.flags & !(Self::HAS_SCALE_X | Self::HAS_SCALE_Y | Self::HAS_SCALE_Z | Self::SCALE_3D))
            | Self::SCALE_NONE;
        self.scale_x_q = 1000;
        self.scale_y_q = 1000;
        self.scale_z_q = 1000;
    }

    #[inline]
    pub const fn skew_x(&self) -> Option<f32> {
        if (self.flags & Self::HAS_SKEW_X) != 0 {
            Some(Self::decode_q16_i16(self.skew_x_q))
        } else {
            None
        }
    }

    #[inline]
    pub const fn skew_y(&self) -> Option<f32> {
        if (self.flags & Self::HAS_SKEW_Y) != 0 {
            Some(Self::decode_q16_i16(self.skew_y_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_skew(&mut self, deg: f32) {
        let q = Self::encode_q16_i16(deg);
        self.flags = (self.flags & !Self::TRANSFORM_NONE) | Self::HAS_SKEW_X | Self::HAS_SKEW_Y;
        self.flags2 &= !Self::HAS_ARBITRARY_TRANSFORM;
        self.skew_x_q = q;
        self.skew_y_q = q;
    }

    #[inline]
    pub fn set_skew_x(&mut self, deg: f32) {
        self.flags = (self.flags & !Self::TRANSFORM_NONE) | Self::HAS_SKEW_X;
        self.flags2 &= !Self::HAS_ARBITRARY_TRANSFORM;
        self.skew_x_q = Self::encode_q16_i16(deg);
    }

    #[inline]
    pub fn set_skew_y(&mut self, deg: f32) {
        self.flags = (self.flags & !Self::TRANSFORM_NONE) | Self::HAS_SKEW_Y;
        self.flags2 &= !Self::HAS_ARBITRARY_TRANSFORM;
        self.skew_y_q = Self::encode_q16_i16(deg);
    }

    #[inline]
    pub const fn transform_none(&self) -> bool {
        (self.flags & Self::TRANSFORM_NONE) != 0
    }

    #[inline]
    pub const fn transform_gpu(&self) -> bool {
        (self.flags & Self::TRANSFORM_GPU) != 0
    }

    #[inline]
    pub const fn transform_cpu(&self) -> bool {
        (self.flags2 & Self::TRANSFORM_CPU) != 0
    }

    #[inline]
    pub fn set_transform_none(&mut self) {
        self.flags = (self.flags
            & !(Self::HAS_ROTATE_X
                | Self::HAS_ROTATE_Y
                | Self::HAS_ROTATE_Z
                | Self::HAS_SKEW_X
                | Self::HAS_SKEW_Y
                | Self::TRANSFORM_GPU))
            | Self::TRANSFORM_NONE;
        self.flags2 &= !(Self::TRANSFORM_CPU | Self::HAS_ARBITRARY_TRANSFORM);
        self.rotate_x_q = 0;
        self.rotate_y_q = 0;
        self.rotate_z_q = 0;
        self.skew_x_q = 0;
        self.skew_y_q = 0;
    }

    #[inline]
    pub fn set_transform_gpu(&mut self) {
        self.flags = (self.flags & !Self::TRANSFORM_NONE) | Self::TRANSFORM_GPU;
        self.flags2 &= !(Self::TRANSFORM_CPU | Self::HAS_ARBITRARY_TRANSFORM);
    }

    #[inline]
    pub fn set_transform_cpu(&mut self) {
        self.flags &= !(Self::TRANSFORM_NONE | Self::TRANSFORM_GPU);
        self.flags2 = (self.flags2 & !Self::HAS_ARBITRARY_TRANSFORM) | Self::TRANSFORM_CPU;
    }

    #[inline]
    pub const fn origin_x(&self) -> Option<BgCoord> {
        if (self.flags2 & Self::HAS_ORIGIN_X) != 0 {
            if (self.flags2 & Self::ORIGIN_X_IS_PX) != 0 {
                Some(BgCoord::Px(self.origin_x))
            } else {
                Some(BgCoord::Percent(self.origin_x))
            }
        } else {
            None
        }
    }

    #[inline]
    pub const fn origin_y(&self) -> Option<BgCoord> {
        if (self.flags2 & Self::HAS_ORIGIN_Y) != 0 {
            if (self.flags2 & Self::ORIGIN_Y_IS_PX) != 0 {
                Some(BgCoord::Px(self.origin_y))
            } else {
                Some(BgCoord::Percent(self.origin_y))
            }
        } else {
            None
        }
    }

    #[inline]
    pub const fn origin_z(&self) -> Option<f32> {
        if (self.flags2 & Self::HAS_ORIGIN_Z) != 0 {
            Some(Self::decode_q16_i16(self.origin_z_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_origin_x(&mut self, coord: BgCoord) {
        self.flags2 |= Self::HAS_ORIGIN_X;
        match coord {
            BgCoord::Px(v) => {
                self.flags2 |= Self::ORIGIN_X_IS_PX;
                self.origin_x = v;
            }
            BgCoord::Percent(v) => {
                self.flags2 &= !Self::ORIGIN_X_IS_PX;
                self.origin_x = v;
            }
        }
    }

    #[inline]
    pub fn set_origin_y(&mut self, coord: BgCoord) {
        self.flags2 |= Self::HAS_ORIGIN_Y;
        match coord {
            BgCoord::Px(v) => {
                self.flags2 |= Self::ORIGIN_Y_IS_PX;
                self.origin_y = v;
            }
            BgCoord::Percent(v) => {
                self.flags2 &= !Self::ORIGIN_Y_IS_PX;
                self.origin_y = v;
            }
        }
    }

    #[inline]
    pub fn set_origin_z(&mut self, px: f32) {
        self.flags2 |= Self::HAS_ORIGIN_Z;
        self.origin_z_q = Self::encode_q16_i16(px);
    }

    #[inline]
    pub fn clear_origin_z(&mut self) {
        self.flags2 &= !Self::HAS_ORIGIN_Z;
        self.origin_z_q = 0;
    }

    #[inline]
    pub const fn translate_x(&self) -> Option<BgCoord> {
        if (self.flags2 & Self::HAS_TRANSLATE_X) != 0 {
            if (self.flags2 & Self::TRANSLATE_X_IS_PCT) != 0 {
                Some(BgCoord::Percent(self.translate_x))
            } else {
                Some(BgCoord::Px(self.translate_x))
            }
        } else {
            None
        }
    }

    #[inline]
    pub const fn translate_y(&self) -> Option<BgCoord> {
        if (self.flags2 & Self::HAS_TRANSLATE_Y) != 0 {
            if (self.flags2 & Self::TRANSLATE_Y_IS_PCT) != 0 {
                Some(BgCoord::Percent(self.translate_y))
            } else {
                Some(BgCoord::Px(self.translate_y))
            }
        } else {
            None
        }
    }

    #[inline]
    pub const fn translate_z(&self) -> Option<f32> {
        if (self.flags2 & Self::HAS_TRANSLATE_Z) != 0 {
            Some(self.translate_z)
        } else {
            None
        }
    }

    #[inline]
    pub const fn translate_3d(&self) -> bool {
        (self.flags2 & Self::TRANSLATE_3D) != 0
    }

    #[inline]
    pub const fn translate_none(&self) -> bool {
        (self.flags2 & Self::TRANSLATE_NONE) != 0
    }

    #[inline]
    pub fn set_translate(&mut self, coord: BgCoord) {
        self.set_translate_x(coord);
        self.set_translate_y(coord);
    }

    #[inline]
    pub fn set_translate_x(&mut self, coord: BgCoord) {
        self.flags2 = (self.flags2 & !Self::TRANSLATE_NONE) | Self::HAS_TRANSLATE_X;
        match coord {
            BgCoord::Px(v) => {
                self.flags2 &= !Self::TRANSLATE_X_IS_PCT;
                self.translate_x = v;
            }
            BgCoord::Percent(v) => {
                self.flags2 |= Self::TRANSLATE_X_IS_PCT;
                self.translate_x = v;
            }
        }
    }

    #[inline]
    pub fn set_translate_y(&mut self, coord: BgCoord) {
        self.flags2 = (self.flags2 & !Self::TRANSLATE_NONE) | Self::HAS_TRANSLATE_Y;
        match coord {
            BgCoord::Px(v) => {
                self.flags2 &= !Self::TRANSLATE_Y_IS_PCT;
                self.translate_y = v;
            }
            BgCoord::Percent(v) => {
                self.flags2 |= Self::TRANSLATE_Y_IS_PCT;
                self.translate_y = v;
            }
        }
    }

    #[inline]
    pub fn set_translate_z(&mut self, px: f32) {
        self.flags2 =
            (self.flags2 & !Self::TRANSLATE_NONE) | Self::HAS_TRANSLATE_Z | Self::TRANSLATE_3D;
        self.translate_z = px;
    }

    #[inline]
    pub fn set_translate_3d(&mut self) {
        self.flags2 = (self.flags2 & !Self::TRANSLATE_NONE) | Self::TRANSLATE_3D;
    }

    #[inline]
    pub fn set_translate_none(&mut self) {
        self.flags2 = (self.flags2
            & !(Self::HAS_TRANSLATE_X
                | Self::HAS_TRANSLATE_Y
                | Self::HAS_TRANSLATE_Z
                | Self::TRANSLATE_X_IS_PCT
                | Self::TRANSLATE_Y_IS_PCT
                | Self::TRANSLATE_3D))
            | Self::TRANSLATE_NONE;
        self.translate_x = 0.0;
        self.translate_y = 0.0;
        self.translate_z = 0.0;
    }

    #[inline]
    pub const fn zoom(&self) -> Option<f32> {
        if (self.flags2 & Self::HAS_ZOOM) != 0 {
            Some(Self::decode_zoom_q1000(self.zoom_q))
        } else {
            None
        }
    }

    #[inline]
    pub const fn zoom_normal(&self) -> bool {
        (self.flags2 & Self::ZOOM_NORMAL) != 0
    }

    #[inline]
    pub fn set_zoom(&mut self, factor: f32) {
        self.flags2 = (self.flags2 & !Self::ZOOM_NORMAL) | Self::HAS_ZOOM;
        self.zoom_q = Self::encode_zoom_q1000(factor);
    }

    #[inline]
    pub fn set_zoom_normal(&mut self) {
        self.flags2 = (self.flags2 & !Self::HAS_ZOOM) | Self::ZOOM_NORMAL;
        self.zoom_q = 1000;
    }

    #[inline]
    pub const fn has_active_transform(&self) -> bool {
        let has_t = ((self.flags2 & Self::HAS_TRANSLATE_X) != 0 && self.translate_x != 0.0)
            || ((self.flags2 & Self::HAS_TRANSLATE_Y) != 0 && self.translate_y != 0.0)
            || ((self.flags2 & Self::HAS_TRANSLATE_Z) != 0 && self.translate_z != 0.0);
        let has_r = ((self.flags & Self::HAS_ROTATE) != 0 && self.rotate_q != 0)
            || ((self.flags & Self::HAS_ROTATE_X) != 0 && self.rotate_x_q != 0)
            || ((self.flags & Self::HAS_ROTATE_Y) != 0 && self.rotate_y_q != 0)
            || ((self.flags & Self::HAS_ROTATE_Z) != 0 && self.rotate_z_q != 0);
        let has_s = ((self.flags & Self::HAS_SCALE_X) != 0 && self.scale_x_q != 1000)
            || ((self.flags & Self::HAS_SCALE_Y) != 0 && self.scale_y_q != 1000)
            || ((self.flags & Self::HAS_SCALE_Z) != 0 && self.scale_z_q != 1000);
        let has_sk = ((self.flags & Self::HAS_SKEW_X) != 0 && self.skew_x_q != 0)
            || ((self.flags & Self::HAS_SKEW_Y) != 0 && self.skew_y_q != 0);
        has_t || has_r || has_s || has_sk || (self.flags2 & Self::HAS_ARBITRARY_TRANSFORM) != 0
    }

    #[inline]
    pub const fn has_active_perspective(&self) -> bool {
        (self.flags & Self::HAS_PERSPECTIVE) != 0 && self.perspective_q > 0
    }

    #[inline]
    pub const fn has_active_zoom(&self) -> bool {
        (self.flags2 & Self::HAS_ZOOM) != 0 && self.zoom_q != 1000
    }

    #[inline]
    pub const fn needs_container_transforms(&self) -> bool {
        self.has_active_transform()
            || self.has_active_perspective()
            || self.has_active_zoom()
            || matches!(self.transform_style(), Some(TransformStyle::Preserve3d))
            || matches!(self.backface_visibility(), Some(BackfaceVisibility::Hidden))
    }
}

/// CSS `transition-property` preset (`#144`: `transition`, `transition-all`, `transition-colors`,
/// `transition-opacity`, `transition-shadow`, `transition-transform`, `transition-none`, `transition-[...]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TransitionProperty {
    Default = 1,
    All = 2,
    Colors = 3,
    Opacity = 4,
    Shadow = 5,
    Transform = 6,
    None = 7,
    Custom = 8,
}

/// CSS `transition-behavior` (`#145`: `transition-normal`, `transition-discrete`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TransitionBehavior {
    Normal = 1,
    Discrete = 2,
}

/// CSS `transition-timing-function` (`#147`: `ease-linear`, `ease-in`, `ease-out`, `ease-in-out`,
/// `ease-initial`, `ease-[cubic-bezier(...)]`, `ease-[steps(...)]`, or custom arbitrary string).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TransitionTiming {
    Linear = 1,
    In = 2,
    Out = 3,
    InOut = 4,
    Initial = 5,
    CubicBezier = 6,
    Steps = 7,
    Custom = 8,
}

/// Step position keyword for CSS `steps(count, position)` easing functions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum StepPosition {
    #[default]
    JumpEnd = 0,
    JumpStart = 1,
    JumpNone = 2,
    JumpBoth = 3,
}

/// CSS `animation` preset (`#149`: `animate-none`, `animate-spin`, `animate-ping`, `animate-pulse`,
/// `animate-bounce`, or arbitrary `animate-[...]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum AnimationPreset {
    None = 1,
    Spin = 2,
    Ping = 3,
    Pulse = 4,
    Bounce = 5,
    Custom = 6,
}

/// CSS SVG `fill` / `stroke` paint value (`#181`, `#182`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SvgPaint {
    None,
    Inherit,
    Current,
    Color(IssColor),
}

/// CSS `forced-color-adjust` (`#184`: `forced-color-adjust-auto`, `forced-color-adjust-none`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ForcedColorAdjust {
    Auto = 1,
    None = 2,
}

/// Compact out-of-line storage (`40 B`, single CPU cache line, hard budget `<= 40 B`) for
/// Section 11 Transitions & Animation (`#144..#149`), Section 14 SVG (`#181..#183`), and
/// Section 15 Accessibility (`#184` + `sr-only` / `not-sr-only`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColdMotionSvg {
    /// Bitpacked transition, animation, SVG paint, stroke-width, forced-color-adjust, and sr-only flags.
    pub flags: u32,
    /// Transition duration in milliseconds (when `DURATION_MODE == 1`).
    pub duration_ms: f32,
    /// Transition delay in milliseconds (when `DELAY_MODE == 1`).
    pub delay_ms: f32,
    /// Arbitrary cubic-bezier control points `[x1, y1, x2, y2]` when `TIMING == CubicBezier`,
    /// or `[steps_count as f32, 0, 0, 0]` when `TIMING == Steps` (mutually exclusive modes,
    /// lossless integer representation for all `u16` in `1..=65535`).
    pub bezier: [f32; 4],
    /// SVG `fill` RGBA color (when `FILL_MODE == 4`).
    pub fill_color: IssColor,
    /// SVG `stroke` RGBA color (when `STROKE_MODE == 4`).
    pub stroke_color: IssColor,
    /// SVG `stroke-width` numeric value (when `HAS_STROKE_WIDTH` is set).
    pub stroke_width: f32,
}

impl Default for ColdMotionSvg {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl ColdMotionSvg {
    const TRANS_PROP_SHIFT: u32 = 0;
    const TRANS_PROP_MASK: u32 = 0xF << Self::TRANS_PROP_SHIFT;
    const TRANS_BEHAVIOR_SHIFT: u32 = 4;
    const TRANS_BEHAVIOR_MASK: u32 = 0x3 << Self::TRANS_BEHAVIOR_SHIFT;
    const DURATION_MODE_SHIFT: u32 = 6;
    const DURATION_MODE_MASK: u32 = 0x3 << Self::DURATION_MODE_SHIFT;
    const DELAY_MODE_SHIFT: u32 = 8;
    const DELAY_MODE_MASK: u32 = 0x3 << Self::DELAY_MODE_SHIFT;
    const TIMING_MODE_SHIFT: u32 = 10;
    const TIMING_MODE_MASK: u32 = 0xF << Self::TIMING_MODE_SHIFT;
    const STEP_POS_SHIFT: u32 = 14;
    const STEP_POS_MASK: u32 = 0x3 << Self::STEP_POS_SHIFT;
    const ANIMATION_SHIFT: u32 = 16;
    const ANIMATION_MASK: u32 = 0x7 << Self::ANIMATION_SHIFT;
    const FILL_MODE_SHIFT: u32 = 19;
    const FILL_MODE_MASK: u32 = 0x7 << Self::FILL_MODE_SHIFT;
    const STROKE_MODE_SHIFT: u32 = 22;
    const STROKE_MODE_MASK: u32 = 0x7 << Self::STROKE_MODE_SHIFT;
    pub const HAS_STROKE_WIDTH: u32 = 1 << 25;
    pub const STROKE_WIDTH_IS_PX: u32 = 1 << 26;
    const FORCED_COLOR_SHIFT: u32 = 27;
    const FORCED_COLOR_MASK: u32 = 0x3 << Self::FORCED_COLOR_SHIFT;
    const SR_ONLY_SHIFT: u32 = 29;
    const SR_ONLY_MASK: u32 = 0x3 << Self::SR_ONLY_SHIFT;

    pub const EMPTY: Self = Self {
        flags: 0,
        duration_ms: 0.0,
        delay_ms: 0.0,
        bezier: [0.0; 4],
        fill_color: IssColor::TRANSPARENT,
        stroke_color: IssColor::TRANSPARENT,
        stroke_width: 0.0,
    };

    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.flags == 0
    }

    #[inline]
    pub const fn transition_property(&self) -> Option<TransitionProperty> {
        match (self.flags & Self::TRANS_PROP_MASK) >> Self::TRANS_PROP_SHIFT {
            1 => Some(TransitionProperty::Default),
            2 => Some(TransitionProperty::All),
            3 => Some(TransitionProperty::Colors),
            4 => Some(TransitionProperty::Opacity),
            5 => Some(TransitionProperty::Shadow),
            6 => Some(TransitionProperty::Transform),
            7 => Some(TransitionProperty::None),
            8 => Some(TransitionProperty::Custom),
            _ => None,
        }
    }

    #[inline]
    pub fn set_transition_property(&mut self, v: Option<TransitionProperty>) {
        let code = match v {
            Some(x) => x as u32,
            None => 0,
        };
        self.flags = (self.flags & !Self::TRANS_PROP_MASK) | (code << Self::TRANS_PROP_SHIFT);
    }

    #[inline]
    pub const fn transition_behavior(&self) -> Option<TransitionBehavior> {
        match (self.flags & Self::TRANS_BEHAVIOR_MASK) >> Self::TRANS_BEHAVIOR_SHIFT {
            1 => Some(TransitionBehavior::Normal),
            2 => Some(TransitionBehavior::Discrete),
            _ => None,
        }
    }

    #[inline]
    pub fn set_transition_behavior(&mut self, v: Option<TransitionBehavior>) {
        let code = match v {
            Some(x) => x as u32,
            None => 0,
        };
        self.flags =
            (self.flags & !Self::TRANS_BEHAVIOR_MASK) | (code << Self::TRANS_BEHAVIOR_SHIFT);
    }

    #[inline]
    pub const fn duration_mode(&self) -> u8 {
        ((self.flags & Self::DURATION_MODE_MASK) >> Self::DURATION_MODE_SHIFT) as u8
    }

    #[inline]
    pub const fn duration_ms(&self) -> Option<f32> {
        if self.duration_mode() == 1 {
            Some(self.duration_ms)
        } else {
            None
        }
    }

    #[inline]
    pub const fn duration_initial(&self) -> bool {
        self.duration_mode() == 2
    }

    #[inline]
    pub const fn duration_is_custom(&self) -> bool {
        self.duration_mode() == 3
    }

    #[inline]
    pub fn set_duration_ms(&mut self, ms: f32) {
        self.flags = (self.flags & !Self::DURATION_MODE_MASK) | (1 << Self::DURATION_MODE_SHIFT);
        self.duration_ms = ms.max(0.0);
    }

    #[inline]
    pub fn set_duration_initial(&mut self) {
        self.flags = (self.flags & !Self::DURATION_MODE_MASK) | (2 << Self::DURATION_MODE_SHIFT);
        self.duration_ms = 0.0;
    }

    #[inline]
    pub fn set_duration_custom(&mut self) {
        self.flags = (self.flags & !Self::DURATION_MODE_MASK) | (3 << Self::DURATION_MODE_SHIFT);
        self.duration_ms = 0.0;
    }

    #[inline]
    pub const fn delay_mode(&self) -> u8 {
        ((self.flags & Self::DELAY_MODE_MASK) >> Self::DELAY_MODE_SHIFT) as u8
    }

    #[inline]
    pub const fn delay_ms(&self) -> Option<f32> {
        if self.delay_mode() == 1 {
            Some(self.delay_ms)
        } else {
            None
        }
    }

    #[inline]
    pub const fn delay_is_custom(&self) -> bool {
        self.delay_mode() == 2
    }

    #[inline]
    pub fn set_delay_ms(&mut self, ms: f32) {
        self.flags = (self.flags & !Self::DELAY_MODE_MASK) | (1 << Self::DELAY_MODE_SHIFT);
        self.delay_ms = ms;
    }

    #[inline]
    pub fn set_delay_custom(&mut self) {
        self.flags = (self.flags & !Self::DELAY_MODE_MASK) | (2 << Self::DELAY_MODE_SHIFT);
        self.delay_ms = 0.0;
    }

    #[inline]
    pub const fn timing(&self) -> Option<TransitionTiming> {
        match (self.flags & Self::TIMING_MODE_MASK) >> Self::TIMING_MODE_SHIFT {
            1 => Some(TransitionTiming::Linear),
            2 => Some(TransitionTiming::In),
            3 => Some(TransitionTiming::Out),
            4 => Some(TransitionTiming::InOut),
            5 => Some(TransitionTiming::Initial),
            6 => Some(TransitionTiming::CubicBezier),
            7 => Some(TransitionTiming::Steps),
            8 => Some(TransitionTiming::Custom),
            _ => None,
        }
    }

    #[inline]
    pub const fn timing_bezier(&self) -> Option<[f32; 4]> {
        match self.timing() {
            Some(TransitionTiming::In) => Some([0.4, 0.0, 1.0, 1.0]),
            Some(TransitionTiming::Out) => Some([0.0, 0.0, 0.2, 1.0]),
            Some(TransitionTiming::InOut) => Some([0.4, 0.0, 0.2, 1.0]),
            Some(TransitionTiming::CubicBezier) => Some(self.bezier),
            _ => None,
        }
    }

    #[inline]
    pub const fn timing_steps(&self) -> Option<(u16, StepPosition)> {
        if matches!(self.timing(), Some(TransitionTiming::Steps)) {
            let pos = match (self.flags & Self::STEP_POS_MASK) >> Self::STEP_POS_SHIFT {
                1 => StepPosition::JumpStart,
                2 => StepPosition::JumpNone,
                3 => StepPosition::JumpBoth,
                _ => StepPosition::JumpEnd,
            };
            let raw = self.bezier[0] as u16;
            let count = if raw == 0 { 1 } else { raw };
            Some((count, pos))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_timing(&mut self, v: Option<TransitionTiming>) {
        let code = match v {
            Some(x) => x as u32,
            None => 0,
        };
        self.flags = (self.flags & !(Self::TIMING_MODE_MASK | Self::STEP_POS_MASK))
            | (code << Self::TIMING_MODE_SHIFT);
        if !matches!(v, Some(TransitionTiming::CubicBezier | TransitionTiming::Steps)) {
            self.bezier = [0.0; 4];
        }
    }

    #[inline]
    pub fn set_timing_bezier_p1(&mut self, x1: f32, y1: f32) {
        self.flags = (self.flags & !(Self::TIMING_MODE_MASK | Self::STEP_POS_MASK))
            | ((TransitionTiming::CubicBezier as u32) << Self::TIMING_MODE_SHIFT);
        self.bezier[0] = x1;
        self.bezier[1] = y1;
    }

    #[inline]
    pub fn set_timing_bezier_p2(&mut self, x2: f32, y2: f32) {
        self.flags = (self.flags & !(Self::TIMING_MODE_MASK | Self::STEP_POS_MASK))
            | ((TransitionTiming::CubicBezier as u32) << Self::TIMING_MODE_SHIFT);
        self.bezier[2] = x2;
        self.bezier[3] = y2;
    }

    #[inline]
    pub fn set_timing_steps(&mut self, count: u16, pos: StepPosition) {
        self.flags = (self.flags & !(Self::TIMING_MODE_MASK | Self::STEP_POS_MASK))
            | ((TransitionTiming::Steps as u32) << Self::TIMING_MODE_SHIFT)
            | ((pos as u32) << Self::STEP_POS_SHIFT);
        self.bezier = [f32::from(count.max(1)), 0.0, 0.0, 0.0];
    }

    #[inline]
    pub const fn animation(&self) -> Option<AnimationPreset> {
        match (self.flags & Self::ANIMATION_MASK) >> Self::ANIMATION_SHIFT {
            1 => Some(AnimationPreset::None),
            2 => Some(AnimationPreset::Spin),
            3 => Some(AnimationPreset::Ping),
            4 => Some(AnimationPreset::Pulse),
            5 => Some(AnimationPreset::Bounce),
            6 => Some(AnimationPreset::Custom),
            _ => None,
        }
    }

    #[inline]
    pub fn set_animation(&mut self, v: Option<AnimationPreset>) {
        let code = match v {
            Some(x) => x as u32,
            None => 0,
        };
        self.flags = (self.flags & !Self::ANIMATION_MASK) | (code << Self::ANIMATION_SHIFT);
    }

    #[inline]
    pub const fn has_active_animation(&self) -> bool {
        matches!(
            self.animation(),
            Some(
                AnimationPreset::Spin
                    | AnimationPreset::Ping
                    | AnimationPreset::Pulse
                    | AnimationPreset::Bounce
                    | AnimationPreset::Custom
            )
        )
    }

    #[inline]
    pub const fn fill(&self) -> Option<SvgPaint> {
        match (self.flags & Self::FILL_MODE_MASK) >> Self::FILL_MODE_SHIFT {
            1 => Some(SvgPaint::None),
            2 => Some(SvgPaint::Inherit),
            3 => Some(SvgPaint::Current),
            4 => Some(SvgPaint::Color(self.fill_color)),
            _ => None,
        }
    }

    #[inline]
    pub fn set_fill(&mut self, v: Option<SvgPaint>) {
        let (code, col) = match v {
            None => (0, IssColor::TRANSPARENT),
            Some(SvgPaint::None) => (1, IssColor::TRANSPARENT),
            Some(SvgPaint::Inherit) => (2, IssColor::TRANSPARENT),
            Some(SvgPaint::Current) => (3, IssColor::TRANSPARENT),
            Some(SvgPaint::Color(c)) => (4, c),
        };
        self.flags = (self.flags & !Self::FILL_MODE_MASK) | (code << Self::FILL_MODE_SHIFT);
        self.fill_color = col;
    }

    #[inline]
    pub const fn stroke(&self) -> Option<SvgPaint> {
        match (self.flags & Self::STROKE_MODE_MASK) >> Self::STROKE_MODE_SHIFT {
            1 => Some(SvgPaint::None),
            2 => Some(SvgPaint::Inherit),
            3 => Some(SvgPaint::Current),
            4 => Some(SvgPaint::Color(self.stroke_color)),
            _ => None,
        }
    }

    #[inline]
    pub fn set_stroke(&mut self, v: Option<SvgPaint>) {
        let (code, col) = match v {
            None => (0, IssColor::TRANSPARENT),
            Some(SvgPaint::None) => (1, IssColor::TRANSPARENT),
            Some(SvgPaint::Inherit) => (2, IssColor::TRANSPARENT),
            Some(SvgPaint::Current) => (3, IssColor::TRANSPARENT),
            Some(SvgPaint::Color(c)) => (4, c),
        };
        self.flags = (self.flags & !Self::STROKE_MODE_MASK) | (code << Self::STROKE_MODE_SHIFT);
        self.stroke_color = col;
    }

    #[inline]
    pub const fn stroke_width(&self) -> Option<f32> {
        if (self.flags & Self::HAS_STROKE_WIDTH) != 0 {
            Some(self.stroke_width)
        } else {
            None
        }
    }

    #[inline]
    pub const fn stroke_width_is_px(&self) -> bool {
        (self.flags & Self::STROKE_WIDTH_IS_PX) != 0
    }

    #[inline]
    pub fn set_stroke_width(&mut self, val: f32, is_px: bool) {
        self.flags |= Self::HAS_STROKE_WIDTH;
        if is_px {
            self.flags |= Self::STROKE_WIDTH_IS_PX;
        } else {
            self.flags &= !Self::STROKE_WIDTH_IS_PX;
        }
        self.stroke_width = val.max(0.0);
    }

    #[inline]
    pub const fn forced_color_adjust(&self) -> Option<ForcedColorAdjust> {
        match (self.flags & Self::FORCED_COLOR_MASK) >> Self::FORCED_COLOR_SHIFT {
            1 => Some(ForcedColorAdjust::Auto),
            2 => Some(ForcedColorAdjust::None),
            _ => None,
        }
    }

    #[inline]
    pub fn set_forced_color_adjust(&mut self, v: Option<ForcedColorAdjust>) {
        let code = match v {
            Some(x) => x as u32,
            None => 0,
        };
        self.flags =
            (self.flags & !Self::FORCED_COLOR_MASK) | (code << Self::FORCED_COLOR_SHIFT);
    }

    #[inline]
    pub const fn sr_only_opt(&self) -> Option<bool> {
        match (self.flags & Self::SR_ONLY_MASK) >> Self::SR_ONLY_SHIFT {
            1 => Some(true),
            2 => Some(false),
            _ => None,
        }
    }

    #[inline]
    pub const fn is_sr_only(&self) -> bool {
        ((self.flags & Self::SR_ONLY_MASK) >> Self::SR_ONLY_SHIFT) == 1
    }

    #[inline]
    pub const fn is_not_sr_only(&self) -> bool {
        ((self.flags & Self::SR_ONLY_MASK) >> Self::SR_ONLY_SHIFT) == 2
    }

    #[inline]
    pub fn set_sr_only(&mut self, v: Option<bool>) {
        let code = match v {
            None => 0,
            Some(true) => 1,
            Some(false) => 2,
        };
        self.flags = (self.flags & !Self::SR_ONLY_MASK) | (code << Self::SR_ONLY_SHIFT);
    }
}

/// CSS `accent-color` (`#161`: `accent-auto`, `accent-inherit`, `accent-current`, `accent-<color>`, `accent-[...]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccentColor {
    Auto,
    Inherit,
    Current,
    Color(IssColor),
    Custom,
}

/// CSS `appearance` (`#162`: `appearance-none`, `appearance-auto`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Appearance {
    None = 1,
    Auto = 2,
}

/// CSS `caret-color` (`#163`: `caret-auto`, `caret-inherit`, `caret-current`, `caret-<color>`, `caret-[...]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaretColor {
    Auto,
    Inherit,
    Current,
    Color(IssColor),
    Custom,
}

/// CSS `color-scheme` (`#164`: `scheme-normal`, `scheme-dark`, `scheme-light`,
/// `scheme-light-dark`, `scheme-only-dark`, `scheme-only-light`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ColorScheme {
    Normal = 1,
    Dark = 2,
    Light = 3,
    LightDark = 4,
    OnlyDark = 5,
    OnlyLight = 6,
}

/// CSS `cursor` (`#165`: all 36 Tailwind v4 named cursor utilities + arbitrary `cursor-[...]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Cursor {
    Auto = 1,
    Default = 2,
    Pointer = 3,
    Wait = 4,
    Text = 5,
    Move = 6,
    Help = 7,
    NotAllowed = 8,
    None = 9,
    ContextMenu = 10,
    Progress = 11,
    Cell = 12,
    Crosshair = 13,
    VerticalText = 14,
    Alias = 15,
    Copy = 16,
    NoDrop = 17,
    Grab = 18,
    Grabbing = 19,
    AllScroll = 20,
    ColResize = 21,
    RowResize = 22,
    NResize = 23,
    EResize = 24,
    SResize = 25,
    WResize = 26,
    NeResize = 27,
    NwResize = 28,
    SeResize = 29,
    SwResize = 30,
    EwResize = 31,
    NsResize = 32,
    NeswResize = 33,
    NwseResize = 34,
    ZoomIn = 35,
    ZoomOut = 36,
    Custom = 37,
}

impl Cursor {
    #[inline]
    pub const fn from_code(code: u8) -> Option<Self> {
        match code {
            1 => Some(Self::Auto),
            2 => Some(Self::Default),
            3 => Some(Self::Pointer),
            4 => Some(Self::Wait),
            5 => Some(Self::Text),
            6 => Some(Self::Move),
            7 => Some(Self::Help),
            8 => Some(Self::NotAllowed),
            9 => Some(Self::None),
            10 => Some(Self::ContextMenu),
            11 => Some(Self::Progress),
            12 => Some(Self::Cell),
            13 => Some(Self::Crosshair),
            14 => Some(Self::VerticalText),
            15 => Some(Self::Alias),
            16 => Some(Self::Copy),
            17 => Some(Self::NoDrop),
            18 => Some(Self::Grab),
            19 => Some(Self::Grabbing),
            20 => Some(Self::AllScroll),
            21 => Some(Self::ColResize),
            22 => Some(Self::RowResize),
            23 => Some(Self::NResize),
            24 => Some(Self::EResize),
            25 => Some(Self::SResize),
            26 => Some(Self::WResize),
            27 => Some(Self::NeResize),
            28 => Some(Self::NwResize),
            29 => Some(Self::SeResize),
            30 => Some(Self::SwResize),
            31 => Some(Self::EwResize),
            32 => Some(Self::NsResize),
            33 => Some(Self::NeswResize),
            34 => Some(Self::NwseResize),
            35 => Some(Self::ZoomIn),
            36 => Some(Self::ZoomOut),
            37 => Some(Self::Custom),
            _ => None,
        }
    }

    #[inline]
    pub const fn to_css(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Default => "default",
            Self::Pointer => "pointer",
            Self::Wait => "wait",
            Self::Text => "text",
            Self::Move => "move",
            Self::Help => "help",
            Self::NotAllowed => "not-allowed",
            Self::None => "none",
            Self::ContextMenu => "context-menu",
            Self::Progress => "progress",
            Self::Cell => "cell",
            Self::Crosshair => "crosshair",
            Self::VerticalText => "vertical-text",
            Self::Alias => "alias",
            Self::Copy => "copy",
            Self::NoDrop => "no-drop",
            Self::Grab => "grab",
            Self::Grabbing => "grabbing",
            Self::AllScroll => "all-scroll",
            Self::ColResize => "col-resize",
            Self::RowResize => "row-resize",
            Self::NResize => "n-resize",
            Self::EResize => "e-resize",
            Self::SResize => "s-resize",
            Self::WResize => "w-resize",
            Self::NeResize => "ne-resize",
            Self::NwResize => "nw-resize",
            Self::SeResize => "se-resize",
            Self::SwResize => "sw-resize",
            Self::EwResize => "ew-resize",
            Self::NsResize => "ns-resize",
            Self::NeswResize => "nesw-resize",
            Self::NwseResize => "nwse-resize",
            Self::ZoomIn => "zoom-in",
            Self::ZoomOut => "zoom-out",
            Self::Custom => "auto",
        }
    }
}

/// CSS `field-sizing` (`#166`: `field-sizing-fixed`, `field-sizing-content`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum FieldSizing {
    Fixed = 1,
    Content = 2,
}

/// CSS `pointer-events` (`#167`: `pointer-events-none`, `pointer-events-auto`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PointerEvents {
    None = 1,
    Auto = 2,
}

/// CSS `resize` (`#168`: `resize-none`, `resize`, `resize-y`, `resize-x`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Resize {
    None = 1,
    Both = 2,
    Vertical = 3,
    Horizontal = 4,
}

/// CSS `scroll-behavior` (`#169`: `scroll-auto`, `scroll-smooth`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ScrollBehavior {
    Auto = 1,
    Smooth = 2,
}

/// Color component for CSS `scrollbar-color` (`#170`: `scrollbar-thumb-*`, `scrollbar-track-*`,
/// `scrollbar-color-auto`, `scrollbar-color-[...]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollbarColorPart {
    Auto,
    Inherit,
    Current,
    Color(IssColor),
    Custom,
}

/// CSS `scrollbar-width` (`#171`: `scrollbar-auto`, `scrollbar-thin`, `scrollbar-none`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ScrollbarWidth {
    Auto = 1,
    Thin = 2,
    None = 3,
}

/// CSS `scrollbar-gutter` (`#172`: `scrollbar-gutter-auto`, `scrollbar-gutter-stable`,
/// `scrollbar-gutter-both`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ScrollbarGutter {
    Auto = 1,
    Stable = 2,
    StableBothEdges = 3,
}

/// CSS `scroll-snap-align` (`#175`: `snap-start`, `snap-end`, `snap-center`, `snap-align-none`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ScrollSnapAlign {
    Start = 1,
    End = 2,
    Center = 3,
    None = 4,
}

/// CSS `scroll-snap-stop` (`#176`: `snap-normal`, `snap-always`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ScrollSnapStop {
    Normal = 1,
    Always = 2,
}

/// CSS `scroll-snap-type` axis (`#177`: `snap-none`, `snap-x`, `snap-y`, `snap-both`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ScrollSnapType {
    None = 1,
    X = 2,
    Y = 3,
    Both = 4,
}

/// CSS `scroll-snap-type` strictness (`#177`: `snap-mandatory`, `snap-proximity`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ScrollSnapStrictness {
    Mandatory = 1,
    Proximity = 2,
}

/// CSS `touch-action` (`#178`): composable `pan-x`/`pan-left`/`pan-right` + `pan-y`/`pan-up`/`pan-down`
/// + `pinch-zoom`, or exclusive `auto`/`none`/`manipulation`, packed in 7 bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(transparent)]
pub struct TouchAction(pub u8);

impl TouchAction {
    pub const EMPTY: Self = Self(0);
    pub const PAN_X: Self = Self(1);
    pub const PAN_LEFT: Self = Self(2);
    pub const PAN_RIGHT: Self = Self(3);
    pub const PAN_Y: Self = Self(1 << 2);
    pub const PAN_UP: Self = Self(2 << 2);
    pub const PAN_DOWN: Self = Self(3 << 2);
    pub const PINCH_ZOOM: Self = Self(1 << 4);
    pub const AUTO: Self = Self(1 << 5);
    pub const NONE: Self = Self(2 << 5);
    pub const MANIPULATION: Self = Self(3 << 5);

    const PAN_X_MASK: u8 = 0b000_0011;
    const PAN_Y_MASK: u8 = 0b000_1100;
    const PINCH_MASK: u8 = 0b001_0000;
    const EXCL_MASK: u8 = 0b110_0000;

    #[inline]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    #[inline]
    pub const fn apply(self, other: Self) -> Self {
        if other.0 == 0 {
            return self;
        }
        if (other.0 & Self::EXCL_MASK) != 0 {
            return other;
        }
        let mut base = if (self.0 & Self::EXCL_MASK) != 0 {
            0
        } else {
            self.0
        };
        if (other.0 & Self::PAN_X_MASK) != 0 {
            base = (base & !Self::PAN_X_MASK) | (other.0 & Self::PAN_X_MASK);
        }
        if (other.0 & Self::PAN_Y_MASK) != 0 {
            base = (base & !Self::PAN_Y_MASK) | (other.0 & Self::PAN_Y_MASK);
        }
        if (other.0 & Self::PINCH_MASK) != 0 {
            base |= Self::PINCH_MASK;
        }
        Self(base)
    }

    #[inline]
    pub const fn exclusive_css(self) -> Option<&'static str> {
        match self.0 & Self::EXCL_MASK {
            0x20 => Some("auto"),
            0x40 => Some("none"),
            0x60 => Some("manipulation"),
            _ => None,
        }
    }

    #[inline]
    pub const fn pan_x_css(self) -> Option<&'static str> {
        match self.0 & Self::PAN_X_MASK {
            1 => Some("pan-x"),
            2 => Some("pan-left"),
            3 => Some("pan-right"),
            _ => None,
        }
    }

    #[inline]
    pub const fn pan_y_css(self) -> Option<&'static str> {
        match (self.0 & Self::PAN_Y_MASK) >> 2 {
            1 => Some("pan-y"),
            2 => Some("pan-up"),
            3 => Some("pan-down"),
            _ => None,
        }
    }

    #[inline]
    pub const fn has_pinch_zoom(self) -> bool {
        (self.0 & Self::PINCH_MASK) != 0
    }
}

/// CSS `user-select` (`#179`: `select-none`, `select-text`, `select-all`, `select-auto`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum UserSelect {
    None = 1,
    Text = 2,
    All = 3,
    Auto = 4,
}

/// CSS `will-change` (`#180`: `will-change-auto`, `will-change-scroll`, `will-change-contents`,
/// `will-change-transform`, arbitrary `will-change-[...]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum WillChange {
    Auto = 1,
    Scroll = 2,
    Contents = 3,
    Transform = 4,
    Custom = 5,
}

/// Compact out-of-line storage (`40 B`, single CPU cache line, hard budget `<= 40 B`) for
/// ALL 20 Tailwind CSS v4 Section 13 Interactivity pages (`#161..#180`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColdInteractivity {
    /// Bitpacked interactivity enums, cursor, touch-action, and scroll-margin/padding presence bits.
    pub flags: u64,
    /// `accent-color` RGBA (when accent mode == 4).
    pub accent_color: IssColor,
    /// `caret-color` RGBA (when caret mode == 4).
    pub caret_color: IssColor,
    /// `scrollbar-thumb-*` RGBA (when scrollbar thumb mode == 4).
    pub scrollbar_thumb: IssColor,
    /// `scrollbar-track-*` RGBA (when scrollbar track mode == 4).
    pub scrollbar_track: IssColor,
    /// `[top, right, bottom, left]` `scroll-margin` in Q2 (`1/4 px`, `i16::MIN` = unset, `8 B`).
    pub scroll_margin_q: [i16; 4],
    /// `[top, right, bottom, left]` `scroll-padding` in Q2 (`1/4 px`, `i16::MIN` = unset, `8 B`).
    pub scroll_padding_q: [i16; 4],
}

impl Default for ColdInteractivity {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl ColdInteractivity {
    const ACCENT_SHIFT: u32 = 0;
    const ACCENT_MASK: u64 = 0x7 << Self::ACCENT_SHIFT;
    const APPEARANCE_SHIFT: u32 = 3;
    const APPEARANCE_MASK: u64 = 0x3 << Self::APPEARANCE_SHIFT;
    const CARET_SHIFT: u32 = 5;
    const CARET_MASK: u64 = 0x7 << Self::CARET_SHIFT;
    const SCHEME_SHIFT: u32 = 8;
    const SCHEME_MASK: u64 = 0x7 << Self::SCHEME_SHIFT;
    const FIELD_SIZING_SHIFT: u32 = 11;
    const FIELD_SIZING_MASK: u64 = 0x3 << Self::FIELD_SIZING_SHIFT;
    const POINTER_EVENTS_SHIFT: u32 = 13;
    const POINTER_EVENTS_MASK: u64 = 0x3 << Self::POINTER_EVENTS_SHIFT;
    const RESIZE_SHIFT: u32 = 15;
    const RESIZE_MASK: u64 = 0x7 << Self::RESIZE_SHIFT;
    const SCROLL_BEHAVIOR_SHIFT: u32 = 18;
    const SCROLL_BEHAVIOR_MASK: u64 = 0x3 << Self::SCROLL_BEHAVIOR_SHIFT;
    const SB_THUMB_SHIFT: u32 = 20;
    const SB_THUMB_MASK: u64 = 0x7 << Self::SB_THUMB_SHIFT;
    const SB_TRACK_SHIFT: u32 = 23;
    const SB_TRACK_MASK: u64 = 0x7 << Self::SB_TRACK_SHIFT;
    const SB_WIDTH_SHIFT: u32 = 26;
    const SB_WIDTH_MASK: u64 = 0x3 << Self::SB_WIDTH_SHIFT;
    const SB_GUTTER_SHIFT: u32 = 28;
    const SB_GUTTER_MASK: u64 = 0x3 << Self::SB_GUTTER_SHIFT;
    const SNAP_ALIGN_SHIFT: u32 = 30;
    const SNAP_ALIGN_MASK: u64 = 0x7 << Self::SNAP_ALIGN_SHIFT;
    const SNAP_STOP_SHIFT: u32 = 33;
    const SNAP_STOP_MASK: u64 = 0x3 << Self::SNAP_STOP_SHIFT;
    const SNAP_TYPE_SHIFT: u32 = 35;
    const SNAP_TYPE_MASK: u64 = 0x7 << Self::SNAP_TYPE_SHIFT;
    const SNAP_STRICT_SHIFT: u32 = 38;
    const SNAP_STRICT_MASK: u64 = 0x3 << Self::SNAP_STRICT_SHIFT;
    const USER_SELECT_SHIFT: u32 = 40;
    const USER_SELECT_MASK: u64 = 0x7 << Self::USER_SELECT_SHIFT;
    const WILL_CHANGE_SHIFT: u32 = 43;
    const WILL_CHANGE_MASK: u64 = 0x7 << Self::WILL_CHANGE_SHIFT;
    const CURSOR_SHIFT: u32 = 46;
    const CURSOR_MASK: u64 = 0x3F << Self::CURSOR_SHIFT;
    const TOUCH_SHIFT: u32 = 52;
    const TOUCH_MASK: u64 = 0x7F << Self::TOUCH_SHIFT;
    pub const HAS_SCROLL_MARGIN: u64 = 1 << 59;
    pub const HAS_SCROLL_PADDING: u64 = 1 << 60;
    pub const SCROLL_Q_NONE: i16 = i16::MIN;

    pub const EMPTY: Self = Self {
        flags: 0,
        accent_color: IssColor::TRANSPARENT,
        caret_color: IssColor::TRANSPARENT,
        scrollbar_thumb: IssColor::TRANSPARENT,
        scrollbar_track: IssColor::TRANSPARENT,
        scroll_margin_q: [Self::SCROLL_Q_NONE; 4],
        scroll_padding_q: [Self::SCROLL_Q_NONE; 4],
    };

    #[inline]
    pub fn encode_scroll_q4(px: f32) -> i16 {
        let q = (px * 4.0)
            .round()
            .clamp(f32::from(i16::MIN + 1), f32::from(i16::MAX)) as i16;
        if q == Self::SCROLL_Q_NONE {
            i16::MIN + 1
        } else {
            q
        }
    }

    #[inline]
    pub const fn decode_scroll_q4(q: i16) -> Option<f32> {
        if q == Self::SCROLL_Q_NONE {
            None
        } else {
            Some((q as f32) * 0.25)
        }
    }

    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.flags == 0
    }

    #[inline]
    pub const fn needs_container_interactivity(&self) -> bool {
        self.cursor().is_some()
            || self.pointer_events().is_some()
            || self.scrollbar_width().is_some()
            || self.scrollbar_gutter().is_some()
            || self.scrollbar_thumb().is_some()
            || self.scrollbar_track().is_some()
            || self.scroll_snap_type().is_some()
            || self.scroll_snap_align().is_some()
    }

    #[inline]
    pub const fn accent_color(&self) -> Option<AccentColor> {
        match (self.flags & Self::ACCENT_MASK) >> Self::ACCENT_SHIFT {
            1 => Some(AccentColor::Auto),
            2 => Some(AccentColor::Inherit),
            3 => Some(AccentColor::Current),
            4 => Some(AccentColor::Color(self.accent_color)),
            5 => Some(AccentColor::Custom),
            _ => None,
        }
    }

    #[inline]
    pub fn set_accent_color(&mut self, v: Option<AccentColor>) {
        let (code, color) = match v {
            None => (0, IssColor::TRANSPARENT),
            Some(AccentColor::Auto) => (1, IssColor::TRANSPARENT),
            Some(AccentColor::Inherit) => (2, IssColor::TRANSPARENT),
            Some(AccentColor::Current) => (3, IssColor::TRANSPARENT),
            Some(AccentColor::Color(c)) => (4, c),
            Some(AccentColor::Custom) => (5, IssColor::TRANSPARENT),
        };
        self.flags = (self.flags & !Self::ACCENT_MASK) | (code << Self::ACCENT_SHIFT);
        self.accent_color = color;
    }

    #[inline]
    pub const fn appearance(&self) -> Option<Appearance> {
        match (self.flags & Self::APPEARANCE_MASK) >> Self::APPEARANCE_SHIFT {
            1 => Some(Appearance::None),
            2 => Some(Appearance::Auto),
            _ => None,
        }
    }

    #[inline]
    pub fn set_appearance(&mut self, v: Option<Appearance>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags = (self.flags & !Self::APPEARANCE_MASK) | (code << Self::APPEARANCE_SHIFT);
    }

    #[inline]
    pub const fn caret_color(&self) -> Option<CaretColor> {
        match (self.flags & Self::CARET_MASK) >> Self::CARET_SHIFT {
            1 => Some(CaretColor::Auto),
            2 => Some(CaretColor::Inherit),
            3 => Some(CaretColor::Current),
            4 => Some(CaretColor::Color(self.caret_color)),
            5 => Some(CaretColor::Custom),
            _ => None,
        }
    }

    #[inline]
    pub fn set_caret_color(&mut self, v: Option<CaretColor>) {
        let (code, color) = match v {
            None => (0, IssColor::TRANSPARENT),
            Some(CaretColor::Auto) => (1, IssColor::TRANSPARENT),
            Some(CaretColor::Inherit) => (2, IssColor::TRANSPARENT),
            Some(CaretColor::Current) => (3, IssColor::TRANSPARENT),
            Some(CaretColor::Color(c)) => (4, c),
            Some(CaretColor::Custom) => (5, IssColor::TRANSPARENT),
        };
        self.flags = (self.flags & !Self::CARET_MASK) | (code << Self::CARET_SHIFT);
        self.caret_color = color;
    }

    #[inline]
    pub const fn color_scheme(&self) -> Option<ColorScheme> {
        match (self.flags & Self::SCHEME_MASK) >> Self::SCHEME_SHIFT {
            1 => Some(ColorScheme::Normal),
            2 => Some(ColorScheme::Dark),
            3 => Some(ColorScheme::Light),
            4 => Some(ColorScheme::LightDark),
            5 => Some(ColorScheme::OnlyDark),
            6 => Some(ColorScheme::OnlyLight),
            _ => None,
        }
    }

    #[inline]
    pub fn set_color_scheme(&mut self, v: Option<ColorScheme>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags = (self.flags & !Self::SCHEME_MASK) | (code << Self::SCHEME_SHIFT);
    }

    #[inline]
    pub const fn cursor(&self) -> Option<Cursor> {
        Cursor::from_code(((self.flags & Self::CURSOR_MASK) >> Self::CURSOR_SHIFT) as u8)
    }

    #[inline]
    pub fn set_cursor(&mut self, v: Option<Cursor>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags = (self.flags & !Self::CURSOR_MASK) | (code << Self::CURSOR_SHIFT);
    }

    #[inline]
    pub const fn field_sizing(&self) -> Option<FieldSizing> {
        match (self.flags & Self::FIELD_SIZING_MASK) >> Self::FIELD_SIZING_SHIFT {
            1 => Some(FieldSizing::Fixed),
            2 => Some(FieldSizing::Content),
            _ => None,
        }
    }

    #[inline]
    pub fn set_field_sizing(&mut self, v: Option<FieldSizing>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags = (self.flags & !Self::FIELD_SIZING_MASK) | (code << Self::FIELD_SIZING_SHIFT);
    }

    #[inline]
    pub const fn pointer_events(&self) -> Option<PointerEvents> {
        match (self.flags & Self::POINTER_EVENTS_MASK) >> Self::POINTER_EVENTS_SHIFT {
            1 => Some(PointerEvents::None),
            2 => Some(PointerEvents::Auto),
            _ => None,
        }
    }

    #[inline]
    pub fn set_pointer_events(&mut self, v: Option<PointerEvents>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags =
            (self.flags & !Self::POINTER_EVENTS_MASK) | (code << Self::POINTER_EVENTS_SHIFT);
    }

    #[inline]
    pub const fn resize(&self) -> Option<Resize> {
        match (self.flags & Self::RESIZE_MASK) >> Self::RESIZE_SHIFT {
            1 => Some(Resize::None),
            2 => Some(Resize::Both),
            3 => Some(Resize::Vertical),
            4 => Some(Resize::Horizontal),
            _ => None,
        }
    }

    #[inline]
    pub fn set_resize(&mut self, v: Option<Resize>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags = (self.flags & !Self::RESIZE_MASK) | (code << Self::RESIZE_SHIFT);
    }

    #[inline]
    pub const fn scroll_behavior(&self) -> Option<ScrollBehavior> {
        match (self.flags & Self::SCROLL_BEHAVIOR_MASK) >> Self::SCROLL_BEHAVIOR_SHIFT {
            1 => Some(ScrollBehavior::Auto),
            2 => Some(ScrollBehavior::Smooth),
            _ => None,
        }
    }

    #[inline]
    pub fn set_scroll_behavior(&mut self, v: Option<ScrollBehavior>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags =
            (self.flags & !Self::SCROLL_BEHAVIOR_MASK) | (code << Self::SCROLL_BEHAVIOR_SHIFT);
    }

    #[inline]
    pub const fn scrollbar_thumb(&self) -> Option<ScrollbarColorPart> {
        match (self.flags & Self::SB_THUMB_MASK) >> Self::SB_THUMB_SHIFT {
            1 => Some(ScrollbarColorPart::Auto),
            2 => Some(ScrollbarColorPart::Inherit),
            3 => Some(ScrollbarColorPart::Current),
            4 => Some(ScrollbarColorPart::Color(self.scrollbar_thumb)),
            5 => Some(ScrollbarColorPart::Custom),
            _ => None,
        }
    }

    #[inline]
    pub fn set_scrollbar_thumb(&mut self, v: Option<ScrollbarColorPart>) {
        let (code, color) = match v {
            None => (0, IssColor::TRANSPARENT),
            Some(ScrollbarColorPart::Auto) => (1, IssColor::TRANSPARENT),
            Some(ScrollbarColorPart::Inherit) => (2, IssColor::TRANSPARENT),
            Some(ScrollbarColorPart::Current) => (3, IssColor::TRANSPARENT),
            Some(ScrollbarColorPart::Color(c)) => (4, c),
            Some(ScrollbarColorPart::Custom) => (5, IssColor::TRANSPARENT),
        };
        self.flags = (self.flags & !Self::SB_THUMB_MASK) | (code << Self::SB_THUMB_SHIFT);
        self.scrollbar_thumb = color;
    }

    #[inline]
    pub const fn scrollbar_track(&self) -> Option<ScrollbarColorPart> {
        match (self.flags & Self::SB_TRACK_MASK) >> Self::SB_TRACK_SHIFT {
            1 => Some(ScrollbarColorPart::Auto),
            2 => Some(ScrollbarColorPart::Inherit),
            3 => Some(ScrollbarColorPart::Current),
            4 => Some(ScrollbarColorPart::Color(self.scrollbar_track)),
            5 => Some(ScrollbarColorPart::Custom),
            _ => None,
        }
    }

    #[inline]
    pub fn set_scrollbar_track(&mut self, v: Option<ScrollbarColorPart>) {
        let (code, color) = match v {
            None => (0, IssColor::TRANSPARENT),
            Some(ScrollbarColorPart::Auto) => (1, IssColor::TRANSPARENT),
            Some(ScrollbarColorPart::Inherit) => (2, IssColor::TRANSPARENT),
            Some(ScrollbarColorPart::Current) => (3, IssColor::TRANSPARENT),
            Some(ScrollbarColorPart::Color(c)) => (4, c),
            Some(ScrollbarColorPart::Custom) => (5, IssColor::TRANSPARENT),
        };
        self.flags = (self.flags & !Self::SB_TRACK_MASK) | (code << Self::SB_TRACK_SHIFT);
        self.scrollbar_track = color;
    }

    #[inline]
    pub fn set_scrollbar_color_auto(&mut self) {
        self.set_scrollbar_thumb(Some(ScrollbarColorPart::Auto));
        self.set_scrollbar_track(None);
    }

    #[inline]
    pub const fn scrollbar_width(&self) -> Option<ScrollbarWidth> {
        match (self.flags & Self::SB_WIDTH_MASK) >> Self::SB_WIDTH_SHIFT {
            1 => Some(ScrollbarWidth::Auto),
            2 => Some(ScrollbarWidth::Thin),
            3 => Some(ScrollbarWidth::None),
            _ => None,
        }
    }

    #[inline]
    pub fn set_scrollbar_width(&mut self, v: Option<ScrollbarWidth>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags = (self.flags & !Self::SB_WIDTH_MASK) | (code << Self::SB_WIDTH_SHIFT);
    }

    #[inline]
    pub const fn scrollbar_gutter(&self) -> Option<ScrollbarGutter> {
        match (self.flags & Self::SB_GUTTER_MASK) >> Self::SB_GUTTER_SHIFT {
            1 => Some(ScrollbarGutter::Auto),
            2 => Some(ScrollbarGutter::Stable),
            3 => Some(ScrollbarGutter::StableBothEdges),
            _ => None,
        }
    }

    #[inline]
    pub fn set_scrollbar_gutter(&mut self, v: Option<ScrollbarGutter>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags = (self.flags & !Self::SB_GUTTER_MASK) | (code << Self::SB_GUTTER_SHIFT);
    }

    #[inline]
    pub fn set_scroll_margin(&mut self, mask: u8, px: f32) {
        let q = Self::encode_scroll_q4(px);
        if (mask & 1) != 0 { self.scroll_margin_q[0] = q; }
        if (mask & 2) != 0 { self.scroll_margin_q[1] = q; }
        if (mask & 4) != 0 { self.scroll_margin_q[2] = q; }
        if (mask & 8) != 0 { self.scroll_margin_q[3] = q; }
        if mask != 0 {
            self.flags |= Self::HAS_SCROLL_MARGIN;
        }
    }

    #[inline]
    pub fn set_scroll_padding(&mut self, mask: u8, px: f32) {
        let q = Self::encode_scroll_q4(px);
        if (mask & 1) != 0 { self.scroll_padding_q[0] = q; }
        if (mask & 2) != 0 { self.scroll_padding_q[1] = q; }
        if (mask & 4) != 0 { self.scroll_padding_q[2] = q; }
        if (mask & 8) != 0 { self.scroll_padding_q[3] = q; }
        if mask != 0 {
            self.flags |= Self::HAS_SCROLL_PADDING;
        }
    }

    #[inline]
    pub const fn scroll_margin_px(&self) -> [Option<f32>; 4] {
        [
            Self::decode_scroll_q4(self.scroll_margin_q[0]),
            Self::decode_scroll_q4(self.scroll_margin_q[1]),
            Self::decode_scroll_q4(self.scroll_margin_q[2]),
            Self::decode_scroll_q4(self.scroll_margin_q[3]),
        ]
    }

    #[inline]
    pub const fn scroll_padding_px(&self) -> [Option<f32>; 4] {
        [
            Self::decode_scroll_q4(self.scroll_padding_q[0]),
            Self::decode_scroll_q4(self.scroll_padding_q[1]),
            Self::decode_scroll_q4(self.scroll_padding_q[2]),
            Self::decode_scroll_q4(self.scroll_padding_q[3]),
        ]
    }

    #[inline]
    pub const fn has_scroll_margin(&self) -> bool {
        (self.flags & Self::HAS_SCROLL_MARGIN) != 0
    }

    #[inline]
    pub const fn has_scroll_padding(&self) -> bool {
        (self.flags & Self::HAS_SCROLL_PADDING) != 0
    }

    #[inline]
    pub const fn scroll_snap_align(&self) -> Option<ScrollSnapAlign> {
        match (self.flags & Self::SNAP_ALIGN_MASK) >> Self::SNAP_ALIGN_SHIFT {
            1 => Some(ScrollSnapAlign::Start),
            2 => Some(ScrollSnapAlign::End),
            3 => Some(ScrollSnapAlign::Center),
            4 => Some(ScrollSnapAlign::None),
            _ => None,
        }
    }

    #[inline]
    pub fn set_scroll_snap_align(&mut self, v: Option<ScrollSnapAlign>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags = (self.flags & !Self::SNAP_ALIGN_MASK) | (code << Self::SNAP_ALIGN_SHIFT);
    }

    #[inline]
    pub const fn scroll_snap_stop(&self) -> Option<ScrollSnapStop> {
        match (self.flags & Self::SNAP_STOP_MASK) >> Self::SNAP_STOP_SHIFT {
            1 => Some(ScrollSnapStop::Normal),
            2 => Some(ScrollSnapStop::Always),
            _ => None,
        }
    }

    #[inline]
    pub fn set_scroll_snap_stop(&mut self, v: Option<ScrollSnapStop>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags = (self.flags & !Self::SNAP_STOP_MASK) | (code << Self::SNAP_STOP_SHIFT);
    }

    #[inline]
    pub const fn scroll_snap_type(&self) -> Option<ScrollSnapType> {
        match (self.flags & Self::SNAP_TYPE_MASK) >> Self::SNAP_TYPE_SHIFT {
            1 => Some(ScrollSnapType::None),
            2 => Some(ScrollSnapType::X),
            3 => Some(ScrollSnapType::Y),
            4 => Some(ScrollSnapType::Both),
            _ => None,
        }
    }

    #[inline]
    pub fn set_scroll_snap_type(&mut self, v: Option<ScrollSnapType>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags = (self.flags & !Self::SNAP_TYPE_MASK) | (code << Self::SNAP_TYPE_SHIFT);
    }

    #[inline]
    pub const fn scroll_snap_strictness(&self) -> Option<ScrollSnapStrictness> {
        match (self.flags & Self::SNAP_STRICT_MASK) >> Self::SNAP_STRICT_SHIFT {
            1 => Some(ScrollSnapStrictness::Mandatory),
            2 => Some(ScrollSnapStrictness::Proximity),
            _ => None,
        }
    }

    #[inline]
    pub fn set_scroll_snap_strictness(&mut self, v: Option<ScrollSnapStrictness>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags = (self.flags & !Self::SNAP_STRICT_MASK) | (code << Self::SNAP_STRICT_SHIFT);
    }

    #[inline]
    pub const fn touch_action(&self) -> TouchAction {
        TouchAction(((self.flags & Self::TOUCH_MASK) >> Self::TOUCH_SHIFT) as u8)
    }

    #[inline]
    pub fn apply_touch_action(&mut self, ta: TouchAction) {
        let merged = self.touch_action().apply(ta);
        self.flags = (self.flags & !Self::TOUCH_MASK) | ((merged.0 as u64) << Self::TOUCH_SHIFT);
    }

    #[inline]
    pub const fn user_select(&self) -> Option<UserSelect> {
        match (self.flags & Self::USER_SELECT_MASK) >> Self::USER_SELECT_SHIFT {
            1 => Some(UserSelect::None),
            2 => Some(UserSelect::Text),
            3 => Some(UserSelect::All),
            4 => Some(UserSelect::Auto),
            _ => None,
        }
    }

    #[inline]
    pub fn set_user_select(&mut self, v: Option<UserSelect>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags = (self.flags & !Self::USER_SELECT_MASK) | (code << Self::USER_SELECT_SHIFT);
    }

    #[inline]
    pub const fn will_change(&self) -> Option<WillChange> {
        match (self.flags & Self::WILL_CHANGE_MASK) >> Self::WILL_CHANGE_SHIFT {
            1 => Some(WillChange::Auto),
            2 => Some(WillChange::Scroll),
            3 => Some(WillChange::Contents),
            4 => Some(WillChange::Transform),
            5 => Some(WillChange::Custom),
            _ => None,
        }
    }

    #[inline]
    pub fn set_will_change(&mut self, v: Option<WillChange>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags = (self.flags & !Self::WILL_CHANGE_MASK) | (code << Self::WILL_CHANGE_SHIFT);
    }
}

/// Combined cold bundle allocated only when a widget combines multiple cold families
/// (e.g. cold layout + grid + gradient background + custom border/outline + effects + filters + transforms + motion/svg).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColdFull {
    pub layout: ColdLayout,
    pub grid: ColdGrid,
    pub bg: ColdBackground,
    pub border: ColdBorderOutline,
    pub effects: ColdEffects,
    pub filters: ColdFilters,
    pub transforms: ColdTransforms,
    pub motion: ColdMotionSvg,
    pub interactivity: ColdInteractivity,
}

impl Default for ColdFull {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl ColdFull {
    pub const EMPTY: Self = Self {
        layout: ColdLayout::EMPTY,
        grid: ColdGrid::EMPTY,
        bg: ColdBackground::EMPTY,
        border: ColdBorderOutline::EMPTY,
        effects: ColdEffects::EMPTY,
        filters: ColdFilters::EMPTY,
        transforms: ColdTransforms::EMPTY,
        motion: ColdMotionSvg::EMPTY,
        interactivity: ColdInteractivity::EMPTY,
    };
}

/// Static `.rodata` cold handle stored inside [`CompiledStyle`] (`Copy`, `const`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StaticCold {
    None,
    Layout(&'static ColdLayout),
    Grid(&'static ColdGrid),
    Bg(&'static ColdBackground),
    Border(&'static ColdBorderOutline),
    Effects(&'static ColdEffects),
    Filters(&'static ColdFilters),
    Transforms(&'static ColdTransforms),
    Motion(&'static ColdMotionSvg),
    Interactivity(&'static ColdInteractivity),
    Full(&'static ColdFull),
}

impl StaticCold {
    #[inline]
    pub const fn layout(self) -> Option<&'static ColdLayout> {
        match self {
            Self::Layout(l) => Some(l),
            Self::Full(f) => Some(&f.layout),
            _ => None,
        }
    }

    #[inline]
    pub const fn grid(self) -> Option<&'static ColdGrid> {
        match self {
            Self::Grid(g) => Some(g),
            Self::Full(f) => Some(&f.grid),
            _ => None,
        }
    }

    #[inline]
    pub const fn bg(self) -> Option<&'static ColdBackground> {
        match self {
            Self::Bg(b) => Some(b),
            Self::Full(f) => Some(&f.bg),
            _ => None,
        }
    }

    #[inline]
    pub const fn border(self) -> Option<&'static ColdBorderOutline> {
        match self {
            Self::Border(bo) => Some(bo),
            Self::Full(f) => Some(&f.border),
            _ => None,
        }
    }

    #[inline]
    pub const fn effects(self) -> Option<&'static ColdEffects> {
        match self {
            Self::Effects(e) => Some(e),
            Self::Full(f) => Some(&f.effects),
            _ => None,
        }
    }

    #[inline]
    pub const fn filters(self) -> Option<&'static ColdFilters> {
        match self {
            Self::Filters(fi) => Some(fi),
            Self::Full(f) => Some(&f.filters),
            _ => None,
        }
    }

    #[inline]
    pub const fn transforms(self) -> Option<&'static ColdTransforms> {
        match self {
            Self::Transforms(tr) => Some(tr),
            Self::Full(f) => Some(&f.transforms),
            _ => None,
        }
    }

    #[inline]
    pub const fn motion(self) -> Option<&'static ColdMotionSvg> {
        match self {
            Self::Motion(m) => Some(m),
            Self::Full(f) => Some(&f.motion),
            _ => None,
        }
    }

    #[inline]
    pub const fn interactivity(self) -> Option<&'static ColdInteractivity> {
        match self {
            Self::Interactivity(ia) => Some(ia),
            Self::Full(f) => Some(&f.interactivity),
            _ => None,
        }
    }
}

/// Computes the exact [`FeatureFlags`] bitmask for a `(HotStyle, Option<&ColdLayout>, Option<&ColdTypography>)` triple.
pub const fn compute_features(
    hot: &HotStyle,
    cold: Option<&ColdLayout>,
    typo: Option<&ColdTypography>,
) -> FeatureFlags {
    compute_features_all(hot, cold, None, None, None, None, None, None, None, None, typo)
}

/// Computes the exact [`FeatureFlags`] bitmask across hot, cold layout, cold background,
/// cold border/outline, cold effects, and cold typography storage.
pub const fn compute_features_full(
    hot: &HotStyle,
    cold: Option<&ColdLayout>,
    bg: Option<&ColdBackground>,
    border: Option<&ColdBorderOutline>,
    effects: Option<&ColdEffects>,
    typo: Option<&ColdTypography>,
) -> FeatureFlags {
    compute_features_all(hot, cold, None, bg, border, effects, None, None, None, None, typo)
}

/// Computes the exact [`FeatureFlags`] bitmask across hot and ALL cold storage families
/// (layout, grid, background, border/outline, effects, filters, transforms, motion/svg, interactivity, and typography).
#[allow(clippy::too_many_arguments)]
pub const fn compute_features_all(
    hot: &HotStyle,
    cold: Option<&ColdLayout>,
    grid: Option<&ColdGrid>,
    bg: Option<&ColdBackground>,
    border: Option<&ColdBorderOutline>,
    effects: Option<&ColdEffects>,
    filters: Option<&ColdFilters>,
    transforms: Option<&ColdTransforms>,
    motion: Option<&ColdMotionSvg>,
    interactivity: Option<&ColdInteractivity>,
    typo: Option<&ColdTypography>,
) -> FeatureFlags {
    let mut bits: u32 = 0;

    if hot.has_margin() || hot.flags.margin_auto_mask() != 0 {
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
    );

    let cold_sized = match cold {
        Some(c) => {
            c.aspect_ratio.is_some()
                || c.min_width.is_some()
                || c.min_height.is_some()
                || c.max_height.is_some()
                || c.inline_size.is_some()
                || c.min_inline_size.is_some()
                || c.max_inline_size.is_some()
                || c.block_size.is_some()
                || c.min_block_size.is_some()
                || c.max_block_size.is_some()
                || matches!(c.box_sizing(), Some(BoxSizing::Content))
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
        if c.space_x.is_some()
            || c.space_y.is_some()
            || c.space_x_reverse()
            || c.space_y_reverse()
        {
            bits |= FeatureFlags::HAS_SPACE_BETWEEN.0;
        }
        if matches!(c.visibility(), Some(Visibility::Hidden | Visibility::Collapse)) {
            bits |= FeatureFlags::HAS_VISIBILITY_OR_HIDDEN.0;
        }
        if matches!(c.isolation(), Some(Isolation::Isolate)) {
            bits |= FeatureFlags::HAS_ISOLATION.0;
        }
        if c.float().is_some() || c.clear().is_some() {
            bits |= FeatureFlags::HAS_FLOAT_OR_CLEAR.0;
        }
    }

    if hot.is_hidden() {
        bits |= FeatureFlags::HAS_VISIBILITY_OR_HIDDEN.0;
    }

    if let Some(t) = typo {
        if t.list_style_type.is_some()
            || t.list_style_position.is_some()
            || t.list_style_image.is_some()
        {
            bits |= FeatureFlags::HAS_LIST_STYLE.0;
        }
    }

    let cold_breaks = match cold {
        Some(c) => {
            c.break_before().is_some() || c.break_after().is_some() || c.break_inside().is_some()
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
                || c.order().is_some()
                || c.min_width.is_some()
                || c.min_height.is_some()
                || c.max_height.is_some()
                || c.min_inline_size.is_some()
                || c.max_inline_size.is_some()
                || c.min_block_size.is_some()
                || c.max_block_size.is_some()
        }
        None => false,
    };
    let grid_item_meta = match grid {
        Some(g) => {
            g.grid_col_start.is_some()
                || g.grid_col_end.is_some()
                || g.grid_row_start.is_some()
                || g.grid_row_end.is_some()
        }
        None => false,
    };
    let typo_flex_grid = match typo {
        Some(t) => t.vertical_align.is_some(),
        None => false,
    };
    if cold_flex_grid
        || grid_item_meta
        || typo_flex_grid
        || hot.flags.align_self().is_some()
        || hot.flags.justify_self().is_some()
    {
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

    let hot_ext_typo = matches!(
        hot.flags.white_space(),
        Some(
            WhiteSpace::Normal
                | WhiteSpace::Pre
                | WhiteSpace::PreLine
                | WhiteSpace::PreWrap
                | WhiteSpace::BreakSpaces
        )
    ) || matches!(hot.flags.text_align(), Some(TextAlign::Justify));
    let cold_ext_typo = match typo {
        Some(t) => t.needs_extended_text(),
        None => false,
    };
    let bg_clip_text = matches!(bg, Some(b) if matches!(b.clip, Some(BgClip::Text)));
    let has_text_shadow = match effects {
        Some(e) => e.text_shadow().is_some(),
        None => false,
    };
    if hot_ext_typo || cold_ext_typo || bg_clip_text || has_text_shadow {
        bits |= FeatureFlags::HAS_EXTENDED_TYPOGRAPHY.0;
    }

    if let Some(b) = bg {
        if b.needs_bg_effects() {
            bits |= FeatureFlags::HAS_BG_EFFECTS.0;
        }
    }

    if let Some(bo) = border {
        if bo.needs_border_outline() {
            bits |= FeatureFlags::HAS_BORDER_OUTLINE.0;
        }
    }

    let hot_effects = (hot.opacity.is_some() && hot.opacity.unwrap_or(1.0) < 0.999)
        || matches!(
            hot.flags.shadow(),
            Some(
                ShadowPreset::TwoXs
                    | ShadowPreset::Lg
                    | ShadowPreset::Xl
                    | ShadowPreset::TwoXl
                    | ShadowPreset::Custom
            )
        );
    let cold_effects = match effects {
        Some(e) => e.needs_container_effects(),
        None => false,
    };
    if hot_effects || cold_effects {
        bits |= FeatureFlags::HAS_EFFECTS.0;
    }

    if let Some(fi) = filters {
        if fi.needs_container_filters() {
            bits |= FeatureFlags::HAS_FILTERS.0;
        }
    }

    if let Some(tr) = transforms {
        if tr.needs_container_transforms() {
            bits |= FeatureFlags::HAS_TRANSFORMS.0;
        }
    }

    if let Some(m) = motion {
        if m.has_active_animation() {
            bits |= FeatureFlags::HAS_ANIMATION.0;
        }
        if m.is_sr_only() {
            bits |= FeatureFlags::HAS_VISIBILITY_OR_HIDDEN.0;
        }
    }

    if let Some(ia) = interactivity {
        if ia.needs_container_interactivity() {
            bits |= FeatureFlags::HAS_INTERACTIVITY.0;
        }
    }

    FeatureFlags(bits)
}

/// Zero-copy storage for out-of-line [`ColdLayout`], [`ColdGrid`], [`ColdBackground`], [`ColdBorderOutline`],
/// [`ColdEffects`], [`ColdFilters`], [`ColdTransforms`], [`ColdMotionSvg`], and [`ColdInteractivity`].
/// Single-pointer payload variants keep `size_of::<ColdStorage>() == 16 B` and `size_of::<IssStyle>() <= 192 B`.
#[derive(Debug, Clone, Default)]
pub enum ColdStorage {
    #[default]
    None,
    Static(&'static ColdLayout),
    StaticGrid(&'static ColdGrid),
    StaticBg(&'static ColdBackground),
    StaticBorder(&'static ColdBorderOutline),
    StaticEffects(&'static ColdEffects),
    StaticFilters(&'static ColdFilters),
    StaticTransforms(&'static ColdTransforms),
    StaticMotion(&'static ColdMotionSvg),
    StaticInteractivity(&'static ColdInteractivity),
    StaticFull(&'static ColdFull),
    Owned(Box<ColdLayout>),
    OwnedGrid(Box<ColdGrid>),
    OwnedBg(Box<ColdBackground>),
    OwnedBorder(Box<ColdBorderOutline>),
    OwnedEffects(Box<ColdEffects>),
    OwnedFilters(Box<ColdFilters>),
    OwnedTransforms(Box<ColdTransforms>),
    OwnedMotion(Box<ColdMotionSvg>),
    OwnedInteractivity(Box<ColdInteractivity>),
    OwnedFull(Box<ColdFull>),
}

impl ColdStorage {
    #[inline]
    pub fn as_ref(&self) -> Option<&ColdLayout> {
        match self {
            Self::Static(s) => Some(s),
            Self::Owned(b) => Some(b),
            Self::StaticFull(f) => Some(&f.layout),
            Self::OwnedFull(f) => Some(&f.layout),
            _ => None,
        }
    }

    #[inline]
    pub fn grid_ref(&self) -> Option<&ColdGrid> {
        match self {
            Self::StaticGrid(g) => Some(g),
            Self::OwnedGrid(g) => Some(g),
            Self::StaticFull(f) => Some(&f.grid),
            Self::OwnedFull(f) => Some(&f.grid),
            _ => None,
        }
    }

    #[inline]
    pub fn bg_ref(&self) -> Option<&ColdBackground> {
        match self {
            Self::StaticBg(b) => Some(b),
            Self::OwnedBg(b) => Some(b),
            Self::StaticFull(f) => Some(&f.bg),
            Self::OwnedFull(f) => Some(&f.bg),
            _ => None,
        }
    }

    #[inline]
    pub fn border_ref(&self) -> Option<&ColdBorderOutline> {
        match self {
            Self::StaticBorder(bo) => Some(bo),
            Self::OwnedBorder(bo) => Some(bo),
            Self::StaticFull(f) => Some(&f.border),
            Self::OwnedFull(f) => Some(&f.border),
            _ => None,
        }
    }

    #[inline]
    pub fn effects_ref(&self) -> Option<&ColdEffects> {
        match self {
            Self::StaticEffects(e) => Some(e),
            Self::OwnedEffects(e) => Some(e),
            Self::StaticFull(f) => Some(&f.effects),
            Self::OwnedFull(f) => Some(&f.effects),
            _ => None,
        }
    }

    #[inline]
    pub fn filters_ref(&self) -> Option<&ColdFilters> {
        match self {
            Self::StaticFilters(fi) => Some(fi),
            Self::OwnedFilters(fi) => Some(fi),
            Self::StaticFull(f) => Some(&f.filters),
            Self::OwnedFull(f) => Some(&f.filters),
            _ => None,
        }
    }

    #[inline]
    pub fn transforms_ref(&self) -> Option<&ColdTransforms> {
        match self {
            Self::StaticTransforms(tr) => Some(tr),
            Self::OwnedTransforms(tr) => Some(tr),
            Self::StaticFull(f) => Some(&f.transforms),
            Self::OwnedFull(f) => Some(&f.transforms),
            _ => None,
        }
    }

    #[inline]
    pub fn motion_ref(&self) -> Option<&ColdMotionSvg> {
        match self {
            Self::StaticMotion(m) => Some(m),
            Self::OwnedMotion(m) => Some(m),
            Self::StaticFull(f) => Some(&f.motion),
            Self::OwnedFull(f) => Some(&f.motion),
            _ => None,
        }
    }

    #[inline]
    pub fn interactivity_ref(&self) -> Option<&ColdInteractivity> {
        match self {
            Self::StaticInteractivity(ia) => Some(ia),
            Self::OwnedInteractivity(ia) => Some(ia),
            Self::StaticFull(f) => Some(&f.interactivity),
            Self::OwnedFull(f) => Some(&f.interactivity),
            _ => None,
        }
    }

    fn promote_to_full(&mut self) -> &mut ColdFull {
        let full = ColdFull {
            layout: self.as_ref().copied().unwrap_or(ColdLayout::EMPTY),
            grid: self.grid_ref().copied().unwrap_or(ColdGrid::EMPTY),
            bg: self.bg_ref().copied().unwrap_or(ColdBackground::EMPTY),
            border: self.border_ref().copied().unwrap_or(ColdBorderOutline::EMPTY),
            effects: self.effects_ref().copied().unwrap_or(ColdEffects::EMPTY),
            filters: self.filters_ref().copied().unwrap_or(ColdFilters::EMPTY),
            transforms: self.transforms_ref().copied().unwrap_or(ColdTransforms::EMPTY),
            motion: self.motion_ref().copied().unwrap_or(ColdMotionSvg::EMPTY),
            interactivity: self.interactivity_ref().copied().unwrap_or(ColdInteractivity::EMPTY),
        };
        *self = Self::OwnedFull(Box::new(full));
        match self {
            Self::OwnedFull(f) => f,
            _ => unreachable!(),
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
            Self::OwnedFull(f) => &mut f.layout,
            _ => &mut self.promote_to_full().layout,
        }
    }

    #[inline]
    pub fn make_mut_grid(&mut self) -> &mut ColdGrid {
        match self {
            Self::None => {
                *self = Self::OwnedGrid(Box::new(ColdGrid::EMPTY));
                match self {
                    Self::OwnedGrid(g) => g,
                    _ => unreachable!(),
                }
            }
            Self::StaticGrid(s) => {
                let copy = **s;
                *self = Self::OwnedGrid(Box::new(copy));
                match self {
                    Self::OwnedGrid(g) => g,
                    _ => unreachable!(),
                }
            }
            Self::OwnedGrid(g) => g,
            Self::OwnedFull(f) => &mut f.grid,
            _ => &mut self.promote_to_full().grid,
        }
    }

    #[inline]
    pub fn make_mut_bg(&mut self) -> &mut ColdBackground {
        match self {
            Self::None => {
                *self = Self::OwnedBg(Box::new(ColdBackground::EMPTY));
                match self {
                    Self::OwnedBg(b) => b,
                    _ => unreachable!(),
                }
            }
            Self::StaticBg(s) => {
                let copy = **s;
                *self = Self::OwnedBg(Box::new(copy));
                match self {
                    Self::OwnedBg(b) => b,
                    _ => unreachable!(),
                }
            }
            Self::OwnedBg(b) => b,
            Self::OwnedFull(f) => &mut f.bg,
            _ => &mut self.promote_to_full().bg,
        }
    }

    #[inline]
    pub fn make_mut_border(&mut self) -> &mut ColdBorderOutline {
        match self {
            Self::None => {
                *self = Self::OwnedBorder(Box::new(ColdBorderOutline::EMPTY));
                match self {
                    Self::OwnedBorder(b) => b,
                    _ => unreachable!(),
                }
            }
            Self::StaticBorder(s) => {
                let copy = **s;
                *self = Self::OwnedBorder(Box::new(copy));
                match self {
                    Self::OwnedBorder(b) => b,
                    _ => unreachable!(),
                }
            }
            Self::OwnedBorder(b) => b,
            Self::OwnedFull(f) => &mut f.border,
            _ => &mut self.promote_to_full().border,
        }
    }

    #[inline]
    pub fn make_mut_effects(&mut self) -> &mut ColdEffects {
        match self {
            Self::None => {
                *self = Self::OwnedEffects(Box::new(ColdEffects::EMPTY));
                match self {
                    Self::OwnedEffects(e) => e,
                    _ => unreachable!(),
                }
            }
            Self::StaticEffects(s) => {
                let copy = **s;
                *self = Self::OwnedEffects(Box::new(copy));
                match self {
                    Self::OwnedEffects(e) => e,
                    _ => unreachable!(),
                }
            }
            Self::OwnedEffects(e) => e,
            Self::OwnedFull(f) => &mut f.effects,
            _ => &mut self.promote_to_full().effects,
        }
    }

    #[inline]
    pub fn make_mut_filters(&mut self) -> &mut ColdFilters {
        match self {
            Self::None => {
                *self = Self::OwnedFilters(Box::new(ColdFilters::EMPTY));
                match self {
                    Self::OwnedFilters(fi) => fi,
                    _ => unreachable!(),
                }
            }
            Self::StaticFilters(s) => {
                let copy = **s;
                *self = Self::OwnedFilters(Box::new(copy));
                match self {
                    Self::OwnedFilters(fi) => fi,
                    _ => unreachable!(),
                }
            }
            Self::OwnedFilters(fi) => fi,
            Self::OwnedFull(f) => &mut f.filters,
            _ => &mut self.promote_to_full().filters,
        }
    }

    #[inline]
    pub fn make_mut_transforms(&mut self) -> &mut ColdTransforms {
        match self {
            Self::None => {
                *self = Self::OwnedTransforms(Box::new(ColdTransforms::EMPTY));
                match self {
                    Self::OwnedTransforms(tr) => tr,
                    _ => unreachable!(),
                }
            }
            Self::StaticTransforms(s) => {
                let copy = **s;
                *self = Self::OwnedTransforms(Box::new(copy));
                match self {
                    Self::OwnedTransforms(tr) => tr,
                    _ => unreachable!(),
                }
            }
            Self::OwnedTransforms(tr) => tr,
            Self::OwnedFull(f) => &mut f.transforms,
            _ => &mut self.promote_to_full().transforms,
        }
    }

    #[inline]
    pub fn make_mut_motion(&mut self) -> &mut ColdMotionSvg {
        match self {
            Self::None => {
                *self = Self::OwnedMotion(Box::new(ColdMotionSvg::EMPTY));
                match self {
                    Self::OwnedMotion(m) => m,
                    _ => unreachable!(),
                }
            }
            Self::StaticMotion(s) => {
                let copy = **s;
                *self = Self::OwnedMotion(Box::new(copy));
                match self {
                    Self::OwnedMotion(m) => m,
                    _ => unreachable!(),
                }
            }
            Self::OwnedMotion(m) => m,
            Self::OwnedFull(f) => &mut f.motion,
            _ => &mut self.promote_to_full().motion,
        }
    }

    #[inline]
    pub fn make_mut_interactivity(&mut self) -> &mut ColdInteractivity {
        match self {
            Self::None => {
                *self = Self::OwnedInteractivity(Box::new(ColdInteractivity::EMPTY));
                match self {
                    Self::OwnedInteractivity(ia) => ia,
                    _ => unreachable!(),
                }
            }
            Self::StaticInteractivity(s) => {
                let copy = **s;
                *self = Self::OwnedInteractivity(Box::new(copy));
                match self {
                    Self::OwnedInteractivity(ia) => ia,
                    _ => unreachable!(),
                }
            }
            Self::OwnedInteractivity(ia) => ia,
            Self::OwnedFull(f) => &mut f.interactivity,
            _ => &mut self.promote_to_full().interactivity,
        }
    }
}

impl PartialEq for ColdStorage {
    fn eq(&self, other: &Self) -> bool {
        let la = self.as_ref().unwrap_or(&ColdLayout::EMPTY);
        let lb = other.as_ref().unwrap_or(&ColdLayout::EMPTY);
        let ga = self.grid_ref().unwrap_or(&ColdGrid::EMPTY);
        let gb = other.grid_ref().unwrap_or(&ColdGrid::EMPTY);
        let ba = self.bg_ref().unwrap_or(&ColdBackground::EMPTY);
        let bb = other.bg_ref().unwrap_or(&ColdBackground::EMPTY);
        let boa = self.border_ref().unwrap_or(&ColdBorderOutline::EMPTY);
        let bob = other.border_ref().unwrap_or(&ColdBorderOutline::EMPTY);
        let ea = self.effects_ref().unwrap_or(&ColdEffects::EMPTY);
        let eb = other.effects_ref().unwrap_or(&ColdEffects::EMPTY);
        let fa = self.filters_ref().unwrap_or(&ColdFilters::EMPTY);
        let fb = other.filters_ref().unwrap_or(&ColdFilters::EMPTY);
        let ta = self.transforms_ref().unwrap_or(&ColdTransforms::EMPTY);
        let tb = other.transforms_ref().unwrap_or(&ColdTransforms::EMPTY);
        let ma = self.motion_ref().unwrap_or(&ColdMotionSvg::EMPTY);
        let mb = other.motion_ref().unwrap_or(&ColdMotionSvg::EMPTY);
        let iaa = self.interactivity_ref().unwrap_or(&ColdInteractivity::EMPTY);
        let iab = other.interactivity_ref().unwrap_or(&ColdInteractivity::EMPTY);
        la == lb
            && ga == gb
            && ba == bb
            && boa == bob
            && ea == eb
            && fa == fb
            && ta == tb
            && ma == mb
            && iaa == iab
    }
}

/// Conditional variant bitmask (`sm:`, `md:`, `lg:`, `xl:`, `2xl:`, `dark:`, `hover:`, `active:`, `focus:`, `focus-visible:`, `disabled:`, important precedence, and combinations).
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
    pub const XXL: Self = Self(1 << 9);
    pub const FOCUS_VISIBLE: Self = Self(1 << 10);
    pub const IMPORTANT: Self = Self(1 << 11);

    pub const BREAKPOINT_MASK: u16 =
        Self::SM.0 | Self::MD.0 | Self::LG.0 | Self::XL.0 | Self::XXL.0;
    pub const STATE_MASK: u16 =
        Self::HOVER.0 | Self::ACTIVE.0 | Self::FOCUS.0 | Self::FOCUS_VISIBLE.0 | Self::DISABLED.0;
    pub const CONTEXT_MASK: u16 = Self::BREAKPOINT_MASK | Self::DARK.0 | Self::IMPORTANT.0;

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
    pub const fn has_important(self) -> bool {
        (self.0 & Self::IMPORTANT.0) != 0
    }

    #[inline]
    pub const fn state_bits(self) -> Self {
        Self(self.0 & Self::STATE_MASK)
    }

    #[inline]
    pub const fn matches_states(self, active_states: Self) -> bool {
        let req = self.0 & Self::STATE_MASK;
        req == 0 || (active_states.0 & req) == req
    }

    /// Cascade precedence rank for responsive+dark+important replay
    /// (`base < sm < md < lg < xl < 2xl`, then `dark` combos, then `!important` layer `12..=23`).
    #[inline]
    pub const fn cascade_rank(self) -> u8 {
        let imp_rank = if self.has_important() { 12 } else { 0 };
        let dark_rank = if self.has_dark() { 6 } else { 0 };
        let bp_rank = if self.contains(Self::XXL) {
            5
        } else if self.contains(Self::XL) {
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
        imp_rank + dark_rank + bp_rank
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
        if self.contains(Self::XXL) && viewport_width < Breakpoint::XXL_PX {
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
    /// Margin sides (`mask`: bit0=top, bit1=right, bit2=bottom, bit3=left, bit4=clear_auto).
    Margin { mask: u8, px: f32 },
    /// Auto margin sides (`mask`: bit0=top, bit1=right, bit2=bottom, bit3=left).
    MarginAuto(u8),
    MarginXAuto,
    /// Space-between utilities (`space-x-*`, `space-y-*`, `space-x-reverse`, `space-y-reverse`).
    SpaceX(f32),
    SpaceY(f32),
    SpaceXReverse,
    SpaceYReverse,
    /// Gap axes (`mask`: bit0=x, bit1=y).
    Gap { mask: u8, px: f32 },

    // Sizing (physical + logical)
    Width(IssLength),
    Height(IssLength),
    MinWidth(IssLength),
    MaxWidth(IssLength),
    MinHeight(IssLength),
    MaxHeight(IssLength),
    InlineSize(IssLength),
    MinInlineSize(IssLength),
    MaxInlineSize(IssLength),
    BlockSize(IssLength),
    MinBlockSize(IssLength),
    MaxBlockSize(IssLength),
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
    BgColorKeyword(BgColorKeyword),
    BgAttachment(BgAttachment),
    BgClip(BgClip),
    BgOrigin(BgOrigin),
    BgPositionPreset(BgPositionPreset),
    BgPosX(BgCoord),
    BgPosY(BgCoord),
    BgRepeat(BgRepeat),
    BgSizePreset(BgSizePreset),
    BgSizeX(BgSizeDim),
    BgSizeY(BgSizeDim),
    BgImageNone,
    BgLinearDir(GradientDirection),
    BgLinearAngle(f32),
    BgRadial,
    BgRadialShape(RadialShape),
    BgRadialExtent(RadialExtent),
    BgGradAtX(BgCoord),
    BgGradAtY(BgCoord),
    BgConic(f32),
    BgInterp(GradientInterp),
    BgFromColor(IssColor),
    BgFromColorKeyword(BgColorKeyword),
    BgFromPos(f32),
    BgViaColor(IssColor),
    BgViaColorKeyword(BgColorKeyword),
    BgViaPos(f32),
    BgViaNone,
    BgToColor(IssColor),
    BgToColorKeyword(BgColorKeyword),
    BgToPos(f32),
    BgImageStrReset,
    BgImageStrChunk { len: u8, bytes: [u8; 10] },
    Opacity(f32),

    // Borders, Radius, Ring, Divide, Outline
    BorderWidth { mask: u8, px: f32 },
    BorderColor(IssColor),
    BorderSideColor { mask: u8, color: IssColor },
    BorderSideColorKeyword { mask: u8, kw: BorderColorKeyword },
    BorderColorKeyword(BorderColorKeyword),
    BorderStyle(BorderStyle),
    BorderRadius { mask: u8, px: f32 },
    RingWidth(f32),
    RingColor(IssColor),
    DivideX(f32),
    DivideY(f32),
    DivideColor(IssColor),
    DivideColorKeyword(BorderColorKeyword),
    DivideStyle(BorderStyle),
    DivideXReverse,
    DivideYReverse,
    OutlineWidth(f32),
    OutlineColor(OutlineColor),
    OutlineStyle(OutlineStyle),
    OutlineOffset(f32),

    // Typography
    FontSize { px: f32, paired_lh_idx: u8 },
    LineHeight(LineHeight),
    FontWeight(FontWeight),
    FontFamily(FontFamily),
    FontStyle(FontStyle),
    FontSmoothing(FontSmoothing),
    FontStretch(FontStretch),
    FontVariantNumeric(FontVariantNumeric),
    LetterSpacing(LetterSpacing),
    LineClamp(LineClamp),
    ListStyleType(ListStyleType),
    ListStylePosition(ListStylePosition),
    ListStyleImage(ListStyleImage),
    TextColor(IssColor),
    TextColorKeyword(TextColorKeyword),
    TextAlign(TextAlign),
    TextDecorationLine(TextDecorationLine),
    TextDecorationColor(DecorationColor),
    TextDecorationStyle(TextDecorationStyle),
    TextDecorationThickness(TextDecorationThickness),
    TextUnderlineOffset(TextUnderlineOffset),
    TextTransform(TextTransform),
    TextOverflow(TextOverflow),
    TextWrap(TextWrap),
    TextIndent(f32),
    TabSize(u8),
    VerticalAlign(VerticalAlign),
    WhiteSpace(WhiteSpace),
    WhitespaceNowrap,
    Truncate,
    WordBreak(WordBreak),
    OverflowWrap(OverflowWrap),
    Hyphens(Hyphens),
    ContentValue(ContentValue),
    /// Resets a cold inline string slot before chunked writes (`<= 16 B`).
    TextStrReset(TextStrSlot),
    /// Appends up to 10 UTF-8 bytes into a cold inline string slot (`<= 16 B`).
    TextStrChunk { slot: TextStrSlot, len: u8, bytes: [u8; 10] },

    // Section 8: Effects (#106..#119)
    Shadow(ShadowPreset),
    ShadowColor(ShadowColor),
    ShadowAlpha(f32),
    ShadowCustom(CompactShadow),
    InsetShadow(InsetShadowPreset),
    InsetShadowColor(ShadowColor),
    InsetShadowAlpha(f32),
    InsetShadowCustom(CompactShadow),
    RingInset,
    RingColorKeyword(BorderColorKeyword),
    InsetRingWidth(f32),
    InsetRingColor(ShadowColor),
    TextShadow(TextShadowPreset),
    TextShadowColor(ShadowColor),
    TextShadowAlpha(f32),
    TextShadowCustom(CompactShadow),
    MixBlendMode(MixBlendMode),
    BgBlendMode(BgBlendMode),
    MaskClip(MaskClip),
    MaskComposite(MaskComposite),
    MaskMode(MaskMode),
    MaskOrigin(MaskOrigin),
    MaskPosPreset(BgPositionPreset),
    MaskPosX(BgCoord),
    MaskPosY(BgCoord),
    MaskRepeat(MaskRepeat),
    MaskSizePreset(BgSizePreset),
    MaskSizeX(BgSizeDim),
    MaskSizeY(BgSizeDim),
    MaskType(MaskType),
    MaskNone,
    MaskLinearAngle(f32),
    MaskRadial,
    MaskRadialShape(RadialShape),
    MaskRadialExtent(RadialExtent),
    MaskRadialAtX(BgCoord),
    MaskRadialAtY(BgCoord),
    MaskConicAngle(f32),
    /// Sets stop color on one or more mask layers (`mask` bits 0..7 = T,R,B,L,Linear,Radial,Conic).
    MaskStopColor { mask: u8, is_to: bool, color: IssColor },
    /// Sets stop position on one or more mask layers (`mask` bits 0..7 = T,R,B,L,Linear,Radial,Conic).
    MaskStopPos { mask: u8, is_to: bool, is_px: bool, val: f32 },

    // Section 9: Filters & Backdrop Filters (#120..#139)
    FilterNone,
    FilterBlur(f32),
    FilterBlurNone,
    FilterBrightness(f32),
    FilterContrast(f32),
    FilterDropShadow(DropShadowPreset),
    FilterDropShadowColor(ShadowColor),
    FilterDropShadowAlpha(f32),
    FilterDropShadowCustom(CompactShadow),
    FilterGrayscale(f32),
    FilterHueRotate(f32),
    FilterInvert(f32),
    FilterSaturate(f32),
    FilterSepia(f32),
    BackdropFilterNone,
    BackdropBlur(f32),
    BackdropBlurNone,
    BackdropBrightness(f32),
    BackdropContrast(f32),
    BackdropGrayscale(f32),
    BackdropHueRotate(f32),
    BackdropInvert(f32),
    BackdropOpacity(f32),
    BackdropSaturate(f32),
    BackdropSepia(f32),

    // Section 10: Tables (#140..#143)
    BorderCollapse(BorderCollapse),
    BorderSpacing(f32),
    BorderSpacingX(f32),
    BorderSpacingY(f32),
    TableLayout(TableLayout),
    CaptionSide(CaptionSide),

    // Section 12: Transforms & Zoom (#150..#160)
    BackfaceVisibility(BackfaceVisibility),
    Perspective(f32),
    PerspectiveNone,
    PerspectiveOriginPreset(BgPositionPreset),
    PerspectiveOriginX(BgCoord),
    PerspectiveOriginY(BgCoord),
    Rotate(f32),
    RotateNone,
    RotateX(f32),
    RotateY(f32),
    RotateZ(f32),
    Scale(f32),
    ScaleX(f32),
    ScaleY(f32),
    ScaleZ(f32),
    Scale3d,
    ScaleNone,
    Skew(f32),
    SkewX(f32),
    SkewY(f32),
    TransformNone,
    TransformGpu,
    TransformCpu,
    TransformOriginPreset(BgPositionPreset),
    TransformOriginX(BgCoord),
    TransformOriginY(BgCoord),
    TransformOriginZ(f32),
    TransformOriginClearZ,
    TransformStyle(TransformStyle),
    Translate(BgCoord),
    TranslateX(BgCoord),
    TranslateY(BgCoord),
    TranslateZ(f32),
    Translate3d,
    TranslateNone,
    Zoom(f32),
    ZoomNormal,

    // Section 11: Transitions & Animation (#144..#149)
    TransitionProperty(TransitionProperty),
    TransitionBehavior(TransitionBehavior),
    TransitionDuration(f32),
    TransitionDurationInitial,
    TransitionDelay(f32),
    TransitionTiming(TransitionTiming),
    TransitionBezierP1(f32, f32),
    TransitionBezierP2(f32, f32),
    TransitionSteps { count: u16, pos: StepPosition },
    Animation(AnimationPreset),

    // Section 14: SVG (#181..#183)
    SvgFill(SvgPaint),
    SvgStroke(SvgPaint),
    SvgStrokeWidth { val: f32, is_px: bool },

    // Section 15: Accessibility (#184 + sr-only / not-sr-only)
    ForcedColorAdjust(ForcedColorAdjust),
    SrOnly(bool),

    // Section 13: Interactivity (#161..#180)
    AccentColor(AccentColor),
    Appearance(Appearance),
    CaretColor(CaretColor),
    ColorScheme(ColorScheme),
    Cursor(Cursor),
    FieldSizing(FieldSizing),
    PointerEvents(PointerEvents),
    Resize(Resize),
    ScrollBehavior(ScrollBehavior),
    ScrollbarThumb(ScrollbarColorPart),
    ScrollbarTrack(ScrollbarColorPart),
    ScrollbarColorAuto,
    ScrollbarWidth(ScrollbarWidth),
    ScrollbarGutter(ScrollbarGutter),
    ScrollMargin { mask: u8, px: f32 },
    ScrollPadding { mask: u8, px: f32 },
    ScrollSnapAlign(ScrollSnapAlign),
    ScrollSnapStop(ScrollSnapStop),
    ScrollSnapType(ScrollSnapType),
    ScrollSnapStrictness(ScrollSnapStrictness),
    TouchAction(TouchAction),
    UserSelect(UserSelect),
    WillChange(WillChange),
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

/// Interactive state overrides extracted from `hover:*`, `active:*`, `focus:*`, `focus-visible:*`, `disabled:*` entries.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StateStyle {
    pub bg: Option<IssColor>,
    pub text_color: Option<IssColor>,
    pub border_color: Option<IssColor>,
    pub border_width: Option<f32>,
    pub border_radius: Option<[f32; 4]>,
    pub ring_width: Option<f32>,
    pub ring_color: Option<IssColor>,
    pub outline_width: Option<f32>,
    pub outline_color: Option<OutlineColor>,
    pub outline_style: Option<OutlineStyle>,
    pub outline_offset: Option<f32>,
    pub shadow: Option<ShadowPreset>,
    pub opacity: Option<f32>,
    pub cursor: Option<Cursor>,
    pub accent_color: Option<AccentColor>,
    pub caret_color: Option<CaretColor>,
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
        outline_width: None,
        outline_color: None,
        outline_style: None,
        outline_offset: None,
        shadow: None,
        opacity: None,
        cursor: None,
        accent_color: None,
        caret_color: None,
    };

    pub const fn is_empty(&self) -> bool {
        self.bg.is_none()
            && self.text_color.is_none()
            && self.border_color.is_none()
            && self.border_width.is_none()
            && self.border_radius.is_none()
            && self.ring_width.is_none()
            && self.ring_color.is_none()
            && self.outline_width.is_none()
            && self.outline_color.is_none()
            && self.outline_style.is_none()
            && self.outline_offset.is_none()
            && self.shadow.is_none()
            && self.opacity.is_none()
            && self.cursor.is_none()
            && self.accent_color.is_none()
            && self.caret_color.is_none()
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
            outline_width: overlay.outline_width.or(self.outline_width),
            outline_color: overlay.outline_color.or(self.outline_color),
            outline_style: overlay.outline_style.or(self.outline_style),
            outline_offset: overlay.outline_offset.or(self.outline_offset),
            shadow: overlay.shadow.or(self.shadow),
            opacity: overlay.opacity.or(self.opacity),
            cursor: overlay.cursor.or(self.cursor),
            accent_color: overlay.accent_color.or(self.accent_color),
            caret_color: overlay.caret_color.or(self.caret_color),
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
            StyleOp::OutlineWidth(w) => self.outline_width = Some(w),
            StyleOp::OutlineColor(c) => self.outline_color = Some(c),
            StyleOp::OutlineStyle(s) => self.outline_style = Some(s),
            StyleOp::OutlineOffset(o) => self.outline_offset = Some(o),
            StyleOp::Shadow(sh) => self.shadow = Some(sh),
            StyleOp::Opacity(op) => self.opacity = Some(op),
            StyleOp::Cursor(c) => self.cursor = Some(c),
            StyleOp::AccentColor(c) => self.accent_color = Some(c),
            StyleOp::CaretColor(c) => self.caret_color = Some(c),
            _ => {}
        }
    }
}

/// Pre-baked `.rodata` compiled style produced by `tw!("...")`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompiledStyle {
    pub hot: HotStyle,
    pub cold: StaticCold,
    pub typo: StaticTypo,
    pub variants: &'static [VariantEntry],
    pub features: FeatureFlags,
}

impl CompiledStyle {
    pub const EMPTY: Self = Self {
        hot: HotStyle::EMPTY,
        cold: StaticCold::None,
        typo: StaticTypo::None,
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
        self.0.cold.layout()
    }

    #[inline]
    pub const fn cold_grid(self) -> Option<&'static ColdGrid> {
        self.0.cold.grid()
    }

    #[inline]
    pub const fn cold_bg(self) -> Option<&'static ColdBackground> {
        self.0.cold.bg()
    }

    #[inline]
    pub const fn cold_border(self) -> Option<&'static ColdBorderOutline> {
        self.0.cold.border()
    }

    #[inline]
    pub const fn cold_effects(self) -> Option<&'static ColdEffects> {
        self.0.cold.effects()
    }

    #[inline]
    pub const fn cold_filters(self) -> Option<&'static ColdFilters> {
        self.0.cold.filters()
    }

    #[inline]
    pub const fn cold_transforms(self) -> Option<&'static ColdTransforms> {
        self.0.cold.transforms()
    }

    #[inline]
    pub const fn cold_motion(self) -> Option<&'static ColdMotionSvg> {
        self.0.cold.motion()
    }

    #[inline]
    pub const fn cold_interactivity(self) -> Option<&'static ColdInteractivity> {
        self.0.cold.interactivity()
    }

    #[inline]
    pub const fn typo(self) -> Option<&'static ColdTypography> {
        self.0.typo.typo()
    }

    #[inline]
    pub const fn text_strings(self) -> Option<&'static ColdTextStrings> {
        self.0.typo.strings()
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

    /// Converts into an owned [`IssStyle`] without allocating (cold, typo, and variants stay static pointers).
    #[inline]
    pub const fn to_style(self) -> IssStyle {
        IssStyle {
            hot: self.0.hot,
            cold: match self.0.cold {
                StaticCold::None => ColdStorage::None,
                StaticCold::Layout(c) => ColdStorage::Static(c),
                StaticCold::Grid(g) => ColdStorage::StaticGrid(g),
                StaticCold::Bg(b) => ColdStorage::StaticBg(b),
                StaticCold::Border(bo) => ColdStorage::StaticBorder(bo),
                StaticCold::Effects(e) => ColdStorage::StaticEffects(e),
                StaticCold::Filters(fi) => ColdStorage::StaticFilters(fi),
                StaticCold::Transforms(tr) => ColdStorage::StaticTransforms(tr),
                StaticCold::Motion(m) => ColdStorage::StaticMotion(m),
                StaticCold::Interactivity(ia) => ColdStorage::StaticInteractivity(ia),
                StaticCold::Full(f) => ColdStorage::StaticFull(f),
            },
            typo: match self.0.typo {
                StaticTypo::None => ColdTypoStorage::None,
                StaticTypo::Basic(t) => ColdTypoStorage::Static(t),
                StaticTypo::WithStrings(w) => ColdTypoStorage::StaticWithStrings(w),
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

    /// Resolves responsive breakpoints, `dark:` mode, and active interactive states (`hover`, `focus`, `focus-visible`, `active`, `disabled`).
    #[inline]
    pub fn resolve_with_states(
        self,
        viewport_width: f32,
        is_dark: bool,
        active_states: VariantKey,
    ) -> StyleRef<'static> {
        StyleRef::Static(self.0).resolve_with_states(viewport_width, is_dark, active_states)
    }

    /// Resolves responsive breakpoints only (`base -> sm -> md -> lg -> xl -> 2xl`).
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

/// Compact runtime-mutable style (`<= 192 bytes`, Stylo-style hot/cold/typo split + sparse variants).
#[derive(Debug, Clone)]
pub struct IssStyle {
    pub hot: HotStyle,
    pub cold: ColdStorage,
    pub typo: ColdTypoStorage,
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
        if sa.hot != sb.hot || sa.cold != sb.cold || sa.typo != sb.typo {
            return false;
        }
    }
    true
}

impl PartialEq for IssStyle {
    fn eq(&self, other: &Self) -> bool {
        self.hot == other.hot
            && self.cold == other.cold
            && self.typo == other.typo
            && variants_semantically_equal(self.variants.as_slice(), other.variants.as_slice())
    }
}

impl PartialEq for TwStyle {
    fn eq(&self, other: &Self) -> bool {
        if core::ptr::eq(self.0, other.0) {
            return true;
        }
        self.0.hot == other.0.hot
            && self.0.cold.layout().unwrap_or(&ColdLayout::EMPTY)
                == other.0.cold.layout().unwrap_or(&ColdLayout::EMPTY)
            && self.0.cold.grid().unwrap_or(&ColdGrid::EMPTY)
                == other.0.cold.grid().unwrap_or(&ColdGrid::EMPTY)
            && self.0.cold.bg().unwrap_or(&ColdBackground::EMPTY)
                == other.0.cold.bg().unwrap_or(&ColdBackground::EMPTY)
            && self.0.cold.border().unwrap_or(&ColdBorderOutline::EMPTY)
                == other.0.cold.border().unwrap_or(&ColdBorderOutline::EMPTY)
            && self.0.cold.effects().unwrap_or(&ColdEffects::EMPTY)
                == other.0.cold.effects().unwrap_or(&ColdEffects::EMPTY)
            && self.0.cold.filters().unwrap_or(&ColdFilters::EMPTY)
                == other.0.cold.filters().unwrap_or(&ColdFilters::EMPTY)
            && self.0.cold.transforms().unwrap_or(&ColdTransforms::EMPTY)
                == other.0.cold.transforms().unwrap_or(&ColdTransforms::EMPTY)
            && self.0.cold.motion().unwrap_or(&ColdMotionSvg::EMPTY)
                == other.0.cold.motion().unwrap_or(&ColdMotionSvg::EMPTY)
            && self.0.cold.interactivity().unwrap_or(&ColdInteractivity::EMPTY)
                == other.0.cold.interactivity().unwrap_or(&ColdInteractivity::EMPTY)
            && self.0.typo.typo().unwrap_or(&ColdTypography::EMPTY)
                == other.0.typo.typo().unwrap_or(&ColdTypography::EMPTY)
            && self.0.typo.strings().unwrap_or(&ColdTextStrings::EMPTY)
                == other.0.typo.strings().unwrap_or(&ColdTextStrings::EMPTY)
            && variants_semantically_equal(self.0.variants, other.0.variants)
    }
}

impl PartialEq<IssStyle> for TwStyle {
    fn eq(&self, other: &IssStyle) -> bool {
        self.0.hot == other.hot
            && self.0.cold.layout().unwrap_or(&ColdLayout::EMPTY)
                == other.cold.as_ref().unwrap_or(&ColdLayout::EMPTY)
            && self.0.cold.grid().unwrap_or(&ColdGrid::EMPTY)
                == other.cold.grid_ref().unwrap_or(&ColdGrid::EMPTY)
            && self.0.cold.bg().unwrap_or(&ColdBackground::EMPTY)
                == other.cold.bg_ref().unwrap_or(&ColdBackground::EMPTY)
            && self.0.cold.border().unwrap_or(&ColdBorderOutline::EMPTY)
                == other.cold.border_ref().unwrap_or(&ColdBorderOutline::EMPTY)
            && self.0.cold.effects().unwrap_or(&ColdEffects::EMPTY)
                == other.cold.effects_ref().unwrap_or(&ColdEffects::EMPTY)
            && self.0.cold.filters().unwrap_or(&ColdFilters::EMPTY)
                == other.cold.filters_ref().unwrap_or(&ColdFilters::EMPTY)
            && self.0.cold.transforms().unwrap_or(&ColdTransforms::EMPTY)
                == other.cold.transforms_ref().unwrap_or(&ColdTransforms::EMPTY)
            && self.0.cold.motion().unwrap_or(&ColdMotionSvg::EMPTY)
                == other.cold.motion_ref().unwrap_or(&ColdMotionSvg::EMPTY)
            && self.0.cold.interactivity().unwrap_or(&ColdInteractivity::EMPTY)
                == other.cold.interactivity_ref().unwrap_or(&ColdInteractivity::EMPTY)
            && self.0.typo.typo().unwrap_or(&ColdTypography::EMPTY)
                == other.typo.as_ref().unwrap_or(&ColdTypography::EMPTY)
            && self.0.typo.strings().unwrap_or(&ColdTextStrings::EMPTY)
                == other.typo.strings_ref().unwrap_or(&ColdTextStrings::EMPTY)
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
            && self.cold_grid().unwrap_or(&ColdGrid::EMPTY)
                == other.cold.grid_ref().unwrap_or(&ColdGrid::EMPTY)
            && self.cold_bg().unwrap_or(&ColdBackground::EMPTY)
                == other.cold.bg_ref().unwrap_or(&ColdBackground::EMPTY)
            && self.cold_border().unwrap_or(&ColdBorderOutline::EMPTY)
                == other.cold.border_ref().unwrap_or(&ColdBorderOutline::EMPTY)
            && self.cold_effects().unwrap_or(&ColdEffects::EMPTY)
                == other.cold.effects_ref().unwrap_or(&ColdEffects::EMPTY)
            && self.cold_filters().unwrap_or(&ColdFilters::EMPTY)
                == other.cold.filters_ref().unwrap_or(&ColdFilters::EMPTY)
            && self.cold_transforms().unwrap_or(&ColdTransforms::EMPTY)
                == other.cold.transforms_ref().unwrap_or(&ColdTransforms::EMPTY)
            && self.cold_motion().unwrap_or(&ColdMotionSvg::EMPTY)
                == other.cold.motion_ref().unwrap_or(&ColdMotionSvg::EMPTY)
            && self.cold_interactivity().unwrap_or(&ColdInteractivity::EMPTY)
                == other.cold.interactivity_ref().unwrap_or(&ColdInteractivity::EMPTY)
            && self.typo().unwrap_or(&ColdTypography::EMPTY)
                == other.typo.as_ref().unwrap_or(&ColdTypography::EMPTY)
            && self.text_strings().unwrap_or(&ColdTextStrings::EMPTY)
                == other.typo.strings_ref().unwrap_or(&ColdTextStrings::EMPTY)
            && variants_semantically_equal(self.variants(), other.variants.as_slice())
    }
}

impl<'a> PartialEq<TwStyle> for StyleRef<'a> {
    fn eq(&self, other: &TwStyle) -> bool {
        self.hot() == &other.0.hot
            && self.cold().unwrap_or(&ColdLayout::EMPTY)
                == other.0.cold.layout().unwrap_or(&ColdLayout::EMPTY)
            && self.cold_grid().unwrap_or(&ColdGrid::EMPTY)
                == other.0.cold.grid().unwrap_or(&ColdGrid::EMPTY)
            && self.cold_bg().unwrap_or(&ColdBackground::EMPTY)
                == other.0.cold.bg().unwrap_or(&ColdBackground::EMPTY)
            && self.cold_border().unwrap_or(&ColdBorderOutline::EMPTY)
                == other.0.cold.border().unwrap_or(&ColdBorderOutline::EMPTY)
            && self.cold_effects().unwrap_or(&ColdEffects::EMPTY)
                == other.0.cold.effects().unwrap_or(&ColdEffects::EMPTY)
            && self.cold_filters().unwrap_or(&ColdFilters::EMPTY)
                == other.0.cold.filters().unwrap_or(&ColdFilters::EMPTY)
            && self.cold_transforms().unwrap_or(&ColdTransforms::EMPTY)
                == other.0.cold.transforms().unwrap_or(&ColdTransforms::EMPTY)
            && self.cold_motion().unwrap_or(&ColdMotionSvg::EMPTY)
                == other.0.cold.motion().unwrap_or(&ColdMotionSvg::EMPTY)
            && self.cold_interactivity().unwrap_or(&ColdInteractivity::EMPTY)
                == other.0.cold.interactivity().unwrap_or(&ColdInteractivity::EMPTY)
            && self.typo().unwrap_or(&ColdTypography::EMPTY)
                == other.0.typo.typo().unwrap_or(&ColdTypography::EMPTY)
            && self.text_strings().unwrap_or(&ColdTextStrings::EMPTY)
                == other.0.typo.strings().unwrap_or(&ColdTextStrings::EMPTY)
            && variants_semantically_equal(self.variants(), other.0.variants)
    }
}

impl<'a, 'b> PartialEq<StyleRef<'b>> for StyleRef<'a> {
    fn eq(&self, other: &StyleRef<'b>) -> bool {
        self.hot() == other.hot()
            && self.cold().unwrap_or(&ColdLayout::EMPTY) == other.cold().unwrap_or(&ColdLayout::EMPTY)
            && self.cold_grid().unwrap_or(&ColdGrid::EMPTY)
                == other.cold_grid().unwrap_or(&ColdGrid::EMPTY)
            && self.cold_bg().unwrap_or(&ColdBackground::EMPTY)
                == other.cold_bg().unwrap_or(&ColdBackground::EMPTY)
            && self.cold_border().unwrap_or(&ColdBorderOutline::EMPTY)
                == other.cold_border().unwrap_or(&ColdBorderOutline::EMPTY)
            && self.cold_effects().unwrap_or(&ColdEffects::EMPTY)
                == other.cold_effects().unwrap_or(&ColdEffects::EMPTY)
            && self.cold_filters().unwrap_or(&ColdFilters::EMPTY)
                == other.cold_filters().unwrap_or(&ColdFilters::EMPTY)
            && self.cold_transforms().unwrap_or(&ColdTransforms::EMPTY)
                == other.cold_transforms().unwrap_or(&ColdTransforms::EMPTY)
            && self.cold_motion().unwrap_or(&ColdMotionSvg::EMPTY)
                == other.cold_motion().unwrap_or(&ColdMotionSvg::EMPTY)
            && self.cold_interactivity().unwrap_or(&ColdInteractivity::EMPTY)
                == other.cold_interactivity().unwrap_or(&ColdInteractivity::EMPTY)
            && self.typo().unwrap_or(&ColdTypography::EMPTY)
                == other.typo().unwrap_or(&ColdTypography::EMPTY)
            && self.text_strings().unwrap_or(&ColdTextStrings::EMPTY)
                == other.text_strings().unwrap_or(&ColdTextStrings::EMPTY)
            && variants_semantically_equal(self.variants(), other.variants())
    }
}

fn has_context_variants(
    variants: &[VariantEntry],
    check_bp: bool,
    check_dark: bool,
    check_states: bool,
) -> bool {
    let mut mask: u16 = 0;
    if check_bp {
        mask |= VariantKey::BREAKPOINT_MASK;
    }
    if check_dark {
        mask |= VariantKey::DARK.0;
    }
    if check_states {
        mask |= VariantKey::STATE_MASK;
    }
    for e in variants {
        if (e.key.0 & mask) != 0 {
            return true;
        }
    }
    false
}

fn resolve_into_owned_storage(
    hot: HotStyle,
    cold: ColdStorage,
    typo: ColdTypoStorage,
    variants: &[VariantEntry],
    viewport_width: Option<f32>,
    is_dark: Option<bool>,
    active_states: Option<VariantKey>,
) -> IssStyle {
    let mut out = IssStyle {
        hot,
        cold,
        typo,
        variants: VariantStorage::None,
    };

    let mut rank_mask: u64 = 0;
    let mut has_remaining = false;
    let mut any_state_entries = false;
    let resolve_states = active_states.is_some();
    let states = active_states.unwrap_or(VariantKey::BASE);

    for entry in variants {
        let entry_has_states = entry.key.has_states();
        if entry_has_states {
            any_state_entries = true;
        }
        let bp_ok = match viewport_width {
            Some(w) => entry.key.matches_width(w),
            None => !entry.key.has_breakpoints(),
        };
        let dark_ok = match is_dark {
            Some(dark) => !entry.key.has_dark() || dark,
            None => !entry.key.has_dark(),
        };
        let state_ok = if resolve_states {
            entry.key.matches_states(states)
        } else {
            !entry_has_states
        };
        if bp_ok && dark_ok && state_ok {
            let ctx = entry.key.cascade_rank();
            // Ranks 0..=47:
            //   0..=11: non-important non-state (base..2xl, then dark+base..2xl)
            //  12..=23: non-important interactive state
            //  24..=35: !important non-state
            //  36..=47: !important interactive state
            let rank = if entry.key.has_important() {
                let base = ctx - 12;
                if entry_has_states { 36 + base } else { 24 + base }
            } else if entry_has_states {
                12 + ctx
            } else {
                ctx
            };
            rank_mask |= 1u64 << rank;
        }
        if entry_has_states || viewport_width.is_none() || is_dark.is_none() {
            has_remaining = true;
        }
    }

    // Replay ONLY active ranks in canonical Tailwind cascade order, calling `apply_op_raw`
    // so `recompute_features()` runs ONCE at the end instead of per-op.
    let mut pending = rank_mask;
    while pending != 0 {
        let rank = pending.trailing_zeros() as u8;
        pending &= pending - 1;
        for entry in variants {
            let entry_has_states = entry.key.has_states();
            if !resolve_states && entry_has_states {
                continue;
            }
            let ctx = entry.key.cascade_rank();
            let entry_rank = if entry.key.has_important() {
                let base = ctx - 12;
                if entry_has_states { 36 + base } else { 24 + base }
            } else if entry_has_states {
                12 + ctx
            } else {
                ctx
            };
            if entry_rank != rank {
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
            let state_ok = if resolve_states {
                entry.key.matches_states(states)
            } else {
                !entry_has_states
            };
            if bp_ok && dark_ok && state_ok {
                out.apply_op_raw(entry.op);
            }
        }
    }

    // Preserve remaining unresolved variants (interactive states and unresolved context layers).
    if has_remaining {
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
            if resolve_states {
                if !entry.key.matches_states(states) {
                    continue;
                }
                remaining_key = VariantKey(remaining_key.0 & !VariantKey::STATE_MASK);
            }
            // Strip standalone IMPORTANT once no unresolved state/context layers remain.
            if remaining_key == VariantKey::IMPORTANT && (resolve_states || !any_state_entries) {
                remaining_key = VariantKey::BASE;
            }
            if remaining_key != VariantKey::BASE {
                out.variants.push(VariantEntry {
                    key: remaining_key,
                    op: entry.op,
                });
            }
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
            Self::Static(c) => c.cold.layout(),
            Self::Borrowed(s) => s.cold.as_ref(),
            Self::Owned(s) => s.cold.as_ref(),
        }
    }

    #[inline]
    pub fn cold_grid(&self) -> Option<&ColdGrid> {
        match self {
            Self::Static(c) => c.cold.grid(),
            Self::Borrowed(s) => s.cold.grid_ref(),
            Self::Owned(s) => s.cold.grid_ref(),
        }
    }

    #[inline]
    pub fn cold_bg(&self) -> Option<&ColdBackground> {
        match self {
            Self::Static(c) => c.cold.bg(),
            Self::Borrowed(s) => s.cold.bg_ref(),
            Self::Owned(s) => s.cold.bg_ref(),
        }
    }

    #[inline]
    pub fn cold_border(&self) -> Option<&ColdBorderOutline> {
        match self {
            Self::Static(c) => c.cold.border(),
            Self::Borrowed(s) => s.cold.border_ref(),
            Self::Owned(s) => s.cold.border_ref(),
        }
    }

    #[inline]
    pub fn cold_effects(&self) -> Option<&ColdEffects> {
        match self {
            Self::Static(c) => c.cold.effects(),
            Self::Borrowed(s) => s.cold.effects_ref(),
            Self::Owned(s) => s.cold.effects_ref(),
        }
    }

    #[inline]
    pub fn cold_filters(&self) -> Option<&ColdFilters> {
        match self {
            Self::Static(c) => c.cold.filters(),
            Self::Borrowed(s) => s.cold.filters_ref(),
            Self::Owned(s) => s.cold.filters_ref(),
        }
    }

    #[inline]
    pub fn cold_transforms(&self) -> Option<&ColdTransforms> {
        match self {
            Self::Static(c) => c.cold.transforms(),
            Self::Borrowed(s) => s.cold.transforms_ref(),
            Self::Owned(s) => s.cold.transforms_ref(),
        }
    }

    #[inline]
    pub fn cold_motion(&self) -> Option<&ColdMotionSvg> {
        match self {
            Self::Static(c) => c.cold.motion(),
            Self::Borrowed(s) => s.cold.motion_ref(),
            Self::Owned(s) => s.cold.motion_ref(),
        }
    }

    #[inline]
    pub fn cold_interactivity(&self) -> Option<&ColdInteractivity> {
        match self {
            Self::Static(c) => c.cold.interactivity(),
            Self::Borrowed(s) => s.cold.interactivity_ref(),
            Self::Owned(s) => s.cold.interactivity_ref(),
        }
    }

    #[inline]
    pub fn typo(&self) -> Option<&ColdTypography> {
        match self {
            Self::Static(c) => c.typo.typo(),
            Self::Borrowed(s) => s.typo.as_ref(),
            Self::Owned(s) => s.typo.as_ref(),
        }
    }

    #[inline]
    pub fn text_strings(&self) -> Option<&ColdTextStrings> {
        match self {
            Self::Static(c) => c.typo.strings(),
            Self::Borrowed(s) => s.typo.strings_ref(),
            Self::Owned(s) => s.typo.strings_ref(),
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

    fn resolve_internal(
        self,
        viewport_width: Option<f32>,
        is_dark: Option<bool>,
        active_states: Option<VariantKey>,
    ) -> StyleRef<'a> {
        let variants = self.variants();
        if variants.is_empty()
            || !has_context_variants(
                variants,
                viewport_width.is_some(),
                is_dark.is_some(),
                active_states.is_some(),
            )
        {
            return self;
        }
        let owned = match self {
            Self::Static(c) => {
                let s = TwStyle(c).to_style();
                resolve_into_owned_storage(
                    s.hot,
                    s.cold,
                    s.typo,
                    c.variants,
                    viewport_width,
                    is_dark,
                    active_states,
                )
            }
            Self::Borrowed(s) => resolve_into_owned_storage(
                s.hot,
                s.cold.clone(),
                s.typo.clone(),
                s.variants.as_slice(),
                viewport_width,
                is_dark,
                active_states,
            ),
            Self::Owned(s) => resolve_into_owned_storage(
                s.hot,
                s.cold,
                s.typo,
                s.variants.as_slice(),
                viewport_width,
                is_dark,
                active_states,
            ),
        };
        StyleRef::Owned(owned)
    }

    /// Zero-copy fast path: returns `self` unchanged in **0 ns** when no responsive/dark variants exist.
    #[inline]
    pub fn resolve(self, viewport_width: f32, is_dark: bool) -> StyleRef<'a> {
        self.resolve_internal(Some(viewport_width), Some(is_dark), None)
    }

    /// Resolves responsive breakpoints, `dark:` mode, and active interactive states
    /// (`hover`, `focus`, `focus-visible`, `active`, `disabled`) across all 15 Tailwind sections.
    #[inline]
    pub fn resolve_with_states(
        self,
        viewport_width: f32,
        is_dark: bool,
        active_states: VariantKey,
    ) -> StyleRef<'a> {
        self.resolve_internal(Some(viewport_width), Some(is_dark), Some(active_states))
    }

    /// Resolves responsive breakpoints (`sm:`..`2xl:`) in **0 ns** when no breakpoint variants exist.
    #[inline]
    pub fn resolve_for_width(self, viewport_width: f32) -> StyleRef<'a> {
        self.resolve_internal(Some(viewport_width), None, None)
    }

    /// Resolves `dark:` overrides in **0 ns** when no dark variants exist.
    #[inline]
    pub fn resolve_dark(self, is_dark: bool) -> StyleRef<'a> {
        self.resolve_internal(None, Some(is_dark), None)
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
    pub fn margin_auto_mask(&self) -> u8 { self.hot().flags.margin_auto_mask() }
    #[inline]
    pub fn margin_x_auto(&self) -> bool { self.hot().flags.margin_x_auto() }
    #[inline]
    pub fn margin_y_auto(&self) -> bool { (self.hot().flags.margin_auto_mask() & 0b0101) == 0b0101 }
    #[inline]
    pub fn space_x(&self) -> Option<f32> { self.cold().and_then(|c| c.space_x.get()) }
    #[inline]
    pub fn space_y(&self) -> Option<f32> { self.cold().and_then(|c| c.space_y.get()) }
    #[inline]
    pub fn space_x_reverse(&self) -> bool { self.cold().is_some_and(ColdLayout::space_x_reverse) }
    #[inline]
    pub fn space_y_reverse(&self) -> bool { self.cold().is_some_and(ColdLayout::space_y_reverse) }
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
    pub fn inline_size(&self) -> Option<IssLength> { self.cold().and_then(|c| c.inline_size) }
    #[inline]
    pub fn min_inline_size(&self) -> Option<IssLength> { self.cold().and_then(|c| c.min_inline_size) }
    #[inline]
    pub fn max_inline_size(&self) -> Option<IssLength> { self.cold().and_then(|c| c.max_inline_size) }
    #[inline]
    pub fn block_size(&self) -> Option<IssLength> { self.cold().and_then(|c| c.block_size) }
    #[inline]
    pub fn min_block_size(&self) -> Option<IssLength> { self.cold().and_then(|c| c.min_block_size) }
    #[inline]
    pub fn max_block_size(&self) -> Option<IssLength> { self.cold().and_then(|c| c.max_block_size) }
    /// Effective horizontal size (logical `inline-size` falls back to physical `width`).
    #[inline]
    pub fn effective_width(&self) -> Option<IssLength> { self.inline_size().or_else(|| self.width()) }
    /// Effective minimum horizontal size (`min-inline-size` falls back to `min-width`).
    #[inline]
    pub fn effective_min_width(&self) -> Option<IssLength> { self.min_inline_size().or_else(|| self.min_width()) }
    /// Effective maximum horizontal size (`max-inline-size` falls back to `max-width`).
    #[inline]
    pub fn effective_max_width(&self) -> Option<IssLength> { self.max_inline_size().or_else(|| self.max_width()) }
    /// Effective vertical size (logical `block-size` falls back to physical `height`).
    #[inline]
    pub fn effective_height(&self) -> Option<IssLength> { self.block_size().or_else(|| self.height()) }
    /// Effective minimum vertical size (`min-block-size` falls back to `min-height`).
    #[inline]
    pub fn effective_min_height(&self) -> Option<IssLength> { self.min_block_size().or_else(|| self.min_height()) }
    /// Effective maximum vertical size (`max-block-size` falls back to `max-height`).
    #[inline]
    pub fn effective_max_height(&self) -> Option<IssLength> { self.max_block_size().or_else(|| self.max_height()) }
    #[inline]
    pub fn aspect_ratio(&self) -> Option<AspectRatio> { self.cold().and_then(|c| c.aspect_ratio) }
    #[inline]
    pub fn columns(&self) -> Option<Columns> { self.cold().and_then(|c| c.columns) }
    #[inline]
    pub fn break_before(&self) -> Option<BreakEdge> { self.cold().and_then(ColdLayout::break_before) }
    #[inline]
    pub fn break_after(&self) -> Option<BreakEdge> { self.cold().and_then(ColdLayout::break_after) }
    #[inline]
    pub fn break_inside(&self) -> Option<BreakInside> { self.cold().and_then(ColdLayout::break_inside) }
    #[inline]
    pub fn box_decoration_break(&self) -> Option<BoxDecorationBreak> { self.cold().and_then(ColdLayout::box_decoration_break) }
    #[inline]
    pub fn box_sizing(&self) -> Option<BoxSizing> { self.cold().and_then(ColdLayout::box_sizing) }
    #[inline]
    pub fn display(&self) -> Option<Display> { self.hot().flags.display() }
    #[inline]
    pub fn visibility(&self) -> Option<Visibility> { self.cold().and_then(ColdLayout::visibility) }
    #[inline]
    pub fn float(&self) -> Option<Float> { self.cold().and_then(ColdLayout::float) }
    #[inline]
    pub fn clear(&self) -> Option<Clear> { self.cold().and_then(ColdLayout::clear) }
    #[inline]
    pub fn isolation(&self) -> Option<Isolation> { self.cold().and_then(ColdLayout::isolation) }
    #[inline]
    pub fn object_fit(&self) -> Option<ObjectFit> { self.cold().and_then(ColdLayout::object_fit) }
    #[inline]
    pub fn object_position(&self) -> Option<ObjectPosition> { self.cold().and_then(ColdLayout::object_position) }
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
    pub fn order(&self) -> Option<i32> { self.cold().and_then(ColdLayout::order) }
    #[inline]
    pub fn display_grid(&self) -> bool { self.hot().flags.display_grid() }
    #[inline]
    pub fn grid_template_columns(&self) -> Option<GridTemplate> { self.cold_grid().and_then(|g| g.grid_template_columns) }
    #[inline]
    pub fn grid_template_rows(&self) -> Option<GridTemplate> { self.cold_grid().and_then(|g| g.grid_template_rows) }
    #[inline]
    pub fn grid_col_start(&self) -> Option<GridLine> { self.cold_grid().and_then(|g| g.grid_col_start) }
    #[inline]
    pub fn grid_col_end(&self) -> Option<GridLine> { self.cold_grid().and_then(|g| g.grid_col_end) }
    #[inline]
    pub fn grid_row_start(&self) -> Option<GridLine> { self.cold_grid().and_then(|g| g.grid_row_start) }
    #[inline]
    pub fn grid_row_end(&self) -> Option<GridLine> { self.cold_grid().and_then(|g| g.grid_row_end) }
    #[inline]
    pub fn grid_auto_flow(&self) -> Option<GridAutoFlow> { self.cold_grid().and_then(|g| g.grid_auto_flow) }
    #[inline]
    pub fn grid_auto_columns(&self) -> Option<GridTrack> { self.cold_grid().and_then(ColdGrid::grid_auto_columns) }
    #[inline]
    pub fn grid_auto_rows(&self) -> Option<GridTrack> { self.cold_grid().and_then(ColdGrid::grid_auto_rows) }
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
    pub fn overscroll_x(&self) -> Option<OverscrollBehavior> { self.cold().and_then(ColdLayout::overscroll_x) }
    #[inline]
    pub fn overscroll_y(&self) -> Option<OverscrollBehavior> { self.cold().and_then(ColdLayout::overscroll_y) }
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
    pub fn bg_color_keyword(&self) -> Option<BgColorKeyword> { self.cold_bg().and_then(|b| b.color_keyword) }
    #[inline]
    pub fn bg_attachment(&self) -> Option<BgAttachment> { self.cold_bg().and_then(|b| b.attachment) }
    #[inline]
    pub fn bg_clip(&self) -> Option<BgClip> { self.cold_bg().and_then(|b| b.clip) }
    #[inline]
    pub fn bg_origin(&self) -> Option<BgOrigin> { self.cold_bg().and_then(|b| b.origin) }
    #[inline]
    pub fn bg_position(&self) -> Option<(BgCoord, BgCoord)> {
        let b = self.cold_bg()?;
        let px = b.position_x();
        let py = b.position_y();
        if px.is_none() && py.is_none() {
            return None;
        }
        Some((
            px.unwrap_or(BgCoord::Percent(50.0)),
            py.unwrap_or(BgCoord::Percent(50.0)),
        ))
    }
    #[inline]
    pub fn bg_repeat(&self) -> Option<BgRepeat> { self.cold_bg().and_then(|b| b.repeat) }
    #[inline]
    pub fn bg_size(&self) -> Option<BgSize> { self.cold_bg().and_then(|b| b.size()) }
    #[inline]
    pub fn bg_image_kind(&self) -> Option<BgImageKind> { self.cold_bg().and_then(|b| b.image_kind) }
    #[inline]
    pub fn bg_arbitrary_image(&self) -> Option<&str> {
        self.text_strings().and_then(|s| s.get(TextStrSlot::BgImageCustom))
    }
    #[inline]
    pub fn opacity(&self) -> Option<f32> { self.hot().opacity.get() }
    #[inline]
    pub fn border_color(&self) -> Option<IssColor> { self.hot().border_color_opt() }
    #[inline]
    pub fn border_side_colors(&self) -> [Option<IssColor>; 4] {
        self.cold_border().map_or([None; 4], ColdBorderOutline::side_colors)
    }
    #[inline]
    pub fn border_side_color_keywords(&self) -> [Option<BorderColorKeyword>; 4] {
        self.cold_border().map_or([None; 4], ColdBorderOutline::side_color_keywords)
    }
    #[inline]
    pub fn border_color_keyword(&self) -> Option<BorderColorKeyword> {
        self.cold_border().and_then(|b| b.border_color_keyword)
    }
    #[inline]
    pub fn border_style(&self) -> Option<BorderStyle> {
        self.cold_border().and_then(|b| b.border_style)
    }
    #[inline]
    pub fn border_radius(&self) -> Option<[f32; 4]> { self.hot().border_radius_opt() }
    #[inline]
    pub fn ring_width(&self) -> Option<f32> { self.cold().and_then(|c| c.ring_width.get()) }
    #[inline]
    pub fn ring_color(&self) -> Option<IssColor> { self.cold().and_then(ColdLayout::ring_color) }
    #[inline]
    pub fn divide_x(&self) -> Option<f32> { self.cold().and_then(|c| c.divide_x.get()) }
    #[inline]
    pub fn divide_y(&self) -> Option<f32> { self.cold().and_then(|c| c.divide_y.get()) }
    #[inline]
    pub fn divide_color(&self) -> Option<IssColor> { self.cold().and_then(ColdLayout::divide_color) }
    #[inline]
    pub fn divide_color_keyword(&self) -> Option<BorderColorKeyword> {
        self.cold_border().and_then(|b| b.divide_color_keyword)
    }
    #[inline]
    pub fn divide_style(&self) -> Option<BorderStyle> {
        self.cold_border().and_then(|b| b.divide_style)
    }
    #[inline]
    pub fn divide_x_reverse(&self) -> bool {
        self.cold_border().is_some_and(|b| b.divide_x_reverse)
    }
    #[inline]
    pub fn divide_y_reverse(&self) -> bool {
        self.cold_border().is_some_and(|b| b.divide_y_reverse)
    }
    #[inline]
    pub fn outline_width(&self) -> Option<f32> {
        self.cold_border().and_then(|b| b.outline_width.get())
    }
    #[inline]
    pub fn outline_color(&self) -> Option<OutlineColor> {
        self.cold_border().and_then(|b| b.outline_color)
    }
    #[inline]
    pub fn outline_style(&self) -> Option<OutlineStyle> {
        self.cold_border().and_then(|b| b.outline_style)
    }
    #[inline]
    pub fn outline_offset(&self) -> Option<f32> {
        self.cold_border().and_then(|b| b.outline_offset.get())
    }
    #[inline]
    pub fn font_size(&self) -> Option<f32> { self.hot().font_size.get() }
    #[inline]
    pub fn line_height(&self) -> Option<LineHeight> { self.hot().line_height_opt() }
    #[inline]
    pub fn resolved_line_height(&self) -> Option<LineHeight> { self.hot().resolved_line_height() }
    #[inline]
    pub fn font_weight(&self) -> Option<FontWeight> {
        if self.hot().flags.font_weight_code() == 10 {
            self.typo().and_then(|t| t.font_weight_custom).map(FontWeight::Custom)
        } else {
            self.hot().flags.font_weight()
        }
    }
    #[inline]
    pub fn font_family(&self) -> Option<FontFamily> { self.hot().flags.font_family() }
    #[inline]
    pub fn font_family_custom(&self) -> Option<&str> {
        self.text_strings().and_then(|s| s.get(TextStrSlot::FontFamilyCustom))
    }
    #[inline]
    pub fn font_style(&self) -> Option<FontStyle> { self.hot().flags.font_style() }
    #[inline]
    pub fn font_smoothing(&self) -> Option<FontSmoothing> { self.typo().and_then(|t| t.font_smoothing) }
    #[inline]
    pub fn font_stretch(&self) -> Option<FontStretch> { self.typo().and_then(|t| t.font_stretch) }
    #[inline]
    pub fn font_variant_numeric(&self) -> FontVariantNumeric {
        self.typo().map_or(FontVariantNumeric::EMPTY, |t| t.font_variant_numeric)
    }
    #[inline]
    pub fn font_feature_settings(&self) -> Option<&str> {
        self.text_strings().and_then(|s| s.get(TextStrSlot::FontFeatureSettings))
    }
    #[inline]
    pub fn letter_spacing(&self) -> Option<LetterSpacing> { self.typo().and_then(|t| t.letter_spacing) }
    #[inline]
    pub fn line_clamp(&self) -> Option<LineClamp> { self.typo().and_then(|t| t.line_clamp) }
    #[inline]
    pub fn list_style_type(&self) -> Option<ListStyleType> { self.typo().and_then(|t| t.list_style_type) }
    #[inline]
    pub fn list_style_type_custom(&self) -> Option<&str> {
        self.text_strings().and_then(|s| s.get(TextStrSlot::ListStyleTypeCustom))
    }
    #[inline]
    pub fn list_style_position(&self) -> Option<ListStylePosition> { self.typo().and_then(|t| t.list_style_position) }
    #[inline]
    pub fn list_style_image(&self) -> Option<ListStyleImage> { self.typo().and_then(|t| t.list_style_image) }
    #[inline]
    pub fn list_style_image_custom(&self) -> Option<&str> {
        self.text_strings().and_then(|s| s.get(TextStrSlot::ListStyleImage))
    }
    #[inline]
    pub fn text_color(&self) -> Option<IssColor> { self.hot().text_color_opt() }
    #[inline]
    pub fn text_color_keyword(&self) -> Option<TextColorKeyword> { self.typo().and_then(|t| t.text_color_keyword) }
    #[inline]
    pub fn text_align(&self) -> Option<TextAlign> { self.hot().flags.text_align() }
    #[inline]
    pub fn decoration_line(&self) -> TextDecorationLine {
        self.typo().map_or(TextDecorationLine::EMPTY, |t| t.decoration_line)
    }
    #[inline]
    pub fn decoration_color(&self) -> Option<DecorationColor> { self.typo().and_then(|t| t.decoration_color) }
    #[inline]
    pub fn decoration_style(&self) -> Option<TextDecorationStyle> { self.typo().and_then(|t| t.decoration_style) }
    #[inline]
    pub fn decoration_thickness(&self) -> Option<TextDecorationThickness> { self.typo().and_then(|t| t.decoration_thickness) }
    #[inline]
    pub fn underline_offset(&self) -> Option<TextUnderlineOffset> { self.typo().and_then(|t| t.underline_offset) }
    #[inline]
    pub fn text_transform(&self) -> Option<TextTransform> { self.typo().and_then(|t| t.text_transform) }
    #[inline]
    pub fn text_overflow(&self) -> Option<TextOverflow> { self.typo().and_then(|t| t.text_overflow) }
    #[inline]
    pub fn text_wrap(&self) -> Option<TextWrap> { self.typo().and_then(|t| t.text_wrap) }
    #[inline]
    pub fn text_indent(&self) -> Option<f32> { self.typo().and_then(|t| t.text_indent.get()) }
    #[inline]
    pub fn tab_size(&self) -> Option<u8> { self.typo().and_then(|t| t.tab_size) }
    #[inline]
    pub fn vertical_align(&self) -> Option<VerticalAlign> { self.typo().and_then(|t| t.vertical_align) }
    #[inline]
    pub fn white_space(&self) -> Option<WhiteSpace> { self.hot().flags.white_space() }
    #[inline]
    pub fn whitespace_nowrap(&self) -> bool { self.hot().flags.whitespace_nowrap() }
    #[inline]
    pub fn truncate(&self) -> bool { self.hot().flags.truncate() }
    #[inline]
    pub fn word_break(&self) -> Option<WordBreak> { self.typo().and_then(|t| t.word_break) }
    #[inline]
    pub fn overflow_wrap(&self) -> Option<OverflowWrap> { self.typo().and_then(|t| t.overflow_wrap) }
    #[inline]
    pub fn hyphens(&self) -> Option<Hyphens> { self.typo().and_then(|t| t.hyphens) }
    #[inline]
    pub fn content_value(&self) -> Option<ContentValue> { self.typo().and_then(|t| t.content) }
    #[inline]
    pub fn content_str(&self) -> Option<&str> {
        if matches!(self.content_value(), Some(ContentValue::Text)) {
            Some(
                self.text_strings()
                    .and_then(|s| s.get(TextStrSlot::Content))
                    .unwrap_or(""),
            )
        } else {
            None
        }
    }
    #[inline]
    pub fn shadow(&self) -> Option<ShadowPreset> { self.hot().flags.shadow() }
    #[inline]
    pub fn shadow_color(&self) -> Option<ShadowColor> { self.cold_effects().and_then(ColdEffects::shadow_color) }
    #[inline]
    pub fn shadow_alpha(&self) -> Option<f32> { self.cold_effects().and_then(ColdEffects::shadow_alpha) }
    #[inline]
    pub fn shadow_custom(&self) -> Option<CompactShadow> {
        if self.shadow() == Some(ShadowPreset::Custom) {
            self.cold_effects().map(|e| e.outer_shadow_custom)
        } else {
            None
        }
    }
    #[inline]
    pub fn inset_shadow(&self) -> Option<InsetShadowPreset> { self.cold_effects().and_then(ColdEffects::inset_shadow) }
    #[inline]
    pub fn inset_shadow_color(&self) -> Option<ShadowColor> { self.cold_effects().and_then(ColdEffects::inset_shadow_color) }
    #[inline]
    pub fn inset_shadow_alpha(&self) -> Option<f32> { self.cold_effects().and_then(ColdEffects::inset_shadow_alpha) }
    #[inline]
    pub fn inset_shadow_custom(&self) -> Option<CompactShadow> {
        if self.inset_shadow() == Some(InsetShadowPreset::Custom) {
            self.cold_effects().map(|e| e.inset_shadow_custom)
        } else {
            None
        }
    }
    #[inline]
    pub fn ring_inset(&self) -> bool { self.cold_effects().is_some_and(ColdEffects::ring_inset) }
    #[inline]
    pub fn ring_color_keyword(&self) -> Option<BorderColorKeyword> {
        self.cold_effects().and_then(ColdEffects::ring_color_keyword)
    }
    #[inline]
    pub fn inset_ring_width(&self) -> Option<f32> { self.cold_effects().and_then(ColdEffects::inset_ring_width) }
    #[inline]
    pub fn inset_ring_color(&self) -> Option<ShadowColor> { self.cold_effects().and_then(ColdEffects::inset_ring_color) }
    #[inline]
    pub fn text_shadow(&self) -> Option<TextShadowPreset> { self.cold_effects().and_then(ColdEffects::text_shadow) }
    #[inline]
    pub fn text_shadow_color(&self) -> Option<ShadowColor> { self.cold_effects().and_then(ColdEffects::text_shadow_color) }
    #[inline]
    pub fn text_shadow_alpha(&self) -> Option<f32> { self.cold_effects().and_then(ColdEffects::text_shadow_alpha) }
    #[inline]
    pub fn text_shadow_custom(&self) -> Option<CompactShadow> {
        if self.text_shadow() == Some(TextShadowPreset::Custom) {
            self.cold_effects().map(|e| e.text_shadow_custom)
        } else {
            None
        }
    }
    #[inline]
    pub fn mix_blend_mode(&self) -> Option<MixBlendMode> { self.cold_effects().and_then(ColdEffects::mix_blend_mode) }
    #[inline]
    pub fn bg_blend_mode(&self) -> Option<BgBlendMode> { self.cold_effects().and_then(ColdEffects::bg_blend_mode) }
    #[inline]
    pub fn mask_clip(&self) -> Option<MaskClip> { self.cold_effects().and_then(ColdEffects::mask_clip) }
    #[inline]
    pub fn mask_composite(&self) -> Option<MaskComposite> { self.cold_effects().and_then(ColdEffects::mask_composite) }
    #[inline]
    pub fn mask_mode(&self) -> Option<MaskMode> { self.cold_effects().and_then(ColdEffects::mask_mode) }
    #[inline]
    pub fn mask_origin(&self) -> Option<MaskOrigin> { self.cold_effects().and_then(ColdEffects::mask_origin) }
    #[inline]
    pub fn mask_repeat(&self) -> Option<MaskRepeat> { self.cold_effects().and_then(ColdEffects::mask_repeat) }
    #[inline]
    pub fn mask_type(&self) -> Option<MaskType> { self.cold_effects().and_then(ColdEffects::mask_type) }
    #[inline]
    pub fn mask_size(&self) -> Option<BgSize> { self.cold_effects().and_then(ColdEffects::mask_size) }
    #[inline]
    pub fn mask_position(&self) -> Option<(BgCoord, BgCoord)> {
        let e = self.cold_effects()?;
        let px = e.mask_position_x();
        let py = e.mask_position_y();
        if px.is_none() && py.is_none() {
            return None;
        }
        Some((
            px.unwrap_or(BgCoord::Percent(50.0)),
            py.unwrap_or(BgCoord::Percent(50.0)),
        ))
    }
    #[inline]
    pub fn mask_arbitrary_image(&self) -> Option<&str> {
        self.text_strings().and_then(|s| s.get(TextStrSlot::MaskImageCustom))
    }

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

    /// Extracts an interactive [`StateStyle`] matching `key` (e.g. `VariantKey::HOVER`),
    /// respecting `!important` precedence (`!important` entries replay after normal entries).
    pub fn state_style(&self, key: VariantKey) -> StateStyle {
        let mut st = StateStyle::EMPTY;
        let mut has_imp = false;
        for entry in self.variants() {
            if entry.key == key {
                st.apply_op(entry.op);
            } else if entry.key == key.union(VariantKey::IMPORTANT) {
                has_imp = true;
            }
        }
        if has_imp {
            let imp_key = key.union(VariantKey::IMPORTANT);
            for entry in self.variants() {
                if entry.key == imp_key {
                    st.apply_op(entry.op);
                }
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
    pub fn focus_visible_state(&self) -> StateStyle { self.state_style(VariantKey::FOCUS_VISIBLE) }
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

    /// Effective border widths `[top, right, bottom, left]` taking `border-none` / `border-hidden` into account.
    #[inline]
    pub fn effective_border_widths(&self) -> [f32; 4] {
        if matches!(self.border_style(), Some(BorderStyle::None | BorderStyle::Hidden)) {
            [0.0; 4]
        } else {
            self.resolved_border_widths()
        }
    }

    /// Resolves per-side border colors `[top, right, bottom, left]` applying uniform fallback + opacity.
    pub fn resolved_border_side_colors(&self) -> [IssColor; 4] {
        let fallback = self.border_color().unwrap_or(DEFAULT_BORDER_COLOR);
        let sides = self.border_side_colors();
        let op = self.opacity();
        let apply_op = |c: IssColor| match op {
            Some(o) => c.with_opacity(o),
            None => c,
        };
        [
            apply_op(sides[0].unwrap_or(fallback)),
            apply_op(sides[1].unwrap_or(fallback)),
            apply_op(sides[2].unwrap_or(fallback)),
            apply_op(sides[3].unwrap_or(fallback)),
        ]
    }

    /// Resolves outline `(width, style, color, offset)` if a visible outline is active.
    pub fn resolved_outline(&self) -> Option<(f32, OutlineStyle, IssColor, f32)> {
        let bo = self.cold_border()?;
        let style = match bo.outline_style {
            Some(OutlineStyle::None | OutlineStyle::Hidden) => return None,
            Some(s) => s,
            None => {
                if bo.outline_width.is_some() {
                    OutlineStyle::Solid
                } else {
                    return None;
                }
            }
        };
        let width = bo.outline_width.unwrap_or(3.0);
        if width <= 0.0 {
            return None;
        }
        let base_color = match bo.outline_color {
            Some(OutlineColor::Color(c)) => c,
            Some(OutlineColor::Current | OutlineColor::Inherit) | None => {
                self.text_color().unwrap_or(IssColor::WHITE)
            }
        };
        let color = match self.opacity() {
            Some(o) => base_color.with_opacity(o),
            None => base_color,
        };
        let offset = bo.outline_offset.unwrap_or(0.0);
        Some((width, style, color, offset))
    }

    // --- Section 9 Filters & Backdrop Filters accessors ---
    #[inline] pub fn filter_none(&self) -> bool { self.cold_filters().is_some_and(ColdFilters::filter_none) }
    #[inline] pub fn filter_blur(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::blur) }
    #[inline] pub fn filter_brightness(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::brightness) }
    #[inline] pub fn filter_contrast(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::contrast) }
    #[inline] pub fn filter_drop_shadow(&self) -> Option<DropShadowPreset> { self.cold_filters().and_then(ColdFilters::drop_shadow) }
    #[inline] pub fn filter_drop_shadow_color(&self) -> Option<ShadowColor> { self.cold_filters().and_then(ColdFilters::drop_shadow_color) }
    #[inline] pub fn filter_drop_shadow_alpha(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::drop_shadow_alpha) }
    #[inline] pub fn filter_drop_shadow_custom(&self) -> Option<CompactShadow> {
        let fi = self.cold_filters()?;
        (fi.drop_shadow() == Some(DropShadowPreset::Custom)).then_some(fi.drop_shadow_custom)
    }
    #[inline] pub fn filter_grayscale(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::grayscale) }
    #[inline] pub fn filter_hue_rotate(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::hue_rotate) }
    #[inline] pub fn filter_invert(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::invert) }
    #[inline] pub fn filter_saturate(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::saturate) }
    #[inline] pub fn filter_sepia(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::sepia) }
    #[inline] pub fn filter_arbitrary(&self) -> Option<&str> {
        let fi = self.cold_filters()?;
        if (fi.filter_flags & ColdFilters::HAS_ARBITRARY_FILTER) != 0 {
            self.text_strings().and_then(|s| s.get(TextStrSlot::FilterCustom))
        } else {
            None
        }
    }
    #[inline] pub fn backdrop_filter_none(&self) -> bool { self.cold_filters().is_some_and(ColdFilters::backdrop_filter_none) }
    #[inline] pub fn backdrop_blur(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::backdrop_blur) }
    #[inline] pub fn backdrop_brightness(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::backdrop_brightness) }
    #[inline] pub fn backdrop_contrast(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::backdrop_contrast) }
    #[inline] pub fn backdrop_grayscale(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::backdrop_grayscale) }
    #[inline] pub fn backdrop_hue_rotate(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::backdrop_hue_rotate) }
    #[inline] pub fn backdrop_invert(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::backdrop_invert) }
    #[inline] pub fn backdrop_opacity(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::backdrop_opacity) }
    #[inline] pub fn backdrop_saturate(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::backdrop_saturate) }
    #[inline] pub fn backdrop_sepia(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::backdrop_sepia) }
    #[inline] pub fn backdrop_filter_arbitrary(&self) -> Option<&str> {
        let fi = self.cold_filters()?;
        if (fi.backdrop_flags & ColdFilters::HAS_ARBITRARY_BACKDROP) != 0 {
            self.text_strings().and_then(|s| s.get(TextStrSlot::BackdropFilterCustom))
        } else {
            None
        }
    }

    // --- Section 10 Tables (#140..#143) accessors ---
    #[inline] pub fn border_collapse(&self) -> Option<BorderCollapse> { self.cold_transforms().and_then(ColdTransforms::border_collapse) }
    #[inline] pub fn border_spacing_x(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::border_spacing_x) }
    #[inline] pub fn border_spacing_y(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::border_spacing_y) }
    #[inline] pub fn table_layout(&self) -> Option<TableLayout> { self.cold_transforms().and_then(ColdTransforms::table_layout) }
    #[inline] pub fn caption_side(&self) -> Option<CaptionSide> { self.cold_transforms().and_then(ColdTransforms::caption_side) }

    // --- Section 12 Transforms & Zoom (#150..#160) accessors ---
    #[inline] pub fn backface_visibility(&self) -> Option<BackfaceVisibility> { self.cold_transforms().and_then(ColdTransforms::backface_visibility) }
    #[inline] pub fn perspective(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::perspective) }
    #[inline] pub fn perspective_none(&self) -> bool { self.cold_transforms().is_some_and(ColdTransforms::perspective_none) }
    #[inline] pub fn perspective_origin_x(&self) -> Option<BgCoord> { self.cold_transforms().and_then(ColdTransforms::perspective_origin_x) }
    #[inline] pub fn perspective_origin_y(&self) -> Option<BgCoord> { self.cold_transforms().and_then(ColdTransforms::perspective_origin_y) }
    #[inline] pub fn rotate(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::rotate) }
    #[inline] pub fn rotate_none(&self) -> bool { self.cold_transforms().is_some_and(ColdTransforms::rotate_none) }
    #[inline] pub fn rotate_x(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::rotate_x) }
    #[inline] pub fn rotate_y(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::rotate_y) }
    #[inline] pub fn rotate_z(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::rotate_z) }
    #[inline] pub fn scale_x(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::scale_x) }
    #[inline] pub fn scale_y(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::scale_y) }
    #[inline] pub fn scale_z(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::scale_z) }
    #[inline] pub fn scale_3d(&self) -> bool { self.cold_transforms().is_some_and(ColdTransforms::scale_3d) }
    #[inline] pub fn scale_none(&self) -> bool { self.cold_transforms().is_some_and(ColdTransforms::scale_none) }
    #[inline] pub fn skew_x(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::skew_x) }
    #[inline] pub fn skew_y(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::skew_y) }
    #[inline] pub fn transform_none(&self) -> bool { self.cold_transforms().is_some_and(ColdTransforms::transform_none) }
    #[inline] pub fn transform_gpu(&self) -> bool { self.cold_transforms().is_some_and(ColdTransforms::transform_gpu) }
    #[inline] pub fn transform_cpu(&self) -> bool { self.cold_transforms().is_some_and(ColdTransforms::transform_cpu) }
    #[inline] pub fn transform_arbitrary(&self) -> Option<&str> {
        let tr = self.cold_transforms()?;
        if (tr.flags2 & ColdTransforms::HAS_ARBITRARY_TRANSFORM) != 0 {
            self.text_strings().and_then(|s| s.get(TextStrSlot::TransformCustom))
        } else {
            None
        }
    }
    #[inline] pub fn origin_x(&self) -> Option<BgCoord> { self.cold_transforms().and_then(ColdTransforms::origin_x) }
    #[inline] pub fn origin_y(&self) -> Option<BgCoord> { self.cold_transforms().and_then(ColdTransforms::origin_y) }
    #[inline] pub fn origin_z(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::origin_z) }
    #[inline] pub fn transform_style(&self) -> Option<TransformStyle> { self.cold_transforms().and_then(ColdTransforms::transform_style) }
    #[inline] pub fn translate_x(&self) -> Option<BgCoord> { self.cold_transforms().and_then(ColdTransforms::translate_x) }
    #[inline] pub fn translate_y(&self) -> Option<BgCoord> { self.cold_transforms().and_then(ColdTransforms::translate_y) }
    #[inline] pub fn translate_z(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::translate_z) }
    #[inline] pub fn translate_3d(&self) -> bool { self.cold_transforms().is_some_and(ColdTransforms::translate_3d) }
    #[inline] pub fn translate_none(&self) -> bool { self.cold_transforms().is_some_and(ColdTransforms::translate_none) }
    #[inline] pub fn zoom(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::zoom) }
    #[inline] pub fn zoom_normal(&self) -> bool { self.cold_transforms().is_some_and(ColdTransforms::zoom_normal) }

    // Section 11: Transitions & Animation (#144..#149)
    #[inline] pub fn transition_property(&self) -> Option<TransitionProperty> { self.cold_motion().and_then(ColdMotionSvg::transition_property) }
    #[inline] pub fn transition_property_custom(&self) -> Option<&str> { self.text_strings().and_then(|s| s.get(TextStrSlot::TransitionPropertyCustom)) }
    #[inline] pub fn transition_behavior(&self) -> Option<TransitionBehavior> { self.cold_motion().and_then(ColdMotionSvg::transition_behavior) }
    #[inline] pub fn transition_duration_ms(&self) -> Option<f32> { self.cold_motion().and_then(ColdMotionSvg::duration_ms) }
    #[inline] pub fn transition_duration_initial(&self) -> bool { self.cold_motion().is_some_and(ColdMotionSvg::duration_initial) }
    #[inline] pub fn transition_duration_custom(&self) -> Option<&str> { self.text_strings().and_then(|s| s.get(TextStrSlot::DurationCustom)) }
    #[inline] pub fn transition_delay_ms(&self) -> Option<f32> { self.cold_motion().and_then(ColdMotionSvg::delay_ms) }
    #[inline] pub fn transition_delay_custom(&self) -> Option<&str> { self.text_strings().and_then(|s| s.get(TextStrSlot::DelayCustom)) }
    #[inline] pub fn transition_timing(&self) -> Option<TransitionTiming> { self.cold_motion().and_then(ColdMotionSvg::timing) }
    #[inline] pub fn transition_bezier(&self) -> Option<[f32; 4]> { self.cold_motion().and_then(ColdMotionSvg::timing_bezier) }
    #[inline] pub fn transition_steps(&self) -> Option<(u16, StepPosition)> { self.cold_motion().and_then(ColdMotionSvg::timing_steps) }
    #[inline] pub fn transition_timing_custom(&self) -> Option<&str> { self.text_strings().and_then(|s| s.get(TextStrSlot::EaseCustom)) }
    #[inline] pub fn animation(&self) -> Option<AnimationPreset> { self.cold_motion().and_then(ColdMotionSvg::animation) }
    #[inline] pub fn animation_custom(&self) -> Option<&str> { self.text_strings().and_then(|s| s.get(TextStrSlot::AnimationCustom)) }

    // Section 14: SVG (#181..#183)
    #[inline] pub fn svg_fill(&self) -> Option<SvgPaint> { self.cold_motion().and_then(ColdMotionSvg::fill) }
    #[inline] pub fn svg_stroke(&self) -> Option<SvgPaint> { self.cold_motion().and_then(ColdMotionSvg::stroke) }
    #[inline] pub fn svg_stroke_width(&self) -> Option<f32> { self.cold_motion().and_then(ColdMotionSvg::stroke_width) }
    #[inline] pub fn svg_stroke_width_is_px(&self) -> bool { self.cold_motion().is_some_and(ColdMotionSvg::stroke_width_is_px) }

    // Section 15: Accessibility (#184 + sr-only / not-sr-only)
    #[inline] pub fn forced_color_adjust(&self) -> Option<ForcedColorAdjust> { self.cold_motion().and_then(ColdMotionSvg::forced_color_adjust) }
    #[inline] pub fn sr_only_opt(&self) -> Option<bool> { self.cold_motion().and_then(ColdMotionSvg::sr_only_opt) }
    #[inline] pub fn is_sr_only(&self) -> bool { self.cold_motion().is_some_and(ColdMotionSvg::is_sr_only) }
    #[inline] pub fn is_not_sr_only(&self) -> bool { self.cold_motion().is_some_and(ColdMotionSvg::is_not_sr_only) }

    // Section 13: Interactivity (#161..#180)
    #[inline] pub fn accent_color(&self) -> Option<AccentColor> { self.cold_interactivity().and_then(ColdInteractivity::accent_color) }
    #[inline] pub fn accent_color_custom(&self) -> Option<&str> { self.text_strings().and_then(|s| s.get(TextStrSlot::AccentColorCustom)) }
    #[inline] pub fn appearance(&self) -> Option<Appearance> { self.cold_interactivity().and_then(ColdInteractivity::appearance) }
    #[inline] pub fn caret_color(&self) -> Option<CaretColor> { self.cold_interactivity().and_then(ColdInteractivity::caret_color) }
    #[inline] pub fn caret_color_custom(&self) -> Option<&str> { self.text_strings().and_then(|s| s.get(TextStrSlot::CaretColorCustom)) }
    #[inline] pub fn color_scheme(&self) -> Option<ColorScheme> { self.cold_interactivity().and_then(ColdInteractivity::color_scheme) }
    #[inline] pub fn cursor(&self) -> Option<Cursor> { self.cold_interactivity().and_then(ColdInteractivity::cursor) }
    #[inline] pub fn cursor_custom(&self) -> Option<&str> { self.text_strings().and_then(|s| s.get(TextStrSlot::CursorCustom)) }
    #[inline] pub fn field_sizing(&self) -> Option<FieldSizing> { self.cold_interactivity().and_then(ColdInteractivity::field_sizing) }
    #[inline] pub fn pointer_events(&self) -> Option<PointerEvents> { self.cold_interactivity().and_then(ColdInteractivity::pointer_events) }
    #[inline] pub fn resize(&self) -> Option<Resize> { self.cold_interactivity().and_then(ColdInteractivity::resize) }
    #[inline] pub fn scroll_behavior(&self) -> Option<ScrollBehavior> { self.cold_interactivity().and_then(ColdInteractivity::scroll_behavior) }
    #[inline] pub fn scrollbar_thumb(&self) -> Option<ScrollbarColorPart> { self.cold_interactivity().and_then(ColdInteractivity::scrollbar_thumb) }
    #[inline] pub fn scrollbar_track(&self) -> Option<ScrollbarColorPart> { self.cold_interactivity().and_then(ColdInteractivity::scrollbar_track) }
    #[inline] pub fn scrollbar_color_custom(&self) -> Option<&str> { self.text_strings().and_then(|s| s.get(TextStrSlot::ScrollbarColorCustom)) }
    #[inline] pub fn scrollbar_width(&self) -> Option<ScrollbarWidth> { self.cold_interactivity().and_then(ColdInteractivity::scrollbar_width) }
    #[inline] pub fn scrollbar_gutter(&self) -> Option<ScrollbarGutter> { self.cold_interactivity().and_then(ColdInteractivity::scrollbar_gutter) }
    #[inline] pub fn scroll_margin(&self) -> [Option<f32>; 4] {
        self.cold_interactivity().map_or([None; 4], ColdInteractivity::scroll_margin_px)
    }
    #[inline] pub fn scroll_padding(&self) -> [Option<f32>; 4] {
        self.cold_interactivity().map_or([None; 4], ColdInteractivity::scroll_padding_px)
    }
    #[inline] pub fn scroll_snap_align(&self) -> Option<ScrollSnapAlign> { self.cold_interactivity().and_then(ColdInteractivity::scroll_snap_align) }
    #[inline] pub fn scroll_snap_stop(&self) -> Option<ScrollSnapStop> { self.cold_interactivity().and_then(ColdInteractivity::scroll_snap_stop) }
    #[inline] pub fn scroll_snap_type(&self) -> Option<ScrollSnapType> { self.cold_interactivity().and_then(ColdInteractivity::scroll_snap_type) }
    #[inline] pub fn scroll_snap_strictness(&self) -> Option<ScrollSnapStrictness> { self.cold_interactivity().and_then(ColdInteractivity::scroll_snap_strictness) }
    #[inline] pub fn touch_action(&self) -> TouchAction { self.cold_interactivity().map_or(TouchAction::EMPTY, ColdInteractivity::touch_action) }
    #[inline] pub fn user_select(&self) -> Option<UserSelect> { self.cold_interactivity().and_then(ColdInteractivity::user_select) }
    #[inline] pub fn will_change(&self) -> Option<WillChange> { self.cold_interactivity().and_then(ColdInteractivity::will_change) }
    #[inline] pub fn will_change_custom(&self) -> Option<&str> { self.text_strings().and_then(|s| s.get(TextStrSlot::WillChangeCustom)) }
}

impl IssStyle {
    pub const EMPTY: Self = Self {
        hot: HotStyle::EMPTY,
        cold: ColdStorage::None,
        typo: ColdTypoStorage::None,
        variants: VariantStorage::None,
    };

    #[inline]
    pub const fn as_style_ref(&self) -> StyleRef<'_> {
        StyleRef::Borrowed(self)
    }

    #[inline]
    fn clear_text_str_slot(&mut self, slot: TextStrSlot) {
        if self.typo.strings_ref().is_some_and(|s| s.has(slot)) {
            self.typo.make_mut_with_strings().1.clear_slot(slot);
        }
    }

    #[inline]
    pub fn recompute_features(&mut self) {
        self.hot.features = compute_features_all(
            &self.hot,
            self.cold.as_ref(),
            self.cold.grid_ref(),
            self.cold.bg_ref(),
            self.cold.border_ref(),
            self.cold.effects_ref(),
            self.cold.filters_ref(),
            self.cold.transforms_ref(),
            self.cold.motion_ref(),
            self.cold.interactivity_ref(),
            self.typo.as_ref(),
        );
    }

    /// Applies one single-schema [`StyleOp`] onto this style's base hot/cold storage
    /// and updates `hot.features`.
    #[inline]
    pub fn apply_op(&mut self, op: StyleOp) {
        self.apply_op_raw(op);
        self.recompute_features();
    }

    /// Applies one single-schema [`StyleOp`] without recomputing `hot.features` (batch callers
    /// must invoke [`Self::recompute_features`] once after all ops are applied).
    pub(crate) fn apply_op_raw(&mut self, op: StyleOp) {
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
                let mut auto_mask = self.hot.flags.margin_auto_mask();
                if (mask & 1) != 0 { self.hot.margin[0] = v; auto_mask &= !1; }
                if (mask & 2) != 0 { self.hot.margin[1] = v; auto_mask &= !2; }
                if (mask & 4) != 0 { self.hot.margin[2] = v; auto_mask &= !4; }
                if (mask & 8) != 0 { self.hot.margin[3] = v; auto_mask &= !8; }
                if (mask & 16) != 0 { auto_mask &= !0b1010; }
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
            StyleOp::InlineSize(l) => self.cold.make_mut().inline_size = Some(l),
            StyleOp::MinInlineSize(l) => self.cold.make_mut().min_inline_size = Some(l),
            StyleOp::MaxInlineSize(l) => self.cold.make_mut().max_inline_size = Some(l),
            StyleOp::BlockSize(l) => self.cold.make_mut().block_size = Some(l),
            StyleOp::MinBlockSize(l) => self.cold.make_mut().min_block_size = Some(l),
            StyleOp::MaxBlockSize(l) => self.cold.make_mut().max_block_size = Some(l),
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
            StyleOp::Float(f) => self.cold.make_mut().set_float(Some(f)),
            StyleOp::Clear(c) => self.cold.make_mut().set_clear(Some(c)),
            StyleOp::Isolation(i) => self.cold.make_mut().set_isolation(Some(i)),
            StyleOp::ObjectFit(f) => self.cold.make_mut().set_object_fit(Some(f)),
            StyleOp::ObjectPosition(p) => self.cold.make_mut().set_object_position(Some(p)),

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
                let v = OptF32::some(px);
                if (mask & 1) != 0 { self.hot.border_width[0] = v; }
                if (mask & 2) != 0 { self.hot.border_width[1] = v; }
                if (mask & 4) != 0 { self.hot.border_width[2] = v; }
                if (mask & 8) != 0 { self.hot.border_width[3] = v; }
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
            StyleOp::BorderColorKeyword(kw) => {
                self.hot.flags.set_has_border_color(false);
                self.hot.border_color = IssColor::TRANSPARENT;
                let b = self.cold.make_mut_border();
                b.clear_side_colors();
                b.border_color_keyword = Some(kw);
            }
            StyleOp::BorderStyle(bs) => self.cold.make_mut_border().border_style = Some(bs),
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
            StyleOp::RingColor(c) => self.cold.make_mut().set_ring_color(Some(c)),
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
            StyleOp::TextAlign(ta) => self.hot.flags.set_text_align(Some(ta)),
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
                self.hot.flags.set_white_space(Some(WhiteSpace::Nowrap));
            }
            StyleOp::WordBreak(wb) => self.typo.make_mut().word_break = Some(wb),
            StyleOp::OverflowWrap(ow) => self.typo.make_mut().overflow_wrap = Some(ow),
            StyleOp::Hyphens(h) => self.typo.make_mut().hyphens = Some(h),
            StyleOp::ContentValue(cv) => {
                self.typo.make_mut().content = Some(cv);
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
                        t.content = Some(ContentValue::Text);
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
                }
                s.clear_slot(slot);
            }
            StyleOp::TextStrChunk { slot, len, bytes } => {
                let slice = &bytes[..(len as usize).min(bytes.len())];
                self.typo.make_mut_with_strings().1.push_bytes(slot, slice);
            }
            StyleOp::Shadow(sh) => {
                self.hot.flags.set_shadow(Some(sh));
                if sh == ShadowPreset::None
                    && self.cold.effects_ref().is_some_and(|e| e.shadow_alpha_q != ColdEffects::ALPHA_UNSET)
                {
                    self.cold.make_mut_effects().shadow_alpha_q = ColdEffects::ALPHA_UNSET;
                }
            }
            StyleOp::ShadowColor(c) => self.cold.make_mut_effects().set_shadow_color(Some(c)),
            StyleOp::ShadowAlpha(a) => {
                self.cold.make_mut_effects().shadow_alpha_q = ColdEffects::encode_alpha(a);
            }
            StyleOp::ShadowCustom(sh) => {
                self.hot.flags.set_shadow(Some(ShadowPreset::Custom));
                self.cold.make_mut_effects().outer_shadow_custom = sh;
            }
            StyleOp::InsetShadow(p) => {
                let e = self.cold.make_mut_effects();
                e.set_inset_shadow(Some(p));
                if p == InsetShadowPreset::None {
                    e.inset_shadow_alpha_q = ColdEffects::ALPHA_UNSET;
                }
            }
            StyleOp::InsetShadowColor(c) => self.cold.make_mut_effects().set_inset_shadow_color(Some(c)),
            StyleOp::InsetShadowAlpha(a) => {
                self.cold.make_mut_effects().inset_shadow_alpha_q = ColdEffects::encode_alpha(a);
            }
            StyleOp::InsetShadowCustom(sh) => {
                let e = self.cold.make_mut_effects();
                e.set_inset_shadow(Some(InsetShadowPreset::Custom));
                e.inset_shadow_custom = sh;
            }
            StyleOp::RingInset => self.cold.make_mut_effects().set_ring_inset(true),
            StyleOp::RingColorKeyword(kw) => {
                if self.cold.as_ref().is_some_and(|c| c.ring_color().is_some()) {
                    self.cold.make_mut().set_ring_color(None);
                }
                self.cold.make_mut_effects().set_ring_color_keyword(Some(kw));
            }
            StyleOp::InsetRingWidth(w) => self.cold.make_mut_effects().set_inset_ring_width(Some(w)),
            StyleOp::InsetRingColor(c) => self.cold.make_mut_effects().set_inset_ring_color(Some(c)),
            StyleOp::TextShadow(p) => {
                let e = self.cold.make_mut_effects();
                e.set_text_shadow(Some(p));
                if p == TextShadowPreset::None {
                    e.text_shadow_alpha_q = ColdEffects::ALPHA_UNSET;
                }
            }
            StyleOp::TextShadowColor(c) => self.cold.make_mut_effects().set_text_shadow_color(Some(c)),
            StyleOp::TextShadowAlpha(a) => {
                self.cold.make_mut_effects().text_shadow_alpha_q = ColdEffects::encode_alpha(a);
            }
            StyleOp::TextShadowCustom(sh) => {
                let e = self.cold.make_mut_effects();
                e.set_text_shadow(Some(TextShadowPreset::Custom));
                e.text_shadow_custom = sh;
            }
            StyleOp::MixBlendMode(m) => self.cold.make_mut_effects().set_mix_blend_mode(Some(m)),
            StyleOp::BgBlendMode(m) => self.cold.make_mut_effects().set_bg_blend_mode(Some(m)),
            StyleOp::MaskClip(c) => self.cold.make_mut_effects().set_mask_clip(Some(c)),
            StyleOp::MaskComposite(c) => self.cold.make_mut_effects().set_mask_composite(Some(c)),
            StyleOp::MaskMode(m) => self.cold.make_mut_effects().set_mask_mode(Some(m)),
            StyleOp::MaskOrigin(o) => self.cold.make_mut_effects().set_mask_origin(Some(o)),
            StyleOp::MaskPosPreset(p) => {
                let (x, y) = p.to_coords();
                let e = self.cold.make_mut_effects();
                e.set_mask_position_x(Some(x));
                e.set_mask_position_y(Some(y));
            }
            StyleOp::MaskPosX(x) => self.cold.make_mut_effects().set_mask_position_x(Some(x)),
            StyleOp::MaskPosY(y) => self.cold.make_mut_effects().set_mask_position_y(Some(y)),
            StyleOp::MaskRepeat(r) => self.cold.make_mut_effects().set_mask_repeat(Some(r)),
            StyleOp::MaskSizePreset(p) => {
                let sz = match p {
                    BgSizePreset::Auto => BgSize::Auto,
                    BgSizePreset::Cover => BgSize::Cover,
                    BgSizePreset::Contain => BgSize::Contain,
                };
                self.cold.make_mut_effects().set_mask_size(Some(sz));
            }
            StyleOp::MaskSizeX(dx) => {
                let e = self.cold.make_mut_effects();
                let dy = match e.mask_size() {
                    Some(BgSize::Custom(_, y)) => y,
                    _ => BgSizeDim::Auto,
                };
                e.set_mask_size(Some(BgSize::Custom(dx, dy)));
            }
            StyleOp::MaskSizeY(dy) => {
                let e = self.cold.make_mut_effects();
                let dx = match e.mask_size() {
                    Some(BgSize::Custom(x, _)) => x,
                    _ => BgSizeDim::Auto,
                };
                e.set_mask_size(Some(BgSize::Custom(dx, dy)));
            }
            StyleOp::MaskType(t) => self.cold.make_mut_effects().set_mask_type(Some(t)),
            StyleOp::MaskNone => {
                let e = self.cold.make_mut_effects();
                e.mask_flags = ColdEffects::MASK_NONE;
                self.clear_text_str_slot(TextStrSlot::MaskImageCustom);
            }
            StyleOp::MaskLinearAngle(deg) => {
                let e = self.cold.make_mut_effects();
                e.mask_flags = (e.mask_flags & !(ColdEffects::MASK_NONE | ColdEffects::MASK_ARBITRARY))
                    | ColdEffects::MASK_LINEAR;
                e.mask_linear_angle_q = ColdEffects::encode_q16(deg);
                self.clear_text_str_slot(TextStrSlot::MaskImageCustom);
            }
            StyleOp::MaskRadial => {
                let e = self.cold.make_mut_effects();
                e.mask_flags = (e.mask_flags & !(ColdEffects::MASK_NONE | ColdEffects::MASK_ARBITRARY))
                    | ColdEffects::MASK_RADIAL;
                self.clear_text_str_slot(TextStrSlot::MaskImageCustom);
            }
            StyleOp::MaskRadialShape(sh) => {
                let e = self.cold.make_mut_effects();
                e.set_mask_radial_shape(Some(sh));
            }
            StyleOp::MaskRadialExtent(ex) => {
                let e = self.cold.make_mut_effects();
                e.set_mask_radial_extent(Some(ex));
            }
            StyleOp::MaskRadialAtX(x) => self.cold.make_mut_effects().set_mask_radial_at_x(Some(x)),
            StyleOp::MaskRadialAtY(y) => self.cold.make_mut_effects().set_mask_radial_at_y(Some(y)),
            StyleOp::MaskConicAngle(deg) => {
                let e = self.cold.make_mut_effects();
                e.mask_flags = (e.mask_flags & !(ColdEffects::MASK_NONE | ColdEffects::MASK_ARBITRARY))
                    | ColdEffects::MASK_CONIC;
                e.mask_conic_angle_q = ColdEffects::encode_q16(deg);
                self.clear_text_str_slot(TextStrSlot::MaskImageCustom);
            }
            StyleOp::MaskStopColor { mask, is_to, color } => {
                let e = self.cold.make_mut_effects();
                e.mask_flags = (e.mask_flags & !(ColdEffects::MASK_NONE | ColdEffects::MASK_ARBITRARY))
                    | u16::from(mask & 0x7F);
                if is_to {
                    e.mask_to_color = color;
                } else {
                    e.mask_from_color = color;
                }
                for layer in 0..7usize {
                    if (mask & (1u8 << layer)) != 0 {
                        if is_to {
                            e.mask_stop_color_set |= 1u16 << (layer * 2 + 1);
                        } else {
                            e.mask_stop_color_set |= 1u16 << (layer * 2);
                        }
                    }
                }
                self.clear_text_str_slot(TextStrSlot::MaskImageCustom);
            }
            StyleOp::MaskStopPos { mask, is_to, is_px, val } => {
                let e = self.cold.make_mut_effects();
                e.mask_flags = (e.mask_flags & !(ColdEffects::MASK_NONE | ColdEffects::MASK_ARBITRARY))
                    | u16::from(mask & 0x7F);
                let q = MaskStops::encode_pos(val);
                for layer in 0..7usize {
                    if (mask & (1u8 << layer)) != 0 {
                        let bit = 1u16 << (layer * 2 + usize::from(is_to));
                        if is_to {
                            e.mask_stop_pos[layer][1] = q;
                        } else {
                            e.mask_stop_pos[layer][0] = q;
                        }
                        if is_px {
                            e.mask_stop_units |= bit;
                        } else {
                            e.mask_stop_units &= !bit;
                        }
                    }
                }
                self.clear_text_str_slot(TextStrSlot::MaskImageCustom);
            }
            StyleOp::FilterNone => {
                self.cold.make_mut_filters().set_filter_none();
                self.clear_text_str_slot(TextStrSlot::FilterCustom);
            }
            StyleOp::FilterBlur(px) => {
                self.cold.make_mut_filters().set_blur(px);
                self.clear_text_str_slot(TextStrSlot::FilterCustom);
            }
            StyleOp::FilterBlurNone => {
                self.cold.make_mut_filters().set_blur_none();
                self.clear_text_str_slot(TextStrSlot::FilterCustom);
            }
            StyleOp::FilterBrightness(f) => {
                self.cold.make_mut_filters().set_brightness(f);
                self.clear_text_str_slot(TextStrSlot::FilterCustom);
            }
            StyleOp::FilterContrast(f) => {
                self.cold.make_mut_filters().set_contrast(f);
                self.clear_text_str_slot(TextStrSlot::FilterCustom);
            }
            StyleOp::FilterDropShadow(p) => {
                self.cold.make_mut_filters().set_drop_shadow(Some(p));
                self.clear_text_str_slot(TextStrSlot::FilterCustom);
            }
            StyleOp::FilterDropShadowColor(c) => {
                self.cold.make_mut_filters().set_drop_shadow_color(Some(c));
            }
            StyleOp::FilterDropShadowAlpha(a) => {
                self.cold.make_mut_filters().set_drop_shadow_alpha(a);
            }
            StyleOp::FilterDropShadowCustom(sh) => {
                let fi = self.cold.make_mut_filters();
                fi.set_drop_shadow(Some(DropShadowPreset::Custom));
                fi.drop_shadow_custom = sh;
                self.clear_text_str_slot(TextStrSlot::FilterCustom);
            }
            StyleOp::FilterGrayscale(f) => {
                self.cold.make_mut_filters().set_grayscale(f);
                self.clear_text_str_slot(TextStrSlot::FilterCustom);
            }
            StyleOp::FilterHueRotate(deg) => {
                self.cold.make_mut_filters().set_hue_rotate(deg);
                self.clear_text_str_slot(TextStrSlot::FilterCustom);
            }
            StyleOp::FilterInvert(f) => {
                self.cold.make_mut_filters().set_invert(f);
                self.clear_text_str_slot(TextStrSlot::FilterCustom);
            }
            StyleOp::FilterSaturate(f) => {
                self.cold.make_mut_filters().set_saturate(f);
                self.clear_text_str_slot(TextStrSlot::FilterCustom);
            }
            StyleOp::FilterSepia(f) => {
                self.cold.make_mut_filters().set_sepia(f);
                self.clear_text_str_slot(TextStrSlot::FilterCustom);
            }
            StyleOp::BackdropFilterNone => {
                self.cold.make_mut_filters().set_backdrop_filter_none();
                self.clear_text_str_slot(TextStrSlot::BackdropFilterCustom);
            }
            StyleOp::BackdropBlur(px) => {
                self.cold.make_mut_filters().set_backdrop_blur(px);
                self.clear_text_str_slot(TextStrSlot::BackdropFilterCustom);
            }
            StyleOp::BackdropBlurNone => {
                self.cold.make_mut_filters().set_backdrop_blur_none();
                self.clear_text_str_slot(TextStrSlot::BackdropFilterCustom);
            }
            StyleOp::BackdropBrightness(f) => {
                self.cold.make_mut_filters().set_backdrop_brightness(f);
                self.clear_text_str_slot(TextStrSlot::BackdropFilterCustom);
            }
            StyleOp::BackdropContrast(f) => {
                self.cold.make_mut_filters().set_backdrop_contrast(f);
                self.clear_text_str_slot(TextStrSlot::BackdropFilterCustom);
            }
            StyleOp::BackdropGrayscale(f) => {
                self.cold.make_mut_filters().set_backdrop_grayscale(f);
                self.clear_text_str_slot(TextStrSlot::BackdropFilterCustom);
            }
            StyleOp::BackdropHueRotate(deg) => {
                self.cold.make_mut_filters().set_backdrop_hue_rotate(deg);
                self.clear_text_str_slot(TextStrSlot::BackdropFilterCustom);
            }
            StyleOp::BackdropInvert(f) => {
                self.cold.make_mut_filters().set_backdrop_invert(f);
                self.clear_text_str_slot(TextStrSlot::BackdropFilterCustom);
            }
            StyleOp::BackdropOpacity(f) => {
                self.cold.make_mut_filters().set_backdrop_opacity(f);
                self.clear_text_str_slot(TextStrSlot::BackdropFilterCustom);
            }
            StyleOp::BackdropSaturate(f) => {
                self.cold.make_mut_filters().set_backdrop_saturate(f);
                self.clear_text_str_slot(TextStrSlot::BackdropFilterCustom);
            }
            StyleOp::BackdropSepia(f) => {
                self.cold.make_mut_filters().set_backdrop_sepia(f);
                self.clear_text_str_slot(TextStrSlot::BackdropFilterCustom);
            }

            // Section 10: Tables (#140..#143)
            StyleOp::BorderCollapse(bc) => {
                self.cold.make_mut_transforms().set_border_collapse(Some(bc));
            }
            StyleOp::BorderSpacing(px) => {
                self.cold.make_mut_transforms().set_border_spacing(px);
            }
            StyleOp::BorderSpacingX(px) => {
                self.cold.make_mut_transforms().set_border_spacing_x(px);
            }
            StyleOp::BorderSpacingY(px) => {
                self.cold.make_mut_transforms().set_border_spacing_y(px);
            }
            StyleOp::TableLayout(tl) => {
                self.cold.make_mut_transforms().set_table_layout(Some(tl));
            }
            StyleOp::CaptionSide(cs) => {
                self.cold.make_mut_transforms().set_caption_side(Some(cs));
            }

            // Section 12: Transforms & Zoom (#150..#160)
            StyleOp::BackfaceVisibility(bv) => {
                self.cold.make_mut_transforms().set_backface_visibility(Some(bv));
            }
            StyleOp::Perspective(px) => {
                self.cold.make_mut_transforms().set_perspective(px);
            }
            StyleOp::PerspectiveNone => {
                self.cold.make_mut_transforms().set_perspective_none();
            }
            StyleOp::PerspectiveOriginPreset(p) => {
                let (x, y) = p.to_coords();
                let tr = self.cold.make_mut_transforms();
                tr.set_perspective_origin_x(x);
                tr.set_perspective_origin_y(y);
            }
            StyleOp::PerspectiveOriginX(x) => {
                self.cold.make_mut_transforms().set_perspective_origin_x(x);
            }
            StyleOp::PerspectiveOriginY(y) => {
                self.cold.make_mut_transforms().set_perspective_origin_y(y);
            }
            StyleOp::Rotate(deg) => {
                self.cold.make_mut_transforms().set_rotate(deg);
            }
            StyleOp::RotateNone => {
                self.cold.make_mut_transforms().set_rotate_none();
            }
            StyleOp::RotateX(deg) => {
                self.cold.make_mut_transforms().set_rotate_x(deg);
                self.clear_text_str_slot(TextStrSlot::TransformCustom);
            }
            StyleOp::RotateY(deg) => {
                self.cold.make_mut_transforms().set_rotate_y(deg);
                self.clear_text_str_slot(TextStrSlot::TransformCustom);
            }
            StyleOp::RotateZ(deg) => {
                self.cold.make_mut_transforms().set_rotate_z(deg);
                self.clear_text_str_slot(TextStrSlot::TransformCustom);
            }
            StyleOp::Scale(f) => {
                self.cold.make_mut_transforms().set_scale(f);
            }
            StyleOp::ScaleX(f) => {
                self.cold.make_mut_transforms().set_scale_x(f);
            }
            StyleOp::ScaleY(f) => {
                self.cold.make_mut_transforms().set_scale_y(f);
            }
            StyleOp::ScaleZ(f) => {
                self.cold.make_mut_transforms().set_scale_z(f);
            }
            StyleOp::Scale3d => {
                self.cold.make_mut_transforms().set_scale_3d();
            }
            StyleOp::ScaleNone => {
                self.cold.make_mut_transforms().set_scale_none();
            }
            StyleOp::Skew(deg) => {
                self.cold.make_mut_transforms().set_skew(deg);
                self.clear_text_str_slot(TextStrSlot::TransformCustom);
            }
            StyleOp::SkewX(deg) => {
                self.cold.make_mut_transforms().set_skew_x(deg);
                self.clear_text_str_slot(TextStrSlot::TransformCustom);
            }
            StyleOp::SkewY(deg) => {
                self.cold.make_mut_transforms().set_skew_y(deg);
                self.clear_text_str_slot(TextStrSlot::TransformCustom);
            }
            StyleOp::TransformNone => {
                self.cold.make_mut_transforms().set_transform_none();
                self.clear_text_str_slot(TextStrSlot::TransformCustom);
            }
            StyleOp::TransformGpu => {
                self.cold.make_mut_transforms().set_transform_gpu();
                self.clear_text_str_slot(TextStrSlot::TransformCustom);
            }
            StyleOp::TransformCpu => {
                self.cold.make_mut_transforms().set_transform_cpu();
                self.clear_text_str_slot(TextStrSlot::TransformCustom);
            }
            StyleOp::TransformOriginPreset(p) => {
                let (x, y) = p.to_coords();
                let tr = self.cold.make_mut_transforms();
                tr.set_origin_x(x);
                tr.set_origin_y(y);
                tr.clear_origin_z();
            }
            StyleOp::TransformOriginX(x) => {
                self.cold.make_mut_transforms().set_origin_x(x);
            }
            StyleOp::TransformOriginY(y) => {
                self.cold.make_mut_transforms().set_origin_y(y);
            }
            StyleOp::TransformOriginZ(z) => {
                self.cold.make_mut_transforms().set_origin_z(z);
            }
            StyleOp::TransformOriginClearZ => {
                self.cold.make_mut_transforms().clear_origin_z();
            }
            StyleOp::TransformStyle(ts) => {
                self.cold.make_mut_transforms().set_transform_style(Some(ts));
            }
            StyleOp::Translate(coord) => {
                self.cold.make_mut_transforms().set_translate(coord);
            }
            StyleOp::TranslateX(coord) => {
                self.cold.make_mut_transforms().set_translate_x(coord);
            }
            StyleOp::TranslateY(coord) => {
                self.cold.make_mut_transforms().set_translate_y(coord);
            }
            StyleOp::TranslateZ(px) => {
                self.cold.make_mut_transforms().set_translate_z(px);
            }
            StyleOp::Translate3d => {
                self.cold.make_mut_transforms().set_translate_3d();
            }
            StyleOp::TranslateNone => {
                self.cold.make_mut_transforms().set_translate_none();
            }
            StyleOp::Zoom(factor) => {
                self.cold.make_mut_transforms().set_zoom(factor);
            }
            StyleOp::ZoomNormal => {
                self.cold.make_mut_transforms().set_zoom_normal();
            }

            // Section 11: Transitions & Animation (#144..#149)
            StyleOp::TransitionProperty(tp) => {
                self.cold.make_mut_motion().set_transition_property(Some(tp));
                if tp != TransitionProperty::Custom {
                    self.clear_text_str_slot(TextStrSlot::TransitionPropertyCustom);
                }
            }
            StyleOp::TransitionBehavior(tb) => {
                self.cold.make_mut_motion().set_transition_behavior(Some(tb));
            }
            StyleOp::TransitionDuration(ms) => {
                self.cold.make_mut_motion().set_duration_ms(ms);
                self.clear_text_str_slot(TextStrSlot::DurationCustom);
            }
            StyleOp::TransitionDurationInitial => {
                self.cold.make_mut_motion().set_duration_initial();
                self.clear_text_str_slot(TextStrSlot::DurationCustom);
            }
            StyleOp::TransitionDelay(ms) => {
                self.cold.make_mut_motion().set_delay_ms(ms);
                self.clear_text_str_slot(TextStrSlot::DelayCustom);
            }
            StyleOp::TransitionTiming(tt) => {
                self.cold.make_mut_motion().set_timing(Some(tt));
                if tt != TransitionTiming::Custom {
                    self.clear_text_str_slot(TextStrSlot::EaseCustom);
                }
            }
            StyleOp::TransitionBezierP1(x1, y1) => {
                self.cold.make_mut_motion().set_timing_bezier_p1(x1, y1);
                self.clear_text_str_slot(TextStrSlot::EaseCustom);
            }
            StyleOp::TransitionBezierP2(x2, y2) => {
                self.cold.make_mut_motion().set_timing_bezier_p2(x2, y2);
                self.clear_text_str_slot(TextStrSlot::EaseCustom);
            }
            StyleOp::TransitionSteps { count, pos } => {
                self.cold.make_mut_motion().set_timing_steps(count, pos);
                self.clear_text_str_slot(TextStrSlot::EaseCustom);
            }
            StyleOp::Animation(anim) => {
                self.cold.make_mut_motion().set_animation(Some(anim));
                if anim != AnimationPreset::Custom {
                    self.clear_text_str_slot(TextStrSlot::AnimationCustom);
                }
            }

            // Section 14: SVG (#181..#183)
            StyleOp::SvgFill(p) => {
                self.cold.make_mut_motion().set_fill(Some(p));
            }
            StyleOp::SvgStroke(p) => {
                self.cold.make_mut_motion().set_stroke(Some(p));
            }
            StyleOp::SvgStrokeWidth { val, is_px } => {
                self.cold.make_mut_motion().set_stroke_width(val, is_px);
            }

            // Section 15: Accessibility (#184 + sr-only / not-sr-only)
            StyleOp::ForcedColorAdjust(fca) => {
                self.cold.make_mut_motion().set_forced_color_adjust(Some(fca));
            }
            StyleOp::SrOnly(v) => {
                self.cold.make_mut_motion().set_sr_only(Some(v));
            }

            // Section 13: Interactivity (#161..#180)
            StyleOp::AccentColor(ac) => {
                self.cold.make_mut_interactivity().set_accent_color(Some(ac));
                if ac != AccentColor::Custom {
                    self.clear_text_str_slot(TextStrSlot::AccentColorCustom);
                }
            }
            StyleOp::Appearance(ap) => {
                self.cold.make_mut_interactivity().set_appearance(Some(ap));
            }
            StyleOp::CaretColor(cc) => {
                self.cold.make_mut_interactivity().set_caret_color(Some(cc));
                if cc != CaretColor::Custom {
                    self.clear_text_str_slot(TextStrSlot::CaretColorCustom);
                }
            }
            StyleOp::ColorScheme(cs) => {
                self.cold.make_mut_interactivity().set_color_scheme(Some(cs));
            }
            StyleOp::Cursor(cur) => {
                self.cold.make_mut_interactivity().set_cursor(Some(cur));
                if cur != Cursor::Custom {
                    self.clear_text_str_slot(TextStrSlot::CursorCustom);
                }
            }
            StyleOp::FieldSizing(fs) => {
                self.cold.make_mut_interactivity().set_field_sizing(Some(fs));
            }
            StyleOp::PointerEvents(pe) => {
                self.cold.make_mut_interactivity().set_pointer_events(Some(pe));
            }
            StyleOp::Resize(r) => {
                self.cold.make_mut_interactivity().set_resize(Some(r));
            }
            StyleOp::ScrollBehavior(sb) => {
                self.cold.make_mut_interactivity().set_scroll_behavior(Some(sb));
            }
            StyleOp::ScrollbarThumb(p) => {
                self.cold.make_mut_interactivity().set_scrollbar_thumb(Some(p));
                if p != ScrollbarColorPart::Custom {
                    self.clear_text_str_slot(TextStrSlot::ScrollbarColorCustom);
                }
            }
            StyleOp::ScrollbarTrack(p) => {
                let ia = self.cold.make_mut_interactivity();
                if ia.scrollbar_thumb() == Some(ScrollbarColorPart::Custom)
                    || ia.scrollbar_thumb() == Some(ScrollbarColorPart::Auto)
                {
                    ia.set_scrollbar_thumb(None);
                }
                ia.set_scrollbar_track(Some(p));
                self.clear_text_str_slot(TextStrSlot::ScrollbarColorCustom);
            }
            StyleOp::ScrollbarColorAuto => {
                self.cold.make_mut_interactivity().set_scrollbar_color_auto();
                self.clear_text_str_slot(TextStrSlot::ScrollbarColorCustom);
            }
            StyleOp::ScrollbarWidth(sw) => {
                self.cold.make_mut_interactivity().set_scrollbar_width(Some(sw));
            }
            StyleOp::ScrollbarGutter(sg) => {
                self.cold.make_mut_interactivity().set_scrollbar_gutter(Some(sg));
            }
            StyleOp::ScrollMargin { mask, px } => {
                self.cold.make_mut_interactivity().set_scroll_margin(mask, px);
            }
            StyleOp::ScrollPadding { mask, px } => {
                self.cold.make_mut_interactivity().set_scroll_padding(mask, px);
            }
            StyleOp::ScrollSnapAlign(a) => {
                self.cold.make_mut_interactivity().set_scroll_snap_align(Some(a));
            }
            StyleOp::ScrollSnapStop(s) => {
                self.cold.make_mut_interactivity().set_scroll_snap_stop(Some(s));
            }
            StyleOp::ScrollSnapType(t) => {
                self.cold.make_mut_interactivity().set_scroll_snap_type(Some(t));
            }
            StyleOp::ScrollSnapStrictness(st) => {
                self.cold.make_mut_interactivity().set_scroll_snap_strictness(Some(st));
            }
            StyleOp::TouchAction(ta) => {
                self.cold.make_mut_interactivity().apply_touch_action(ta);
            }
            StyleOp::UserSelect(us) => {
                self.cold.make_mut_interactivity().set_user_select(Some(us));
            }
            StyleOp::WillChange(wc) => {
                self.cold.make_mut_interactivity().set_will_change(Some(wc));
                if wc != WillChange::Custom {
                    self.clear_text_str_slot(TextStrSlot::WillChangeCustom);
                }
            }
        }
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
        if oh.flags.margin_auto_mask() != 0 {
            let am = oh.flags.margin_auto_mask();
            self.hot.flags.set_margin_auto_mask(self.hot.flags.margin_auto_mask() | am);
            if (am & 1) != 0 { self.hot.margin[0] = OptF32::NONE; }
            if (am & 2) != 0 { self.hot.margin[1] = OptF32::NONE; }
            if (am & 4) != 0 { self.hot.margin[2] = OptF32::NONE; }
            if (am & 8) != 0 { self.hot.margin[3] = OptF32::NONE; }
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
            if self.cold.bg_ref().is_some_and(|b| b.color_keyword.is_some()) {
                self.cold.make_mut_bg().color_keyword = None;
            }
        }
        if oh.flags.has_border_color() {
            self.hot.border_color = oh.border_color;
            self.hot.flags.set_has_border_color(true);
            if self.cold.border_ref().is_some_and(|b| b.has_per_side_colors() || b.border_color_keyword.is_some()) {
                let bo = self.cold.make_mut_border();
                bo.clear_side_colors();
                bo.border_color_keyword = None;
            }
        }
        if oh.flags.has_text_color() {
            self.hot.text_color = oh.text_color;
            self.hot.flags.set_has_text_color(true);
            if self.typo.as_ref().is_some_and(|t| t.text_color_keyword.is_some()) {
                self.typo.make_mut().text_color_keyword = None;
            }
        }
        if oh.font_size.is_some() {
            self.hot.font_size = oh.font_size;
            self.hot.flags.set_paired_line_height_idx(oh.flags.paired_line_height_idx());
        }
        if let Some(lh) = oh.line_height_opt() {
            self.apply_op_raw(StyleOp::LineHeight(lh));
        }
        if oh.opacity.is_some() { self.hot.opacity = oh.opacity; }

        if let Some(v) = oh.flags.display() { self.apply_op_raw(StyleOp::Display(v)); }
        if let Some(v) = oh.flags.flex_direction() { self.apply_op_raw(StyleOp::FlexDirection(v)); }
        if let Some(v) = oh.flags.flex_wrap() { self.apply_op_raw(StyleOp::FlexWrap(v)); }
        if let Some(v) = oh.flags.align_items() { self.hot.flags.set_align_items(Some(v)); }
        if let Some(v) = oh.flags.align_self() { self.hot.flags.set_align_self(Some(v)); }
        if let Some(v) = oh.flags.align_content() { self.hot.flags.set_align_content(Some(v)); }
        if let Some(v) = oh.flags.justify_content() { self.hot.flags.set_justify_content(Some(v)); }
        if let Some(v) = oh.flags.justify_items() { self.hot.flags.set_justify_items(Some(v)); }
        if let Some(v) = oh.flags.justify_self() { self.hot.flags.set_justify_self(Some(v)); }
        if let Some(v) = oh.flags.overflow_x() { self.hot.flags.set_overflow_x(Some(v)); }
        if let Some(v) = oh.flags.overflow_y() { self.hot.flags.set_overflow_y(Some(v)); }
        if let Some(v) = oh.flags.position() { self.hot.flags.set_position(Some(v)); }
        if let Some(v) = oh.flags.font_family() {
            self.hot.flags.set_font_family(Some(v));
            self.clear_text_str_slot(TextStrSlot::FontFamilyCustom);
        }
        if let Some(v) = other.font_weight() { self.apply_op_raw(StyleOp::FontWeight(v)); }
        if let Some(v) = oh.flags.font_style() { self.hot.flags.set_font_style(Some(v)); }
        if let Some(v) = oh.flags.text_align() { self.hot.flags.set_text_align(Some(v)); }
        if let Some(v) = oh.flags.shadow() { self.hot.flags.set_shadow(Some(v)); }
        if let Some(v) = oh.flags.white_space() {
            self.hot.flags.set_white_space(Some(v));
            if v != WhiteSpace::Nowrap {
                self.hot.flags.set_truncate(false);
            }
        }
        if oh.flags.truncate() { self.hot.flags.set_truncate(true); }
        if oh.flags.display_flex() { self.hot.flags.set_display_flex(true); }
        if oh.flags.display_grid() { self.hot.flags.set_display_grid(true); }

        if let Some(oc) = other.cold() {
            if !oc.is_empty() {
                let c = self.cold.make_mut();
                if oc.min_width.is_some() { c.min_width = oc.min_width; }
                if oc.max_width.is_some() { c.max_width = oc.max_width; }
                if oc.min_height.is_some() { c.min_height = oc.min_height; }
                if oc.max_height.is_some() { c.max_height = oc.max_height; }
                if oc.inline_size.is_some() { c.inline_size = oc.inline_size; }
                if oc.min_inline_size.is_some() { c.min_inline_size = oc.min_inline_size; }
                if oc.max_inline_size.is_some() { c.max_inline_size = oc.max_inline_size; }
                if oc.block_size.is_some() { c.block_size = oc.block_size; }
                if oc.min_block_size.is_some() { c.min_block_size = oc.min_block_size; }
                if oc.max_block_size.is_some() { c.max_block_size = oc.max_block_size; }
                if oc.space_x.is_some() { c.space_x = oc.space_x; }
                if oc.space_y.is_some() { c.space_y = oc.space_y; }
                if oc.space_x_reverse() { c.set_space_x_reverse(true); }
                if oc.space_y_reverse() { c.set_space_y_reverse(true); }
                if oc.aspect_ratio.is_some() { c.aspect_ratio = oc.aspect_ratio; }
                if oc.columns.is_some() { c.columns = oc.columns; }
                if let Some(v) = oc.break_before() { c.set_break_before(Some(v)); }
                if let Some(v) = oc.break_after() { c.set_break_after(Some(v)); }
                if let Some(v) = oc.break_inside() { c.set_break_inside(Some(v)); }
                if let Some(v) = oc.box_decoration_break() { c.set_box_decoration_break(Some(v)); }
                if let Some(v) = oc.box_sizing() { c.set_box_sizing(Some(v)); }
                if let Some(v) = oc.visibility() { c.set_visibility(Some(v)); }
                if let Some(v) = oc.isolation() { c.set_isolation(Some(v)); }
                if let Some(v) = oc.overscroll_x() { c.set_overscroll_x(Some(v)); }
                if let Some(v) = oc.overscroll_y() { c.set_overscroll_y(Some(v)); }
                if let Some(v) = oc.float() { c.set_float(Some(v)); }
                if let Some(v) = oc.clear() { c.set_clear(Some(v)); }
                if let Some(v) = oc.object_fit() { c.set_object_fit(Some(v)); }
                if let Some(v) = oc.object_position() { c.set_object_position(Some(v)); }
                if oc.flex_basis.is_some() { c.flex_basis = oc.flex_basis; }
                if oc.flex_grow.is_some() { c.flex_grow = oc.flex_grow; }
                if oc.flex_shrink.is_some() { c.flex_shrink = oc.flex_shrink; }
                if let Some(v) = oc.order() { c.set_order(Some(v)); }
                if oc.pos_top.is_some() { c.pos_top = oc.pos_top; }
                if oc.pos_right.is_some() { c.pos_right = oc.pos_right; }
                if oc.pos_bottom.is_some() { c.pos_bottom = oc.pos_bottom; }
                if oc.pos_left.is_some() { c.pos_left = oc.pos_left; }
                if oc.z_index.is_some() { c.z_index = oc.z_index; }
                if oc.ring_width.is_some() { c.ring_width = oc.ring_width; }
                if let Some(v) = oc.ring_color() { c.set_ring_color(Some(v)); }
                if oc.divide_x.is_some() { c.divide_x = oc.divide_x; }
                if oc.divide_y.is_some() { c.divide_y = oc.divide_y; }
                if let Some(v) = oc.divide_color() { c.set_divide_color(Some(v)); }
            }
        }

        if let Some(og) = other.cold_grid() {
            if !og.is_empty() {
                let g = self.cold.make_mut_grid();
                if og.grid_template_columns.is_some() { g.grid_template_columns = og.grid_template_columns; }
                if og.grid_template_rows.is_some() { g.grid_template_rows = og.grid_template_rows; }
                if og.grid_col_start.is_some() { g.grid_col_start = og.grid_col_start; }
                if og.grid_col_end.is_some() { g.grid_col_end = og.grid_col_end; }
                if og.grid_row_start.is_some() { g.grid_row_start = og.grid_row_start; }
                if og.grid_row_end.is_some() { g.grid_row_end = og.grid_row_end; }
                if og.grid_auto_flow.is_some() { g.grid_auto_flow = og.grid_auto_flow; }
                if (og.flags & ColdGrid::HAS_AUTO_COLS) != 0 {
                    g.set_grid_auto_columns(Some(og.grid_auto_columns_raw));
                }
                if (og.flags & ColdGrid::HAS_AUTO_ROWS) != 0 {
                    g.set_grid_auto_rows(Some(og.grid_auto_rows_raw));
                }
            }
        }

        if let Some(ob) = other.cold_bg() {
            if !ob.is_empty() {
                let b = self.cold.make_mut_bg();
                if ob.attachment.is_some() { b.attachment = ob.attachment; }
                if ob.clip.is_some() { b.clip = ob.clip; }
                if ob.origin.is_some() { b.origin = ob.origin; }
                if ob.color_keyword.is_some() {
                    b.color_keyword = ob.color_keyword;
                    self.hot.flags.set_has_bg(false);
                }
                if let Some(px) = ob.position_x() { b.set_position_x(Some(px)); }
                if let Some(py) = ob.position_y() { b.set_position_y(Some(py)); }
                if ob.repeat.is_some() { b.repeat = ob.repeat; }
                if let Some(sz) = ob.size() { b.set_size(Some(sz)); }
                if ob.image_kind.is_some() {
                    b.image_kind = ob.image_kind;
                    b.linear_dir = ob.linear_dir;
                    b.angle_deg = ob.angle_deg;
                    b.radial_shape = ob.radial_shape;
                    b.radial_extent = ob.radial_extent;
                    b.set_grad_at_x(ob.grad_at_x());
                    b.set_grad_at_y(ob.grad_at_y());
                    if ob.image_kind == Some(BgImageKind::None) {
                        b.interp = None;
                    }
                    if ob.image_kind != Some(BgImageKind::Arbitrary)
                        && self.typo.strings_ref().is_some_and(|s| s.has(TextStrSlot::BgImageCustom))
                    {
                        self.typo.make_mut_with_strings().1.clear_slot(TextStrSlot::BgImageCustom);
                    }
                }
                if ob.interp.is_some() { b.interp = ob.interp; }
                if let Some(fc) = ob.from_color() { b.set_from_color(Some(fc)); }
                else if let Some(kw) = ob.from_color_keyword() { b.set_from_color_keyword(Some(kw)); }
                if ob.from_pos.is_some() { b.from_pos = ob.from_pos; }
                if ob.via_cleared() {
                    b.clear_via();
                } else if let Some(vc) = ob.via_color() {
                    b.set_via_color(Some(vc));
                } else if let Some(kw) = ob.via_color_keyword() {
                    b.set_via_color_keyword(Some(kw));
                }
                if ob.via_pos.is_some() { b.via_pos = ob.via_pos; }
                if let Some(tc) = ob.to_color() { b.set_to_color(Some(tc)); }
                else if let Some(kw) = ob.to_color_keyword() { b.set_to_color_keyword(Some(kw)); }
                if ob.to_pos.is_some() { b.to_pos = ob.to_pos; }
            }
        }

        if let Some(obo) = other.cold_border() {
            if !obo.is_empty() {
                let bo = self.cold.make_mut_border();
                for i in 0..4 {
                    if let Some(sc) = obo.side_color(i) {
                        bo.set_side_color(1u8 << i, sc);
                    } else if let Some(kw) = obo.side_color_keyword(i) {
                        bo.set_side_color_keyword(1u8 << i, kw);
                    }
                }
                if obo.border_color_keyword.is_some() {
                    bo.border_color_keyword = obo.border_color_keyword;
                    self.hot.flags.set_has_border_color(false);
                }
                if obo.border_style.is_some() { bo.border_style = obo.border_style; }
                if obo.divide_style.is_some() { bo.divide_style = obo.divide_style; }
                if obo.divide_color_keyword.is_some() { bo.divide_color_keyword = obo.divide_color_keyword; }
                if obo.divide_x_reverse { bo.divide_x_reverse = true; }
                if obo.divide_y_reverse { bo.divide_y_reverse = true; }
                if obo.outline_width.is_some() { bo.outline_width = obo.outline_width; }
                if obo.outline_color.is_some() { bo.outline_color = obo.outline_color; }
                if obo.outline_style.is_some() { bo.outline_style = obo.outline_style; }
                if obo.outline_offset.is_some() { bo.outline_offset = obo.outline_offset; }
            }
        }

        if let Some(oe) = other.cold_effects() {
            if !oe.is_empty() {
                let e = self.cold.make_mut_effects();
                if let Some(c) = oe.shadow_color() { e.set_shadow_color(Some(c)); }
                if oe.shadow_alpha_q != ColdEffects::ALPHA_UNSET { e.shadow_alpha_q = oe.shadow_alpha_q; }
                if other.shadow() == Some(ShadowPreset::Custom) { e.outer_shadow_custom = oe.outer_shadow_custom; }
                if let Some(p) = oe.inset_shadow() {
                    e.set_inset_shadow(Some(p));
                    if p == InsetShadowPreset::Custom { e.inset_shadow_custom = oe.inset_shadow_custom; }
                    if p == InsetShadowPreset::None { e.inset_shadow_alpha_q = ColdEffects::ALPHA_UNSET; }
                }
                if let Some(c) = oe.inset_shadow_color() { e.set_inset_shadow_color(Some(c)); }
                if oe.inset_shadow_alpha_q != ColdEffects::ALPHA_UNSET { e.inset_shadow_alpha_q = oe.inset_shadow_alpha_q; }
                if oe.ring_inset() { e.set_ring_inset(true); }
                if let Some(kw) = oe.ring_color_keyword() { e.set_ring_color_keyword(Some(kw)); }
                if oe.inset_ring_width_q != ColdEffects::WIDTH_UNSET { e.inset_ring_width_q = oe.inset_ring_width_q; }
                if let Some(c) = oe.inset_ring_color() { e.set_inset_ring_color(Some(c)); }
                if let Some(p) = oe.text_shadow() {
                    e.set_text_shadow(Some(p));
                    if p == TextShadowPreset::Custom { e.text_shadow_custom = oe.text_shadow_custom; }
                    if p == TextShadowPreset::None { e.text_shadow_alpha_q = ColdEffects::ALPHA_UNSET; }
                }
                if let Some(c) = oe.text_shadow_color() { e.set_text_shadow_color(Some(c)); }
                if oe.text_shadow_alpha_q != ColdEffects::ALPHA_UNSET { e.text_shadow_alpha_q = oe.text_shadow_alpha_q; }
                if let Some(m) = oe.mix_blend_mode() { e.set_mix_blend_mode(Some(m)); }
                if let Some(m) = oe.bg_blend_mode() { e.set_bg_blend_mode(Some(m)); }
                if let Some(c) = oe.mask_clip() { e.set_mask_clip(Some(c)); }
                if let Some(c) = oe.mask_composite() { e.set_mask_composite(Some(c)); }
                if let Some(m) = oe.mask_mode() { e.set_mask_mode(Some(m)); }
                if let Some(o) = oe.mask_origin() { e.set_mask_origin(Some(o)); }
                if let Some(r) = oe.mask_repeat() { e.set_mask_repeat(Some(r)); }
                if let Some(t) = oe.mask_type() { e.set_mask_type(Some(t)); }
                if let Some(sz) = oe.mask_size() { e.set_mask_size(Some(sz)); }
                if let Some(px) = oe.mask_position_x() { e.set_mask_position_x(Some(px)); }
                if let Some(py) = oe.mask_position_y() { e.set_mask_position_y(Some(py)); }
                if let Some(sh) = oe.mask_radial_shape() { e.set_mask_radial_shape(Some(sh)); }
                if let Some(ex) = oe.mask_radial_extent() { e.set_mask_radial_extent(Some(ex)); }
                if let Some(rx) = oe.mask_radial_at_x() { e.set_mask_radial_at_x(Some(rx)); }
                if let Some(ry) = oe.mask_radial_at_y() { e.set_mask_radial_at_y(Some(ry)); }
                if oe.mask_linear_angle_q != ColdEffects::ANGLE_UNSET { e.mask_linear_angle_q = oe.mask_linear_angle_q; }
                if oe.mask_conic_angle_q != ColdEffects::ANGLE_UNSET { e.mask_conic_angle_q = oe.mask_conic_angle_q; }
                let mut clear_custom_mask = false;
                if (oe.mask_flags & ColdEffects::MASK_NONE) != 0 {
                    e.mask_flags = ColdEffects::MASK_NONE;
                    clear_custom_mask = true;
                } else if (oe.mask_flags & ColdEffects::MASK_ARBITRARY) != 0 {
                    e.mask_flags = ColdEffects::MASK_ARBITRARY;
                } else if (oe.mask_flags & ColdEffects::MASK_GRADIENT_BITS) != 0 {
                    e.mask_flags = (e.mask_flags & !(ColdEffects::MASK_NONE | ColdEffects::MASK_ARBITRARY))
                        | (oe.mask_flags & ColdEffects::MASK_GRADIENT_BITS);
                    clear_custom_mask = true;
                    for layer in 0..7usize {
                        if (oe.mask_flags & (1u16 << layer)) != 0 {
                            let fbit = 1u16 << (layer * 2);
                            let tbit = 1u16 << (layer * 2 + 1);
                            if (oe.mask_stop_color_set & fbit) != 0 {
                                e.mask_from_color = oe.mask_from_color;
                                e.mask_stop_color_set |= fbit;
                            }
                            if (oe.mask_stop_color_set & tbit) != 0 {
                                e.mask_to_color = oe.mask_to_color;
                                e.mask_stop_color_set |= tbit;
                            }
                            if oe.mask_stop_pos[layer][0] != MaskStops::UNSET_POS {
                                e.mask_stop_pos[layer][0] = oe.mask_stop_pos[layer][0];
                                if (oe.mask_stop_units & fbit) != 0 { e.mask_stop_units |= fbit; } else { e.mask_stop_units &= !fbit; }
                            }
                            if oe.mask_stop_pos[layer][1] != MaskStops::UNSET_POS {
                                e.mask_stop_pos[layer][1] = oe.mask_stop_pos[layer][1];
                                if (oe.mask_stop_units & tbit) != 0 { e.mask_stop_units |= tbit; } else { e.mask_stop_units &= !tbit; }
                            }
                        }
                    }
                }
                if clear_custom_mask {
                    self.clear_text_str_slot(TextStrSlot::MaskImageCustom);
                }
            }
        }

        if let Some(ofi) = other.cold_filters() {
            if !ofi.is_empty() {
                let fi = self.cold.make_mut_filters();
                let mut clear_custom_filter = false;
                if ofi.filter_none() {
                    fi.set_filter_none();
                    clear_custom_filter = true;
                } else if (ofi.filter_flags & ColdFilters::HAS_ARBITRARY_FILTER) != 0 {
                    fi.set_filter_none();
                    fi.filter_flags = ColdFilters::HAS_ARBITRARY_FILTER;
                } else {
                    if let Some(b) = ofi.blur() { fi.set_blur(b); clear_custom_filter = true; }
                    else if ofi.blur_none() { fi.set_blur_none(); clear_custom_filter = true; }
                    if let Some(v) = ofi.brightness() { fi.set_brightness(v); clear_custom_filter = true; }
                    if let Some(v) = ofi.contrast() { fi.set_contrast(v); clear_custom_filter = true; }
                    if let Some(v) = ofi.grayscale() { fi.set_grayscale(v); clear_custom_filter = true; }
                    if let Some(v) = ofi.hue_rotate() { fi.set_hue_rotate(v); clear_custom_filter = true; }
                    if let Some(v) = ofi.invert() { fi.set_invert(v); clear_custom_filter = true; }
                    if let Some(v) = ofi.saturate() { fi.set_saturate(v); clear_custom_filter = true; }
                    if let Some(v) = ofi.sepia() { fi.set_sepia(v); clear_custom_filter = true; }
                    if let Some(p) = ofi.drop_shadow() {
                        fi.set_drop_shadow(Some(p));
                        if p == DropShadowPreset::Custom { fi.drop_shadow_custom = ofi.drop_shadow_custom; }
                        clear_custom_filter = true;
                    }
                    if let Some(c) = ofi.drop_shadow_color() { fi.set_drop_shadow_color(Some(c)); }
                    if ofi.drop_shadow_alpha_q != ColdFilters::ALPHA_UNSET {
                        fi.drop_shadow_alpha_q = ofi.drop_shadow_alpha_q;
                    }
                }
                if clear_custom_filter
                    && self.typo.strings_ref().is_some_and(|s| s.has(TextStrSlot::FilterCustom))
                {
                    self.typo.make_mut_with_strings().1.clear_slot(TextStrSlot::FilterCustom);
                }

                let mut clear_custom_backdrop = false;
                if ofi.backdrop_filter_none() {
                    fi.set_backdrop_filter_none();
                    clear_custom_backdrop = true;
                } else if (ofi.backdrop_flags & ColdFilters::HAS_ARBITRARY_BACKDROP) != 0 {
                    fi.set_backdrop_filter_none();
                    fi.backdrop_flags = ColdFilters::HAS_ARBITRARY_BACKDROP;
                } else {
                    if let Some(b) = ofi.backdrop_blur() { fi.set_backdrop_blur(b); clear_custom_backdrop = true; }
                    else if ofi.backdrop_blur_none() { fi.set_backdrop_blur_none(); clear_custom_backdrop = true; }
                    if let Some(v) = ofi.backdrop_brightness() { fi.set_backdrop_brightness(v); clear_custom_backdrop = true; }
                    if let Some(v) = ofi.backdrop_contrast() { fi.set_backdrop_contrast(v); clear_custom_backdrop = true; }
                    if let Some(v) = ofi.backdrop_grayscale() { fi.set_backdrop_grayscale(v); clear_custom_backdrop = true; }
                    if let Some(v) = ofi.backdrop_hue_rotate() { fi.set_backdrop_hue_rotate(v); clear_custom_backdrop = true; }
                    if let Some(v) = ofi.backdrop_invert() { fi.set_backdrop_invert(v); clear_custom_backdrop = true; }
                    if let Some(v) = ofi.backdrop_opacity() { fi.set_backdrop_opacity(v); clear_custom_backdrop = true; }
                    if let Some(v) = ofi.backdrop_saturate() { fi.set_backdrop_saturate(v); clear_custom_backdrop = true; }
                    if let Some(v) = ofi.backdrop_sepia() { fi.set_backdrop_sepia(v); clear_custom_backdrop = true; }
                }
                if clear_custom_backdrop {
                    self.clear_text_str_slot(TextStrSlot::BackdropFilterCustom);
                }
            }
        }

        if let Some(otr) = other.cold_transforms() {
            if !otr.is_empty() {
                let tr = self.cold.make_mut_transforms();
                // Section 10: Tables
                if let Some(bc) = otr.border_collapse() { tr.set_border_collapse(Some(bc)); }
                if let Some(tl) = otr.table_layout() { tr.set_table_layout(Some(tl)); }
                if let Some(cs) = otr.caption_side() { tr.set_caption_side(Some(cs)); }
                if let Some(sx) = otr.border_spacing_x() { tr.set_border_spacing_x(sx); }
                if let Some(sy) = otr.border_spacing_y() { tr.set_border_spacing_y(sy); }
                // Section 12: Transforms & Zoom
                if let Some(bv) = otr.backface_visibility() { tr.set_backface_visibility(Some(bv)); }
                if let Some(ts) = otr.transform_style() { tr.set_transform_style(Some(ts)); }
                if otr.perspective_none() { tr.set_perspective_none(); }
                else if let Some(p) = otr.perspective() { tr.set_perspective(p); }
                if let Some(px) = otr.perspective_origin_x() { tr.set_perspective_origin_x(px); }
                if let Some(py) = otr.perspective_origin_y() { tr.set_perspective_origin_y(py); }
                if otr.rotate_none() { tr.set_rotate_none(); }
                else if let Some(r) = otr.rotate() { tr.set_rotate(r); }
                if otr.scale_none() {
                    tr.set_scale_none();
                } else {
                    if let Some(sx) = otr.scale_x() { tr.set_scale_x(sx); }
                    if let Some(sy) = otr.scale_y() { tr.set_scale_y(sy); }
                    if let Some(sz) = otr.scale_z() { tr.set_scale_z(sz); }
                    if otr.scale_3d() { tr.set_scale_3d(); }
                }
                if otr.translate_none() {
                    tr.set_translate_none();
                } else {
                    if let Some(tx) = otr.translate_x() { tr.set_translate_x(tx); }
                    if let Some(ty) = otr.translate_y() { tr.set_translate_y(ty); }
                    if let Some(tz) = otr.translate_z() { tr.set_translate_z(tz); }
                    if otr.translate_3d() { tr.set_translate_3d(); }
                }
                let other_sets_origin_xy = otr.origin_x().is_some() || otr.origin_y().is_some();
                if let Some(ox) = otr.origin_x() { tr.set_origin_x(ox); }
                if let Some(oy) = otr.origin_y() { tr.set_origin_y(oy); }
                if let Some(oz) = otr.origin_z() {
                    tr.set_origin_z(oz);
                } else if other_sets_origin_xy {
                    tr.clear_origin_z();
                }
                if otr.zoom_normal() { tr.set_zoom_normal(); }
                else if let Some(z) = otr.zoom() { tr.set_zoom(z); }

                let mut clear_custom_transform = false;
                if otr.transform_none() {
                    tr.set_transform_none();
                    clear_custom_transform = true;
                } else if (otr.flags2 & ColdTransforms::HAS_ARBITRARY_TRANSFORM) != 0 {
                    tr.set_transform_none();
                    tr.flags &= !ColdTransforms::TRANSFORM_NONE;
                    tr.flags2 |= ColdTransforms::HAS_ARBITRARY_TRANSFORM;
                } else {
                    if let Some(rx) = otr.rotate_x() { tr.set_rotate_x(rx); clear_custom_transform = true; }
                    if let Some(ry) = otr.rotate_y() { tr.set_rotate_y(ry); clear_custom_transform = true; }
                    if let Some(rz) = otr.rotate_z() { tr.set_rotate_z(rz); clear_custom_transform = true; }
                    if let Some(kx) = otr.skew_x() { tr.set_skew_x(kx); clear_custom_transform = true; }
                    if let Some(ky) = otr.skew_y() { tr.set_skew_y(ky); clear_custom_transform = true; }
                    if otr.transform_gpu() { tr.set_transform_gpu(); clear_custom_transform = true; }
                    else if otr.transform_cpu() { tr.set_transform_cpu(); clear_custom_transform = true; }
                }
                if clear_custom_transform {
                    self.clear_text_str_slot(TextStrSlot::TransformCustom);
                }
            }
        }

        if let Some(om) = other.cold_motion() {
            if !om.is_empty() {
                let m = self.cold.make_mut_motion();
                if let Some(tp) = om.transition_property() {
                    m.set_transition_property(Some(tp));
                    if tp != TransitionProperty::Custom {
                        self.clear_text_str_slot(TextStrSlot::TransitionPropertyCustom);
                    }
                }
                if let Some(tb) = om.transition_behavior() {
                    self.cold.make_mut_motion().set_transition_behavior(Some(tb));
                }
                if let Some(ms) = om.duration_ms() {
                    self.cold.make_mut_motion().set_duration_ms(ms);
                    self.clear_text_str_slot(TextStrSlot::DurationCustom);
                } else if om.duration_initial() {
                    self.cold.make_mut_motion().set_duration_initial();
                    self.clear_text_str_slot(TextStrSlot::DurationCustom);
                } else if om.duration_is_custom() {
                    self.cold.make_mut_motion().set_duration_custom();
                }
                if let Some(ms) = om.delay_ms() {
                    self.cold.make_mut_motion().set_delay_ms(ms);
                    self.clear_text_str_slot(TextStrSlot::DelayCustom);
                } else if om.delay_is_custom() {
                    self.cold.make_mut_motion().set_delay_custom();
                }
                if let Some(tt) = om.timing() {
                    match tt {
                        TransitionTiming::CubicBezier => {
                            let m = self.cold.make_mut_motion();
                            m.set_timing_bezier_p1(om.bezier[0], om.bezier[1]);
                            m.set_timing_bezier_p2(om.bezier[2], om.bezier[3]);
                            self.clear_text_str_slot(TextStrSlot::EaseCustom);
                        }
                        TransitionTiming::Steps => {
                            if let Some((cnt, pos)) = om.timing_steps() {
                                self.cold.make_mut_motion().set_timing_steps(cnt, pos);
                            }
                            self.clear_text_str_slot(TextStrSlot::EaseCustom);
                        }
                        other_tt => {
                            self.cold.make_mut_motion().set_timing(Some(other_tt));
                            if other_tt != TransitionTiming::Custom {
                                self.clear_text_str_slot(TextStrSlot::EaseCustom);
                            }
                        }
                    }
                }
                if let Some(anim) = om.animation() {
                    self.cold.make_mut_motion().set_animation(Some(anim));
                    if anim != AnimationPreset::Custom {
                        self.clear_text_str_slot(TextStrSlot::AnimationCustom);
                    }
                }
                if let Some(fill) = om.fill() {
                    self.cold.make_mut_motion().set_fill(Some(fill));
                }
                if let Some(stroke) = om.stroke() {
                    self.cold.make_mut_motion().set_stroke(Some(stroke));
                }
                if let Some(sw) = om.stroke_width() {
                    self.cold
                        .make_mut_motion()
                        .set_stroke_width(sw, om.stroke_width_is_px());
                }
                if let Some(fca) = om.forced_color_adjust() {
                    self.cold
                        .make_mut_motion()
                        .set_forced_color_adjust(Some(fca));
                }
                if let Some(sr) = om.sr_only_opt() {
                    self.cold.make_mut_motion().set_sr_only(Some(sr));
                }
            }
        }

        if let Some(oia) = other.cold_interactivity() {
            if !oia.is_empty() {
                if let Some(ac) = oia.accent_color() {
                    self.cold.make_mut_interactivity().set_accent_color(Some(ac));
                    if ac != AccentColor::Custom {
                        self.clear_text_str_slot(TextStrSlot::AccentColorCustom);
                    }
                }
                if let Some(ap) = oia.appearance() {
                    self.cold.make_mut_interactivity().set_appearance(Some(ap));
                }
                if let Some(cc) = oia.caret_color() {
                    self.cold.make_mut_interactivity().set_caret_color(Some(cc));
                    if cc != CaretColor::Custom {
                        self.clear_text_str_slot(TextStrSlot::CaretColorCustom);
                    }
                }
                if let Some(cs) = oia.color_scheme() {
                    self.cold.make_mut_interactivity().set_color_scheme(Some(cs));
                }
                if let Some(cur) = oia.cursor() {
                    self.cold.make_mut_interactivity().set_cursor(Some(cur));
                    if cur != Cursor::Custom {
                        self.clear_text_str_slot(TextStrSlot::CursorCustom);
                    }
                }
                if let Some(fs) = oia.field_sizing() {
                    self.cold.make_mut_interactivity().set_field_sizing(Some(fs));
                }
                if let Some(pe) = oia.pointer_events() {
                    self.cold.make_mut_interactivity().set_pointer_events(Some(pe));
                }
                if let Some(r) = oia.resize() {
                    self.cold.make_mut_interactivity().set_resize(Some(r));
                }
                if let Some(sb) = oia.scroll_behavior() {
                    self.cold.make_mut_interactivity().set_scroll_behavior(Some(sb));
                }
                if let Some(thumb) = oia.scrollbar_thumb() {
                    if thumb == ScrollbarColorPart::Auto && oia.scrollbar_track().is_none() {
                        self.cold.make_mut_interactivity().set_scrollbar_color_auto();
                        self.clear_text_str_slot(TextStrSlot::ScrollbarColorCustom);
                    } else if thumb == ScrollbarColorPart::Custom {
                        let ia = self.cold.make_mut_interactivity();
                        ia.set_scrollbar_thumb(Some(ScrollbarColorPart::Custom));
                        ia.set_scrollbar_track(None);
                    } else {
                        self.cold.make_mut_interactivity().set_scrollbar_thumb(Some(thumb));
                        self.clear_text_str_slot(TextStrSlot::ScrollbarColorCustom);
                    }
                }
                if let Some(track) = oia.scrollbar_track() {
                    let ia = self.cold.make_mut_interactivity();
                    if ia.scrollbar_thumb() == Some(ScrollbarColorPart::Custom)
                        || ia.scrollbar_thumb() == Some(ScrollbarColorPart::Auto)
                    {
                        ia.set_scrollbar_thumb(None);
                    }
                    ia.set_scrollbar_track(Some(track));
                    self.clear_text_str_slot(TextStrSlot::ScrollbarColorCustom);
                }
                if let Some(sw) = oia.scrollbar_width() {
                    self.cold.make_mut_interactivity().set_scrollbar_width(Some(sw));
                }
                if let Some(sg) = oia.scrollbar_gutter() {
                    self.cold.make_mut_interactivity().set_scrollbar_gutter(Some(sg));
                }
                for (idx, px) in oia.scroll_margin_px().into_iter().enumerate() {
                    if let Some(px) = px {
                        self.cold.make_mut_interactivity().set_scroll_margin(1u8 << idx, px);
                    }
                }
                for (idx, px) in oia.scroll_padding_px().into_iter().enumerate() {
                    if let Some(px) = px {
                        self.cold.make_mut_interactivity().set_scroll_padding(1u8 << idx, px);
                    }
                }
                if let Some(a) = oia.scroll_snap_align() {
                    self.cold.make_mut_interactivity().set_scroll_snap_align(Some(a));
                }
                if let Some(s) = oia.scroll_snap_stop() {
                    self.cold.make_mut_interactivity().set_scroll_snap_stop(Some(s));
                }
                if let Some(t) = oia.scroll_snap_type() {
                    self.cold.make_mut_interactivity().set_scroll_snap_type(Some(t));
                }
                if let Some(st) = oia.scroll_snap_strictness() {
                    self.cold.make_mut_interactivity().set_scroll_snap_strictness(Some(st));
                }
                let ta = oia.touch_action();
                if !ta.is_empty() {
                    self.cold.make_mut_interactivity().apply_touch_action(ta);
                }
                if let Some(us) = oia.user_select() {
                    self.cold.make_mut_interactivity().set_user_select(Some(us));
                }
                if let Some(wc) = oia.will_change() {
                    self.cold.make_mut_interactivity().set_will_change(Some(wc));
                    if wc != WillChange::Custom {
                        self.clear_text_str_slot(TextStrSlot::WillChangeCustom);
                    }
                }
            }
        }

        if let Some(ot) = other.typo() {
            let t = self.typo.make_mut();
            if ot.font_weight_custom.is_some() { t.font_weight_custom = ot.font_weight_custom; }
            if ot.font_smoothing.is_some() { t.font_smoothing = ot.font_smoothing; }
            if ot.font_stretch.is_some() { t.font_stretch = ot.font_stretch; }
            if !ot.font_variant_numeric.is_empty() {
                t.font_variant_numeric = t.font_variant_numeric.merge(ot.font_variant_numeric);
            }
            if ot.letter_spacing.is_some() { t.letter_spacing = ot.letter_spacing; }
            if ot.line_clamp.is_some() { t.line_clamp = ot.line_clamp; }
            if ot.list_style_type.is_some() { t.list_style_type = ot.list_style_type; }
            if ot.list_style_position.is_some() { t.list_style_position = ot.list_style_position; }
            if ot.list_style_image.is_some() { t.list_style_image = ot.list_style_image; }
            if ot.text_color_keyword.is_some() {
                t.text_color_keyword = ot.text_color_keyword;
                self.hot.flags.set_has_text_color(false);
            }
            if !ot.decoration_line.is_empty() {
                t.decoration_line = t.decoration_line.apply(ot.decoration_line);
            }
            if ot.decoration_color.is_some() { t.decoration_color = ot.decoration_color; }
            if ot.decoration_style.is_some() { t.decoration_style = ot.decoration_style; }
            if ot.decoration_thickness.is_some() { t.decoration_thickness = ot.decoration_thickness; }
            if ot.underline_offset.is_some() { t.underline_offset = ot.underline_offset; }
            if ot.text_transform.is_some() { t.text_transform = ot.text_transform; }
            if let Some(to) = ot.text_overflow {
                t.text_overflow = Some(to);
                if to == TextOverflow::Clip {
                    self.hot.flags.set_truncate(false);
                }
            }
            if ot.text_wrap.is_some() { t.text_wrap = ot.text_wrap; }
            if ot.text_indent.is_some() { t.text_indent = ot.text_indent; }
            if ot.tab_size.is_some() { t.tab_size = ot.tab_size; }
            if ot.vertical_align.is_some() { t.vertical_align = ot.vertical_align; }
            if ot.word_break.is_some() { t.word_break = ot.word_break; }
            if ot.overflow_wrap.is_some() { t.overflow_wrap = ot.overflow_wrap; }
            if ot.hyphens.is_some() { t.hyphens = ot.hyphens; }
            if ot.content.is_some() { t.content = ot.content; }
        }

        if let Some(os) = other.text_strings() {
            if !os.is_empty() {
                let (_, s) = self.typo.make_mut_with_strings();
                for slot in TextStrSlot::ALL {
                    if let Some(val) = os.get(slot) {
                        s.set(slot, val);
                        if slot == TextStrSlot::FontFamilyCustom {
                            self.hot.flags.set_font_family(None);
                        }
                    }
                }
            }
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

    /// Resolves responsive breakpoints (`base -> sm -> md -> lg -> xl -> 2xl`).
    pub fn resolve_for_width(&self, viewport_width: f32) -> ResolvedStyle {
        if !has_context_variants(self.variants.as_slice(), true, false, false) {
            return self.clone();
        }
        resolve_into_owned_storage(
            self.hot,
            self.cold.clone(),
            self.typo.clone(),
            self.variants.as_slice(),
            Some(viewport_width),
            None,
            None,
        )
    }

    /// Resolves `dark:` overrides according to `is_dark`.
    pub fn resolve_dark(&self, is_dark: bool) -> ResolvedStyle {
        if !has_context_variants(self.variants.as_slice(), false, true, false) {
            return self.clone();
        }
        resolve_into_owned_storage(
            self.hot,
            self.cold.clone(),
            self.typo.clone(),
            self.variants.as_slice(),
            None,
            Some(is_dark),
            None,
        )
    }

    /// Resolves both responsive breakpoints and `dark:` overrides in one pass.
    pub fn resolve(&self, viewport_width: f32, is_dark: bool) -> ResolvedStyle {
        if !has_context_variants(self.variants.as_slice(), true, true, false) {
            return self.clone();
        }
        resolve_into_owned_storage(
            self.hot,
            self.cold.clone(),
            self.typo.clone(),
            self.variants.as_slice(),
            Some(viewport_width),
            Some(is_dark),
            None,
        )
    }

    /// Resolves responsive breakpoints, `dark:` mode, and active interactive states
    /// (`hover`, `focus`, `focus-visible`, `active`, `disabled`) across all 15 Tailwind sections.
    pub fn resolve_with_states(
        &self,
        viewport_width: f32,
        is_dark: bool,
        active_states: VariantKey,
    ) -> ResolvedStyle {
        if !has_context_variants(self.variants.as_slice(), true, true, true) {
            return self.clone();
        }
        resolve_into_owned_storage(
            self.hot,
            self.cold.clone(),
            self.typo.clone(),
            self.variants.as_slice(),
            Some(viewport_width),
            Some(is_dark),
            Some(active_states),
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
    #[inline] pub fn margin_auto_mask(&self) -> u8 { self.as_style_ref().margin_auto_mask() }
    #[inline] pub fn margin_x_auto(&self) -> bool { self.as_style_ref().margin_x_auto() }
    #[inline] pub fn margin_y_auto(&self) -> bool { self.as_style_ref().margin_y_auto() }
    #[inline] pub fn get_space_x(&self) -> Option<f32> { self.as_style_ref().space_x() }
    #[inline] pub fn get_space_y(&self) -> Option<f32> { self.as_style_ref().space_y() }
    #[inline] pub fn get_gap_x(&self) -> Option<f32> { self.as_style_ref().gap_x() }
    #[inline] pub fn get_gap_y(&self) -> Option<f32> { self.as_style_ref().gap_y() }
    #[inline] pub fn width(&self) -> Option<IssLength> { self.as_style_ref().width() }
    #[inline] pub fn height(&self) -> Option<IssLength> { self.as_style_ref().height() }
    #[inline] pub fn min_width(&self) -> Option<IssLength> { self.as_style_ref().min_width() }
    #[inline] pub fn max_width(&self) -> Option<IssLength> { self.as_style_ref().max_width() }
    #[inline] pub fn min_height(&self) -> Option<IssLength> { self.as_style_ref().min_height() }
    #[inline] pub fn max_height(&self) -> Option<IssLength> { self.as_style_ref().max_height() }
    #[inline] pub fn get_inline_size(&self) -> Option<IssLength> { self.as_style_ref().inline_size() }
    #[inline] pub fn get_min_inline_size(&self) -> Option<IssLength> { self.as_style_ref().min_inline_size() }
    #[inline] pub fn get_max_inline_size(&self) -> Option<IssLength> { self.as_style_ref().max_inline_size() }
    #[inline] pub fn get_block_size(&self) -> Option<IssLength> { self.as_style_ref().block_size() }
    #[inline] pub fn get_min_block_size(&self) -> Option<IssLength> { self.as_style_ref().min_block_size() }
    #[inline] pub fn get_max_block_size(&self) -> Option<IssLength> { self.as_style_ref().max_block_size() }
    #[inline] pub fn effective_width(&self) -> Option<IssLength> { self.as_style_ref().effective_width() }
    #[inline] pub fn effective_height(&self) -> Option<IssLength> { self.as_style_ref().effective_height() }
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
    #[inline] pub fn get_font_family_custom(&self) -> Option<&str> { self.typo.strings_ref().and_then(|s| s.get(TextStrSlot::FontFamilyCustom)) }
    #[inline] pub fn get_font_feature_settings(&self) -> Option<&str> { self.typo.strings_ref().and_then(|s| s.get(TextStrSlot::FontFeatureSettings)) }
    #[inline] pub fn get_list_style_type_custom(&self) -> Option<&str> { self.typo.strings_ref().and_then(|s| s.get(TextStrSlot::ListStyleTypeCustom)) }
    #[inline] pub fn get_list_style_image_custom(&self) -> Option<&str> { self.typo.strings_ref().and_then(|s| s.get(TextStrSlot::ListStyleImage)) }
    #[inline] pub fn get_content_str(&self) -> Option<&str> {
        if matches!(self.typo.as_ref().and_then(|t| t.content), Some(ContentValue::Text)) {
            Some(self.typo.strings_ref().and_then(|s| s.get(TextStrSlot::Content)).unwrap_or(""))
        } else {
            None
        }
    }
    #[inline] pub fn get_font_style(&self) -> Option<FontStyle> { self.as_style_ref().font_style() }
    #[inline] pub fn get_font_smoothing(&self) -> Option<FontSmoothing> { self.as_style_ref().font_smoothing() }
    #[inline] pub fn get_font_stretch(&self) -> Option<FontStretch> { self.as_style_ref().font_stretch() }
    #[inline] pub fn get_font_variant_numeric(&self) -> FontVariantNumeric { self.as_style_ref().font_variant_numeric() }
    #[inline] pub fn get_letter_spacing(&self) -> Option<LetterSpacing> { self.as_style_ref().letter_spacing() }
    #[inline] pub fn get_line_clamp(&self) -> Option<LineClamp> { self.as_style_ref().line_clamp() }
    #[inline] pub fn get_list_style_type(&self) -> Option<ListStyleType> { self.as_style_ref().list_style_type() }
    #[inline] pub fn get_list_style_position(&self) -> Option<ListStylePosition> { self.as_style_ref().list_style_position() }
    #[inline] pub fn get_list_style_image(&self) -> Option<ListStyleImage> { self.as_style_ref().list_style_image() }
    #[inline] pub fn get_text_color(&self) -> Option<IssColor> { self.as_style_ref().text_color() }
    #[inline] pub fn text_align(&self) -> Option<TextAlign> { self.as_style_ref().text_align() }
    #[inline] pub fn get_decoration_line(&self) -> TextDecorationLine { self.as_style_ref().decoration_line() }
    #[inline] pub fn get_decoration_color(&self) -> Option<DecorationColor> { self.as_style_ref().decoration_color() }
    #[inline] pub fn get_decoration_style(&self) -> Option<TextDecorationStyle> { self.as_style_ref().decoration_style() }
    #[inline] pub fn get_decoration_thickness(&self) -> Option<TextDecorationThickness> { self.as_style_ref().decoration_thickness() }
    #[inline] pub fn get_underline_offset(&self) -> Option<TextUnderlineOffset> { self.as_style_ref().underline_offset() }
    #[inline] pub fn get_text_transform(&self) -> Option<TextTransform> { self.as_style_ref().text_transform() }
    #[inline] pub fn get_text_overflow(&self) -> Option<TextOverflow> { self.as_style_ref().text_overflow() }
    #[inline] pub fn get_text_wrap(&self) -> Option<TextWrap> { self.as_style_ref().text_wrap() }
    #[inline] pub fn get_text_indent(&self) -> Option<f32> { self.as_style_ref().text_indent() }
    #[inline] pub fn get_tab_size(&self) -> Option<u8> { self.as_style_ref().tab_size() }
    #[inline] pub fn get_vertical_align(&self) -> Option<VerticalAlign> { self.as_style_ref().vertical_align() }
    #[inline] pub fn get_white_space(&self) -> Option<WhiteSpace> { self.as_style_ref().white_space() }
    #[inline] pub fn is_whitespace_nowrap(&self) -> bool { self.as_style_ref().whitespace_nowrap() }
    #[inline] pub fn is_truncate(&self) -> bool { self.as_style_ref().truncate() }
    #[inline] pub fn get_word_break(&self) -> Option<WordBreak> { self.as_style_ref().word_break() }
    #[inline] pub fn get_overflow_wrap(&self) -> Option<OverflowWrap> { self.as_style_ref().overflow_wrap() }
    #[inline] pub fn get_hyphens(&self) -> Option<Hyphens> { self.as_style_ref().hyphens() }
    #[inline] pub fn get_content_value(&self) -> Option<ContentValue> { self.as_style_ref().content_value() }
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
    #[inline] pub fn focus_visible_state(&self) -> StateStyle { self.as_style_ref().focus_visible_state() }
    #[inline] pub fn disabled_state(&self) -> StateStyle { self.as_style_ref().disabled_state() }
    #[inline] pub fn resolved_bg(&self, state: Option<&StateStyle>) -> Option<IssColor> { self.as_style_ref().resolved_bg(state) }
    #[inline] pub fn resolved_text_color(&self, state: Option<&StateStyle>) -> Option<IssColor> { self.as_style_ref().resolved_text_color(state) }
    #[inline] pub fn resolved_border_color(&self, state: Option<&StateStyle>) -> Option<IssColor> { self.as_style_ref().resolved_border_color(state) }
    #[inline] pub fn resolved_ring_color(&self, state: Option<&StateStyle>) -> IssColor { self.as_style_ref().resolved_ring_color(state) }
    #[inline] pub fn resolved_divide_color(&self) -> IssColor { self.as_style_ref().resolved_divide_color() }
    #[inline] pub fn get_border_collapse(&self) -> Option<BorderCollapse> { self.as_style_ref().border_collapse() }
    #[inline] pub fn get_border_spacing_x(&self) -> Option<f32> { self.as_style_ref().border_spacing_x() }
    #[inline] pub fn get_border_spacing_y(&self) -> Option<f32> { self.as_style_ref().border_spacing_y() }
    #[inline] pub fn get_table_layout(&self) -> Option<TableLayout> { self.as_style_ref().table_layout() }
    #[inline] pub fn get_caption_side(&self) -> Option<CaptionSide> { self.as_style_ref().caption_side() }
    #[inline] pub fn get_backface_visibility(&self) -> Option<BackfaceVisibility> { self.as_style_ref().backface_visibility() }
    #[inline] pub fn get_perspective(&self) -> Option<f32> { self.as_style_ref().perspective() }
    #[inline] pub fn get_rotate(&self) -> Option<f32> { self.as_style_ref().rotate() }
    #[inline] pub fn get_rotate_x(&self) -> Option<f32> { self.as_style_ref().rotate_x() }
    #[inline] pub fn get_rotate_y(&self) -> Option<f32> { self.as_style_ref().rotate_y() }
    #[inline] pub fn get_rotate_z(&self) -> Option<f32> { self.as_style_ref().rotate_z() }
    #[inline] pub fn get_scale_x(&self) -> Option<f32> { self.as_style_ref().scale_x() }
    #[inline] pub fn get_scale_y(&self) -> Option<f32> { self.as_style_ref().scale_y() }
    #[inline] pub fn get_scale_z(&self) -> Option<f32> { self.as_style_ref().scale_z() }
    #[inline] pub fn get_skew_x(&self) -> Option<f32> { self.as_style_ref().skew_x() }
    #[inline] pub fn get_skew_y(&self) -> Option<f32> { self.as_style_ref().skew_y() }
    #[inline] pub fn get_transform_style(&self) -> Option<TransformStyle> { self.as_style_ref().transform_style() }
    #[inline] pub fn get_translate_x(&self) -> Option<BgCoord> { self.as_style_ref().translate_x() }
    #[inline] pub fn get_translate_y(&self) -> Option<BgCoord> { self.as_style_ref().translate_y() }
    #[inline] pub fn get_translate_z(&self) -> Option<f32> { self.as_style_ref().translate_z() }
    #[inline] pub fn get_zoom(&self) -> Option<f32> { self.as_style_ref().zoom() }
    #[inline] pub fn get_transition_property(&self) -> Option<TransitionProperty> { self.as_style_ref().transition_property() }
    #[inline] pub fn get_transition_behavior(&self) -> Option<TransitionBehavior> { self.as_style_ref().transition_behavior() }
    #[inline] pub fn get_transition_duration_ms(&self) -> Option<f32> { self.as_style_ref().transition_duration_ms() }
    #[inline] pub fn get_transition_delay_ms(&self) -> Option<f32> { self.as_style_ref().transition_delay_ms() }
    #[inline] pub fn get_transition_timing(&self) -> Option<TransitionTiming> { self.as_style_ref().transition_timing() }
    #[inline] pub fn get_transition_bezier(&self) -> Option<[f32; 4]> { self.as_style_ref().transition_bezier() }
    #[inline] pub fn get_transition_steps(&self) -> Option<(u16, StepPosition)> { self.as_style_ref().transition_steps() }
    #[inline] pub fn get_animation(&self) -> Option<AnimationPreset> { self.as_style_ref().animation() }
    #[inline] pub fn get_svg_fill(&self) -> Option<SvgPaint> { self.as_style_ref().svg_fill() }
    #[inline] pub fn get_svg_stroke(&self) -> Option<SvgPaint> { self.as_style_ref().svg_stroke() }
    #[inline] pub fn get_svg_stroke_width(&self) -> Option<f32> { self.as_style_ref().svg_stroke_width() }
    #[inline] pub fn get_forced_color_adjust(&self) -> Option<ForcedColorAdjust> { self.as_style_ref().forced_color_adjust() }
    #[inline] pub fn is_sr_only(&self) -> bool { self.as_style_ref().is_sr_only() }
    #[inline] pub fn is_not_sr_only(&self) -> bool { self.as_style_ref().is_not_sr_only() }
    #[inline] pub fn get_accent_color(&self) -> Option<AccentColor> { self.as_style_ref().accent_color() }
    #[inline] pub fn get_appearance(&self) -> Option<Appearance> { self.as_style_ref().appearance() }
    #[inline] pub fn get_caret_color(&self) -> Option<CaretColor> { self.as_style_ref().caret_color() }
    #[inline] pub fn get_color_scheme(&self) -> Option<ColorScheme> { self.as_style_ref().color_scheme() }
    #[inline] pub fn get_cursor(&self) -> Option<Cursor> { self.as_style_ref().cursor() }
    #[inline] pub fn get_field_sizing(&self) -> Option<FieldSizing> { self.as_style_ref().field_sizing() }
    #[inline] pub fn get_pointer_events(&self) -> Option<PointerEvents> { self.as_style_ref().pointer_events() }
    #[inline] pub fn get_resize(&self) -> Option<Resize> { self.as_style_ref().resize() }
    #[inline] pub fn get_scroll_behavior(&self) -> Option<ScrollBehavior> { self.as_style_ref().scroll_behavior() }
    #[inline] pub fn get_scrollbar_thumb(&self) -> Option<ScrollbarColorPart> { self.as_style_ref().scrollbar_thumb() }
    #[inline] pub fn get_scrollbar_track(&self) -> Option<ScrollbarColorPart> { self.as_style_ref().scrollbar_track() }
    #[inline] pub fn get_scrollbar_width(&self) -> Option<ScrollbarWidth> { self.as_style_ref().scrollbar_width() }
    #[inline] pub fn get_scrollbar_gutter(&self) -> Option<ScrollbarGutter> { self.as_style_ref().scrollbar_gutter() }
    #[inline] pub fn get_scroll_margin(&self) -> [Option<f32>; 4] { self.as_style_ref().scroll_margin() }
    #[inline] pub fn get_scroll_padding(&self) -> [Option<f32>; 4] { self.as_style_ref().scroll_padding() }
    #[inline] pub fn get_scroll_snap_align(&self) -> Option<ScrollSnapAlign> { self.as_style_ref().scroll_snap_align() }
    #[inline] pub fn get_scroll_snap_stop(&self) -> Option<ScrollSnapStop> { self.as_style_ref().scroll_snap_stop() }
    #[inline] pub fn get_scroll_snap_type(&self) -> Option<ScrollSnapType> { self.as_style_ref().scroll_snap_type() }
    #[inline] pub fn get_scroll_snap_strictness(&self) -> Option<ScrollSnapStrictness> { self.as_style_ref().scroll_snap_strictness() }
    #[inline] pub fn get_touch_action(&self) -> TouchAction { self.as_style_ref().touch_action() }
    #[inline] pub fn get_user_select(&self) -> Option<UserSelect> { self.as_style_ref().user_select() }
    #[inline] pub fn get_will_change(&self) -> Option<WillChange> { self.as_style_ref().will_change() }
}

// Ladybird-style hard compile-time memory-budget assertions.
const _: () = assert!(core::mem::size_of::<TwStyle>() == 8);
const _: () = assert!(core::mem::size_of::<OptF32>() == 4);
const _: () = assert!(core::mem::size_of::<StyleFlags>() == 12);
const _: () = assert!(StyleFlags::FREE_BITS >= 20);
const _: () = assert!(core::mem::size_of::<FeatureFlags>() == 4);
const _: () = assert!(core::mem::size_of::<IssLength>() == 8);
const _: () = assert!(core::mem::size_of::<Option<IssLength>>() == 8);
const _: () = assert!(core::mem::size_of::<StyleOp>() <= 16);
const _: () = assert!(core::mem::size_of::<HotStyle>() <= 128);
const _: () = assert!(core::mem::size_of::<ColdStorage>() == 16);
const _: () = assert!(core::mem::size_of::<ColdLayout>() <= 256);
const _: () = assert!(core::mem::size_of::<ColdGrid>() <= 208);
const _: () = assert!(core::mem::size_of::<ColdBackground>() <= 72);
const _: () = assert!(core::mem::size_of::<ColdBorderOutline>() <= 40);
const _: () = assert!(core::mem::size_of::<ColdEffects>() <= 128);
const _: () = assert!(core::mem::size_of::<ColdFilters>() <= 64);
const _: () = assert!(core::mem::size_of::<ColdTransforms>() <= 64);
const _: () = assert!(core::mem::size_of::<ColdMotionSvg>() <= 40);
const _: () = assert!(core::mem::size_of::<ColdInteractivity>() <= 40);
const _: () = assert!(core::mem::size_of::<ColdTextStrings>() <= 160);
const _: () = assert!(core::mem::size_of::<IssStyle>() <= 192);
