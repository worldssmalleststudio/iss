//! Dashed and dotted border rendering (straight runs, rounded corner arcs, and raster cache).

use std::f32::consts::{FRAC_PI_2, PI};

use iced::advanced::image as adv_image;
use iced::advanced::renderer;
use iced::border::{Border, Radius};
use iced::widget::image as widget_image;
use iced::{Background, Color, Rectangle, Shadow};
use iss_core::ResolvedCorners;

use super::{blink_dash_and_gap, uniform_color, uniform_width};

const MAX_BORDER_CACHE_ENTRIES: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq)]
struct BorderRasterKey {
    w: u32,
    h: u32,
    scale_q: u32,
    bw_bits: u32,
    radii_bits: [u32; 4],
    rgba: [u8; 4],
    is_dotted: bool,
}

pub(crate) struct CachedBorderEntry {
    key: BorderRasterKey,
    handle: widget_image::Handle,
}

#[inline]
pub(super) fn draw_h_dash_run<Renderer: iced::advanced::Renderer>(
    renderer: &mut Renderer,
    x0: f32,
    x1: f32,
    y: f32,
    thickness: f32,
    color: Color,
    is_dotted: bool,
) {
    let len = x1 - x0;
    if len <= 0.0 || thickness <= 0.0 || color.a <= 0.0 {
        return;
    }
    if is_dotted {
        let dot = thickness;
        let step = (dot * 2.0).max(2.0);
        let r = if dot > 2.5 { Radius::from(dot * 0.5) } else { Radius::from(0.0) };
        let count = ((len + dot) / step).floor().max(1.0) as usize;
        let actual_step = if count > 1 {
            (len - dot) / (count - 1) as f32
        } else {
            step
        };
        for i in 0..count {
            let cx = (x0 + i as f32 * actual_step).round();
            let dw = dot.min(x1 - cx).max(0.0);
            if dw <= 0.0 {
                break;
            }
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle { x: cx, y: y.round(), width: dw, height: dot },
                    border: Border { color: Color::TRANSPARENT, width: 0.0, radius: r },
                    shadow: Shadow::default(),
                    snap: false,
                },
                Background::Color(color),
            );
        }
    } else {
        let (target_dash, target_gap) = blink_dash_and_gap(thickness);
        let period = target_dash + target_gap;
        let count = ((len + target_gap) / period).round().max(1.0) as usize;
        if count == 1 {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle { x: x0.round(), y: y.round(), width: len.round(), height: thickness },
                    border: Border::default(),
                    shadow: Shadow::default(),
                    snap: false,
                },
                Background::Color(color),
            );
            return;
        }
        let gap = target_gap.min(len / (count as f32 * 2.0));
        let dash = ((len - gap * (count - 1) as f32) / count as f32).max(1.0);
        for i in 0..count {
            let cx = (x0 + i as f32 * (dash + gap)).round();
            let dw = dash.round().max(1.0).min((x1 - cx).max(0.0));
            if dw <= 0.0 {
                break;
            }
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle { x: cx, y: y.round(), width: dw, height: thickness },
                    border: Border::default(),
                    shadow: Shadow::default(),
                    snap: false,
                },
                Background::Color(color),
            );
        }
    }
}

