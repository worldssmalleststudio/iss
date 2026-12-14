//! Background, gradient, border/outline, and blend-mode enums plus [`ColdBackground`] and [`ColdBorderOutline`].

use crate::color::IssColor;
use super::OptF32;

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

/// Active `background-image` kind inside [`ColdBackground`].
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

/// CSS `border-style` (`border-solid`, `border-dashed`, `border-dotted`, `border-double`, `border-hidden`, `border-none`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BorderStyle {
    Solid = 1,
    Dashed = 2,
    Dotted = 3,
    Double = 4,
    Hidden = 5,
    None = 6,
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


/// Out-of-line background & gradient storage (`<= 72 bytes`, 0 bytes on simple or solid-color widgets).
/// Rare arbitrary `bg-[url(...)]` string payloads live out-of-line in [`super::ColdTextStrings`] (`BgImageCustom` slot).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColdBackground {
    pub pos_x_val: OptF32,
    pub pos_y_val: OptF32,
    pub size_x_val: OptF32,
    pub size_y_val: OptF32,
    pub angle_deg: OptF32,
    pub grad_at_x_val: OptF32,
    pub grad_at_y_val: OptF32,
    pub from_pos: OptF32,
    pub via_pos: OptF32,
    pub to_pos: OptF32,
    pub from_color_raw: IssColor,
    pub via_color_raw: IssColor,
    pub to_color_raw: IssColor,
    pub attachment: Option<BgAttachment>,
    pub clip: Option<BgClip>,
    pub origin: Option<BgOrigin>,
    pub color_keyword: Option<BgColorKeyword>,
    pub repeat: Option<BgRepeat>,
    pub image_kind: Option<BgImageKind>,
    pub linear_dir: Option<GradientDirection>,
    pub radial_shape: Option<RadialShape>,
    pub radial_extent: Option<RadialExtent>,
    pub interp: Option<GradientInterp>,
    /// Bitflags for `BgCoord` unit (`0 = Percent`, `1 = Px`):
    /// bit 0: `pos_x`, bit 1: `pos_y`, bit 2: `grad_at_x`, bit 3: `grad_at_y`.
    pub coord_units: u8,
    /// Encodes `Option<BgSize>`:
    /// bits 0..3: kind (`0=None, 1=Auto, 2=Cover, 3=Contain, 4=Custom`)
    /// bits 3..5: custom width dim (`0=Auto, 1=Percent, 2=Px`)
    /// bits 5..7: custom height dim (`0=Auto, 1=Percent, 2=Px`)
    pub size_meta: u8,
    /// Bitflags for gradient stop colors:
    /// bit 0: `has_from`, bit 1: `has_via`, bit 2: `has_to`, bit 3: `via_cleared`.
    pub color_mask: u8,
    /// Packed stop color keywords (`0=none/color, 1=inherit, 2=current`):
    /// bits `0..2`: `from`, bits `2..4`: `via`, bits `4..6`: `to`.
    pub stop_keywords: u8,
}

impl Default for ColdBackground {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl ColdBackground {
    const COORD_POS_X_PX: u8 = 1 << 0;
    const COORD_POS_Y_PX: u8 = 1 << 1;
    const COORD_AT_X_PX: u8 = 1 << 2;
    const COORD_AT_Y_PX: u8 = 1 << 3;

    const COLOR_FROM: u8 = 1 << 0;
    const COLOR_VIA: u8 = 1 << 1;
    const COLOR_TO: u8 = 1 << 2;
    const COLOR_VIA_CLEARED: u8 = 1 << 3;

