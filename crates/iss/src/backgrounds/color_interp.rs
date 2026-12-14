//! CSS Color 4 gradient stop interpolation (sRGB, linear-sRGB, Oklab, Oklch, HSL, longer/shorter hue).

use std::f32::consts::TAU;

use iced::{Color, Rectangle};
use iss_core::values::{ConcreteGradient, ResolvedGradientKind};
use iss_core::{BgImageKind, ColdBackground, GradientDirection, GradientInterp, IssColor};

/// Exact CSS Color 4 OKLab `(L, a, b)` coordinates for all 95 out-of-sRGB-gamut official
/// Tailwind CSS v4 `theme.css` OKLCH palette swatches, sorted by their gamut-mapped 24-bit sRGB
/// hex key (`crates/iss-core/src/palette.rs`).
///
/// Zero bytes added to `IssColor`, `HotStyle`, or `IssStyle` (~1.5 KiB static `.rodata`), while
/// enabling exact CSS Color 4 unclamped OKLab / extended-sRGB gradient and transition
/// interpolation matching Chromium + Tailwind CSS v4 within `<= 1/255`.
const PALETTE_WIDE_OKLAB: &[(u32, [f32; 3])] = &[
    (0x002c22, [0.262, -0.050_569_7, 0.006_610_94]), // emerald-950
    (0x004f3b, [0.378, -0.075_569_9, 0.014_771_4]),  // emerald-900
    (0x00598a, [0.443, -0.053_681_3, -0.096_012_1]), // sky-800
    (0x005f5a, [0.437, -0.077_199_4, -0.011_146_6]), // teal-800
    (0x005f78, [0.45, -0.060_851_5, -0.059_347_2]),  // cyan-800
    (0x006045, [0.432, -0.092_532_6, 0.021_510_9]),  // emerald-800
    (0x0069a8, [0.5, -0.061_357_2, -0.119_127]),     // sky-700
    (0x007595, [0.52, -0.076_632, -0.071_781_2]),    // cyan-700
    (0x00786f, [0.511, -0.095_403_4, -0.010_686]),   // teal-700
    (0x007a55, [0.508, -0.114_299, 0.029_321_5]),    // emerald-700
    (0x008236, [0.527, -0.133_461, 0.076_839_3]),    // green-700
    (0x0084d1, [0.588, -0.074_259_3, -0.139_462]),   // sky-600
    (0x0092b8, [0.609, -0.094_042_8, -0.083_856_8]), // cyan-600
    (0x009689, [0.6, -0.117_603, -0.009_676_95]),    // teal-600
    (0x009966, [0.596, -0.138_83, 0.041_849]),       // emerald-600
    (0x00a63e, [0.627, -0.166_662, 0.099_295_6]),    // green-600
    (0x00a6f4, [0.685, -0.091_243_5, -0.142_252]),   // sky-500
    (0x00b8db, [0.715, -0.116_822, -0.082_472_6]),   // cyan-500
    (0x00bba7, [0.704, -0.139_866, -0.006_114_04]),  // teal-500
    (0x00bc7d, [0.696, -0.162_114, 0.051_176_6]),    // emerald-500
    (0x00bcff, [0.746, -0.097_044_8, -0.127_21]),    // sky-400
    (0x00c951, [0.723, -0.188_85, 0.110_891]),       // green-500
    (0x00d3f2, [0.789, -0.131_264, -0.080_533_5]),   // cyan-400
    (0x00d492, [0.765, -0.169_466, 0.051_090_6]),    // emerald-400
    (0x00d5be, [0.777, -0.151_915, -0.005_071_4]),   // teal-400
    (0x2b7fff, [0.623, -0.037_841, -0.210_628]),     // blue-500
    (0x3d6300, [0.453, -0.081_241_8, 0.093_679_1]),  // lime-800
    (0x497d00, [0.532, -0.104_214, 0.117_424]),      // lime-700
    (0x51a2ff, [0.707, -0.043_750_1, -0.159_094]),   // blue-400
    (0x5ea500, [0.648, -0.133_004, 0.149_365]),      // lime-600
    (0x615fff, [0.585, 0.028_867_7, -0.231_205]),    // indigo-500
    (0x74d4ff, [0.828, -0.070_876_4, -0.085_425_6]), // sky-300
    (0x7c86ff, [0.673, 0.021_975_3, -0.180_668]),    // indigo-400
    (0x7ccf00, [0.768, -0.152_401, 0.176_247]),      // lime-500
    (0x8200db, [0.496, 0.140_13, -0.224_919]),       // purple-700
    (0x894b00, [0.476, 0.053_683_1, 0.100_569]),     // yellow-800
    (0x8e51ff, [0.606, 0.096_544_9, -0.230_606]),    // violet-500
    (0x8ec5ff, [0.809, -0.032_772_5, -0.099_754_5]), // blue-300
    (0x973c00, [0.473, 0.094_821_9, 0.098_882_8]),   // amber-800
    (0x9ae600, [0.841, -0.149_294, 0.185_352]),      // lime-400
    (0x9f2d00, [0.47, 0.124_883, 0.095_148_9]),      // orange-800
    (0xa3004c, [0.459, 0.186_586, 0.012_442_1]),     // pink-800
    (0xa3b3ff, [0.785, 0.009_448_93, -0.114_611]),   // indigo-300
    (0xa50036, [0.455, 0.182_654, 0.044_516]),       // rose-800
    (0xa65f00, [0.554, 0.053_956_4, 0.123_749]),     // yellow-700
    (0xa684ff, [0.702, 0.073_091_2, -0.167_77]),     // violet-400
    (0xa800b7, [0.518, 0.204_549, -0.148_892]),      // fuchsia-700
    (0xad46ff, [0.627, 0.147_802, -0.219_953]),      // purple-500
    (0xbb4d00, [0.555, 0.106_942, 0.123_014]),       // amber-700
    (0xbedbff, [0.882, -0.016_135_9, -0.056_750_6]), // blue-200
    (0xc10007, [0.505, 0.188_902, 0.098_411_8]),     // red-700
    (0xc27aff, [0.714, 0.117_894, -0.165_257]),      // purple-400
    (0xc4b4ff, [0.811, 0.044_387_3, -0.101_739]),    // violet-300
    (0xc6005c, [0.525, 0.222_468, 0.015_392_6]),     // pink-700
    (0xc6d2ff, [0.87, 0.004_578_31, -0.064_838_6]),  // indigo-200
    (0xc70036, [0.514, 0.212_373, 0.064_665_6]),     // rose-700
    (0xc800de, [0.591, 0.233_68, -0.176_756]),       // fuchsia-600
    (0xca3500, [0.553, 0.152_816, 0.121_129]),       // orange-700
    (0xd08700, [0.681, 0.039_646_6, 0.157_074]),     // yellow-600
    (0xdab2ff, [0.827, 0.070_588_4, -0.095_803_3]),  // purple-300
    (0xddd6ff, [0.894, 0.022_530_6, -0.052_358_1]),  // violet-200
    (0xe0e7ff, [0.93, 0.001_653_78, -0.033_959_8]),  // indigo-100
    (0xe17100, [0.666, 0.094_011_6, 0.152_325]),     // amber-600
    (0xe60076, [0.592, 0.248_987, 0.002_537_94]),    // pink-600
    (0xe7000b, [0.577, 0.217_662, 0.112_464]),       // red-600
    (0xe9d4ff, [0.902, 0.037_653, -0.050_509_9]),    // purple-200
    (0xec003f, [0.586, 0.241_177, 0.076_436_4]),     // rose-600
    (0xed6bff, [0.74, 0.187_955, -0.146_003]),       // fuchsia-400
    (0xeef2ff, [0.962, 0.000_726_767, -0.017_985_3]), // indigo-50
    (0xefb100, [0.795, 0.012_684_6, 0.183_562]),     // yellow-500
    (0xf0f9ff, [0.977, -0.007_152_46, -0.010_855_5]), // sky-50
    (0xf4a8ff, [0.833, 0.113_374, -0.090_395_3]),    // fuchsia-300
    (0xf54a00, [0.646, 0.167_25, 0.145_984]),        // orange-600
    (0xf6cfff, [0.903, 0.057_894_1, -0.049_236_9]),  // fuchsia-200
    (0xfae8ff, [0.952, 0.027_861_5, -0.024_346_2]),  // fuchsia-100
    (0xfcc800, [0.852, -0.006_722_85, 0.198_886]),   // yellow-400
    (0xfd9a00, [0.769, 0.064_053_1, 0.176_752]),     // amber-500
    (0xff2056, [0.645, 0.235_944, 0.069_616_6]),     // rose-500
    (0xff637e, [0.712, 0.188_697, 0.045_051_3]),     // rose-400
    (0xff6467, [0.704, 0.176_821, 0.072_217]),       // red-400
    (0xff6900, [0.705, 0.143_615, 0.157_301]),       // orange-500
    (0xff8904, [0.75, 0.102_507, 0.151_596]),        // orange-400
    (0xffa1ad, [0.81, 0.114_595, 0.023_602_1]),      // rose-300
    (0xffa2a2, [0.808, 0.107_414, 0.038_187_1]),     // red-300
    (0xffb86a, [0.837, 0.051_469_8, 0.117_196]),     // orange-300
    (0xffba00, [0.828, 0.018_348, 0.188_107]),       // amber-400
    (0xffc9c9, [0.885, 0.058_852_8, 0.019_502_5]),   // red-200
    (0xffccd3, [0.892, 0.057_118_7, 0.010_072_6]),   // rose-200
    (0xffd230, [0.879, -0.004_733_5, 0.168_934]),    // amber-300
    (0xffd6a8, [0.901, 0.025_122_8, 0.071_727_6]),   // orange-200
    (0xffdf20, [0.905, -0.025_678_6, 0.180_179]),    // yellow-300
    (0xffe4e6, [0.941, 0.029_279_8, 0.006_534_08]),  // rose-100
    (0xffedd4, [0.954, 0.009_730_02, 0.036_733_2]),  // orange-100
    (0xfff7ed, [0.98, 0.004_494_96, 0.015_355_6]),   // orange-50
    (0xfffbeb, [0.987, -0.002_023_36, 0.021_906_8]), // amber-50
];

