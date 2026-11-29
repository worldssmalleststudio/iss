//! Core style data types produced by `parse_classes` and `tw!(...)`.

use crate::color::IssColor;
use crate::palette;

/// Sizing value for width/height/flex-basis utilities.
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
pub enum FlexDirection {
    Row,
    RowReverse,
    Col,
    ColReverse,
}

/// Flex line wrapping (`flex-nowrap`, `flex-wrap`, `flex-wrap-reverse`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlexWrap {
    Nowrap,
    Wrap,
    WrapReverse,
}

/// Cross-axis alignment (`items-*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignItems {
    Start,
    End,
    Center,
    Baseline,
    Stretch,
}

/// Per-item cross-axis alignment (`self-*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignSelf {
    Auto,
    Start,
    End,
    Center,
    Stretch,
    Baseline,
}

/// Multi-line / 2D cross-axis track distribution (`content-*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignContent {
    Normal,
    Center,
    Start,
    End,
    Between,
    Around,
    Evenly,
    Stretch,
    Baseline,
}

/// Main-axis / inline track justification (`justify-*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JustifyContent {
    Normal,
    Start,
    End,
    Center,
    Between,
    Around,
    Evenly,
    Stretch,
}

/// Inline-axis item alignment inside grid cells (`justify-items-*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JustifyItems {
    Start,
    End,
    Center,
    Stretch,
    Normal,
}

/// Per-item inline-axis alignment inside a grid cell (`justify-self-*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JustifySelf {
    Auto,
    Start,
    End,
    Center,
    Stretch,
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
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompactGridTrack {
    tag_a: u8,
    tag_b: u8,
    val_a: f32,
    val_b: f32,
}

impl CompactGridTrack {
    const AUTO: Self = Self {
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

    const fn from_track(t: GridTrack) -> Self {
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

    const fn to_track(self) -> GridTrack {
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
pub enum FontWeight {
    Normal,
    Medium,
    Semibold,
    Bold,
}

/// Font family (`font-sans`, `font-mono`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontFamily {
    Sans,
    Mono,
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
pub enum TextAlign {
    Left,
    Center,
    Right,
}

/// Overflow behavior (`overflow-visible`, `overflow-hidden`, `overflow-clip`, `overflow-auto`, `overflow-scroll`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overflow {
    Visible,
    Hidden,
    Clip,
    Auto,
    Scroll,
}

/// Overscroll behavior (`overscroll-auto`, `overscroll-contain`, `overscroll-none`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverscrollBehavior {
    Auto,
    Contain,
    None,
}

/// CSS box-sizing model (`box-border`, `box-content`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxSizing {
    Border,
    Content,
}

/// CSS display mode (`block`, `inline-block`, `inline`, `flex`, `inline-flex`, `grid`, `inline-grid`, `contents`, `hidden`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    Block,
    InlineBlock,
    Inline,
    Flex,
    InlineFlex,
    Grid,
    InlineGrid,
    Contents,
    None,
}

/// CSS visibility mode (`visible`, `invisible`, `collapse`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Visible,
    Hidden,
    Collapse,
}

/// CSS float placement (`float-right`, `float-left`, `float-start`, `float-end`, `float-none`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Float {
    None,
    Left,
    Right,
    Start,
    End,
}

/// CSS clear behavior (`clear-left`, `clear-right`, `clear-both`, `clear-start`, `clear-end`, `clear-none`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clear {
    None,
    Left,
    Right,
    Both,
    Start,
    End,
}

/// CSS stacking-context isolation (`isolate`, `isolation-auto`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Isolation {
    Auto,
    Isolate,
}

/// CSS replaced-element object-fit mode (`object-contain`, `object-cover`, `object-fill`, `object-none`, `object-scale-down`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectFit {
    Contain,
    Cover,
    Fill,
    None,
    ScaleDown,
}

/// CSS replaced-element object-position alignment (`object-center`, `object-top-left`, etc.).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectPosition {
    Center,
    Top,
    Bottom,
    Left,
    Right,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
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
pub enum Position {
    Static,
    Relative,
    Absolute,
    Fixed,
    Sticky,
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
pub enum BoxDecorationBreak {
    Clone,
    Slice,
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
    /// Minimum viewport width for `sm:` (`640px`).
    pub const SM_PX: f32 = 640.0;
    /// Minimum viewport width for `md:` (`768px`).
    pub const MD_PX: f32 = 768.0;
    /// Minimum viewport width for `lg:` (`1024px`).
    pub const LG_PX: f32 = 1024.0;
    /// Minimum viewport width for `xl:` (`1280px`).
    pub const XL_PX: f32 = 1280.0;

    /// Returns the active Tailwind v4 breakpoint for the given viewport width in pixels.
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
    /// Default dark semantic theme tokens (zinc-950 canvas, zinc-900 surface, `#F5E027` accent).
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

    /// Default light semantic theme tokens (zinc-50 canvas, white surface, `#F5E027` accent).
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

    /// Selects [`IssTheme::DARK`] or [`IssTheme::LIGHT`] from a boolean flag.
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
    pub fn resolve(&self, style: IssStyle) -> ResolvedStyle {
        style.resolve_dark(self.is_dark)
    }

