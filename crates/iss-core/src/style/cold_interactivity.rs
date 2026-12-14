//! Interactivity, cursor, scroll/snap, and user-select enums plus [`ColdInteractivity`].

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

    #[inline]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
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

/// Compact out-of-line storage (`40 B`, single CPU cache line, hard budget `<= 40 B`) for
/// ALL 20 Tailwind CSS v4 Section 13 Interactivity pages (`#161..#180`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColdInteractivity {
    /// Bitpacked interactivity enums, cursor, touch-action, and scroll-margin/padding presence bits.
    pub flags: u64,
    /// `accent-color` RGBA (when accent mode == 4).
    pub accent_color: IssColor,
    /// `caret-color` RGBA (when caret mode == 4).
    pub caret_color: IssColor,
    /// `scrollbar-thumb-*` RGBA (when scrollbar thumb mode == 4).
    pub scrollbar_thumb: IssColor,
    /// `scrollbar-track-*` RGBA (when scrollbar track mode == 4).
    pub scrollbar_track: IssColor,
    /// `[top, right, bottom, left]` `scroll-margin` in Q2 (`1/4 px`, `i16::MIN` = unset, `8 B`).
    pub scroll_margin_q: [i16; 4],
    /// `[top, right, bottom, left]` `scroll-padding` in Q2 (`1/4 px`, `i16::MIN` = unset, `8 B`).
    pub scroll_padding_q: [i16; 4],
}

impl Default for ColdInteractivity {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl ColdInteractivity {
    const ACCENT_SHIFT: u32 = 0;
    const ACCENT_MASK: u64 = 0x7 << Self::ACCENT_SHIFT;
    const APPEARANCE_SHIFT: u32 = 3;
    const APPEARANCE_MASK: u64 = 0x3 << Self::APPEARANCE_SHIFT;
    const CARET_SHIFT: u32 = 5;
    const CARET_MASK: u64 = 0x7 << Self::CARET_SHIFT;
    const SCHEME_SHIFT: u32 = 8;
    const SCHEME_MASK: u64 = 0x7 << Self::SCHEME_SHIFT;
    const FIELD_SIZING_SHIFT: u32 = 11;
    const FIELD_SIZING_MASK: u64 = 0x3 << Self::FIELD_SIZING_SHIFT;
    const POINTER_EVENTS_SHIFT: u32 = 13;
    const POINTER_EVENTS_MASK: u64 = 0x3 << Self::POINTER_EVENTS_SHIFT;
    const RESIZE_SHIFT: u32 = 15;
    const RESIZE_MASK: u64 = 0x7 << Self::RESIZE_SHIFT;
    const SCROLL_BEHAVIOR_SHIFT: u32 = 18;
    const SCROLL_BEHAVIOR_MASK: u64 = 0x3 << Self::SCROLL_BEHAVIOR_SHIFT;
    const SB_THUMB_SHIFT: u32 = 20;
    const SB_THUMB_MASK: u64 = 0x7 << Self::SB_THUMB_SHIFT;
    const SB_TRACK_SHIFT: u32 = 23;
    const SB_TRACK_MASK: u64 = 0x7 << Self::SB_TRACK_SHIFT;
    const SB_WIDTH_SHIFT: u32 = 26;
    const SB_WIDTH_MASK: u64 = 0x3 << Self::SB_WIDTH_SHIFT;
    const SB_GUTTER_SHIFT: u32 = 28;
    const SB_GUTTER_MASK: u64 = 0x3 << Self::SB_GUTTER_SHIFT;
    const SNAP_ALIGN_SHIFT: u32 = 30;
    const SNAP_ALIGN_MASK: u64 = 0x7 << Self::SNAP_ALIGN_SHIFT;
    const SNAP_STOP_SHIFT: u32 = 33;
    const SNAP_STOP_MASK: u64 = 0x3 << Self::SNAP_STOP_SHIFT;
    const SNAP_TYPE_SHIFT: u32 = 35;
    const SNAP_TYPE_MASK: u64 = 0x7 << Self::SNAP_TYPE_SHIFT;
    const SNAP_STRICT_SHIFT: u32 = 38;
    const SNAP_STRICT_MASK: u64 = 0x3 << Self::SNAP_STRICT_SHIFT;
    const USER_SELECT_SHIFT: u32 = 40;
    const USER_SELECT_MASK: u64 = 0x7 << Self::USER_SELECT_SHIFT;
    const WILL_CHANGE_SHIFT: u32 = 43;
    const WILL_CHANGE_MASK: u64 = 0x7 << Self::WILL_CHANGE_SHIFT;
    const CURSOR_SHIFT: u32 = 46;
    const CURSOR_MASK: u64 = 0x3F << Self::CURSOR_SHIFT;
    const TOUCH_SHIFT: u32 = 52;
    const TOUCH_MASK: u64 = 0x7F << Self::TOUCH_SHIFT;
    pub const HAS_SCROLL_MARGIN: u64 = 1 << 59;
    pub const HAS_SCROLL_PADDING: u64 = 1 << 60;
    pub const SCROLL_Q_NONE: i16 = i16::MIN;

