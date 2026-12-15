//! Responsive viewport breakpoints ([`Breakpoint`]), Tailwind CSS v4 container query types and
//! scale ([`ContainerType`], [`ContainerBreakpoint`]), and scoped dark-mode strategies
//! ([`IssThemeMode`]).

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
    ///
    /// Supports both dark subtrees inside an explicit light root (`<html data-theme="light"><div data-theme="dark">`)
    /// and light islands nested inside a dark panel (`<div data-theme="dark"><div data-theme="light">`).
    pub fn to_css_selector_suffix(self) -> Option<String> {
        match self {
            Self::System => None,
            Self::Class => Some(String::from(
                ":where(.dark, .dark *):not(:where(.dark .light, .dark .light *))",
            )),
            Self::DataAttribute { name, value } => {
                let k = name.strip_prefix("data-").unwrap_or(name);
                Some(format!(
                    r#":where([data-{k}="{value}"], [data-{k}="{value}"] *):not(:where([data-{k}="{value}"] [data-{k}]:not([data-{k}="{value}"]), [data-{k}="{value}"] [data-{k}]:not([data-{k}="{value}"]) *))"#
                ))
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
    Size = 3,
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
