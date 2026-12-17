//! Typed CSS value ASTs for typography, interactivity, motion, borders, and effects.
//!
//! Every authored AST type here is parameterized by [`crate::storage::Storage`] and
//! implements `Copy` + `!needs_drop` for [`crate::storage::StaticStorage`].

use std::sync::Arc;

use crate::color::IssColor;
use crate::schema::PropId;
use crate::storage::{CowStr, OwnedStorage, SmallCopyCow, StaticStorage, Storage};
use crate::values::{
    ColorExpr, FontFamilyEntry, ImageSource, LengthExpr, ResolvedImageSource, ResolvedLength,
};
use crate::{Cursor, OutlineStyle, ShadowPreset, StepPosition, SvgPaint};

// ============================================================================
// Box & Text Shadows (Reset-Barrier Monoid)
// ============================================================================

/// Single authored box-shadow or text-shadow item inside `StyleSpecData<S>`.
#[derive(Debug, Clone, PartialEq)]
pub struct BoxShadowItemSpec<S: Storage> {
    pub inset: bool,
    pub offset_x: LengthExpr<S>,
    pub offset_y: LengthExpr<S>,
    pub blur: LengthExpr<S>,
    pub spread: LengthExpr<S>,
    pub color: ColorExpr<S>,
}

impl Copy for BoxShadowItemSpec<StaticStorage> {}

impl<S: Storage> BoxShadowItemSpec<S> {
    /// Returns `true` when any authored length depends on live units or tokens.
    pub fn has_live_unit(&self) -> bool {
        self.offset_x.has_live_unit()
            || self.offset_y.has_live_unit()
            || self.blur.has_live_unit()
            || self.spread.has_live_unit()
    }
}

impl<S: Storage> BoxShadowItemSpec<S> {
    pub fn to_owned_spec(&self) -> BoxShadowItemSpec<OwnedStorage> {
        BoxShadowItemSpec {
            inset: self.inset,
            offset_x: self.offset_x.to_owned_expr(),
            offset_y: self.offset_y.to_owned_expr(),
            blur: self.blur.to_owned_expr(),
            spread: self.spread.to_owned_expr(),
            color: self.color.to_owned_expr(),
        }
    }
}

/// Composable Tailwind v4 box-shadow utility slots (`shadow-md`, `shadow-red-500/50`, `inset-shadow-sm`).
#[derive(Debug, Clone, PartialEq)]
pub struct BoxShadowSlots<S: Storage> {
    pub outer_preset: Option<ShadowPreset>,
    pub outer_color: Option<ColorExpr<S>>,
    pub outer_alpha: Option<f32>,
    pub inset_preset: Option<ShadowPreset>,
    pub inset_color: Option<ColorExpr<S>>,
    pub inset_alpha: Option<f32>,
}

impl Copy for BoxShadowSlots<StaticStorage> {}

impl<S: Storage> BoxShadowSlots<S> {
    pub const fn empty() -> Self {
        Self {
            outer_preset: None,
            outer_color: None,
            outer_alpha: None,
            inset_preset: None,
            inset_color: None,
            inset_alpha: None,
        }
    }

    pub fn to_owned_slots(&self) -> BoxShadowSlots<OwnedStorage> {
        BoxShadowSlots {
            outer_preset: self.outer_preset,
            outer_color: self.outer_color.as_ref().map(ColorExpr::to_owned_expr),
            outer_alpha: self.outer_alpha,
            inset_preset: self.inset_preset,
            inset_color: self.inset_color.as_ref().map(ColorExpr::to_owned_expr),
            inset_alpha: self.inset_alpha,
        }
    }
}

impl BoxShadowSlots<OwnedStorage> {
    pub fn overlay(&self, other: &Self) -> Self {
        Self {
            outer_preset: other.outer_preset.or(self.outer_preset),
            outer_color: other.outer_color.clone().or_else(|| self.outer_color.clone()),
            outer_alpha: other.outer_alpha.or_else(|| {
                if other.outer_preset.is_some() {
                    None
                } else {
                    self.outer_alpha
                }
            }),
            inset_preset: other.inset_preset.or(self.inset_preset),
            inset_color: other.inset_color.clone().or_else(|| self.inset_color.clone()),
            inset_alpha: other.inset_alpha.or_else(|| {
                if other.inset_preset.is_some() {
                    None
                } else {
                    self.inset_alpha
                }
            }),
        }
    }
}

/// Authored box-shadow / text-shadow declaration (Reset-Barrier Monoid).
#[derive(Debug, Clone, PartialEq)]
pub enum BoxShadowDecl<S: Storage> {
    None,
    Explicit(S::Slice<BoxShadowItemSpec<S>>),
    Slots {
        slots: S::Ref<BoxShadowSlots<S>>,
        resets_prior: bool,
    },
}

impl Copy for BoxShadowDecl<StaticStorage> {}

impl<S: Storage> BoxShadowDecl<S> {
    /// Returns `true` when any authored length depends on live units or tokens.
    pub fn has_live_unit(&self) -> bool {
        match self {
            Self::None | Self::Slots { .. } => false,
            Self::Explicit(items) => items.as_ref().iter().any(BoxShadowItemSpec::has_live_unit),
        }
    }
}

impl<S: Storage> BoxShadowDecl<S> {
    pub fn to_owned_decl(&self) -> BoxShadowDecl<OwnedStorage> {
        match self {
            Self::None => BoxShadowDecl::None,
            Self::Explicit(items) => {
                let owned: Vec<BoxShadowItemSpec<OwnedStorage>> = items
                    .as_ref()
                    .iter()
                    .map(BoxShadowItemSpec::to_owned_spec)
                    .collect();
                BoxShadowDecl::Explicit(Arc::from(owned))
            }
            Self::Slots {
                slots,
                resets_prior,
            } => BoxShadowDecl::Slots {
                slots: Arc::new(slots.to_owned_slots()),
                resets_prior: *resets_prior,
            },
        }
    }
}

/// Resolved concrete box-shadow or text-shadow layer stored in `ComputedSurface` / `ComputedTextReset`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedBoxShadow {
    pub inset: bool,
    pub offset_x: f32,
    pub offset_y: f32,
    pub blur: f32,
    pub spread: f32,
    pub color: IssColor,
}

impl Default for ResolvedBoxShadow {
    #[inline]
    fn default() -> Self {
        Self {
            inset: false,
            offset_x: 0.0,
            offset_y: 0.0,
            blur: 0.0,
            spread: 0.0,
            color: IssColor::TRANSPARENT,
        }
    }
}

/// Resolved ordered shadow list (zero allocs for static `.rodata` or `<= 4` layers).
pub type BoxShadowList = SmallCopyCow<ResolvedBoxShadow, 4>;