    pub const EMPTY: Self = Self {
        flags: 0,
        accent_color: IssColor::TRANSPARENT,
        caret_color: IssColor::TRANSPARENT,
        scrollbar_thumb: IssColor::TRANSPARENT,
        scrollbar_track: IssColor::TRANSPARENT,
        scroll_margin_q: [Self::SCROLL_Q_NONE; 4],
        scroll_padding_q: [Self::SCROLL_Q_NONE; 4],
    };

    #[inline]
    pub fn encode_scroll_q4(px: f32) -> i16 {
        let q = (px * 4.0)
            .round()
            .clamp(f32::from(i16::MIN + 1), f32::from(i16::MAX)) as i16;
        if q == Self::SCROLL_Q_NONE {
            i16::MIN + 1
        } else {
            q
        }
    }

    #[inline]
    pub const fn decode_scroll_q4(q: i16) -> Option<f32> {
        if q == Self::SCROLL_Q_NONE {
            None
        } else {
            Some((q as f32) * 0.25)
        }
    }

    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.flags == 0
    }

    #[inline]
    pub const fn needs_container_interactivity(&self) -> bool {
        self.cursor().is_some()
            || self.pointer_events().is_some()
            || self.scrollbar_width().is_some()
            || self.scrollbar_gutter().is_some()
            || self.scrollbar_thumb().is_some()
            || self.scrollbar_track().is_some()
            || self.scroll_snap_type().is_some()
            || self.scroll_snap_align().is_some()
    }

    #[inline]
    pub const fn accent_color(&self) -> Option<AccentColor> {
        match (self.flags & Self::ACCENT_MASK) >> Self::ACCENT_SHIFT {
            1 => Some(AccentColor::Auto),
            2 => Some(AccentColor::Inherit),
            3 => Some(AccentColor::Current),
            4 => Some(AccentColor::Color(self.accent_color)),
            5 => Some(AccentColor::Custom),
            _ => None,
        }
    }

    #[inline]
    pub fn set_accent_color(&mut self, v: Option<AccentColor>) {
        let (code, color) = match v {
            None => (0, IssColor::TRANSPARENT),
            Some(AccentColor::Auto) => (1, IssColor::TRANSPARENT),
            Some(AccentColor::Inherit) => (2, IssColor::TRANSPARENT),
            Some(AccentColor::Current) => (3, IssColor::TRANSPARENT),
            Some(AccentColor::Color(c)) => (4, c),
            Some(AccentColor::Custom) => (5, IssColor::TRANSPARENT),
        };
        self.flags = (self.flags & !Self::ACCENT_MASK) | (code << Self::ACCENT_SHIFT);
        self.accent_color = color;
    }

    #[inline]
    pub const fn appearance(&self) -> Option<Appearance> {
        match (self.flags & Self::APPEARANCE_MASK) >> Self::APPEARANCE_SHIFT {
            1 => Some(Appearance::None),
            2 => Some(Appearance::Auto),
            _ => None,
        }
    }

    #[inline]
    pub fn set_appearance(&mut self, v: Option<Appearance>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags = (self.flags & !Self::APPEARANCE_MASK) | (code << Self::APPEARANCE_SHIFT);
    }

    #[inline]
    pub const fn caret_color(&self) -> Option<CaretColor> {
        match (self.flags & Self::CARET_MASK) >> Self::CARET_SHIFT {
            1 => Some(CaretColor::Auto),
            2 => Some(CaretColor::Inherit),
            3 => Some(CaretColor::Current),
            4 => Some(CaretColor::Color(self.caret_color)),
            5 => Some(CaretColor::Custom),
            _ => None,
        }
    }

