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

/// Splits a Tailwind color token on the top-level `/` outside `[...]` and `(...)`.
fn split_top_level_color_slash(token: &str) -> Option<(&str, &str)> {
    let mut bracket_depth: i32 = 0;
    let mut paren_depth: i32 = 0;
    for (idx, b) in token.bytes().enumerate() {
        match b {
            b'[' => bracket_depth += 1,
            b']' => bracket_depth = bracket_depth.saturating_sub(1),
            b'(' => paren_depth += 1,
            b')' => paren_depth = paren_depth.saturating_sub(1),
            b'/' if bracket_depth == 0 && paren_depth == 0 => {
                return Some((&token[..idx], &token[idx + 1..]));
            }
            _ => {}
        }
    }
    None
}

/// Parses a Tailwind v4 color opacity modifier RHS (`0..=100`, decimal `2.5`, arbitrary `[0.37]` or `[37%]`).
pub fn parse_alpha_modifier_value(op: &str) -> Option<f32> {
    if op.is_empty() {
        return None;
    }
    if let Some(inner) = op.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let trimmed = inner.trim();
        if let Some(pct_str) = trimmed.strip_suffix('%') {
            let v: f32 = pct_str.trim().parse().ok()?;
            return (v.is_finite() && (0.0..=100.0).contains(&v)).then_some(v / 100.0);
        }
        let v: f32 = trimmed.parse().ok()?;
        return (v.is_finite() && (0.0..=1.0).contains(&v)).then_some(v);
    }
    if op.starts_with('-') || op.starts_with('+') {
        return None;
    }
    let v: f32 = op.parse().ok()?;
    (v.is_finite() && (0.0..=100.0).contains(&v)).then_some(v / 100.0)
}

/// Parses a Tailwind color token, optionally with `/opacity`
/// (e.g. `zinc-900/50`, `sky-500/[0.37]`, `sky-500/[37%]`, `white/10`,
/// `[#F5E027]`, `[#F5E027]/50`, `[#F5E027]/[0.37]`, `[rgb(14_165_233)]`,
/// `[oklch(68.5%_0.169_237.323)]/50`, `[color:#ff0000]`).
pub fn parse_color_token(token: &str) -> Option<IssColor> {
    let (base, alpha_override) = match split_top_level_color_slash(token) {
        Some((c, op)) => {
            let alpha = parse_alpha_modifier_value(op)?;
            (c, Some(alpha))
        }
        None => (token, None),
    };

    let color = if let Some(inner) = base.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        parse_arbitrary_color(inner)?
    } else {
        lookup_named_color(base)?
    };

    Some(match alpha_override {
        Some(op) => color.with_opacity(op),
        None => color,
    })
}

/// Parses an arbitrary CSS color value inside Tailwind `[...]` brackets:
/// optional `color:` prefix, `#RGB`, `#RGBA`, `#RRGGBB`, `#RRGGBBAA`,
/// `rgb(...)`, `rgba(...)`, `hsl(...)`, `hsla(...)`, `oklch(...)`,
/// or CSS keywords `black`/`white`/`transparent`.
pub fn parse_arbitrary_color(inner: &str) -> Option<IssColor> {
    let mut decoded = String::with_capacity(inner.len());
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek() == Some(&'_') {
            chars.next();
            decoded.push('_');
        } else if c == '_' {
            decoded.push(' ');
        } else {
            decoded.push(c);
        }
    }
    let trimmed = decoded.trim();
    let trimmed = trimmed
        .strip_prefix("color:")
        .map(str::trim)
        .unwrap_or(trimmed);

    if trimmed.starts_with('#') {
        return parse_arbitrary_hex(trimmed);
    }
    if let Some(rgb_inner) = trimmed
        .strip_prefix("rgba(")
        .or_else(|| trimmed.strip_prefix("rgb("))
        .and_then(|s| s.strip_suffix(')'))
    {
        return parse_css_rgb(rgb_inner);
    }
    if let Some(hsl_inner) = trimmed
        .strip_prefix("hsla(")
        .or_else(|| trimmed.strip_prefix("hsl("))
        .and_then(|s| s.strip_suffix(')'))
    {
        return parse_css_hsl(hsl_inner);
    }
    if let Some(oklch_inner) = trimmed
        .strip_prefix("oklch(")
        .and_then(|s| s.strip_suffix(')'))
    {
        return parse_css_oklch(oklch_inner);
    }
    match trimmed {
        "black" => Some(palette::BLACK),
        "white" => Some(palette::WHITE),
        "transparent" => Some(palette::TRANSPARENT),
        _ => None,
    }
}

