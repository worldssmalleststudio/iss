//! Shadows, inset rings, text shadows, CSS masks, and the out-of-line [`ColdEffects`] slab.

use super::BorderColorKeyword;
use crate::color::IssColor;
use super::{BgBlendMode, BgCoord, BgSize, BgSizeDim, MixBlendMode, RadialExtent, RadialShape};

// --- Section 8: Effects (#106..#119) ---

/// Compact 12-byte arbitrary shadow layer (`dx, dy, blur, spread` in 1/16 px fixed-point + `IssColor`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompactShadow {
    pub dx_q: i16,
    pub dy_q: i16,
    pub blur_q: i16,
    pub spread_q: i16,
    pub color: IssColor,
}

impl CompactShadow {
    pub const ZERO: Self = Self {
        dx_q: 0,
        dy_q: 0,
        blur_q: 0,
        spread_q: 0,
        color: IssColor::TRANSPARENT,
    };

    #[inline]
    pub fn from_px(dx: f32, dy: f32, blur: f32, spread: f32, color: IssColor) -> Self {
        let q = |v: f32| (v * 16.0).round().clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16;
        Self {
            dx_q: q(dx),
            dy_q: q(dy),
            blur_q: q(blur.max(0.0)),
            spread_q: q(spread),
            color,
        }
    }

    #[inline]
    pub const fn dx(self) -> f32 {
        (self.dx_q as f32) / 16.0
    }

    #[inline]
    pub const fn dy(self) -> f32 {
        (self.dy_q as f32) / 16.0
    }

    #[inline]
    pub const fn blur(self) -> f32 {
        (self.blur_q as f32) / 16.0
    }

    #[inline]
    pub const fn spread(self) -> f32 {
        (self.spread_q as f32) / 16.0
    }
}

/// Color or CSS keyword for `shadow-*`, `inset-shadow-*`, `text-shadow-*`, `ring-*`, and `inset-ring-*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShadowColor {
    Color(IssColor),
    Inherit,
    Current,
    Initial,
}

/// Tailwind v4 inset box-shadow scale (`inset-shadow-2xs`, `inset-shadow-xs`, `inset-shadow-sm`, `inset-shadow-none`, `inset-shadow-[...]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum InsetShadowPreset {
    None = 1,
    TwoXs = 2,
    Xs = 3,
    Sm = 4,
    Custom = 5,
}

impl InsetShadowPreset {
    /// Exact Tailwind CSS v4 inset shadow layers `(offset_x, offset_y, blur, spread, default_alpha)`.
    pub const fn layers(self) -> &'static [(f32, f32, f32, f32, f32)] {
        match self {
            Self::None | Self::Custom => &[],
            Self::TwoXs => &[(0.0, 1.0, 0.0, 0.0, 0.05)],
            Self::Xs => &[(0.0, 1.0, 1.0, 0.0, 0.05)],
            Self::Sm => &[(0.0, 2.0, 4.0, 0.0, 0.05)],
        }
    }
}

/// Tailwind v4.1 text-shadow scale (`text-shadow-2xs`..`text-shadow-lg`, `text-shadow-none`, `text-shadow-[...]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TextShadowPreset {
    None = 1,
    TwoXs = 2,
    Xs = 3,
    Sm = 4,
    Md = 5,
    Lg = 6,
    Custom = 7,
}

impl TextShadowPreset {
    /// Exact Tailwind CSS v4.1 text shadow layers `(offset_x, offset_y, blur, default_alpha)`.
    pub const fn layers(self) -> &'static [(f32, f32, f32, f32)] {
        match self {
            Self::None | Self::Custom => &[],
            Self::TwoXs => &[(0.0, 1.0, 0.0, 0.15)],
            Self::Xs => &[(0.0, 1.0, 1.0, 0.20)],
            Self::Sm => &[
                (0.0, 1.0, 0.0, 0.075),
                (0.0, 1.0, 1.0, 0.075),
                (0.0, 2.0, 2.0, 0.075),
            ],
            Self::Md => &[
                (0.0, 1.0, 1.0, 0.10),
                (0.0, 1.0, 2.0, 0.10),
                (0.0, 2.0, 4.0, 0.10),
            ],
            Self::Lg => &[
                (0.0, 1.0, 2.0, 0.10),
                (0.0, 3.0, 2.0, 0.10),
                (0.0, 4.0, 8.0, 0.10),
            ],
        }
    }
}


/// CSS `mask-clip` (#111).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MaskClip {
    Border = 1,
    Padding = 2,
    Content = 3,
    Fill = 4,
    Stroke = 5,
    View = 6,
    NoClip = 7,
}

impl MaskClip {
    #[inline]
    pub const fn to_css(self) -> &'static str {
        match self {
            Self::Border => "border-box",
            Self::Padding => "padding-box",
            Self::Content => "content-box",
            Self::Fill => "fill-box",
            Self::Stroke => "stroke-box",
            Self::View => "view-box",
            Self::NoClip => "no-clip",
        }
    }
}

/// CSS `mask-composite` (#112).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MaskComposite {
    Add = 1,
    Subtract = 2,
    Intersect = 3,
    Exclude = 4,
}

impl MaskComposite {
    #[inline]
    pub const fn to_css(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Subtract => "subtract",
            Self::Intersect => "intersect",
            Self::Exclude => "exclude",
        }
    }
}

/// CSS `mask-mode` (#114).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MaskMode {
    Alpha = 1,
    Luminance = 2,
    MatchSource = 3,
}

impl MaskMode {
    #[inline]
    pub const fn to_css(self) -> &'static str {
        match self {
            Self::Alpha => "alpha",
            Self::Luminance => "luminance",
            Self::MatchSource => "match-source",
        }
    }
}

/// CSS `mask-origin` (#115).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MaskOrigin {
    Border = 1,
    Padding = 2,
    Content = 3,
    Fill = 4,
    Stroke = 5,
    View = 6,
}

impl MaskOrigin {
    #[inline]
    pub const fn to_css(self) -> &'static str {
        match self {
            Self::Border => "border-box",
            Self::Padding => "padding-box",
            Self::Content => "content-box",
            Self::Fill => "fill-box",
            Self::Stroke => "stroke-box",
            Self::View => "view-box",
        }
    }
}

/// CSS `mask-repeat` (#117).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MaskRepeat {
    Repeat = 1,
    NoRepeat = 2,
    RepeatX = 3,
    RepeatY = 4,
    Space = 5,
    Round = 6,
}