    #[inline]
    pub fn set_caret_color(&mut self, v: Option<CaretColor>) {
        let (code, color) = match v {
            None => (0, IssColor::TRANSPARENT),
            Some(CaretColor::Auto) => (1, IssColor::TRANSPARENT),
            Some(CaretColor::Inherit) => (2, IssColor::TRANSPARENT),
            Some(CaretColor::Current) => (3, IssColor::TRANSPARENT),
            Some(CaretColor::Color(c)) => (4, c),
            Some(CaretColor::Custom) => (5, IssColor::TRANSPARENT),
        };
        self.flags = (self.flags & !Self::CARET_MASK) | (code << Self::CARET_SHIFT);
        self.caret_color = color;
    }

    #[inline]
    pub const fn color_scheme(&self) -> Option<ColorScheme> {
        match (self.flags & Self::SCHEME_MASK) >> Self::SCHEME_SHIFT {
            1 => Some(ColorScheme::Normal),
            2 => Some(ColorScheme::Dark),
            3 => Some(ColorScheme::Light),
            4 => Some(ColorScheme::LightDark),
            5 => Some(ColorScheme::OnlyDark),
            6 => Some(ColorScheme::OnlyLight),
            _ => None,
        }
    }

    #[inline]
    pub fn set_color_scheme(&mut self, v: Option<ColorScheme>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags = (self.flags & !Self::SCHEME_MASK) | (code << Self::SCHEME_SHIFT);
    }

    #[inline]
    pub const fn cursor(&self) -> Option<Cursor> {
        Cursor::from_code(((self.flags & Self::CURSOR_MASK) >> Self::CURSOR_SHIFT) as u8)
    }

    #[inline]
    pub fn set_cursor(&mut self, v: Option<Cursor>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags = (self.flags & !Self::CURSOR_MASK) | (code << Self::CURSOR_SHIFT);
    }

    #[inline]
    pub const fn field_sizing(&self) -> Option<FieldSizing> {
        match (self.flags & Self::FIELD_SIZING_MASK) >> Self::FIELD_SIZING_SHIFT {
            1 => Some(FieldSizing::Fixed),
            2 => Some(FieldSizing::Content),
            _ => None,
        }
    }

    #[inline]
    pub fn set_field_sizing(&mut self, v: Option<FieldSizing>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags = (self.flags & !Self::FIELD_SIZING_MASK) | (code << Self::FIELD_SIZING_SHIFT);
    }

    #[inline]
    pub const fn pointer_events(&self) -> Option<PointerEvents> {
        match (self.flags & Self::POINTER_EVENTS_MASK) >> Self::POINTER_EVENTS_SHIFT {
            1 => Some(PointerEvents::None),
            2 => Some(PointerEvents::Auto),
            _ => None,
        }
    }

    #[inline]
    pub fn set_pointer_events(&mut self, v: Option<PointerEvents>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags =
            (self.flags & !Self::POINTER_EVENTS_MASK) | (code << Self::POINTER_EVENTS_SHIFT);
    }

    #[inline]
    pub const fn resize(&self) -> Option<Resize> {
        match (self.flags & Self::RESIZE_MASK) >> Self::RESIZE_SHIFT {
            1 => Some(Resize::None),
            2 => Some(Resize::Both),
            3 => Some(Resize::Vertical),
            4 => Some(Resize::Horizontal),
            _ => None,
        }
    }

    #[inline]
    pub fn set_resize(&mut self, v: Option<Resize>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags = (self.flags & !Self::RESIZE_MASK) | (code << Self::RESIZE_SHIFT);
    }

    #[inline]
    pub const fn scroll_behavior(&self) -> Option<ScrollBehavior> {
        match (self.flags & Self::SCROLL_BEHAVIOR_MASK) >> Self::SCROLL_BEHAVIOR_SHIFT {
            1 => Some(ScrollBehavior::Auto),
            2 => Some(ScrollBehavior::Smooth),
            _ => None,
        }
    }

    #[inline]
    pub fn set_scroll_behavior(&mut self, v: Option<ScrollBehavior>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags =
            (self.flags & !Self::SCROLL_BEHAVIOR_MASK) | (code << Self::SCROLL_BEHAVIOR_SHIFT);
    }

    #[inline]
    pub const fn scrollbar_thumb(&self) -> Option<ScrollbarColorPart> {
        match (self.flags & Self::SB_THUMB_MASK) >> Self::SB_THUMB_SHIFT {
            1 => Some(ScrollbarColorPart::Auto),
            2 => Some(ScrollbarColorPart::Inherit),
            3 => Some(ScrollbarColorPart::Current),
            4 => Some(ScrollbarColorPart::Color(self.scrollbar_thumb)),
            5 => Some(ScrollbarColorPart::Custom),
            _ => None,
        }
    }

