//! CSS Color Level 4 / Level 5 color-space math and `color-mix()` interpolation.
//!
//! Every conversion runs in `f64` on unclamped components and only quantizes to 8-bit sRGB at
//! the very end ([`ColorF::to_iss_color`]), so chained `color-mix()` and `oklch()` / `oklab()` /
//! `lab()` / `lch()` / `hwb()` literals match Chromium to within one 8-bit step.
//!
//! The interpolation follows CSS Color 5 Section 2.1 (`color-mix()`): percentage normalization
//! with the alpha multiplier when the percentages sum below `100%`, conversion into the
//! interpolation space with powerless / missing hue carry-over (CSS Color 4 Section 4.4), alpha
//! premultiplication of rectangular components (CSS Color 4 Section 12.3), hue fix-up for
//! `shorter` / `longer` / `increasing` / `decreasing` (CSS Color 4 Section 12.4), and conversion
//! back to sRGB with per-channel clipping (Chromium does not gamut-map `color-mix()` results).

use crate::color::IssColor;

/// Floating-point gamma-encoded sRGB color with straight (non-premultiplied) alpha.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorF {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl ColorF {
    #[inline]
    pub const fn new(r: f64, g: f64, b: f64, a: f64) -> Self {
        Self { r, g, b, a }
    }

    #[inline]
    pub fn from_iss(c: IssColor) -> Self {
        Self {
            r: f64::from(c.r) / 255.0,
            g: f64::from(c.g) / 255.0,
            b: f64::from(c.b) / 255.0,
            a: f64::from(c.a) / 255.0,
        }
    }

    /// Clips each channel into `[0, 1]` and rounds to the nearest 8-bit step.
    #[inline]
    pub fn to_iss_color(self) -> IssColor {
        let q = |v: f64| -> u8 {
            if v.is_finite() {
                (v.clamp(0.0, 1.0) * 255.0).round() as u8
            } else {
                0
            }
        };
        IssColor::rgba(q(self.r), q(self.g), q(self.b), q(self.a))
    }
}

/// `color-mix()` / gradient interpolation color space (`<color-space>` in CSS Color 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MixSpace {
    Srgb,
    SrgbLinear,
    Hsl,
    Hwb,
    Lab,
    Lch,
    Oklab,
    Oklch,
    XyzD65,
    XyzD50,
}

impl MixSpace {
    pub fn from_css(name: &str) -> Option<Self> {
        Some(match name.trim().to_ascii_lowercase().as_str() {
            "srgb" => Self::Srgb,
            "srgb-linear" => Self::SrgbLinear,
            "hsl" => Self::Hsl,
            "hwb" => Self::Hwb,
            "lab" => Self::Lab,
            "lch" => Self::Lch,
            "oklab" => Self::Oklab,
            "oklch" => Self::Oklch,
            "xyz" | "xyz-d65" => Self::XyzD65,
            "xyz-d50" => Self::XyzD50,
            _ => return None,
        })
    }

    /// Index of the hue component for polar spaces (`hsl`/`hwb`: 0, `lch`/`oklch`: 2).
    #[inline]
    const fn hue_index(self) -> Option<usize> {
        match self {
            Self::Hsl | Self::Hwb => Some(0),
            Self::Lch | Self::Oklch => Some(2),
            _ => None,
        }
    }
}

/// CSS Color 4 Section 12.4 hue interpolation method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HueMethod {
    #[default]
    Shorter,
    Longer,
    Increasing,
    Decreasing,
}

impl HueMethod {
    pub fn from_css(name: &str) -> Option<Self> {
        Some(match name.trim().to_ascii_lowercase().as_str() {
            "shorter" => Self::Shorter,
            "longer" => Self::Longer,
            "increasing" => Self::Increasing,
            "decreasing" => Self::Decreasing,
            _ => return None,
        })
    }
}

// ---------------------------------------------------------------------------------------------
// Transfer functions and matrices (CSS Color 4 Section 18 sample code).
// ---------------------------------------------------------------------------------------------