#[inline]
fn lookup_wide_oklab_f32(r: f32, g: f32, b: f32) -> Option<[f32; 3]> {
    let ru = (r.clamp(0.0, 1.0) * 255.0).round() as u32;
    let gu = (g.clamp(0.0, 1.0) * 255.0).round() as u32;
    let bu = (b.clamp(0.0, 1.0) * 255.0).round() as u32;
    let key = (ru << 16) | (gu << 8) | bu;
    PALETTE_WIDE_OKLAB
        .binary_search_by_key(&key, |&(k, _)| k)
        .ok()
        .map(|idx| PALETTE_WIDE_OKLAB[idx].1)
}

#[inline]
pub(super) fn has_wide_gamut_stop(stops: &[(f32, [f32; 4])]) -> bool {
    stops
        .iter()
        .any(|(_, c)| lookup_wide_oklab_f32(c[0], c[1], c[2]).is_some())
}

#[inline]
fn linear_to_srgb_signed(c: f32) -> f32 {
    let sign = if c < 0.0 { -1.0 } else { 1.0 };
    let a = c.abs();
    let v = if a <= 0.003_130_8 {
        12.92 * a
    } else {
        1.055 * a.powf(1.0 / 2.4) - 0.055
    };
    sign * v
}

#[inline]
fn oklab_to_extended_srgb(l_in: f32, a_in: f32, b_in: f32) -> [f32; 3] {
    let l_ = l_in + 0.396_337_78 * a_in + 0.215_803_76 * b_in;
    let m_ = l_in - 0.105_561_346 * a_in - 0.063_854_17 * b_in;
    let s_ = l_in - 0.089_484_18 * a_in - 1.291_485_5 * b_in;

    let l = l_ * l_ * l_;
    let m = m_ * m_ * m_;
    let s = s_ * s_ * s_;

    let lr = 4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s;
    let lg = -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s;
    let lb = -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s;

    [
        linear_to_srgb_signed(lr),
        linear_to_srgb_signed(lg),
        linear_to_srgb_signed(lb),
    ]
}