// ============================================================================
// Sizing & Offset Expressions
// ============================================================================

/// Authored CSS box sizing value (`width`, `height`, `min-*`, `max-*`, `flex-basis`).
#[derive(Debug, Clone, PartialEq)]
pub enum SizeExpr<S: Storage> {
    Auto,
    None,
    Length(LengthExpr<S>),
    MinContent,
    MaxContent,
    FitContent,
    Ch(f32),
}

impl Copy for SizeExpr<StaticStorage> {}

impl<S: Storage> SizeExpr<S> {
    pub fn to_owned_expr(&self) -> SizeExpr<OwnedStorage> {
        match self {
            Self::Auto => SizeExpr::Auto,
            Self::None => SizeExpr::None,
            Self::Length(l) => SizeExpr::Length(l.to_owned_expr()),
            Self::MinContent => SizeExpr::MinContent,
            Self::MaxContent => SizeExpr::MaxContent,
            Self::FitContent => SizeExpr::FitContent,
            Self::Ch(v) => SizeExpr::Ch(*v),
        }
    }
}

/// Resolved CSS box sizing value in `ComputedLayout`.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum ResolvedSize {
    #[default]
    Auto,
    None,
    Length(ResolvedLength),
    MinContent,
    MaxContent,
    FitContent,
    Ch(f32),
}

impl ResolvedSize {
    /// Returns `true` when this sizing value is a definite length or `ch` count (not `auto`/`none`/intrinsic).
    #[inline]
    pub fn is_definite(&self) -> bool {
        matches!(self, Self::Length(_) | Self::Ch(_))
    }

    /// Returns `true` when this sizing value requires parent-bounds resolution in `layout()`
    /// (percentage, linear `calc(a% + bpx)`, or RPN `calc()`/`min()`/`max()`/`clamp()`).
    #[inline]
    pub fn needs_layout_resolution(&self) -> bool {
        matches!(
            self,
            Self::Length(
                ResolvedLength::Percent(_)
                    | ResolvedLength::Linear { .. }
                    | ResolvedLength::Calc(_)
            )
        )
    }

    /// Returns `true` when this sizing value is an intrinsic keyword (`min-content`/`max-content`/`fit-content`).
    #[inline]
    pub fn is_intrinsic_keyword(&self) -> bool {
        matches!(self, Self::MinContent | Self::MaxContent | Self::FitContent)
    }

    /// Evaluates this resolved size against `parent_max` (adding `extra` for `box-sizing: content-box`).
    #[inline]
    pub fn resolve_px(&self, parent_max: f32, extra: f32) -> Option<f32> {
        match self {
            Self::Auto
            | Self::None
            | Self::MinContent
            | Self::MaxContent
            | Self::FitContent => None,
            Self::Ch(c) => Some(*c * 8.0 + extra),
            Self::Length(rl) => rl.resolve_px_checked(parent_max).map(|v| v + extra),
        }
    }
}

/// Authored CSS offset / margin value (`auto` or [`LengthExpr`]).
#[derive(Debug, Clone, PartialEq)]
pub enum OffsetExpr<S: Storage> {
    Auto,
    Length(LengthExpr<S>),
}

impl Copy for OffsetExpr<StaticStorage> {}

impl<S: Storage> OffsetExpr<S> {
    pub fn to_owned_expr(&self) -> OffsetExpr<OwnedStorage> {
        match self {
            Self::Auto => OffsetExpr::Auto,
            Self::Length(l) => OffsetExpr::Length(l.to_owned_expr()),
        }
    }
}

/// Resolved CSS offset / margin value in `ComputedLayout`.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum ResolvedOffset {
    #[default]
    Auto,
    Length(ResolvedLength),
}

impl ResolvedOffset {
    #[inline]
    pub const fn is_auto(&self) -> bool {
        matches!(self, Self::Auto)
    }

    #[inline]
    pub const fn is_definite(&self) -> bool {
        matches!(self, Self::Length(_))
    }

    /// Evaluates this offset against `basis_px` (returning `None` for `auto` or percentage against
    /// an indefinite basis).
    #[inline]
    pub fn resolve_px(&self, basis_px: f32) -> Option<f32> {
        match self {
            Self::Auto => None,
            Self::Length(rl) => rl.resolve_px_checked(basis_px),
        }
    }
}

// ============================================================================
// Typography Expressions
// ============================================================================

/// Authored CSS `line-height` expression.
#[derive(Debug, Clone, PartialEq)]
pub enum LineHeightExpr<S: Storage> {
    Normal,
    Relative(f32),
    Length(LengthExpr<S>),
}

impl Copy for LineHeightExpr<StaticStorage> {}

impl<S: Storage> LineHeightExpr<S> {
    pub fn to_owned_expr(&self) -> LineHeightExpr<OwnedStorage> {
        match self {
            Self::Normal => LineHeightExpr::Normal,
            Self::Relative(r) => LineHeightExpr::Relative(*r),
            Self::Length(l) => LineHeightExpr::Length(l.to_owned_expr()),
        }
    }
}

/// Authored CSS `letter-spacing` expression (`normal`, `tracking-*`, `tracking-[...]`).
#[derive(Debug, Clone, PartialEq)]
pub enum LetterSpacingExpr<S: Storage> {
    Normal,
    Length(LengthExpr<S>),
}

impl Copy for LetterSpacingExpr<StaticStorage> {}

impl<S: Storage> LetterSpacingExpr<S> {
    pub fn to_owned_expr(&self) -> LetterSpacingExpr<OwnedStorage> {
        match self {
            Self::Normal => LetterSpacingExpr::Normal,
            Self::Length(l) => LetterSpacingExpr::Length(l.to_owned_expr()),
        }
    }
}

/// Authored font-family entry.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FontFamilyEntrySpec<S: Storage> {
    Sans,
    Serif,
    Mono,
    Named(S::Str),
}

impl Copy for FontFamilyEntrySpec<StaticStorage> {}

impl<S: Storage> FontFamilyEntrySpec<S> {
    pub fn to_owned_spec(&self) -> FontFamilyEntrySpec<OwnedStorage> {
        match self {
            Self::Sans => FontFamilyEntrySpec::Sans,
            Self::Serif => FontFamilyEntrySpec::Serif,
            Self::Mono => FontFamilyEntrySpec::Mono,
            Self::Named(s) => FontFamilyEntrySpec::Named(Arc::from(s.as_ref())),
        }
    }

    pub fn resolve(&self) -> FontFamilyEntry {
        match self {
            Self::Sans => FontFamilyEntry::Sans,
            Self::Serif => FontFamilyEntry::Serif,
            Self::Mono => FontFamilyEntry::Mono,
            Self::Named(s) => FontFamilyEntry::Named(S::to_cow_str(s)),
        }
    }
}