    #[inline]
    pub fn set_scrollbar_thumb(&mut self, v: Option<ScrollbarColorPart>) {
        let (code, color) = match v {
            None => (0, IssColor::TRANSPARENT),
            Some(ScrollbarColorPart::Auto) => (1, IssColor::TRANSPARENT),
            Some(ScrollbarColorPart::Inherit) => (2, IssColor::TRANSPARENT),
            Some(ScrollbarColorPart::Current) => (3, IssColor::TRANSPARENT),
            Some(ScrollbarColorPart::Color(c)) => (4, c),
            Some(ScrollbarColorPart::Custom) => (5, IssColor::TRANSPARENT),
        };
        self.flags = (self.flags & !Self::SB_THUMB_MASK) | (code << Self::SB_THUMB_SHIFT);
        self.scrollbar_thumb = color;
    }

    #[inline]
    pub const fn scrollbar_track(&self) -> Option<ScrollbarColorPart> {
        match (self.flags & Self::SB_TRACK_MASK) >> Self::SB_TRACK_SHIFT {
            1 => Some(ScrollbarColorPart::Auto),
            2 => Some(ScrollbarColorPart::Inherit),
            3 => Some(ScrollbarColorPart::Current),
            4 => Some(ScrollbarColorPart::Color(self.scrollbar_track)),
            5 => Some(ScrollbarColorPart::Custom),
            _ => None,
        }
    }

    #[inline]
    pub fn set_scrollbar_track(&mut self, v: Option<ScrollbarColorPart>) {
        let (code, color) = match v {
            None => (0, IssColor::TRANSPARENT),
            Some(ScrollbarColorPart::Auto) => (1, IssColor::TRANSPARENT),
            Some(ScrollbarColorPart::Inherit) => (2, IssColor::TRANSPARENT),
            Some(ScrollbarColorPart::Current) => (3, IssColor::TRANSPARENT),
            Some(ScrollbarColorPart::Color(c)) => (4, c),
            Some(ScrollbarColorPart::Custom) => (5, IssColor::TRANSPARENT),
        };
        self.flags = (self.flags & !Self::SB_TRACK_MASK) | (code << Self::SB_TRACK_SHIFT);
        self.scrollbar_track = color;
    }

    #[inline]
    pub fn set_scrollbar_color_auto(&mut self) {
        self.set_scrollbar_thumb(Some(ScrollbarColorPart::Auto));
        self.set_scrollbar_track(None);
    }

    #[inline]
    pub const fn scrollbar_width(&self) -> Option<ScrollbarWidth> {
        match (self.flags & Self::SB_WIDTH_MASK) >> Self::SB_WIDTH_SHIFT {
            1 => Some(ScrollbarWidth::Auto),
            2 => Some(ScrollbarWidth::Thin),
            3 => Some(ScrollbarWidth::None),
            _ => None,
        }
    }

    #[inline]
    pub fn set_scrollbar_width(&mut self, v: Option<ScrollbarWidth>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags = (self.flags & !Self::SB_WIDTH_MASK) | (code << Self::SB_WIDTH_SHIFT);
    }

    #[inline]
    pub const fn scrollbar_gutter(&self) -> Option<ScrollbarGutter> {
        match (self.flags & Self::SB_GUTTER_MASK) >> Self::SB_GUTTER_SHIFT {
            1 => Some(ScrollbarGutter::Auto),
            2 => Some(ScrollbarGutter::Stable),
            3 => Some(ScrollbarGutter::StableBothEdges),
            _ => None,
        }
    }

    #[inline]
    pub fn set_scrollbar_gutter(&mut self, v: Option<ScrollbarGutter>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags = (self.flags & !Self::SB_GUTTER_MASK) | (code << Self::SB_GUTTER_SHIFT);
    }

    #[inline]
    pub fn set_scroll_margin(&mut self, mask: u8, px: f32) {
        let q = Self::encode_scroll_q4(px);
        if (mask & 1) != 0 { self.scroll_margin_q[0] = q; }
        if (mask & 2) != 0 { self.scroll_margin_q[1] = q; }
        if (mask & 4) != 0 { self.scroll_margin_q[2] = q; }
        if (mask & 8) != 0 { self.scroll_margin_q[3] = q; }
        if mask != 0 {
            self.flags |= Self::HAS_SCROLL_MARGIN;
        }
    }