    /// Resolves both responsive breakpoints and `dark:` overrides for a given viewport width.
    #[inline]
    pub fn resolve_at(&self, style: IssStyle, viewport_width: f32) -> ResolvedStyle {
        style.resolve(viewport_width, self.is_dark)
    }
}

/// Tailwind v4 shadow scale (`shadow-*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShadowPreset {
    None,
    Xs,
    Sm,
    Md,
    Lg,
    Xl,
}

impl ShadowPreset {
    /// Returns `(offset_x, offset_y, blur_radius, alpha)` for Iced's single-shadow model.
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

    /// Returns the exact Tailwind CSS v4 `box-shadow` value.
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

/// Interactive state overrides (`hover:*`, `active:*`, `focus:*`, `disabled:*`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StateStyle {
    pub bg: Option<IssColor>,
    pub text_color: Option<IssColor>,
    pub border_color: Option<IssColor>,
    pub border_width: Option<f32>,
    /// Per-corner border radii `[top_left, top_right, bottom_right, bottom_left]`.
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

    /// Merges `overlay` onto `self`, preferring `Some` fields from `overlay`.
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
}

/// Zero-allocation, `const`-constructible override layer for responsive breakpoints
/// (`sm:`, `md:`, `lg:`, `xl:`) and dark mode (`dark:`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StylePatch {
    // Spacing (Padding)
    pub pad_top: Option<f32>,
    pub pad_right: Option<f32>,
    pub pad_bottom: Option<f32>,
    pub pad_left: Option<f32>,

    // Spacing (Margin)
    pub margin_top: Option<f32>,
    pub margin_right: Option<f32>,
    pub margin_bottom: Option<f32>,
    pub margin_left: Option<f32>,
    pub margin_x_auto: Option<bool>,

    // Spacing (Gap)
    pub gap_x: Option<f32>,
    pub gap_y: Option<f32>,

    // Sizing
    pub width: Option<IssLength>,
    pub height: Option<IssLength>,
    pub min_width: Option<IssLength>,
    pub max_width: Option<IssLength>,
    pub min_height: Option<IssLength>,
    pub max_height: Option<IssLength>,
    pub aspect_ratio: Option<AspectRatio>,

    // Multi-Column Layout & Breaks
    pub columns: Option<Columns>,
    pub break_before: Option<BreakEdge>,
    pub break_after: Option<BreakEdge>,
    pub break_inside: Option<BreakInside>,
    pub box_decoration_break: Option<BoxDecorationBreak>,

    // Box Model, Display, Visibility, Float/Clear, Isolation & Replaced Media
    pub box_sizing: Option<BoxSizing>,
    pub display: Option<Display>,
    pub visibility: Option<Visibility>,
    pub float: Option<Float>,
    pub clear: Option<Clear>,
    pub isolation: Option<Isolation>,
    pub object_fit: Option<ObjectFit>,
    pub object_position: Option<ObjectPosition>,

    // Flexbox, Grid & Alignment
    pub display_flex: Option<bool>,
    pub flex_direction: Option<FlexDirection>,
    pub flex_wrap: Option<FlexWrap>,
    pub flex_basis: Option<IssLength>,
    pub flex_grow: Option<f32>,
    pub flex_shrink: Option<f32>,
    pub order: Option<i32>,
    pub display_grid: Option<bool>,
    pub grid_template_columns: Option<GridTemplate>,
    pub grid_template_rows: Option<GridTemplate>,
    pub grid_col_start: Option<GridLine>,
    pub grid_col_end: Option<GridLine>,
    pub grid_row_start: Option<GridLine>,
    pub grid_row_end: Option<GridLine>,
    pub grid_auto_flow: Option<GridAutoFlow>,
    pub grid_auto_columns: Option<GridTrack>,
    pub grid_auto_rows: Option<GridTrack>,
    pub justify_content: Option<JustifyContent>,
    pub justify_items: Option<JustifyItems>,
    pub justify_self: Option<JustifySelf>,
    pub align_content: Option<AlignContent>,
    pub align_items: Option<AlignItems>,
    pub align_self: Option<AlignSelf>,

    // Overflow, Clipping & Overscroll
    pub overflow_x: Option<Overflow>,
    pub overflow_y: Option<Overflow>,
    pub overscroll_x: Option<OverscrollBehavior>,
    pub overscroll_y: Option<OverscrollBehavior>,

    // Positioning & Stacking
    pub position: Option<Position>,
    pub pos_top: Option<IssOffset>,
    pub pos_right: Option<IssOffset>,
    pub pos_bottom: Option<IssOffset>,
    pub pos_left: Option<IssOffset>,
    pub z_index: Option<ZIndex>,

    // Backgrounds, Colors & Opacity
    pub bg: Option<IssColor>,
    pub opacity: Option<f32>,

    // Borders, Rings, Dividers & Per-Corner Radius
    pub border_top: Option<f32>,
    pub border_right: Option<f32>,
    pub border_bottom: Option<f32>,
    pub border_left: Option<f32>,
    pub border_color: Option<IssColor>,
    /// Per-corner radius overrides `[top_left, top_right, bottom_right, bottom_left]`.
    pub border_radius: [Option<f32>; 4],
    pub ring_width: Option<f32>,
    pub ring_color: Option<IssColor>,
    pub divide_x: Option<f32>,
    pub divide_y: Option<f32>,
    pub divide_color: Option<IssColor>,

    // Typography
    pub font_size: Option<f32>,
    pub paired_line_height: Option<f32>,
    pub line_height: Option<LineHeight>,
    pub font_weight: Option<FontWeight>,
    pub font_family: Option<FontFamily>,
    pub text_color: Option<IssColor>,
    pub text_align: Option<TextAlign>,
    pub whitespace_nowrap: Option<bool>,
    pub truncate: Option<bool>,

    // Shadows
    pub shadow: Option<ShadowPreset>,
}