    pub const EMPTY: Self = Self {
        pos_x_val: OptF32::NONE,
        pos_y_val: OptF32::NONE,
        size_x_val: OptF32::NONE,
        size_y_val: OptF32::NONE,
        angle_deg: OptF32::NONE,
        grad_at_x_val: OptF32::NONE,
        grad_at_y_val: OptF32::NONE,
        from_pos: OptF32::NONE,
        via_pos: OptF32::NONE,
        to_pos: OptF32::NONE,
        from_color_raw: IssColor::TRANSPARENT,
        via_color_raw: IssColor::TRANSPARENT,
        to_color_raw: IssColor::TRANSPARENT,
        attachment: None,
        clip: None,
        origin: None,
        color_keyword: None,
        repeat: None,
        image_kind: None,
        linear_dir: None,
        radial_shape: None,
        radial_extent: None,
        interp: None,
        coord_units: 0,
        size_meta: 0,
        color_mask: 0,
        stop_keywords: 0,
    };

    #[inline]
    const fn decode_stop_kw(code: u8) -> Option<BgColorKeyword> {
        match code {
            1 => Some(BgColorKeyword::Inherit),
            2 => Some(BgColorKeyword::Current),
            _ => None,
        }
    }

    #[inline]
    const fn encode_stop_kw(kw: Option<BgColorKeyword>) -> u8 {
        match kw {
            None => 0,
            Some(BgColorKeyword::Inherit) => 1,
            Some(BgColorKeyword::Current) => 2,
        }
    }

    #[inline]
    pub const fn from_color_keyword(&self) -> Option<BgColorKeyword> {
        Self::decode_stop_kw(self.stop_keywords & 0x3)
    }

    #[inline]
    pub const fn set_from_color_keyword(&mut self, kw: Option<BgColorKeyword>) {
        self.stop_keywords = (self.stop_keywords & !0x3) | Self::encode_stop_kw(kw);
        if kw.is_some() {
            self.from_color_raw = IssColor::TRANSPARENT;
            self.color_mask &= !Self::COLOR_FROM;
        }
    }

    #[inline]
    pub const fn via_color_keyword(&self) -> Option<BgColorKeyword> {
        Self::decode_stop_kw((self.stop_keywords >> 2) & 0x3)
    }

    #[inline]
    pub const fn set_via_color_keyword(&mut self, kw: Option<BgColorKeyword>) {
        self.stop_keywords = (self.stop_keywords & !(0x3 << 2)) | (Self::encode_stop_kw(kw) << 2);
        if kw.is_some() {
            self.via_color_raw = IssColor::TRANSPARENT;
            self.color_mask &= !(Self::COLOR_VIA | Self::COLOR_VIA_CLEARED);
        }
    }

    #[inline]
    pub const fn to_color_keyword(&self) -> Option<BgColorKeyword> {
        Self::decode_stop_kw((self.stop_keywords >> 4) & 0x3)
    }

    #[inline]
    pub const fn set_to_color_keyword(&mut self, kw: Option<BgColorKeyword>) {
        self.stop_keywords = (self.stop_keywords & !(0x3 << 4)) | (Self::encode_stop_kw(kw) << 4);
        if kw.is_some() {
            self.to_color_raw = IssColor::TRANSPARENT;
            self.color_mask &= !Self::COLOR_TO;
        }
    }

    #[inline]
    const fn decode_coord(val: OptF32, is_px: bool) -> Option<BgCoord> {
        match val.get() {
            Some(v) => {
                if is_px {
                    Some(BgCoord::Px(v))
                } else {
                    Some(BgCoord::Percent(v))
                }
            }
            None => None,
        }
    }

    #[inline]
    const fn encode_coord(coord: Option<BgCoord>) -> (OptF32, bool) {
        match coord {
            Some(BgCoord::Percent(v)) => (OptF32::some(v), false),
            Some(BgCoord::Px(v)) => (OptF32::some(v), true),
            None => (OptF32::NONE, false),
        }
    }

    #[inline]
    pub const fn position_x(&self) -> Option<BgCoord> {
        Self::decode_coord(self.pos_x_val, (self.coord_units & Self::COORD_POS_X_PX) != 0)
    }