    #[inline]
    pub fn set_scroll_padding(&mut self, mask: u8, px: f32) {
        let q = Self::encode_scroll_q4(px);
        if (mask & 1) != 0 { self.scroll_padding_q[0] = q; }
        if (mask & 2) != 0 { self.scroll_padding_q[1] = q; }
        if (mask & 4) != 0 { self.scroll_padding_q[2] = q; }
        if (mask & 8) != 0 { self.scroll_padding_q[3] = q; }
        if mask != 0 {
            self.flags |= Self::HAS_SCROLL_PADDING;
        }
    }

    #[inline]
    pub const fn scroll_margin_px(&self) -> [Option<f32>; 4] {
        [
            Self::decode_scroll_q4(self.scroll_margin_q[0]),
            Self::decode_scroll_q4(self.scroll_margin_q[1]),
            Self::decode_scroll_q4(self.scroll_margin_q[2]),
            Self::decode_scroll_q4(self.scroll_margin_q[3]),
        ]
    }

    #[inline]
    pub const fn scroll_padding_px(&self) -> [Option<f32>; 4] {
        [
            Self::decode_scroll_q4(self.scroll_padding_q[0]),
            Self::decode_scroll_q4(self.scroll_padding_q[1]),
            Self::decode_scroll_q4(self.scroll_padding_q[2]),
            Self::decode_scroll_q4(self.scroll_padding_q[3]),
        ]
    }

    #[inline]
    pub const fn has_scroll_margin(&self) -> bool {
        (self.flags & Self::HAS_SCROLL_MARGIN) != 0
    }

    #[inline]
    pub const fn has_scroll_padding(&self) -> bool {
        (self.flags & Self::HAS_SCROLL_PADDING) != 0
    }

    #[inline]
    pub const fn scroll_snap_align(&self) -> Option<ScrollSnapAlign> {
        match (self.flags & Self::SNAP_ALIGN_MASK) >> Self::SNAP_ALIGN_SHIFT {
            1 => Some(ScrollSnapAlign::Start),
            2 => Some(ScrollSnapAlign::End),
            3 => Some(ScrollSnapAlign::Center),
            4 => Some(ScrollSnapAlign::None),
            _ => None,
        }
    }

    #[inline]
    pub fn set_scroll_snap_align(&mut self, v: Option<ScrollSnapAlign>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags = (self.flags & !Self::SNAP_ALIGN_MASK) | (code << Self::SNAP_ALIGN_SHIFT);
    }

    #[inline]
    pub const fn scroll_snap_stop(&self) -> Option<ScrollSnapStop> {
        match (self.flags & Self::SNAP_STOP_MASK) >> Self::SNAP_STOP_SHIFT {
            1 => Some(ScrollSnapStop::Normal),
            2 => Some(ScrollSnapStop::Always),
            _ => None,
        }
    }

    #[inline]
    pub fn set_scroll_snap_stop(&mut self, v: Option<ScrollSnapStop>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags = (self.flags & !Self::SNAP_STOP_MASK) | (code << Self::SNAP_STOP_SHIFT);
    }

    #[inline]
    pub const fn scroll_snap_type(&self) -> Option<ScrollSnapType> {
        match (self.flags & Self::SNAP_TYPE_MASK) >> Self::SNAP_TYPE_SHIFT {
            1 => Some(ScrollSnapType::None),
            2 => Some(ScrollSnapType::X),
            3 => Some(ScrollSnapType::Y),
            4 => Some(ScrollSnapType::Both),
            _ => None,
        }
    }

    #[inline]
    pub fn set_scroll_snap_type(&mut self, v: Option<ScrollSnapType>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags = (self.flags & !Self::SNAP_TYPE_MASK) | (code << Self::SNAP_TYPE_SHIFT);
    }

    #[inline]
    pub const fn scroll_snap_strictness(&self) -> Option<ScrollSnapStrictness> {
        match (self.flags & Self::SNAP_STRICT_MASK) >> Self::SNAP_STRICT_SHIFT {
            1 => Some(ScrollSnapStrictness::Mandatory),
            2 => Some(ScrollSnapStrictness::Proximity),
            _ => None,
        }
    }

    #[inline]
    pub fn set_scroll_snap_strictness(&mut self, v: Option<ScrollSnapStrictness>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags = (self.flags & !Self::SNAP_STRICT_MASK) | (code << Self::SNAP_STRICT_SHIFT);
    }

    #[inline]
    pub const fn touch_action(&self) -> TouchAction {
        TouchAction(((self.flags & Self::TOUCH_MASK) >> Self::TOUCH_SHIFT) as u8)
    }

