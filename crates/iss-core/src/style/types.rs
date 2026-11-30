//! Core scalar primitives, bitpacked flags, theme tokens, and variant keys for the ISS style IR.

use crate::color::IssColor;
use crate::palette;
use super::{
    AlignContent, AlignItems, AlignSelf, Display, FlexDirection, FlexWrap, FontFamily, FontStyle,
    FontWeight, JustifyContent, JustifyItems, JustifySelf, Overflow, Position, StyleRef, WhiteSpace,
};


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


/// Strategy controlling how Tailwind CSS v4 `dark:*` variants activate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum IssThemeMode {
    /// Follows OS/viewport `prefers-color-scheme: dark` (`IssViewport::is_dark`).
    #[default]
    System,
    /// Activates inside `.dark` class subtrees (`dark_scope` / `IssNodeState::dark()`).
    Class,
    /// Activates inside matching `data-<name>="<value>"` subtrees (e.g. `data-theme="dark"`).
    DataAttribute {
        name: &'static str,
        value: &'static str,
    },
}

impl IssThemeMode {
    /// Standard Tailwind v4 data-attribute dark mode (`[data-theme="dark"]`).
    pub const DATA_THEME_DARK: Self = Self::DataAttribute {
        name: "theme",
        value: "dark",
    };

    /// Creates a `data-theme="<value>"` dark mode strategy.
    #[inline]
    pub const fn data_theme(value: &'static str) -> Self {
        Self::DataAttribute {
            name: "theme",
            value,
        }
    }

    /// Creates a custom `data-<name>="<value>"` dark mode strategy.
    #[inline]
    pub const fn data_attr(name: &'static str, value: &'static str) -> Self {
        Self::DataAttribute { name, value }
    }

    /// Returns the CSS selector suffix appended to scoped elements for `Class` / `DataAttribute`
    /// dark mode, or `None` for `System` (which wraps in `@media (prefers-color-scheme: dark)`).
    pub fn to_css_selector_suffix(self) -> Option<String> {
        match self {
            Self::System => None,
            Self::Class => Some(String::from(
                ":where(.dark, .dark *):not(:where(.light, .light *))",
            )),
            Self::DataAttribute { name, value } => {
                let k = name.strip_prefix("data-").unwrap_or(name);
                if value != "light" {
                    Some(format!(
                        r#":where([data-{k}="{value}"], [data-{k}="{value}"] *):not(:where([data-{k}="light"], [data-{k}="light"] *))"#
                    ))
                } else {
                    Some(format!(
                        r#":where([data-{k}="{value}"], [data-{k}="{value}"] *)"#
                    ))
                }
            }
        }
    }
}

/// CSS `container-type` value set by Tailwind v4 `@container` / `@container-normal`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum ContainerType {
    #[default]
    None = 0,
    InlineSize = 1,
    Normal = 2,
}

/// Official Tailwind CSS v4 container query size scale (`@3xs` = `16rem`/`256px` .. `@7xl` = `80rem`/`1280px`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum ContainerBreakpoint {
    ThreeXs = 1,
    TwoXs = 2,
    Xs = 3,
    Sm = 4,
    Md = 5,
    Lg = 6,
    Xl = 7,
    TwoXl = 8,
    ThreeXl = 9,
    FourXl = 10,
    FiveXl = 11,
    SixXl = 12,
    SevenXl = 13,
}

impl ContainerBreakpoint {
    pub const THREE_XS_PX: f32 = 256.0;
    pub const TWO_XS_PX: f32 = 288.0;
    pub const XS_PX: f32 = 320.0;
    pub const SM_PX: f32 = 384.0;
    pub const MD_PX: f32 = 448.0;
    pub const LG_PX: f32 = 512.0;
    pub const XL_PX: f32 = 576.0;
    pub const TWO_XL_PX: f32 = 672.0;
    pub const THREE_XL_PX: f32 = 768.0;
    pub const FOUR_XL_PX: f32 = 896.0;
    pub const FIVE_XL_PX: f32 = 1024.0;
    pub const SIX_XL_PX: f32 = 1152.0;
    pub const SEVEN_XL_PX: f32 = 1280.0;