/// Authored CSS `content` property.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ContentSpec<S: Storage> {
    Normal,
    None,
    Text(S::Str),
    OpenQuote,
    CloseQuote,
}

impl Copy for ContentSpec<StaticStorage> {}

impl<S: Storage> ContentSpec<S> {
    pub fn to_owned_spec(&self) -> ContentSpec<OwnedStorage> {
        match self {
            Self::Normal => ContentSpec::Normal,
            Self::None => ContentSpec::None,
            Self::Text(s) => ContentSpec::Text(Arc::from(s.as_ref())),
            Self::OpenQuote => ContentSpec::OpenQuote,
            Self::CloseQuote => ContentSpec::CloseQuote,
        }
    }

    pub fn resolve(&self) -> ResolvedContent {
        match self {
            Self::Normal => ResolvedContent::Normal,
            Self::None => ResolvedContent::None,
            Self::Text(s) => ResolvedContent::Text(S::to_cow_str(s)),
            Self::OpenQuote => ResolvedContent::OpenQuote,
            Self::CloseQuote => ResolvedContent::CloseQuote,
        }
    }
}

/// Resolved CSS `content` value stored in `ComputedTextReset`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub enum ResolvedContent {
    #[default]
    Normal,
    None,
    Text(CowStr),
    OpenQuote,
    CloseQuote,
}

/// Authored CSS `list-style-type`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ListStyleTypeSpec<S: Storage> {
    None,
    Disc,
    Decimal,
    CounterName(S::Str),
    Literal(S::Str),
}

impl Copy for ListStyleTypeSpec<StaticStorage> {}

impl<S: Storage> ListStyleTypeSpec<S> {
    pub fn to_owned_spec(&self) -> ListStyleTypeSpec<OwnedStorage> {
        match self {
            Self::None => ListStyleTypeSpec::None,
            Self::Disc => ListStyleTypeSpec::Disc,
            Self::Decimal => ListStyleTypeSpec::Decimal,
            Self::CounterName(s) => ListStyleTypeSpec::CounterName(Arc::from(s.as_ref())),
            Self::Literal(s) => ListStyleTypeSpec::Literal(Arc::from(s.as_ref())),
        }
    }

    pub fn resolve(&self) -> ResolvedListStyleType {
        match self {
            Self::None => ResolvedListStyleType::None,
            Self::Disc => ResolvedListStyleType::Disc,
            Self::Decimal => ResolvedListStyleType::Decimal,
            Self::CounterName(s) => ResolvedListStyleType::CounterName(S::to_cow_str(s)),
            Self::Literal(s) => ResolvedListStyleType::Literal(S::to_cow_str(s)),
        }
    }
}

/// Resolved CSS `list-style-type` stored in `TextEnv` / `ComputedText`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub enum ResolvedListStyleType {
    #[default]
    None,
    Disc,
    Decimal,
    CounterName(CowStr),
    Literal(CowStr),
}

/// CSS Counter Styles Level 3 predefined counter style table plus custom string markers.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CounterStyle {
    None,
    Disc,
    Circle,
    Square,
    Decimal,
    DecimalLeadingZero,
    LowerAlpha,
    UpperAlpha,
    LowerRoman,
    UpperRoman,
    LowerGreek,
    DisclosureOpen,
    DisclosureClosed,
    CustomString(CowStr),
}

impl CounterStyle {
    /// Parses a standard CSS Counter Styles Level 3 predefined keyword identifier.
    /// Returns `None` for unknown unquoted identifiers so invalid `list-[foo]` tokens fail cleanly.
    pub fn from_keyword(kw: &str) -> Option<Self> {
        match kw.trim().to_ascii_lowercase().as_str() {
            "none" => Some(Self::None),
            "disc" => Some(Self::Disc),
            "circle" => Some(Self::Circle),
            "square" => Some(Self::Square),
            "decimal" => Some(Self::Decimal),
            "decimal-leading-zero" => Some(Self::DecimalLeadingZero),
            "lower-alpha" | "lower-latin" => Some(Self::LowerAlpha),
            "upper-alpha" | "upper-latin" => Some(Self::UpperAlpha),
            "lower-roman" => Some(Self::LowerRoman),
            "upper-roman" => Some(Self::UpperRoman),
            "lower-greek" => Some(Self::LowerGreek),
            "disclosure-open" => Some(Self::DisclosureOpen),
            "disclosure-closed" => Some(Self::DisclosureClosed),
            _ => None,
        }
    }

    /// Converts a [`ResolvedListStyleType`] into a typed [`CounterStyle`].
    pub fn from_resolved(resolved: &ResolvedListStyleType) -> Self {
        match resolved {
            ResolvedListStyleType::None => Self::None,
            ResolvedListStyleType::Disc => Self::Disc,
            ResolvedListStyleType::Decimal => Self::Decimal,
            ResolvedListStyleType::CounterName(name) => {
                Self::from_keyword(name.as_ref()).unwrap_or(Self::None)
            }
            ResolvedListStyleType::Literal(lit) => Self::CustomString(lit.clone()),
        }
    }

    /// Returns `true` for vector-drawn symbolic shapes (`disc`, `circle`, `square`).
    #[inline]
    pub const fn is_symbolic_shape(&self) -> bool {
        matches!(self, Self::Disc | Self::Circle | Self::Square)
    }

    /// Formats the 0-based list item index `idx` into its rendered marker string (including
    /// CSS suffix `.` for numeric/alphabetic/roman/greek counters, and RTL visual punctuation).
    pub fn format_marker(&self, idx: usize, is_rtl: bool) -> Option<String> {
        let n = idx + 1;
        let with_dot = |body: String| {
            if is_rtl {
                format!(".{body}")
            } else {
                format!("{body}.")
            }
        };
        match self {
            Self::None => None,
            Self::Disc => Some(String::from("\u{2022}")),
            Self::Circle => Some(String::from("\u{25E6}")),
            Self::Square => Some(String::from("\u{25AA}")),
            Self::Decimal => Some(with_dot(n.to_string())),
            Self::DecimalLeadingZero => Some(with_dot(format!("{n:02}"))),
            Self::LowerAlpha => Some(with_dot(format_alpha(n, false))),
            Self::UpperAlpha => Some(with_dot(format_alpha(n, true))),
            Self::LowerRoman => Some(with_dot(format_roman(n, false))),
            Self::UpperRoman => Some(with_dot(format_roman(n, true))),
            Self::LowerGreek => Some(with_dot(format_lower_greek(n))),
            Self::DisclosureOpen => Some(String::from("\u{25BE}")),
            Self::DisclosureClosed => Some(if is_rtl {
                String::from("\u{25C2}")
            } else {
                String::from("\u{25B8}")
            }),
            Self::CustomString(s) => Some(s.as_ref().to_owned()),
        }
    }
}