impl MaskRepeat {
    #[inline]
    pub const fn to_css(self) -> &'static str {
        match self {
            Self::Repeat => "repeat",
            Self::NoRepeat => "no-repeat",
            Self::RepeatX => "repeat-x",
            Self::RepeatY => "repeat-y",
            Self::Space => "space",
            Self::Round => "round",
        }
    }
}

/// CSS `mask-type` (#119).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MaskType {
    Alpha = 1,
    Luminance = 2,
}

impl MaskType {
    #[inline]
    pub const fn to_css(self) -> &'static str {
        match self {
            Self::Alpha => "alpha",
            Self::Luminance => "luminance",
        }
    }
}

/// Compact 12-byte stop pair for one Tailwind v4.1 mask layer (`top`, `right`, `bottom`, `left`, `linear`, `radial`, `conic`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaskStops {
    pub from_color: IssColor,
    pub to_color: IssColor,
    /// Fixed-point 1/16 value (`i16::MIN` = unset; unit bit lives in `ColdEffects::mask_stop_units`).
    pub from_pos_q: i16,
    /// Fixed-point 1/16 value (`i16::MIN` = unset; unit bit lives in `ColdEffects::mask_stop_units`).
    pub to_pos_q: i16,
}

impl MaskStops {
    pub const UNSET_POS: i16 = i16::MIN;
    pub const EMPTY: Self = Self {
        from_color: IssColor::BLACK,
        to_color: IssColor::TRANSPARENT,
        from_pos_q: Self::UNSET_POS,
        to_pos_q: Self::UNSET_POS,
    };

    #[inline]
    pub fn encode_pos(v: f32) -> i16 {
        let q = (v * 16.0).round().clamp(f32::from(i16::MIN + 1), f32::from(i16::MAX)) as i16;
        if q == Self::UNSET_POS { i16::MIN + 1 } else { q }
    }

    #[inline]
    pub const fn decode_pos(q: i16) -> Option<f32> {
        if q == Self::UNSET_POS {
            None
        } else {
            Some((q as f32) / 16.0)
        }
    }
}

/// Out-of-line Section 8 Effects storage (`<= 128 bytes`, 0 bytes on simple widgets):
/// colored/custom/inset box-shadows, inset rings, text-shadows, blend modes, and full CSS masking.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColdEffects {
    /// Bitpacked enums and mask metadata (`[word0, word1]`):
    /// - `word0`: `0..3` inset_shadow, `3..6` text_shadow, `6..11` mix_blend_mode,
    ///   `11..16` bg_blend_mode, `16..19` mask_clip, `19..22` mask_composite,
    ///   `22..24` mask_mode, `24..27` mask_origin, `27..30` mask_repeat, `30..32` mask_type.
    /// - `word1`: `0..7` mask_size_meta, `7..9` mask_radial_shape, `9..12` mask_radial_extent,
    ///   `12..20` mask_extra_flags, `20..32` free.
    pub packed_meta: [u32; 2],
    pub outer_shadow_custom: CompactShadow,
    pub inset_shadow_custom: CompactShadow,
    pub text_shadow_custom: CompactShadow,
    /// Fixed-point `[from_pos_q, to_pos_q]` for `[Top, Right, Bottom, Left, Linear, Radial, Conic]`.
    pub mask_stop_pos: [[i16; 2]; 7],
    /// `inset-ring-*` width in 1/16 px (`0xFFFF` = unset).
    pub inset_ring_width_q: u16,
    /// Bitpacked color kinds & ring-inset flags:
    /// `0..3`: outer shadow color kind, `3..6`: inset shadow color kind, `6..8`: inset ring color kind,
    /// `8`: ring_inset, `9..11`: ring color keyword, `11..14`: text shadow color kind.
    pub shadow_flags: u16,
    /// Fixed-point alpha modifier `0..=10000` (`0xFFFF` = unset) for `shadow-*/<alpha>`.
    pub shadow_alpha_q: u16,
    /// Fixed-point alpha modifier `0..=10000` (`0xFFFF` = unset) for `inset-shadow-*/<alpha>`.
    pub inset_shadow_alpha_q: u16,
    /// Fixed-point alpha modifier `0..=10000` (`0xFFFF` = unset) for `text-shadow-*/<alpha>`.
    pub text_shadow_alpha_q: u16,
    /// Active mask layer flags: bits `0..7` = `T,R,B,L,Linear,Radial,Conic`, bit 7 = `mask-none`, bit 8 = `arbitrary`.
    pub mask_flags: u16,
    /// Unit bits for `mask_stop_pos` (`bit 2*i = from is_px`, `bit 2*i+1 = to is_px`).
    pub mask_stop_units: u16,
    /// Explicit color-set bits for mask stops (`bit 2*i = from_color set`, `bit 2*i+1 = to_color set`).
    pub mask_stop_color_set: u16,
    /// `mask-linear-<angle>` in 1/16 deg (`i16::MIN` = unset).
    pub mask_linear_angle_q: i16,
    /// `mask-conic-<angle>` in 1/16 deg (`i16::MIN` = unset).
    pub mask_conic_angle_q: i16,
    pub mask_pos_x_q: i16,
    pub mask_pos_y_q: i16,
    pub mask_size_x_q: i16,
    pub mask_size_y_q: i16,
    pub mask_radial_at_x_q: i16,
    pub mask_radial_at_y_q: i16,
    pub shadow_color_raw: IssColor,
    pub inset_shadow_color_raw: IssColor,
    pub inset_ring_color_raw: IssColor,
    pub text_shadow_color_raw: IssColor,
    pub mask_from_color: IssColor,
    pub mask_to_color: IssColor,
}

impl Default for ColdEffects {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl ColdEffects {
    pub const ALPHA_UNSET: u16 = 0xFFFF;
    pub const WIDTH_UNSET: u16 = 0xFFFF;
    pub const ANGLE_UNSET: i16 = i16::MIN;

    pub const MASK_TOP: u16 = 1 << 0;
    pub const MASK_RIGHT: u16 = 1 << 1;
    pub const MASK_BOTTOM: u16 = 1 << 2;
    pub const MASK_LEFT: u16 = 1 << 3;
    pub const MASK_LINEAR: u16 = 1 << 4;
    pub const MASK_RADIAL: u16 = 1 << 5;
    pub const MASK_CONIC: u16 = 1 << 6;
    pub const MASK_NONE: u16 = 1 << 7;
    pub const MASK_ARBITRARY: u16 = 1 << 8;
    pub const MASK_GRADIENT_BITS: u16 = 0x007F;

