//! CSS filter and backdrop-filter types and the out-of-line [`ColdFilters`] slab.

use crate::color::IssColor;
use super::{ColdEffects, CompactShadow, ShadowColor};

/// Tailwind CSS v4 drop-shadow scale (`drop-shadow-xs`..`drop-shadow-2xl`, `drop-shadow-none`, `drop-shadow-[...]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum DropShadowPreset {
    None = 1,
    Xs = 2,
    Sm = 3,
    Md = 4,
    Lg = 5,
    Xl = 6,
    TwoXl = 7,
    Custom = 8,
}

impl DropShadowPreset {
    /// Exact Tailwind CSS v4 `--drop-shadow-*` tuple `(offset_x, offset_y, blur_radius, default_alpha)`.
    pub const fn layer(self) -> Option<(f32, f32, f32, f32)> {
        match self {
            Self::None | Self::Custom => None,
            Self::Xs => Some((0.0, 1.0, 1.0, 0.05)),
            Self::Sm => Some((0.0, 1.0, 2.0, 0.15)),
            Self::Md => Some((0.0, 3.0, 3.0, 0.12)),
            Self::Lg => Some((0.0, 4.0, 4.0, 0.15)),
            Self::Xl => Some((0.0, 9.0, 7.0, 0.10)),
            Self::TwoXl => Some((0.0, 25.0, 25.0, 0.15)),
        }
    }
}


/// `backdrop-grayscale`, `backdrop-hue-rotate`, `backdrop-invert`, `backdrop-opacity`,
/// `backdrop-saturate`, `backdrop-sepia`, `backdrop-filter-none`, `backdrop-filter-[...]`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColdFilters {
    /// Element filter bitflags + packed `DropShadowPreset` (bits 11..15) + `ShadowColor` kind (bits 15..18).
    pub filter_flags: u32,
    /// Backdrop filter bitflags.
    pub backdrop_flags: u32,
    /// Custom arbitrary `drop-shadow-[...]` layer (`12 B`).
    pub drop_shadow_custom: CompactShadow,
    /// Explicit color for colored `drop-shadow-<color>` (`4 B`).
    pub drop_shadow_color_raw: IssColor,
    /// Fixed-point alpha modifier `0..=10000` (`0xFFFF` = unset) for `drop-shadow-*/<alpha>`.
    pub drop_shadow_alpha_q: u16,
    /// Element `blur` radius in 1/16 px.
    pub blur_q: u16,
    /// Element `brightness` factor in 1/1000 (`1000` = 100%).
    pub brightness_q: u16,
    /// Element `contrast` factor in 1/1000 (`1000` = 100%).
    pub contrast_q: u16,
    /// Element `grayscale` factor in 1/1000 (`1000` = 100%).
    pub grayscale_q: u16,
    /// Element `hue-rotate` angle in 1/16 deg (signed).
    pub hue_rotate_q: i16,
    /// Element `invert` factor in 1/1000 (`1000` = 100%).
    pub invert_q: u16,
    /// Element `saturate` factor in 1/1000 (`1000` = 100%).
    pub saturate_q: u16,
    /// Element `sepia` factor in 1/1000 (`1000` = 100%).
    pub sepia_q: u16,
    /// Backdrop `backdrop-blur` radius in 1/16 px.
    pub backdrop_blur_q: u16,
    /// Backdrop `backdrop-brightness` factor in 1/1000.
    pub backdrop_brightness_q: u16,
    /// Backdrop `backdrop-contrast` factor in 1/1000.
    pub backdrop_contrast_q: u16,
    /// Backdrop `backdrop-grayscale` factor in 1/1000.
    pub backdrop_grayscale_q: u16,
    /// Backdrop `backdrop-hue-rotate` angle in 1/16 deg (signed).
    pub backdrop_hue_rotate_q: i16,
    /// Backdrop `backdrop-invert` factor in 1/1000.
    pub backdrop_invert_q: u16,
    /// Backdrop `backdrop-opacity` factor in 1/1000 (`1000` = 100%).
    pub backdrop_opacity_q: u16,
    /// Backdrop `backdrop-saturate` factor in 1/1000.
    pub backdrop_saturate_q: u16,
    /// Backdrop `backdrop-sepia` factor in 1/1000.
    pub backdrop_sepia_q: u16,
}

impl Default for ColdFilters {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl ColdFilters {
    pub const ALPHA_UNSET: u16 = 0xFFFF;

