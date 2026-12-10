//! Table layout enums, 2D/3D transform types, and the out-of-line [`ColdTransforms`] slab.

use super::BgCoord;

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

/// Compact out-of-line storage (`64 B`, single CPU cache line, hard budget `<= 64 B`) for
/// Section 10 Tables (`#140..#143`) and Section 12 Transforms & Zoom (`#150..#160`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColdTransforms {
    /// Bitpacked table enums, backface/transform-style, perspective, rotate/scale/skew/transform flags.
    pub flags: u32,
    /// Bitpacked origin, translate, 3D, and zoom flags.
    pub flags2: u32,
    /// Independent `translate` X (px or % per `TRANSLATE_X_IS_PCT`).
    pub translate_x: f32,
    /// Independent `translate` Y (px or % per `TRANSLATE_Y_IS_PCT`).
    pub translate_y: f32,
    /// Independent `translate` Z (px).
    pub translate_z: f32,
    /// `transform-origin` X (% or px per `ORIGIN_X_IS_PX`, default 50%).
    pub origin_x: f32,
    /// `transform-origin` Y (% or px per `ORIGIN_Y_IS_PX`, default 50%).
    pub origin_y: f32,
    /// `perspective-origin` X (% or px per `PERSP_ORIGIN_X_IS_PX`, default 50%).
    pub persp_origin_x: f32,
    /// `perspective-origin` Y (% or px per `PERSP_ORIGIN_Y_IS_PX`, default 50%).
    pub persp_origin_y: f32,
    /// Independent `rotate` angle in 1/16 deg.
    pub rotate_q: i16,
    /// `transform` `rotateX(...)` angle in 1/16 deg.
    pub rotate_x_q: i16,
    /// `transform` `rotateY(...)` angle in 1/16 deg.
    pub rotate_y_q: i16,
    /// `transform` `rotateZ(...)` angle in 1/16 deg.
    pub rotate_z_q: i16,
    /// Independent `scale` X in 1/1000 (`1000` = 100%, signed for `-scale-*`).
    pub scale_x_q: i16,
    /// Independent `scale` Y in 1/1000.
    pub scale_y_q: i16,
    /// Independent `scale` Z in 1/1000.
    pub scale_z_q: i16,
    /// `transform` `skewX(...)` angle in 1/16 deg.
    pub skew_x_q: i16,
    /// `transform` `skewY(...)` angle in 1/16 deg.
    pub skew_y_q: i16,
    /// `transform-origin` Z in 1/16 px.
    pub origin_z_q: i16,
    /// `perspective` distance in 1/4 px (`0..16383.75 px`, exact for all Tailwind presets & 0.25px steps).
    pub perspective_q: u16,
    /// Table `border-spacing` X in 1/16 px.
    pub border_spacing_x_q: u16,
    /// Table `border-spacing` Y in 1/16 px.
    pub border_spacing_y_q: u16,
    /// CSS `zoom` factor in 1/1000 (`1000` = 100% / `normal`).
    pub zoom_q: u16,
}

impl Default for ColdTransforms {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl ColdTransforms {
    // flags bit layout (32 bits)
    const BORDER_COLLAPSE_SHIFT: u32 = 0;
    const BORDER_COLLAPSE_MASK: u32 = 0x3 << Self::BORDER_COLLAPSE_SHIFT;
    const TABLE_LAYOUT_SHIFT: u32 = 2;
    const TABLE_LAYOUT_MASK: u32 = 0x3 << Self::TABLE_LAYOUT_SHIFT;
    const CAPTION_SIDE_SHIFT: u32 = 4;
    const CAPTION_SIDE_MASK: u32 = 0x3 << Self::CAPTION_SIDE_SHIFT;
    pub const HAS_BORDER_SPACING_X: u32 = 1 << 6;
    pub const HAS_BORDER_SPACING_Y: u32 = 1 << 7;
    const BACKFACE_SHIFT: u32 = 8;
    const BACKFACE_MASK: u32 = 0x3 << Self::BACKFACE_SHIFT;
    const TRANSFORM_STYLE_SHIFT: u32 = 10;
    const TRANSFORM_STYLE_MASK: u32 = 0x3 << Self::TRANSFORM_STYLE_SHIFT;
    pub const HAS_PERSPECTIVE: u32 = 1 << 12;
    pub const PERSPECTIVE_NONE: u32 = 1 << 13;
    pub const HAS_PERSP_ORIGIN_X: u32 = 1 << 14;
    pub const HAS_PERSP_ORIGIN_Y: u32 = 1 << 15;
    pub const PERSP_ORIGIN_X_IS_PX: u32 = 1 << 16;
    pub const PERSP_ORIGIN_Y_IS_PX: u32 = 1 << 17;
    pub const HAS_ROTATE: u32 = 1 << 18;
    pub const ROTATE_NONE: u32 = 1 << 19;
    pub const HAS_ROTATE_X: u32 = 1 << 20;
    pub const HAS_ROTATE_Y: u32 = 1 << 21;
    pub const HAS_ROTATE_Z: u32 = 1 << 22;
    pub const HAS_SCALE_X: u32 = 1 << 23;
    pub const HAS_SCALE_Y: u32 = 1 << 24;
    pub const HAS_SCALE_Z: u32 = 1 << 25;
    pub const SCALE_3D: u32 = 1 << 26;
    pub const SCALE_NONE: u32 = 1 << 27;
    pub const HAS_SKEW_X: u32 = 1 << 28;
    pub const HAS_SKEW_Y: u32 = 1 << 29;
    pub const TRANSFORM_NONE: u32 = 1 << 30;
    pub const TRANSFORM_GPU: u32 = 1 << 31;