fn parse_css_alpha_channel(tok: &str) -> Option<f32> {
    let t = tok.trim();
    if let Some(pct) = t.strip_suffix('%') {
        let v: f32 = pct.trim().parse().ok()?;
        return v.is_finite().then_some((v / 100.0).clamp(0.0, 1.0));
    }
    let v: f32 = t.parse().ok()?;
    v.is_finite().then_some(v.clamp(0.0, 1.0))
}

fn parse_css_hue_deg(tok: &str) -> Option<f32> {
    let t = tok.trim();
    let deg = if let Some(s) = t.strip_suffix("deg") {
        s.trim().parse::<f32>().ok()?
    } else if let Some(s) = t.strip_suffix("turn") {
        s.trim().parse::<f32>().ok()? * 360.0
    } else if let Some(s) = t.strip_suffix("rad") {
        s.trim().parse::<f32>().ok()?.to_degrees()
    } else if let Some(s) = t.strip_suffix("grad") {
        s.trim().parse::<f32>().ok()? * 0.9
    } else {
        t.parse::<f32>().ok()?
    };
    deg.is_finite().then_some(deg)
}

fn parse_css_rgb(inner: &str) -> Option<IssColor> {
    let normalized = inner.replace(',', " ").replace('/', " / ");
    let parts: Vec<&str> = normalized.split_whitespace().filter(|&p| p != "/").collect();
    if parts.len() != 3 && parts.len() != 4 {
        return None;
    }
    let mut rgb = [0u8; 3];
    for i in 0..3 {
        let p = parts[i];
        let v = if let Some(pct) = p.strip_suffix('%') {
            let f: f32 = pct.parse().ok()?;
            if !f.is_finite() {
                return None;
            }
            (f / 100.0) * 255.0
        } else {
            let f: f32 = p.parse().ok()?;
            if !f.is_finite() {
                return None;
            }
            f
        };
        rgb[i] = v.round().clamp(0.0, 255.0) as u8;
    }
    let a = if parts.len() == 4 {
        (parse_css_alpha_channel(parts[3])? * 255.0).round() as u8
    } else {
        255
    };
    Some(IssColor::rgba(rgb[0], rgb[1], rgb[2], a))
}

fn parse_css_hsl(inner: &str) -> Option<IssColor> {
    let normalized = inner.replace(',', " ").replace('/', " / ");
    let parts: Vec<&str> = normalized.split_whitespace().filter(|&p| p != "/").collect();
    if parts.len() != 3 && parts.len() != 4 {
        return None;
    }
    let h = parse_css_hue_deg(parts[0])?.rem_euclid(360.0);
    let s = (parts[1].strip_suffix('%')?.parse::<f32>().ok()? / 100.0).clamp(0.0, 1.0);
    let l = (parts[2].strip_suffix('%')?.parse::<f32>().ok()? / 100.0).clamp(0.0, 1.0);
    if !s.is_finite() || !l.is_finite() {
        return None;
    }
    let a = if parts.len() == 4 {
        (parse_css_alpha_channel(parts[3])? * 255.0).round() as u8
    } else {
        255
    };

    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = h / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r1, g1, b1) = if hp < 1.0 {
        (c, x, 0.0)
    } else if hp < 2.0 {
        (x, c, 0.0)
    } else if hp < 3.0 {
        (0.0, c, x)
    } else if hp < 4.0 {
        (0.0, x, c)
    } else if hp < 5.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    let m = l - c * 0.5;
    Some(IssColor::rgba(
        ((r1 + m).clamp(0.0, 1.0) * 255.0).round() as u8,
        ((g1 + m).clamp(0.0, 1.0) * 255.0).round() as u8,
        ((b1 + m).clamp(0.0, 1.0) * 255.0).round() as u8,
        a,
    ))
}