#[inline]
pub(super) fn draw_v_dash_run<Renderer: iced::advanced::Renderer>(
    renderer: &mut Renderer,
    x: f32,
    y0: f32,
    y1: f32,
    thickness: f32,
    color: Color,
    is_dotted: bool,
) {
    let len = y1 - y0;
    if len <= 0.0 || thickness <= 0.0 || color.a <= 0.0 {
        return;
    }
    if is_dotted {
        let dot = thickness;
        let step = (dot * 2.0).max(2.0);
        let r = if dot > 2.5 { Radius::from(dot * 0.5) } else { Radius::from(0.0) };
        let count = ((len + dot) / step).floor().max(1.0) as usize;
        let actual_step = if count > 1 {
            (len - dot) / (count - 1) as f32
        } else {
            step
        };
        for i in 0..count {
            let cy = (y0 + i as f32 * actual_step).round();
            let dh = dot.min(y1 - cy).max(0.0);
            if dh <= 0.0 {
                break;
            }
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle { x: x.round(), y: cy, width: dot, height: dh },
                    border: Border { color: Color::TRANSPARENT, width: 0.0, radius: r },
                    shadow: Shadow::default(),
                    snap: false,
                },
                Background::Color(color),
            );
        }
    } else {
        let (target_dash, target_gap) = blink_dash_and_gap(thickness);
        let period = target_dash + target_gap;
        let count = ((len + target_gap) / period).round().max(1.0) as usize;
        if count == 1 {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle { x: x.round(), y: y0.round(), width: thickness, height: len.round() },
                    border: Border::default(),
                    shadow: Shadow::default(),
                    snap: false,
                },
                Background::Color(color),
            );
            return;
        }
        let gap = target_gap.min(len / (count as f32 * 2.0));
        let dash = ((len - gap * (count - 1) as f32) / count as f32).max(1.0);
        for i in 0..count {
            let cy = (y0 + i as f32 * (dash + gap)).round();
            let dh = dash.round().max(1.0).min((y1 - cy).max(0.0));
            if dh <= 0.0 {
                break;
            }
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle { x: x.round(), y: cy, width: thickness, height: dh },
                    border: Border::default(),
                    shadow: Shadow::default(),
                    snap: false,
                },
                Background::Color(color),
            );
        }
    }
}

/// Draws a dashed or dotted quarter-circle corner arc centered at `(cx, cy)` with centerline radius `r_mid`.
#[allow(clippy::too_many_arguments)]
fn draw_corner_arc_pattern<Renderer: iced::advanced::Renderer>(
    renderer: &mut Renderer,
    cx: f32,
    cy: f32,
    r_mid: f32,
    start_angle: f32,
    thickness: f32,
    color: Color,
    is_dotted: bool,
) {
    if r_mid <= 0.0 || thickness <= 0.0 || color.a <= 0.0 {
        return;
    }
    let arc_len = FRAC_PI_2 * r_mid;
    let stamp_r = if thickness > 2.5 {
        Radius::from(thickness * 0.5)
    } else {
        Radius::from(0.0)
    };
    let half_w = thickness * 0.5;

    if is_dotted {
        let step = (thickness * 2.0).max(2.0);
        let count = (arc_len / step).round().max(1.0) as usize;
        for i in 0..=count {
            let frac = i as f32 / count as f32;
            let ang = start_angle + frac * FRAC_PI_2;
            let px = (cx + r_mid * ang.cos() - half_w).round();
            let py = (cy + r_mid * ang.sin() - half_w).round();
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle { x: px, y: py, width: thickness, height: thickness },
                    border: Border { color: Color::TRANSPARENT, width: 0.0, radius: stamp_r },
                    shadow: Shadow::default(),
                    snap: false,
                },
                Background::Color(color),
            );
        }
    } else {
        let (dash, gap) = blink_dash_and_gap(thickness);
        let period = dash + gap;
        let sample_step = (thickness * 0.45).clamp(0.5, 1.5);
        let total_samples = (arc_len / sample_step).ceil().max(1.0) as usize;
        for i in 0..=total_samples {
            let s = (i as f32 / total_samples as f32) * arc_len;
            if (s % period) <= dash {
                let ang = start_angle + (s / arc_len) * FRAC_PI_2;
                let px = (cx + r_mid * ang.cos() - half_w).round();
                let py = (cy + r_mid * ang.sin() - half_w).round();
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle { x: px, y: py, width: thickness, height: thickness },
                        border: Border { color: Color::TRANSPARENT, width: 0.0, radius: stamp_r },
                        shadow: Shadow::default(),
                        snap: false,
                    },
                    Background::Color(color),
                );
            }
        }
    }
}