    #[inline]
    pub const fn set_position_x(&mut self, v: Option<BgCoord>) {
        let (val, is_px) = Self::encode_coord(v);
        self.pos_x_val = val;
        if is_px {
            self.coord_units |= Self::COORD_POS_X_PX;
        } else {
            self.coord_units &= !Self::COORD_POS_X_PX;
        }
    }

    #[inline]
    pub const fn position_y(&self) -> Option<BgCoord> {
        Self::decode_coord(self.pos_y_val, (self.coord_units & Self::COORD_POS_Y_PX) != 0)
    }

    #[inline]
    pub const fn set_position_y(&mut self, v: Option<BgCoord>) {
        let (val, is_px) = Self::encode_coord(v);
        self.pos_y_val = val;
        if is_px {
            self.coord_units |= Self::COORD_POS_Y_PX;
        } else {
            self.coord_units &= !Self::COORD_POS_Y_PX;
        }
    }

    #[inline]
    pub const fn grad_at_x(&self) -> Option<BgCoord> {
        Self::decode_coord(self.grad_at_x_val, (self.coord_units & Self::COORD_AT_X_PX) != 0)
    }

    #[inline]
    pub const fn set_grad_at_x(&mut self, v: Option<BgCoord>) {
        let (val, is_px) = Self::encode_coord(v);
        self.grad_at_x_val = val;
        if is_px {
            self.coord_units |= Self::COORD_AT_X_PX;
        } else {
            self.coord_units &= !Self::COORD_AT_X_PX;
        }
    }

    #[inline]
    pub const fn grad_at_y(&self) -> Option<BgCoord> {
        Self::decode_coord(self.grad_at_y_val, (self.coord_units & Self::COORD_AT_Y_PX) != 0)
    }

    #[inline]
    pub const fn set_grad_at_y(&mut self, v: Option<BgCoord>) {
        let (val, is_px) = Self::encode_coord(v);
        self.grad_at_y_val = val;
        if is_px {
            self.coord_units |= Self::COORD_AT_Y_PX;
        } else {
            self.coord_units &= !Self::COORD_AT_Y_PX;
        }
    }

    #[inline]
    const fn decode_size_dim(code: u8, val: OptF32) -> BgSizeDim {
        match code {
            1 => BgSizeDim::Percent(val.unwrap_or(0.0)),
            2 => BgSizeDim::Px(val.unwrap_or(0.0)),
            _ => BgSizeDim::Auto,
        }
    }

    #[inline]
    const fn encode_size_dim(dim: BgSizeDim) -> (u8, OptF32) {
        match dim {
            BgSizeDim::Auto => (0, OptF32::NONE),
            BgSizeDim::Percent(v) => (1, OptF32::some(v)),
            BgSizeDim::Px(v) => (2, OptF32::some(v)),
        }
    }

    #[inline]
    pub const fn size(&self) -> Option<BgSize> {
        match self.size_meta & 0x7 {
            1 => Some(BgSize::Auto),
            2 => Some(BgSize::Cover),
            3 => Some(BgSize::Contain),
            4 => {
                let w = Self::decode_size_dim((self.size_meta >> 3) & 0x3, self.size_x_val);
                let h = Self::decode_size_dim((self.size_meta >> 5) & 0x3, self.size_y_val);
                Some(BgSize::Custom(w, h))
            }
            _ => None,
        }
    }