    pub const EXTRA_POS_X_SET: u8 = 1 << 0;
    pub const EXTRA_POS_X_PX: u8 = 1 << 1;
    pub const EXTRA_POS_Y_SET: u8 = 1 << 2;
    pub const EXTRA_POS_Y_PX: u8 = 1 << 3;
    pub const EXTRA_RAD_AT_X_SET: u8 = 1 << 4;
    pub const EXTRA_RAD_AT_X_PX: u8 = 1 << 5;
    pub const EXTRA_RAD_AT_Y_SET: u8 = 1 << 6;
    pub const EXTRA_RAD_AT_Y_PX: u8 = 1 << 7;

    pub const EMPTY_STOP_POS: [[i16; 2]; 7] = [[MaskStops::UNSET_POS; 2]; 7];

    pub const EMPTY: Self = Self {
        packed_meta: [0, 0],
        outer_shadow_custom: CompactShadow::ZERO,
        inset_shadow_custom: CompactShadow::ZERO,
        text_shadow_custom: CompactShadow::ZERO,
        mask_stop_pos: Self::EMPTY_STOP_POS,
        inset_ring_width_q: Self::WIDTH_UNSET,
        shadow_flags: 0,
        shadow_alpha_q: Self::ALPHA_UNSET,
        inset_shadow_alpha_q: Self::ALPHA_UNSET,
        text_shadow_alpha_q: Self::ALPHA_UNSET,
        mask_flags: 0,
        mask_stop_units: 0,
        mask_stop_color_set: 0,
        mask_linear_angle_q: Self::ANGLE_UNSET,
        mask_conic_angle_q: Self::ANGLE_UNSET,
        mask_pos_x_q: 0,
        mask_pos_y_q: 0,
        mask_size_x_q: 0,
        mask_size_y_q: 0,
        mask_radial_at_x_q: 0,
        mask_radial_at_y_q: 0,
        shadow_color_raw: IssColor::TRANSPARENT,
        inset_shadow_color_raw: IssColor::TRANSPARENT,
        inset_ring_color_raw: IssColor::TRANSPARENT,
        text_shadow_color_raw: IssColor::TRANSPARENT,
        mask_from_color: IssColor::BLACK,
        mask_to_color: IssColor::TRANSPARENT,
    };

    #[inline]
    pub fn encode_alpha(a: f32) -> u16 {
        (a.clamp(0.0, 1.0) * 10000.0).round() as u16
    }

    #[inline]
    pub const fn decode_alpha(q: u16) -> Option<f32> {
        if q == Self::ALPHA_UNSET { None } else { Some((q as f32) / 10000.0) }
    }

    #[inline]
    pub fn encode_width_q16(w: f32) -> u16 {
        let q = (w.max(0.0) * 16.0).round().clamp(0.0, f32::from(u16::MAX - 1)) as u16;
        if q == Self::WIDTH_UNSET { u16::MAX - 1 } else { q }
    }

    #[inline]
    pub const fn inset_ring_width(&self) -> Option<f32> {
        if self.inset_ring_width_q == Self::WIDTH_UNSET {
            None
        } else {
            Some((self.inset_ring_width_q as f32) / 16.0)
        }
    }

    #[inline]
    pub fn set_inset_ring_width(&mut self, w: Option<f32>) {
        self.inset_ring_width_q = match w {
            None => Self::WIDTH_UNSET,
            Some(v) => Self::encode_width_q16(v),
        };
    }

    #[inline]
    pub fn encode_q16(v: f32) -> i16 {
        let q = (v * 16.0).round().clamp(f32::from(i16::MIN + 1), f32::from(i16::MAX)) as i16;
        if q == Self::ANGLE_UNSET { i16::MIN + 1 } else { q }
    }

    #[inline]
    pub const fn decode_q16(q: i16) -> f32 {
        (q as f32) / 16.0
    }

    // --- Packed enum getters/setters (`packed_meta[0]` & `packed_meta[1]`) ---