fn format_alpha(mut n: usize, upper: bool) -> String {
    if n == 0 {
        return String::from("0");
    }
    let base = if upper { b'A' } else { b'a' };
    let mut chars = Vec::new();
    while n > 0 {
        n -= 1;
        chars.push((base + (n % 26) as u8) as char);
        n /= 26;
    }
    chars.reverse();
    chars.into_iter().collect()
}

fn format_lower_greek(mut n: usize) -> String {
    const GREEK: [char; 24] = [
        '\u{03B1}', '\u{03B2}', '\u{03B3}', '\u{03B4}', '\u{03B5}', '\u{03B6}',
        '\u{03B7}', '\u{03B8}', '\u{03B9}', '\u{03BA}', '\u{03BB}', '\u{03BC}',
        '\u{03BD}', '\u{03BE}', '\u{03BF}', '\u{03C0}', '\u{03C1}', '\u{03C3}',
        '\u{03C4}', '\u{03C5}', '\u{03C6}', '\u{03C7}', '\u{03C8}', '\u{03C9}',
    ];
    if n == 0 {
        return String::from("0");
    }
    let mut chars = Vec::new();
    while n > 0 {
        n -= 1;
        chars.push(GREEK[n % 24]);
        n /= 24;
    }
    chars.reverse();
    chars.into_iter().collect()
}

fn format_roman(mut n: usize, upper: bool) -> String {
    if n == 0 || n >= 4000 {
        return n.to_string();
    }
    const TABLE: &[(usize, &str)] = &[
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut out = String::new();
    for &(val, sym) in TABLE {
        while n >= val {
            out.push_str(sym);
            n -= val;
        }
    }
    if upper {
        out
    } else {
        out.to_ascii_lowercase()
    }
}

// ============================================================================
// Interactivity & Motion Expressions
// ============================================================================

/// Authored CSS `cursor` value.
#[derive(Debug, Clone, PartialEq)]
pub enum CursorSpec<S: Storage> {
    Keyword(Cursor),
    Url {
        src: ImageSource<S>,
        hotspot: Option<(f32, f32)>,
        fallback: Cursor,
    },
}

impl Copy for CursorSpec<StaticStorage> {}

impl<S: Storage> CursorSpec<S> {
    pub fn to_owned_spec(&self) -> CursorSpec<OwnedStorage> {
        match self {
            Self::Keyword(c) => CursorSpec::Keyword(*c),
            Self::Url {
                src,
                hotspot,
                fallback,
            } => CursorSpec::Url {
                src: src.to_owned_source(),
                hotspot: *hotspot,
                fallback: *fallback,
            },
        }
    }

    pub fn resolve(&self) -> ResolvedCursor {
        match self {
            Self::Keyword(c) => ResolvedCursor::Keyword(*c),
            Self::Url {
                src,
                hotspot,
                fallback,
            } => ResolvedCursor::Url {
                src: crate::values::resolve_image_source(src),
                hotspot: *hotspot,
                fallback: *fallback,
            },
        }
    }
}

/// Resolved CSS `cursor` stored in `ComputedInteraction`.
#[derive(Debug, Clone, PartialEq)]
pub enum ResolvedCursor {
    Keyword(Cursor),
    Url {
        src: ResolvedImageSource,
        hotspot: Option<(f32, f32)>,
        fallback: Cursor,
    },
}

impl Default for ResolvedCursor {
    #[inline]
    fn default() -> Self {
        Self::Keyword(Cursor::Auto)
    }
}

impl ResolvedCursor {
    #[inline]
    pub const fn fallback_keyword(&self) -> Cursor {
        match self {
            Self::Keyword(c) => *c,
            Self::Url { fallback, .. } => *fallback,
        }
    }
}

/// Authored CSS `scrollbar-color`.
#[derive(Debug, Clone, PartialEq)]
pub enum ScrollbarColorsSpec<S: Storage> {
    Auto,
    Custom {
        thumb: Option<ColorExpr<S>>,
        track: Option<ColorExpr<S>>,
        resets_prior: bool,
    },
}

impl Copy for ScrollbarColorsSpec<StaticStorage> {}

impl<S: Storage> ScrollbarColorsSpec<S> {
    pub fn to_owned_spec(&self) -> ScrollbarColorsSpec<OwnedStorage> {
        match self {
            Self::Auto => ScrollbarColorsSpec::Auto,
            Self::Custom {
                thumb,
                track,
                resets_prior,
            } => ScrollbarColorsSpec::Custom {
                thumb: thumb.as_ref().map(ColorExpr::to_owned_expr),
                track: track.as_ref().map(ColorExpr::to_owned_expr),
                resets_prior: *resets_prior,
            },
        }
    }
}

/// Resolved CSS `scrollbar-color` stored in `ComputedInteraction`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ResolvedScrollbarColors {
    #[default]
    Auto,
    Custom {
        thumb: IssColor,
        track: IssColor,
    },
}

/// Authored CSS color or `auto` keyword (`accent-color`, `caret-color`).
#[derive(Debug, Clone, PartialEq)]
pub enum ColorOrAuto<S: Storage> {
    Auto,
    Color(ColorExpr<S>),
}

impl Copy for ColorOrAuto<StaticStorage> {}

impl<S: Storage> ColorOrAuto<S> {
    pub fn to_owned_expr(&self) -> ColorOrAuto<OwnedStorage> {
        match self {
            Self::Auto => ColorOrAuto::Auto,
            Self::Color(c) => ColorOrAuto::Color(c.to_owned_expr()),
        }
    }
}

/// Typed CSS timing function.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum EasingSpec {
    #[default]
    Initial,
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
    CubicBezier([f32; 4]),
    Steps {
        count: u16,
        pos: StepPosition,
    },
}

impl EasingSpec {
    #[inline]
    pub const fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
        Self::CubicBezier([x1, y1, x2, y2])
    }
}

/// Authored CSS `transition-property` target.
#[derive(Debug, Clone, PartialEq)]
pub enum TransitionTargetSpec<S: Storage> {
    None,
    Default,
    All,
    Colors,
    Opacity,
    Shadow,
    Transform,
    Props(S::Slice<PropId>),
}

impl Copy for TransitionTargetSpec<StaticStorage> {}

