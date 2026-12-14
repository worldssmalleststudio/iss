//! Shadows, inset rings, text shadows, CSS masks, and drop-shadow preset enums.

use crate::color::IssColor;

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
    /// Fixed-point 1/16 value (`i16::MIN` = unset).
    pub from_pos_q: i16,
    /// Fixed-point 1/16 value (`i16::MIN` = unset).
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