impl StylePatch {
    pub const EMPTY: Self = Self {
        pad_top: None,
        pad_right: None,
        pad_bottom: None,
        pad_left: None,
        margin_top: None,
        margin_right: None,
        margin_bottom: None,
        margin_left: None,
        margin_x_auto: None,
        gap_x: None,
        gap_y: None,
        width: None,
        height: None,
        min_width: None,
        max_width: None,
        min_height: None,
        max_height: None,
        aspect_ratio: None,
        columns: None,
        break_before: None,
        break_after: None,
        break_inside: None,
        box_decoration_break: None,
        box_sizing: None,
        display: None,
        visibility: None,
        float: None,
        clear: None,
        isolation: None,
        object_fit: None,
        object_position: None,
        display_flex: None,
        flex_direction: None,
        flex_wrap: None,
        flex_basis: None,
        flex_grow: None,
        flex_shrink: None,
        order: None,
        display_grid: None,
        grid_template_columns: None,
        grid_template_rows: None,
        grid_col_start: None,
        grid_col_end: None,
        grid_row_start: None,
        grid_row_end: None,
        grid_auto_flow: None,
        grid_auto_columns: None,
        grid_auto_rows: None,
        justify_content: None,
        justify_items: None,
        justify_self: None,
        align_content: None,
        align_items: None,
        align_self: None,
        overflow_x: None,
        overflow_y: None,
        overscroll_x: None,
        overscroll_y: None,
        position: None,
        pos_top: None,
        pos_right: None,
        pos_bottom: None,
        pos_left: None,
        z_index: None,
        bg: None,
        opacity: None,
        border_top: None,
        border_right: None,
        border_bottom: None,
        border_left: None,
        border_color: None,
        border_radius: [None, None, None, None],
        ring_width: None,
        ring_color: None,
        divide_x: None,
        divide_y: None,
        divide_color: None,
        font_size: None,
        paired_line_height: None,
        line_height: None,
        font_weight: None,
        font_family: None,
        text_color: None,
        text_align: None,
        whitespace_nowrap: None,
        truncate: None,
        shadow: None,
    };

    pub const fn is_empty(&self) -> bool {
        self.pad_top.is_none()
            && self.pad_right.is_none()
            && self.pad_bottom.is_none()
            && self.pad_left.is_none()
            && self.margin_top.is_none()
            && self.margin_right.is_none()
            && self.margin_bottom.is_none()
            && self.margin_left.is_none()
            && self.margin_x_auto.is_none()
            && self.gap_x.is_none()
            && self.gap_y.is_none()
            && self.width.is_none()
            && self.height.is_none()
            && self.min_width.is_none()
            && self.max_width.is_none()
            && self.min_height.is_none()
            && self.max_height.is_none()
            && self.aspect_ratio.is_none()
            && self.columns.is_none()
            && self.break_before.is_none()
            && self.break_after.is_none()
            && self.break_inside.is_none()
            && self.box_decoration_break.is_none()
            && self.box_sizing.is_none()
            && self.display.is_none()
            && self.visibility.is_none()
            && self.float.is_none()
            && self.clear.is_none()
            && self.isolation.is_none()
            && self.object_fit.is_none()
            && self.object_position.is_none()
            && self.display_flex.is_none()
            && self.flex_direction.is_none()
            && self.flex_wrap.is_none()
            && self.flex_basis.is_none()
            && self.flex_grow.is_none()
            && self.flex_shrink.is_none()
            && self.order.is_none()
            && self.display_grid.is_none()
            && self.grid_template_columns.is_none()
            && self.grid_template_rows.is_none()
            && self.grid_col_start.is_none()
            && self.grid_col_end.is_none()
            && self.grid_row_start.is_none()
            && self.grid_row_end.is_none()
            && self.grid_auto_flow.is_none()
            && self.grid_auto_columns.is_none()
            && self.grid_auto_rows.is_none()
            && self.justify_content.is_none()
            && self.justify_items.is_none()
            && self.justify_self.is_none()
            && self.align_content.is_none()
            && self.align_items.is_none()
            && self.align_self.is_none()
            && self.overflow_x.is_none()
            && self.overflow_y.is_none()
            && self.overscroll_x.is_none()
            && self.overscroll_y.is_none()
            && self.position.is_none()
            && self.pos_top.is_none()
            && self.pos_right.is_none()
            && self.pos_bottom.is_none()
            && self.pos_left.is_none()
            && self.z_index.is_none()
            && self.bg.is_none()
            && self.opacity.is_none()
            && self.border_top.is_none()
            && self.border_right.is_none()
            && self.border_bottom.is_none()
            && self.border_left.is_none()
            && self.border_color.is_none()
            && self.border_radius[0].is_none()
            && self.border_radius[1].is_none()
            && self.border_radius[2].is_none()
            && self.border_radius[3].is_none()
            && self.ring_width.is_none()
            && self.ring_color.is_none()
            && self.divide_x.is_none()
            && self.divide_y.is_none()
            && self.divide_color.is_none()
            && self.font_size.is_none()
            && self.paired_line_height.is_none()
            && self.line_height.is_none()
            && self.font_weight.is_none()
            && self.font_family.is_none()
            && self.text_color.is_none()
            && self.text_align.is_none()
            && self.whitespace_nowrap.is_none()
            && self.truncate.is_none()
            && self.shadow.is_none()
    }
}