    // Element filter flag bits
    pub const FILTER_NONE: u32 = 1 << 0;
    pub const HAS_BLUR: u32 = 1 << 1;
    pub const HAS_BRIGHTNESS: u32 = 1 << 2;
    pub const HAS_CONTRAST: u32 = 1 << 3;
    pub const HAS_GRAYSCALE: u32 = 1 << 4;
    pub const HAS_HUE_ROTATE: u32 = 1 << 5;
    pub const HAS_INVERT: u32 = 1 << 6;
    pub const HAS_SATURATE: u32 = 1 << 7;
    pub const HAS_SEPIA: u32 = 1 << 8;
    pub const HAS_ARBITRARY_FILTER: u32 = 1 << 9;
    pub const FILTER_BLUR_NONE: u32 = 1 << 10;
    const DS_PRESET_SHIFT: u32 = 11;
    const DS_PRESET_MASK: u32 = 0xF << Self::DS_PRESET_SHIFT;
    const DS_COLOR_SHIFT: u32 = 15;
    const DS_COLOR_MASK: u32 = 0x7 << Self::DS_COLOR_SHIFT;

    // Backdrop filter flag bits
    pub const BACKDROP_NONE: u32 = 1 << 0;
    pub const HAS_BACKDROP_BLUR: u32 = 1 << 1;
    pub const HAS_BACKDROP_BRIGHTNESS: u32 = 1 << 2;
    pub const HAS_BACKDROP_CONTRAST: u32 = 1 << 3;
    pub const HAS_BACKDROP_GRAYSCALE: u32 = 1 << 4;
    pub const HAS_BACKDROP_HUE_ROTATE: u32 = 1 << 5;
    pub const HAS_BACKDROP_INVERT: u32 = 1 << 6;
    pub const HAS_BACKDROP_OPACITY: u32 = 1 << 7;
    pub const HAS_BACKDROP_SATURATE: u32 = 1 << 8;
    pub const HAS_BACKDROP_SEPIA: u32 = 1 << 9;
    pub const HAS_ARBITRARY_BACKDROP: u32 = 1 << 10;
    pub const BACKDROP_BLUR_NONE: u32 = 1 << 11;

    pub const EMPTY: Self = Self {
        filter_flags: 0,
        backdrop_flags: 0,
        drop_shadow_custom: CompactShadow::ZERO,
        drop_shadow_color_raw: IssColor::TRANSPARENT,
        drop_shadow_alpha_q: Self::ALPHA_UNSET,
        blur_q: 0,
        brightness_q: 1000,
        contrast_q: 1000,
        grayscale_q: 0,
        hue_rotate_q: 0,
        invert_q: 0,
        saturate_q: 1000,
        sepia_q: 0,
        backdrop_blur_q: 0,
        backdrop_brightness_q: 1000,
        backdrop_contrast_q: 1000,
        backdrop_grayscale_q: 0,
        backdrop_hue_rotate_q: 0,
        backdrop_invert_q: 0,
        backdrop_opacity_q: 1000,
        backdrop_saturate_q: 1000,
        backdrop_sepia_q: 0,
    };

    #[inline]
    pub fn encode_blur_q16(px: f32) -> u16 {
        (px.max(0.0) * 16.0).round().clamp(0.0, f32::from(u16::MAX)) as u16
    }

    #[inline]
    pub const fn decode_blur_q16(q: u16) -> f32 {
        (q as f32) / 16.0
    }

    #[inline]
    pub fn encode_factor_q1000(factor: f32) -> u16 {
        (factor.max(0.0) * 1000.0)
            .round()
            .clamp(0.0, f32::from(u16::MAX)) as u16
    }

    #[inline]
    pub const fn decode_factor_q1000(q: u16) -> f32 {
        (q as f32) / 1000.0
    }

    #[inline]
    pub fn encode_deg_q16(deg: f32) -> i16 {
        (deg * 16.0)
            .round()
            .clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16
    }

    #[inline]
    pub const fn decode_deg_q16(q: i16) -> f32 {
        (q as f32) / 16.0
    }

    #[inline]
    pub const fn filter_none(&self) -> bool {
        (self.filter_flags & Self::FILTER_NONE) != 0
    }

    #[inline]
    pub fn set_filter_none(&mut self) {
        self.filter_flags = Self::FILTER_NONE;
        self.drop_shadow_custom = CompactShadow::ZERO;
        self.drop_shadow_color_raw = IssColor::TRANSPARENT;
        self.drop_shadow_alpha_q = Self::ALPHA_UNSET;
        self.blur_q = 0;
        self.brightness_q = 1000;
        self.contrast_q = 1000;
        self.grayscale_q = 0;
        self.hue_rotate_q = 0;
        self.invert_q = 0;
        self.saturate_q = 1000;
        self.sepia_q = 0;
    }

