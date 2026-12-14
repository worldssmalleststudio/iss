//! Extended typography enums, inline cold strings, [`ColdTypography`], and [`ColdTextStrings`].

use crate::color::IssColor;
use super::OptF32;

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
    ContainerName = 20,
    CustomVars = 21,
    ClipPath = 22,
}

impl TextStrSlot {
    pub const ALL: [Self; 23] = [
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
        Self::ContainerName,
        Self::CustomVars,
        Self::ClipPath,
    ];

    /// Canonical Tailwind CSS v4 [`PropertyOrder`](super::PropertyOrder) matching each slot's
    /// corresponding preset property so arbitrary values (`mask-[...]`, `animate-[...]`,
    /// `font-[...]`, `filter-[...]`, etc.) participate in exact source-order cascade alongside
    /// their preset counterparts.
    #[inline]
    pub const fn property_order(self) -> super::PropertyOrder {
        use super::PropertyOrder as P;
        match self {
            Self::FontFamilyCustom
            | Self::FontFeatureSettings
            | Self::ListStyleTypeCustom
            | Self::ListStyleImage
            | Self::Content => P::TYPO_PROP,
            Self::MaskImageCustom | Self::ClipPath => P::MASK_STOP_AXIS,
            Self::FilterCustom => P::FILTER,
            Self::BackdropFilterCustom => P::BACKDROP_FILTER,
            Self::BgImageCustom => P::BG_IMAGE,
            Self::TransformCustom => P::TRANSFORM_FN,
            Self::TransitionPropertyCustom
            | Self::DurationCustom
            | Self::EaseCustom
            | Self::DelayCustom
            | Self::AnimationCustom => P::MOTION,
            Self::AccentColorCustom
            | Self::CaretColorCustom
            | Self::CursorCustom
            | Self::ScrollbarColorCustom
            | Self::WillChangeCustom => P::INTERACTIVITY,
            Self::ContainerName => P::CONTAINER,
            Self::CustomVars => P(0),
        }
    }

    /// Implied [`FeatureFlags`](super::FeatureFlags) for each arbitrary string slot.
    #[inline]
    pub const fn implied_features(self) -> super::FeatureFlags {
        use super::FeatureFlags as F;
        match self {
            Self::FontFamilyCustom | Self::FontFeatureSettings | Self::Content => {
                F::HAS_EXTENDED_TYPOGRAPHY
            }
            Self::ListStyleTypeCustom | Self::ListStyleImage => {
                F::HAS_EXTENDED_TYPOGRAPHY.union(F::HAS_LIST_STYLE)
            }
            Self::MaskImageCustom | Self::ClipPath => F::HAS_EFFECTS,
            Self::FilterCustom | Self::BackdropFilterCustom => F::HAS_FILTERS,
            Self::BgImageCustom => F::HAS_BG_EFFECTS,
            Self::TransformCustom => F::HAS_TRANSFORMS,
            Self::TransitionPropertyCustom
            | Self::DurationCustom
            | Self::EaseCustom
            | Self::DelayCustom
            | Self::AnimationCustom => F::HAS_ANIMATION,
            Self::AccentColorCustom
            | Self::CaretColorCustom
            | Self::CursorCustom
            | Self::ScrollbarColorCustom
            | Self::WillChangeCustom => F::HAS_INTERACTIVITY,
            Self::ContainerName => F::HAS_SELECTOR_STATE,
            Self::CustomVars => F::HAS_THEME_TOKENS,
        }
    }
}

/// Fixed-capacity `Copy` & `const`-constructible inline UTF-8 string stored inside [`ColdTypography`].
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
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
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.len as usize]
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
            || self.font_smoothing.is_some()
            || (!self.font_variant_numeric.is_empty()
                && !self
                    .font_variant_numeric
                    .contains(FontVariantNumeric::NORMAL))
            || matches!(self.text_overflow, Some(TextOverflow::Ellipsis | TextOverflow::Clip))
            || matches!(self.text_wrap, Some(TextWrap::Balance | TextWrap::Pretty))
            || matches!(self.hyphens, Some(Hyphens::Manual | Hyphens::Auto))
            || matches!(self.content, Some(ContentValue::None | ContentValue::Text))
    }

    pub(crate) fn overlay_from(&mut self, src: &Self) {
        if *self == Self::EMPTY {
            *self = *src;
            return;
        }
        if src.font_weight_custom.is_some() { self.font_weight_custom = src.font_weight_custom; }
        if src.font_smoothing.is_some() { self.font_smoothing = src.font_smoothing; }
        if src.font_stretch.is_some() { self.font_stretch = src.font_stretch; }
        if !src.font_variant_numeric.is_empty() {
            self.font_variant_numeric = self.font_variant_numeric.apply(src.font_variant_numeric);
        }
        if src.letter_spacing.is_some() { self.letter_spacing = src.letter_spacing; }
        if src.line_clamp.is_some() { self.line_clamp = src.line_clamp; }
        if src.list_style_type.is_some() { self.list_style_type = src.list_style_type; }
        if src.list_style_position.is_some() { self.list_style_position = src.list_style_position; }
        if src.list_style_image.is_some() { self.list_style_image = src.list_style_image; }
        if src.text_color_keyword.is_some() { self.text_color_keyword = src.text_color_keyword; }
        if !src.decoration_line.is_empty() {
            self.decoration_line = src.decoration_line;
        }
        if src.decoration_color.is_some() { self.decoration_color = src.decoration_color; }
        if src.decoration_style.is_some() { self.decoration_style = src.decoration_style; }
        if src.decoration_thickness.is_some() { self.decoration_thickness = src.decoration_thickness; }
        if src.underline_offset.is_some() { self.underline_offset = src.underline_offset; }
        if src.text_transform.is_some() { self.text_transform = src.text_transform; }
        if src.text_overflow.is_some() { self.text_overflow = src.text_overflow; }
        if src.text_wrap.is_some() { self.text_wrap = src.text_wrap; }
        if src.text_indent.is_some() { self.text_indent = src.text_indent; }
        if src.tab_size.is_some() { self.tab_size = src.tab_size; }
        if src.vertical_align.is_some() { self.vertical_align = src.vertical_align; }
        if src.word_break.is_some() { self.word_break = src.word_break; }
        if src.overflow_wrap.is_some() { self.overflow_wrap = src.overflow_wrap; }
        if src.hyphens.is_some() { self.hyphens = src.hyphens; }
        if src.content.is_some() { self.content = src.content; }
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

/// Static `.rodata` typography handle stored inside [`super::CompiledStyle`] (`Copy`, `const`).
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