#[inline]
fn to_true_oklab(c: [f32; 4]) -> [f32; 3] {
    lookup_wide_oklab_f32(c[0], c[1], c[2]).unwrap_or_else(|| srgb_to_oklab(c[0], c[1], c[2]))
}

#[inline]
fn to_extended_srgb(c: [f32; 4]) -> [f32; 3] {
    match lookup_wide_oklab_f32(c[0], c[1], c[2]) {
        Some([l, a, b]) => oklab_to_extended_srgb(l, a, b),
        None => [c[0], c[1], c[2]],
    }
}

/// CSS Color 4 transition color interpolation matching Chromium for Tailwind CSS v4 `oklch(...)`
/// palette colors (premultiplied OKLab when either endpoint is an out-of-gamut OKLCH palette
/// swatch, otherwise premultiplied sRGB).
pub(crate) fn lerp_color_css4(a: IssColor, b: IssColor, t: f32) -> IssColor {
    let t = t.clamp(0.0, 1.0);
    let c0 = color_to_rgba_f32(a);
    let c1 = color_to_rgba_f32(b);
    let use_oklab = lookup_wide_oklab_f32(c0[0], c0[1], c0[2]).is_some()
        || lookup_wide_oklab_f32(c1[0], c1[1], c1[2]).is_some();
    let interp = if use_oklab {
        GradientInterp::Oklab
    } else {
        GradientInterp::Srgb
    };
    let out = interpolate_color(c0, c1, t, interp);
    IssColor::rgba(
        (out[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        (out[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        (out[2].clamp(0.0, 1.0) * 255.0).round() as u8,
        (out[3].clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

#[inline]
fn color_to_rgba_f32(c: IssColor) -> [f32; 4] {
    [
        f32::from(c.r) / 255.0,
        f32::from(c.g) / 255.0,
        f32::from(c.b) / 255.0,
        f32::from(c.a) / 255.0,
    ]
}

#[inline]
fn iced_color_to_rgba_f32(c: Color) -> [f32; 4] {
    [c.r, c.g, c.b, c.a]
}

pub(super) fn build_stop_list(
    cb: &ColdBackground,
    current_color: Color,
) -> ([(f32, [f32; 4]); 3], usize) {
    let cur = iced_color_to_rgba_f32(current_color);
    let from_c = if let Some(fc) = cb.from_color() {
        color_to_rgba_f32(fc)
    } else if cb.from_color_keyword().is_some() {
        cur
    } else {
        color_to_rgba_f32(IssColor::TRANSPARENT)
    };
    let to_c = if let Some(tc) = cb.to_color() {
        color_to_rgba_f32(tc)
    } else if cb.to_color_keyword().is_some() {
        cur
    } else {
        color_to_rgba_f32(IssColor::TRANSPARENT)
    };
    let from_p = cb.from_pos.get().map_or(0.0, |p| (p / 100.0).clamp(0.0, 1.0));
    let to_p = cb.to_pos.get().map_or(1.0, |p| (p / 100.0).clamp(0.0, 1.0));

    let mut stops = [(0.0f32, [0.0f32; 4]); 3];
    stops[0] = (from_p, from_c);
    let via_rgba = if let Some(vc) = cb.via_color() {
        Some(color_to_rgba_f32(vc))
    } else if cb.via_color_keyword().is_some() {
        Some(cur)
    } else {
        None
    };
    if let Some(vc) = via_rgba {
        let via_p = cb
            .via_pos
            .get()
            .map_or((from_p + to_p) * 0.5, |p| (p / 100.0).clamp(0.0, 1.0));
        stops[1] = (via_p, vc);
        stops[2] = (to_p, to_c);
        (stops, 3)
    } else {
        stops[1] = (to_p, to_c);
        (stops, 2)
    }
}

/// Evaluates the exact CSS gradient color at point `(px, py)` inside `bounds` with zero heap
/// allocations. Used by `ExtendedText` to render `bg-clip-text` gradient text.
pub(crate) fn sample_bg_gradient_color(
    cb: &ColdBackground,
    bounds: Rectangle,
    px: f32,
    py: f32,
    current_color: Color,
    opacity: f32,
) -> Color {
    let tw = bounds.width.max(1.0);
    let th = bounds.height.max(1.0);
    let tx = (px - bounds.x).clamp(0.0, tw);
    let ty = (py - bounds.y).clamp(0.0, th);
    let (stops_arr, stop_len) = build_stop_list(cb, current_color);
    let stops = &stops_arr[..stop_len];
    let interp = cb.interp.unwrap_or(GradientInterp::Oklab);
    let kind = cb.image_kind.unwrap_or(BgImageKind::None);

    let t = match kind {
        BgImageKind::LinearDir => {
            let (rx, ry) = match cb.linear_dir.unwrap_or(GradientDirection::ToB) {
                GradientDirection::ToT => (0.0f32, -1.0f32),
                GradientDirection::ToB => (0.0, 1.0),
                GradientDirection::ToR => (1.0, 0.0),
                GradientDirection::ToL => (-1.0, 0.0),
                GradientDirection::ToTr => {
                    let l = (tw * tw + th * th).sqrt().max(1e-4);
                    (th / l, -tw / l)
                }
                GradientDirection::ToBr => {
                    let l = (tw * tw + th * th).sqrt().max(1e-4);
                    (th / l, tw / l)
                }
                GradientDirection::ToBl => {
                    let l = (tw * tw + th * th).sqrt().max(1e-4);
                    (-th / l, tw / l)
                }
                GradientDirection::ToTl => {
                    let l = (tw * tw + th * th).sqrt().max(1e-4);
                    (-th / l, -tw / l)
                }
            };
            let d = (tw * 0.5) * rx.abs() + (th * 0.5) * ry.abs();
            let inv_2d = 1.0 / (2.0 * d).max(1e-4);
            0.5 + ((tx - tw * 0.5) * rx + (ty - th * 0.5) * ry) * inv_2d
        }
        BgImageKind::LinearAngle => {
            let rad = cb.angle_deg.unwrap_or(180.0).to_radians();
            let rx = rad.sin();
            let ry = -rad.cos();
            let d = (tw * 0.5) * rx.abs() + (th * 0.5) * ry.abs();
            let inv_2d = 1.0 / (2.0 * d).max(1e-4);
            0.5 + ((tx - tw * 0.5) * rx + (ty - th * 0.5) * ry) * inv_2d
        }
        BgImageKind::Radial => {
            let cx = cb.grad_at_x().map_or(tw * 0.5, |c| c.resolve_origin(tw));
            let cy = cb.grad_at_y().map_or(th * 0.5, |c| c.resolve_origin(th));
            let dx_min = cx.abs().min((tw - cx).abs()).max(1e-4);
            let dx_max = cx.abs().max((tw - cx).abs()).max(1e-4);
            let dy_min = cy.abs().min((th - cy).abs()).max(1e-4);
            let dy_max = cy.abs().max((th - cy).abs()).max(1e-4);
            let shape = cb.radial_shape.unwrap_or(iss_core::RadialShape::Ellipse);
            let extent = cb
                .radial_extent
                .unwrap_or(iss_core::RadialExtent::FarthestCorner);
            let (rx, ry) = match (shape, extent) {
                (iss_core::RadialShape::Circle, iss_core::RadialExtent::ClosestSide) => {
                    let r = dx_min.min(dy_min);
                    (r, r)
                }
                (iss_core::RadialShape::Circle, iss_core::RadialExtent::FarthestSide) => {
                    let r = dx_max.max(dy_max);
                    (r, r)
                }
                (iss_core::RadialShape::Circle, iss_core::RadialExtent::ClosestCorner) => {
                    let r = (dx_min * dx_min + dy_min * dy_min).sqrt();
                    (r, r)
                }
                (iss_core::RadialShape::Circle, iss_core::RadialExtent::FarthestCorner) => {
                    let r = (dx_max * dx_max + dy_max * dy_max).sqrt();
                    (r, r)
                }
                (iss_core::RadialShape::Ellipse, iss_core::RadialExtent::ClosestSide) => {
                    (dx_min, dy_min)
                }
                (iss_core::RadialShape::Ellipse, iss_core::RadialExtent::FarthestSide) => {
                    (dx_max, dy_max)
                }
                (iss_core::RadialShape::Ellipse, iss_core::RadialExtent::ClosestCorner) => {
                    let s = std::f32::consts::SQRT_2;
                    (dx_min * s, dy_min * s)
                }
                (iss_core::RadialShape::Ellipse, iss_core::RadialExtent::FarthestCorner) => {
                    let s = std::f32::consts::SQRT_2;
                    (dx_max * s, dy_max * s)
                }
            };
            let nx = (tx - cx) / rx.max(1e-4);
            let ny = (ty - cy) / ry.max(1e-4);
            (nx * nx + ny * ny).sqrt()
        }
        BgImageKind::Conic => {
            let cx = cb.grad_at_x().map_or(tw * 0.5, |c| c.resolve_origin(tw));
            let cy = cb.grad_at_y().map_or(th * 0.5, |c| c.resolve_origin(th));
            let dx = tx - cx;
            let dy = ty - cy;
            let a = if dx == 0.0 && dy == 0.0 { 0.0 } else { dx.atan2(-dy) };
            let from_rad = cb.angle_deg.unwrap_or(0.0).to_radians();
            (a - from_rad).rem_euclid(TAU) / TAU
        }
        _ => 0.0,
    };

    let rgba = eval_stops(stops, t.clamp(0.0, 1.0), interp);
    Color::from_rgba(rgba[0], rgba[1], rgba[2], (rgba[3] * opacity).clamp(0.0, 1.0))
}

pub(super) fn eval_stops(stops: &[(f32, [f32; 4])], t: f32, interp: GradientInterp) -> [f32; 4] {
    if stops.is_empty() {
        return [0.0; 4];
    }
    if t <= stops[0].0 {
        return stops[0].1;
    }
    let last = stops.len() - 1;
    if t >= stops[last].0 {
        return stops[last].1;
    }
    for i in 0..last {
        let (p0, c0) = stops[i];
        let (p1, c1) = stops[i + 1];
        if t <= p1 {
            let span = (p1 - p0).max(1e-6);
            let local_t = ((t - p0) / span).clamp(0.0, 1.0);
            return interpolate_color(c0, c1, local_t, interp);
        }
    }
    stops[last].1
}

// --- Exact CSS Color 4 Color Space Conversions (sRGB / OKLab / OKLCH / HSL) ---

#[inline]
fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
fn linear_to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Björn Ottosson's exact sRGB -> OKLab transform (matches Chromium/Skia `in oklab`).
#[inline]
fn srgb_to_oklab(r: f32, g: f32, b: f32) -> [f32; 3] {
    let lr = srgb_to_linear(r);
    let lg = srgb_to_linear(g);
    let lb = srgb_to_linear(b);

    let l = (0.412_221_46 * lr + 0.536_332_55 * lg + 0.051_445_995 * lb).cbrt();
    let m = (0.211_903_5 * lr + 0.680_699_5 * lg + 0.107_396_96 * lb).cbrt();
    let s = (0.088_302_46 * lr + 0.281_718_85 * lg + 0.629_978_7 * lb).cbrt();

    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

#[inline]
fn oklab_to_srgb(l_in: f32, a_in: f32, b_in: f32) -> [f32; 3] {
    let l_ = l_in + 0.396_337_78 * a_in + 0.215_803_76 * b_in;
    let m_ = l_in - 0.105_561_346 * a_in - 0.063_854_17 * b_in;
    let s_ = l_in - 0.089_484_18 * a_in - 1.291_485_5 * b_in;

    let l = l_ * l_ * l_;
    let m = m_ * m_ * m_;
    let s = s_ * s_ * s_;

    let lr = 4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s;
    let lg = -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s;
    let lb = -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s;

    [linear_to_srgb(lr), linear_to_srgb(lg), linear_to_srgb(lb)]
}

fn srgb_to_hsl(r: f32, g: f32, b: f32) -> [f32; 3] {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) * 0.5;
    let d = max - min;
    if d < 1e-6 {
        return [0.0, 0.0, l];
    }
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let mut h = if (max - r).abs() < 1e-6 {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if (max - g).abs() < 1e-6 {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    h *= 60.0;
    [h, s, l]
}

fn hsl_to_srgb(h: f32, s: f32, l: f32) -> [f32; 3] {
    let h = h.rem_euclid(360.0);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c * 0.5;
    let (r1, g1, b1) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    [
        (r1 + m).clamp(0.0, 1.0),
        (g1 + m).clamp(0.0, 1.0),
        (b1 + m).clamp(0.0, 1.0),
    ]
}

#[derive(Clone, Copy)]
enum HueMode {
    Shorter,
    Longer,
    Increasing,
    Decreasing,
}

#[inline]
fn lerp_hue(h0: f32, h1: f32, t: f32, mode: HueMode, period: f32) -> f32 {
    let mut d = (h1 - h0).rem_euclid(period);
    match mode {
        HueMode::Shorter => {
            if d > period * 0.5 {
                d -= period;
            }
        }
        HueMode::Longer => {
            if d > 0.0 && d < period * 0.5 {
                d -= period;
            } else if d == 0.0 {
                d = period;
            }
        }
        HueMode::Increasing => {
            // `d` is already in `[0, period)` -> monotonically increasing hue.
        }
        HueMode::Decreasing => {
            if d > 0.0 {
                d -= period;
            }
        }
    }
    (h0 + d * t).rem_euclid(period)
}

fn interpolate_color(c0: [f32; 4], c1: [f32; 4], t: f32, interp: GradientInterp) -> [f32; 4] {
    let a0 = c0[3];
    let a1 = c1[3];
    let a = a0 + (a1 - a0) * t;
    if a <= 1e-6 {
        return [0.0, 0.0, 0.0, 0.0];
    }
    let inv_a = 1.0 / a;

    match interp {
        GradientInterp::Srgb => {
            let s0 = to_extended_srgb(c0);
            let s1 = to_extended_srgb(c1);
            let r = (s0[0] * a0 + (s1[0] * a1 - s0[0] * a0) * t) * inv_a;
            let g = (s0[1] * a0 + (s1[1] * a1 - s0[1] * a0) * t) * inv_a;
            let b = (s0[2] * a0 + (s1[2] * a1 - s0[2] * a0) * t) * inv_a;
            [r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0), a]
        }
        GradientInterp::Oklab => {
            let lab0 = to_true_oklab(c0);
            let lab1 = to_true_oklab(c1);
            let l = (lab0[0] * a0 + (lab1[0] * a1 - lab0[0] * a0) * t) * inv_a;
            let oa = (lab0[1] * a0 + (lab1[1] * a1 - lab0[1] * a0) * t) * inv_a;
            let ob = (lab0[2] * a0 + (lab1[2] * a1 - lab0[2] * a0) * t) * inv_a;
            let rgb = oklab_to_srgb(l, oa, ob);
            [rgb[0], rgb[1], rgb[2], a]
        }
        GradientInterp::Oklch
        | GradientInterp::OklchShorter
        | GradientInterp::OklchLonger
        | GradientInterp::OklchIncreasing
        | GradientInterp::OklchDecreasing => {
            let lab0 = to_true_oklab(c0);
            let lab1 = to_true_oklab(c1);
            let ch0 = (lab0[1] * lab0[1] + lab0[2] * lab0[2]).sqrt();
            let ch1 = (lab1[1] * lab1[1] + lab1[2] * lab1[2]).sqrt();
            let h0 = lab0[2].atan2(lab0[1]).rem_euclid(TAU);
            let h1 = lab1[2].atan2(lab1[1]).rem_euclid(TAU);
            let mode = match interp {
                GradientInterp::OklchLonger => HueMode::Longer,
                GradientInterp::OklchIncreasing => HueMode::Increasing,
                GradientInterp::OklchDecreasing => HueMode::Decreasing,
                _ => HueMode::Shorter,
            };
            let h = if ch0 < 1e-4 {
                h1
            } else if ch1 < 1e-4 {
                h0
            } else {
                lerp_hue(h0, h1, t, mode, TAU)
            };
            let l = (lab0[0] * a0 + (lab1[0] * a1 - lab0[0] * a0) * t) * inv_a;
            let ch = (ch0 * a0 + (ch1 * a1 - ch0 * a0) * t) * inv_a;
            let rgb = oklab_to_srgb(l, ch * h.cos(), ch * h.sin());
            [rgb[0], rgb[1], rgb[2], a]
        }
        GradientInterp::Hsl
        | GradientInterp::HslShorter
        | GradientInterp::HslLonger
        | GradientInterp::HslIncreasing
        | GradientInterp::HslDecreasing => {
            let hsl0 = srgb_to_hsl(c0[0], c0[1], c0[2]);
            let hsl1 = srgb_to_hsl(c1[0], c1[1], c1[2]);
            let mode = match interp {
                GradientInterp::HslLonger => HueMode::Longer,
                GradientInterp::HslIncreasing => HueMode::Increasing,
                GradientInterp::HslDecreasing => HueMode::Decreasing,
                _ => HueMode::Shorter,
            };
            let h = if hsl0[1] < 1e-4 {
                hsl1[0]
            } else if hsl1[1] < 1e-4 {
                hsl0[0]
            } else {
                lerp_hue(hsl0[0], hsl1[0], t, mode, 360.0)
            };
            let s = (hsl0[1] * a0 + (hsl1[1] * a1 - hsl0[1] * a0) * t) * inv_a;
            let l = (hsl0[2] * a0 + (hsl1[2] * a1 - hsl0[2] * a0) * t) * inv_a;
            let rgb = hsl_to_srgb(h, s, l);
            [rgb[0], rgb[1], rgb[2], a]
        }
    }
}

/// Applies a CSS Images 4 color transition midpoint hint ratio in `[0.0, 1.0]` to segment fraction `u`.
#[inline]
pub(crate) fn apply_color_hint(u: f32, hint_ratio: f32) -> f32 {
    if (hint_ratio - 0.5).abs() <= 1e-4 {
        return u;
    }
    if hint_ratio <= 1e-5 {
        return 1.0;
    }
    if hint_ratio >= 1.0 - 1e-5 {
        return 0.0;
    }
    if u <= 0.0 {
        return 0.0;
    }
    if u >= 1.0 {
        return 1.0;
    }
    let exp = std::f32::consts::LN_2 / (-hint_ratio.ln());
    u.powf(exp).clamp(0.0, 1.0)
}

/// Evaluates the normalized gradient coordinate `t` at tile-local pixel `(tx, ty)`.
#[inline]
pub(crate) fn eval_concrete_gradient_t(grad: &ConcreteGradient, tx: f32, ty: f32) -> f32 {
    match grad.kind {
        ResolvedGradientKind::Linear { p0, p1 } => {
            let vx = p1[0] - p0[0];
            let vy = p1[1] - p0[1];
            let denom = (vx * vx + vy * vy).max(1e-6);
            ((tx - p0[0]) * vx + (ty - p0[1]) * vy) / denom
        }
        ResolvedGradientKind::Radial { center, rx, ry } => {
            let nx = (tx - center[0]) / rx.max(1e-4);
            let ny = (ty - center[1]) / ry.max(1e-4);
            (nx * nx + ny * ny).sqrt()
        }
        ResolvedGradientKind::Conic {
            center,
            from_angle_rad,
        } => {
            let dx = tx - center[0];
            let dy = ty - center[1];
            let a = if dx == 0.0 && dy == 0.0 {
                0.0
            } else {
                dx.atan2(-dy)
            };
            (a - from_angle_rad).rem_euclid(TAU) / TAU
        }
    }
}

/// Evaluates a [`ConcreteGradient`]'s arbitrary N stops (including repeating wrap, hard stops,
/// and transition midpoint hints) at normalized coordinate `t`.
pub(crate) fn eval_concrete_gradient_stops(grad: &ConcreteGradient, t_in: f32) -> [f32; 4] {
    let stops = grad.stops.as_slice();
    if stops.is_empty() {
        return [0.0; 4];
    }
    let t = if grad.repeating && grad.repeat_span > 1e-6 {
        grad.repeat_start + (t_in - grad.repeat_start).rem_euclid(grad.repeat_span)
    } else {
        t_in
    };
    if t <= stops[0].t {
        return color_to_rgba_f32(stops[0].color);
    }
    let last = stops.len() - 1;
    if t >= stops[last].t {
        return color_to_rgba_f32(stops[last].color);
    }
    for i in 0..last {
        let p0 = stops[i].t;
        let p1 = stops[i + 1].t;
        if t < p1 || (i + 1 == last && t <= p1) {
            let span = p1 - p0;
            if span <= 1e-6 {
                return color_to_rgba_f32(stops[i + 1].color);
            }
            let raw_u = ((t - p0) / span).clamp(0.0, 1.0);
            let u = apply_color_hint(raw_u, stops[i].hint_ratio);
            return interpolate_color(
                color_to_rgba_f32(stops[i].color),
                color_to_rgba_f32(stops[i + 1].color),
                u,
                grad.interp,
            );
        }
    }
    color_to_rgba_f32(stops[last].color)
}

/// Evaluates a [`ConcreteGradient`] directly at tile-local pixel `(tx, ty)`.
#[inline]
pub(crate) fn eval_concrete_gradient_at(grad: &ConcreteGradient, tx: f32, ty: f32) -> [f32; 4] {
    let t = eval_concrete_gradient_t(grad, tx, ty);
    eval_concrete_gradient_stops(grad, t)
}

/// Maps `GradientInterp` to the WGSL `interp_space` opcode used by `GRADIENT_WGSL`.
#[cfg(feature = "wgpu")]
#[inline]
pub(crate) fn gpu_interp_code(interp: GradientInterp) -> u32 {
    match interp {
        GradientInterp::Srgb => 0,
        GradientInterp::Oklab => 1,
        GradientInterp::Oklch | GradientInterp::OklchShorter => 2,
        GradientInterp::OklchLonger => 3,
        GradientInterp::OklchIncreasing => 4,
        GradientInterp::OklchDecreasing => 5,
        GradientInterp::Hsl | GradientInterp::HslShorter => 6,
        GradientInterp::HslLonger => 7,
        GradientInterp::HslIncreasing => 8,
        GradientInterp::HslDecreasing => 9,
    }
}

/// Pre-converts a gradient stop color into the exact interpolation coordinate space expected by
/// `GRADIENT_WGSL`, preserving wide-gamut Tailwind v4 OKLab coordinates via `PALETTE_WIDE_OKLAB`.
#[cfg(feature = "wgpu")]
#[inline]
pub(crate) fn prepare_gpu_stop_color(c: IssColor, interp: GradientInterp) -> [f32; 4] {
    let rgba = color_to_rgba_f32(c);
    let a = rgba[3];
    match interp {
        GradientInterp::Srgb => {
            let s = to_extended_srgb(rgba);
            [s[0], s[1], s[2], a]
        }
        GradientInterp::Oklab => {
            let lab = to_true_oklab(rgba);
            [lab[0], lab[1], lab[2], a]
        }
        GradientInterp::Oklch
        | GradientInterp::OklchShorter
        | GradientInterp::OklchLonger
        | GradientInterp::OklchIncreasing
        | GradientInterp::OklchDecreasing => {
            let lab = to_true_oklab(rgba);
            let ch = (lab[1] * lab[1] + lab[2] * lab[2]).sqrt();
            let h = lab[2].atan2(lab[1]).rem_euclid(TAU);
            [lab[0], ch, h, a]
        }
        GradientInterp::Hsl
        | GradientInterp::HslShorter
        | GradientInterp::HslLonger
        | GradientInterp::HslIncreasing
        | GradientInterp::HslDecreasing => {
            let hsl = srgb_to_hsl(rgba[0], rgba[1], rgba[2]);
            [hsl[0], hsl[1], hsl[2], a]
        }
    }
}