    // flags2 bit layout
    pub const TRANSFORM_CPU: u32 = 1 << 0;
    pub const HAS_ARBITRARY_TRANSFORM: u32 = 1 << 1;
    pub const HAS_ORIGIN_X: u32 = 1 << 2;
    pub const HAS_ORIGIN_Y: u32 = 1 << 3;
    pub const HAS_ORIGIN_Z: u32 = 1 << 4;
    pub const ORIGIN_X_IS_PX: u32 = 1 << 5;
    pub const ORIGIN_Y_IS_PX: u32 = 1 << 6;
    pub const HAS_TRANSLATE_X: u32 = 1 << 7;
    pub const HAS_TRANSLATE_Y: u32 = 1 << 8;
    pub const HAS_TRANSLATE_Z: u32 = 1 << 9;
    pub const TRANSLATE_X_IS_PCT: u32 = 1 << 10;
    pub const TRANSLATE_Y_IS_PCT: u32 = 1 << 11;
    pub const TRANSLATE_3D: u32 = 1 << 12;
    pub const TRANSLATE_NONE: u32 = 1 << 13;
    pub const HAS_ZOOM: u32 = 1 << 14;
    pub const ZOOM_NORMAL: u32 = 1 << 15;

    pub const EMPTY: Self = Self {
        flags: 0,
        flags2: 0,
        translate_x: 0.0,
        translate_y: 0.0,
        translate_z: 0.0,
        origin_x: 50.0,
        origin_y: 50.0,
        persp_origin_x: 50.0,
        persp_origin_y: 50.0,
        rotate_q: 0,
        rotate_x_q: 0,
        rotate_y_q: 0,
        rotate_z_q: 0,
        scale_x_q: 1000,
        scale_y_q: 1000,
        scale_z_q: 1000,
        skew_x_q: 0,
        skew_y_q: 0,
        origin_z_q: 0,
        perspective_q: 0,
        border_spacing_x_q: 0,
        border_spacing_y_q: 0,
        zoom_q: 1000,
    };

    #[inline]
    pub fn encode_perspective_q4(px: f32) -> u16 {
        (px.max(0.0) * 4.0).round().clamp(0.0, f32::from(u16::MAX)) as u16
    }

    #[inline]
    pub const fn decode_perspective_q4(q: u16) -> f32 {
        (q as f32) * 0.25
    }

    #[inline]
    pub fn encode_q16_i16(v: f32) -> i16 {
        (v * 16.0).round().clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16
    }

    #[inline]
    pub const fn decode_q16_i16(q: i16) -> f32 {
        (q as f32) / 16.0
    }

    #[inline]
    pub fn encode_q16_u16(v: f32) -> u16 {
        (v.max(0.0) * 16.0).round().clamp(0.0, f32::from(u16::MAX)) as u16
    }

    #[inline]
    pub const fn decode_q16_u16(q: u16) -> f32 {
        (q as f32) / 16.0
    }

    #[inline]
    pub fn encode_scale_q1000(v: f32) -> i16 {
        (v * 1000.0).round().clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16
    }

    #[inline]
    pub const fn decode_scale_q1000(q: i16) -> f32 {
        (q as f32) / 1000.0
    }

    #[inline]
    pub fn encode_zoom_q1000(v: f32) -> u16 {
        (v.max(0.0) * 1000.0).round().clamp(0.0, f32::from(u16::MAX)) as u16
    }

    #[inline]
    pub const fn decode_zoom_q1000(q: u16) -> f32 {
        (q as f32) / 1000.0
    }

    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.flags == 0 && self.flags2 == 0
    }

    // --- Section 10: Tables (#140..#143) ---

    #[inline]
    pub const fn border_collapse(&self) -> Option<BorderCollapse> {
        match (self.flags >> Self::BORDER_COLLAPSE_SHIFT) & 0x3 {
            1 => Some(BorderCollapse::Collapse),
            2 => Some(BorderCollapse::Separate),
            _ => None,
        }
    }

    #[inline]
    pub fn set_border_collapse(&mut self, v: Option<BorderCollapse>) {
        let bits = match v {
            Some(bc) => bc as u32,
            None => 0,
        };
        self.flags = (self.flags & !Self::BORDER_COLLAPSE_MASK) | (bits << Self::BORDER_COLLAPSE_SHIFT);
    }

    #[inline]
    pub const fn table_layout(&self) -> Option<TableLayout> {
        match (self.flags >> Self::TABLE_LAYOUT_SHIFT) & 0x3 {
            1 => Some(TableLayout::Auto),
            2 => Some(TableLayout::Fixed),
            _ => None,
        }
    }

    #[inline]
    pub fn set_table_layout(&mut self, v: Option<TableLayout>) {
        let bits = match v {
            Some(tl) => tl as u32,
            None => 0,
        };
        self.flags = (self.flags & !Self::TABLE_LAYOUT_MASK) | (bits << Self::TABLE_LAYOUT_SHIFT);
    }