pub(super) fn draw_dashed_borders<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    widths: [f32; 4],
    colors: [Color; 4],
    eff_radius: ResolvedCorners,
) where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle>,
{
    draw_patterned_borders(renderer, bounds, widths, colors, eff_radius, false);
}

pub(super) fn draw_dotted_borders<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    widths: [f32; 4],
    colors: [Color; 4],
    eff_radius: ResolvedCorners,
) where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle>,
{
    draw_patterned_borders(renderer, bounds, widths, colors, eff_radius, true);
}

#[inline]
fn sdf_rrect(px: f32, py: f32, w: f32, h: f32, radii: ResolvedCorners) -> f32 {
    let hw = w * 0.5;
    let hh = h * 0.5;
    let dx = px - hw;
    let dy = py - hh;
    let r = if dx < 0.0 {
        if dy < 0.0 { radii.top_left() } else { radii.bottom_left() }
    } else if dy < 0.0 {
        radii.top_right()
    } else {
        radii.bottom_right()
    };
    let r = r.min(hw).min(hh).max(0.0);
    let qx = dx.abs() - (hw - r);
    let qy = dy.abs() - (hh - r);
    let outside = (qx.max(0.0) * qx.max(0.0) + qy.max(0.0) * qy.max(0.0)).sqrt();
    let inside = qx.max(qy).min(0.0);
    outside + inside - r
}

const MAX_RASTER_DIM: u32 = 4096;

