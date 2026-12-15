//! Interactivity, cursor, scroll/snap, and user-select enums.

use crate::color::IssColor;

/// CSS `accent-color` (`#161`: `accent-auto`, `accent-inherit`, `accent-current`, `accent-<color>`, `accent-[...]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccentColor {
    Auto,
    Inherit,
    Current,
    Color(IssColor),
    Custom,
}

/// CSS `appearance` (`#162`: `appearance-none`, `appearance-auto`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Appearance {
    None = 1,
    Auto = 2,
}

/// CSS `caret-color` (`#163`: `caret-auto`, `caret-inherit`, `caret-current`, `caret-<color>`, `caret-[...]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaretColor {
    Auto,
    Inherit,
    Current,
    Color(IssColor),
    Custom,
}

/// CSS `color-scheme` (`#164`: `scheme-normal`, `scheme-dark`, `scheme-light`,
/// `scheme-light-dark`, `scheme-only-dark`, `scheme-only-light`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ColorScheme {
    Normal = 1,
    Dark = 2,
    Light = 3,
    LightDark = 4,
    OnlyDark = 5,
    OnlyLight = 6,
}

/// CSS `cursor` (`#165`: all 36 Tailwind v4 named cursor utilities + arbitrary `cursor-[...]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Cursor {
    Auto = 1,
    Default = 2,
    Pointer = 3,
    Wait = 4,
    Text = 5,
    Move = 6,
    Help = 7,
    NotAllowed = 8,
    None = 9,
    ContextMenu = 10,
    Progress = 11,
    Cell = 12,
    Crosshair = 13,
    VerticalText = 14,
    Alias = 15,
    Copy = 16,
    NoDrop = 17,
    Grab = 18,
    Grabbing = 19,
    AllScroll = 20,
    ColResize = 21,
    RowResize = 22,
    NResize = 23,
    EResize = 24,
    SResize = 25,
    WResize = 26,
    NeResize = 27,
    NwResize = 28,
    SeResize = 29,
    SwResize = 30,
    EwResize = 31,
    NsResize = 32,
    NeswResize = 33,
    NwseResize = 34,
    ZoomIn = 35,
    ZoomOut = 36,
    Custom = 37,
}

impl Cursor {
    #[inline]
    pub const fn from_code(code: u8) -> Option<Self> {
        match code {
            1 => Some(Self::Auto),
            2 => Some(Self::Default),
            3 => Some(Self::Pointer),
            4 => Some(Self::Wait),
            5 => Some(Self::Text),
            6 => Some(Self::Move),
            7 => Some(Self::Help),
            8 => Some(Self::NotAllowed),
            9 => Some(Self::None),
            10 => Some(Self::ContextMenu),
            11 => Some(Self::Progress),
            12 => Some(Self::Cell),
            13 => Some(Self::Crosshair),
            14 => Some(Self::VerticalText),
            15 => Some(Self::Alias),
            16 => Some(Self::Copy),
            17 => Some(Self::NoDrop),
            18 => Some(Self::Grab),
            19 => Some(Self::Grabbing),
            20 => Some(Self::AllScroll),
            21 => Some(Self::ColResize),
            22 => Some(Self::RowResize),
            23 => Some(Self::NResize),
            24 => Some(Self::EResize),
            25 => Some(Self::SResize),
            26 => Some(Self::WResize),
            27 => Some(Self::NeResize),
            28 => Some(Self::NwResize),
            29 => Some(Self::SeResize),
            30 => Some(Self::SwResize),
            31 => Some(Self::EwResize),
            32 => Some(Self::NsResize),
            33 => Some(Self::NeswResize),
            34 => Some(Self::NwseResize),
            35 => Some(Self::ZoomIn),
            36 => Some(Self::ZoomOut),
            37 => Some(Self::Custom),
            _ => None,
        }
    }