impl<S: Storage> TransitionTargetSpec<S> {
    pub fn to_owned_spec(&self) -> TransitionTargetSpec<OwnedStorage> {
        match self {
            Self::None => TransitionTargetSpec::None,
            Self::Default => TransitionTargetSpec::Default,
            Self::All => TransitionTargetSpec::All,
            Self::Colors => TransitionTargetSpec::Colors,
            Self::Opacity => TransitionTargetSpec::Opacity,
            Self::Shadow => TransitionTargetSpec::Shadow,
            Self::Transform => TransitionTargetSpec::Transform,
            Self::Props(props) => TransitionTargetSpec::Props(Arc::from(props.as_ref())),
        }
    }

    pub fn resolve(&self) -> ResolvedTransitionTarget {
        match self {
            Self::None => ResolvedTransitionTarget::None,
            Self::Default => ResolvedTransitionTarget::Default,
            Self::All => ResolvedTransitionTarget::All,
            Self::Colors => ResolvedTransitionTarget::Colors,
            Self::Opacity => ResolvedTransitionTarget::Opacity,
            Self::Shadow => ResolvedTransitionTarget::Shadow,
            Self::Transform => ResolvedTransitionTarget::Transform,
            Self::Props(props) => ResolvedTransitionTarget::Props(S::to_small_copy_cow(props)),
        }
    }
}

/// Resolved CSS `transition-property` target stored in `ComputedAnimation`.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum ResolvedTransitionTarget {
    #[default]
    None,
    Default,
    All,
    Colors,
    Opacity,
    Shadow,
    Transform,
    Props(SmallCopyCow<PropId, 4>),
}

/// Authored CSS `animation` specification.
#[derive(Debug, Clone, PartialEq)]
pub enum AnimationSpec<S: Storage> {
    None,
    Spin,
    Ping,
    Pulse,
    Bounce,
    Custom {
        name: S::Str,
        duration_ms: f32,
        delay_ms: f32,
        timing: EasingSpec,
        iterations: f32,
    },
}

impl Copy for AnimationSpec<StaticStorage> {}

impl<S: Storage> AnimationSpec<S> {
    pub fn to_owned_spec(&self) -> AnimationSpec<OwnedStorage> {
        match self {
            Self::None => AnimationSpec::None,
            Self::Spin => AnimationSpec::Spin,
            Self::Ping => AnimationSpec::Ping,
            Self::Pulse => AnimationSpec::Pulse,
            Self::Bounce => AnimationSpec::Bounce,
            Self::Custom {
                name,
                duration_ms,
                delay_ms,
                timing,
                iterations,
            } => AnimationSpec::Custom {
                name: Arc::from(name.as_ref()),
                duration_ms: *duration_ms,
                delay_ms: *delay_ms,
                timing: *timing,
                iterations: *iterations,
            },
        }
    }

    pub fn resolve(&self) -> ResolvedAnimationSpec {
        match self {
            Self::None => ResolvedAnimationSpec::None,
            Self::Spin => ResolvedAnimationSpec::Spin,
            Self::Ping => ResolvedAnimationSpec::Ping,
            Self::Pulse => ResolvedAnimationSpec::Pulse,
            Self::Bounce => ResolvedAnimationSpec::Bounce,
            Self::Custom {
                name,
                duration_ms,
                delay_ms,
                timing,
                iterations,
            } => ResolvedAnimationSpec::Custom {
                name: S::to_cow_str(name),
                duration_ms: *duration_ms,
                delay_ms: *delay_ms,
                timing: *timing,
                iterations: *iterations,
            },
        }
    }
}

/// Resolved CSS `animation` specification stored in `ComputedAnimation`.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum ResolvedAnimationSpec {
    #[default]
    None,
    Spin,
    Ping,
    Pulse,
    Bounce,
    Custom {
        name: CowStr,
        duration_ms: f32,
        delay_ms: f32,
        timing: EasingSpec,
        iterations: f32,
    },
}

// ============================================================================
// Grid, Ring, Outline & SVG Paint Specs
// ============================================================================

/// Non-recursive CSS Grid track bound used inside `minmax(min, max)` and track sizing.
#[derive(Debug, Clone, PartialEq)]
pub enum GridTrackBoundSpec<S: Storage> {
    Auto,
    MinContent,
    MaxContent,
    Fr(f32),
    Length(LengthExpr<S>),
}

impl Copy for GridTrackBoundSpec<StaticStorage> {}

impl<S: Storage> GridTrackBoundSpec<S> {
    /// Returns `true` when the bound depends on live units or tokens.
    pub fn has_live_unit(&self) -> bool {
        match self {
            Self::Length(l) => l.has_live_unit(),
            Self::Auto | Self::MinContent | Self::MaxContent | Self::Fr(_) => false,
        }
    }
}

impl<S: Storage> GridTrackBoundSpec<S> {
    pub fn to_owned_spec(&self) -> GridTrackBoundSpec<OwnedStorage> {
        match self {
            Self::Auto => GridTrackBoundSpec::Auto,
            Self::MinContent => GridTrackBoundSpec::MinContent,
            Self::MaxContent => GridTrackBoundSpec::MaxContent,
            Self::Fr(f) => GridTrackBoundSpec::Fr(*f),
            Self::Length(l) => GridTrackBoundSpec::Length(l.to_owned_expr()),
        }
    }
}

/// Resolved non-recursive CSS Grid track bound.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum ResolvedGridTrackBound {
    #[default]
    Auto,
    MinContent,
    MaxContent,
    Fr(f32),
    Length(ResolvedLength),
}

/// Authored CSS Grid track sizing specification.
#[derive(Debug, Clone, PartialEq)]
pub enum GridTrackSpec<S: Storage> {
    Auto,
    MinContent,
    MaxContent,
    Fr(f32),
    Length(LengthExpr<S>),
    MinMax {
        min: GridTrackBoundSpec<S>,
        max: GridTrackBoundSpec<S>,
    },
}

impl Copy for GridTrackSpec<StaticStorage> {}

impl<S: Storage> GridTrackSpec<S> {
    /// Returns `true` when the track size depends on live units or tokens.
    pub fn has_live_unit(&self) -> bool {
        match self {
            Self::Length(l) => l.has_live_unit(),
            Self::MinMax { min, max } => min.has_live_unit() || max.has_live_unit(),
            Self::Auto | Self::MinContent | Self::MaxContent | Self::Fr(_) => false,
        }
    }
}

impl<S: Storage> GridTrackSpec<S> {
    pub fn to_owned_spec(&self) -> GridTrackSpec<OwnedStorage> {
        match self {
            Self::Auto => GridTrackSpec::Auto,
            Self::MinContent => GridTrackSpec::MinContent,
            Self::MaxContent => GridTrackSpec::MaxContent,
            Self::Fr(f) => GridTrackSpec::Fr(*f),
            Self::Length(l) => GridTrackSpec::Length(l.to_owned_expr()),
            Self::MinMax { min, max } => GridTrackSpec::MinMax {
                min: min.to_owned_spec(),
                max: max.to_owned_spec(),
            },
        }
    }
}