fn get_or_rasterize_patterned_border(
    log_w: f32,
    log_h: f32,
    bw_log: f32,
    radii_log: ResolvedCorners,
    color: Color,
    is_dotted: bool,
    scale: f32,
) -> Option<widget_image::Handle> {
    let s = scale.clamp(1.0, 3.0);
    let scale_q = (s * 64.0).round() as u32;
    let w = (log_w * s).round().clamp(1.0, MAX_RASTER_DIM as f32) as u32;
    let h = (log_h * s).round().clamp(1.0, MAX_RASTER_DIM as f32) as u32;
    let wf = w as f32;
    let hf = h as f32;
    if !bw_log.is_finite() || bw_log <= 0.0 {
        return None;
    }
    let bw = (bw_log * s).min(wf.max(hf));
    let radii = radii_log.scale(s);
    let rgba = [
        (color.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (color.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (color.b.clamp(0.0, 1.0) * 255.0).round() as u8,
        (color.a.clamp(0.0, 1.0) * 255.0).round() as u8,
    ];
    let key = BorderRasterKey {
        w,
        h,
        scale_q,
        bw_bits: (bw_log * 16.0).round().to_bits(),
        radii_bits: radii.to_array().map(|r| (r * 16.0).round().to_bits()),
        rgba,
        is_dotted,
    };

    if let Some(hit) = crate::frame_context::FrameContext::with(|ctx| {
        let mut cache = ctx.border_raster_cache.borrow_mut();
        if let Some(pos) = cache.iter().position(|e| e.key == key) {
            let last = cache.len() - 1;
            if pos != last {
                cache[pos..].rotate_left(1);
            }
            return Some(cache[last].handle.clone());
        }
        None
    }) {
        return Some(hit);
    }

    let max_r = (wf.min(hf) * 0.5).max(0.0);
    let outer_radii = ResolvedCorners::from_px(radii.to_array().map(|r| r.min(max_r)));
    let [tl, tr, br_r, bl_r] = outer_radii.to_array();
    let inner_radii = outer_radii.inset(bw);

    // Centerline corner radii (for exact continuous perimeter arc length matching Skia SkDashPathEffect)
    let r_tl = (tl - bw * 0.5).max(0.0);
    let r_tr = (tr - bw * 0.5).max(0.0);
    let r_br = (br_r - bw * 0.5).max(0.0);
    let r_bl = (bl_r - bw * 0.5).max(0.0);

    let len_t = (wf - tl - tr).max(0.0);
    let arc_tr = FRAC_PI_2 * r_tr;
    let len_r = (hf - tr - br_r).max(0.0);
    let arc_br = FRAC_PI_2 * r_br;
    let len_b = (wf - br_r - bl_r).max(0.0);
    let arc_bl = FRAC_PI_2 * r_bl;
    let len_l = (hf - bl_r - tl).max(0.0);
    let arc_tl = FRAC_PI_2 * r_tl;

    let s1 = len_t;
    let s2 = s1 + arc_tr;
    let s3 = s2 + len_r;
    let s4 = s3 + arc_br;
    let s5 = s4 + len_b;
    let s6 = s5 + arc_bl;
    let s7 = s6 + len_l;
    let perim = (s7 + arc_tl).max(1.0);

    let (period, on_len) = if is_dotted {
        let dot = bw.max(s);
        (dot * 2.0, dot)
    } else {
        let (raw_dash_log, raw_gap_log) = blink_dash_and_gap(bw_log);
        let raw_dash = raw_dash_log * s;
        let raw_gap = raw_gap_log * s;
        if bw_log < 3.0 {
            // Blink uses exact unscaled 3w/2w periods on 1px/2px dashed strokes
            (raw_dash + raw_gap, raw_dash)
        } else {
            let raw_period = raw_dash + raw_gap;
            let n = (perim / raw_period).round().max(1.0);
            let p = perim / n;
            (p, p * (raw_dash / raw_period))
        }
    };

    let skip_x0 = (bw.max(tl).max(bl_r).ceil() as u32)
        .saturating_add(1)
        .min(w);
    let skip_x1 = w.saturating_sub((bw.max(tr).max(br_r).ceil() as u32).saturating_add(1));
    let skip_y0 = (bw.max(tl).max(tr).ceil() as u32)
        .saturating_add(1)
        .min(h);
    let skip_y1 = h.saturating_sub((bw.max(bl_r).max(br_r).ceil() as u32).saturating_add(1));

    let byte_len = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
    let mut data = vec![0u8; byte_len];
    let iw = (wf - 2.0 * bw).max(0.0);
    let ih = (hf - 2.0 * bw).max(0.0);

    for py in 0..h {
        let y = py as f32 + 0.5;
        let row_in_middle = py >= skip_y0 && py < skip_y1 && skip_x0 < skip_x1;
        for px in 0..w {
            if row_in_middle && px >= skip_x0 && px < skip_x1 {
                continue;
            }
            let x = px as f32 + 0.5;
            let d_out = sdf_rrect(x, y, wf, hf, outer_radii);
            if d_out > 0.75 {
                continue;
            }
            let d_in = if iw > 0.0 && ih > 0.0 {
                sdf_rrect(x - bw, y - bw, iw, ih, inner_radii)
            } else {
                10.0
            };
            if d_in < -0.75 {
                continue;
            }
            let ring_cov = (0.5 - d_out).clamp(0.0, 1.0) * (d_in + 0.5).clamp(0.0, 1.0);
            if ring_cov <= 0.001 {
                continue;
            }

            // Continuous clockwise arc-length parameter `s` starting at top-left tangent `(tl, bw/2)`
            let s = if x < tl && y < tl && r_tl > 0.0 {
                let ang = (y - tl).atan2(x - tl); // in [-PI, -PI/2]
                let t = (ang + PI).clamp(0.0, FRAC_PI_2);
                s7 + r_tl * t
            } else if x > wf - tr && y < tr && r_tr > 0.0 {
                let ang = (y - tr).atan2(x - (wf - tr)); // in [-PI/2, 0]
                let t = (ang + FRAC_PI_2).clamp(0.0, FRAC_PI_2);
                s1 + r_tr * t
            } else if x > wf - br_r && y > hf - br_r && r_br > 0.0 {
                let ang = (y - (hf - br_r)).atan2(x - (wf - br_r)); // in [0, PI/2]
                let t = ang.clamp(0.0, FRAC_PI_2);
                s3 + r_br * t
            } else if x < bl_r && y > hf - bl_r && r_bl > 0.0 {
                let ang = (y - (hf - bl_r)).atan2(x - bl_r); // in [PI/2, PI]
                let t = (ang - FRAC_PI_2).clamp(0.0, FRAC_PI_2);
                s5 + r_bl * t
            } else {
                // Closest straight side
                let dt = y;
                let dr = wf - x;
                let db = hf - y;
                let dl = x;
                if dt <= dr && dt <= db && dt <= dl {
                    (x - tl).clamp(0.0, len_t)
                } else if dr <= db && dr <= dl {
                    s2 + (y - tr).clamp(0.0, len_r)
                } else if db <= dl {
                    s4 + ((wf - br_r) - x).clamp(0.0, len_b)
                } else {
                    s6 + ((hf - bl_r) - y).clamp(0.0, len_l)
                }
            };

            let u = s.rem_euclid(period);
            let pat_cov = if is_dotted && bw_log > 2.5 {
                // Circular dot centered at u = on_len * 0.5 on centerline
                let du = u - on_len * 0.5;
                let d_mid = d_out + bw * 0.5;
                let dist = (du * du + d_mid * d_mid).sqrt();
                (bw * 0.5 + 0.5 - dist).clamp(0.0, 1.0)
            } else {
                let signed = if u <= on_len {
                    u.min(on_len - u)
                } else {
                    -((u - on_len).min(period - u))
                };
                (signed * 2.0 + 0.5).clamp(0.0, 1.0)
            };

            let alpha = (color.a * ring_cov * pat_cov).clamp(0.0, 1.0);
            if alpha > 0.001 {
                let idx = ((py as usize) * (w as usize) + (px as usize)) * 4;
                data[idx] = rgba[0];
                data[idx + 1] = rgba[1];
                data[idx + 2] = rgba[2];
                data[idx + 3] = (alpha * 255.0).round() as u8;
            }
        }
    }

    let handle = widget_image::Handle::from_rgba(w, h, data);
    crate::frame_context::FrameContext::with(|ctx| {
        let mut list = ctx.border_raster_cache.borrow_mut();
        if list.len() >= MAX_BORDER_CACHE_ENTRIES {
            list.remove(0);
        }
        list.push(CachedBorderEntry {
            key,
            handle: handle.clone(),
        });
    });
    Some(handle)
}

fn draw_patterned_borders<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    widths: [f32; 4],
    colors: [Color; 4],
    eff_radius: ResolvedCorners,
    is_dotted: bool,
) where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle>,
{
    let [bt, br, bb, bl] = widths;
    let [ct, cr, cb, cl] = colors;
    let max_r = (bounds.width.min(bounds.height) * 0.5).max(0.0);
    let clamped = ResolvedCorners::from_px(eff_radius.to_array().map(|r| r.min(max_r)));
    let [tl, tr, br_r, bl_r] = clamped.to_array();
    let has_radius = !clamped.is_zero();

    // Continuous-perimeter SDF path for uniform rounded dashed/dotted borders (matches Chromium SkDashPathEffect)
    if let (Some(bw), Some(col)) = (uniform_width(widths), uniform_color(colors)) {
        if bw.is_finite()
            && bw > 0.0
            && col.a > 0.0
            && bounds.width.is_finite()
            && bounds.height.is_finite()
            && (has_radius || col.a < 0.999)
        {
            let s = crate::effects::current_render_scale().clamp(1.0, 3.0);
            if let Some(handle) = get_or_rasterize_patterned_border(
                bounds.width,
                bounds.height,
                bw,
                clamped,
                col,
                is_dotted,
                s,
            ) {
                let (filter, snap) = if s > 1.05 {
                    (adv_image::FilterMethod::Linear, false)
                } else {
                    (adv_image::FilterMethod::Nearest, true)
                };
                renderer.draw_image(
                    adv_image::Image::new(handle)
                        .filter_method(filter)
                        .snap(snap),
                    bounds,
                    bounds,
                );
            }
            return;
        }
    }

    // Top straight run
    if bt > 0.0 && ct.a > 0.0 {
        let x0 = bounds.x + tl;
        let x1 = bounds.x + bounds.width - tr;
        draw_h_dash_run(renderer, x0, x1, bounds.y, bt, ct, is_dotted);
    }
    // Bottom straight run
    if bb > 0.0 && cb.a > 0.0 {
        let x0 = bounds.x + bl_r;
        let x1 = bounds.x + bounds.width - br_r;
        draw_h_dash_run(
            renderer,
            x0,
            x1,
            bounds.y + bounds.height - bb,
            bb,
            cb,
            is_dotted,
        );
    }
    // Left straight run
    if bl > 0.0 && cl.a > 0.0 {
        let y0 = bounds.y + if tl > 0.0 { tl } else { bt };
        let y1 = bounds.y + bounds.height - if bl_r > 0.0 { bl_r } else { bb };
        draw_v_dash_run(renderer, bounds.x, y0, y1, bl, cl, is_dotted);
    }
    // Right straight run
    if br > 0.0 && cr.a > 0.0 {
        let y0 = bounds.y + if tr > 0.0 { tr } else { bt };
        let y1 = bounds.y + bounds.height - if br_r > 0.0 { br_r } else { bb };
        draw_v_dash_run(
            renderer,
            bounds.x + bounds.width - br,
            y0,
            y1,
            br,
            cr,
            is_dotted,
        );
    }

    // Rounded corner arcs (angles in screen space: 0 = +x, pi/2 = +y, pi = -x, 3pi/2 = -y)
    if tl > 0.0 && (bt > 0.0 || bl > 0.0) {
        let w = bt.max(bl);
        let c = if bt > 0.0 { ct } else { cl };
        let r_mid = (tl - w * 0.5).max(0.5);
        draw_corner_arc_pattern(
            renderer,
            bounds.x + tl,
            bounds.y + tl,
            r_mid,
            std::f32::consts::PI,
            w,
            c,
            is_dotted,
        );
    }
    if tr > 0.0 && (bt > 0.0 || br > 0.0) {
        let w = bt.max(br);
        let c = if bt > 0.0 { ct } else { cr };
        let r_mid = (tr - w * 0.5).max(0.5);
        draw_corner_arc_pattern(
            renderer,
            bounds.x + bounds.width - tr,
            bounds.y + tr,
            r_mid,
            3.0 * FRAC_PI_2,
            w,
            c,
            is_dotted,
        );
    }
    if br_r > 0.0 && (bb > 0.0 || br > 0.0) {
        let w = bb.max(br);
        let c = if bb > 0.0 { cb } else { cr };
        let r_mid = (br_r - w * 0.5).max(0.5);
        draw_corner_arc_pattern(
            renderer,
            bounds.x + bounds.width - br_r,
            bounds.y + bounds.height - br_r,
            r_mid,
            0.0,
            w,
            c,
            is_dotted,
        );
    }
    if bl_r > 0.0 && (bb > 0.0 || bl > 0.0) {
        let w = bb.max(bl);
        let c = if bb > 0.0 { cb } else { cl };
        let r_mid = (bl_r - w * 0.5).max(0.5);
        draw_corner_arc_pattern(
            renderer,
            bounds.x + bl_r,
            bounds.y + bounds.height - bl_r,
            r_mid,
            FRAC_PI_2,
            w,
            c,
            is_dotted,
        );
    }
}