    #[inline]
    pub const fn backdrop_filter_none(&self) -> bool {
        (self.backdrop_flags & Self::BACKDROP_NONE) != 0
    }

    #[inline]
    pub fn set_backdrop_filter_none(&mut self) {
        self.backdrop_flags = Self::BACKDROP_NONE;
        self.backdrop_blur_q = 0;
        self.backdrop_brightness_q = 1000;
        self.backdrop_contrast_q = 1000;
        self.backdrop_grayscale_q = 0;
        self.backdrop_hue_rotate_q = 0;
        self.backdrop_invert_q = 0;
        self.backdrop_opacity_q = 1000;
        self.backdrop_saturate_q = 1000;
        self.backdrop_sepia_q = 0;
    }

    // --- Element Filter Getters & Setters ---

    #[inline]
    pub const fn blur(&self) -> Option<f32> {
        if (self.filter_flags & Self::HAS_BLUR) != 0 {
            Some(Self::decode_blur_q16(self.blur_q))
        } else {
            None
        }
    }

    #[inline]
    pub const fn blur_none(&self) -> bool {
        (self.filter_flags & Self::FILTER_BLUR_NONE) != 0
    }

    #[inline]
    pub fn set_blur(&mut self, px: f32) {
        self.filter_flags = (self.filter_flags
            & !(Self::FILTER_NONE | Self::HAS_ARBITRARY_FILTER | Self::FILTER_BLUR_NONE))
            | Self::HAS_BLUR;
        self.blur_q = Self::encode_blur_q16(px);
    }

    #[inline]
    pub fn set_blur_none(&mut self) {
        self.filter_flags = (self.filter_flags
            & !(Self::FILTER_NONE | Self::HAS_ARBITRARY_FILTER | Self::HAS_BLUR))
            | Self::FILTER_BLUR_NONE;
        self.blur_q = 0;
    }

