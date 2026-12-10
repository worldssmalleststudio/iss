//! Software RGBA gradient rasterizer (linear, radial, conic, repeating, and rounded clip).

use std::f32::consts::TAU;

use iced::Color;
use iss_core::{
    BgBlendMode, BgCoord, BgImageKind, BgRepeat, BgSize, BgSizeDim, ColdBackground,
    GradientDirection, GradientInterp, RadialExtent, RadialShape, ResolvedCorners,
};

use crate::effects::rounded_rect_sdf;
use super::color_interp::{build_stop_list, eval_stops};

#[allow(clippy::too_many_arguments)]
pub(super) fn rasterize_gradient_rgba(
    cb: &ColdBackground,
    w: u32,
    h: u32,
    clip_radii: ResolvedCorners,
    origin_off_x: f32,
    origin_off_y: f32,
    origin_w: f32,
    origin_h: f32,
    current_color: Color,
    blend_base: Option<(Color, BgBlendMode)>,
    opacity: f32,
) -> Vec<u8> {
    let wf = w as f32;
    let hf = h as f32;
    let has_radii = !clip_radii.is_zero();

    // Resolve tile size from `background-size`.
    let (raw_tw, raw_th) = match cb.size() {
        None | Some(BgSize::Auto | BgSize::Cover | BgSize::Contain) => (origin_w, origin_h),
        Some(BgSize::Custom(dx, dy)) => {
            let tw = match dx {
                BgSizeDim::Auto => origin_w,
                BgSizeDim::Px(px) => px,
                BgSizeDim::Percent(p) => origin_w * (p / 100.0),
            };
            let th = match dy {
                BgSizeDim::Auto => origin_h,
                BgSizeDim::Px(px) => px,
                BgSizeDim::Percent(p) => origin_h * (p / 100.0),
            };
            (tw.max(1.0), th.max(1.0))
        }
    };

    let repeat = cb.repeat.unwrap_or(BgRepeat::Repeat);
    let (tw, th, space_gap_x, space_gap_y) = match repeat {
        BgRepeat::Round => {
            let nx = (origin_w / raw_tw).round().max(1.0);
            let ny = (origin_h / raw_th).round().max(1.0);
            (origin_w / nx, origin_h / ny, 0.0, 0.0)
        }
        BgRepeat::Space => {
            let nx = (origin_w / raw_tw).floor();
            let ny = (origin_h / raw_th).floor();
            let gx = if nx >= 2.0 {
                (origin_w - nx * raw_tw) / (nx - 1.0)
            } else {
                0.0
            };
            let gy = if ny >= 2.0 {
                (origin_h - ny * raw_th) / (ny - 1.0)
            } else {
                0.0
            };
            (raw_tw, raw_th, gx, gy)
        }
        _ => (raw_tw, raw_th, 0.0, 0.0),
    };

    // Resolve tile position (`background-position`, CSS default `0% 0%`).
    let (pos_x, pos_y) = if repeat == BgRepeat::Space {
        let nx = (origin_w / tw).floor();
        let ny = (origin_h / th).floor();
        let px = if nx >= 2.0 {
            0.0
        } else {
            cb.position_x()
                .unwrap_or(BgCoord::Percent(0.0))
                .resolve_position(origin_w, tw)
        };
        let py = if ny >= 2.0 {
            0.0
        } else {
            cb.position_y()
                .unwrap_or(BgCoord::Percent(0.0))
                .resolve_position(origin_h, th)
        };
        (px, py)
    } else {
        let px = cb
            .position_x()
            .unwrap_or(BgCoord::Percent(0.0))
            .resolve_position(origin_w, tw);
        let py = cb
            .position_y()
            .unwrap_or(BgCoord::Percent(0.0))
            .resolve_position(origin_h, th);
        (px, py)
    };

    let anchor_x = origin_off_x + pos_x;
    let anchor_y = origin_off_y + pos_y;
    let stride_x = tw + space_gap_x;
    let stride_y = th + space_gap_y;

    let (stops_arr, stop_len) = build_stop_list(cb, current_color);
    let stops = &stops_arr[..stop_len];
    let interp = cb.interp.unwrap_or(GradientInterp::Oklab);
    let kind = cb.image_kind.unwrap_or(BgImageKind::None);

    // Precompute linear / radial / conic parameters for the tile `(tw, th)`.
    let (lin_rx, lin_ry, lin_inv_2d) = match kind {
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
            (rx, ry, 1.0 / (2.0 * d).max(1e-4))
        }
        BgImageKind::LinearAngle => {
            let rad = cb.angle_deg.unwrap_or(180.0).to_radians();
            let rx = rad.sin();
            let ry = -rad.cos();
            let d = (tw * 0.5) * rx.abs() + (th * 0.5) * ry.abs();
            (rx, ry, 1.0 / (2.0 * d).max(1e-4))
        }
        _ => (0.0, 1.0, 1.0),
    };

    let grad_cx = cb
        .grad_at_x()
        .map_or(tw * 0.5, |c| c.resolve_origin(tw));
    let grad_cy = cb
        .grad_at_y()
        .map_or(th * 0.5, |c| c.resolve_origin(th));

    let (rad_inv_rx, rad_inv_ry) = if kind == BgImageKind::Radial {
        let dx_l = grad_cx.abs();
        let dx_r = (tw - grad_cx).abs();
        let dy_t = grad_cy.abs();
        let dy_b = (th - grad_cy).abs();
        let dx_min = dx_l.min(dx_r);
        let dx_max = dx_l.max(dx_r);
        let dy_min = dy_t.min(dy_b);
        let dy_max = dy_t.max(dy_b);
        let shape = cb.radial_shape.unwrap_or(RadialShape::Ellipse);
        let extent = cb.radial_extent.unwrap_or(RadialExtent::FarthestCorner);
        let (rx, ry) = match (shape, extent) {
            (RadialShape::Circle, RadialExtent::ClosestSide) => {
                let r = dx_min.min(dy_min);
                (r, r)
            }
            (RadialShape::Circle, RadialExtent::FarthestSide) => {
                let r = dx_max.max(dy_max);
                (r, r)
            }
            (RadialShape::Circle, RadialExtent::ClosestCorner) => {
                let r = (dx_min * dx_min + dy_min * dy_min).sqrt();
                (r, r)
            }
            (RadialShape::Circle, RadialExtent::FarthestCorner) => {
                let r = (dx_max * dx_max + dy_max * dy_max).sqrt();
                (r, r)
            }
            (RadialShape::Ellipse, RadialExtent::ClosestSide) => (dx_min, dy_min),
            (RadialShape::Ellipse, RadialExtent::FarthestSide) => (dx_max, dy_max),
            (RadialShape::Ellipse, RadialExtent::ClosestCorner) => {
                let s = std::f32::consts::SQRT_2;
                (dx_min * s, dy_min * s)
            }
            (RadialShape::Ellipse, RadialExtent::FarthestCorner) => {
                let s = std::f32::consts::SQRT_2;
                (dx_max * s, dy_max * s)
            }
        };
        (1.0 / rx.max(1e-4), 1.0 / ry.max(1e-4))
    } else {
        (1.0, 1.0)
    };

    let conic_from_rad = cb.angle_deg.unwrap_or(0.0).to_radians();

    // Precompute 256-entry LUT for fast, exact interpolation per pixel!
    let mut lut = [[0.0f32; 4]; 257];
    for (i, slot) in lut.iter_mut().enumerate() {
        let t = (i as f32) / 256.0;
        *slot = eval_stops(stops, t, interp);
    }

    let mut out = vec![0u8; (w * h * 4) as usize];
    let radii_arr = clip_radii.to_array();
    let max_top_r = radii_arr[0].max(radii_arr[1]) + 1.5;
    let max_bot_r = radii_arr[2].max(radii_arr[3]) + 1.5;
    let max_left_r = radii_arr[0].max(radii_arr[3]) + 1.5;
    let max_right_r = radii_arr[1].max(radii_arr[2]) + 1.5;

    // When the tile covers the entire clip box with zero wrap/gap (e.g. `origin == clip` and
    // `size == auto`), every pixel's `(rx, ry)` is strictly in `[0, tw) x [0, th)`, skipping
    // millions of `rem_euclid` calls per gradient.
    let fast_x_no_wrap =
        space_gap_x <= 0.0 && anchor_x <= 0.5 && (wf - 0.5 - anchor_x) < tw;
    let fast_y_no_wrap =
        space_gap_y <= 0.0 && anchor_y <= 0.5 && (hf - 0.5 - anchor_y) < th;

    for py in 0..h {
        let y = py as f32 + 0.5;
        let ry = y - anchor_y;
        let near_y_corner = has_radii && (y < max_top_r || y > (hf - max_bot_r));

        let ty_opt = if fast_y_no_wrap {
            Some(ry)
        } else {
            match repeat {
                BgRepeat::Repeat | BgRepeat::Round | BgRepeat::RepeatY => Some(ry.rem_euclid(th)),
                BgRepeat::NoRepeat | BgRepeat::RepeatX => {
                    if ry >= 0.0 && ry < th {
                        Some(ry)
                    } else {
                        None
                    }
                }
                BgRepeat::Space => {
                    if space_gap_y > 0.0 {
                        let m = ry.rem_euclid(stride_y);
                        (m < th).then_some(m)
                    } else if ry >= 0.0 && ry < th {
                        Some(ry)
                    } else {
                        None
                    }
                }
            }
        };

        let Some(ty) = ty_opt else {
            if let Some((bc, _)) = blend_base {
                let row_base = (py * w * 4) as usize;
                for px in 0..w {
                    let x = px as f32 + 0.5;
                    let cov = if near_y_corner && (x < max_left_r || x > (wf - max_right_r)) {
                        (0.5 - rounded_rect_sdf(x, y, wf, hf, clip_radii)).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    if cov <= 0.0 {
                        continue;
                    }
                    let off = row_base + (px * 4) as usize;
                    out[off] = (bc.r.clamp(0.0, 1.0) * 255.0).round() as u8;
                    out[off + 1] = (bc.g.clamp(0.0, 1.0) * 255.0).round() as u8;
                    out[off + 2] = (bc.b.clamp(0.0, 1.0) * 255.0).round() as u8;
                    out[off + 3] = ((bc.a * cov * opacity).clamp(0.0, 1.0) * 255.0).round() as u8;
                }
            }
            continue;
        };

        let row_base = (py * w * 4) as usize;
        for px in 0..w {
            let x = px as f32 + 0.5;
            let cov = if near_y_corner && (x < max_left_r || x > (wf - max_right_r)) {
                let d = rounded_rect_sdf(x, y, wf, hf, clip_radii);
                (0.5 - d).clamp(0.0, 1.0)
            } else {
                1.0
            };
            if cov <= 0.0 {
                continue;
            }

            let rx = x - anchor_x;
            let tx_opt = if fast_x_no_wrap {
                Some(rx)
            } else {
                match repeat {
                    BgRepeat::Repeat | BgRepeat::Round | BgRepeat::RepeatX => {
                        Some(rx.rem_euclid(tw))
                    }
                    BgRepeat::NoRepeat | BgRepeat::RepeatY => {
                        if rx >= 0.0 && rx < tw {
                            Some(rx)
                        } else {
                            None
                        }
                    }
                    BgRepeat::Space => {
                        if space_gap_x > 0.0 {
                            let m = rx.rem_euclid(stride_x);
                            (m < tw).then_some(m)
                        } else if rx >= 0.0 && rx < tw {
                            Some(rx)
                        } else {
                            None
                        }
                    }
                }
            };

            let Some(tx) = tx_opt else {
                if let Some((bc, _)) = blend_base {
                    let off = row_base + (px * 4) as usize;
                    out[off] = (bc.r.clamp(0.0, 1.0) * 255.0).round() as u8;
                    out[off + 1] = (bc.g.clamp(0.0, 1.0) * 255.0).round() as u8;
                    out[off + 2] = (bc.b.clamp(0.0, 1.0) * 255.0).round() as u8;
                    out[off + 3] = ((bc.a * cov * opacity).clamp(0.0, 1.0) * 255.0).round() as u8;
                }
                continue;
            };

            let t = match kind {
                BgImageKind::LinearDir | BgImageKind::LinearAngle => {
                    let dx = tx - tw * 0.5;
                    let dy = ty - th * 0.5;
                    0.5 + (dx * lin_rx + dy * lin_ry) * lin_inv_2d
                }
                BgImageKind::Radial => {
                    let nx = (tx - grad_cx) * rad_inv_rx;
                    let ny = (ty - grad_cy) * rad_inv_ry;
                    (nx * nx + ny * ny).sqrt()
                }
                BgImageKind::Conic => {
                    let dx = tx - grad_cx;
                    let dy = ty - grad_cy;
                    // Guard exact center against IEEE-754 `0.0_f32.atan2(-0.0) == +PI`.
                    let a = if dx == 0.0 && dy == 0.0 {
                        0.0
                    } else {
                        dx.atan2(-dy)
                    };
                    (a - conic_from_rad).rem_euclid(TAU) / TAU
                }
                _ => 0.0,
            };

            let clamped = t.clamp(0.0, 1.0);
            let scaled = clamped * 256.0;
            let idx = (scaled as usize).min(255);
            let frac = scaled - idx as f32;
            let c0 = lut[idx];
            let c1 = lut[idx + 1];
            let gr = c0[0] + (c1[0] - c0[0]) * frac;
            let gg = c0[1] + (c1[1] - c0[1]) * frac;
            let gb = c0[2] + (c1[2] - c0[2]) * frac;
            let ga = c0[3] + (c1[3] - c0[3]) * frac;

            let (r, g, b, a) = if let Some((bc, bm)) = blend_base {
                let res = crate::effects::blend_rgba(
                    crate::effects::bg_to_mix_blend(bm),
                    [bc.r, bc.g, bc.b, bc.a],
                    [gr, gg, gb, ga],
                );
                (res[0], res[1], res[2], res[3] * cov * opacity)
            } else {
                (gr, gg, gb, ga * cov * opacity)
            };

            let off = row_base + (px * 4) as usize;
            out[off] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
            out[off + 1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
            out[off + 2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
            out[off + 3] = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }

    out
}
