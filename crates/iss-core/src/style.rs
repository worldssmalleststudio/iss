//! Core style data types produced by `parse_classes` and `tw!(...)`.

use crate::color::IssColor;

/// Sizing value for width/height utilities.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum IssLength {
    /// Fixed pixel size (`w-32` -> `128.0`, `w-[180px]` -> `180.0`).
    Px(f32),
    /// `w-full` / `h-full` (`100%`).
    Full,
    /// `w-auto` / `h-auto` (shrink-to-content).
    Auto,
    /// Fractional size (`w-1/2`, `w-1/3`, `w-2/3`, `w-1/4`, `w-3/4`).
    Fraction(u16, u16),
}

/// Flex direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlexDirection {
    Row,
    Col,
}

/// Cross-axis alignment (`items-*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignItems {
    Start,
    Center,
    End,
}

/// Main-axis justification (`justify-*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JustifyContent {
    Start,
    Center,
    End,
    Between,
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

/// Overflow behavior (`overflow-visible`, `overflow-hidden`, `overflow-auto`, `overflow-x/y-auto`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overflow {
    Visible,
    Hidden,
    Auto,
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
    pub border_radius: Option<f32>,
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
}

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

    // Flexbox, Grid & Alignment
    pub display_flex: bool,
    pub flex_direction: Option<FlexDirection>,
    pub display_grid: bool,
    pub grid_cols: Option<u8>,
    pub align_items: Option<AlignItems>,
    pub justify_content: Option<JustifyContent>,
    pub flex_grow: bool,
    pub flex_shrink_zero: bool,

    // Overflow & Clipping
    pub overflow_x: Option<Overflow>,
    pub overflow_y: Option<Overflow>,

    // Backgrounds, Colors & Opacity
    pub bg: Option<IssColor>,
    pub opacity: Option<f32>,

    // Borders, Rings, Dividers & Radius
    pub border_width: Option<f32>,
    pub border_color: Option<IssColor>,
    pub border_radius: Option<f32>,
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
        display_flex: false,
        flex_direction: None,
        display_grid: false,
        grid_cols: None,
        align_items: None,
        justify_content: None,
        flex_grow: false,
        flex_shrink_zero: false,
        overflow_x: None,
        overflow_y: None,
        bg: None,
        opacity: None,
        border_width: None,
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

    /// Returns effective line-height: explicit `leading-*` overrides the Tailwind v4 paired
    /// `text-*` default line-height regardless of class ordering.
    pub fn resolved_line_height(&self) -> Option<LineHeight> {
        self.line_height
            .or_else(|| self.paired_line_height.map(LineHeight::Absolute))
    }

    /// Returns whether either overflow axis requests scrolling (`overflow-auto`, `overflow-x/y-auto`).
    pub const fn is_scrollable(&self) -> bool {
        matches!(self.overflow_x, Some(Overflow::Auto))
            || matches!(self.overflow_y, Some(Overflow::Auto))
    }

    /// Returns whether clipping is requested (`overflow-hidden`, `overflow-x/y-hidden`, or `truncate`).
    pub const fn is_clipped(&self) -> bool {
        matches!(self.overflow_x, Some(Overflow::Hidden))
            || matches!(self.overflow_y, Some(Overflow::Hidden))
            || self.truncate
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