/// Alias representing a resolved [`IssStyle`] after merging active responsive breakpoints and/or
/// dark mode overrides into base properties (zero heap allocation, pure value merge).
pub type ResolvedStyle = IssStyle;

/// Parsed Tailwind CSS v4 utility style.
///
/// Designed to be `Copy` and `const`-constructible so `tw!("...")` emits zero-cost
/// static values with zero runtime parsing.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct IssStyle {
    // Spacing (Padding)
    pub pad_top: Option<f32>,
    pub pad_right: Option<f32>,
    pub pad_bottom: Option<f32>,
    pub pad_left: Option<f32>,

    // Spacing (Margin)
    pub margin_top: Option<f32>,
    pub margin_right: Option<f32>,
    pub margin_bottom: Option<f32>,
    pub margin_left: Option<f32>,
    pub margin_x_auto: bool,

    // Spacing (Gap)
    pub gap_x: Option<f32>,
    pub gap_y: Option<f32>,

    // Sizing
    pub width: Option<IssLength>,
    pub height: Option<IssLength>,
    pub min_width: Option<IssLength>,
    pub max_width: Option<IssLength>,
    pub min_height: Option<IssLength>,
    pub max_height: Option<IssLength>,
    pub aspect_ratio: Option<AspectRatio>,

    // Multi-Column Layout & Breaks
    pub columns: Option<Columns>,
    pub break_before: Option<BreakEdge>,
    pub break_after: Option<BreakEdge>,
    pub break_inside: Option<BreakInside>,
    pub box_decoration_break: Option<BoxDecorationBreak>,

    // Box Model, Display, Visibility, Float/Clear, Isolation & Replaced Media
    pub box_sizing: Option<BoxSizing>,
    pub display: Option<Display>,
    pub visibility: Option<Visibility>,
    pub float: Option<Float>,
    pub clear: Option<Clear>,
    pub isolation: Option<Isolation>,
    pub object_fit: Option<ObjectFit>,
    pub object_position: Option<ObjectPosition>,

    // Flexbox, Grid & Alignment
    pub display_flex: bool,
    pub flex_direction: Option<FlexDirection>,
    pub flex_wrap: Option<FlexWrap>,
    pub flex_basis: Option<IssLength>,
    pub flex_grow: Option<f32>,
    pub flex_shrink: Option<f32>,
    pub order: Option<i32>,
    pub display_grid: bool,
    pub grid_template_columns: Option<GridTemplate>,
    pub grid_template_rows: Option<GridTemplate>,
    pub grid_col_start: Option<GridLine>,
    pub grid_col_end: Option<GridLine>,
    pub grid_row_start: Option<GridLine>,
    pub grid_row_end: Option<GridLine>,
    pub grid_auto_flow: Option<GridAutoFlow>,
    pub grid_auto_columns: Option<GridTrack>,
    pub grid_auto_rows: Option<GridTrack>,
    pub justify_content: Option<JustifyContent>,
    pub justify_items: Option<JustifyItems>,
    pub justify_self: Option<JustifySelf>,
    pub align_content: Option<AlignContent>,
    pub align_items: Option<AlignItems>,
    pub align_self: Option<AlignSelf>,

    // Overflow, Clipping & Overscroll
    pub overflow_x: Option<Overflow>,
    pub overflow_y: Option<Overflow>,
    pub overscroll_x: Option<OverscrollBehavior>,
    pub overscroll_y: Option<OverscrollBehavior>,

    // Positioning & Stacking
    pub position: Option<Position>,
    pub pos_top: Option<IssOffset>,
    pub pos_right: Option<IssOffset>,
    pub pos_bottom: Option<IssOffset>,
    pub pos_left: Option<IssOffset>,
    pub z_index: Option<ZIndex>,

    // Backgrounds, Colors & Opacity
    pub bg: Option<IssColor>,
    pub opacity: Option<f32>,

    // Borders, Rings, Dividers & Per-Corner Radius
    pub border_top: Option<f32>,
    pub border_right: Option<f32>,
    pub border_bottom: Option<f32>,
    pub border_left: Option<f32>,
    pub border_color: Option<IssColor>,
    /// Per-corner border radii `[top_left, top_right, bottom_right, bottom_left]`.
    pub border_radius: Option<[f32; 4]>,
    pub ring_width: Option<f32>,
    pub ring_color: Option<IssColor>,
    pub divide_x: Option<f32>,
    pub divide_y: Option<f32>,
    pub divide_color: Option<IssColor>,

    // Typography
    pub font_size: Option<f32>,
    pub paired_line_height: Option<f32>,
    pub line_height: Option<LineHeight>,
    pub font_weight: Option<FontWeight>,
    pub font_family: Option<FontFamily>,
    pub text_color: Option<IssColor>,
    pub text_align: Option<TextAlign>,
    pub whitespace_nowrap: bool,
    pub truncate: bool,

    // Shadows
    pub shadow: Option<ShadowPreset>,

    // Interactive States
    pub hover: StateStyle,
    pub active: StateStyle,
    pub focus: StateStyle,
    pub disabled: StateStyle,

    // Responsive Breakpoints (`sm:`, `md:`, `lg:`, `xl:`)
    pub sm: Option<StylePatch>,
    pub md: Option<StylePatch>,
    pub lg: Option<StylePatch>,
    pub xl: Option<StylePatch>,

    // Dark Mode (`dark:` & `dark:hover/active/focus/disabled:*`)
    pub dark: Option<StylePatch>,
    pub dark_hover: StateStyle,
    pub dark_active: StateStyle,
    pub dark_focus: StateStyle,
    pub dark_disabled: StateStyle,
}