/// Resolved CSS Grid track stored in `ComputedLayout`.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum ResolvedGridTrack {
    #[default]
    Auto,
    MinContent,
    MaxContent,
    Fr(f32),
    Length(ResolvedLength),
    MinMax {
        min: ResolvedGridTrackBound,
        max: ResolvedGridTrackBound,
    },
}

/// Newtype wrapper for authored `container-name` (`Option<S::Str>`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct ContainerNameSpec<S: Storage>(pub Option<S::Str>);

impl Copy for ContainerNameSpec<StaticStorage> {}

impl<S: Storage> ContainerNameSpec<S> {
    pub fn to_owned_spec(&self) -> ContainerNameSpec<OwnedStorage> {
        ContainerNameSpec(self.0.as_ref().map(|s| Arc::from(s.as_ref())))
    }

    pub fn resolve(&self) -> Option<CowStr> {
        self.0.as_ref().map(S::to_cow_str)
    }
}

/// Newtype wrapper for out-of-line authored `clip-path` (`S::Ref<ClipShapeSpec<S>>`).
#[derive(Debug, Clone, PartialEq)]
#[repr(transparent)]
pub struct ClipPathSpec<S: Storage>(pub S::Ref<crate::values::ClipShapeSpec<S>>);

impl Copy for ClipPathSpec<StaticStorage> {}

impl<S: Storage> ClipPathSpec<S> {
    /// Returns `true` when any authored length depends on live units or tokens.
    pub fn has_live_unit(&self) -> bool {
        self.0.has_live_unit()
    }
}

impl<S: Storage> ClipPathSpec<S> {
    pub fn to_owned_spec(&self) -> ClipPathSpec<OwnedStorage> {
        ClipPathSpec(Arc::new((*self.0).to_owned_spec()))
    }
}

/// Newtype wrapper for authored `font-family` stack (`S::Slice<FontFamilyEntrySpec<S>>`).
#[derive(Debug, Clone, PartialEq)]
#[repr(transparent)]
pub struct FontFamilyStackSpec<S: Storage>(pub S::Slice<FontFamilyEntrySpec<S>>);

impl Copy for FontFamilyStackSpec<StaticStorage> {}

impl<S: Storage> FontFamilyStackSpec<S> {
    pub fn to_owned_spec(&self) -> FontFamilyStackSpec<OwnedStorage> {
        let owned: Vec<FontFamilyEntrySpec<OwnedStorage>> = self
            .0
            .as_ref()
            .iter()
            .map(FontFamilyEntrySpec::to_owned_spec)
            .collect();
        FontFamilyStackSpec(Arc::from(owned))
    }
}

/// Newtype wrapper for authored `font-feature-settings` (`S::Slice<FontFeatureTag>`).
#[derive(Debug, Clone, PartialEq)]
#[repr(transparent)]
pub struct FontFeatureListSpec<S: Storage>(pub S::Slice<crate::values::FontFeatureTag>);

impl Copy for FontFeatureListSpec<StaticStorage> {}

impl<S: Storage> FontFeatureListSpec<S> {
    pub fn to_owned_spec(&self) -> FontFeatureListSpec<OwnedStorage> {
        FontFeatureListSpec(Arc::from(self.0.as_ref()))
    }
}

/// CSS Grid auto-repeat keyword (`repeat(auto-fit, ...)` vs `repeat(auto-fill, ...)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum GridAutoRepeatKind {
    AutoFit = 0,
    AutoFill = 1,
}

/// Authored CSS `grid-template-columns` / `grid-template-rows`.
#[derive(Debug, Clone, PartialEq)]
pub enum GridTemplateSpec<S: Storage> {
    None,
    Subgrid,
    RepeatEqual(u16),
    Tracks(S::Slice<GridTrackSpec<S>>),
    AutoRepeat {
        kind: GridAutoRepeatKind,
        tracks: S::Slice<GridTrackSpec<S>>,
    },
}

impl Copy for GridTemplateSpec<StaticStorage> {}

impl<S: Storage> GridTemplateSpec<S> {
    /// Returns `true` when any track size depends on live units or tokens.
    pub fn has_live_unit(&self) -> bool {
        match self {
            Self::None | Self::Subgrid | Self::RepeatEqual(_) => false,
            Self::Tracks(ts) | Self::AutoRepeat { tracks: ts, .. } => {
                ts.as_ref().iter().any(GridTrackSpec::has_live_unit)
            }
        }
    }
}

impl<S: Storage> GridTemplateSpec<S> {
    pub fn to_owned_spec(&self) -> GridTemplateSpec<OwnedStorage> {
        match self {
            Self::None => GridTemplateSpec::None,
            Self::Subgrid => GridTemplateSpec::Subgrid,
            Self::RepeatEqual(n) => GridTemplateSpec::RepeatEqual(*n),
            Self::Tracks(ts) => {
                let owned: Vec<GridTrackSpec<OwnedStorage>> =
                    ts.as_ref().iter().map(GridTrackSpec::to_owned_spec).collect();
                GridTemplateSpec::Tracks(Arc::from(owned))
            }
            Self::AutoRepeat { kind, tracks } => {
                let owned: Vec<GridTrackSpec<OwnedStorage>> = tracks
                    .as_ref()
                    .iter()
                    .map(GridTrackSpec::to_owned_spec)
                    .collect();
                GridTemplateSpec::AutoRepeat {
                    kind: *kind,
                    tracks: Arc::from(owned),
                }
            }
        }
    }
}

/// Resolved CSS `grid-template-columns` / `grid-template-rows`.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Default)]
pub enum ResolvedGridTemplate {
    #[default]
    None,
    Subgrid,
    RepeatEqual(u16),
    Tracks(crate::storage::SmallCow<ResolvedGridTrack, 4>),
    AutoRepeat {
        kind: GridAutoRepeatKind,
        tracks: crate::storage::SmallCow<ResolvedGridTrack, 4>,
    },
}

/// Authored Tailwind v4 `ring-*` and `inset-ring-*` declaration (composable right-biased slots).
#[derive(Debug, Clone, PartialEq)]
pub struct RingDecl<S: Storage> {
    pub width: Option<LengthExpr<S>>,
    pub color: Option<ColorExpr<S>>,
    pub inset: Option<bool>,
    pub inset_width: Option<LengthExpr<S>>,
    pub inset_color: Option<ColorExpr<S>>,
}