    #[inline]
    pub const fn set_size(&mut self, v: Option<BgSize>) {
        match v {
            None => {
                self.size_meta = 0;
                self.size_x_val = OptF32::NONE;
                self.size_y_val = OptF32::NONE;
            }
            Some(BgSize::Auto) => {
                self.size_meta = 1;
                self.size_x_val = OptF32::NONE;
                self.size_y_val = OptF32::NONE;
            }
            Some(BgSize::Cover) => {
                self.size_meta = 2;
                self.size_x_val = OptF32::NONE;
                self.size_y_val = OptF32::NONE;
            }
            Some(BgSize::Contain) => {
                self.size_meta = 3;
                self.size_x_val = OptF32::NONE;
                self.size_y_val = OptF32::NONE;
            }
            Some(BgSize::Custom(w, h)) => {
                let (wc, wv) = Self::encode_size_dim(w);
                let (hc, hv) = Self::encode_size_dim(h);
                self.size_meta = 4 | ((wc & 0x3) << 3) | ((hc & 0x3) << 5);
                self.size_x_val = wv;
                self.size_y_val = hv;
            }
        }
    }

    #[inline]
    pub const fn from_color(&self) -> Option<IssColor> {
        if (self.color_mask & Self::COLOR_FROM) != 0 {
            Some(self.from_color_raw)
        } else {
            None
        }
    }

    #[inline]
    pub const fn set_from_color(&mut self, v: Option<IssColor>) {
        match v {
            Some(c) => {
                self.from_color_raw = c;
                self.color_mask |= Self::COLOR_FROM;
                self.stop_keywords &= !0x3;
            }
            None => {
                self.from_color_raw = IssColor::TRANSPARENT;
                self.color_mask &= !Self::COLOR_FROM;
            }
        }
    }

    #[inline]
    pub const fn via_color(&self) -> Option<IssColor> {
        if (self.color_mask & Self::COLOR_VIA) != 0 {
            Some(self.via_color_raw)
        } else {
            None
        }
    }

    #[inline]
    pub const fn set_via_color(&mut self, v: Option<IssColor>) {
        match v {
            Some(c) => {
                self.via_color_raw = c;
                self.color_mask = (self.color_mask | Self::COLOR_VIA) & !Self::COLOR_VIA_CLEARED;
                self.stop_keywords &= !(0x3 << 2);
            }
            None => {
                self.via_color_raw = IssColor::TRANSPARENT;
                self.color_mask &= !Self::COLOR_VIA;
            }
        }
    }

    #[inline]
    pub const fn clear_via(&mut self) {
        self.via_color_raw = IssColor::TRANSPARENT;
        self.via_pos = OptF32::NONE;
        self.color_mask = (self.color_mask & !Self::COLOR_VIA) | Self::COLOR_VIA_CLEARED;
        self.stop_keywords &= !(0x3 << 2);
    }

    #[inline]
    pub const fn via_cleared(&self) -> bool {
        (self.color_mask & Self::COLOR_VIA_CLEARED) != 0
    }

    #[inline]
    pub const fn to_color(&self) -> Option<IssColor> {
        if (self.color_mask & Self::COLOR_TO) != 0 {
            Some(self.to_color_raw)
        } else {
            None
        }
    }

    #[inline]
    pub const fn set_to_color(&mut self, v: Option<IssColor>) {
        match v {
            Some(c) => {
                self.to_color_raw = c;
                self.color_mask |= Self::COLOR_TO;
                self.stop_keywords &= !(0x3 << 4);
            }
            None => {
                self.to_color_raw = IssColor::TRANSPARENT;
                self.color_mask &= !Self::COLOR_TO;
            }
        }
    }

    pub const fn is_empty(&self) -> bool {
        self.attachment.is_none()
            && self.clip.is_none()
            && self.origin.is_none()
            && self.color_keyword.is_none()
            && self.pos_x_val.is_none()
            && self.pos_y_val.is_none()
            && self.repeat.is_none()
            && (self.size_meta & 0x7) == 0
            && self.image_kind.is_none()
            && self.linear_dir.is_none()
            && self.angle_deg.is_none()
            && self.radial_shape.is_none()
            && self.radial_extent.is_none()
            && self.grad_at_x_val.is_none()
            && self.grad_at_y_val.is_none()
            && self.interp.is_none()
            && self.color_mask == 0
            && self.stop_keywords == 0
            && self.from_pos.is_none()
            && self.via_pos.is_none()
            && self.to_pos.is_none()
    }