impl IssStyle {
    pub const EMPTY: Self = Self {
        pad_top: None,
        pad_right: None,
        pad_bottom: None,
        pad_left: None,
        margin_top: None,
        margin_right: None,
        margin_bottom: None,
        margin_left: None,
        margin_x_auto: false,
        gap_x: None,
        gap_y: None,
        width: None,
        height: None,
        min_width: None,
        max_width: None,
        min_height: None,
        max_height: None,
        aspect_ratio: None,
        columns: None,
        break_before: None,
        break_after: None,
        break_inside: None,
        box_decoration_break: None,
        box_sizing: None,
        display: None,
        visibility: None,
        float: None,
        clear: None,
        isolation: None,
        object_fit: None,
        object_position: None,
        display_flex: false,
        flex_direction: None,
        flex_wrap: None,
        flex_basis: None,
        flex_grow: None,
        flex_shrink: None,
        order: None,
        display_grid: false,
        grid_template_columns: None,
        grid_template_rows: None,
        grid_col_start: None,
        grid_col_end: None,
        grid_row_start: None,
        grid_row_end: None,
        grid_auto_flow: None,
        grid_auto_columns: None,
        grid_auto_rows: None,
        justify_content: None,
        justify_items: None,
        justify_self: None,
        align_content: None,
        align_items: None,
        align_self: None,
        overflow_x: None,
        overflow_y: None,
        overscroll_x: None,
        overscroll_y: None,
        position: None,
        pos_top: None,
        pos_right: None,
        pos_bottom: None,
        pos_left: None,
        z_index: None,
        bg: None,
        opacity: None,
        border_top: None,
        border_right: None,
        border_bottom: None,
        border_left: None,
        border_color: None,
        border_radius: None,
        ring_width: None,
        ring_color: None,
        divide_x: None,
        divide_y: None,
        divide_color: None,
        font_size: None,
        paired_line_height: None,
        line_height: None,
        font_weight: None,
        font_family: None,
        text_color: None,
        text_align: None,
        whitespace_nowrap: false,
        truncate: false,
        shadow: None,
        hover: StateStyle::EMPTY,
        active: StateStyle::EMPTY,
        focus: StateStyle::EMPTY,
        disabled: StateStyle::EMPTY,
        sm: None,
        md: None,
        lg: None,
        xl: None,
        dark: None,
        dark_hover: StateStyle::EMPTY,
        dark_active: StateStyle::EMPTY,
        dark_focus: StateStyle::EMPTY,
        dark_disabled: StateStyle::EMPTY,
    };

    /// Returns resolved `[top, right, bottom, left]` padding in pixels.
    pub fn resolved_padding(&self) -> [f32; 4] {
        [
            self.pad_top.unwrap_or(0.0),
            self.pad_right.unwrap_or(0.0),
            self.pad_bottom.unwrap_or(0.0),
            self.pad_left.unwrap_or(0.0),
        ]
    }

    /// Returns whether any padding side was explicitly set.
    pub fn has_padding(&self) -> bool {
        self.pad_top.is_some()
            || self.pad_right.is_some()
            || self.pad_bottom.is_some()
            || self.pad_left.is_some()
    }

    /// Returns resolved `[top, right, bottom, left]` margin in pixels.
    pub fn resolved_margin(&self) -> [f32; 4] {
        [
            self.margin_top.unwrap_or(0.0),
            self.margin_right.unwrap_or(0.0),
            self.margin_bottom.unwrap_or(0.0),
            self.margin_left.unwrap_or(0.0),
        ]
    }

    /// Returns whether any margin side was explicitly set (excluding `mx-auto`).
    pub fn has_margin(&self) -> bool {
        self.margin_top.is_some()
            || self.margin_right.is_some()
            || self.margin_bottom.is_some()
            || self.margin_left.is_some()
    }

    /// Returns resolved `[top, right, bottom, left]` border widths in pixels.
    pub fn resolved_border_widths(&self) -> [f32; 4] {
        [
            self.border_top.unwrap_or(0.0),
            self.border_right.unwrap_or(0.0),
            self.border_bottom.unwrap_or(0.0),
            self.border_left.unwrap_or(0.0),
        ]
    }

    /// Returns whether any border side was explicitly set (including `border-0`).
    pub fn has_any_border_width_set(&self) -> bool {
        self.border_top.is_some()
            || self.border_right.is_some()
            || self.border_bottom.is_some()
            || self.border_left.is_some()
    }

    /// Returns whether any border side has a positive width (`> 0.0`).
    pub fn has_border(&self) -> bool {
        let [t, r, b, l] = self.resolved_border_widths();
        t > 0.0 || r > 0.0 || b > 0.0 || l > 0.0
    }

