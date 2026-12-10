//! CSS mask image evaluation (`linear`, `radial`, `conic`, edge gradients, clip/origin/size/repeat/composite).

#[cfg(feature = "wgpu")]
use std::cell::RefCell;
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
use std::f32::consts::TAU;
#[cfg(feature = "wgpu")]
use std::sync::Arc;

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
use iced::{Padding, Rectangle};

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
use super::shadows::rounded_rect_sdf;
#[cfg(feature = "wgpu")]
use super::shadows::{f32_q, fnv1a_u64, EFFECTS_SCRATCH, MAX_EFFECTS_CACHE_ENTRIES};

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
use iss_core::{
    BgCoord, BgSize, BgSizeDim, ColdEffects, IssColor, MaskClip, MaskComposite, MaskMode,
    MaskOrigin, MaskRepeat, MaskType, RadialExtent, RadialShape, ResolvedCorners,
};

// ============================================================================
// 4. Exact CSS Masking Level 1 Analytical Mask Field (`#111..#119`)
// ============================================================================

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
#[inline]
fn iss_color_f32(c: IssColor) -> [f32; 4] {
    [
        f32::from(c.r) / 255.0,
        f32::from(c.g) / 255.0,
        f32::from(c.b) / 255.0,
        f32::from(c.a) / 255.0,
    ]
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
#[inline]
fn eval_two_stop_mask(
    dist: f32,
    grad_len: f32,
    from_col: [f32; 4],
    to_col: [f32; 4],
    from_pos: Option<BgCoord>,
    to_pos: Option<BgCoord>,
    mode: MaskMode,
) -> f32 {
    let p0 = match from_pos {
        None => 0.0,
        Some(BgCoord::Percent(p)) => grad_len * (p / 100.0),
        Some(BgCoord::Px(px)) => px,
    };
    let p1 = match to_pos {
        None => grad_len,
        Some(BgCoord::Percent(p)) => grad_len * (p / 100.0),
        Some(BgCoord::Px(px)) => px,
    };
    let u = if (p1 - p0).abs() < 1e-4 {
        if dist >= p1 { 1.0 } else { 0.0 }
    } else {
        ((dist - p0) / (p1 - p0)).clamp(0.0, 1.0)
    };
    // Premultiplied sRGB interpolation matching Chromium CSS gradient rendering
    let a0 = from_col[3];
    let a1 = to_col[3];
    let a = a0 + (a1 - a0) * u;
    if mode == MaskMode::Luminance {
        let pr = from_col[0] * a0 + (to_col[0] * a1 - from_col[0] * a0) * u;
        let pg = from_col[1] * a0 + (to_col[1] * a1 - from_col[1] * a0) * u;
        let pb = from_col[2] * a0 + (to_col[2] * a1 - from_col[2] * a0) * u;
        (0.2126 * pr + 0.7152 * pg + 0.0722 * pb).clamp(0.0, 1.0)
    } else {
        a.clamp(0.0, 1.0)
    }
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
#[inline]
fn composite_mask(op: MaskComposite, top: f32, bottom: f32) -> f32 {
    match op {
        MaskComposite::Add => (top + bottom * (1.0 - top)).clamp(0.0, 1.0),
        MaskComposite::Subtract => (top * (1.0 - bottom)).clamp(0.0, 1.0),
        MaskComposite::Intersect => (top * bottom).clamp(0.0, 1.0),
        MaskComposite::Exclude => (top * (1.0 - bottom) + bottom * (1.0 - top)).clamp(0.0, 1.0),
    }
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
#[inline]
fn box_inset_rect(
    bounds: Rectangle,
    border_widths: [f32; 4],
    user_pad: Padding,
    kind: u8, // 0=border, 1=padding, 2=content
) -> Rectangle {
    match kind {
        2 => {
            let l = border_widths[3] + user_pad.left;
            let r = border_widths[1] + user_pad.right;
            let t = border_widths[0] + user_pad.top;
            let b = border_widths[2] + user_pad.bottom;
            Rectangle {
                x: bounds.x + l,
                y: bounds.y + t,
                width: (bounds.width - l - r).max(0.0),
                height: (bounds.height - t - b).max(0.0),
            }
        }
        1 => {
            let l = border_widths[3];
            let r = border_widths[1];
            let t = border_widths[0];
            let b = border_widths[2];
            Rectangle {
                x: bounds.x + l,
                y: bounds.y + t,
                width: (bounds.width - l - r).max(0.0),
                height: (bounds.height - t - b).max(0.0),
            }
        }
        _ => bounds,
    }
}

/// Evaluates the CSS Masking Level 1 scalar mask field `[0.0, 1.0]` into reusable `field`
/// for every pixel of `out_w x out_h` corresponding to `(origin_x, origin_y)` in page coordinates.
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
#[allow(clippy::too_many_arguments)]
pub(crate) fn eval_mask_field(
    effects: &ColdEffects,
    bounds: Rectangle,
    border_widths: [f32; 4],
    border_radius: ResolvedCorners,
    user_pad: Padding,
    origin_x: f32,
    origin_y: f32,
    out_w: usize,
    out_h: usize,
    scale: f32,
    field: &mut Vec<f32>,
) {
    let n = out_w * out_h;
    field.clear();
    field.resize(n, 1.0);
    if !effects.has_active_mask() {
        return;
    }

    let snap_rect = |r: Rectangle| -> Rectangle {
        let sx = r.x.round();
        let sy = r.y.round();
        Rectangle {
            x: sx,
            y: sy,
            width: ((r.x + r.width).round() - sx).max(1.0),
            height: ((r.y + r.height).round() - sy).max(1.0),
        }
    };

    let [bt, br, bb, bl] = border_widths;
    let pad_radii = border_radius.inset_edges(bt, br, bb, bl);
    let content_radii = border_radius.inset_edges(
        bt + user_pad.top,
        br + user_pad.right,
        bb + user_pad.bottom,
        bl + user_pad.left,
    );

    let clip_mode = effects.mask_clip().unwrap_or(MaskClip::Border);
    let clip_box: Option<(Rectangle, ResolvedCorners)> = match clip_mode {
        MaskClip::Padding => Some((
            snap_rect(box_inset_rect(bounds, border_widths, user_pad, 1)),
            pad_radii,
        )),
        MaskClip::Content => Some((
            snap_rect(box_inset_rect(bounds, border_widths, user_pad, 2)),
            content_radii,
        )),
        MaskClip::NoClip => None,
        _ => Some((snap_rect(bounds), border_radius)),
    };

    let origin_mode = effects.mask_origin().unwrap_or(MaskOrigin::Border);
    let origin_rect = match origin_mode {
        MaskOrigin::Padding => snap_rect(box_inset_rect(bounds, border_widths, user_pad, 1)),
        MaskOrigin::Content => snap_rect(box_inset_rect(bounds, border_widths, user_pad, 2)),
        _ => snap_rect(bounds),
    };

    let ow = origin_rect.width.max(1.0);
    let oh = origin_rect.height.max(1.0);
    let (raw_tw, raw_th) = match effects.mask_size() {
        None | Some(BgSize::Auto | BgSize::Cover | BgSize::Contain) => (ow, oh),
        Some(BgSize::Custom(dx, dy)) => {
            let tw = match dx {
                BgSizeDim::Auto => ow,
                BgSizeDim::Px(px) => px,
                BgSizeDim::Percent(p) => ow * (p / 100.0),
            };
            let th = match dy {
                BgSizeDim::Auto => oh,
                BgSizeDim::Px(px) => px,
                BgSizeDim::Percent(p) => oh * (p / 100.0),
            };
            (tw.max(1.0), th.max(1.0))
        }
    };

    let repeat = effects.mask_repeat().unwrap_or(MaskRepeat::Repeat);
    let (tw, th, gap_x, gap_y) = match repeat {
        MaskRepeat::Round => {
            let nx = (ow / raw_tw).round().max(1.0);
            let ny = (oh / raw_th).round().max(1.0);
            (ow / nx, oh / ny, 0.0, 0.0)
        }
        MaskRepeat::Space => {
            let nx = (ow / raw_tw).floor();
            let ny = (oh / raw_th).floor();
            let gx = if nx >= 2.0 { (ow - nx * raw_tw) / (nx - 1.0) } else { 0.0 };
            let gy = if ny >= 2.0 { (oh - ny * raw_th) / (ny - 1.0) } else { 0.0 };
            (raw_tw, raw_th, gx, gy)
        }
        _ => (raw_tw, raw_th, 0.0, 0.0),
    };

    let pos_x = effects
        .mask_position_x()
        .unwrap_or(BgCoord::Percent(0.0))
        .resolve_position(ow, tw);
    let pos_y = effects
        .mask_position_y()
        .unwrap_or(BgCoord::Percent(0.0))
        .resolve_position(oh, th);
    let anchor_x = origin_rect.x + pos_x;
    let anchor_y = origin_rect.y + pos_y;
    let stride_x = tw + gap_x;
    let stride_y = th + gap_y;

    let mode = match effects.mask_mode().unwrap_or(MaskMode::MatchSource) {
        MaskMode::MatchSource => match effects.mask_type() {
            Some(MaskType::Luminance) => MaskMode::Luminance,
            Some(MaskType::Alpha) | None => MaskMode::MatchSource,
        },
        explicit => explicit,
    };
    let comp = effects.mask_composite().unwrap_or(MaskComposite::Intersect);

    // Build ordered active gradient mask layers (index 0 = topmost, matching `css.rs`).
    enum LayerKind {
        Edge { rx: f32, ry: f32, len: f32 },
        Linear { rx: f32, ry: f32, len: f32 },
        Radial { cx: f32, cy: f32, inv_rx: f32, inv_ry: f32, ref_len: f32 },
        Conic { cx: f32, cy: f32, from_rad: f32 },
    }
    let mut layers: Vec<(LayerKind, usize)> = Vec::new();
    if (effects.mask_flags & ColdEffects::MASK_LINEAR) != 0 {
        let rad = effects.mask_linear_angle().unwrap_or(0.0).to_radians();
        let rx = rad.sin();
        let ry = -rad.cos();
        let len = (tw * rx.abs() + th * ry.abs()).max(1e-4);
        layers.push((LayerKind::Linear { rx, ry, len }, 4));
    } else {
        for &(idx, rx, ry) in &[
            (3usize, -1.0f32, 0.0f32), // Left (`to left`)
            (1usize, 1.0, 0.0),        // Right (`to right`)
            (2usize, 0.0, 1.0),        // Bottom (`to bottom`)
            (0usize, 0.0, -1.0),       // Top (`to top`)
        ] {
            if (effects.mask_flags & (1u16 << idx)) != 0 {
                let len = (tw * rx.abs() + th * ry.abs()).max(1e-4);
                layers.push((LayerKind::Edge { rx, ry, len }, idx));
            }
        }
    }
    if (effects.mask_flags & ColdEffects::MASK_RADIAL) != 0 {
        let cx = effects
            .mask_radial_at_x()
            .map_or(tw * 0.5, |c| c.resolve_origin(tw));
        let cy = effects
            .mask_radial_at_y()
            .map_or(th * 0.5, |c| c.resolve_origin(th));
        let dx_min = cx.abs().min((tw - cx).abs());
        let dx_max = cx.abs().max((tw - cx).abs());
        let dy_min = cy.abs().min((th - cy).abs());
        let dy_max = cy.abs().max((th - cy).abs());
        let shape = effects.mask_radial_shape().unwrap_or(RadialShape::Ellipse);
        let extent = effects
            .mask_radial_extent()
            .unwrap_or(RadialExtent::FarthestCorner);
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
        let rx_c = rx.max(1e-4);
        let ry_c = ry.max(1e-4);
        layers.push((
            LayerKind::Radial {
                cx,
                cy,
                inv_rx: 1.0 / rx_c,
                inv_ry: 1.0 / ry_c,
                ref_len: rx_c.max(ry_c),
            },
            5,
        ));
    }
    if (effects.mask_flags & ColdEffects::MASK_CONIC) != 0 {
        let from_rad = effects.mask_conic_angle().unwrap_or(0.0).to_radians();
        layers.push((
            LayerKind::Conic {
                cx: tw * 0.5,
                cy: th * 0.5,
                from_rad,
            },
            6,
        ));
    }

    if layers.is_empty() {
        return;
    }

    #[derive(Clone, Copy)]
    struct LayerStop {
        fc: [f32; 4],
        tc: [f32; 4],
        fp: Option<BgCoord>,
        tp: Option<BgCoord>,
    }

    let layer_stops: Vec<LayerStop> = layers
        .iter()
        .map(|(_, idx)| LayerStop {
            fc: iss_color_f32(effects.mask_stop_from_color(*idx)),
            tc: iss_color_f32(effects.mask_stop_to_color(*idx)),
            fp: effects.mask_stop_from_pos(*idx),
            tp: effects.mask_stop_to_pos(*idx),
        })
        .collect();

    let inv_scale = 1.0 / scale.max(1e-4);
    for py in 0..out_h {
        let page_y = origin_y + (py as f32 + 0.5) * inv_scale;
        let row = py * out_w;

        let ry = page_y - anchor_y;
        let ty_opt = match repeat {
            MaskRepeat::Repeat | MaskRepeat::Round | MaskRepeat::RepeatY => {
                Some(ry.rem_euclid(th))
            }
            MaskRepeat::NoRepeat | MaskRepeat::RepeatX => {
                (ry >= 0.0 && ry < th).then_some(ry)
            }
            MaskRepeat::Space => {
                if gap_y > 0.0 {
                    let m = ry.rem_euclid(stride_y);
                    (m < th).then_some(m)
                } else {
                    (ry >= 0.0 && ry < th).then_some(ry)
                }
            }
        };

        for px in 0..out_w {
            let page_x = origin_x + (px as f32 + 0.5) * inv_scale;

            let clip_cov = if let Some((cr, cr_radii)) = clip_box {
                if page_x < cr.x
                    || page_x > cr.x + cr.width
                    || page_y < cr.y
                    || page_y > cr.y + cr.height
                {
                    field[row + px] = 0.0;
                    continue;
                }
                if !cr_radii.is_zero() {
                    let d = rounded_rect_sdf(
                        page_x - cr.x,
                        page_y - cr.y,
                        cr.width,
                        cr.height,
                        cr_radii,
                    );
                    let cov = (0.5 - d * scale).clamp(0.0, 1.0);
                    if cov <= 1e-5 {
                        field[row + px] = 0.0;
                        continue;
                    }
                    cov
                } else {
                    1.0
                }
            } else {
                1.0
            };

            let Some(ty) = ty_opt else {
                field[row + px] = 0.0;
                continue;
            };

            let rx_off = page_x - anchor_x;
            let tx_opt = match repeat {
                MaskRepeat::Repeat | MaskRepeat::Round | MaskRepeat::RepeatX => {
                    Some(rx_off.rem_euclid(tw))
                }
                MaskRepeat::NoRepeat | MaskRepeat::RepeatY => {
                    (rx_off >= 0.0 && rx_off < tw).then_some(rx_off)
                }
                MaskRepeat::Space => {
                    if gap_x > 0.0 {
                        let m = rx_off.rem_euclid(stride_x);
                        (m < tw).then_some(m)
                    } else {
                        (rx_off >= 0.0 && rx_off < tw).then_some(rx_off)
                    }
                }
            };
            let Some(tx) = tx_opt else {
                field[row + px] = 0.0;
                continue;
            };

            // Evaluate bottom-to-top and composite per CSS Masking 1.
            let mut acc = 0.0f32;
            for rev_i in (0..layers.len()).rev() {
                let (ref kind, _) = layers[rev_i];
                let LayerStop { fc, tc, fp, tp } = layer_stops[rev_i];
                let val = match *kind {
                    LayerKind::Edge { rx, ry, len } | LayerKind::Linear { rx, ry, len } => {
                        let dx = tx - tw * 0.5;
                        let dy = ty - th * 0.5;
                        let dist = len * 0.5 + (dx * rx + dy * ry);
                        eval_two_stop_mask(dist, len, fc, tc, fp, tp, mode)
                    }
                    LayerKind::Radial {
                        cx,
                        cy,
                        inv_rx,
                        inv_ry,
                        ref_len,
                    } => {
                        let nx = (tx - cx) * inv_rx;
                        let ny = (ty - cy) * inv_ry;
                        let norm_r = (nx * nx + ny * ny).sqrt();
                        eval_two_stop_mask(norm_r * ref_len, ref_len, fc, tc, fp, tp, mode)
                    }
                    LayerKind::Conic { cx, cy, from_rad } => {
                        let dx = tx - cx;
                        let dy = ty - cy;
                        let a = if dx == 0.0 && dy == 0.0 {
                            0.0
                        } else {
                            dx.atan2(-dy)
                        };
                        let t = (a - from_rad).rem_euclid(TAU) / TAU;
                        eval_two_stop_mask(t, 1.0, fc, tc, fp, tp, mode)
                    }
                };
                if rev_i == layers.len() - 1 {
                    acc = val;
                } else {
                    acc = composite_mask(comp, val, acc);
                }
            }
            field[row + px] = acc * clip_cov;
        }
    }
}

#[cfg(feature = "wgpu")]
struct CachedGpuMaskEntry {
    key: u64,
    w: u32,
    h: u32,
    r8: Arc<[u8]>,
}

#[cfg(feature = "wgpu")]
thread_local! {
    static GPU_MASK_CACHE: RefCell<Vec<CachedGpuMaskEntry>> = const { RefCell::new(Vec::new()) };
}

#[cfg(feature = "wgpu")]
#[inline]
fn hash_bg_coord(h: &mut u64, coord: Option<BgCoord>) {
    match coord {
        None => fnv1a_u64(h, &[0]),
        Some(BgCoord::Px(px)) => {
            fnv1a_u64(h, &[1]);
            fnv1a_u64(h, &f32_q(px).to_le_bytes());
        }
        Some(BgCoord::Percent(p)) => {
            fnv1a_u64(h, &[2]);
            fnv1a_u64(h, &f32_q(p).to_le_bytes());
        }
    }
}

#[cfg(feature = "wgpu")]
#[allow(clippy::too_many_arguments)]
fn hash_gpu_mask_key(
    effects: &ColdEffects,
    bounds: Rectangle,
    border_widths: [f32; 4],
    border_radius: ResolvedCorners,
    user_pad: Padding,
    origin_x: f32,
    origin_y: f32,
    out_w: u32,
    out_h: u32,
    scale: f32,
) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    fnv1a_u64(&mut h, &effects.mask_flags.to_le_bytes());
    fnv1a_u64(&mut h, &[effects.mask_clip().map_or(0, |v| v as u8)]);
    fnv1a_u64(&mut h, &[effects.mask_origin().map_or(0, |v| v as u8)]);
    fnv1a_u64(&mut h, &[effects.mask_repeat().map_or(0, |v| v as u8)]);
    fnv1a_u64(&mut h, &[effects.mask_mode().map_or(0, |v| v as u8)]);
    fnv1a_u64(&mut h, &[effects.mask_type().map_or(0, |v| v as u8)]);
    fnv1a_u64(&mut h, &[effects.mask_composite().map_or(0, |v| v as u8)]);
    fnv1a_u64(&mut h, &[effects.mask_radial_shape().map_or(0, |v| v as u8)]);
    fnv1a_u64(&mut h, &[effects.mask_radial_extent().map_or(0, |v| v as u8)]);
    match effects.mask_size() {
        None => fnv1a_u64(&mut h, &[0]),
        Some(BgSize::Auto) => fnv1a_u64(&mut h, &[1]),
        Some(BgSize::Cover) => fnv1a_u64(&mut h, &[2]),
        Some(BgSize::Contain) => fnv1a_u64(&mut h, &[3]),
        Some(BgSize::Custom(dx, dy)) => {
            fnv1a_u64(&mut h, &[4]);
            for d in [dx, dy] {
                match d {
                    BgSizeDim::Auto => fnv1a_u64(&mut h, &[0]),
                    BgSizeDim::Px(v) => {
                        fnv1a_u64(&mut h, &[1]);
                        fnv1a_u64(&mut h, &f32_q(v).to_le_bytes());
                    }
                    BgSizeDim::Percent(v) => {
                        fnv1a_u64(&mut h, &[2]);
                        fnv1a_u64(&mut h, &f32_q(v).to_le_bytes());
                    }
                }
            }
        }
    }
    hash_bg_coord(&mut h, effects.mask_position_x());
    hash_bg_coord(&mut h, effects.mask_position_y());
    hash_bg_coord(&mut h, effects.mask_radial_at_x());
    hash_bg_coord(&mut h, effects.mask_radial_at_y());
    fnv1a_u64(&mut h, &f32_q(effects.mask_linear_angle().unwrap_or(0.0)).to_le_bytes());
    fnv1a_u64(&mut h, &f32_q(effects.mask_conic_angle().unwrap_or(0.0)).to_le_bytes());
    for idx in 0..7 {
        let fc = effects.mask_stop_from_color(idx);
        let tc = effects.mask_stop_to_color(idx);
        fnv1a_u64(&mut h, &[fc.r, fc.g, fc.b, fc.a, tc.r, tc.g, tc.b, tc.a]);
        hash_bg_coord(&mut h, effects.mask_stop_from_pos(idx));
        hash_bg_coord(&mut h, effects.mask_stop_to_pos(idx));
    }
    // Hash geometry relative to `(origin_x, origin_y)` so translated identical elements hit cache!
    fnv1a_u64(&mut h, &f32_q(bounds.x - origin_x).to_le_bytes());
    fnv1a_u64(&mut h, &f32_q(bounds.y - origin_y).to_le_bytes());
    fnv1a_u64(&mut h, &f32_q(bounds.width).to_le_bytes());
    fnv1a_u64(&mut h, &f32_q(bounds.height).to_le_bytes());
    for v in border_widths {
        fnv1a_u64(&mut h, &f32_q(v).to_le_bytes());
    }
    for v in border_radius.to_array() {
        fnv1a_u64(&mut h, &f32_q(v).to_le_bytes());
    }
    for v in [user_pad.top, user_pad.right, user_pad.bottom, user_pad.left] {
        fnv1a_u64(&mut h, &f32_q(v).to_le_bytes());
    }
    fnv1a_u64(&mut h, &out_w.to_le_bytes());
    fnv1a_u64(&mut h, &out_h.to_le_bytes());
    fnv1a_u64(&mut h, &f32_q(scale).to_le_bytes());
    h
}

/// Evaluates and LRU-caches the CSS Masking Level 1 scalar mask field as compact `R8Unorm` bytes
/// (`out_w * out_h` bytes, 4x smaller than RGBA8) for single-pass GPU `MASK_COMPOSITE_WGSL`.
#[cfg(feature = "wgpu")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn cached_gpu_mask_r8(
    effects: &ColdEffects,
    bounds: Rectangle,
    border_widths: [f32; 4],
    border_radius: ResolvedCorners,
    user_pad: Padding,
    origin_x: f32,
    origin_y: f32,
    out_w: u32,
    out_h: u32,
    scale: f32,
) -> Arc<[u8]> {
    let key = hash_gpu_mask_key(
        effects,
        bounds,
        border_widths,
        border_radius,
        user_pad,
        origin_x,
        origin_y,
        out_w,
        out_h,
        scale,
    );
    GPU_MASK_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(pos) = cache
            .iter()
            .position(|e| e.key == key && e.w == out_w && e.h == out_h)
        {
            let last = cache.len() - 1;
            if pos != last {
                cache[pos..].rotate_left(1);
            }
            return cache[last].r8.clone();
        }
        let w_us = out_w as usize;
        let h_us = out_h as usize;
        let r8_vec = EFFECTS_SCRATCH.with(|sc_cell| {
            let mut sc = sc_cell.borrow_mut();
            eval_mask_field(
                effects,
                bounds,
                border_widths,
                border_radius,
                user_pad,
                origin_x,
                origin_y,
                w_us,
                h_us,
                scale,
                &mut sc.mask_field,
            );
            sc.mask_field
                .iter()
                .take(w_us * h_us)
                .map(|&v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
                .collect::<Vec<u8>>()
        });
        let r8: Arc<[u8]> = Arc::from(r8_vec);
        if cache.len() >= MAX_EFFECTS_CACHE_ENTRIES {
            cache.remove(0);
        }
        cache.push(CachedGpuMaskEntry {
            key,
            w: out_w,
            h: out_h,
            r8: r8.clone(),
        });
        r8
    })
}