    #[inline]
    pub const fn has_gradient(&self) -> bool {
        matches!(
            self.image_kind,
            Some(
                BgImageKind::LinearDir
                    | BgImageKind::LinearAngle
                    | BgImageKind::Radial
                    | BgImageKind::Conic
            )
        )
    }

    #[inline]
    pub const fn needs_bg_effects(&self) -> bool {
        self.has_gradient()
            || matches!(self.clip, Some(BgClip::Padding | BgClip::Content | BgClip::Text))
            || self.origin.is_some()
            || (self.size_meta & 0x7) != 0
            || self.pos_x_val.is_some()
            || self.pos_y_val.is_some()
            || self.repeat.is_some()
    }

    pub(crate) fn overlay_from(&mut self, src: &Self) {
        if *self == Self::EMPTY {
            *self = *src;
            return;
        }
        if src.pos_x_val.is_some() {
            self.pos_x_val = src.pos_x_val;
            self.coord_units = (self.coord_units & !Self::COORD_POS_X_PX)
                | (src.coord_units & Self::COORD_POS_X_PX);
        }
        if src.pos_y_val.is_some() {
            self.pos_y_val = src.pos_y_val;
            self.coord_units = (self.coord_units & !Self::COORD_POS_Y_PX)
                | (src.coord_units & Self::COORD_POS_Y_PX);
        }
        if (src.size_meta & 0x7) != 0 {
            self.size_meta = src.size_meta;
            self.size_x_val = src.size_x_val;
            self.size_y_val = src.size_y_val;
        }
        if src.angle_deg.is_some() {
            self.angle_deg = src.angle_deg;
        }
        if src.grad_at_x_val.is_some() {
            self.grad_at_x_val = src.grad_at_x_val;
            self.coord_units = (self.coord_units & !Self::COORD_AT_X_PX)
                | (src.coord_units & Self::COORD_AT_X_PX);
        }
        if src.grad_at_y_val.is_some() {
            self.grad_at_y_val = src.grad_at_y_val;
            self.coord_units = (self.coord_units & !Self::COORD_AT_Y_PX)
                | (src.coord_units & Self::COORD_AT_Y_PX);
        }
        if src.from_pos.is_some() {
            self.from_pos = src.from_pos;
        }
        if src.via_pos.is_some() {
            self.via_pos = src.via_pos;
        }
        if src.to_pos.is_some() {
            self.to_pos = src.to_pos;
        }
        if src.attachment.is_some() {
            self.attachment = src.attachment;
        }
        if src.clip.is_some() {
            self.clip = src.clip;
        }
        if src.origin.is_some() {
            self.origin = src.origin;
        }
        if src.color_keyword.is_some() {
            self.color_keyword = src.color_keyword;
        }
        if src.repeat.is_some() {
            self.repeat = src.repeat;
        }
        if src.image_kind.is_some() {
            self.image_kind = src.image_kind;
        }
        if src.linear_dir.is_some() {
            self.linear_dir = src.linear_dir;
        }
        if src.radial_shape.is_some() {
            self.radial_shape = src.radial_shape;
        }
        if src.radial_extent.is_some() {
            self.radial_extent = src.radial_extent;
        }
        if src.interp.is_some() {
            self.interp = src.interp;
        }
        if (src.color_mask & Self::COLOR_FROM) != 0 {
            self.set_from_color(Some(src.from_color_raw));
        } else if (src.stop_keywords & 0x3) != 0 {
            self.from_color_raw = IssColor::TRANSPARENT;
            self.color_mask &= !Self::COLOR_FROM;
            self.stop_keywords = (self.stop_keywords & !0x3) | (src.stop_keywords & 0x3);
        }
        if (src.color_mask & Self::COLOR_VIA) != 0 {
            self.set_via_color(Some(src.via_color_raw));
        } else if (src.color_mask & Self::COLOR_VIA_CLEARED) != 0 {
            self.clear_via();
        } else if ((src.stop_keywords >> 2) & 0x3) != 0 {
            self.via_color_raw = IssColor::TRANSPARENT;
            self.color_mask &= !(Self::COLOR_VIA | Self::COLOR_VIA_CLEARED);
            self.stop_keywords =
                (self.stop_keywords & !(0x3 << 2)) | (src.stop_keywords & (0x3 << 2));
        }
        if (src.color_mask & Self::COLOR_TO) != 0 {
            self.set_to_color(Some(src.to_color_raw));
        } else if ((src.stop_keywords >> 4) & 0x3) != 0 {
            self.to_color_raw = IssColor::TRANSPARENT;
            self.color_mask &= !Self::COLOR_TO;
            self.stop_keywords =
                (self.stop_keywords & !(0x3 << 4)) | (src.stop_keywords & (0x3 << 4));
        }
    }
}

/// Out-of-line per-side border color, border style, divide style, and outline storage
/// (`<= 40 bytes`, 0 bytes on simple or uniform solid-border widgets).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColdBorderOutline {
    /// Per-side border color payloads `[top, right, bottom, left]`.
    pub side_colors_raw: [IssColor; 4],
    /// 2-bit per-side state (`0=none, 1=color, 2=current, 3=inherit`):
    /// bits `0..2` top, `2..4` right, `4..6` bottom, `6..8` left.
    pub side_color_meta: u8,
    pub border_color_keyword: Option<BorderColorKeyword>,
    pub border_style: Option<BorderStyle>,
    pub divide_style: Option<BorderStyle>,
    pub divide_color_keyword: Option<BorderColorKeyword>,
    pub divide_x_reverse: bool,
    pub divide_y_reverse: bool,
    pub outline_width: OptF32,
    pub outline_color: Option<OutlineColor>,
    pub outline_style: Option<OutlineStyle>,
    pub outline_offset: OptF32,
}

