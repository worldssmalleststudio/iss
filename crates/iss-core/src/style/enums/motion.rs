//! Table layout, 2D/3D transform, transition, animation, SVG paint, and a11y enums.

use crate::color::IssColor;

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