    /// Returns `Some(w)` if all four resolved border widths are equal, or `None` if sides differ.
    pub fn uniform_border_width(&self) -> Option<f32> {
        let [t, r, b, l] = self.resolved_border_widths();
        if (t - r).abs() < 1e-4 && (r - b).abs() < 1e-4 && (b - l).abs() < 1e-4 {
            Some(t)
        } else {
            None
        }
    }

    /// Returns resolved `[top_left, top_right, bottom_right, bottom_left]` border radii in pixels.
    pub fn resolved_border_radius(&self) -> [f32; 4] {
        self.border_radius.unwrap_or([0.0; 4])
    }

    /// Returns whether any corner has a positive border radius (`> 0.0`).
    pub fn has_border_radius(&self) -> bool {
        let [tl, tr, br, bl] = self.resolved_border_radius();
        tl > 0.0 || tr > 0.0 || br > 0.0 || bl > 0.0
    }

    /// Returns effective line-height: explicit `leading-*` overrides the Tailwind v4 paired
    /// `text-*` default line-height regardless of class ordering.
    pub fn resolved_line_height(&self) -> Option<LineHeight> {
        self.line_height
            .or_else(|| self.paired_line_height.map(LineHeight::Absolute))
    }

    /// Returns whether either overflow axis requests scrolling (`overflow-auto`, `overflow-scroll`, `overflow-x/y-auto/scroll`).
    pub const fn is_scrollable(&self) -> bool {
        matches!(self.overflow_x, Some(Overflow::Auto | Overflow::Scroll))
            || matches!(self.overflow_y, Some(Overflow::Auto | Overflow::Scroll))
    }

    /// Returns whether clipping is requested (`overflow-hidden`, `overflow-clip`, `overflow-x/y-hidden/clip`, or `truncate`).
    pub const fn is_clipped(&self) -> bool {
        matches!(self.overflow_x, Some(Overflow::Hidden | Overflow::Clip))
            || matches!(self.overflow_y, Some(Overflow::Hidden | Overflow::Clip))
            || self.truncate
    }

    /// Returns whether `display: none` (`hidden`) is active.
    pub const fn is_hidden(&self) -> bool {
        matches!(self.display, Some(Display::None))
    }

    /// Returns whether this element requests positive `flex-grow` (`> 0.0`).
    #[inline]
    pub fn is_flex_grow(&self) -> bool {
        self.flex_grow.is_some_and(|g| g > 0.0)
    }

    /// Returns whether this style carries any flex-item or grid-item placement/alignment metadata.
    #[inline]
    pub const fn has_flex_grid_item_meta(&self) -> bool {
        self.flex_basis.is_some()
            || self.flex_grow.is_some()
            || self.flex_shrink.is_some()
            || self.order.is_some()
            || self.grid_col_start.is_some()
            || self.grid_col_end.is_some()
            || self.grid_row_start.is_some()
            || self.grid_row_end.is_some()
            || self.align_self.is_some()
            || self.justify_self.is_some()
    }

    /// Returns whether this style carries any responsive or dark-mode variant overrides.
    pub const fn has_variants(&self) -> bool {
        self.sm.is_some()
            || self.md.is_some()
            || self.lg.is_some()
            || self.xl.is_some()
            || self.dark.is_some()
            || !self.dark_hover.is_empty()
            || !self.dark_active.is_empty()
            || !self.dark_focus.is_empty()
            || !self.dark_disabled.is_empty()
    }