impl Default for ColdBorderOutline {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl ColdBorderOutline {
    pub const EMPTY: Self = Self {
        side_colors_raw: [IssColor::TRANSPARENT; 4],
        side_color_meta: 0,
        border_color_keyword: None,
        border_style: None,
        divide_style: None,
        divide_color_keyword: None,
        divide_x_reverse: false,
        divide_y_reverse: false,
        outline_width: OptF32::NONE,
        outline_color: None,
        outline_style: None,
        outline_offset: OptF32::NONE,
    };

    #[inline]
    pub const fn side_color(&self, side: usize) -> Option<IssColor> {
        if ((self.side_color_meta >> (side * 2)) & 0x3) == 1 {
            Some(self.side_colors_raw[side])
        } else {
            None
        }
    }

    #[inline]
    pub const fn side_color_keyword(&self, side: usize) -> Option<BorderColorKeyword> {
        match (self.side_color_meta >> (side * 2)) & 0x3 {
            2 => Some(BorderColorKeyword::Current),
            3 => Some(BorderColorKeyword::Inherit),
            _ => None,
        }
    }

    #[inline]
    pub const fn side_colors(&self) -> [Option<IssColor>; 4] {
        [
            self.side_color(0),
            self.side_color(1),
            self.side_color(2),
            self.side_color(3),
        ]
    }

    #[inline]
    pub const fn side_color_keywords(&self) -> [Option<BorderColorKeyword>; 4] {
        [
            self.side_color_keyword(0),
            self.side_color_keyword(1),
            self.side_color_keyword(2),
            self.side_color_keyword(3),
        ]
    }

    #[inline]
    pub const fn set_side_color(&mut self, mask: u8, color: IssColor) {
        let mut i = 0;
        while i < 4 {
            if (mask & (1u8 << i)) != 0 {
                self.side_colors_raw[i] = color;
                let shift = i * 2;
                self.side_color_meta = (self.side_color_meta & !(0x3 << shift)) | (1 << shift);
            }
            i += 1;
        }
    }