fn split_mask_top_level_commas(raw: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    for (i, b) in raw.bytes().enumerate() {
        match b {
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                out.push(raw[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    let tail = raw[start..].trim();
    if !tail.is_empty() {
        out.push(tail);
    }
    out
}

fn parse_mask_stop_color_and_pos(
    raw: &str,
) -> (Option<iss_core::IssColor>, Option<(f32, bool)>) {
    let trimmed = raw.trim();
    let mut parts: Vec<&str> = Vec::new();
    let mut depth = 0i32;
    let mut start: Option<usize> = None;
    for (i, b) in trimmed.bytes().enumerate() {
        match b {
            b'(' => {
                if start.is_none() {
                    start = Some(i);
                }
                depth += 1;
            }
            b')' => depth = depth.saturating_sub(1),
            b' ' | b'\t' if depth == 0 => {
                if let Some(st) = start.take() {
                    parts.push(&trimmed[st..i]);
                }
            }
            _ => {
                if start.is_none() {
                    start = Some(i);
                }
            }
        }
    }
    if let Some(st) = start {
        parts.push(&trimmed[st..]);
    }
    let mut color = None;
    let mut pos = None;
    for p in parts {
        if let Some(pct_s) = p.strip_suffix('%') {
            if let Ok(v) = pct_s.trim().parse::<f32>() {
                if v.is_finite() {
                    pos = Some((v, false));
                    continue;
                }
            }
        } else if let Some(px_s) = p.strip_suffix("px") {
            if let Ok(v) = px_s.trim().parse::<f32>() {
                if v.is_finite() {
                    pos = Some((v, true));
                    continue;
                }
            }
        }
        if color.is_none() {
            color = if p.eq_ignore_ascii_case("transparent") {
                Some(iss_core::IssColor::TRANSPARENT)
            } else {
                iss_core::parse_arbitrary_color(p)
                    .or_else(|| iss_core::color::parse_color_token(p))
            };
        }
    }
    (color, pos)
}

fn parse_mask_linear_angle(dir: &str) -> Option<f32> {
    let t = dir.trim();
    if let Some(deg_s) = t.strip_suffix("deg") {
        return deg_s.trim().parse::<f32>().ok().filter(|v| v.is_finite());
    }
    match t {
        "to top" => Some(0.0),
        "to top right" | "to right top" => Some(45.0),
        "to right" => Some(90.0),
        "to bottom right" | "to right bottom" => Some(135.0),
        "to bottom" => Some(180.0),
        "to bottom left" | "to left bottom" => Some(225.0),
        "to left" => Some(270.0),
        "to top left" | "to left top" => Some(315.0),
        _ => None,
    }
}

/// Hydrates arbitrary `mask-[linear-gradient(...)]` / `mask-[radial-gradient(...)]` /
/// `mask-[conic-gradient(...)]` strings (`TextStrSlot::MaskImageCustom`) into structured
/// [`iss_core::ColdEffects`] mask fields executed identically on `wgpu` and `tiny-skia`.
pub(crate) fn hydrate_arbitrary_mask_image(
    style: &iss_core::StyleRef<'_>,
    base: Option<iss_core::ColdEffects>,
) -> Option<iss_core::ColdEffects> {
    let Some(raw) = style.mask_arbitrary_image() else {
        return base;
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return base;
    }
    let mut out = base.unwrap_or(iss_core::ColdEffects::EMPTY);
    let set_stops = |stops: &[&str], layer: usize, eff: &mut iss_core::ColdEffects| {
        if let Some(first) = stops.first() {
            let (col, pos) = parse_mask_stop_color_and_pos(first);
            if let Some(c) = col {
                eff.mask_from_color = c;
                eff.mask_stop_color_set |= 1 << 0;
            }
            if let Some((v, is_px)) = pos {
                eff.mask_stop_pos[layer][0] = iss_core::MaskStops::encode_pos(v);
                if is_px {
                    eff.mask_stop_units |= 1u16 << (layer * 2);
                } else {
                    eff.mask_stop_units &= !(1u16 << (layer * 2));
                }
            }
        }
        if let Some(last) = stops.last() {
            let (col, pos) = parse_mask_stop_color_and_pos(last);
            if let Some(c) = col {
                eff.mask_to_color = c;
                eff.mask_stop_color_set |= 1 << 1;
            }
            if let Some((v, is_px)) = pos {
                eff.mask_stop_pos[layer][1] = iss_core::MaskStops::encode_pos(v);
                if is_px {
                    eff.mask_stop_units |= 1u16 << (layer * 2 + 1);
                } else {
                    eff.mask_stop_units &= !(1u16 << (layer * 2 + 1));
                }
            }
        }
    };

    if let Some(inner) = trimmed
        .strip_prefix("linear-gradient(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let args = split_mask_top_level_commas(inner);
        if args.len() >= 2 {
            let (angle, stop_slice) = if let Some(a) = parse_mask_linear_angle(args[0]) {
                (a, &args[1..])
            } else {
                (180.0, &args[..])
            };
            out.mask_flags =
                (out.mask_flags & !iss_core::ColdEffects::MASK_NONE) | iss_core::ColdEffects::MASK_LINEAR;
            out.mask_linear_angle_q = iss_core::ColdEffects::encode_q16(angle);
            set_stops(stop_slice, 4, &mut out);
            return Some(out);
        }
    } else if let Some(inner) = trimmed
        .strip_prefix("radial-gradient(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let args = split_mask_top_level_commas(inner);
        if args.len() >= 2 {
            let first_is_color = parse_mask_stop_color_and_pos(args[0]).0.is_some();
            let stop_slice = if first_is_color { &args[..] } else { &args[1..] };
            if !first_is_color && args[0].contains("circle") {
                out.set_mask_radial_shape(Some(iss_core::RadialShape::Circle));
            }
            out.mask_flags =
                (out.mask_flags & !iss_core::ColdEffects::MASK_NONE) | iss_core::ColdEffects::MASK_RADIAL;
            set_stops(stop_slice, 5, &mut out);
            return Some(out);
        }
    } else if let Some(inner) = trimmed
        .strip_prefix("conic-gradient(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let args = split_mask_top_level_commas(inner);
        if args.len() >= 2 {
            let (angle, stop_slice) = if let Some(rest) = args[0].strip_prefix("from ") {
                let deg = rest
                    .split_whitespace()
                    .next()
                    .and_then(|s| s.strip_suffix("deg"))
                    .and_then(|n| n.parse::<f32>().ok())
                    .unwrap_or(0.0);
                (deg, &args[1..])
            } else {
                (0.0, &args[..])
            };
            out.mask_flags =
                (out.mask_flags & !iss_core::ColdEffects::MASK_NONE) | iss_core::ColdEffects::MASK_CONIC;
            out.mask_conic_angle_q = iss_core::ColdEffects::encode_q16(angle);
            set_stops(stop_slice, 6, &mut out);
            return Some(out);
        }
    }
    base
}