    /// Applies a [`StylePatch`] on top of `self` in-place (zero heap allocation).
    pub fn apply_patch(&mut self, patch: &StylePatch) {
        if let Some(v) = patch.pad_top {
            self.pad_top = Some(v);
        }
        if let Some(v) = patch.pad_right {
            self.pad_right = Some(v);
        }
        if let Some(v) = patch.pad_bottom {
            self.pad_bottom = Some(v);
        }
        if let Some(v) = patch.pad_left {
            self.pad_left = Some(v);
        }

        if let Some(v) = patch.margin_top {
            self.margin_top = Some(v);
        }
        if let Some(v) = patch.margin_right {
            self.margin_right = Some(v);
        }
        if let Some(v) = patch.margin_bottom {
            self.margin_bottom = Some(v);
        }
        if let Some(v) = patch.margin_left {
            self.margin_left = Some(v);
        }
        if let Some(auto) = patch.margin_x_auto {
            self.margin_x_auto = auto;
            if auto {
                self.margin_left = None;
                self.margin_right = None;
            }
        }

        if let Some(v) = patch.gap_x {
            self.gap_x = Some(v);
        }
        if let Some(v) = patch.gap_y {
            self.gap_y = Some(v);
        }

        if let Some(v) = patch.width {
            self.width = Some(v);
        }
        if let Some(v) = patch.height {
            self.height = Some(v);
        }
        if let Some(v) = patch.min_width {
            self.min_width = Some(v);
        }
        if let Some(v) = patch.max_width {
            self.max_width = Some(v);
        }
        if let Some(v) = patch.min_height {
            self.min_height = Some(v);
        }
        if let Some(v) = patch.max_height {
            self.max_height = Some(v);
        }
        if let Some(v) = patch.aspect_ratio {
            self.aspect_ratio = Some(v);
        }
        if let Some(v) = patch.columns {
            self.columns = Some(v);
        }
        if let Some(v) = patch.break_before {
            self.break_before = Some(v);
        }
        if let Some(v) = patch.break_after {
            self.break_after = Some(v);
        }
        if let Some(v) = patch.break_inside {
            self.break_inside = Some(v);
        }
        if let Some(v) = patch.box_decoration_break {
            self.box_decoration_break = Some(v);
        }
        if let Some(v) = patch.box_sizing {
            self.box_sizing = Some(v);
        }
        if let Some(v) = patch.display {
            self.display = Some(v);
        }
        if let Some(v) = patch.visibility {
            self.visibility = Some(v);
        }
        if let Some(v) = patch.float {
            self.float = Some(v);
        }
        if let Some(v) = patch.clear {
            self.clear = Some(v);
        }
        if let Some(v) = patch.isolation {
            self.isolation = Some(v);
        }
        if let Some(v) = patch.object_fit {
            self.object_fit = Some(v);
        }
        if let Some(v) = patch.object_position {
            self.object_position = Some(v);
        }

        if let Some(v) = patch.display_flex {
            self.display_flex = v;
        }
        if let Some(v) = patch.flex_direction {
            self.flex_direction = Some(v);
        }
        if let Some(v) = patch.flex_wrap {
            self.flex_wrap = Some(v);
        }
        if let Some(v) = patch.flex_basis {
            self.flex_basis = Some(v);
        }
        if let Some(v) = patch.flex_grow {
            self.flex_grow = Some(v);
        }
        if let Some(v) = patch.flex_shrink {
            self.flex_shrink = Some(v);
        }
        if let Some(v) = patch.order {
            self.order = Some(v);
        }
        if let Some(v) = patch.display_grid {
            self.display_grid = v;
        }
        if let Some(v) = patch.grid_template_columns {
            self.grid_template_columns = Some(v);
        }
        if let Some(v) = patch.grid_template_rows {
            self.grid_template_rows = Some(v);
        }
        if let Some(v) = patch.grid_col_start {
            self.grid_col_start = Some(v);
        }
        if let Some(v) = patch.grid_col_end {
            self.grid_col_end = Some(v);
        }
        if let Some(v) = patch.grid_row_start {
            self.grid_row_start = Some(v);
        }
        if let Some(v) = patch.grid_row_end {
            self.grid_row_end = Some(v);
        }
        if let Some(v) = patch.grid_auto_flow {
            self.grid_auto_flow = Some(v);
        }
        if let Some(v) = patch.grid_auto_columns {
            self.grid_auto_columns = Some(v);
        }
        if let Some(v) = patch.grid_auto_rows {
            self.grid_auto_rows = Some(v);
        }
        if let Some(v) = patch.justify_content {
            self.justify_content = Some(v);
        }
        if let Some(v) = patch.justify_items {
            self.justify_items = Some(v);
        }
        if let Some(v) = patch.justify_self {
            self.justify_self = Some(v);
        }
        if let Some(v) = patch.align_content {
            self.align_content = Some(v);
        }
        if let Some(v) = patch.align_items {
            self.align_items = Some(v);
        }
        if let Some(v) = patch.align_self {
            self.align_self = Some(v);
        }

        if let Some(v) = patch.overflow_x {
            self.overflow_x = Some(v);
        }
        if let Some(v) = patch.overflow_y {
            self.overflow_y = Some(v);
        }
        if let Some(v) = patch.overscroll_x {
            self.overscroll_x = Some(v);
        }
        if let Some(v) = patch.overscroll_y {
            self.overscroll_y = Some(v);
        }

        if let Some(v) = patch.position {
            self.position = Some(v);
        }
        if let Some(v) = patch.pos_top {
            self.pos_top = Some(v);
        }
        if let Some(v) = patch.pos_right {
            self.pos_right = Some(v);
        }
        if let Some(v) = patch.pos_bottom {
            self.pos_bottom = Some(v);
        }
        if let Some(v) = patch.pos_left {
            self.pos_left = Some(v);
        }
        if let Some(v) = patch.z_index {
            self.z_index = Some(v);
        }

        if let Some(v) = patch.bg {
            self.bg = Some(v);
        }
        if let Some(v) = patch.opacity {
            self.opacity = Some(v);
        }

        if let Some(v) = patch.border_top {
            self.border_top = Some(v);
        }
        if let Some(v) = patch.border_right {
            self.border_right = Some(v);
        }
        if let Some(v) = patch.border_bottom {
            self.border_bottom = Some(v);
        }
        if let Some(v) = patch.border_left {
            self.border_left = Some(v);
        }
        if let Some(v) = patch.border_color {
            self.border_color = Some(v);
        }
        if patch.border_radius.iter().any(Option::is_some) {
            let mut cur = self.border_radius.unwrap_or([0.0; 4]);
            for (i, opt) in patch.border_radius.iter().enumerate() {
                if let Some(r) = opt {
                    cur[i] = *r;
                }
            }
            self.border_radius = Some(cur);
        }

        if let Some(v) = patch.ring_width {
            self.ring_width = Some(v);
        }
        if let Some(v) = patch.ring_color {
            self.ring_color = Some(v);
        }
        if let Some(v) = patch.divide_x {
            self.divide_x = Some(v);
        }
        if let Some(v) = patch.divide_y {
            self.divide_y = Some(v);
        }
        if let Some(v) = patch.divide_color {
            self.divide_color = Some(v);
        }

        if let Some(v) = patch.font_size {
            self.font_size = Some(v);
            self.paired_line_height = patch.paired_line_height;
        } else if let Some(plh) = patch.paired_line_height {
            self.paired_line_height = Some(plh);
        }
        if let Some(v) = patch.line_height {
            self.line_height = Some(v);
        }
        if let Some(v) = patch.font_weight {
            self.font_weight = Some(v);
        }
        if let Some(v) = patch.font_family {
            self.font_family = Some(v);
        }
        if let Some(v) = patch.text_color {
            self.text_color = Some(v);
        }
        if let Some(v) = patch.text_align {
            self.text_align = Some(v);
        }
        if let Some(v) = patch.whitespace_nowrap {
            self.whitespace_nowrap = v;
        }
        if let Some(v) = patch.truncate {
            self.truncate = v;
        }
        if let Some(v) = patch.shadow {
            self.shadow = Some(v);
        }
    }