    #[inline]
    pub const fn set_side_color_keyword(&mut self, mask: u8, kw: BorderColorKeyword) {
        let code: u8 = match kw {
            BorderColorKeyword::Current => 2,
            BorderColorKeyword::Inherit => 3,
        };
        let mut i = 0;
        while i < 4 {
            if (mask & (1u8 << i)) != 0 {
                self.side_colors_raw[i] = IssColor::TRANSPARENT;
                let shift = i * 2;
                self.side_color_meta = (self.side_color_meta & !(0x3 << shift)) | (code << shift);
            }
            i += 1;
        }
    }

    #[inline]
    pub const fn clear_side_colors(&mut self) {
        self.side_colors_raw = [IssColor::TRANSPARENT; 4];
        self.side_color_meta = 0;
    }

    pub const fn is_empty(&self) -> bool {
        self.side_color_meta == 0
            && self.border_color_keyword.is_none()
            && self.border_style.is_none()
            && self.divide_style.is_none()
            && self.divide_color_keyword.is_none()
            && !self.divide_x_reverse
            && !self.divide_y_reverse
            && self.outline_width.is_none()
            && self.outline_color.is_none()
            && self.outline_style.is_none()
            && self.outline_offset.is_none()
    }

    #[inline]
    pub const fn has_per_side_colors(&self) -> bool {
        self.side_color_meta != 0
    }

    #[inline]
    pub const fn has_visible_outline(&self) -> bool {
        if matches!(
            self.outline_style,
            Some(OutlineStyle::None | OutlineStyle::Hidden)
        ) {
            return false;
        }
        if self.outline_width.is_some() {
            return self.outline_width.unwrap_or(0.0) > 0.0;
        }
        matches!(
            self.outline_style,
            Some(
                OutlineStyle::Solid
                    | OutlineStyle::Dashed
                    | OutlineStyle::Dotted
                    | OutlineStyle::Double
            )
        )
    }

    #[inline]
    pub const fn needs_border_outline(&self) -> bool {
        self.has_per_side_colors()
            || matches!(
                self.border_style,
                Some(
                    BorderStyle::Dashed
                        | BorderStyle::Dotted
                        | BorderStyle::Double
                        | BorderStyle::Hidden
                        | BorderStyle::None
                )
            )
            || self.has_visible_outline()
    }

    pub(crate) fn overlay_from(&mut self, src: &Self) {
        if *self == Self::EMPTY {
            *self = *src;
            return;
        }
        for side in 0..4 {
            let shift = side * 2;
            let code = (src.side_color_meta >> shift) & 0x3;
            if code != 0 {
                self.side_colors_raw[side] = src.side_colors_raw[side];
                self.side_color_meta =
                    (self.side_color_meta & !(0x3 << shift)) | (code << shift);
            }
        }
        if src.border_color_keyword.is_some() {
            self.border_color_keyword = src.border_color_keyword;
        }
        if src.border_style.is_some() {
            self.border_style = src.border_style;
        }
        if src.divide_style.is_some() {
            self.divide_style = src.divide_style;
        }
        if src.divide_color_keyword.is_some() {
            self.divide_color_keyword = src.divide_color_keyword;
        }
        if src.divide_x_reverse {
            self.divide_x_reverse = true;
        }
        if src.divide_y_reverse {
            self.divide_y_reverse = true;
        }
        if src.outline_width.is_some() {
            self.outline_width = src.outline_width;
        }
        if src.outline_color.is_some() {
            self.outline_color = src.outline_color;
        }
        if src.outline_style.is_some() {
            self.outline_style = src.outline_style;
        }
        if src.outline_offset.is_some() {
            self.outline_offset = src.outline_offset;
        }
    }
}