    #[inline]
    pub const fn inset_shadow(&self) -> Option<InsetShadowPreset> {
        match self.packed_meta[0] & 0x7 {
            1 => Some(InsetShadowPreset::None),
            2 => Some(InsetShadowPreset::TwoXs),
            3 => Some(InsetShadowPreset::Xs),
            4 => Some(InsetShadowPreset::Sm),
            5 => Some(InsetShadowPreset::Custom),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_inset_shadow(&mut self, v: Option<InsetShadowPreset>) {
        let bits = match v { Some(p) => p as u32, None => 0 };
        self.packed_meta[0] = (self.packed_meta[0] & !0x7) | (bits & 0x7);
    }

    #[inline]
    pub const fn text_shadow(&self) -> Option<TextShadowPreset> {
        match (self.packed_meta[0] >> 3) & 0x7 {
            1 => Some(TextShadowPreset::None),
            2 => Some(TextShadowPreset::TwoXs),
            3 => Some(TextShadowPreset::Xs),
            4 => Some(TextShadowPreset::Sm),
            5 => Some(TextShadowPreset::Md),
            6 => Some(TextShadowPreset::Lg),
            7 => Some(TextShadowPreset::Custom),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_text_shadow(&mut self, v: Option<TextShadowPreset>) {
        let bits = match v { Some(p) => p as u32, None => 0 };
        self.packed_meta[0] = (self.packed_meta[0] & !(0x7 << 3)) | ((bits & 0x7) << 3);
    }

    #[inline]
    pub const fn mix_blend_mode(&self) -> Option<MixBlendMode> {
        match (self.packed_meta[0] >> 6) & 0x1F {
            1 => Some(MixBlendMode::Normal),
            2 => Some(MixBlendMode::Multiply),
            3 => Some(MixBlendMode::Screen),
            4 => Some(MixBlendMode::Overlay),
            5 => Some(MixBlendMode::Darken),
            6 => Some(MixBlendMode::Lighten),
            7 => Some(MixBlendMode::ColorDodge),
            8 => Some(MixBlendMode::ColorBurn),
            9 => Some(MixBlendMode::HardLight),
            10 => Some(MixBlendMode::SoftLight),
            11 => Some(MixBlendMode::Difference),
            12 => Some(MixBlendMode::Exclusion),
            13 => Some(MixBlendMode::Hue),
            14 => Some(MixBlendMode::Saturation),
            15 => Some(MixBlendMode::Color),
            16 => Some(MixBlendMode::Luminosity),
            17 => Some(MixBlendMode::PlusDarker),
            18 => Some(MixBlendMode::PlusLighter),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_mix_blend_mode(&mut self, v: Option<MixBlendMode>) {
        let bits = match v { Some(m) => m as u32, None => 0 };
        self.packed_meta[0] = (self.packed_meta[0] & !(0x1F << 6)) | ((bits & 0x1F) << 6);
    }

    #[inline]
    pub const fn bg_blend_mode(&self) -> Option<BgBlendMode> {
        match (self.packed_meta[0] >> 11) & 0x1F {
            1 => Some(BgBlendMode::Normal),
            2 => Some(BgBlendMode::Multiply),
            3 => Some(BgBlendMode::Screen),
            4 => Some(BgBlendMode::Overlay),
            5 => Some(BgBlendMode::Darken),
            6 => Some(BgBlendMode::Lighten),
            7 => Some(BgBlendMode::ColorDodge),
            8 => Some(BgBlendMode::ColorBurn),
            9 => Some(BgBlendMode::HardLight),
            10 => Some(BgBlendMode::SoftLight),
            11 => Some(BgBlendMode::Difference),
            12 => Some(BgBlendMode::Exclusion),
            13 => Some(BgBlendMode::Hue),
            14 => Some(BgBlendMode::Saturation),
            15 => Some(BgBlendMode::Color),
            16 => Some(BgBlendMode::Luminosity),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_bg_blend_mode(&mut self, v: Option<BgBlendMode>) {
        let bits = match v { Some(m) => m as u32, None => 0 };
        self.packed_meta[0] = (self.packed_meta[0] & !(0x1F << 11)) | ((bits & 0x1F) << 11);
    }

    #[inline]
    pub const fn mask_clip(&self) -> Option<MaskClip> {
        match (self.packed_meta[0] >> 16) & 0x7 {
            1 => Some(MaskClip::Border),
            2 => Some(MaskClip::Padding),
            3 => Some(MaskClip::Content),
            4 => Some(MaskClip::Fill),
            5 => Some(MaskClip::Stroke),
            6 => Some(MaskClip::View),
            7 => Some(MaskClip::NoClip),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_mask_clip(&mut self, v: Option<MaskClip>) {
        let bits = match v { Some(c) => c as u32, None => 0 };
        self.packed_meta[0] = (self.packed_meta[0] & !(0x7 << 16)) | ((bits & 0x7) << 16);
    }

    #[inline]
    pub const fn mask_composite(&self) -> Option<MaskComposite> {
        match (self.packed_meta[0] >> 19) & 0x7 {
            1 => Some(MaskComposite::Add),
            2 => Some(MaskComposite::Subtract),
            3 => Some(MaskComposite::Intersect),
            4 => Some(MaskComposite::Exclude),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_mask_composite(&mut self, v: Option<MaskComposite>) {
        let bits = match v { Some(c) => c as u32, None => 0 };
        self.packed_meta[0] = (self.packed_meta[0] & !(0x7 << 19)) | ((bits & 0x7) << 19);
    }

    #[inline]
    pub const fn mask_mode(&self) -> Option<MaskMode> {
        match (self.packed_meta[0] >> 22) & 0x3 {
            1 => Some(MaskMode::Alpha),
            2 => Some(MaskMode::Luminance),
            3 => Some(MaskMode::MatchSource),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_mask_mode(&mut self, v: Option<MaskMode>) {
        let bits = match v { Some(m) => m as u32, None => 0 };
        self.packed_meta[0] = (self.packed_meta[0] & !(0x3 << 22)) | ((bits & 0x3) << 22);
    }

    #[inline]
    pub const fn mask_origin(&self) -> Option<MaskOrigin> {
        match (self.packed_meta[0] >> 24) & 0x7 {
            1 => Some(MaskOrigin::Border),
            2 => Some(MaskOrigin::Padding),
            3 => Some(MaskOrigin::Content),
            4 => Some(MaskOrigin::Fill),
            5 => Some(MaskOrigin::Stroke),
            6 => Some(MaskOrigin::View),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_mask_origin(&mut self, v: Option<MaskOrigin>) {
        let bits = match v { Some(o) => o as u32, None => 0 };
        self.packed_meta[0] = (self.packed_meta[0] & !(0x7 << 24)) | ((bits & 0x7) << 24);
    }

    #[inline]
    pub const fn mask_repeat(&self) -> Option<MaskRepeat> {
        match (self.packed_meta[0] >> 27) & 0x7 {
            1 => Some(MaskRepeat::Repeat),
            2 => Some(MaskRepeat::NoRepeat),
            3 => Some(MaskRepeat::RepeatX),
            4 => Some(MaskRepeat::RepeatY),
            5 => Some(MaskRepeat::Space),
            6 => Some(MaskRepeat::Round),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_mask_repeat(&mut self, v: Option<MaskRepeat>) {
        let bits = match v { Some(r) => r as u32, None => 0 };
        self.packed_meta[0] = (self.packed_meta[0] & !(0x7 << 27)) | ((bits & 0x7) << 27);
    }

    #[inline]
    pub const fn mask_type(&self) -> Option<MaskType> {
        match (self.packed_meta[0] >> 30) & 0x3 {
            1 => Some(MaskType::Alpha),
            2 => Some(MaskType::Luminance),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_mask_type(&mut self, v: Option<MaskType>) {
        let bits = match v { Some(t) => t as u32, None => 0 };
        self.packed_meta[0] = (self.packed_meta[0] & !(0x3 << 30)) | ((bits & 0x3) << 30);
    }

    #[inline]
    pub const fn mask_size_meta(&self) -> u8 {
        (self.packed_meta[1] & 0x7F) as u8
    }

    #[inline]
    const fn set_mask_size_meta(&mut self, meta: u8) {
        self.packed_meta[1] = (self.packed_meta[1] & !0x7F) | ((meta as u32) & 0x7F);
    }

    #[inline]
    pub const fn mask_radial_shape(&self) -> Option<RadialShape> {
        match (self.packed_meta[1] >> 7) & 0x3 {
            1 => Some(RadialShape::Ellipse),
            2 => Some(RadialShape::Circle),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_mask_radial_shape(&mut self, v: Option<RadialShape>) {
        let bits = match v { Some(s) => s as u32, None => 0 };
        self.packed_meta[1] = (self.packed_meta[1] & !(0x3 << 7)) | ((bits & 0x3) << 7);
    }

    #[inline]
    pub const fn mask_radial_extent(&self) -> Option<RadialExtent> {
        match (self.packed_meta[1] >> 9) & 0x7 {
            1 => Some(RadialExtent::ClosestSide),
            2 => Some(RadialExtent::FarthestSide),
            3 => Some(RadialExtent::ClosestCorner),
            4 => Some(RadialExtent::FarthestCorner),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_mask_radial_extent(&mut self, v: Option<RadialExtent>) {
        let bits = match v { Some(ex) => ex as u32, None => 0 };
        self.packed_meta[1] = (self.packed_meta[1] & !(0x7 << 9)) | ((bits & 0x7) << 9);
    }

    #[inline]
    pub const fn mask_extra_flags(&self) -> u8 {
        ((self.packed_meta[1] >> 12) & 0xFF) as u8
    }

    #[inline]
    const fn set_mask_extra_flags(&mut self, f: u8) {
        self.packed_meta[1] = (self.packed_meta[1] & !(0xFF << 12)) | ((f as u32) << 12);
    }

    #[inline]
    pub const fn mask_stop_from_color(&self, layer: usize) -> IssColor {
        if (self.mask_stop_color_set & (1u16 << (layer * 2))) != 0 {
            self.mask_from_color
        } else {
            IssColor::BLACK
        }
    }

    #[inline]
    pub const fn mask_stop_to_color(&self, layer: usize) -> IssColor {
        if (self.mask_stop_color_set & (1u16 << (layer * 2 + 1))) != 0 {
            self.mask_to_color
        } else {
            IssColor::TRANSPARENT
        }
    }

    #[inline]
    const fn decode_shadow_color(kind: u16, raw: IssColor) -> Option<ShadowColor> {
        match kind {
            1 => Some(ShadowColor::Color(raw)),
            2 => Some(ShadowColor::Inherit),
            3 => Some(ShadowColor::Current),
            4 => Some(ShadowColor::Initial),
            _ => None,
        }
    }

    #[inline]
    const fn encode_shadow_color(c: Option<ShadowColor>) -> (u16, IssColor) {
        match c {
            None => (0, IssColor::TRANSPARENT),
            Some(ShadowColor::Color(col)) => (1, col),
            Some(ShadowColor::Inherit) => (2, IssColor::TRANSPARENT),
            Some(ShadowColor::Current) => (3, IssColor::TRANSPARENT),
            Some(ShadowColor::Initial) => (4, IssColor::TRANSPARENT),
        }
    }

    #[inline]
    pub const fn shadow_color(&self) -> Option<ShadowColor> {
        Self::decode_shadow_color(self.shadow_flags & 0x7, self.shadow_color_raw)
    }

    #[inline]
    pub const fn set_shadow_color(&mut self, c: Option<ShadowColor>) {
        let (k, raw) = Self::encode_shadow_color(c);
        self.shadow_flags = (self.shadow_flags & !0x7) | k;
        self.shadow_color_raw = raw;
    }

    #[inline]
    pub const fn inset_shadow_color(&self) -> Option<ShadowColor> {
        Self::decode_shadow_color((self.shadow_flags >> 3) & 0x7, self.inset_shadow_color_raw)
    }

    #[inline]
    pub const fn set_inset_shadow_color(&mut self, c: Option<ShadowColor>) {
        let (k, raw) = Self::encode_shadow_color(c);
        self.shadow_flags = (self.shadow_flags & !(0x7 << 3)) | (k << 3);
        self.inset_shadow_color_raw = raw;
    }

    #[inline]
    pub const fn inset_ring_color(&self) -> Option<ShadowColor> {
        match (self.shadow_flags >> 6) & 0x3 {
            1 => Some(ShadowColor::Color(self.inset_ring_color_raw)),
            2 => Some(ShadowColor::Inherit),
            3 => Some(ShadowColor::Current),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_inset_ring_color(&mut self, c: Option<ShadowColor>) {
        let (k, raw) = match c {
            None | Some(ShadowColor::Initial) => (0u16, IssColor::TRANSPARENT),
            Some(ShadowColor::Color(col)) => (1, col),
            Some(ShadowColor::Inherit) => (2, IssColor::TRANSPARENT),
            Some(ShadowColor::Current) => (3, IssColor::TRANSPARENT),
        };
        self.shadow_flags = (self.shadow_flags & !(0x3 << 6)) | (k << 6);
        self.inset_ring_color_raw = raw;
    }

    #[inline]
    pub const fn ring_inset(&self) -> bool {
        ((self.shadow_flags >> 8) & 1) != 0
    }

    #[inline]
    pub const fn set_ring_inset(&mut self, v: bool) {
        if v {
            self.shadow_flags |= 1 << 8;
        } else {
            self.shadow_flags &= !(1 << 8);
        }
    }

    #[inline]
    pub const fn ring_color_keyword(&self) -> Option<BorderColorKeyword> {
        match (self.shadow_flags >> 9) & 0x3 {
            1 => Some(BorderColorKeyword::Inherit),
            2 => Some(BorderColorKeyword::Current),
            _ => None,
        }
    }

    #[inline]
    pub const fn set_ring_color_keyword(&mut self, kw: Option<BorderColorKeyword>) {
        let k: u16 = match kw {
            None => 0,
            Some(BorderColorKeyword::Inherit) => 1,
            Some(BorderColorKeyword::Current) => 2,
        };
        self.shadow_flags = (self.shadow_flags & !(0x3 << 9)) | (k << 9);
    }

    #[inline]
    pub const fn text_shadow_color(&self) -> Option<ShadowColor> {
        Self::decode_shadow_color((self.shadow_flags >> 11) & 0x7, self.text_shadow_color_raw)
    }

    #[inline]
    pub const fn set_text_shadow_color(&mut self, c: Option<ShadowColor>) {
        let (k, raw) = Self::encode_shadow_color(c);
        self.shadow_flags = (self.shadow_flags & !(0x7 << 11)) | (k << 11);
        self.text_shadow_color_raw = raw;
    }

    #[inline]
    pub const fn shadow_alpha(&self) -> Option<f32> {
        Self::decode_alpha(self.shadow_alpha_q)
    }

    #[inline]
    pub const fn inset_shadow_alpha(&self) -> Option<f32> {
        Self::decode_alpha(self.inset_shadow_alpha_q)
    }

    #[inline]
    pub const fn text_shadow_alpha(&self) -> Option<f32> {
        Self::decode_alpha(self.text_shadow_alpha_q)
    }

    #[inline]
    pub const fn mask_position_x(&self) -> Option<BgCoord> {
        let ef = self.mask_extra_flags();
        if (ef & Self::EXTRA_POS_X_SET) == 0 {
            return None;
        }
        let v = Self::decode_q16(self.mask_pos_x_q);
        if (ef & Self::EXTRA_POS_X_PX) != 0 {
            Some(BgCoord::Px(v))
        } else {
            Some(BgCoord::Percent(v))
        }
    }

    #[inline]
    pub fn set_mask_position_x(&mut self, c: Option<BgCoord>) {
        let mut ef = self.mask_extra_flags();
        match c {
            None => {
                ef &= !(Self::EXTRA_POS_X_SET | Self::EXTRA_POS_X_PX);
                self.mask_pos_x_q = 0;
            }
            Some(BgCoord::Percent(p)) => {
                ef = (ef | Self::EXTRA_POS_X_SET) & !Self::EXTRA_POS_X_PX;
                self.mask_pos_x_q = Self::encode_q16(p);
            }
            Some(BgCoord::Px(px)) => {
                ef |= Self::EXTRA_POS_X_SET | Self::EXTRA_POS_X_PX;
                self.mask_pos_x_q = Self::encode_q16(px);
            }
        }
        self.set_mask_extra_flags(ef);
    }

    #[inline]
    pub const fn mask_position_y(&self) -> Option<BgCoord> {
        let ef = self.mask_extra_flags();
        if (ef & Self::EXTRA_POS_Y_SET) == 0 {
            return None;
        }
        let v = Self::decode_q16(self.mask_pos_y_q);
        if (ef & Self::EXTRA_POS_Y_PX) != 0 {
            Some(BgCoord::Px(v))
        } else {
            Some(BgCoord::Percent(v))
        }
    }

    #[inline]
    pub fn set_mask_position_y(&mut self, c: Option<BgCoord>) {
        let mut ef = self.mask_extra_flags();
        match c {
            None => {
                ef &= !(Self::EXTRA_POS_Y_SET | Self::EXTRA_POS_Y_PX);
                self.mask_pos_y_q = 0;
            }
            Some(BgCoord::Percent(p)) => {
                ef = (ef | Self::EXTRA_POS_Y_SET) & !Self::EXTRA_POS_Y_PX;
                self.mask_pos_y_q = Self::encode_q16(p);
            }
            Some(BgCoord::Px(px)) => {
                ef |= Self::EXTRA_POS_Y_SET | Self::EXTRA_POS_Y_PX;
                self.mask_pos_y_q = Self::encode_q16(px);
            }
        }
        self.set_mask_extra_flags(ef);
    }

    #[inline]
    pub const fn mask_radial_at_x(&self) -> Option<BgCoord> {
        let ef = self.mask_extra_flags();
        if (ef & Self::EXTRA_RAD_AT_X_SET) == 0 {
            return None;
        }
        let v = Self::decode_q16(self.mask_radial_at_x_q);
        if (ef & Self::EXTRA_RAD_AT_X_PX) != 0 {
            Some(BgCoord::Px(v))
        } else {
            Some(BgCoord::Percent(v))
        }
    }

    #[inline]
    pub fn set_mask_radial_at_x(&mut self, c: Option<BgCoord>) {
        let mut ef = self.mask_extra_flags();
        match c {
            None => {
                ef &= !(Self::EXTRA_RAD_AT_X_SET | Self::EXTRA_RAD_AT_X_PX);
                self.mask_radial_at_x_q = 0;
            }
            Some(BgCoord::Percent(p)) => {
                ef = (ef | Self::EXTRA_RAD_AT_X_SET) & !Self::EXTRA_RAD_AT_X_PX;
                self.mask_radial_at_x_q = Self::encode_q16(p);
            }
            Some(BgCoord::Px(px)) => {
                ef |= Self::EXTRA_RAD_AT_X_SET | Self::EXTRA_RAD_AT_X_PX;
                self.mask_radial_at_x_q = Self::encode_q16(px);
            }
        }
        self.set_mask_extra_flags(ef);
    }

    #[inline]
    pub const fn mask_radial_at_y(&self) -> Option<BgCoord> {
        let ef = self.mask_extra_flags();
        if (ef & Self::EXTRA_RAD_AT_Y_SET) == 0 {
            return None;
        }
        let v = Self::decode_q16(self.mask_radial_at_y_q);
        if (ef & Self::EXTRA_RAD_AT_Y_PX) != 0 {
            Some(BgCoord::Px(v))
        } else {
            Some(BgCoord::Percent(v))
        }
    }

    #[inline]
    pub fn set_mask_radial_at_y(&mut self, c: Option<BgCoord>) {
        let mut ef = self.mask_extra_flags();
        match c {
            None => {
                ef &= !(Self::EXTRA_RAD_AT_Y_SET | Self::EXTRA_RAD_AT_Y_PX);
                self.mask_radial_at_y_q = 0;
            }
            Some(BgCoord::Percent(p)) => {
                ef = (ef | Self::EXTRA_RAD_AT_Y_SET) & !Self::EXTRA_RAD_AT_Y_PX;
                self.mask_radial_at_y_q = Self::encode_q16(p);
            }
            Some(BgCoord::Px(px)) => {
                ef |= Self::EXTRA_RAD_AT_Y_SET | Self::EXTRA_RAD_AT_Y_PX;
                self.mask_radial_at_y_q = Self::encode_q16(px);
            }
        }
        self.set_mask_extra_flags(ef);
    }

    #[inline]
    pub const fn mask_size(&self) -> Option<BgSize> {
        let meta = self.mask_size_meta();
        match meta & 0x7 {
            1 => Some(BgSize::Auto),
            2 => Some(BgSize::Cover),
            3 => Some(BgSize::Contain),
            4 => {
                let w = match (meta >> 3) & 0x3 {
                    1 => BgSizeDim::Percent(Self::decode_q16(self.mask_size_x_q)),
                    2 => BgSizeDim::Px(Self::decode_q16(self.mask_size_x_q)),
                    _ => BgSizeDim::Auto,
                };
                let h = match (meta >> 5) & 0x3 {
                    1 => BgSizeDim::Percent(Self::decode_q16(self.mask_size_y_q)),
                    2 => BgSizeDim::Px(Self::decode_q16(self.mask_size_y_q)),
                    _ => BgSizeDim::Auto,
                };
                Some(BgSize::Custom(w, h))
            }
            _ => None,
        }
    }

    #[inline]
    pub fn set_mask_size(&mut self, v: Option<BgSize>) {
        match v {
            None => {
                self.set_mask_size_meta(0);
                self.mask_size_x_q = 0;
                self.mask_size_y_q = 0;
            }
            Some(BgSize::Auto) => {
                self.set_mask_size_meta(1);
                self.mask_size_x_q = 0;
                self.mask_size_y_q = 0;
            }
            Some(BgSize::Cover) => {
                self.set_mask_size_meta(2);
                self.mask_size_x_q = 0;
                self.mask_size_y_q = 0;
            }
            Some(BgSize::Contain) => {
                self.set_mask_size_meta(3);
                self.mask_size_x_q = 0;
                self.mask_size_y_q = 0;
            }
            Some(BgSize::Custom(w, h)) => {
                let (wc, wv) = match w {
                    BgSizeDim::Auto => (0u8, 0i16),
                    BgSizeDim::Percent(p) => (1, Self::encode_q16(p)),
                    BgSizeDim::Px(px) => (2, Self::encode_q16(px)),
                };
                let (hc, hv) = match h {
                    BgSizeDim::Auto => (0u8, 0i16),
                    BgSizeDim::Percent(p) => (1, Self::encode_q16(p)),
                    BgSizeDim::Px(px) => (2, Self::encode_q16(px)),
                };
                self.set_mask_size_meta(4 | ((wc & 0x3) << 3) | ((hc & 0x3) << 5));
                self.mask_size_x_q = wv;
                self.mask_size_y_q = hv;
            }
        }
    }

    #[inline]
    pub const fn mask_linear_angle(&self) -> Option<f32> {
        if self.mask_linear_angle_q == Self::ANGLE_UNSET {
            None
        } else {
            Some(Self::decode_q16(self.mask_linear_angle_q))
        }
    }

    #[inline]
    pub const fn mask_conic_angle(&self) -> Option<f32> {
        if self.mask_conic_angle_q == Self::ANGLE_UNSET {
            None
        } else {
            Some(Self::decode_q16(self.mask_conic_angle_q))
        }
    }

    #[inline]
    pub const fn mask_stop_from_pos(&self, layer: usize) -> Option<BgCoord> {
        let Some(v) = MaskStops::decode_pos(self.mask_stop_pos[layer][0]) else {
            return None;
        };
        if (self.mask_stop_units & (1u16 << (layer * 2))) != 0 {
            Some(BgCoord::Px(v))
        } else {
            Some(BgCoord::Percent(v))
        }
    }

    #[inline]
    pub const fn mask_stop_to_pos(&self, layer: usize) -> Option<BgCoord> {
        let Some(v) = MaskStops::decode_pos(self.mask_stop_pos[layer][1]) else {
            return None;
        };
        if (self.mask_stop_units & (1u16 << (layer * 2 + 1))) != 0 {
            Some(BgCoord::Px(v))
        } else {
            Some(BgCoord::Percent(v))
        }
    }

    #[inline]
    pub const fn has_active_mask(&self) -> bool {
        (self.mask_flags & Self::MASK_NONE) == 0
            && (self.mask_flags & (Self::MASK_GRADIENT_BITS | Self::MASK_ARBITRARY)) != 0
    }

    #[inline]
    pub const fn has_active_text_shadow(&self) -> bool {
        matches!(
            self.text_shadow(),
            Some(
                TextShadowPreset::TwoXs
                    | TextShadowPreset::Xs
                    | TextShadowPreset::Sm
                    | TextShadowPreset::Md
                    | TextShadowPreset::Lg
                    | TextShadowPreset::Custom
            )
        )
    }

    #[inline]
    pub const fn needs_container_effects(&self) -> bool {
        let has_shadow_color = (self.shadow_flags & 0x7) != 0 && (self.shadow_flags & 0x7) != 4;
        has_shadow_color
            || self.shadow_alpha_q != Self::ALPHA_UNSET
            || matches!(
                self.inset_shadow(),
                Some(
                    InsetShadowPreset::TwoXs
                        | InsetShadowPreset::Xs
                        | InsetShadowPreset::Sm
                        | InsetShadowPreset::Custom
                )
            )
            || (self.inset_ring_width_q != Self::WIDTH_UNSET && self.inset_ring_width_q > 0)
            || self.ring_inset()
            || (self.mix_blend_mode().is_some()
                && !matches!(self.mix_blend_mode(), Some(MixBlendMode::Normal)))
            || (self.bg_blend_mode().is_some()
                && !matches!(self.bg_blend_mode(), Some(BgBlendMode::Normal)))
            || self.has_active_mask()
    }

    pub const fn is_empty(&self) -> bool {
        self.packed_meta[0] == 0
            && self.packed_meta[1] == 0
            && self.shadow_flags == 0
            && self.shadow_alpha_q == Self::ALPHA_UNSET
            && self.inset_shadow_alpha_q == Self::ALPHA_UNSET
            && self.text_shadow_alpha_q == Self::ALPHA_UNSET
            && self.inset_ring_width_q == Self::WIDTH_UNSET
            && self.mask_flags == 0
            && self.mask_linear_angle_q == Self::ANGLE_UNSET
            && self.mask_conic_angle_q == Self::ANGLE_UNSET
            && self.outer_shadow_custom.dx_q == 0
            && self.outer_shadow_custom.dy_q == 0
            && self.outer_shadow_custom.blur_q == 0
            && self.outer_shadow_custom.spread_q == 0
            && self.outer_shadow_custom.color.a == 0
            && self.inset_shadow_custom.dx_q == 0
            && self.inset_shadow_custom.dy_q == 0
            && self.inset_shadow_custom.blur_q == 0
            && self.inset_shadow_custom.spread_q == 0
            && self.inset_shadow_custom.color.a == 0
            && self.text_shadow_custom.dx_q == 0
            && self.text_shadow_custom.dy_q == 0
            && self.text_shadow_custom.blur_q == 0
            && self.text_shadow_custom.color.a == 0
    }

    pub(crate) fn overlay_from(&mut self, src: &Self) {
        if *self == Self::EMPTY {
            *self = *src;
            return;
        }
        if let Some(v) = src.inset_shadow() {
            self.set_inset_shadow(Some(v));
            if v == InsetShadowPreset::Custom {
                self.inset_shadow_custom = src.inset_shadow_custom;
            }
        }
        if let Some(v) = src.text_shadow() {
            self.set_text_shadow(Some(v));
            if v == TextShadowPreset::Custom {
                self.text_shadow_custom = src.text_shadow_custom;
            }
        }
        if src.outer_shadow_custom != CompactShadow::ZERO {
            self.outer_shadow_custom = src.outer_shadow_custom;
        }
        if let Some(v) = src.mix_blend_mode() {
            self.set_mix_blend_mode(Some(v));
        }
        if let Some(v) = src.bg_blend_mode() {
            self.set_bg_blend_mode(Some(v));
        }
        if let Some(v) = src.mask_clip() {
            self.set_mask_clip(Some(v));
        }
        if let Some(v) = src.mask_composite() {
            self.set_mask_composite(Some(v));
        }
        if let Some(v) = src.mask_mode() {
            self.set_mask_mode(Some(v));
        }
        if let Some(v) = src.mask_origin() {
            self.set_mask_origin(Some(v));
        }
        if let Some(v) = src.mask_repeat() {
            self.set_mask_repeat(Some(v));
        }
        if let Some(v) = src.mask_type() {
            self.set_mask_type(Some(v));
        }
        if src.inset_ring_width_q != Self::WIDTH_UNSET {
            self.inset_ring_width_q = src.inset_ring_width_q;
        }
        if let Some(v) = src.shadow_color() {
            self.set_shadow_color(Some(v));
        }
        if let Some(v) = src.inset_shadow_color() {
            self.set_inset_shadow_color(Some(v));
        }
        if let Some(v) = src.inset_ring_color() {
            self.set_inset_ring_color(Some(v));
        }
        if src.ring_inset() {
            self.set_ring_inset(true);
        }
        if let Some(v) = src.ring_color_keyword() {
            self.set_ring_color_keyword(Some(v));
        }
        if let Some(v) = src.text_shadow_color() {
            self.set_text_shadow_color(Some(v));
        }
        if src.shadow_alpha_q != Self::ALPHA_UNSET {
            self.shadow_alpha_q = src.shadow_alpha_q;
        }
        if src.inset_shadow_alpha_q != Self::ALPHA_UNSET {
            self.inset_shadow_alpha_q = src.inset_shadow_alpha_q;
        }
        if src.text_shadow_alpha_q != Self::ALPHA_UNSET {
            self.text_shadow_alpha_q = src.text_shadow_alpha_q;
        }
        // Mask image/gradient fields
        if (src.mask_flags & Self::MASK_NONE) != 0 {
            self.mask_flags = Self::MASK_NONE;
            self.mask_stop_pos = Self::EMPTY_STOP_POS;
            self.mask_stop_units = 0;
            self.mask_stop_color_set = 0;
            self.mask_linear_angle_q = Self::ANGLE_UNSET;
            self.mask_conic_angle_q = Self::ANGLE_UNSET;
            self.set_mask_radial_shape(None);
            self.set_mask_radial_extent(None);
            self.set_mask_radial_at_x(None);
            self.set_mask_radial_at_y(None);
        } else if (src.mask_flags & Self::MASK_ARBITRARY) != 0 {
            self.mask_flags = Self::MASK_ARBITRARY;
        } else if (src.mask_flags & Self::MASK_GRADIENT_BITS) != 0 {
            self.mask_flags =
                (self.mask_flags & !(Self::MASK_NONE | Self::MASK_ARBITRARY))
                    | (src.mask_flags & Self::MASK_GRADIENT_BITS);
            for i in 0..7 {
                let bit = 1u16 << i;
                if (src.mask_flags & bit) != 0 {
                    if src.mask_stop_pos[i][0] != MaskStops::UNSET_POS {
                        self.mask_stop_pos[i][0] = src.mask_stop_pos[i][0];
                        let ubit = 1u16 << (i * 2);
                        self.mask_stop_units =
                            (self.mask_stop_units & !ubit) | (src.mask_stop_units & ubit);
                    }
                    if src.mask_stop_pos[i][1] != MaskStops::UNSET_POS {
                        self.mask_stop_pos[i][1] = src.mask_stop_pos[i][1];
                        let ubit = 1u16 << (i * 2 + 1);
                        self.mask_stop_units =
                            (self.mask_stop_units & !ubit) | (src.mask_stop_units & ubit);
                    }
                    let cf = 1u16 << (i * 2);
                    if (src.mask_stop_color_set & cf) != 0 {
                        self.mask_stop_color_set |= cf;
                        self.mask_from_color = src.mask_from_color;
                    }
                    let ct = 1u16 << (i * 2 + 1);
                    if (src.mask_stop_color_set & ct) != 0 {
                        self.mask_stop_color_set |= ct;
                        self.mask_to_color = src.mask_to_color;
                    }
                }
            }
        }
        if src.mask_linear_angle_q != Self::ANGLE_UNSET {
            self.mask_linear_angle_q = src.mask_linear_angle_q;
        }
        if src.mask_conic_angle_q != Self::ANGLE_UNSET {
            self.mask_conic_angle_q = src.mask_conic_angle_q;
        }
        if (src.mask_size_meta() & 0x7) != 0 {
            self.set_mask_size_meta(src.mask_size_meta());
            self.mask_size_x_q = src.mask_size_x_q;
            self.mask_size_y_q = src.mask_size_y_q;
        }
        if let Some(v) = src.mask_radial_shape() {
            self.set_mask_radial_shape(Some(v));
        }
        if let Some(v) = src.mask_radial_extent() {
            self.set_mask_radial_extent(Some(v));
        }
        if let Some(v) = src.mask_position_x() {
            self.set_mask_position_x(Some(v));
        }
        if let Some(v) = src.mask_position_y() {
            self.set_mask_position_y(Some(v));
        }
        if let Some(v) = src.mask_radial_at_x() {
            self.set_mask_radial_at_x(Some(v));
        }
        if let Some(v) = src.mask_radial_at_y() {
            self.set_mask_radial_at_y(Some(v));
        }
    }
}