    #[inline]
    pub const fn to_css(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Default => "default",
            Self::Pointer => "pointer",
            Self::Wait => "wait",
            Self::Text => "text",
            Self::Move => "move",
            Self::Help => "help",
            Self::NotAllowed => "not-allowed",
            Self::None => "none",
            Self::ContextMenu => "context-menu",
            Self::Progress => "progress",
            Self::Cell => "cell",
            Self::Crosshair => "crosshair",
            Self::VerticalText => "vertical-text",
            Self::Alias => "alias",
            Self::Copy => "copy",
            Self::NoDrop => "no-drop",
            Self::Grab => "grab",
            Self::Grabbing => "grabbing",
            Self::AllScroll => "all-scroll",
            Self::ColResize => "col-resize",
            Self::RowResize => "row-resize",
            Self::NResize => "n-resize",
            Self::EResize => "e-resize",
            Self::SResize => "s-resize",
            Self::WResize => "w-resize",
            Self::NeResize => "ne-resize",
            Self::NwResize => "nw-resize",
            Self::SeResize => "se-resize",
            Self::SwResize => "sw-resize",
            Self::EwResize => "ew-resize",
            Self::NsResize => "ns-resize",
            Self::NeswResize => "nesw-resize",
            Self::NwseResize => "nwse-resize",
            Self::ZoomIn => "zoom-in",
            Self::ZoomOut => "zoom-out",
            Self::Custom => "auto",
        }
    }
}

/// CSS `field-sizing` (`#166`: `field-sizing-fixed`, `field-sizing-content`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum FieldSizing {
    Fixed = 1,
    Content = 2,
}

/// CSS `pointer-events` (`#167`: `pointer-events-none`, `pointer-events-auto`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum PointerEvents {
    None = 1,
    Auto = 2,
}

/// CSS `resize` (`#168`: `resize-none`, `resize`, `resize-y`, `resize-x`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Resize {
    None = 1,
    Both = 2,
    Vertical = 3,
    Horizontal = 4,
}

/// CSS `scroll-behavior` (`#169`: `scroll-auto`, `scroll-smooth`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ScrollBehavior {
    Auto = 1,
    Smooth = 2,
}

/// Color component for CSS `scrollbar-color` (`#170`: `scrollbar-thumb-*`, `scrollbar-track-*`,
/// `scrollbar-color-auto`, `scrollbar-color-[...]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollbarColorPart {
    Auto,
    Inherit,
    Current,
    Color(IssColor),
    Custom,
}

/// CSS `scrollbar-width` (`#171`: `scrollbar-auto`, `scrollbar-thin`, `scrollbar-none`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ScrollbarWidth {
    Auto = 1,
    Thin = 2,
    None = 3,
}

/// CSS `scrollbar-gutter` (`#172`: `scrollbar-gutter-auto`, `scrollbar-gutter-stable`,
/// `scrollbar-gutter-both`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ScrollbarGutter {
    Auto = 1,
    Stable = 2,
    StableBothEdges = 3,
}

/// CSS `scroll-snap-align` (`#175`: `snap-start`, `snap-end`, `snap-center`, `snap-align-none`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ScrollSnapAlign {
    Start = 1,
    End = 2,
    Center = 3,
    None = 4,
}

/// CSS `scroll-snap-stop` (`#176`: `snap-normal`, `snap-always`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ScrollSnapStop {
    Normal = 1,
    Always = 2,
}

/// CSS `scroll-snap-type` axis (`#177`: `snap-none`, `snap-x`, `snap-y`, `snap-both`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ScrollSnapType {
    None = 1,
    X = 2,
    Y = 3,
    Both = 4,
}

/// CSS `scroll-snap-type` strictness (`#177`: `snap-mandatory`, `snap-proximity`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ScrollSnapStrictness {
    Mandatory = 1,
    Proximity = 2,
}

/// CSS `touch-action` (`#178`): composable `pan-x`/`pan-left`/`pan-right` + `pan-y`/`pan-up`/`pan-down`
/// + `pinch-zoom`, or exclusive `auto`/`none`/`manipulation`, packed in 7 bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(transparent)]
pub struct TouchAction(pub u8);

impl TouchAction {
    pub const EMPTY: Self = Self(0);
    pub const PAN_X: Self = Self(1);
    pub const PAN_LEFT: Self = Self(2);
    pub const PAN_RIGHT: Self = Self(3);
    pub const PAN_Y: Self = Self(1 << 2);
    pub const PAN_UP: Self = Self(2 << 2);
    pub const PAN_DOWN: Self = Self(3 << 2);
    pub const PINCH_ZOOM: Self = Self(1 << 4);
    pub const AUTO: Self = Self(1 << 5);
    pub const NONE: Self = Self(2 << 5);
    pub const MANIPULATION: Self = Self(3 << 5);