    /// Parses a Tailwind v4 container breakpoint token (`3xs`..`7xl`).
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "3xs" => Some(Self::ThreeXs),
            "2xs" => Some(Self::TwoXs),
            "xs" => Some(Self::Xs),
            "sm" => Some(Self::Sm),
            "md" => Some(Self::Md),
            "lg" => Some(Self::Lg),
            "xl" => Some(Self::Xl),
            "2xl" => Some(Self::TwoXl),
            "3xl" => Some(Self::ThreeXl),
            "4xl" => Some(Self::FourXl),
            "5xl" => Some(Self::FiveXl),
            "6xl" => Some(Self::SixXl),
            "7xl" => Some(Self::SevenXl),
            _ => None,
        }
    }

    /// Exact Tailwind CSS v4 threshold width in CSS pixels (`1rem = 16px`).
    #[inline]
    pub const fn px(self) -> f32 {
        match self {
            Self::ThreeXs => Self::THREE_XS_PX,
            Self::TwoXs => Self::TWO_XS_PX,
            Self::Xs => Self::XS_PX,
            Self::Sm => Self::SM_PX,
            Self::Md => Self::MD_PX,
            Self::Lg => Self::LG_PX,
            Self::Xl => Self::XL_PX,
            Self::TwoXl => Self::TWO_XL_PX,
            Self::ThreeXl => Self::THREE_XL_PX,
            Self::FourXl => Self::FOUR_XL_PX,
            Self::FiveXl => Self::FIVE_XL_PX,
            Self::SixXl => Self::SIX_XL_PX,
            Self::SevenXl => Self::SEVEN_XL_PX,
        }
    }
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

    /// Total number of active flag bits across `w0` (26b) + `w1` (21b) + `w2` (26b).
    pub const USED_BITS: u32 = 26 + 21 + 26;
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
    pub const fn content_value(self) -> Option<super::ContentValue> {
        match Self::get_u32(self.w1, 19, 0x3) {
            1 => Some(super::ContentValue::None),
            2 => Some(super::ContentValue::Text),
            _ => None,
        }
    }
    #[inline]
    pub const fn set_content_value(&mut self, v: Option<super::ContentValue>) {
        let code = match v {
            None => 0,
            Some(super::ContentValue::None) => 1,
            Some(super::ContentValue::Text) => 2,
        };
        self.w1 = Self::set_u32(self.w1, 19, 0x3, code);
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
    /// Core Concepts extended selector markers (`group`, `group/<name>`, `peer`, `peer/<name>`)
    /// or extended selector variants (`group-*`, `peer-*`, structural, `*:*`, `**:*`, `has-*`, `not-*`, `in-*`).
    pub const HAS_SELECTOR_STATE: Self = Self(1 << 24);
    /// Style carries at least one pseudo-element rule (`before:`, `after:`, `placeholder:`, `marker:`,
    /// `selection:`, `first-line:`, `first-letter:`, `file:`, `backdrop:`).
    pub const HAS_PSEUDO_ELEMENT: Self = Self(1 << 25);
    /// Style carries logical flow-relative spacing/border/radius/inset/alignment properties
    /// (`ps-*`, `pe-*`, `ms-*`, `me-*`, `start-*`, `end-*`, `border-s/e-*`, `rounded-s/e-*`, `text-start/end`)
    /// that flip automatically when `dir="rtl"` is active.
    pub const HAS_LOGICAL_PROPS: Self = Self(1 << 26);
    /// Style carries unresolved `dark:*` variants that evaluate live against the nearest
    /// enclosing dark/light theme scope (`dark_scope`, `light_scope`, `.dark`, `data-theme="dark"`).
    pub const HAS_DARK_VARIANT: Self = Self(1 << 27);

    /// Container-affecting feature bits (simple boxes ignore typography/list/logical flags on LTR fast path).
    pub const CONTAINER_MASK: u32 =
        !(Self::HAS_EXTENDED_TYPOGRAPHY.0 | Self::HAS_LIST_STYLE.0 | Self::HAS_LOGICAL_PROPS.0);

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

    /// Highest active standard responsive min-width threshold in CSS pixels, if any.
    #[inline]
    pub const fn min_width_px(self) -> Option<f32> {
        if self.contains(Self::XXL) {
            Some(Breakpoint::XXL_PX)
        } else if self.contains(Self::XL) {
            Some(Breakpoint::XL_PX)
        } else if self.contains(Self::LG) {
            Some(Breakpoint::LG_PX)
        } else if self.contains(Self::MD) {
            Some(Breakpoint::MD_PX)
        } else if self.contains(Self::SM) {
            Some(Breakpoint::SM_PX)
        } else {
            None
        }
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