impl Copy for RingDecl<StaticStorage> {}

impl<S: Storage> RingDecl<S> {
    /// Returns `true` when a ring width depends on live units or tokens.
    pub fn has_live_unit(&self) -> bool {
        self.width.as_ref().is_some_and(LengthExpr::has_live_unit)
            || self.inset_width.as_ref().is_some_and(LengthExpr::has_live_unit)
    }
}

impl<S: Storage> RingDecl<S> {
    pub const fn empty() -> Self {
        Self {
            width: None,
            color: None,
            inset: None,
            inset_width: None,
            inset_color: None,
        }
    }

    pub fn to_owned_decl(&self) -> RingDecl<OwnedStorage> {
        RingDecl {
            width: self.width.as_ref().map(LengthExpr::to_owned_expr),
            color: self.color.as_ref().map(ColorExpr::to_owned_expr),
            inset: self.inset,
            inset_width: self.inset_width.as_ref().map(LengthExpr::to_owned_expr),
            inset_color: self.inset_color.as_ref().map(ColorExpr::to_owned_expr),
        }
    }
}

impl RingDecl<OwnedStorage> {
    pub fn overlay(&self, other: &Self) -> Self {
        Self {
            width: other.width.clone().or_else(|| self.width.clone()),
            color: other.color.clone().or_else(|| self.color.clone()),
            inset: other.inset.or(self.inset),
            inset_width: other.inset_width.clone().or_else(|| self.inset_width.clone()),
            inset_color: other.inset_color.clone().or_else(|| self.inset_color.clone()),
        }
    }
}

/// Resolved outline stored in `ComputedSurface`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedOutline {
    pub width_px: f32,
    pub style: OutlineStyle,
    pub color: IssColor,
    pub offset_px: f32,
}

/// Resolved CSS `column-rule` stored in `ComputedSurface`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedColumnRule {
    pub width_px: f32,
    pub style: crate::style::BorderStyle,
    pub color: IssColor,
}

/// Resolved ring stored in `ComputedSurface`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedRing {
    pub width_px: f32,
    pub color: IssColor,
    pub inset: bool,
    pub inset_width_px: f32,
    pub inset_color: IssColor,
}

/// Authored SVG `fill` / `stroke` paint expression.
#[derive(Debug, Clone, PartialEq)]
pub enum SvgPaintSpec<S: Storage> {
    Unset,
    None,
    Inherit,
    Current,
    Color(ColorExpr<S>),
}

impl Copy for SvgPaintSpec<StaticStorage> {}

impl<S: Storage> SvgPaintSpec<S> {
    pub fn to_owned_spec(&self) -> SvgPaintSpec<OwnedStorage> {
        match self {
            Self::Unset => SvgPaintSpec::Unset,
            Self::None => SvgPaintSpec::None,
            Self::Inherit => SvgPaintSpec::Inherit,
            Self::Current => SvgPaintSpec::Current,
            Self::Color(c) => SvgPaintSpec::Color(c.to_owned_expr()),
        }
    }

    /// Resolves against `current_color` and tokens, choosing the light branch of `light-dark()`
    /// (see [`Self::resolve_with_scheme`]).
    pub fn resolve_with_tokens<F>(
        &self,
        current_color: IssColor,
        lookup_token: F,
    ) -> Option<SvgPaint>
    where
        F: Fn(crate::token::TokenId) -> Option<IssColor>,
    {
        self.resolve_with_scheme(current_color, false, lookup_token)
    }

    /// Resolves against `current_color` and tokens, picking the `dark` branch of `light-dark()`
    /// when the element's used `color-scheme` is dark.
    pub fn resolve_with_scheme<F>(
        &self,
        current_color: IssColor,
        dark_scheme: bool,
        lookup_token: F,
    ) -> Option<SvgPaint>
    where
        F: Fn(crate::token::TokenId) -> Option<IssColor>,
    {
        match self {
            Self::Unset => None,
            Self::None => Some(SvgPaint::None),
            Self::Inherit => Some(SvgPaint::Inherit),
            Self::Current => Some(SvgPaint::Current),
            Self::Color(c) => c
                .resolve_with_scheme(current_color, current_color, dark_scheme, lookup_token)
                .map(SvgPaint::Color),
        }
    }
}

/// Authored CSS time expression (`transition-duration`, `transition-delay`) supporting concrete ms,
/// `initial`, and live `var(--token)` theme bindings.
#[derive(Debug, Clone, PartialEq)]
pub enum DurationExpr<S: Storage> {
    Ms(f32),
    Initial,
    Token {
        token: crate::token::TokenRef<S>,
        fallback_ms: Option<f32>,
    },
}

impl Copy for DurationExpr<StaticStorage> {}

impl<S: Storage> DurationExpr<S> {
    pub fn to_owned_expr(&self) -> DurationExpr<OwnedStorage> {
        match self {
            Self::Ms(ms) => DurationExpr::Ms(*ms),
            Self::Initial => DurationExpr::Initial,
            Self::Token { token, fallback_ms } => DurationExpr::Token {
                token: token.to_owned_ref(),
                fallback_ms: *fallback_ms,
            },
        }
    }

    pub fn resolve(&self, tokens: &crate::token::TokenTable, default_ms: f32) -> f32 {
        match self {
            Self::Ms(ms) => *ms,
            Self::Initial => 0.0,
            Self::Token { token, fallback_ms } => {
                if let Some(crate::token::TokenValue::Number(ms)) = tokens.get(token.id) {
                    return *ms;
                }
                fallback_ms.unwrap_or(default_ms)
            }
        }
    }
}

/// Authored `border-image-source` (`none` or typed gradient/image).
#[derive(Debug, Clone, PartialEq)]
pub enum BorderImageSourceSpec<S: Storage> {
    None,
    Image(S::Ref<super::PaintImageSpec<S>>),
}

impl Copy for BorderImageSourceSpec<StaticStorage> {}

impl<S: Storage> BorderImageSourceSpec<S> {
    pub fn to_owned_spec(&self) -> BorderImageSourceSpec<OwnedStorage> {
        match self {
            Self::None => BorderImageSourceSpec::None,
            Self::Image(img) => BorderImageSourceSpec::Image(Arc::new((**img).to_owned_spec())),
        }
    }
}

/// One side of CSS `border-image-slice` (`<number>` or `<percentage>`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BorderImageSliceDim {
    Number(f32),
    Percent(f32),
}

/// Authored & resolved CSS `border-image-slice` (`[top, right, bottom, left]` + `fill`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BorderImageSliceSpec {
    pub sides: [BorderImageSliceDim; 4],
    pub fill: bool,
}