#[inline]
fn srgb_to_linear(c: f64) -> f64 {
    let sign = if c < 0.0 { -1.0 } else { 1.0 };
    let abs = c.abs();
    if abs <= 0.04045 {
        c / 12.92
    } else {
        sign * ((abs + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
fn linear_to_srgb(c: f64) -> f64 {
    let sign = if c < 0.0 { -1.0 } else { 1.0 };
    let abs = c.abs();
    if abs > 0.003_130_8 {
        sign * (1.055 * abs.powf(1.0 / 2.4) - 0.055)
    } else {
        12.92 * c
    }
}

#[inline]
fn mul3(m: &[[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

const LIN_SRGB_TO_XYZ_D65: [[f64; 3]; 3] = [
    [506_752.0 / 1_228_815.0, 87_881.0 / 245_763.0, 12_673.0 / 70_218.0],
    [87_098.0 / 409_605.0, 175_762.0 / 245_763.0, 12_673.0 / 175_545.0],
    [7_918.0 / 409_605.0, 87_881.0 / 737_289.0, 1_001_167.0 / 1_053_270.0],
];

const XYZ_D65_TO_LIN_SRGB: [[f64; 3]; 3] = [
    [12_831.0 / 3_959.0, -329.0 / 214.0, -1_974.0 / 3_959.0],
    [-851_781.0 / 878_810.0, 1_648_619.0 / 878_810.0, 36_519.0 / 878_810.0],
    [705.0 / 12_673.0, -2_585.0 / 12_673.0, 705.0 / 667.0],
];

const D65_TO_D50: [[f64; 3]; 3] = [
    [1.047_929_792_544_997, 0.022_946_870_601_609_652, -0.050_192_266_289_205_24],
    [0.029_627_808_770_055_99, 0.990_434_426_753_879_9, -0.017_073_799_063_418_826],
    [-0.009_243_040_646_204_504, 0.015_055_191_490_298_152, 0.751_874_281_428_137_1],
];

const D50_TO_D65: [[f64; 3]; 3] = [
    [0.955_473_421_488_075, -0.023_098_454_948_764_71, 0.063_259_243_200_570_72],
    [-0.028_369_709_333_863_7, 1.009_995_398_081_304_1, 0.021_041_441_191_917_323],
    [0.012_314_014_864_481_998, -0.020_507_649_298_898_964, 1.330_365_926_242_124],
];

const XYZ_D65_TO_LMS: [[f64; 3]; 3] = [
    [0.819_022_437_996_703, 0.361_906_260_052_890_4, -0.128_873_781_520_987_9],
    [0.032_983_653_932_388_5, 0.929_286_861_586_343_4, 0.036_144_666_350_642_4],
    [0.048_177_189_359_624_2, 0.264_239_531_752_730_8, 0.633_547_828_469_430_9],
];

const LMS_TO_XYZ_D65: [[f64; 3]; 3] = [
    [1.226_879_875_845_924_3, -0.557_814_994_460_217_1, 0.281_391_045_665_964_7],
    [-0.040_575_745_214_800_8, 1.112_286_803_280_317, -0.071_711_058_065_516_4],
    [-0.076_372_936_674_660_1, -0.421_493_332_402_243_2, 1.586_924_019_836_781_6],
];

const LMS_TO_OKLAB: [[f64; 3]; 3] = [
    [0.210_454_268_309_314, 0.793_617_774_702_305_4, -0.004_072_043_011_619_3],
    [1.977_998_532_431_168_4, -2.428_592_242_048_58, 0.450_593_709_617_411],
    [0.025_904_042_465_547_8, 0.782_771_712_457_529_6, -0.808_675_754_923_077_4],
];

const OKLAB_TO_LMS: [[f64; 3]; 3] = [
    [1.0, 0.396_337_777_376_174_9, 0.215_803_757_309_913_6],
    [1.0, -0.105_561_345_815_658_6, -0.063_854_172_825_813_3],
    [1.0, -0.089_484_177_529_811_9, -1.291_485_548_019_409_2],
];

const D50_WHITE: [f64; 3] = [0.345_7 / 0.358_5, 1.0, (1.0 - 0.345_7 - 0.358_5) / 0.358_5];

// ---------------------------------------------------------------------------------------------
// sRGB <-> every interpolation space.
// ---------------------------------------------------------------------------------------------

fn srgb_to_xyz_d65(rgb: [f64; 3]) -> [f64; 3] {
    mul3(
        &LIN_SRGB_TO_XYZ_D65,
        [srgb_to_linear(rgb[0]), srgb_to_linear(rgb[1]), srgb_to_linear(rgb[2])],
    )
}

fn xyz_d65_to_srgb(xyz: [f64; 3]) -> [f64; 3] {
    let lin = mul3(&XYZ_D65_TO_LIN_SRGB, xyz);
    [linear_to_srgb(lin[0]), linear_to_srgb(lin[1]), linear_to_srgb(lin[2])]
}

fn xyz_d65_to_oklab(xyz: [f64; 3]) -> [f64; 3] {
    let lms = mul3(&XYZ_D65_TO_LMS, xyz);
    mul3(&LMS_TO_OKLAB, [lms[0].cbrt(), lms[1].cbrt(), lms[2].cbrt()])
}

fn oklab_to_xyz_d65(lab: [f64; 3]) -> [f64; 3] {
    let lms = mul3(&OKLAB_TO_LMS, lab);
    mul3(&LMS_TO_XYZ_D65, [lms[0].powi(3), lms[1].powi(3), lms[2].powi(3)])
}

fn xyz_d50_to_lab(xyz: [f64; 3]) -> [f64; 3] {
    const EPS: f64 = 216.0 / 24_389.0;
    const KAPPA: f64 = 24_389.0 / 27.0;
    let f = |v: f64| {
        if v > EPS {
            v.cbrt()
        } else {
            (KAPPA * v + 16.0) / 116.0
        }
    };
    let fx = f(xyz[0] / D50_WHITE[0]);
    let fy = f(xyz[1] / D50_WHITE[1]);
    let fz = f(xyz[2] / D50_WHITE[2]);
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

fn lab_to_xyz_d50(lab: [f64; 3]) -> [f64; 3] {
    const EPS3: f64 = 6.0 / 29.0;
    const KAPPA: f64 = 24_389.0 / 27.0;
    let fy = (lab[0] + 16.0) / 116.0;
    let fx = lab[1] / 500.0 + fy;
    let fz = fy - lab[2] / 200.0;
    let x = if fx > EPS3 { fx.powi(3) } else { (116.0 * fx - 16.0) / KAPPA };
    let y = if lab[0] > KAPPA * (216.0 / 24_389.0) {
        fy.powi(3)
    } else {
        lab[0] / KAPPA
    };
    let z = if fz > EPS3 { fz.powi(3) } else { (116.0 * fz - 16.0) / KAPPA };
    [x * D50_WHITE[0], y * D50_WHITE[1], z * D50_WHITE[2]]
}

/// Converts rectangular `(L, a, b)` into polar `(L, C, H)`; the returned flag is `true` when the hue is powerless.
fn rect_to_polar(lab: [f64; 3], achromatic_eps: f64) -> ([f64; 3], bool) {
    let c = lab[1].hypot(lab[2]);
    let mut h = lab[2].atan2(lab[1]).to_degrees();
    if h < 0.0 {
        h += 360.0;
    }
    ([lab[0], c, h], c <= achromatic_eps)
}

fn polar_to_rect(lch: [f64; 3]) -> [f64; 3] {
    let h = lch[2].to_radians();
    [lch[0], lch[1] * h.cos(), lch[1] * h.sin()]
}

/// sRGB -> HSL (`h` in degrees, `s`/`l` in `[0, 100]`). Returns `true` for a powerless hue.
fn srgb_to_hsl(rgb: [f64; 3]) -> ([f64; 3], bool) {
    let max = rgb[0].max(rgb[1]).max(rgb[2]);
    let min = rgb[0].min(rgb[1]).min(rgb[2]);
    let l = (max + min) / 2.0;
    let d = max - min;
    let mut h = 0.0;
    let mut s = 0.0;
    if d.abs() > 1e-12 {
        s = if l == 0.0 || l == 1.0 {
            0.0
        } else {
            (max - l) / l.min(1.0 - l)
        };
        h = if max == rgb[0] {
            (rgb[1] - rgb[2]) / d + if rgb[1] < rgb[2] { 6.0 } else { 0.0 }
        } else if max == rgb[1] {
            (rgb[2] - rgb[0]) / d + 2.0
        } else {
            (rgb[0] - rgb[1]) / d + 4.0
        };
        h *= 60.0;
    }
    if s < 0.0 {
        h += 180.0;
        s = s.abs();
    }
    if h >= 360.0 {
        h -= 360.0;
    }
    ([h, s * 100.0, l * 100.0], s.abs() < 1e-9)
}

fn hsl_to_srgb(hsl: [f64; 3]) -> [f64; 3] {
    let h = hsl[0].rem_euclid(360.0);
    let s = hsl[1] / 100.0;
    let l = hsl[2] / 100.0;
    let f = |n: f64| {
        let k = (n + h / 30.0).rem_euclid(12.0);
        let a = s * l.min(1.0 - l);
        l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    };
    [f(0.0), f(8.0), f(4.0)]
}

/// sRGB -> HWB (`h` in degrees, `w`/`b` in `[0, 100]`). Returns `true` for a powerless hue.
fn srgb_to_hwb(rgb: [f64; 3]) -> ([f64; 3], bool) {
    let max = rgb[0].max(rgb[1]).max(rgb[2]);
    let min = rgb[0].min(rgb[1]).min(rgb[2]);
    let d = max - min;
    // Unflipped RGB hue: `srgb_to_hsl` adds 180 degrees for out-of-gamut (negative saturation)
    // colors, which is wrong for HWB where hue is purely the chromatic direction.
    let mut h = 0.0;
    if d.abs() > 1e-12 {
        h = if max == rgb[0] {
            (rgb[1] - rgb[2]) / d + if rgb[1] < rgb[2] { 6.0 } else { 0.0 }
        } else if max == rgb[1] {
            (rgb[2] - rgb[0]) / d + 2.0
        } else {
            (rgb[0] - rgb[1]) / d + 4.0
        };
        h = (h * 60.0).rem_euclid(360.0);
    }
    let w = min;
    let bl = 1.0 - max;
    ([h, w * 100.0, bl * 100.0], w + bl >= 1.0 - 1e-9)
}

fn hwb_to_srgb(hwb: [f64; 3]) -> [f64; 3] {
    let w = hwb[1] / 100.0;
    let b = hwb[2] / 100.0;
    if w + b >= 1.0 {
        let gray = w / (w + b);
        return [gray, gray, gray];
    }
    let rgb = hsl_to_srgb([hwb[0], 100.0, 50.0]);
    let scale = 1.0 - w - b;
    [rgb[0] * scale + w, rgb[1] * scale + w, rgb[2] * scale + w]
}

/// Converts gamma sRGB into `space`, reporting whether the hue component is powerless.
fn srgb_to_space(rgb: [f64; 3], space: MixSpace) -> ([f64; 3], bool) {
    match space {
        MixSpace::Srgb => (rgb, false),
        MixSpace::SrgbLinear => (
            [srgb_to_linear(rgb[0]), srgb_to_linear(rgb[1]), srgb_to_linear(rgb[2])],
            false,
        ),
        MixSpace::Hsl => srgb_to_hsl(rgb),
        MixSpace::Hwb => srgb_to_hwb(rgb),
        MixSpace::XyzD65 => (srgb_to_xyz_d65(rgb), false),
        MixSpace::XyzD50 => (mul3(&D65_TO_D50, srgb_to_xyz_d65(rgb)), false),
        MixSpace::Oklab => (xyz_d65_to_oklab(srgb_to_xyz_d65(rgb)), false),
        MixSpace::Oklch => rect_to_polar(xyz_d65_to_oklab(srgb_to_xyz_d65(rgb)), 4e-6),
        MixSpace::Lab => (xyz_d50_to_lab(mul3(&D65_TO_D50, srgb_to_xyz_d65(rgb))), false),
        MixSpace::Lch => {
            rect_to_polar(xyz_d50_to_lab(mul3(&D65_TO_D50, srgb_to_xyz_d65(rgb))), 0.0015)
        }
    }
}

fn space_to_srgb(v: [f64; 3], space: MixSpace) -> [f64; 3] {
    match space {
        MixSpace::Srgb => v,
        MixSpace::SrgbLinear => [linear_to_srgb(v[0]), linear_to_srgb(v[1]), linear_to_srgb(v[2])],
        MixSpace::Hsl => hsl_to_srgb(v),
        MixSpace::Hwb => hwb_to_srgb(v),
        MixSpace::XyzD65 => xyz_d65_to_srgb(v),
        MixSpace::XyzD50 => xyz_d65_to_srgb(mul3(&D50_TO_D65, v)),
        MixSpace::Oklab => xyz_d65_to_srgb(oklab_to_xyz_d65(v)),
        MixSpace::Oklch => xyz_d65_to_srgb(oklab_to_xyz_d65(polar_to_rect(v))),
        MixSpace::Lab => xyz_d65_to_srgb(mul3(&D50_TO_D65, lab_to_xyz_d50(v))),
        MixSpace::Lch => xyz_d65_to_srgb(mul3(&D50_TO_D65, lab_to_xyz_d50(polar_to_rect(v)))),
    }
}

/// Converts a color expressed in `space` (with straight alpha) back to gamma sRGB.
pub fn color_from_space(v: [f64; 3], alpha: f64, space: MixSpace) -> ColorF {
    let rgb = space_to_srgb(v, space);
    ColorF::new(rgb[0], rgb[1], rgb[2], alpha)
}

/// Adjusts two hue angles (degrees) per the CSS Color 4 Section 12.4 hue interpolation method.
fn fixup_hues(mut h1: f64, mut h2: f64, method: HueMethod) -> (f64, f64) {
    h1 = h1.rem_euclid(360.0);
    h2 = h2.rem_euclid(360.0);
    let diff = h2 - h1;
    match method {
        HueMethod::Shorter => {
            if diff > 180.0 {
                h1 += 360.0;
            } else if diff < -180.0 {
                h2 += 360.0;
            }
        }
        HueMethod::Longer => {
            if diff > 0.0 && diff < 180.0 {
                h1 += 360.0;
            } else if diff > -180.0 && diff <= 0.0 {
                h2 += 360.0;
            }
        }
        HueMethod::Increasing => {
            if diff < 0.0 {
                h2 += 360.0;
            }
        }
        HueMethod::Decreasing => {
            if diff > 0.0 {
                h1 += 360.0;
            }
        }
    }
    (h1, h2)
}

/// One `color-mix()` input: a color plus its optional authored percentage (`0..=100`).
#[derive(Debug, Clone, Copy)]
pub struct MixInput {
    pub color: ColorF,
    pub pct: Option<f64>,
}

/// CSS Color 5 `color-mix()` returning the mixed color, or `None` when both percentages are zero
/// or any percentage lies outside `[0%, 100%]`.
pub fn color_mix(space: MixSpace, hue: HueMethod, a: MixInput, b: MixInput) -> Option<ColorF> {
    // 1. Percentage normalization (CSS Color 5 Section 2.1 steps 1-4).
    let (p1, p2) = match (a.pct, b.pct) {
        (None, None) => (50.0, 50.0),
        (Some(p), None) => (p, 100.0 - p),
        (None, Some(p)) => (100.0 - p, p),
        (Some(p), Some(q)) => (p, q),
    };
    if !(0.0..=100.0).contains(&p1) || !(0.0..=100.0).contains(&p2) {
        return None;
    }
    let sum = p1 + p2;
    if sum <= 0.0 {
        return None;
    }
    let alpha_mult = if sum < 100.0 { sum / 100.0 } else { 1.0 };
    let t = p2 / sum;

    // 2. Convert into the interpolation space, carrying a powerless hue over from the other color.
    let (mut v1, powerless1) = srgb_to_space([a.color.r, a.color.g, a.color.b], space);
    let (mut v2, powerless2) = srgb_to_space([b.color.r, b.color.g, b.color.b], space);
    let a1 = a.color.a.clamp(0.0, 1.0);
    let a2 = b.color.a.clamp(0.0, 1.0);
    let hue_idx = space.hue_index();
    if let Some(hi) = hue_idx {
        match (powerless1, powerless2) {
            (true, false) => v1[hi] = v2[hi],
            (false, true) => v2[hi] = v1[hi],
            _ => {}
        }
        let (h1, h2) = fixup_hues(v1[hi], v2[hi], hue);
        v1[hi] = h1;
        v2[hi] = h2;
    }

    // 3. Premultiply rectangular components and interpolate.
    let alpha = a1 * (1.0 - t) + a2 * t;
    let mut out = [0.0; 3];
    for i in 0..3 {
        if Some(i) == hue_idx {
            out[i] = (v1[i] * (1.0 - t) + v2[i] * t).rem_euclid(360.0);
        } else {
            let pm = v1[i] * a1 * (1.0 - t) + v2[i] * a2 * t;
            out[i] = if alpha > 0.0 { pm / alpha } else { 0.0 };
        }
    }

    // 4. Convert back to sRGB and apply the alpha multiplier.
    Some(color_from_space(out, alpha * alpha_mult, space))
}

// ---------------------------------------------------------------------------------------------
// CSS color function literals (`oklab()`, `oklch()`, `lab()`, `lch()`, `hwb()`).
// ---------------------------------------------------------------------------------------------

/// Splits a modern space-separated color function body into its 3 channels plus optional alpha
/// (`L a b / A`, also accepting the legacy comma form).
fn split_channels(inner: &str) -> Option<([&str; 3], Option<&str>)> {
    let (main, alpha) = match inner.split_once('/') {
        Some((m, a)) => (m, Some(a.trim())),
        None => (inner, None),
    };
    let parts: Vec<&str> = main
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|p| !p.is_empty())
        .collect();
    if parts.len() == 4 && alpha.is_none() {
        return Some(([parts[0], parts[1], parts[2]], Some(parts[3])));
    }
    if parts.len() != 3 {
        return None;
    }
    Some(([parts[0], parts[1], parts[2]], alpha))
}

/// Parses `<number> | <percentage> | none`, scaling a percentage so `100%` maps to `pct_ref`.
fn parse_num_or_pct(tok: &str, pct_ref: f64) -> Option<f64> {
    let t = tok.trim();
    if t.eq_ignore_ascii_case("none") {
        return Some(0.0);
    }
    let v = if let Some(p) = t.strip_suffix('%') {
        p.trim().parse::<f64>().ok()? / 100.0 * pct_ref
    } else {
        t.parse::<f64>().ok()?
    };
    v.is_finite().then_some(v)
}

/// Parses a CSS `<hue>` (`deg`, `grad`, `rad`, `turn`, or a bare number) into degrees.
pub fn parse_hue_deg(tok: &str) -> Option<f64> {
    let t = tok.trim();
    if t.eq_ignore_ascii_case("none") {
        return Some(0.0);
    }
    let lower = t.to_ascii_lowercase();
    let t = lower.as_str();
    let deg = if let Some(s) = t.strip_suffix("deg") {
        s.trim().parse::<f64>().ok()?
    } else if let Some(s) = t.strip_suffix("grad") {
        s.trim().parse::<f64>().ok()? * 0.9
    } else if let Some(s) = t.strip_suffix("rad") {
        s.trim().parse::<f64>().ok()?.to_degrees()
    } else if let Some(s) = t.strip_suffix("turn") {
        s.trim().parse::<f64>().ok()? * 360.0
    } else {
        t.parse::<f64>().ok()?
    };
    deg.is_finite().then_some(deg)
}

/// Parses a CSS `<alpha-value>` (`0..1` or `0%..100%`), clamped into `[0, 1]`.
pub fn parse_alpha(tok: Option<&str>) -> Option<f64> {
    match tok {
        None => Some(1.0),
        Some(t) => parse_num_or_pct(t, 1.0).map(|v| v.clamp(0.0, 1.0)),
    }
}

/// Parses the body of `oklab(L a b [/ A])` (`L`: `0..1` or `%`, `a`/`b`: `100%` = `0.4`).
pub fn parse_oklab_body(inner: &str) -> Option<ColorF> {
    let ([l, a, b], alpha) = split_channels(inner)?;
    let l = parse_num_or_pct(l, 1.0)?.clamp(0.0, 1.0);
    let a = parse_num_or_pct(a, 0.4)?;
    let b = parse_num_or_pct(b, 0.4)?;
    Some(color_from_space([l, a, b], parse_alpha(alpha)?, MixSpace::Oklab))
}

/// Parses the body of `oklch(L C H [/ A])` (`L`: `0..1` or `%`, `C`: `100%` = `0.4`).
pub fn parse_oklch_body(inner: &str) -> Option<ColorF> {
    let ([l, c, h], alpha) = split_channels(inner)?;
    let l = parse_num_or_pct(l, 1.0)?.clamp(0.0, 1.0);
    let c = parse_num_or_pct(c, 0.4)?.max(0.0);
    let h = parse_hue_deg(h)?;
    Some(color_from_space([l, c, h], parse_alpha(alpha)?, MixSpace::Oklch))
}

/// Parses the body of `lab(L a b [/ A])` (`L`: `0..100` or `%`, `a`/`b`: `100%` = `125`).
pub fn parse_lab_body(inner: &str) -> Option<ColorF> {
    let ([l, a, b], alpha) = split_channels(inner)?;
    let l = parse_num_or_pct(l, 100.0)?.clamp(0.0, 100.0);
    let a = parse_num_or_pct(a, 125.0)?;
    let b = parse_num_or_pct(b, 125.0)?;
    Some(color_from_space([l, a, b], parse_alpha(alpha)?, MixSpace::Lab))
}

/// Parses the body of `lch(L C H [/ A])` (`L`: `0..100` or `%`, `C`: `100%` = `150`).
pub fn parse_lch_body(inner: &str) -> Option<ColorF> {
    let ([l, c, h], alpha) = split_channels(inner)?;
    let l = parse_num_or_pct(l, 100.0)?.clamp(0.0, 100.0);
    let c = parse_num_or_pct(c, 150.0)?.max(0.0);
    let h = parse_hue_deg(h)?;
    Some(color_from_space([l, c, h], parse_alpha(alpha)?, MixSpace::Lch))
}

/// Parses the body of `hwb(H W B [/ A])` (`W`/`B` as percentages or `0..100` numbers).
pub fn parse_hwb_body(inner: &str) -> Option<ColorF> {
    let ([h, w, b], alpha) = split_channels(inner)?;
    let h = parse_hue_deg(h)?;
    // Whiteness/blackness are normalized by `hwb_to_srgb` when `w + b >= 1`, so only negatives clamp.
    let w = parse_num_or_pct(w, 100.0)?.max(0.0);
    let b = parse_num_or_pct(b, 100.0)?.max(0.0);
    Some(color_from_space([h, w, b], parse_alpha(alpha)?, MixSpace::Hwb))
}

/// Splits `s` on top-level commas (outside parentheses).
pub fn split_top_level_commas(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    for (i, b) in s.bytes().enumerate() {
        match b {
            b'(' => depth += 1,
            b')' => depth -= 1,
            b',' if depth == 0 => {
                out.push(s[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(s[start..].trim());
    out
}

/// Splits one `color-mix()` color argument (`<color> <percentage>?` in either order).
fn split_mix_arg(arg: &str) -> Option<(&str, Option<f64>)> {
    let arg = arg.trim();
    let mut depth = 0i32;
    let mut split_at: Option<usize> = None;
    for (i, b) in arg.bytes().enumerate() {
        match b {
            b'(' => depth += 1,
            b')' => depth -= 1,
            b' ' | b'\t' | b'\n' | b'\r' | 0x0c if depth == 0 => split_at = Some(i),
            _ => {}
        }
    }
    let pct = |t: &str| -> Option<f64> {
        let v: f64 = t.trim().strip_suffix('%')?.trim().parse().ok()?;
        v.is_finite().then_some(v)
    };
    let Some(idx) = split_at else {
        return Some((arg, None));
    };
    let (head, tail) = (arg[..idx].trim(), arg[idx..].trim());
    if let Some(p) = pct(tail) {
        return Some((head, Some(p)));
    }
    // Leading percentage form: `40% #fff`.
    let first_ws = arg.find(|c: char| c.is_ascii_whitespace())?;
    let (lead, rest) = (arg[..first_ws].trim(), arg[first_ws..].trim());
    pct(lead).map(|p| (rest, Some(p)))
}

/// Maximum nesting depth for recursive CSS `<color>` functions such as `color-mix()`.
pub const MAX_COLOR_PARSE_DEPTH: usize = 16;

/// Parses the body of `color-mix(in <space> [<hue-method> hue]?, <color> <pct>?, <color> <pct>?)`,
/// resolving each color argument through `resolve_color`.
pub fn parse_color_mix_body<F>(inner: &str, resolve_color: F) -> Option<ColorF>
where
    F: Fn(&str) -> Option<ColorF>,
{
    parse_color_mix_body_with_depth(inner, 0, |s, _depth| resolve_color(s))
}

/// Depth-bounded parser for `color-mix(...)` bodies preventing stack overflow on nested inputs.
pub fn parse_color_mix_body_with_depth<F>(
    inner: &str,
    depth: usize,
    resolve_color: F,
) -> Option<ColorF>
where
    F: Fn(&str, usize) -> Option<ColorF>,
{
    if depth >= MAX_COLOR_PARSE_DEPTH {
        return None;
    }
    let args = split_top_level_commas(inner);
    if args.len() != 3 {
        return None;
    }
    let head = args[0].trim();
    let method = head.get(..2).filter(|p| p.eq_ignore_ascii_case("in")).map(|_| &head[2..])?;
    if !method.starts_with(|c: char| c.is_ascii_whitespace()) {
        return None;
    }
    let words: Vec<&str> = method.split_ascii_whitespace().collect();
    let (space, hue) = match words.as_slice() {
        [s] => (MixSpace::from_css(s)?, HueMethod::Shorter),
        [s, h, kw] if kw.eq_ignore_ascii_case("hue") => {
            let space = MixSpace::from_css(s)?;
            space.hue_index()?;
            (space, HueMethod::from_css(h)?)
        }
        _ => return None,
    };
    let (c1, p1) = split_mix_arg(args[1])?;
    let (c2, p2) = split_mix_arg(args[2])?;
    let a = MixInput {
        color: resolve_color(c1, depth + 1)?,
        pct: p1,
    };
    let b = MixInput {
        color: resolve_color(c2, depth + 1)?,
        pct: p2,
    };
    color_mix(space, hue, a, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(rgb: u32) -> ColorF {
        ColorF::from_iss(IssColor::hex(rgb))
    }

    fn close(c: IssColor, r: u8, g: u8, b: u8, a: u8) -> bool {
        c.r.abs_diff(r) <= 1 && c.g.abs_diff(g) <= 1 && c.b.abs_diff(b) <= 1 && c.a.abs_diff(a) <= 1
    }

    #[test]
    fn srgb_mix_is_linear_in_gamma_space() {
        let m = color_mix(
            MixSpace::Srgb,
            HueMethod::Shorter,
            MixInput { color: hex(0xff0000), pct: None },
            MixInput { color: hex(0x0000ff), pct: None },
        )
        .unwrap()
        .to_iss_color();
        assert!(close(m, 128, 0, 128, 255), "{m:?}");
    }

    #[test]
    fn alpha_multiplier_applies_when_percentages_sum_below_100() {
        let m = color_mix(
            MixSpace::Srgb,
            HueMethod::Shorter,
            MixInput { color: hex(0x4f46e5), pct: Some(30.0) },
            MixInput { color: hex(0xf59e0b), pct: Some(30.0) },
        )
        .unwrap()
        .to_iss_color();
        // 50/50 average of the two colors at 60% alpha.
        assert!(close(m, 162, 114, 120, 153), "{m:?}");
    }

    #[test]
    fn mixing_with_transparent_is_premultiplied() {
        let m = color_mix(
            MixSpace::Oklab,
            HueMethod::Shorter,
            MixInput { color: hex(0x10b981), pct: Some(40.0) },
            MixInput { color: ColorF::new(0.0, 0.0, 0.0, 0.0), pct: None },
        )
        .unwrap()
        .to_iss_color();
        assert!(close(m, 0x10, 0xb9, 0x81, 102), "{m:?}");
    }

    #[test]
    fn powerless_hue_takes_the_other_colors_hue() {
        // White has a powerless hue in OKLCH, so the mix keeps the chromatic color's hue.
        let m = color_mix(
            MixSpace::Oklch,
            HueMethod::Shorter,
            MixInput { color: hex(0xffffff), pct: None },
            MixInput { color: hex(0x0000ff), pct: None },
        )
        .unwrap();
        let (lch, _) = srgb_to_space([m.r, m.g, m.b], MixSpace::Oklch);
        let (blue, _) = srgb_to_space([0.0, 0.0, 1.0], MixSpace::Oklch);
        assert!((lch[2] - blue[2]).abs() < 1.0, "{lch:?} vs {blue:?}");
    }

    #[test]
    fn hue_methods_pick_the_expected_arc() {
        assert_eq!(fixup_hues(10.0, 350.0, HueMethod::Shorter), (370.0, 350.0));
        assert_eq!(fixup_hues(10.0, 350.0, HueMethod::Longer), (10.0, 350.0));
        assert_eq!(fixup_hues(350.0, 10.0, HueMethod::Increasing), (350.0, 370.0));
        assert_eq!(fixup_hues(10.0, 350.0, HueMethod::Decreasing), (370.0, 350.0));
    }

    #[test]
    fn function_literals_round_trip_reference_values() {
        // Reference values from the CSS Color 4 specification examples / Chromium.
        let hwb = parse_hwb_body("205 12% 18%").unwrap().to_iss_color();
        assert!(close(hwb, 31, 135, 209, 255), "{hwb:?}");
        let ok = parse_oklch_body("0.628 0.2577 29.23").unwrap().to_iss_color();
        assert!(close(ok, 255, 0, 0, 255), "{ok:?}");
        let lab = parse_lab_body("54.29 80.8 69.89").unwrap().to_iss_color();
        assert!(close(lab, 255, 0, 0, 255), "{lab:?}");
        let oklab = parse_oklab_body("0.62796 0.22486 0.12585").unwrap().to_iss_color();
        assert!(close(oklab, 255, 0, 0, 255), "{oklab:?}");
    }

    #[test]
    fn color_mix_body_parses_spaces_hues_and_leading_percentages() {
        let resolve = |s: &str| match s {
            "red" => Some(hex(0xff0000)),
            "blue" => Some(hex(0x0000ff)),
            _ => None,
        };
        let a = parse_color_mix_body("in srgb, red 25%, blue", resolve).unwrap().to_iss_color();
        assert!(close(a, 64, 0, 191, 255), "{a:?}");
        let b = parse_color_mix_body("in srgb, 25% red, blue", resolve).unwrap().to_iss_color();
        assert_eq!(a, b);
        assert!(parse_color_mix_body("in hsl longer hue, red, blue", resolve).is_some());
        assert!(parse_color_mix_body("in srgb longer hue, red, blue", resolve).is_none());
        assert!(parse_color_mix_body("in srgb, red 0%, blue 0%", resolve).is_none());
        assert!(parse_color_mix_body("srgb, red, blue", resolve).is_none());
    }
}