    #[inline]
    pub fn apply_touch_action(&mut self, ta: TouchAction) {
        let merged = self.touch_action().apply(ta);
        self.flags = (self.flags & !Self::TOUCH_MASK) | ((merged.0 as u64) << Self::TOUCH_SHIFT);
    }

    #[inline]
    pub const fn user_select(&self) -> Option<UserSelect> {
        match (self.flags & Self::USER_SELECT_MASK) >> Self::USER_SELECT_SHIFT {
            1 => Some(UserSelect::None),
            2 => Some(UserSelect::Text),
            3 => Some(UserSelect::All),
            4 => Some(UserSelect::Auto),
            _ => None,
        }
    }

    #[inline]
    pub fn set_user_select(&mut self, v: Option<UserSelect>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags = (self.flags & !Self::USER_SELECT_MASK) | (code << Self::USER_SELECT_SHIFT);
    }

    #[inline]
    pub const fn will_change(&self) -> Option<WillChange> {
        match (self.flags & Self::WILL_CHANGE_MASK) >> Self::WILL_CHANGE_SHIFT {
            1 => Some(WillChange::Auto),
            2 => Some(WillChange::Scroll),
            3 => Some(WillChange::Contents),
            4 => Some(WillChange::Transform),
            5 => Some(WillChange::Custom),
            _ => None,
        }
    }

    #[inline]
    pub fn set_will_change(&mut self, v: Option<WillChange>) {
        let code = match v {
            Some(x) => x as u64,
            None => 0,
        };
        self.flags = (self.flags & !Self::WILL_CHANGE_MASK) | (code << Self::WILL_CHANGE_SHIFT);
    }

    pub(crate) fn overlay_from(&mut self, src: &Self) {
        if *self == Self::EMPTY {
            *self = *src;
            return;
        }
        if let Some(v) = src.accent_color() {
            self.set_accent_color(Some(v));
        }
        if let Some(v) = src.appearance() {
            self.set_appearance(Some(v));
        }
        if let Some(v) = src.caret_color() {
            self.set_caret_color(Some(v));
        }
        if let Some(v) = src.color_scheme() {
            self.set_color_scheme(Some(v));
        }
        if let Some(v) = src.cursor() {
            self.set_cursor(Some(v));
        }
        if let Some(v) = src.field_sizing() {
            self.set_field_sizing(Some(v));
        }
        if let Some(v) = src.pointer_events() {
            self.set_pointer_events(Some(v));
        }
        if let Some(v) = src.resize() {
            self.set_resize(Some(v));
        }
        if let Some(v) = src.scroll_behavior() {
            self.set_scroll_behavior(Some(v));
        }
        if let Some(v) = src.scrollbar_thumb() {
            self.set_scrollbar_thumb(Some(v));
        }
        if let Some(v) = src.scrollbar_track() {
            self.set_scrollbar_track(Some(v));
        }
        if let Some(v) = src.scrollbar_width() {
            self.set_scrollbar_width(Some(v));
        }
        if let Some(v) = src.scrollbar_gutter() {
            self.set_scrollbar_gutter(Some(v));
        }
        if let Some(v) = src.scroll_snap_align() {
            self.set_scroll_snap_align(Some(v));
        }
        if let Some(v) = src.scroll_snap_stop() {
            self.set_scroll_snap_stop(Some(v));
        }
        if let Some(v) = src.scroll_snap_type() {
            self.set_scroll_snap_type(Some(v));
        }
        if let Some(v) = src.scroll_snap_strictness() {
            self.set_scroll_snap_strictness(Some(v));
        }
        if !src.touch_action().is_empty() {
            self.apply_touch_action(src.touch_action());
        }
        if let Some(v) = src.user_select() {
            self.set_user_select(Some(v));
        }
        if let Some(v) = src.will_change() {
            self.set_will_change(Some(v));
        }
        if src.has_scroll_margin() {
            for i in 0..4 {
                if src.scroll_margin_q[i] != Self::SCROLL_Q_NONE {
                    self.scroll_margin_q[i] = src.scroll_margin_q[i];
                    self.flags |= Self::HAS_SCROLL_MARGIN;
                }
            }
        }
        if src.has_scroll_padding() {
            for i in 0..4 {
                if src.scroll_padding_q[i] != Self::SCROLL_Q_NONE {
                    self.scroll_padding_q[i] = src.scroll_padding_q[i];
                    self.flags |= Self::HAS_SCROLL_PADDING;
                }
            }
        }
    }
}