    const PAN_X_MASK: u8 = 0b000_0011;
    const PAN_Y_MASK: u8 = 0b000_1100;
    const PINCH_MASK: u8 = 0b001_0000;
    const EXCL_MASK: u8 = 0b110_0000;
    /// Internal reset-barrier bit preserving monoid associativity across `auto`/`none`/`manipulation`.
    /// Stripped on resolution via [`Self::resolved`].
    pub(crate) const RESETS_PRIOR: u8 = 1 << 7;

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
        (self.0 & (Self::EXCL_MASK | Self::RESETS_PRIOR)) != 0
    }

    #[inline]
    pub(crate) const fn compose(self, other: Self) -> Self {
        if other.0 == 0 {
            return self;
        }
        if self.0 == 0 {
            return other;
        }
        if (other.0 & Self::EXCL_MASK) != 0 {
            return Self(other.0 & Self::EXCL_MASK);
        }
        if (other.0 & Self::RESETS_PRIOR) != 0 {
            return other;
        }
        if (self.0 & Self::EXCL_MASK) != 0 {
            return Self((other.0 & !Self::EXCL_MASK) | Self::RESETS_PRIOR);
        }
        let barrier = self.0 & Self::RESETS_PRIOR;
        let mut base = self.0 & !Self::RESETS_PRIOR;
        let rhs = other.0 & !Self::RESETS_PRIOR;
        if (rhs & Self::PAN_X_MASK) != 0 {
            base = (base & !Self::PAN_X_MASK) | (rhs & Self::PAN_X_MASK);
        }
        if (rhs & Self::PAN_Y_MASK) != 0 {
            base = (base & !Self::PAN_Y_MASK) | (rhs & Self::PAN_Y_MASK);
        }
        if (rhs & Self::PINCH_MASK) != 0 {
            base |= Self::PINCH_MASK;
        }
        Self(base | barrier)
    }

    #[inline]
    pub(crate) const fn strip(self, rhs: Self) -> Option<Self> {
        if rhs.resets_prior() || (self.0 & Self::EXCL_MASK) != 0 {
            return None;
        }
        let mut out = self.0;
        let r = rhs.0 & !Self::RESETS_PRIOR;
        if (r & Self::PAN_X_MASK) != 0 {
            out &= !Self::PAN_X_MASK;
        }
        if (r & Self::PAN_Y_MASK) != 0 {
            out &= !Self::PAN_Y_MASK;
        }
        if (r & Self::PINCH_MASK) != 0 {
            out &= !Self::PINCH_MASK;
        }
        if out == 0 {
            None
        } else {
            Some(Self(out))
        }
    }

    #[inline]
    pub const fn apply(self, other: Self) -> Self {
        if other.0 == 0 {
            return self;
        }
        if (other.0 & Self::EXCL_MASK) != 0 {
            return other;
        }
        let mut base = if (self.0 & Self::EXCL_MASK) != 0 {
            0
        } else {
            self.0
        };
        if (other.0 & Self::PAN_X_MASK) != 0 {
            base = (base & !Self::PAN_X_MASK) | (other.0 & Self::PAN_X_MASK);
        }
        if (other.0 & Self::PAN_Y_MASK) != 0 {
            base = (base & !Self::PAN_Y_MASK) | (other.0 & Self::PAN_Y_MASK);
        }
        if (other.0 & Self::PINCH_MASK) != 0 {
            base |= Self::PINCH_MASK;
        }
        Self(base)
    }

    #[inline]
    pub const fn exclusive_css(self) -> Option<&'static str> {
        match self.0 & Self::EXCL_MASK {
            0x20 => Some("auto"),
            0x40 => Some("none"),
            0x60 => Some("manipulation"),
            _ => None,
        }
    }

    #[inline]
    pub const fn pan_x_css(self) -> Option<&'static str> {
        match self.0 & Self::PAN_X_MASK {
            1 => Some("pan-x"),
            2 => Some("pan-left"),
            3 => Some("pan-right"),
            _ => None,
        }
    }

    #[inline]
    pub const fn pan_y_css(self) -> Option<&'static str> {
        match (self.0 & Self::PAN_Y_MASK) >> 2 {
            1 => Some("pan-y"),
            2 => Some("pan-up"),
            3 => Some("pan-down"),
            _ => None,
        }
    }

    #[inline]
    pub const fn has_pinch_zoom(self) -> bool {
        (self.0 & Self::PINCH_MASK) != 0
    }
}

/// CSS `user-select` (`#179`: `select-none`, `select-text`, `select-all`, `select-auto`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum UserSelect {
    None = 1,
    Text = 2,
    All = 3,
    Auto = 4,
}

/// CSS `will-change` (`#180`: `will-change-auto`, `will-change-scroll`, `will-change-contents`,
/// `will-change-transform`, arbitrary `will-change-[...]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum WillChange {
    Auto = 1,
    Scroll = 2,
    Contents = 3,
    Transform = 4,
    Custom = 5,
}