    #[inline]
    pub const fn brightness(&self) -> Option<f32> {
        if (self.filter_flags & Self::HAS_BRIGHTNESS) != 0 {
            Some(Self::decode_factor_q1000(self.brightness_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_brightness(&mut self, factor: f32) {
        self.filter_flags =
            (self.filter_flags & !(Self::FILTER_NONE | Self::HAS_ARBITRARY_FILTER))
                | Self::HAS_BRIGHTNESS;
        self.brightness_q = Self::encode_factor_q1000(factor);
    }

    #[inline]
    pub const fn contrast(&self) -> Option<f32> {
        if (self.filter_flags & Self::HAS_CONTRAST) != 0 {
            Some(Self::decode_factor_q1000(self.contrast_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_contrast(&mut self, factor: f32) {
        self.filter_flags =
            (self.filter_flags & !(Self::FILTER_NONE | Self::HAS_ARBITRARY_FILTER))
                | Self::HAS_CONTRAST;
        self.contrast_q = Self::encode_factor_q1000(factor);
    }

    #[inline]
    pub const fn grayscale(&self) -> Option<f32> {
        if (self.filter_flags & Self::HAS_GRAYSCALE) != 0 {
            Some(Self::decode_factor_q1000(self.grayscale_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_grayscale(&mut self, factor: f32) {
        self.filter_flags =
            (self.filter_flags & !(Self::FILTER_NONE | Self::HAS_ARBITRARY_FILTER))
                | Self::HAS_GRAYSCALE;
        self.grayscale_q = Self::encode_factor_q1000(factor.clamp(0.0, 1.0));
    }

    #[inline]
    pub const fn hue_rotate(&self) -> Option<f32> {
        if (self.filter_flags & Self::HAS_HUE_ROTATE) != 0 {
            Some(Self::decode_deg_q16(self.hue_rotate_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_hue_rotate(&mut self, deg: f32) {
        self.filter_flags =
            (self.filter_flags & !(Self::FILTER_NONE | Self::HAS_ARBITRARY_FILTER))
                | Self::HAS_HUE_ROTATE;
        self.hue_rotate_q = Self::encode_deg_q16(deg);
    }

    #[inline]
    pub const fn invert(&self) -> Option<f32> {
        if (self.filter_flags & Self::HAS_INVERT) != 0 {
            Some(Self::decode_factor_q1000(self.invert_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_invert(&mut self, factor: f32) {
        self.filter_flags =
            (self.filter_flags & !(Self::FILTER_NONE | Self::HAS_ARBITRARY_FILTER))
                | Self::HAS_INVERT;
        self.invert_q = Self::encode_factor_q1000(factor.clamp(0.0, 1.0));
    }

    #[inline]
    pub const fn saturate(&self) -> Option<f32> {
        if (self.filter_flags & Self::HAS_SATURATE) != 0 {
            Some(Self::decode_factor_q1000(self.saturate_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_saturate(&mut self, factor: f32) {
        self.filter_flags =
            (self.filter_flags & !(Self::FILTER_NONE | Self::HAS_ARBITRARY_FILTER))
                | Self::HAS_SATURATE;
        self.saturate_q = Self::encode_factor_q1000(factor);
    }

    #[inline]
    pub const fn sepia(&self) -> Option<f32> {
        if (self.filter_flags & Self::HAS_SEPIA) != 0 {
            Some(Self::decode_factor_q1000(self.sepia_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_sepia(&mut self, factor: f32) {
        self.filter_flags =
            (self.filter_flags & !(Self::FILTER_NONE | Self::HAS_ARBITRARY_FILTER))
                | Self::HAS_SEPIA;
        self.sepia_q = Self::encode_factor_q1000(factor.clamp(0.0, 1.0));
    }

    #[inline]
    pub const fn drop_shadow(&self) -> Option<DropShadowPreset> {
        match (self.filter_flags >> Self::DS_PRESET_SHIFT) & 0xF {
            1 => Some(DropShadowPreset::None),
            2 => Some(DropShadowPreset::Xs),
            3 => Some(DropShadowPreset::Sm),
            4 => Some(DropShadowPreset::Md),
            5 => Some(DropShadowPreset::Lg),
            6 => Some(DropShadowPreset::Xl),
            7 => Some(DropShadowPreset::TwoXl),
            8 => Some(DropShadowPreset::Custom),
            _ => None,
        }
    }

    #[inline]
    pub fn set_drop_shadow(&mut self, preset: Option<DropShadowPreset>) {
        let code = match preset {
            Some(p) => p as u32,
            None => 0,
        };
        self.filter_flags = (self.filter_flags
            & !(Self::FILTER_NONE | Self::HAS_ARBITRARY_FILTER | Self::DS_PRESET_MASK))
            | ((code & 0xF) << Self::DS_PRESET_SHIFT);
        // Changing or clearing drop-shadow preset resets any prior `/<alpha>` modifier
        // (matching Tailwind CSS v4 `--tw-drop-shadow-alpha: 100%`).
        self.drop_shadow_alpha_q = Self::ALPHA_UNSET;
    }

    #[inline]
    pub const fn drop_shadow_color(&self) -> Option<ShadowColor> {
        match (self.filter_flags >> Self::DS_COLOR_SHIFT) & 0x7 {
            1 => Some(ShadowColor::Color(self.drop_shadow_color_raw)),
            2 => Some(ShadowColor::Inherit),
            3 => Some(ShadowColor::Current),
            4 => Some(ShadowColor::Initial),
            _ => None,
        }
    }

    #[inline]
    pub fn set_drop_shadow_color(&mut self, color: Option<ShadowColor>) {
        let code = match color {
            None => 0,
            Some(ShadowColor::Color(c)) => {
                self.drop_shadow_color_raw = c;
                1
            }
            Some(ShadowColor::Inherit) => 2,
            Some(ShadowColor::Current) => 3,
            Some(ShadowColor::Initial) => 4,
        };
        self.filter_flags =
            (self.filter_flags & !Self::DS_COLOR_MASK) | ((code & 0x7) << Self::DS_COLOR_SHIFT);
    }

    #[inline]
    pub const fn drop_shadow_alpha(&self) -> Option<f32> {
        ColdEffects::decode_alpha(self.drop_shadow_alpha_q)
    }

    #[inline]
    pub fn set_drop_shadow_alpha(&mut self, a: f32) {
        self.drop_shadow_alpha_q = ColdEffects::encode_alpha(a);
    }

    // --- Backdrop Filter Getters & Setters ---

    #[inline]
    pub const fn backdrop_blur(&self) -> Option<f32> {
        if (self.backdrop_flags & Self::HAS_BACKDROP_BLUR) != 0 {
            Some(Self::decode_blur_q16(self.backdrop_blur_q))
        } else {
            None
        }
    }

    #[inline]
    pub const fn backdrop_blur_none(&self) -> bool {
        (self.backdrop_flags & Self::BACKDROP_BLUR_NONE) != 0
    }

    #[inline]
    pub fn set_backdrop_blur(&mut self, px: f32) {
        self.backdrop_flags = (self.backdrop_flags
            & !(Self::BACKDROP_NONE | Self::HAS_ARBITRARY_BACKDROP | Self::BACKDROP_BLUR_NONE))
            | Self::HAS_BACKDROP_BLUR;
        self.backdrop_blur_q = Self::encode_blur_q16(px);
    }

    #[inline]
    pub fn set_backdrop_blur_none(&mut self) {
        self.backdrop_flags = (self.backdrop_flags
            & !(Self::BACKDROP_NONE | Self::HAS_ARBITRARY_BACKDROP | Self::HAS_BACKDROP_BLUR))
            | Self::BACKDROP_BLUR_NONE;
        self.backdrop_blur_q = 0;
    }

    #[inline]
    pub const fn backdrop_brightness(&self) -> Option<f32> {
        if (self.backdrop_flags & Self::HAS_BACKDROP_BRIGHTNESS) != 0 {
            Some(Self::decode_factor_q1000(self.backdrop_brightness_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_backdrop_brightness(&mut self, factor: f32) {
        self.backdrop_flags =
            (self.backdrop_flags & !(Self::BACKDROP_NONE | Self::HAS_ARBITRARY_BACKDROP))
                | Self::HAS_BACKDROP_BRIGHTNESS;
        self.backdrop_brightness_q = Self::encode_factor_q1000(factor);
    }

    #[inline]
    pub const fn backdrop_contrast(&self) -> Option<f32> {
        if (self.backdrop_flags & Self::HAS_BACKDROP_CONTRAST) != 0 {
            Some(Self::decode_factor_q1000(self.backdrop_contrast_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_backdrop_contrast(&mut self, factor: f32) {
        self.backdrop_flags =
            (self.backdrop_flags & !(Self::BACKDROP_NONE | Self::HAS_ARBITRARY_BACKDROP))
                | Self::HAS_BACKDROP_CONTRAST;
        self.backdrop_contrast_q = Self::encode_factor_q1000(factor);
    }

    #[inline]
    pub const fn backdrop_grayscale(&self) -> Option<f32> {
        if (self.backdrop_flags & Self::HAS_BACKDROP_GRAYSCALE) != 0 {
            Some(Self::decode_factor_q1000(self.backdrop_grayscale_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_backdrop_grayscale(&mut self, factor: f32) {
        self.backdrop_flags =
            (self.backdrop_flags & !(Self::BACKDROP_NONE | Self::HAS_ARBITRARY_BACKDROP))
                | Self::HAS_BACKDROP_GRAYSCALE;
        self.backdrop_grayscale_q = Self::encode_factor_q1000(factor.clamp(0.0, 1.0));
    }

    #[inline]
    pub const fn backdrop_hue_rotate(&self) -> Option<f32> {
        if (self.backdrop_flags & Self::HAS_BACKDROP_HUE_ROTATE) != 0 {
            Some(Self::decode_deg_q16(self.backdrop_hue_rotate_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_backdrop_hue_rotate(&mut self, deg: f32) {
        self.backdrop_flags =
            (self.backdrop_flags & !(Self::BACKDROP_NONE | Self::HAS_ARBITRARY_BACKDROP))
                | Self::HAS_BACKDROP_HUE_ROTATE;
        self.backdrop_hue_rotate_q = Self::encode_deg_q16(deg);
    }

    #[inline]
    pub const fn backdrop_invert(&self) -> Option<f32> {
        if (self.backdrop_flags & Self::HAS_BACKDROP_INVERT) != 0 {
            Some(Self::decode_factor_q1000(self.backdrop_invert_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_backdrop_invert(&mut self, factor: f32) {
        self.backdrop_flags =
            (self.backdrop_flags & !(Self::BACKDROP_NONE | Self::HAS_ARBITRARY_BACKDROP))
                | Self::HAS_BACKDROP_INVERT;
        self.backdrop_invert_q = Self::encode_factor_q1000(factor.clamp(0.0, 1.0));
    }

    #[inline]
    pub const fn backdrop_opacity(&self) -> Option<f32> {
        if (self.backdrop_flags & Self::HAS_BACKDROP_OPACITY) != 0 {
            Some(Self::decode_factor_q1000(self.backdrop_opacity_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_backdrop_opacity(&mut self, factor: f32) {
        self.backdrop_flags =
            (self.backdrop_flags & !(Self::BACKDROP_NONE | Self::HAS_ARBITRARY_BACKDROP))
                | Self::HAS_BACKDROP_OPACITY;
        self.backdrop_opacity_q = Self::encode_factor_q1000(factor.clamp(0.0, 1.0));
    }

    #[inline]
    pub const fn backdrop_saturate(&self) -> Option<f32> {
        if (self.backdrop_flags & Self::HAS_BACKDROP_SATURATE) != 0 {
            Some(Self::decode_factor_q1000(self.backdrop_saturate_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_backdrop_saturate(&mut self, factor: f32) {
        self.backdrop_flags =
            (self.backdrop_flags & !(Self::BACKDROP_NONE | Self::HAS_ARBITRARY_BACKDROP))
                | Self::HAS_BACKDROP_SATURATE;
        self.backdrop_saturate_q = Self::encode_factor_q1000(factor);
    }

    #[inline]
    pub const fn backdrop_sepia(&self) -> Option<f32> {
        if (self.backdrop_flags & Self::HAS_BACKDROP_SEPIA) != 0 {
            Some(Self::decode_factor_q1000(self.backdrop_sepia_q))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_backdrop_sepia(&mut self, factor: f32) {
        self.backdrop_flags =
            (self.backdrop_flags & !(Self::BACKDROP_NONE | Self::HAS_ARBITRARY_BACKDROP))
                | Self::HAS_BACKDROP_SEPIA;
        self.backdrop_sepia_q = Self::encode_factor_q1000(factor.clamp(0.0, 1.0));
    }

    /// Returns `true` when at least one non-identity element filter requires pixel processing.
    #[inline]
    pub const fn has_active_element_filter(&self) -> bool {
        if (self.filter_flags & Self::FILTER_NONE) != 0 {
            return false;
        }
        if (self.filter_flags & Self::HAS_BLUR) != 0 && self.blur_q > 0 {
            return true;
        }
        if (self.filter_flags & Self::HAS_BRIGHTNESS) != 0 && self.brightness_q != 1000 {
            return true;
        }
        if (self.filter_flags & Self::HAS_CONTRAST) != 0 && self.contrast_q != 1000 {
            return true;
        }
        if (self.filter_flags & Self::HAS_GRAYSCALE) != 0 && self.grayscale_q > 0 {
            return true;
        }
        if (self.filter_flags & Self::HAS_HUE_ROTATE) != 0 && (self.hue_rotate_q % (360 * 16)) != 0
        {
            return true;
        }
        if (self.filter_flags & Self::HAS_INVERT) != 0 && self.invert_q > 0 {
            return true;
        }
        if (self.filter_flags & Self::HAS_SATURATE) != 0 && self.saturate_q != 1000 {
            return true;
        }
        if (self.filter_flags & Self::HAS_SEPIA) != 0 && self.sepia_q > 0 {
            return true;
        }
        let ds_code = (self.filter_flags >> Self::DS_PRESET_SHIFT) & 0xF;
        ds_code >= 2 && ds_code <= 8
    }

    /// Returns `true` when at least one non-identity backdrop filter requires backdrop capture.
    #[inline]
    pub const fn has_active_backdrop_filter(&self) -> bool {
        if (self.backdrop_flags & Self::BACKDROP_NONE) != 0 {
            return false;
        }
        if (self.backdrop_flags & Self::HAS_BACKDROP_BLUR) != 0 && self.backdrop_blur_q > 0 {
            return true;
        }
        if (self.backdrop_flags & Self::HAS_BACKDROP_BRIGHTNESS) != 0
            && self.backdrop_brightness_q != 1000
        {
            return true;
        }
        if (self.backdrop_flags & Self::HAS_BACKDROP_CONTRAST) != 0
            && self.backdrop_contrast_q != 1000
        {
            return true;
        }
        if (self.backdrop_flags & Self::HAS_BACKDROP_GRAYSCALE) != 0
            && self.backdrop_grayscale_q > 0
        {
            return true;
        }
        if (self.backdrop_flags & Self::HAS_BACKDROP_HUE_ROTATE) != 0
            && (self.backdrop_hue_rotate_q % (360 * 16)) != 0
        {
            return true;
        }
        if (self.backdrop_flags & Self::HAS_BACKDROP_INVERT) != 0 && self.backdrop_invert_q > 0 {
            return true;
        }
        if (self.backdrop_flags & Self::HAS_BACKDROP_OPACITY) != 0
            && self.backdrop_opacity_q < 1000
        {
            return true;
        }
        if (self.backdrop_flags & Self::HAS_BACKDROP_SATURATE) != 0
            && self.backdrop_saturate_q != 1000
        {
            return true;
        }
        if (self.backdrop_flags & Self::HAS_BACKDROP_SEPIA) != 0 && self.backdrop_sepia_q > 0 {
            return true;
        }
        false
    }

    #[inline]
    pub const fn needs_container_filters(&self) -> bool {
        self.has_active_element_filter() || self.has_active_backdrop_filter()
    }

    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.filter_flags == 0
            && self.backdrop_flags == 0
            && self.drop_shadow_alpha_q == Self::ALPHA_UNSET
            && self.drop_shadow_custom.dx_q == 0
            && self.drop_shadow_custom.dy_q == 0
            && self.drop_shadow_custom.blur_q == 0
            && self.drop_shadow_custom.color.a == 0
    }

    pub(crate) fn overlay_from(&mut self, src: &Self) {
        if *self == Self::EMPTY {
            *self = *src;
            return;
        }
        // Element filters
        if src.filter_none() {
            self.set_filter_none();
        } else if (src.filter_flags & Self::HAS_ARBITRARY_FILTER) != 0 {
            self.filter_flags =
                (self.filter_flags & !Self::FILTER_NONE) | Self::HAS_ARBITRARY_FILTER;
        } else {
            if (src.filter_flags & Self::HAS_BLUR) != 0 {
                self.filter_flags = (self.filter_flags
                    & !(Self::FILTER_NONE | Self::HAS_ARBITRARY_FILTER | Self::FILTER_BLUR_NONE))
                    | Self::HAS_BLUR;
                self.blur_q = src.blur_q;
            } else if (src.filter_flags & Self::FILTER_BLUR_NONE) != 0 {
                self.set_blur_none();
            }
            if (src.filter_flags & Self::HAS_BRIGHTNESS) != 0 {
                self.filter_flags = (self.filter_flags
                    & !(Self::FILTER_NONE | Self::HAS_ARBITRARY_FILTER))
                    | Self::HAS_BRIGHTNESS;
                self.brightness_q = src.brightness_q;
            }
            if (src.filter_flags & Self::HAS_CONTRAST) != 0 {
                self.filter_flags = (self.filter_flags
                    & !(Self::FILTER_NONE | Self::HAS_ARBITRARY_FILTER))
                    | Self::HAS_CONTRAST;
                self.contrast_q = src.contrast_q;
            }
            if (src.filter_flags & Self::HAS_GRAYSCALE) != 0 {
                self.filter_flags = (self.filter_flags
                    & !(Self::FILTER_NONE | Self::HAS_ARBITRARY_FILTER))
                    | Self::HAS_GRAYSCALE;
                self.grayscale_q = src.grayscale_q;
            }
            if (src.filter_flags & Self::HAS_HUE_ROTATE) != 0 {
                self.filter_flags = (self.filter_flags
                    & !(Self::FILTER_NONE | Self::HAS_ARBITRARY_FILTER))
                    | Self::HAS_HUE_ROTATE;
                self.hue_rotate_q = src.hue_rotate_q;
            }
            if (src.filter_flags & Self::HAS_INVERT) != 0 {
                self.filter_flags = (self.filter_flags
                    & !(Self::FILTER_NONE | Self::HAS_ARBITRARY_FILTER))
                    | Self::HAS_INVERT;
                self.invert_q = src.invert_q;
            }
            if (src.filter_flags & Self::HAS_SATURATE) != 0 {
                self.filter_flags = (self.filter_flags
                    & !(Self::FILTER_NONE | Self::HAS_ARBITRARY_FILTER))
                    | Self::HAS_SATURATE;
                self.saturate_q = src.saturate_q;
            }
            if (src.filter_flags & Self::HAS_SEPIA) != 0 {
                self.filter_flags = (self.filter_flags
                    & !(Self::FILTER_NONE | Self::HAS_ARBITRARY_FILTER))
                    | Self::HAS_SEPIA;
                self.sepia_q = src.sepia_q;
            }
            if let Some(ds) = src.drop_shadow() {
                self.set_drop_shadow(Some(ds));
                if ds == DropShadowPreset::Custom {
                    self.drop_shadow_custom = src.drop_shadow_custom;
                }
            }
            if let Some(dsc) = src.drop_shadow_color() {
                self.set_drop_shadow_color(Some(dsc));
            }
            if src.drop_shadow_alpha_q != Self::ALPHA_UNSET {
                self.drop_shadow_alpha_q = src.drop_shadow_alpha_q;
            }
        }
        // Backdrop filters
        if src.backdrop_filter_none() {
            self.set_backdrop_filter_none();
        } else if (src.backdrop_flags & Self::HAS_ARBITRARY_BACKDROP) != 0 {
            self.backdrop_flags =
                (self.backdrop_flags & !Self::BACKDROP_NONE) | Self::HAS_ARBITRARY_BACKDROP;
        } else {
            if (src.backdrop_flags & Self::HAS_BACKDROP_BLUR) != 0 {
                self.backdrop_flags = (self.backdrop_flags
                    & !(Self::BACKDROP_NONE
                        | Self::HAS_ARBITRARY_BACKDROP
                        | Self::BACKDROP_BLUR_NONE))
                    | Self::HAS_BACKDROP_BLUR;
                self.backdrop_blur_q = src.backdrop_blur_q;
            } else if (src.backdrop_flags & Self::BACKDROP_BLUR_NONE) != 0 {
                self.set_backdrop_blur_none();
            }
            if (src.backdrop_flags & Self::HAS_BACKDROP_BRIGHTNESS) != 0 {
                self.backdrop_flags = (self.backdrop_flags
                    & !(Self::BACKDROP_NONE | Self::HAS_ARBITRARY_BACKDROP))
                    | Self::HAS_BACKDROP_BRIGHTNESS;
                self.backdrop_brightness_q = src.backdrop_brightness_q;
            }
            if (src.backdrop_flags & Self::HAS_BACKDROP_CONTRAST) != 0 {
                self.backdrop_flags = (self.backdrop_flags
                    & !(Self::BACKDROP_NONE | Self::HAS_ARBITRARY_BACKDROP))
                    | Self::HAS_BACKDROP_CONTRAST;
                self.backdrop_contrast_q = src.backdrop_contrast_q;
            }
            if (src.backdrop_flags & Self::HAS_BACKDROP_GRAYSCALE) != 0 {
                self.backdrop_flags = (self.backdrop_flags
                    & !(Self::BACKDROP_NONE | Self::HAS_ARBITRARY_BACKDROP))
                    | Self::HAS_BACKDROP_GRAYSCALE;
                self.backdrop_grayscale_q = src.backdrop_grayscale_q;
            }
            if (src.backdrop_flags & Self::HAS_BACKDROP_HUE_ROTATE) != 0 {
                self.backdrop_flags = (self.backdrop_flags
                    & !(Self::BACKDROP_NONE | Self::HAS_ARBITRARY_BACKDROP))
                    | Self::HAS_BACKDROP_HUE_ROTATE;
                self.backdrop_hue_rotate_q = src.backdrop_hue_rotate_q;
            }
            if (src.backdrop_flags & Self::HAS_BACKDROP_INVERT) != 0 {
                self.backdrop_flags = (self.backdrop_flags
                    & !(Self::BACKDROP_NONE | Self::HAS_ARBITRARY_BACKDROP))
                    | Self::HAS_BACKDROP_INVERT;
                self.backdrop_invert_q = src.backdrop_invert_q;
            }
            if (src.backdrop_flags & Self::HAS_BACKDROP_OPACITY) != 0 {
                self.backdrop_flags = (self.backdrop_flags
                    & !(Self::BACKDROP_NONE | Self::HAS_ARBITRARY_BACKDROP))
                    | Self::HAS_BACKDROP_OPACITY;
                self.backdrop_opacity_q = src.backdrop_opacity_q;
            }
            if (src.backdrop_flags & Self::HAS_BACKDROP_SATURATE) != 0 {
                self.backdrop_flags = (self.backdrop_flags
                    & !(Self::BACKDROP_NONE | Self::HAS_ARBITRARY_BACKDROP))
                    | Self::HAS_BACKDROP_SATURATE;
                self.backdrop_saturate_q = src.backdrop_saturate_q;
            }
            if (src.backdrop_flags & Self::HAS_BACKDROP_SEPIA) != 0 {
                self.backdrop_flags = (self.backdrop_flags
                    & !(Self::BACKDROP_NONE | Self::HAS_ARBITRARY_BACKDROP))
                    | Self::HAS_BACKDROP_SEPIA;
                self.backdrop_sepia_q = src.backdrop_sepia_q;
            }
        }
    }
}
