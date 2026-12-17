//! Dashed and dotted border rendering (straight runs, rounded corner arcs, and raster cache).

use std::f32::consts::{FRAC_PI_2, PI};

use iced::advanced::image as adv_image;
use iced::advanced::renderer;
use iced::border::{Border, Radius};
use iced::widget::image as widget_image;
use iced::{Background, Color, Rectangle, Shadow};
use iss_core::{BorderStyle, BorderStyles, ResolvedEllipticalCorners};

use super::{blink_dash_and_gap, double_stripe_width, uniform_color, uniform_width};
use crate::effects::{f32_q, fnv1a_u64};

const MAX_BORDER_CACHE_ENTRIES: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq)]
struct BorderRasterKey {
    w: u32,
    h: u32,
    scale_q: u32,
    spec_hash: u64,
}

pub(crate) struct CachedBorderEntry {
    key: BorderRasterKey,
    handle: widget_image::Handle,
}

pub(super) fn get_or_insert_border_raster(
    w: u32,
    h: u32,
    scale_q: u32,
    spec_hash: u64,
    build: impl FnOnce() -> Option<Vec<u8>>,
) -> Option<widget_image::Handle> {
    let key = BorderRasterKey {
        w,
        h,
        scale_q,
        spec_hash,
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
    let data = build()?;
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

#[inline]
pub(super) fn pick_border_side(
    x: f32,
    y: f32,
    wf: f32,
    hf: f32,
    widths: [f32; 4],
    radii: ResolvedEllipticalCorners,
) -> usize {
    let [bt, br, bb, bl] = widths;
    let tl_x = radii.rx[0].max(bl);
    let tl_y = radii.ry[0].max(bt);
    let tr_x = radii.rx[1].max(br);
    let tr_y = radii.ry[1].max(bt);
    let br_x = radii.rx[2].max(br);
    let br_y = radii.ry[2].max(bb);
    let bl_x = radii.rx[3].max(bl);
    let bl_y = radii.ry[3].max(bb);

    if x < tl_x && y < tl_y && (bt > 0.0 || bl > 0.0) {
        if bt <= 0.0 {
            return 3;
        }
        if bl <= 0.0 {
            return 0;
        }
        return if y * bl <= x * bt { 0 } else { 3 };
    }
    if x > wf - tr_x && y < tr_y && (bt > 0.0 || br > 0.0) {
        if bt <= 0.0 {
            return 1;
        }
        if br <= 0.0 {
            return 0;
        }
        return if y * br <= (wf - x) * bt { 0 } else { 1 };
    }
    if x > wf - br_x && y > hf - br_y && (bb > 0.0 || br > 0.0) {
        if bb <= 0.0 {
            return 1;
        }
        if br <= 0.0 {
            return 2;
        }
        return if (hf - y) * br <= (wf - x) * bb { 2 } else { 1 };
    }
    if x < bl_x && y > hf - bl_y && (bb > 0.0 || bl > 0.0) {
        if bb <= 0.0 {
            return 3;
        }
        if bl <= 0.0 {
            return 2;
        }
        return if (hf - y) * bl <= x * bb { 2 } else { 3 };
    }
    let dt = if bt > 0.0 { y / bt } else { f32::INFINITY };
    let dr = if br > 0.0 { (wf - x) / br } else { f32::INFINITY };
    let db = if bb > 0.0 { (hf - y) / bb } else { f32::INFINITY };
    let dl = if bl > 0.0 { x / bl } else { f32::INFINITY };
    if dt <= dr && dt <= db && dt <= dl {
        0
    } else if dr <= db && dr <= dl {
        1
    } else if db <= dl {
        2
    } else {
        3
    }
}

/// Blink/Chromium exact `Color::Dark()` for 3D `groove`/`ridge`/`inset`/`outset` borders:
/// reduces HSV value by `0.33` proportionally across RGB channels.
#[inline]
pub(super) fn blink_3d_dark(c: Color) -> Color {
    let v = c.r.max(c.g).max(c.b);
    if v <= 1e-5 {
        return Color::from_rgba(0.0, 0.0, 0.0, c.a);
    }
    let scale = (v - 0.33).max(0.0) / v;
    Color::from_rgba(
        (c.r * scale).clamp(0.0, 1.0),
        (c.g * scale).clamp(0.0, 1.0),
        (c.b * scale).clamp(0.0, 1.0),
        c.a,
    )
}

/// Blink/Chromium exact `Color::Light()` for 3D `groove`/`ridge`/`inset`/`outset` borders:
/// raises HSV value by `0.33` (clamped to `1.0`) proportionally across RGB channels.
#[inline]
pub(super) fn blink_3d_light(c: Color) -> Color {
    let v = c.r.max(c.g).max(c.b);
    if v <= 1e-5 {
        return Color::from_rgba(84.0 / 255.0, 84.0 / 255.0, 84.0 / 255.0, c.a);
    }
    let scale = (v + 0.33).min(1.0) / v;
    Color::from_rgba(
        (c.r * scale).clamp(0.0, 1.0),
        (c.g * scale).clamp(0.0, 1.0),
        (c.b * scale).clamp(0.0, 1.0),
        c.a,
    )
}

/// Unified analytical per-side SDF border rasterizer supporting ALL 10 CSS `border-style`
/// values per side (`solid`, `dashed`, `dotted`, `double`, `groove`, `ridge`, `inset`, `outset`,
/// `none`, `hidden`), W3C diagonal 45-degree corner miters, asymmetric per-side widths/colors,
/// and circular/elliptical corner radii identically across `wgpu` and `tiny-skia`.
pub(super) fn draw_unified_per_side_borders<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    widths: [f32; 4],
    colors: [Color; 4],
    ellip_radius: ResolvedEllipticalCorners,
    styles: BorderStyles,
) where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle>,
{
    if !bounds.width.is_finite()
        || !bounds.height.is_finite()
        || bounds.width <= 0.0
        || bounds.height <= 0.0
    {
        return;
    }
    let side_styles = styles.sides();
    let eff_widths_log = [
        if side_styles[0].is_none_or_hidden() { 0.0 } else { widths[0].max(0.0) },
        if side_styles[1].is_none_or_hidden() { 0.0 } else { widths[1].max(0.0) },
        if side_styles[2].is_none_or_hidden() { 0.0 } else { widths[2].max(0.0) },
        if side_styles[3].is_none_or_hidden() { 0.0 } else { widths[3].max(0.0) },
    ];
    if eff_widths_log.iter().all(|&w| w <= 0.0) {
        return;
    }

    let s = crate::effects::current_render_scale().clamp(1.0, 3.0);
    let scale_q = (s * 64.0).round() as u32;
    let w = (bounds.width * s).round().clamp(1.0, MAX_RASTER_DIM as f32) as u32;
    let h = (bounds.height * s).round().clamp(1.0, MAX_RASTER_DIM as f32) as u32;
    let wf = w as f32;
    let hf = h as f32;
    let outer_radii = ellip_radius.scale(s).clamp_for_size(wf, hf);
    let widths_p = eff_widths_log.map(|bw| (bw * s).min(wf.max(hf)));

    let mut spec_hash: u64 = 0xcbf2_9ce4_8422_2325;
    fnv1a_u64(&mut spec_hash, b"UNIF_BRD_V1");
    fnv1a_u64(&mut spec_hash, &styles.raw().to_le_bytes());
    for v in widths_p {
        fnv1a_u64(&mut spec_hash, &f32_q(v).to_le_bytes());
    }
    for v in outer_radii.rx {
        fnv1a_u64(&mut spec_hash, &f32_q(v).to_le_bytes());
    }
    for v in outer_radii.ry {
        fnv1a_u64(&mut spec_hash, &f32_q(v).to_le_bytes());
    }
    for c in colors {
        fnv1a_u64(&mut spec_hash, &f32_q(c.r).to_le_bytes());
        fnv1a_u64(&mut spec_hash, &f32_q(c.g).to_le_bytes());
        fnv1a_u64(&mut spec_hash, &f32_q(c.b).to_le_bytes());
        fnv1a_u64(&mut spec_hash, &f32_q(c.a).to_le_bytes());
    }

    let handle = get_or_insert_border_raster(w, h, scale_q, spec_hash, || {
        let byte_len = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
        let mut data = vec![0u8; byte_len];
        let [bt, br, bb, bl] = widths_p;

        let iw = (wf - bl - br).max(0.0);
        let ih = (hf - bt - bb).max(0.0);
        let inner_radii = outer_radii
            .inset_edges(bt, br, bb, bl)
            .clamp_for_size(iw, ih);

        let any_double = side_styles.contains(&BorderStyle::Double);
        let any_3d_split = side_styles
            .iter()
            .any(|st| matches!(st, BorderStyle::Groove | BorderStyle::Ridge));
        let any_patterned = side_styles
            .iter()
            .any(|st| matches!(st, BorderStyle::Dashed | BorderStyle::Dotted));

        // Double-border outer/inner stripe inset geometry
        let stripe_w = [0, 1, 2, 3].map(|i| {
            let bw = eff_widths_log[i];
            if side_styles[i] == BorderStyle::Double && bw >= 3.0 {
                double_stripe_width(bw) * s
            } else {
                widths_p[i]
            }
        });
        let mid_o_w = (wf - stripe_w[3] - stripe_w[1]).max(0.0);
        let mid_o_h = (hf - stripe_w[0] - stripe_w[2]).max(0.0);
        let mid_o_r = if any_double {
            outer_radii
                .inset_edges(stripe_w[0], stripe_w[1], stripe_w[2], stripe_w[3])
                .clamp_for_size(mid_o_w, mid_o_h)
        } else {
            outer_radii
        };
        let gap_off = [
            (bt - stripe_w[0]).max(0.0),
            (br - stripe_w[1]).max(0.0),
            (bb - stripe_w[2]).max(0.0),
            (bl - stripe_w[3]).max(0.0),
        ];
        let mid_i_w = (wf - gap_off[3] - gap_off[1]).max(0.0);
        let mid_i_h = (hf - gap_off[0] - gap_off[2]).max(0.0);
        let mid_i_r = if any_double {
            outer_radii
                .inset_edges(gap_off[0], gap_off[1], gap_off[2], gap_off[3])
                .clamp_for_size(mid_i_w, mid_i_h)
        } else {
            outer_radii
        };

        // 3D groove/ridge midpoint bevel contour (half width inset on each side)
        let half_w = widths_p.map(|bw| bw * 0.5);
        let bevel_w = (wf - half_w[3] - half_w[1]).max(0.0);
        let bevel_h = (hf - half_w[0] - half_w[2]).max(0.0);
        let bevel_r = if any_3d_split {
            outer_radii
                .inset_edges(half_w[0], half_w[1], half_w[2], half_w[3])
                .clamp_for_size(bevel_w, bevel_h)
        } else {
            outer_radii
        };

        let dark_sides = colors.map(blink_3d_dark);
        let light_sides = colors.map(blink_3d_light);

        // Perimeter arc-length parameterization for per-side dashed/dotted styles
        let r_tl = (((outer_radii.rx[0] - bl * 0.5).max(0.0)
            + (outer_radii.ry[0] - bt * 0.5).max(0.0))
            * 0.5)
            .max(0.0);
        let r_tr = (((outer_radii.rx[1] - br * 0.5).max(0.0)
            + (outer_radii.ry[1] - bt * 0.5).max(0.0))
            * 0.5)
            .max(0.0);
        let r_br = (((outer_radii.rx[2] - br * 0.5).max(0.0)
            + (outer_radii.ry[2] - bb * 0.5).max(0.0))
            * 0.5)
            .max(0.0);
        let r_bl = (((outer_radii.rx[3] - bl * 0.5).max(0.0)
            + (outer_radii.ry[3] - bb * 0.5).max(0.0))
            * 0.5)
            .max(0.0);
        let len_t = (wf - outer_radii.rx[0] - outer_radii.rx[1]).max(0.0);
        let arc_tr = FRAC_PI_2 * r_tr;
        let len_r = (hf - outer_radii.ry[1] - outer_radii.ry[2]).max(0.0);
        let arc_br = FRAC_PI_2 * r_br;
        let len_b = (wf - outer_radii.rx[2] - outer_radii.rx[3]).max(0.0);
        let arc_bl = FRAC_PI_2 * r_bl;
        let len_l = (hf - outer_radii.ry[3] - outer_radii.ry[0]).max(0.0);
        let s1 = len_t;
        let s2 = s1 + arc_tr;
        let s3 = s2 + len_r;
        let s4 = s3 + arc_br;
        let s5 = s4 + len_b;
        let s6 = s5 + arc_bl;
        let s7 = s6 + len_l;
        let sharp_corners = outer_radii.is_zero();

        let side_pat_params: [(f32, f32); 4] = [0, 1, 2, 3].map(|k| {
            let bw_log = eff_widths_log[k];
            let bw = widths_p[k];
            if bw <= 0.0 {
                return (1.0, 1.0);
            }
            match side_styles[k] {
                BorderStyle::Dotted => {
                    let dot = bw.max(s);
                    let raw_period = dot * 2.0;
                    if sharp_corners {
                        let side_len = if k == 0 || k == 2 { wf } else { hf };
                        let n = ((side_len + dot) / raw_period).floor().max(1.0);
                        let step = if n > 1.0 {
                            (side_len - dot) / (n - 1.0)
                        } else {
                            raw_period
                        };
                        (step.max(dot), dot)
                    } else {
                        (raw_period, dot)
                    }
                }
                BorderStyle::Dashed => {
                    let (raw_dash_log, raw_gap_log) = blink_dash_and_gap(bw_log);
                    let raw_dash = raw_dash_log * s;
                    let raw_gap = raw_gap_log * s;
                    let raw_period = raw_dash + raw_gap;
                    if sharp_corners {
                        let side_len = if k == 0 || k == 2 { wf } else { hf };
                        let n = ((side_len + raw_gap) / raw_period).round().max(1.0);
                        if n <= 1.0 {
                            (side_len.max(1.0), side_len.max(1.0))
                        } else {
                            let scale = side_len / (n * raw_dash + (n - 1.0) * raw_gap);
                            let dash = (raw_dash * scale).max(1.0);
                            let gap = (raw_gap * scale).max(1.0);
                            (dash + gap, dash)
                        }
                    } else {
                        (raw_period, raw_dash)
                    }
                }
                _ => (1.0, 1.0),
            }
        });

        let skip_x0 = (bl.max(outer_radii.rx[0]).max(outer_radii.rx[3]).ceil() as u32)
            .saturating_add(2)
            .min(w);
        let skip_x1 = w.saturating_sub(
            (br.max(outer_radii.rx[1]).max(outer_radii.rx[2]).ceil() as u32).saturating_add(2),
        );
        let skip_y0 = (bt.max(outer_radii.ry[0]).max(outer_radii.ry[1]).ceil() as u32)
            .saturating_add(2)
            .min(h);
        let skip_y1 = h.saturating_sub(
            (bb.max(outer_radii.ry[2]).max(outer_radii.ry[3]).ceil() as u32).saturating_add(2),
        );

        let uniform_col_and_style = uniform_color(colors).is_some()
            && uniform_width(widths).is_some()
            && matches!(
                styles.uniform_style(),
                Some(BorderStyle::Solid | BorderStyle::Double)
            );

        for py in 0..h {
            let y = py as f32 + 0.5;
            let row_in_middle = py >= skip_y0 && py < skip_y1 && skip_x0 < skip_x1;
            for px in 0..w {
                if row_in_middle && px >= skip_x0 && px < skip_x1 {
                    continue;
                }
                let x = px as f32 + 0.5;
                let d_out = outer_radii.sdf(x, y, wf, hf);
                if d_out > 1.25 {
                    continue;
                }
                let d_in = if iw > 0.0 && ih > 0.0 {
                    inner_radii.sdf(x - bl, y - bt, iw, ih)
                } else {
                    10.0
                };
                if d_in < -1.25 {
                    continue;
                }
                let outer_cov =
                    crate::effects::shadows::smooth_elliptical_coverage(outer_radii, x, y, wf, hf);
                let inner_cov = if iw > 0.0 && ih > 0.0 {
                    1.0 - crate::effects::shadows::smooth_elliptical_coverage(
                        inner_radii,
                        x - bl,
                        y - bt,
                        iw,
                        ih,
                    )
                } else {
                    1.0
                };
                let ring_cov = outer_cov * inner_cov;
                if ring_cov <= 0.001 {
                    continue;
                }

                let side = if uniform_col_and_style {
                    0
                } else {
                    pick_border_side(x, y, wf, hf, widths_p, outer_radii)
                };
                let st = side_styles[side];
                let bw = widths_p[side];
                let bw_log = eff_widths_log[side];
                if st.is_none_or_hidden() || bw <= 0.0 {
                    continue;
                }
                let base_col = colors[side];
                if base_col.a <= 0.001 {
                    continue;
                }

                let (cov, draw_col) = match st {
                    BorderStyle::None | BorderStyle::Hidden => continue,
                    BorderStyle::Solid => (ring_cov, base_col),
                    BorderStyle::Double => {
                        if bw_log < 3.0 {
                            (ring_cov, base_col)
                        } else {
                            let mo_out = if mid_o_w > 0.0 && mid_o_h > 0.0 {
                                1.0 - crate::effects::shadows::smooth_elliptical_coverage(
                                    mid_o_r,
                                    x - stripe_w[3],
                                    y - stripe_w[0],
                                    mid_o_w,
                                    mid_o_h,
                                )
                            } else {
                                1.0
                            };
                            let stripe1 = outer_cov * mo_out;
                            let mi_in = if mid_i_w > 0.0 && mid_i_h > 0.0 {
                                crate::effects::shadows::smooth_elliptical_coverage(
                                    mid_i_r,
                                    x - gap_off[3],
                                    y - gap_off[0],
                                    mid_i_w,
                                    mid_i_h,
                                )
                            } else {
                                0.0
                            };
                            let stripe2 = mi_in * inner_cov;
                            (stripe1.max(stripe2), base_col)
                        }
                    }
                    BorderStyle::Groove | BorderStyle::Ridge => {
                        let is_top_or_left = side == 0 || side == 3;
                        let outer_is_dark = (st == BorderStyle::Groove) == is_top_or_left;
                        let outer_c = if outer_is_dark {
                            dark_sides[side]
                        } else {
                            light_sides[side]
                        };
                        let inner_c = if outer_is_dark {
                            light_sides[side]
                        } else {
                            dark_sides[side]
                        };
                        let t_inner = if bevel_w > 0.0 && bevel_h > 0.0 {
                            crate::effects::shadows::smooth_elliptical_coverage(
                                bevel_r,
                                x - half_w[3],
                                y - half_w[0],
                                bevel_w,
                                bevel_h,
                            )
                        } else {
                            0.0
                        };
                        let blended = Color::from_rgba(
                            outer_c.r * (1.0 - t_inner) + inner_c.r * t_inner,
                            outer_c.g * (1.0 - t_inner) + inner_c.g * t_inner,
                            outer_c.b * (1.0 - t_inner) + inner_c.b * t_inner,
                            base_col.a,
                        );
                        (ring_cov, blended)
                    }
                    BorderStyle::Inset => {
                        let c = if side == 0 || side == 3 {
                            dark_sides[side]
                        } else {
                            light_sides[side]
                        };
                        (ring_cov, c)
                    }
                    BorderStyle::Outset => {
                        let c = if side == 0 || side == 3 {
                            light_sides[side]
                        } else {
                            dark_sides[side]
                        };
                        (ring_cov, c)
                    }
                    BorderStyle::Dashed | BorderStyle::Dotted => {
                        debug_assert!(any_patterned);
                        let is_dotted = st == BorderStyle::Dotted;
                        let local_s = if sharp_corners {
                            match side {
                                0 => x,
                                1 => y,
                                2 => x,
                                _ => y,
                            }
                        } else if x < outer_radii.rx[0] && y < outer_radii.ry[0] && r_tl > 0.0 {
                            let ang = ((y - outer_radii.ry[0]) / outer_radii.ry[0].max(1e-4))
                                .atan2((x - outer_radii.rx[0]) / outer_radii.rx[0].max(1e-4));
                            s7 + r_tl * (ang + PI).clamp(0.0, FRAC_PI_2)
                        } else if x > wf - outer_radii.rx[1] && y < outer_radii.ry[1] && r_tr > 0.0
                        {
                            let ang = ((y - outer_radii.ry[1]) / outer_radii.ry[1].max(1e-4))
                                .atan2(
                                    (x - (wf - outer_radii.rx[1])) / outer_radii.rx[1].max(1e-4),
                                );
                            s1 + r_tr * (ang + FRAC_PI_2).clamp(0.0, FRAC_PI_2)
                        } else if x > wf - outer_radii.rx[2]
                            && y > hf - outer_radii.ry[2]
                            && r_br > 0.0
                        {
                            let ang = ((y - (hf - outer_radii.ry[2]))
                                / outer_radii.ry[2].max(1e-4))
                            .atan2((x - (wf - outer_radii.rx[2])) / outer_radii.rx[2].max(1e-4));
                            s3 + r_br * ang.clamp(0.0, FRAC_PI_2)
                        } else if x < outer_radii.rx[3] && y > hf - outer_radii.ry[3] && r_bl > 0.0
                        {
                            let ang = ((y - (hf - outer_radii.ry[3]))
                                / outer_radii.ry[3].max(1e-4))
                            .atan2((x - outer_radii.rx[3]) / outer_radii.rx[3].max(1e-4));
                            s5 + r_bl * (ang - FRAC_PI_2).clamp(0.0, FRAC_PI_2)
                        } else {
                            match side {
                                0 => (x - outer_radii.rx[0]).clamp(0.0, len_t),
                                1 => s2 + (y - outer_radii.ry[1]).clamp(0.0, len_r),
                                2 => s4 + ((wf - outer_radii.rx[2]) - x).clamp(0.0, len_b),
                                _ => s6 + ((hf - outer_radii.ry[3]) - y).clamp(0.0, len_l),
                            }
                        };
                        let (period, on_len) = side_pat_params[side];
                        let u = local_s.rem_euclid(period);
                        let pat_cov = if is_dotted && bw_log > 2.5 {
                            let du = if sharp_corners {
                                u - on_len * 0.5
                            } else {
                                u.min(period - u)
                            };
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
                        (ring_cov * pat_cov, base_col)
                    }
                };

                let alpha = (draw_col.a * cov).clamp(0.0, 1.0);
                if alpha > 0.001 {
                    let idx = ((py as usize) * (w as usize) + (px as usize)) * 4;
                    data[idx] = (draw_col.r.clamp(0.0, 1.0) * 255.0).round() as u8;
                    data[idx + 1] = (draw_col.g.clamp(0.0, 1.0) * 255.0).round() as u8;
                    data[idx + 2] = (draw_col.b.clamp(0.0, 1.0) * 255.0).round() as u8;
                    data[idx + 3] = (alpha * 255.0).round() as u8;
                }
            }
        }
        Some(data)
    });

    if let Some(handle) = handle {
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
}

/// Rasterizes and draws an elliptical or W3C 5.5 oversized-corner `Solid` or `Double` border
/// with exact outer/inner analytical SDF coverage and per-side mitered colors/widths.
pub(super) fn draw_elliptical_solid_or_double_borders<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    widths: [f32; 4],
    colors: [Color; 4],
    ellip_radius: ResolvedEllipticalCorners,
    is_double: bool,
) where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle>,
{
    let styles = BorderStyles::uniform(if is_double {
        BorderStyle::Double
    } else {
        BorderStyle::Solid
    });
    draw_unified_per_side_borders(renderer, bounds, widths, colors, ellip_radius, styles);
}

#[inline]
pub(crate) fn draw_h_dash_run<Renderer: iced::advanced::Renderer>(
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
pub(crate) fn draw_v_dash_run<Renderer: iced::advanced::Renderer>(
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

pub(super) fn draw_dashed_borders<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    widths: [f32; 4],
    colors: [Color; 4],
    eff_radius: ResolvedEllipticalCorners,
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
    eff_radius: ResolvedEllipticalCorners,
) where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle>,
{
    draw_patterned_borders(renderer, bounds, widths, colors, eff_radius, true);
}

const MAX_RASTER_DIM: u32 = 4096;

/// Continuous-perimeter analytical SDF rasterizer for uniform OR asymmetric per-side
/// rounded/elliptical dashed and dotted borders (matching Chromium/Skia dash & miter behavior).
#[allow(clippy::too_many_arguments)]
fn get_or_rasterize_patterned_border(
    log_w: f32,
    log_h: f32,
    widths_log: [f32; 4],
    radii_log: ResolvedEllipticalCorners,
    colors: [Color; 4],
    is_dotted: bool,
    scale: f32,
) -> Option<widget_image::Handle> {
    let s = scale.clamp(1.0, 3.0);
    let scale_q = (s * 64.0).round() as u32;
    let w = (log_w * s).round().clamp(1.0, MAX_RASTER_DIM as f32) as u32;
    let h = (log_h * s).round().clamp(1.0, MAX_RASTER_DIM as f32) as u32;
    let wf = w as f32;
    let hf = h as f32;
    if widths_log.iter().all(|&bw| !bw.is_finite() || bw <= 0.0) {
        return None;
    }

    let outer_radii = radii_log.scale(s).clamp_for_size(wf, hf);
    let widths_p = widths_log.map(|bw| {
        if bw.is_finite() && bw > 0.0 {
            (bw * s).min(wf.max(hf))
        } else {
            0.0
        }
    });
    let mut spec_hash: u64 = 0xcbf2_9ce4_8422_2325;
    fnv1a_u64(&mut spec_hash, if is_dotted { b"PAT_DOT_V2" } else { b"PAT_DSH_V2" });
    for v in widths_log {
        fnv1a_u64(&mut spec_hash, &f32_q(v).to_le_bytes());
    }
    for v in outer_radii.rx {
        fnv1a_u64(&mut spec_hash, &f32_q(v).to_le_bytes());
    }
    for v in outer_radii.ry {
        fnv1a_u64(&mut spec_hash, &f32_q(v).to_le_bytes());
    }
    for c in colors {
        fnv1a_u64(&mut spec_hash, &f32_q(c.r).to_le_bytes());
        fnv1a_u64(&mut spec_hash, &f32_q(c.g).to_le_bytes());
        fnv1a_u64(&mut spec_hash, &f32_q(c.b).to_le_bytes());
        fnv1a_u64(&mut spec_hash, &f32_q(c.a).to_le_bytes());
    }

    get_or_insert_border_raster(w, h, scale_q, spec_hash, || {
        let [bt, br, bb, bl] = widths_p;
        let iw = (wf - bl - br).max(0.0);
        let ih = (hf - bt - bb).max(0.0);
        let inner_radii = outer_radii
            .inset_edges(bt, br, bb, bl)
            .clamp_for_size(iw, ih);

        // Average corner centerline radii (exact for circular, Ramanujan-accurate for elliptical arcs).
        let r_tl = (((outer_radii.rx[0] - bl * 0.5).max(0.0)
            + (outer_radii.ry[0] - bt * 0.5).max(0.0))
            * 0.5)
            .max(0.0);
        let r_tr = (((outer_radii.rx[1] - br * 0.5).max(0.0)
            + (outer_radii.ry[1] - bt * 0.5).max(0.0))
            * 0.5)
            .max(0.0);
        let r_br = (((outer_radii.rx[2] - br * 0.5).max(0.0)
            + (outer_radii.ry[2] - bb * 0.5).max(0.0))
            * 0.5)
            .max(0.0);
        let r_bl = (((outer_radii.rx[3] - bl * 0.5).max(0.0)
            + (outer_radii.ry[3] - bb * 0.5).max(0.0))
            * 0.5)
            .max(0.0);

        let len_t = (wf - outer_radii.rx[0] - outer_radii.rx[1]).max(0.0);
        let arc_tr = FRAC_PI_2 * r_tr;
        let len_r = (hf - outer_radii.ry[1] - outer_radii.ry[2]).max(0.0);
        let arc_br = FRAC_PI_2 * r_br;
        let len_b = (wf - outer_radii.rx[2] - outer_radii.rx[3]).max(0.0);
        let arc_bl = FRAC_PI_2 * r_bl;
        let len_l = (hf - outer_radii.ry[3] - outer_radii.ry[0]).max(0.0);
        let arc_tl = FRAC_PI_2 * r_tl;

        let s1 = len_t;
        let s2 = s1 + arc_tr;
        let s3 = s2 + len_r;
        let s4 = s3 + arc_br;
        let s5 = s4 + len_b;
        let s6 = s5 + arc_bl;
        let s7 = s6 + len_l;
        let perim = (s7 + arc_tl).max(1.0);

        let has_uniform_width = uniform_width(widths_log).is_some();
        let is_uniform = has_uniform_width && uniform_color(colors).is_some();

        // Compute per-side (period, on_len, phase_origin) so uniform-width borders wrap cleanly
        // around the full perimeter while asymmetric-width borders use each side's own dash pitch.
        let side_params: [(f32, f32, f32); 4] = if has_uniform_width {
            let bw_log = widths_log[0];
            let bw = widths_p[0];
            let (period, on_len) = if is_dotted {
                let dot = bw.max(s);
                let raw_period = dot * 2.0;
                // Blink/Skia `StrokeData::SetupPaintDashPathEffect` floors the dot count so
                // circular dots never crowd closer than one border-width gap.
                let n = (perim / raw_period).floor().max(1.0);
                (perim / n, dot)
            } else {
                let (raw_dash_log, raw_gap_log) = blink_dash_and_gap(bw_log);
                let raw_dash = raw_dash_log * s;
                let raw_gap = raw_gap_log * s;
                if bw_log < 3.0 {
                    (raw_dash + raw_gap, raw_dash)
                } else {
                    let raw_period = raw_dash + raw_gap;
                    let n = (perim / raw_period).round().max(1.0);
                    let p = perim / n;
                    (p, p * (raw_dash / raw_period))
                }
            };
            [(period, on_len, 0.0); 4]
        } else {
            let mut out = [(1.0, 1.0, 0.0); 4];
            for k in 0..4 {
                let bw_log = widths_log[k];
                let bw = widths_p[k];
                if bw <= 0.0 {
                    continue;
                }
                let (period, on_len) = if is_dotted {
                    let dot = bw.max(s);
                    (dot * 2.0, dot)
                } else {
                    // Blink/Skia `BoxBorderPainter::PaintOneBorderSide` strokes the shared
                    // clockwise rounded-rect perimeter path from `s = 0` at top-left tangent
                    // `(r_tl, 0)` with each side's unstretched `(raw_dash, raw_gap)` pitch.
                    let (raw_dash_log, raw_gap_log) = blink_dash_and_gap(bw_log);
                    let raw_dash = raw_dash_log * s;
                    let raw_gap = raw_gap_log * s;
                    (raw_dash + raw_gap, raw_dash)
                };
                out[k] = (period, on_len, 0.0);
            }
            out
        };

        let rgba_sides = colors.map(|c| {
            [
                (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
                (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
                (c.b.clamp(0.0, 1.0) * 255.0).round() as u8,
            ]
        });

        let skip_x0 = (bl.max(outer_radii.rx[0]).max(outer_radii.rx[3]).ceil() as u32)
            .saturating_add(1)
            .min(w);
        let skip_x1 =
            w.saturating_sub((br.max(outer_radii.rx[1]).max(outer_radii.rx[2]).ceil() as u32).saturating_add(1));
        let skip_y0 = (bt.max(outer_radii.ry[0]).max(outer_radii.ry[1]).ceil() as u32)
            .saturating_add(1)
            .min(h);
        let skip_y1 =
            h.saturating_sub((bb.max(outer_radii.ry[2]).max(outer_radii.ry[3]).ceil() as u32).saturating_add(1));

        let byte_len = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
        let mut data = vec![0u8; byte_len];

        for py in 0..h {
            let y = py as f32 + 0.5;
            let row_in_middle = py >= skip_y0 && py < skip_y1 && skip_x0 < skip_x1;
            for px in 0..w {
                if row_in_middle && px >= skip_x0 && px < skip_x1 {
                    continue;
                }
                let x = px as f32 + 0.5;
                let d_out = outer_radii.sdf(x, y, wf, hf);
                if d_out > 0.75 {
                    continue;
                }
                let d_in = if iw > 0.0 && ih > 0.0 {
                    inner_radii.sdf(x - bl, y - bt, iw, ih)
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

                let geom_side = pick_border_side(x, y, wf, hf, widths_p, outer_radii);
                let side = if is_uniform { 0 } else { geom_side };
                let bw_log = widths_log[side];
                let bw = widths_p[side];
                let col = colors[side];
                if bw <= 0.0 || col.a <= 0.001 {
                    continue;
                }

                // Continuous clockwise arc-length parameter `s_pos` starting at top-left tangent
                let s_pos = if x < outer_radii.rx[0] && y < outer_radii.ry[0] && r_tl > 0.0 {
                    let ang = ((y - outer_radii.ry[0]) / outer_radii.ry[0].max(1e-4))
                        .atan2((x - outer_radii.rx[0]) / outer_radii.rx[0].max(1e-4));
                    let t = (ang + PI).clamp(0.0, FRAC_PI_2);
                    s7 + r_tl * t
                } else if x > wf - outer_radii.rx[1] && y < outer_radii.ry[1] && r_tr > 0.0 {
                    let ang = ((y - outer_radii.ry[1]) / outer_radii.ry[1].max(1e-4))
                        .atan2((x - (wf - outer_radii.rx[1])) / outer_radii.rx[1].max(1e-4));
                    let t = (ang + FRAC_PI_2).clamp(0.0, FRAC_PI_2);
                    s1 + r_tr * t
                } else if x > wf - outer_radii.rx[2]
                    && y > hf - outer_radii.ry[2]
                    && r_br > 0.0
                {
                    let ang = ((y - (hf - outer_radii.ry[2])) / outer_radii.ry[2].max(1e-4))
                        .atan2((x - (wf - outer_radii.rx[2])) / outer_radii.rx[2].max(1e-4));
                    let t = ang.clamp(0.0, FRAC_PI_2);
                    s3 + r_br * t
                } else if x < outer_radii.rx[3] && y > hf - outer_radii.ry[3] && r_bl > 0.0 {
                    let ang = ((y - (hf - outer_radii.ry[3])) / outer_radii.ry[3].max(1e-4))
                        .atan2((x - outer_radii.rx[3]) / outer_radii.rx[3].max(1e-4));
                    let t = (ang - FRAC_PI_2).clamp(0.0, FRAC_PI_2);
                    s5 + r_bl * t
                } else {
                    match geom_side {
                        0 => (x - outer_radii.rx[0]).clamp(0.0, len_t),
                        1 => s2 + (y - outer_radii.ry[1]).clamp(0.0, len_r),
                        2 => s4 + ((wf - outer_radii.rx[2]) - x).clamp(0.0, len_b),
                        _ => s6 + ((hf - outer_radii.ry[3]) - y).clamp(0.0, len_l),
                    }
                };

                let (period, on_len, _start_s) = side_params[side];
                let local_s = s_pos;
                let u = local_s.rem_euclid(period);
                let pat_cov = if is_dotted && bw_log > 2.5 {
                    let du = u.min(period - u);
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

                let alpha = (col.a * ring_cov * pat_cov).clamp(0.0, 1.0);
                if alpha > 0.001 {
                    let idx = ((py as usize) * (w as usize) + (px as usize)) * 4;
                    data[idx] = rgba_sides[side][0];
                    data[idx + 1] = rgba_sides[side][1];
                    data[idx + 2] = rgba_sides[side][2];
                    data[idx + 3] = (alpha * 255.0).round() as u8;
                }
            }
        }
        Some(data)
    })
}

fn draw_patterned_borders<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    widths: [f32; 4],
    colors: [Color; 4],
    eff_radius: ResolvedEllipticalCorners,
    is_dotted: bool,
) where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle>,
{
    let [bt, br, bb, bl] = widths;
    let [ct, cr, cb, cl] = colors;
    let clamped = eff_radius.clamp_for_size(bounds.width, bounds.height);
    let has_radius = !clamped.is_zero();
    let has_translucent = colors.iter().any(|c| c.a > 0.0 && c.a < 0.999);

    // Continuous-perimeter mitered SDF path for ALL rounded/elliptical dashed/dotted borders
    // (both uniform AND asymmetric per-side widths/colors, eliminating corner quad-stamping blobs).
    if bounds.width.is_finite()
        && bounds.height.is_finite()
        && bounds.width > 0.0
        && bounds.height > 0.0
        && (has_radius || has_translucent)
    {
        let s = crate::effects::current_render_scale().clamp(1.0, 3.0);
        if let Some(handle) =
            get_or_rasterize_patterned_border(bounds.width, bounds.height, widths, clamped, colors, is_dotted, s)
        {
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

    // Fast straight-quad path for sharp 90-degree opaque dashed/dotted borders.
    if bt > 0.0 && ct.a > 0.0 {
        draw_h_dash_run(renderer, bounds.x, bounds.x + bounds.width, bounds.y, bt, ct, is_dotted);
    }
    if bb > 0.0 && cb.a > 0.0 {
        draw_h_dash_run(
            renderer,
            bounds.x,
            bounds.x + bounds.width,
            bounds.y + bounds.height - bb,
            bb,
            cb,
            is_dotted,
        );
    }
    if bl > 0.0 && cl.a > 0.0 {
        let y0 = bounds.y + bt;
        let y1 = bounds.y + bounds.height - bb;
        draw_v_dash_run(renderer, bounds.x, y0, y1, bl, cl, is_dotted);
    }
    if br > 0.0 && cr.a > 0.0 {
        let y0 = bounds.y + bt;
        let y1 = bounds.y + bounds.height - bb;
        draw_v_dash_run(renderer, bounds.x + bounds.width - br, y0, y1, br, cr, is_dotted);
    }
}