impl BorderImageSliceSpec {
    pub const DEFAULT: Self = Self {
        sides: [BorderImageSliceDim::Percent(100.0); 4],
        fill: false,
    };
}

impl Default for BorderImageSliceSpec {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// One side of authored CSS `border-image-width`.
#[derive(Debug, Clone, PartialEq)]
pub enum BorderImageWidthDim<S: Storage> {
    Number(f32),
    Length(LengthExpr<S>),
    Auto,
}

impl Copy for BorderImageWidthDim<StaticStorage> {}

impl<S: Storage> BorderImageWidthDim<S> {
    pub fn to_owned_dim(&self) -> BorderImageWidthDim<OwnedStorage> {
        match self {
            Self::Number(n) => BorderImageWidthDim::Number(*n),
            Self::Length(l) => BorderImageWidthDim::Length(l.to_owned_expr()),
            Self::Auto => BorderImageWidthDim::Auto,
        }
    }
}

/// Authored CSS `border-image-width` (`[top, right, bottom, left]`).
#[derive(Debug, Clone, PartialEq)]
pub struct BorderImageWidthSpec<S: Storage> {
    pub sides: [BorderImageWidthDim<S>; 4],
}

impl Copy for BorderImageWidthSpec<StaticStorage> {}

impl<S: Storage> BorderImageWidthSpec<S> {
    pub fn to_owned_spec(&self) -> BorderImageWidthSpec<OwnedStorage> {
        BorderImageWidthSpec {
            sides: [
                self.sides[0].to_owned_dim(),
                self.sides[1].to_owned_dim(),
                self.sides[2].to_owned_dim(),
                self.sides[3].to_owned_dim(),
            ],
        }
    }
}

/// One side of resolved CSS `border-image-width`.
#[derive(Debug, Clone, PartialEq)]
pub enum ResolvedBorderImageWidthDim {
    Number(f32),
    Length(ResolvedLength),
    Auto,
}

/// Resolved CSS `border-image-width` (`[top, right, bottom, left]`).
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedBorderImageWidth {
    pub sides: [ResolvedBorderImageWidthDim; 4],
}

impl ResolvedBorderImageWidth {
    pub const ONE: Self = Self {
        sides: [
            ResolvedBorderImageWidthDim::Number(1.0),
            ResolvedBorderImageWidthDim::Number(1.0),
            ResolvedBorderImageWidthDim::Number(1.0),
            ResolvedBorderImageWidthDim::Number(1.0),
        ],
    };
}

impl Default for ResolvedBorderImageWidth {
    fn default() -> Self {
        Self::ONE
    }
}

/// One side of authored CSS `border-image-outset`.
#[derive(Debug, Clone, PartialEq)]
pub enum BorderImageOutsetDim<S: Storage> {
    Number(f32),
    Length(LengthExpr<S>),
}

impl Copy for BorderImageOutsetDim<StaticStorage> {}

impl<S: Storage> BorderImageOutsetDim<S> {
    pub fn to_owned_dim(&self) -> BorderImageOutsetDim<OwnedStorage> {
        match self {
            Self::Number(n) => BorderImageOutsetDim::Number(*n),
            Self::Length(l) => BorderImageOutsetDim::Length(l.to_owned_expr()),
        }
    }
}

/// Authored CSS `border-image-outset` (`[top, right, bottom, left]`).
#[derive(Debug, Clone, PartialEq)]
pub struct BorderImageOutsetSpec<S: Storage> {
    pub sides: [BorderImageOutsetDim<S>; 4],
}

impl Copy for BorderImageOutsetSpec<StaticStorage> {}

impl<S: Storage> BorderImageOutsetSpec<S> {
    pub fn to_owned_spec(&self) -> BorderImageOutsetSpec<OwnedStorage> {
        BorderImageOutsetSpec {
            sides: [
                self.sides[0].to_owned_dim(),
                self.sides[1].to_owned_dim(),
                self.sides[2].to_owned_dim(),
                self.sides[3].to_owned_dim(),
            ],
        }
    }
}

/// One side of resolved CSS `border-image-outset`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ResolvedBorderImageOutsetDim {
    Number(f32),
    Px(f32),
}

/// Resolved CSS `border-image-outset` (`[top, right, bottom, left]`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedBorderImageOutset {
    pub sides: [ResolvedBorderImageOutsetDim; 4],
}

impl ResolvedBorderImageOutset {
    pub const ZERO: Self = Self {
        sides: [ResolvedBorderImageOutsetDim::Number(0.0); 4],
    };
}

impl Default for ResolvedBorderImageOutset {
    fn default() -> Self {
        Self::ZERO
    }
}

/// CSS `border-image-repeat` tiling keyword.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BorderImageRepeatMode {
    #[default]
    Stretch,
    Repeat,
    Round,
    Space,
}

/// Authored & resolved CSS `border-image-repeat` (`x` horizontal, `y` vertical).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BorderImageRepeatSpec {
    pub x: BorderImageRepeatMode,
    pub y: BorderImageRepeatMode,
}

impl BorderImageRepeatSpec {
    pub const STRETCH: Self = Self {
        x: BorderImageRepeatMode::Stretch,
        y: BorderImageRepeatMode::Stretch,
    };
}

impl Default for BorderImageRepeatSpec {
    fn default() -> Self {
        Self::STRETCH
    }
}

/// Resolved CSS `border-image` bundle stored in `ComputedSurface`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ResolvedBorderImage {
    pub source: Option<super::PaintImage>,
    pub slice: BorderImageSliceSpec,
    pub width: ResolvedBorderImageWidth,
    pub outset: ResolvedBorderImageOutset,
    pub repeat: BorderImageRepeatSpec,
}

// Compile-time `.rodata` promotion invariants for all schema value types.
const _: () = assert!(!core::mem::needs_drop::<DurationExpr<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<BorderImageSourceSpec<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<BorderImageSliceSpec>());
const _: () = assert!(!core::mem::needs_drop::<BorderImageWidthSpec<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<BorderImageOutsetSpec<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<BorderImageRepeatSpec>());
const _: () = assert!(!core::mem::needs_drop::<BoxShadowDecl<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<SizeExpr<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<OffsetExpr<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<LineHeightExpr<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<LetterSpacingExpr<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<FontFamilyEntrySpec<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<ContentSpec<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<ListStyleTypeSpec<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<CursorSpec<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<ScrollbarColorsSpec<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<ColorOrAuto<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<EasingSpec>());
const _: () = assert!(!core::mem::needs_drop::<TransitionTargetSpec<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<AnimationSpec<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<GridTemplateSpec<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<RingDecl<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<SvgPaintSpec<StaticStorage>>());
