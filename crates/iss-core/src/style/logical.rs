//! Directionality (`rtl`/`ltr`) and media preference evaluation contexts.

use super::IssThemeMode;

/// Writing direction for `rtl:*`/`ltr:*` variants and W3C CSS Logical Properties resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum IssDirection {
    #[default]
    Ltr = 0,
    Rtl = 1,
}

impl IssDirection {
    #[inline]
    pub const fn is_rtl(self) -> bool {
        matches!(self, Self::Rtl)
    }

    #[inline]
    pub const fn is_ltr(self) -> bool {
        matches!(self, Self::Ltr)
    }
}

/// User contrast media preference (`prefers-contrast: no-preference | more | less`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum IssContrast {
    #[default]
    NoPreference = 0,
    More = 1,
    Less = 2,
}

/// Pointer accuracy media capability (`pointer: fine | coarse | none` and `any-pointer`).
/// Defaults to [`IssPointerKind::Fine`] for desktop pointer environments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum IssPointerKind {
    #[default]
    Fine = 0,
    Coarse = 1,
    None = 2,
}

/// Complete viewport + media preference evaluation context used by `IssViewport::resolve`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportResolveCtx {
    pub width: f32,
    pub height: f32,
    pub is_dark: bool,
    pub theme_mode: IssThemeMode,
    pub direction: IssDirection,
    pub reduced_motion: bool,
    pub contrast: IssContrast,
    pub forced_colors: bool,
    pub is_print: bool,
    pub is_noscript: bool,
    pub pointer: IssPointerKind,
    pub any_pointer: IssPointerKind,
}

impl ViewportResolveCtx {
    #[inline]
    pub const fn new(width: f32) -> Self {
        Self {
            width,
            height: 0.0,
            is_dark: false,
            theme_mode: IssThemeMode::System,
            direction: IssDirection::Ltr,
            reduced_motion: false,
            contrast: IssContrast::NoPreference,
            forced_colors: false,
            is_print: false,
            is_noscript: false,
            pointer: IssPointerKind::Fine,
            any_pointer: IssPointerKind::Fine,
        }
    }
}

impl Default for ViewportResolveCtx {
    #[inline]
    fn default() -> Self {
        Self {
            width: 0.0,
            height: 0.0,
            is_dark: false,
            theme_mode: IssThemeMode::System,
            direction: IssDirection::Ltr,
            reduced_motion: false,
            contrast: IssContrast::NoPreference,
            forced_colors: false,
            is_print: false,
            is_noscript: false,
            pointer: IssPointerKind::Fine,
            any_pointer: IssPointerKind::Fine,
        }
    }
}
