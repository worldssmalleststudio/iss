//! CSS Color 4 gradient stop interpolation (sRGB, linear-sRGB, Oklab, Oklch, HSL, longer/shorter hue).

use std::f32::consts::TAU;

use iced::{Color, Rectangle};
use iss_core::{BgImageKind, ColdBackground, GradientDirection, GradientInterp, IssColor};

#[inline]
fn color_to_rgba_f32(c: IssColor) -> [f32; 4] {
    [
        f32::from(c.r) / 255.0,
        f32::from(c.g) / 255.0,
        f32::from(c.b) / 255.0,
        f32::from(c.a) / 255.0,
    ]
}

pub(super) fn build_stop_list(cb: &ColdBackground) -> ([(f32, [f32; 4]); 3], usize) {
    let from_c = color_to_rgba_f32(cb.from_color().unwrap_or(IssColor::TRANSPARENT));
    let to_c = color_to_rgba_f32(cb.to_color().unwrap_or(IssColor::TRANSPARENT));
    let from_p = cb.from_pos.get().map_or(0.0, |p| (p / 100.0).clamp(0.0, 1.0));
    let to_p = cb.to_pos.get().map_or(1.0, |p| (p / 100.0).clamp(0.0, 1.0));

    let mut stops = [(0.0f32, [0.0f32; 4]); 3];
    stops[0] = (from_p, from_c);
    if let Some(vc) = cb.via_color() {
        let via_p = cb
            .via_pos
            .get()
            .map_or((from_p + to_p) * 0.5, |p| (p / 100.0).clamp(0.0, 1.0));
        stops[1] = (via_p, color_to_rgba_f32(vc));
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
    opacity: f32,
) -> Color {
    let tw = bounds.width.max(1.0);
    let th = bounds.height.max(1.0);
    let tx = (px - bounds.x).clamp(0.0, tw);
    let ty = (py - bounds.y).clamp(0.0, th);
    let (stops_arr, stop_len) = build_stop_list(cb);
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
            let rx = cx.abs().max((tw - cx).abs()).max(1e-4) * std::f32::consts::SQRT_2;
            let ry = cy.abs().max((th - cy).abs()).max(1e-4) * std::f32::consts::SQRT_2;
            let nx = (tx - cx) / rx;
            let ny = (ty - cy) / ry;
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
            let r = (c0[0] * a0 + (c1[0] * a1 - c0[0] * a0) * t) * inv_a;
            let g = (c0[1] * a0 + (c1[1] * a1 - c0[1] * a0) * t) * inv_a;
            let b = (c0[2] * a0 + (c1[2] * a1 - c0[2] * a0) * t) * inv_a;
            [r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0), a]
        }
        GradientInterp::Oklab => {
            let lab0 = srgb_to_oklab(c0[0], c0[1], c0[2]);
            let lab1 = srgb_to_oklab(c1[0], c1[1], c1[2]);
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
            let lab0 = srgb_to_oklab(c0[0], c0[1], c0[2]);
            let lab1 = srgb_to_oklab(c1[0], c1[1], c1[2]);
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