    /// Resolves responsive breakpoints in Tailwind CSS v4 cascade order (`base -> sm -> md -> lg -> xl`)
    /// with zero heap allocation. Preserves `dark:` overrides for subsequent theme resolution.
    pub fn resolve_for_width(&self, viewport_width: f32) -> ResolvedStyle {
        let mut out = *self;
        out.sm = None;
        out.md = None;
        out.lg = None;
        out.xl = None;

        if viewport_width >= Breakpoint::SM_PX {
            if let Some(ref p) = self.sm {
                out.apply_patch(p);
            }
        }
        if viewport_width >= Breakpoint::MD_PX {
            if let Some(ref p) = self.md {
                out.apply_patch(p);
            }
        }
        if viewport_width >= Breakpoint::LG_PX {
            if let Some(ref p) = self.lg {
                out.apply_patch(p);
            }
        }
        if viewport_width >= Breakpoint::XL_PX {
            if let Some(ref p) = self.xl {
                out.apply_patch(p);
            }
        }

        out
    }

    /// Resolves `dark:` overrides according to `is_dark` with zero heap allocation.
    pub fn resolve_dark(&self, is_dark: bool) -> ResolvedStyle {
        let mut out = *self;
        out.dark = None;
        out.dark_hover = StateStyle::EMPTY;
        out.dark_active = StateStyle::EMPTY;
        out.dark_focus = StateStyle::EMPTY;
        out.dark_disabled = StateStyle::EMPTY;

        if is_dark {
            if let Some(ref p) = self.dark {
                out.apply_patch(p);
            }
            if !self.dark_hover.is_empty() {
                out.hover = out.hover.merge(&self.dark_hover);
            }
            if !self.dark_active.is_empty() {
                out.active = out.active.merge(&self.dark_active);
            }
            if !self.dark_focus.is_empty() {
                out.focus = out.focus.merge(&self.dark_focus);
            }
            if !self.dark_disabled.is_empty() {
                out.disabled = out.disabled.merge(&self.dark_disabled);
            }
        }

        out
    }

    /// Resolves both responsive breakpoints (`base -> sm -> md -> lg -> xl`) and dark mode (`dark:`)
    /// in a single zero-allocation value merge.
    pub fn resolve(&self, viewport_width: f32, is_dark: bool) -> ResolvedStyle {
        self.resolve_for_width(viewport_width).resolve_dark(is_dark)
    }

    /// Returns effective background color after applying any `StateStyle` override and opacity.
    pub fn resolved_bg(&self, state: Option<&StateStyle>) -> Option<IssColor> {
        let base = state.and_then(|s| s.bg).or(self.bg)?;
        let op = state.and_then(|s| s.opacity).or(self.opacity);
        Some(match op {
            Some(o) => base.with_opacity(o),
            None => base,
        })
    }

    /// Returns effective text color after applying any `StateStyle` override and opacity.
    pub fn resolved_text_color(&self, state: Option<&StateStyle>) -> Option<IssColor> {
        let base = state.and_then(|s| s.text_color).or(self.text_color)?;
        let op = state.and_then(|s| s.opacity).or(self.opacity);
        Some(match op {
            Some(o) => base.with_opacity(o),
            None => base,
        })
    }

    /// Returns effective border color after applying any `StateStyle` override and opacity.
    pub fn resolved_border_color(&self, state: Option<&StateStyle>) -> Option<IssColor> {
        let base = state.and_then(|s| s.border_color).or(self.border_color)?;
        let op = state.and_then(|s| s.opacity).or(self.opacity);
        Some(match op {
            Some(o) => base.with_opacity(o),
            None => base,
        })
    }

    /// Returns effective ring color after applying any `StateStyle` override and opacity.
    pub fn resolved_ring_color(&self, state: Option<&StateStyle>) -> IssColor {
        let base = state
            .and_then(|s| s.ring_color)
            .or(self.ring_color)
            .unwrap_or(DEFAULT_RING_COLOR);
        let op = state.and_then(|s| s.opacity).or(self.opacity);
        match op {
            Some(o) => base.with_opacity(o),
            None => base,
        }
    }

    /// Returns effective divider color (`divide-<color>` or Tailwind default `#e5e7eb`).
    pub fn resolved_divide_color(&self) -> IssColor {
        let base = self.divide_color.unwrap_or(DEFAULT_BORDER_COLOR);
        match self.opacity {
            Some(o) => base.with_opacity(o),
            None => base,
        }
    }
}