#[inline]
fn linear_to_srgb_u8(c: f32) -> u8 {
    let clamped = c.clamp(0.0, 1.0);
    let s = if clamped <= 0.0031308 {
        12.92 * clamped
    } else {
        1.055 * clamped.powf(1.0 / 2.4) - 0.055
    };
    (s.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Converts CSS Color 4 `oklch(L C H [/ A])` to sRGB using exact Ottosson OKLab matrices.
fn parse_css_oklch(inner: &str) -> Option<IssColor> {
    let normalized = inner.replace(',', " ").replace('/', " / ");
    let parts: Vec<&str> = normalized.split_whitespace().filter(|&p| p != "/").collect();
    if parts.len() != 3 && parts.len() != 4 {
        return None;
    }
    let l = if let Some(pct) = parts[0].strip_suffix('%') {
        pct.parse::<f32>().ok()? / 100.0
    } else {
        parts[0].parse::<f32>().ok()?
    };
    let c = if let Some(pct) = parts[1].strip_suffix('%') {
        (pct.parse::<f32>().ok()? / 100.0) * 0.4
    } else {
        parts[1].parse::<f32>().ok()?
    };
    let h_deg = parse_css_hue_deg(parts[2])?;
    if !l.is_finite() || !c.is_finite() || c < 0.0 {
        return None;
    }
    let alpha = if parts.len() == 4 {
        (parse_css_alpha_channel(parts[3])? * 255.0).round() as u8
    } else {
        255
    };

    let l = f64::from(l);
    let c = f64::from(c);
    let h_rad = f64::from(h_deg).to_radians();
    let a = c * h_rad.cos();
    let b = c * h_rad.sin();

    let l_ = l + 0.3963377774 * a + 0.2158037573 * b;
    let m_ = l - 0.1055613458 * a - 0.0638541728 * b;
    let s_ = l - 0.0894841775 * a - 1.2914855480 * b;

    let l3 = l_ * l_ * l_;
    let m3 = m_ * m_ * m_;
    let s3 = s_ * s_ * s_;

    let r_lin = (4.0767416621 * l3 - 3.3077115913 * m3 + 0.2309699292 * s3) as f32;
    let g_lin = (-1.2684380046 * l3 + 2.6097574011 * m3 - 0.3413193965 * s3) as f32;
    let b_lin = (-0.0041960863 * l3 - 0.7034186147 * m3 + 1.7076147010 * s3) as f32;

    Some(IssColor::rgba(
        linear_to_srgb_u8(r_lin),
        linear_to_srgb_u8(g_lin),
        linear_to_srgb_u8(b_lin),
        alpha,
    ))
}

/// Parses `#RGB`, `#RGBA`, `#RRGGBB`, or `#RRGGBBAA`.
pub fn parse_arbitrary_hex(s: &str) -> Option<IssColor> {
    let hex = s.strip_prefix('#')?;
    if !hex.is_ascii() {
        return None;
    }
    match hex.len() {
        3 => {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()?;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()?;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()?;
            Some(IssColor::rgba(r * 17, g * 17, b * 17, 255))
        }
        4 => {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()?;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()?;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()?;
            let a = u8::from_str_radix(&hex[3..4], 16).ok()?;
            Some(IssColor::rgba(r * 17, g * 17, b * 17, a * 17))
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