    #[inline]
    pub const fn caption_side(&self) -> Option<CaptionSide> {
        match (self.flags >> Self::CAPTION_SIDE_SHIFT) & 0x3 {
            1 => Some(CaptionSide::Top),
            2 => Some(CaptionSide::Bottom),
            _ => None,
        }
    }

    #[inline]
    pub fn set_caption_side(&mut self, v: Option<CaptionSide>) {
        let bits = match v {
            Some(cs) => cs as u32,
            None => 0,
        };
        self.flags = (self.flags & !Self::CAPTION_SIDE_MASK) | (bits << Self::CAPTION_SIDE_SHIFT);
    }

    #[inline]
    pub const fn border_spacing_x(&self) -> Option<f32> {
        if (self.flags & Self::HAS_BORDER_SPACING_X) != 0 {
            Some(Self::decode_q16_u16(self.border_spacing_x_q))
        } else {
            None
        }
    }

    #[inline]
    pub const fn border_spacing_y(&self) -> Option<f32> {
        if (self.flags & Self::HAS_BORDER_SPACING_Y) != 0 {
            Some(Self::decode_q16_u16(self.border_spacing_y_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_border_spacing_x(&mut self, px: f32) {
        self.flags |= Self::HAS_BORDER_SPACING_X;
        self.border_spacing_x_q = Self::encode_q16_u16(px);
    }

    #[inline]
    pub fn set_border_spacing_y(&mut self, px: f32) {
        self.flags |= Self::HAS_BORDER_SPACING_Y;
        self.border_spacing_y_q = Self::encode_q16_u16(px);
    }

    #[inline]
    pub fn set_border_spacing(&mut self, px: f32) {
        let q = Self::encode_q16_u16(px);
        self.flags |= Self::HAS_BORDER_SPACING_X | Self::HAS_BORDER_SPACING_Y;
        self.border_spacing_x_q = q;
        self.border_spacing_y_q = q;
    }

    // --- Section 12: Transforms (#150..#160) ---

    #[inline]
    pub const fn backface_visibility(&self) -> Option<BackfaceVisibility> {
        match (self.flags >> Self::BACKFACE_SHIFT) & 0x3 {
            1 => Some(BackfaceVisibility::Visible),
            2 => Some(BackfaceVisibility::Hidden),
            _ => None,
        }
    }

    #[inline]
    pub fn set_backface_visibility(&mut self, v: Option<BackfaceVisibility>) {
        let bits = match v {
            Some(bv) => bv as u32,
            None => 0,
        };
        self.flags = (self.flags & !Self::BACKFACE_MASK) | (bits << Self::BACKFACE_SHIFT);
    }

    #[inline]
    pub const fn transform_style(&self) -> Option<TransformStyle> {
        match (self.flags >> Self::TRANSFORM_STYLE_SHIFT) & 0x3 {
            1 => Some(TransformStyle::Flat),
            2 => Some(TransformStyle::Preserve3d),
            _ => None,
        }
    }

    #[inline]
    pub fn set_transform_style(&mut self, v: Option<TransformStyle>) {
        let bits = match v {
            Some(ts) => ts as u32,
            None => 0,
        };
        self.flags = (self.flags & !Self::TRANSFORM_STYLE_MASK) | (bits << Self::TRANSFORM_STYLE_SHIFT);
    }

    #[inline]
    pub const fn perspective(&self) -> Option<f32> {
        if (self.flags & Self::HAS_PERSPECTIVE) != 0 {
            Some(Self::decode_perspective_q4(self.perspective_q))
        } else {
            None
        }
    }

    #[inline]
    pub const fn perspective_none(&self) -> bool {
        (self.flags & Self::PERSPECTIVE_NONE) != 0
    }

    #[inline]
    pub fn set_perspective(&mut self, px: f32) {
        self.flags = (self.flags & !Self::PERSPECTIVE_NONE) | Self::HAS_PERSPECTIVE;
        self.perspective_q = Self::encode_perspective_q4(px);
    }

    #[inline]
    pub fn set_perspective_none(&mut self) {
        self.flags = (self.flags & !Self::HAS_PERSPECTIVE) | Self::PERSPECTIVE_NONE;
        self.perspective_q = 0;
    }

    #[inline]
    pub const fn perspective_origin_x(&self) -> Option<BgCoord> {
        if (self.flags & Self::HAS_PERSP_ORIGIN_X) != 0 {
            if (self.flags & Self::PERSP_ORIGIN_X_IS_PX) != 0 {
                Some(BgCoord::Px(self.persp_origin_x))
            } else {
                Some(BgCoord::Percent(self.persp_origin_x))
            }
        } else {
            None
        }
    }

    #[inline]
    pub const fn perspective_origin_y(&self) -> Option<BgCoord> {
        if (self.flags & Self::HAS_PERSP_ORIGIN_Y) != 0 {
            if (self.flags & Self::PERSP_ORIGIN_Y_IS_PX) != 0 {
                Some(BgCoord::Px(self.persp_origin_y))
            } else {
                Some(BgCoord::Percent(self.persp_origin_y))
            }
        } else {
            None
        }
    }

    #[inline]
    pub fn set_perspective_origin_x(&mut self, coord: BgCoord) {
        self.flags |= Self::HAS_PERSP_ORIGIN_X;
        match coord {
            BgCoord::Px(v) => {
                self.flags |= Self::PERSP_ORIGIN_X_IS_PX;
                self.persp_origin_x = v;
            }
            BgCoord::Percent(v) => {
                self.flags &= !Self::PERSP_ORIGIN_X_IS_PX;
                self.persp_origin_x = v;
            }
        }
    }

    #[inline]
    pub fn set_perspective_origin_y(&mut self, coord: BgCoord) {
        self.flags |= Self::HAS_PERSP_ORIGIN_Y;
        match coord {
            BgCoord::Px(v) => {
                self.flags |= Self::PERSP_ORIGIN_Y_IS_PX;
                self.persp_origin_y = v;
            }
            BgCoord::Percent(v) => {
                self.flags &= !Self::PERSP_ORIGIN_Y_IS_PX;
                self.persp_origin_y = v;
            }
        }
    }

    #[inline]
    pub const fn rotate(&self) -> Option<f32> {
        if (self.flags & Self::HAS_ROTATE) != 0 {
            Some(Self::decode_q16_i16(self.rotate_q))
        } else {
            None
        }
    }

    #[inline]
    pub const fn rotate_none(&self) -> bool {
        (self.flags & Self::ROTATE_NONE) != 0
    }

    #[inline]
    pub fn set_rotate(&mut self, deg: f32) {
        self.flags = (self.flags & !Self::ROTATE_NONE) | Self::HAS_ROTATE;
        self.rotate_q = Self::encode_q16_i16(deg);
    }

    #[inline]
    pub fn set_rotate_none(&mut self) {
        self.flags = (self.flags & !Self::HAS_ROTATE) | Self::ROTATE_NONE;
        self.rotate_q = 0;
    }

    #[inline]
    pub const fn rotate_x(&self) -> Option<f32> {
        if (self.flags & Self::HAS_ROTATE_X) != 0 {
            Some(Self::decode_q16_i16(self.rotate_x_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_rotate_x(&mut self, deg: f32) {
        self.flags = (self.flags & !Self::TRANSFORM_NONE) | Self::HAS_ROTATE_X;
        self.flags2 &= !Self::HAS_ARBITRARY_TRANSFORM;
        self.rotate_x_q = Self::encode_q16_i16(deg);
    }

    #[inline]
    pub const fn rotate_y(&self) -> Option<f32> {
        if (self.flags & Self::HAS_ROTATE_Y) != 0 {
            Some(Self::decode_q16_i16(self.rotate_y_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_rotate_y(&mut self, deg: f32) {
        self.flags = (self.flags & !Self::TRANSFORM_NONE) | Self::HAS_ROTATE_Y;
        self.flags2 &= !Self::HAS_ARBITRARY_TRANSFORM;
        self.rotate_y_q = Self::encode_q16_i16(deg);
    }

    #[inline]
    pub const fn rotate_z(&self) -> Option<f32> {
        if (self.flags & Self::HAS_ROTATE_Z) != 0 {
            Some(Self::decode_q16_i16(self.rotate_z_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_rotate_z(&mut self, deg: f32) {
        self.flags = (self.flags & !Self::TRANSFORM_NONE) | Self::HAS_ROTATE_Z;
        self.flags2 &= !Self::HAS_ARBITRARY_TRANSFORM;
        self.rotate_z_q = Self::encode_q16_i16(deg);
    }

    #[inline]
    pub const fn scale_x(&self) -> Option<f32> {
        if (self.flags & Self::HAS_SCALE_X) != 0 {
            Some(Self::decode_scale_q1000(self.scale_x_q))
        } else {
            None
        }
    }

    #[inline]
    pub const fn scale_y(&self) -> Option<f32> {
        if (self.flags & Self::HAS_SCALE_Y) != 0 {
            Some(Self::decode_scale_q1000(self.scale_y_q))
        } else {
            None
        }
    }

    #[inline]
    pub const fn scale_z(&self) -> Option<f32> {
        if (self.flags & Self::HAS_SCALE_Z) != 0 {
            Some(Self::decode_scale_q1000(self.scale_z_q))
        } else {
            None
        }
    }

    #[inline]
    pub const fn scale_3d(&self) -> bool {
        (self.flags & Self::SCALE_3D) != 0
    }

    #[inline]
    pub const fn scale_none(&self) -> bool {
        (self.flags & Self::SCALE_NONE) != 0
    }

    #[inline]
    pub fn set_scale(&mut self, factor: f32) {
        let q = Self::encode_scale_q1000(factor);
        self.flags = (self.flags & !Self::SCALE_NONE) | Self::HAS_SCALE_X | Self::HAS_SCALE_Y;
        self.scale_x_q = q;
        self.scale_y_q = q;
    }

    #[inline]
    pub fn set_scale_x(&mut self, factor: f32) {
        self.flags = (self.flags & !Self::SCALE_NONE) | Self::HAS_SCALE_X;
        self.scale_x_q = Self::encode_scale_q1000(factor);
    }

    #[inline]
    pub fn set_scale_y(&mut self, factor: f32) {
        self.flags = (self.flags & !Self::SCALE_NONE) | Self::HAS_SCALE_Y;
        self.scale_y_q = Self::encode_scale_q1000(factor);
    }

    #[inline]
    pub fn set_scale_z(&mut self, factor: f32) {
        self.flags = (self.flags & !Self::SCALE_NONE) | Self::HAS_SCALE_Z | Self::SCALE_3D;
        self.scale_z_q = Self::encode_scale_q1000(factor);
    }

    #[inline]
    pub fn set_scale_3d(&mut self) {
        self.flags = (self.flags & !Self::SCALE_NONE) | Self::SCALE_3D;
    }

    #[inline]
    pub fn set_scale_none(&mut self) {
        self.flags = (self.flags & !(Self::HAS_SCALE_X | Self::HAS_SCALE_Y | Self::HAS_SCALE_Z | Self::SCALE_3D))
            | Self::SCALE_NONE;
        self.scale_x_q = 1000;
        self.scale_y_q = 1000;
        self.scale_z_q = 1000;
    }

    #[inline]
    pub const fn skew_x(&self) -> Option<f32> {
        if (self.flags & Self::HAS_SKEW_X) != 0 {
            Some(Self::decode_q16_i16(self.skew_x_q))
        } else {
            None
        }
    }

    #[inline]
    pub const fn skew_y(&self) -> Option<f32> {
        if (self.flags & Self::HAS_SKEW_Y) != 0 {
            Some(Self::decode_q16_i16(self.skew_y_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_skew(&mut self, deg: f32) {
        let q = Self::encode_q16_i16(deg);
        self.flags = (self.flags & !Self::TRANSFORM_NONE) | Self::HAS_SKEW_X | Self::HAS_SKEW_Y;
        self.flags2 &= !Self::HAS_ARBITRARY_TRANSFORM;
        self.skew_x_q = q;
        self.skew_y_q = q;
    }

    #[inline]
    pub fn set_skew_x(&mut self, deg: f32) {
        self.flags = (self.flags & !Self::TRANSFORM_NONE) | Self::HAS_SKEW_X;
        self.flags2 &= !Self::HAS_ARBITRARY_TRANSFORM;
        self.skew_x_q = Self::encode_q16_i16(deg);
    }

    #[inline]
    pub fn set_skew_y(&mut self, deg: f32) {
        self.flags = (self.flags & !Self::TRANSFORM_NONE) | Self::HAS_SKEW_Y;
        self.flags2 &= !Self::HAS_ARBITRARY_TRANSFORM;
        self.skew_y_q = Self::encode_q16_i16(deg);
    }

    #[inline]
    pub const fn transform_none(&self) -> bool {
        (self.flags & Self::TRANSFORM_NONE) != 0
    }

    #[inline]
    pub const fn transform_gpu(&self) -> bool {
        (self.flags & Self::TRANSFORM_GPU) != 0
    }

    #[inline]
    pub const fn transform_cpu(&self) -> bool {
        (self.flags2 & Self::TRANSFORM_CPU) != 0
    }

    #[inline]
    pub fn set_transform_none(&mut self) {
        self.flags = (self.flags
            & !(Self::HAS_ROTATE_X
                | Self::HAS_ROTATE_Y
                | Self::HAS_ROTATE_Z
                | Self::HAS_SKEW_X
                | Self::HAS_SKEW_Y
                | Self::TRANSFORM_GPU))
            | Self::TRANSFORM_NONE;
        self.flags2 &= !(Self::TRANSFORM_CPU | Self::HAS_ARBITRARY_TRANSFORM);
        self.rotate_x_q = 0;
        self.rotate_y_q = 0;
        self.rotate_z_q = 0;
        self.skew_x_q = 0;
        self.skew_y_q = 0;
    }

    #[inline]
    pub fn set_transform_gpu(&mut self) {
        self.flags = (self.flags & !Self::TRANSFORM_NONE) | Self::TRANSFORM_GPU;
        self.flags2 &= !(Self::TRANSFORM_CPU | Self::HAS_ARBITRARY_TRANSFORM);
    }

    #[inline]
    pub fn set_transform_cpu(&mut self) {
        self.flags &= !(Self::TRANSFORM_NONE | Self::TRANSFORM_GPU);
        self.flags2 = (self.flags2 & !Self::HAS_ARBITRARY_TRANSFORM) | Self::TRANSFORM_CPU;
    }

    #[inline]
    pub const fn origin_x(&self) -> Option<BgCoord> {
        if (self.flags2 & Self::HAS_ORIGIN_X) != 0 {
            if (self.flags2 & Self::ORIGIN_X_IS_PX) != 0 {
                Some(BgCoord::Px(self.origin_x))
            } else {
                Some(BgCoord::Percent(self.origin_x))
            }
        } else {
            None
        }
    }

    #[inline]
    pub const fn origin_y(&self) -> Option<BgCoord> {
        if (self.flags2 & Self::HAS_ORIGIN_Y) != 0 {
            if (self.flags2 & Self::ORIGIN_Y_IS_PX) != 0 {
                Some(BgCoord::Px(self.origin_y))
            } else {
                Some(BgCoord::Percent(self.origin_y))
            }
        } else {
            None
        }
    }

    #[inline]
    pub const fn origin_z(&self) -> Option<f32> {
        if (self.flags2 & Self::HAS_ORIGIN_Z) != 0 {
            Some(Self::decode_q16_i16(self.origin_z_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_origin_x(&mut self, coord: BgCoord) {
        self.flags2 |= Self::HAS_ORIGIN_X;
        match coord {
            BgCoord::Px(v) => {
                self.flags2 |= Self::ORIGIN_X_IS_PX;
                self.origin_x = v;
            }
            BgCoord::Percent(v) => {
                self.flags2 &= !Self::ORIGIN_X_IS_PX;
                self.origin_x = v;
            }
        }
    }

    #[inline]
    pub fn set_origin_y(&mut self, coord: BgCoord) {
        self.flags2 |= Self::HAS_ORIGIN_Y;
        match coord {
            BgCoord::Px(v) => {
                self.flags2 |= Self::ORIGIN_Y_IS_PX;
                self.origin_y = v;
            }
            BgCoord::Percent(v) => {
                self.flags2 &= !Self::ORIGIN_Y_IS_PX;
                self.origin_y = v;
            }
        }
    }

    #[inline]
    pub fn set_origin_z(&mut self, px: f32) {
        self.flags2 |= Self::HAS_ORIGIN_Z;
        self.origin_z_q = Self::encode_q16_i16(px);
    }

    #[inline]
    pub fn clear_origin_z(&mut self) {
        self.flags2 &= !Self::HAS_ORIGIN_Z;
        self.origin_z_q = 0;
    }

    #[inline]
    pub const fn translate_x(&self) -> Option<BgCoord> {
        if (self.flags2 & Self::HAS_TRANSLATE_X) != 0 {
            if (self.flags2 & Self::TRANSLATE_X_IS_PCT) != 0 {
                Some(BgCoord::Percent(self.translate_x))
            } else {
                Some(BgCoord::Px(self.translate_x))
            }
        } else {
            None
        }
    }

    #[inline]
    pub const fn translate_y(&self) -> Option<BgCoord> {
        if (self.flags2 & Self::HAS_TRANSLATE_Y) != 0 {
            if (self.flags2 & Self::TRANSLATE_Y_IS_PCT) != 0 {
                Some(BgCoord::Percent(self.translate_y))
            } else {
                Some(BgCoord::Px(self.translate_y))
            }
        } else {
            None
        }
    }

    #[inline]
    pub const fn translate_z(&self) -> Option<f32> {
        if (self.flags2 & Self::HAS_TRANSLATE_Z) != 0 {
            Some(self.translate_z)
        } else {
            None
        }
    }

    #[inline]
    pub const fn translate_3d(&self) -> bool {
        (self.flags2 & Self::TRANSLATE_3D) != 0
    }

    #[inline]
    pub const fn translate_none(&self) -> bool {
        (self.flags2 & Self::TRANSLATE_NONE) != 0
    }

    #[inline]
    pub fn set_translate(&mut self, coord: BgCoord) {
        self.set_translate_x(coord);
        self.set_translate_y(coord);
    }

    #[inline]
    pub fn set_translate_x(&mut self, coord: BgCoord) {
        self.flags2 = (self.flags2 & !Self::TRANSLATE_NONE) | Self::HAS_TRANSLATE_X;
        match coord {
            BgCoord::Px(v) => {
                self.flags2 &= !Self::TRANSLATE_X_IS_PCT;
                self.translate_x = v;
            }
            BgCoord::Percent(v) => {
                self.flags2 |= Self::TRANSLATE_X_IS_PCT;
                self.translate_x = v;
            }
        }
    }

    #[inline]
    pub fn set_translate_y(&mut self, coord: BgCoord) {
        self.flags2 = (self.flags2 & !Self::TRANSLATE_NONE) | Self::HAS_TRANSLATE_Y;
        match coord {
            BgCoord::Px(v) => {
                self.flags2 &= !Self::TRANSLATE_Y_IS_PCT;
                self.translate_y = v;
            }
            BgCoord::Percent(v) => {
                self.flags2 |= Self::TRANSLATE_Y_IS_PCT;
                self.translate_y = v;
            }
        }
    }

    #[inline]
    pub fn set_translate_z(&mut self, px: f32) {
        self.flags2 =
            (self.flags2 & !Self::TRANSLATE_NONE) | Self::HAS_TRANSLATE_Z | Self::TRANSLATE_3D;
        self.translate_z = px;
    }

    #[inline]
    pub fn set_translate_3d(&mut self) {
        self.flags2 = (self.flags2 & !Self::TRANSLATE_NONE) | Self::TRANSLATE_3D;
    }

    #[inline]
    pub fn set_translate_none(&mut self) {
        self.flags2 = (self.flags2
            & !(Self::HAS_TRANSLATE_X
                | Self::HAS_TRANSLATE_Y
                | Self::HAS_TRANSLATE_Z
                | Self::TRANSLATE_X_IS_PCT
                | Self::TRANSLATE_Y_IS_PCT
                | Self::TRANSLATE_3D))
            | Self::TRANSLATE_NONE;
        self.translate_x = 0.0;
        self.translate_y = 0.0;
        self.translate_z = 0.0;
    }

    #[inline]
    pub const fn zoom(&self) -> Option<f32> {
        if (self.flags2 & Self::HAS_ZOOM) != 0 {
            Some(Self::decode_zoom_q1000(self.zoom_q))
        } else {
            None
        }
    }

    #[inline]
    pub const fn zoom_normal(&self) -> bool {
        (self.flags2 & Self::ZOOM_NORMAL) != 0
    }

    #[inline]
    pub fn set_zoom(&mut self, factor: f32) {
        self.flags2 = (self.flags2 & !Self::ZOOM_NORMAL) | Self::HAS_ZOOM;
        self.zoom_q = Self::encode_zoom_q1000(factor);
    }

    #[inline]
    pub fn set_zoom_normal(&mut self) {
        self.flags2 = (self.flags2 & !Self::HAS_ZOOM) | Self::ZOOM_NORMAL;
        self.zoom_q = 1000;
    }

    #[inline]
    pub const fn has_active_transform(&self) -> bool {
        let has_t = ((self.flags2 & Self::HAS_TRANSLATE_X) != 0 && self.translate_x != 0.0)
            || ((self.flags2 & Self::HAS_TRANSLATE_Y) != 0 && self.translate_y != 0.0)
            || ((self.flags2 & Self::HAS_TRANSLATE_Z) != 0 && self.translate_z != 0.0);
        let has_r = ((self.flags & Self::HAS_ROTATE) != 0 && self.rotate_q != 0)
            || ((self.flags & Self::HAS_ROTATE_X) != 0 && self.rotate_x_q != 0)
            || ((self.flags & Self::HAS_ROTATE_Y) != 0 && self.rotate_y_q != 0)
            || ((self.flags & Self::HAS_ROTATE_Z) != 0 && self.rotate_z_q != 0);
        let has_s = ((self.flags & Self::HAS_SCALE_X) != 0 && self.scale_x_q != 1000)
            || ((self.flags & Self::HAS_SCALE_Y) != 0 && self.scale_y_q != 1000)
            || ((self.flags & Self::HAS_SCALE_Z) != 0 && self.scale_z_q != 1000);
        let has_sk = ((self.flags & Self::HAS_SKEW_X) != 0 && self.skew_x_q != 0)
            || ((self.flags & Self::HAS_SKEW_Y) != 0 && self.skew_y_q != 0);
        has_t || has_r || has_s || has_sk || (self.flags2 & Self::HAS_ARBITRARY_TRANSFORM) != 0
    }

    #[inline]
    pub const fn has_active_perspective(&self) -> bool {
        (self.flags & Self::HAS_PERSPECTIVE) != 0 && self.perspective_q > 0
    }

    #[inline]
    pub const fn has_active_zoom(&self) -> bool {
        (self.flags2 & Self::HAS_ZOOM) != 0 && self.zoom_q != 1000
    }

    #[inline]
    pub const fn needs_container_transforms(&self) -> bool {
        self.has_active_transform()
            || self.has_active_perspective()
            || self.has_active_zoom()
            || matches!(self.transform_style(), Some(TransformStyle::Preserve3d))
            || matches!(self.backface_visibility(), Some(BackfaceVisibility::Hidden))
    }

    pub(crate) fn overlay_from(&mut self, src: &Self) {
        if *self == Self::EMPTY {
            *self = *src;
            return;
        }
        if let Some(v) = src.border_collapse() {
            self.set_border_collapse(Some(v));
        }
        if let Some(v) = src.table_layout() {
            self.set_table_layout(Some(v));
        }
        if let Some(v) = src.caption_side() {
            self.set_caption_side(Some(v));
        }
        if (src.flags & Self::HAS_BORDER_SPACING_X) != 0 {
            self.flags |= Self::HAS_BORDER_SPACING_X;
            self.border_spacing_x_q = src.border_spacing_x_q;
        }
        if (src.flags & Self::HAS_BORDER_SPACING_Y) != 0 {
            self.flags |= Self::HAS_BORDER_SPACING_Y;
            self.border_spacing_y_q = src.border_spacing_y_q;
        }
        if let Some(v) = src.backface_visibility() {
            self.set_backface_visibility(Some(v));
        }
        if let Some(v) = src.transform_style() {
            self.set_transform_style(Some(v));
        }
        if (src.flags & Self::PERSPECTIVE_NONE) != 0 {
            self.set_perspective_none();
        } else if (src.flags & Self::HAS_PERSPECTIVE) != 0 {
            self.flags = (self.flags & !Self::PERSPECTIVE_NONE) | Self::HAS_PERSPECTIVE;
            self.perspective_q = src.perspective_q;
        }
        if let Some(v) = src.perspective_origin_x() {
            self.set_perspective_origin_x(v);
        }
        if let Some(v) = src.perspective_origin_y() {
            self.set_perspective_origin_y(v);
        }
        if (src.flags & Self::ROTATE_NONE) != 0 {
            self.set_rotate_none();
        } else if (src.flags & Self::HAS_ROTATE) != 0 {
            self.flags = (self.flags & !Self::ROTATE_NONE) | Self::HAS_ROTATE;
            self.rotate_q = src.rotate_q;
        }
        if (src.flags & Self::SCALE_NONE) != 0 {
            self.set_scale_none();
        } else {
            if (src.flags & Self::HAS_SCALE_X) != 0 {
                self.flags = (self.flags & !Self::SCALE_NONE) | Self::HAS_SCALE_X;
                self.scale_x_q = src.scale_x_q;
            }
            if (src.flags & Self::HAS_SCALE_Y) != 0 {
                self.flags = (self.flags & !Self::SCALE_NONE) | Self::HAS_SCALE_Y;
                self.scale_y_q = src.scale_y_q;
            }
            if (src.flags & Self::HAS_SCALE_Z) != 0 {
                self.flags = (self.flags & !Self::SCALE_NONE) | Self::HAS_SCALE_Z;
                self.scale_z_q = src.scale_z_q;
            }
            if (src.flags & Self::SCALE_3D) != 0 {
                self.flags = (self.flags & !Self::SCALE_NONE) | Self::SCALE_3D;
            }
        }
        if (src.flags2 & Self::TRANSLATE_NONE) != 0 {
            self.set_translate_none();
        } else {
            if (src.flags2 & Self::HAS_TRANSLATE_X) != 0 {
                self.flags2 = (self.flags2 & !(Self::TRANSLATE_NONE | Self::TRANSLATE_X_IS_PCT))
                    | Self::HAS_TRANSLATE_X
                    | (src.flags2 & Self::TRANSLATE_X_IS_PCT);
                self.translate_x = src.translate_x;
            }
            if (src.flags2 & Self::HAS_TRANSLATE_Y) != 0 {
                self.flags2 = (self.flags2 & !(Self::TRANSLATE_NONE | Self::TRANSLATE_Y_IS_PCT))
                    | Self::HAS_TRANSLATE_Y
                    | (src.flags2 & Self::TRANSLATE_Y_IS_PCT);
                self.translate_y = src.translate_y;
            }
            if (src.flags2 & Self::HAS_TRANSLATE_Z) != 0 {
                self.flags2 = (self.flags2 & !Self::TRANSLATE_NONE) | Self::HAS_TRANSLATE_Z;
                self.translate_z = src.translate_z;
            }
            if (src.flags2 & Self::TRANSLATE_3D) != 0 {
                self.flags2 = (self.flags2 & !Self::TRANSLATE_NONE) | Self::TRANSLATE_3D;
            }
        }
        if (src.flags & Self::TRANSFORM_NONE) != 0 {
            self.set_transform_none();
        } else {
            if (src.flags2 & Self::HAS_ARBITRARY_TRANSFORM) != 0 {
                self.flags &= !Self::TRANSFORM_NONE;
                self.flags2 |= Self::HAS_ARBITRARY_TRANSFORM;
            }
            if (src.flags & Self::HAS_ROTATE_X) != 0 {
                self.flags = (self.flags & !Self::TRANSFORM_NONE) | Self::HAS_ROTATE_X;
                self.rotate_x_q = src.rotate_x_q;
            }
            if (src.flags & Self::HAS_ROTATE_Y) != 0 {
                self.flags = (self.flags & !Self::TRANSFORM_NONE) | Self::HAS_ROTATE_Y;
                self.rotate_y_q = src.rotate_y_q;
            }
            if (src.flags & Self::HAS_ROTATE_Z) != 0 {
                self.flags = (self.flags & !Self::TRANSFORM_NONE) | Self::HAS_ROTATE_Z;
                self.rotate_z_q = src.rotate_z_q;
            }
            if (src.flags & Self::HAS_SKEW_X) != 0 {
                self.flags = (self.flags & !Self::TRANSFORM_NONE) | Self::HAS_SKEW_X;
                self.skew_x_q = src.skew_x_q;
            }
            if (src.flags & Self::HAS_SKEW_Y) != 0 {
                self.flags = (self.flags & !Self::TRANSFORM_NONE) | Self::HAS_SKEW_Y;
                self.skew_y_q = src.skew_y_q;
            }
            if (src.flags & Self::TRANSFORM_GPU) != 0 {
                self.flags = (self.flags & !Self::TRANSFORM_NONE) | Self::TRANSFORM_GPU;
                self.flags2 &= !Self::TRANSFORM_CPU;
            } else if (src.flags2 & Self::TRANSFORM_CPU) != 0 {
                self.flags &= !(Self::TRANSFORM_NONE | Self::TRANSFORM_GPU);
                self.flags2 |= Self::TRANSFORM_CPU;
            }
        }
        if (src.flags2 & Self::HAS_ORIGIN_X) != 0 {
            self.flags2 = (self.flags2 & !Self::ORIGIN_X_IS_PX)
                | Self::HAS_ORIGIN_X
                | (src.flags2 & Self::ORIGIN_X_IS_PX);
            self.origin_x = src.origin_x;
        }
        if (src.flags2 & Self::HAS_ORIGIN_Y) != 0 {
            self.flags2 = (self.flags2 & !Self::ORIGIN_Y_IS_PX)
                | Self::HAS_ORIGIN_Y
                | (src.flags2 & Self::ORIGIN_Y_IS_PX);
            self.origin_y = src.origin_y;
        }
        if (src.flags2 & Self::HAS_ORIGIN_Z) != 0 {
            self.flags2 |= Self::HAS_ORIGIN_Z;
            self.origin_z_q = src.origin_z_q;
        }
        if (src.flags2 & Self::ZOOM_NORMAL) != 0 {
            self.set_zoom_normal();
        } else if (src.flags2 & Self::HAS_ZOOM) != 0 {
            self.flags2 = (self.flags2 & !Self::ZOOM_NORMAL) | Self::HAS_ZOOM;
            self.zoom_q = src.zoom_q;
        }
    }
}
