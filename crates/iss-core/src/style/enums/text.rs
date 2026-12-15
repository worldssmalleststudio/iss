//! Extended typography leaf value enums and bitflags.

use crate::color::IssColor;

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
    /// Internal reset-barrier bit preserving monoid associativity across `normal-nums` resets.
    /// Stripped on resolution via [`Self::resolved`].
    pub(crate) const RESETS_PRIOR: u16 = 1 << 15;

    #[inline]
    pub const fn is_empty(self) -> bool {
        (self.0 & !Self::RESETS_PRIOR) == 0
    }

    #[inline]
    pub const fn resolved(self) -> Self {
        Self(self.0 & !Self::RESETS_PRIOR)
    }

    #[inline]
    pub(crate) const fn resets_prior(self) -> bool {
        (self.0 & (Self::NORMAL.0 | Self::RESETS_PRIOR)) != 0
    }

    #[inline]
    pub(crate) const fn compose(self, other: Self) -> Self {
        if (other.0 & !Self::RESETS_PRIOR) == 0 && (other.0 & Self::RESETS_PRIOR) == 0 {
            return self;
        }
        if (other.0 & Self::NORMAL.0) != 0 {
            return Self::NORMAL;
        }
        if (other.0 & Self::RESETS_PRIOR) != 0 {
            return other;
        }
        if (self.0 & Self::NORMAL.0) != 0 {
            return Self((other.0 & !Self::NORMAL.0) | Self::RESETS_PRIOR);
        }
        let barrier = self.0 & Self::RESETS_PRIOR;
        let mut bits = self.0 & !Self::RESETS_PRIOR;
        let rhs = other.0 & !Self::RESETS_PRIOR;
        if (rhs & Self::LINING_NUMS.0) != 0 {
            bits &= !Self::OLDSTYLE_NUMS.0;
        } else if (rhs & Self::OLDSTYLE_NUMS.0) != 0 {
            bits &= !Self::LINING_NUMS.0;
        }
        if (rhs & Self::PROPORTIONAL_NUMS.0) != 0 {
            bits &= !Self::TABULAR_NUMS.0;
        } else if (rhs & Self::TABULAR_NUMS.0) != 0 {
            bits &= !Self::PROPORTIONAL_NUMS.0;
        }
        if (rhs & Self::DIAGONAL_FRACTIONS.0) != 0 {
            bits &= !Self::STACKED_FRACTIONS.0;
        } else if (rhs & Self::STACKED_FRACTIONS.0) != 0 {
            bits &= !Self::DIAGONAL_FRACTIONS.0;
        }
        Self(bits | rhs | barrier)
    }

    #[inline]
    pub(crate) const fn strip(self, rhs: Self) -> Option<Self> {
        if rhs.resets_prior() || (self.0 & Self::NORMAL.0) != 0 {
            return None;
        }
        let mut out = self.0;
        let r = rhs.0 & !Self::RESETS_PRIOR;
        if (r & Self::ORDINAL.0) != 0 {
            out &= !Self::ORDINAL.0;
        }
        if (r & Self::SLASHED_ZERO.0) != 0 {
            out &= !Self::SLASHED_ZERO.0;
        }
        if (r & (Self::LINING_NUMS.0 | Self::OLDSTYLE_NUMS.0)) != 0 {
            out &= !(Self::LINING_NUMS.0 | Self::OLDSTYLE_NUMS.0);
        }
        if (r & (Self::PROPORTIONAL_NUMS.0 | Self::TABULAR_NUMS.0)) != 0 {
            out &= !(Self::PROPORTIONAL_NUMS.0 | Self::TABULAR_NUMS.0);
        }
        if (r & (Self::DIAGONAL_FRACTIONS.0 | Self::STACKED_FRACTIONS.0)) != 0 {
            out &= !(Self::DIAGONAL_FRACTIONS.0 | Self::STACKED_FRACTIONS.0);
        }
        if out == 0 {
            None
        } else {
            Some(Self(out))
        }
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

/// CSS `text-decoration-skip-ink` (`auto`, `none`, `all`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum TextDecorationSkipInk {
    #[default]
    Auto = 1,
    None = 2,
    All = 3,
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
