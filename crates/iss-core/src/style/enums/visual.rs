//! Background, gradient, border/outline, and blend-mode enums.

use crate::color::IssColor;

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

    #[inline]
    pub const fn angle_deg(self) -> f32 {
        match self {
            Self::ToT => 0.0,
            Self::ToTr => 45.0,
            Self::ToR => 90.0,
            Self::ToBr => 135.0,
            Self::ToB => 180.0,
            Self::ToBl => 225.0,
            Self::ToL => 270.0,
            Self::ToTl => 315.0,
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

/// Active `background-image` kind.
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

/// CSS `border-style` supporting all 10 CSS Backgrounds & Borders Level 3 values
/// (`solid`, `dashed`, `dotted`, `double`, `hidden`, `none`, `groove`, `ridge`, `inset`, `outset`).
/// Fits in 4 bits (`1..=10`), so all 4 sides pack cleanly into 16 bits via [`BorderStyles`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum BorderStyle {
    Solid = 1,
    Dashed = 2,
    Dotted = 3,
    Double = 4,
    Hidden = 5,
    None = 6,
    Groove = 7,
    Ridge = 8,
    Inset = 9,
    Outset = 10,
}

impl BorderStyle {
    /// Decodes a 4-bit packed nibble back into a [`BorderStyle`], defaulting to `Solid`.
    #[inline]
    pub const fn from_nibble(n: u8) -> Self {
        match n & 0x0F {
            1 => Self::Solid,
            2 => Self::Dashed,
            3 => Self::Dotted,
            4 => Self::Double,
            5 => Self::Hidden,
            6 => Self::None,
            7 => Self::Groove,
            8 => Self::Ridge,
            9 => Self::Inset,
            10 => Self::Outset,
            _ => Self::Solid,
        }
    }

    /// Returns `true` when this border style collapses border width to zero (`none` or `hidden`).
    #[inline]
    pub const fn is_none_or_hidden(self) -> bool {
        matches!(self, Self::None | Self::Hidden)
    }

    /// Returns `true` for 3D beveled border styles (`groove`, `ridge`, `inset`, `outset`).
    #[inline]
    pub const fn is_3d(self) -> bool {
        matches!(self, Self::Groove | Self::Ridge | Self::Inset | Self::Outset)
    }
}

/// Compact 16-bit packed per-side CSS `border-style` (`[top, right, bottom, left]`, 4 bits/side).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct BorderStyles(u16);

impl BorderStyles {
    pub const SOLID: Self = Self::uniform(BorderStyle::Solid);

    #[inline]
    pub const fn uniform(style: BorderStyle) -> Self {
        let n = (style as u16) & 0x0F;
        Self(n | (n << 4) | (n << 8) | (n << 12))
    }

    #[inline]
    pub const fn from_sides(sides: [BorderStyle; 4]) -> Self {
        let t = (sides[0] as u16) & 0x0F;
        let r = (sides[1] as u16) & 0x0F;
        let b = (sides[2] as u16) & 0x0F;
        let l = (sides[3] as u16) & 0x0F;
        Self(t | (r << 4) | (b << 8) | (l << 12))
    }

    #[inline]
    pub const fn side(self, idx: usize) -> BorderStyle {
        BorderStyle::from_nibble(((self.0 >> ((idx & 3) * 4)) & 0x0F) as u8)
    }

    #[inline]
    pub const fn sides(self) -> [BorderStyle; 4] {
        [self.side(0), self.side(1), self.side(2), self.side(3)]
    }

    #[inline]
    pub const fn with_side(self, idx: usize, style: BorderStyle) -> Self {
        let shift = (idx & 3) * 4;
        let mask = !(0x0F_u16 << shift);
        Self((self.0 & mask) | (((style as u16) & 0x0F) << shift))
    }

    #[inline]
    pub const fn uniform_style(self) -> Option<BorderStyle> {
        let s = self.sides();
        if s[0] as u8 == s[1] as u8 && s[1] as u8 == s[2] as u8 && s[2] as u8 == s[3] as u8 {
            Some(s[0])
        } else {
            None
        }
    }

    #[inline]
    pub const fn is_all_none_or_hidden(self) -> bool {
        let s = self.sides();
        s[0].is_none_or_hidden()
            && s[1].is_none_or_hidden()
            && s[2].is_none_or_hidden()
            && s[3].is_none_or_hidden()
    }

    #[inline]
    pub const fn raw(self) -> u16 {
        self.0
    }
}

impl Default for BorderStyles {
    #[inline]
    fn default() -> Self {
        Self::SOLID
    }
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

