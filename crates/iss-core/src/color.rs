//! Official Tailwind CSS v4 color palette and color parsing utilities.

use crate::palette;

/// RGBA color stored as 8-bit sRGB channels plus 8-bit alpha (`0..=255`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IssColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl IssColor {
    pub const TRANSPARENT: Self = Self { r: 0, g: 0, b: 0, a: 0 };
    pub const BLACK: Self = Self { r: 0, g: 0, b: 0, a: 255 };
    pub const WHITE: Self = Self { r: 255, g: 255, b: 255, a: 255 };

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn from_hex_u32(rgb: u32) -> Self {
        Self {
            r: ((rgb >> 16) & 0xFF) as u8,
            g: ((rgb >> 8) & 0xFF) as u8,
            b: (rgb & 0xFF) as u8,
            a: 255,
        }
    }

    /// Ergonomic shorthand for `IssColor::from_hex_u32(0xRRGGBB)` (e.g. `IssColor::hex(0xF5E027)`).
    #[inline]
    pub const fn hex(rgb: u32) -> Self {
        Self::from_hex_u32(rgb)
    }

    /// Returns a copy with alpha scaled by Tailwind's `0..=100` integer percentage (e.g. `palette::ZINC_900.alpha(50)`).
    #[inline]
    pub fn alpha(self, pct: u8) -> Self {
        self.with_opacity(f32::from(pct.min(100)) / 100.0)
    }

    /// Returns a copy with alpha scaled by `opacity` (`0.0..=1.0`).
    pub fn with_opacity(self, opacity: f32) -> Self {
        let clamped = opacity.clamp(0.0, 1.0);
        let a = ((self.a as f32) * clamped).round().clamp(0.0, 255.0) as u8;
        Self { a, ..self }
    }

    /// Converts a perceptual sRGB alpha (`0.0..=1.0`) into its `wgpu` linear-sRGB
    /// equivalent using the IEC 61966-2-1 sRGB EOTF.
    ///
    /// In `iced_wgpu`'s linear-space swapchain, uncalibrated alpha values for light/frosted
    /// glass surfaces blend ~3× brighter ("milky blowout") than the same alpha in sRGB
    /// compositors. Applying `srgb_alpha_to_wgpu_linear` calibrates translucent surfaces
    /// to match perceptual sRGB opacity.
    #[inline]
    pub fn srgb_alpha_to_wgpu_linear(a_srgb: f32) -> f32 {
        let a = a_srgb.clamp(0.0, 1.0);
        if a <= 0.04045 {
            a / 12.92
        } else {
            ((a + 0.055) / 1.055).powf(2.4)
        }
    }

    /// Returns this color's alpha converted from perceptual sRGB (`0..=255`) into
    /// `wgpu` linear-sRGB alpha (`0.0..=1.0`).
    #[inline]
    pub fn to_wgpu_linear_alpha(self) -> f32 {
        Self::srgb_alpha_to_wgpu_linear(f32::from(self.a) / 255.0)
    }

    /// Returns a copy of this color with its alpha calibrated for `wgpu` linear-sRGB blending.
    #[inline]
    pub fn to_wgpu_linear(self) -> Self {
        let a = (self.to_wgpu_linear_alpha() * 255.0)
            .round()
            .clamp(0.0, 255.0) as u8;
        Self { a, ..self }
    }

    /// Formats as exact CSS color (`#rrggbb` when opaque, `rgba(r, g, b, a)` otherwise).
    pub fn to_css(self) -> String {
        if self.a == 255 {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else if self.a == 0 && self.r == 0 && self.g == 0 && self.b == 0 {
            String::from("transparent")
        } else {
            let alpha = (self.a as f32) / 255.0;
            format!("rgba({}, {}, {}, {:.4})", self.r, self.g, self.b, alpha)
        }
    }
}

/// Parses a Tailwind color token, optionally with `/opacity` (e.g. `zinc-900/50`, `white/10`, `[#F5E027]`, `[#F5E027]/50`).
pub fn parse_color_token(token: &str) -> Option<IssColor> {
    let (base, alpha_override) = match token.split_once('/') {
        Some((c, op)) => {
            let pct: u8 = op.parse().ok()?;
            if pct > 100 {
                return None;
            }
            (c, Some((pct as f32) / 100.0))
        }
        None => (token, None),
    };

    let color = if let Some(inner) = base.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        parse_arbitrary_hex(inner)?
    } else {
        lookup_named_color(base)?
    };

    Some(match alpha_override {
        Some(op) => color.with_opacity(op),
        None => color,
    })
}

/// Parses `#RGB`, `#RRGGBB`, or `#RRGGBBAA`.
pub fn parse_arbitrary_hex(s: &str) -> Option<IssColor> {
    let hex = s.strip_prefix('#')?;
    match hex.len() {
        3 => {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()?;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()?;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()?;
            Some(IssColor::rgba(r * 17, g * 17, b * 17, 255))
        }
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some(IssColor::rgba(r, g, b, 255))
        }
        8 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
            Some(IssColor::rgba(r, g, b, a))
        }
        _ => None,
    }
}

/// Looks up a built-in Tailwind v4 color (`black`, `white`, `transparent`, or `<family>-<shade>`).
pub fn lookup_named_color(name: &str) -> Option<IssColor> {
    match name {
        "black" => return Some(palette::BLACK),
        "white" => return Some(palette::WHITE),
        "transparent" => return Some(palette::TRANSPARENT),
        _ => {}
    }

    let (family, shade) = name.rsplit_once('-')?;
    let shade_idx = match shade {
        "50" => 0,
        "100" => 1,
        "200" => 2,
        "300" => 3,
        "400" => 4,
        "500" => 5,
        "600" => 6,
        "700" => 7,
        "800" => 8,
        "900" => 9,
        "950" => 10,
        _ => return None,
    };

    let scale: &[IssColor; 11] = match family {
        "slate" => &palette::SLATE_SCALE,
        "gray" => &palette::GRAY_SCALE,
        "zinc" => &palette::ZINC_SCALE,
        "neutral" => &palette::NEUTRAL_SCALE,
        "stone" => &palette::STONE_SCALE,
        "red" => &palette::RED_SCALE,
        "orange" => &palette::ORANGE_SCALE,
        "amber" => &palette::AMBER_SCALE,
        "yellow" => &palette::YELLOW_SCALE,
        "lime" => &palette::LIME_SCALE,
        "green" => &palette::GREEN_SCALE,
        "emerald" => &palette::EMERALD_SCALE,
        "teal" => &palette::TEAL_SCALE,
        "cyan" => &palette::CYAN_SCALE,
        "sky" => &palette::SKY_SCALE,
        "blue" => &palette::BLUE_SCALE,
        "indigo" => &palette::INDIGO_SCALE,
        "violet" => &palette::VIOLET_SCALE,
        "purple" => &palette::PURPLE_SCALE,
        "fuchsia" => &palette::FUCHSIA_SCALE,
        "pink" => &palette::PINK_SCALE,
        "rose" => &palette::ROSE_SCALE,
        _ => return None,
    };

    Some(scale[shade_idx])
}
