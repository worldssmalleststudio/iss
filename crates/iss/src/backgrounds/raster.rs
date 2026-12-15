//! Software RGBA gradient rasterizer (linear, radial, conic, repeating, N-stop, and rounded clip).

use iced::Color;
use iss_core::values::{ComputedBgLayer, ConcreteGradient};
use iss_core::{BgBlendMode, BgSize, BgSizeDim, ResolvedCorners};

use crate::effects::rounded_rect_sdf;
use crate::effects::tiling::{
    bg_repeat_axes, compute_tile_grid, sample_tile_axis, TileGridLayout,
};
use super::color_interp::{eval_concrete_gradient_stops, eval_concrete_gradient_t};

/// Computes the CSS tile grid layout for a gradient background layer inside `clip_rect`
/// with origin offset `(origin_off_x, origin_off_y)` and origin size `(origin_w, origin_h)`.
#[inline]
pub(super) fn resolve_tile_layout(
    layer: &ComputedBgLayer,
    origin_off_x: f32,
    origin_off_y: f32,
    origin_w: f32,
    origin_h: f32,
) -> TileGridLayout {
    let (raw_tw, raw_th) = match layer.size {
        BgSize::Auto | BgSize::Cover | BgSize::Contain => (origin_w, origin_h),
        BgSize::Custom(dx, dy) => {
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
    let (rep_x, rep_y) = bg_repeat_axes(layer.repeat);
    compute_tile_grid(
        origin_off_x,
        origin_off_y,
        origin_w,
        origin_h,
        raw_tw,
        raw_th,
        rep_x,
        rep_y,
        &layer.position,
    )
}

/// Rasterizes a resolved [`ConcreteGradient`] (linear/radial/conic, repeating, arbitrary N stops,
/// double-position hard stops, transition hints) into straight RGBA8 pixels for `tiny-skia` or
/// `bg-blend-*`.
#[allow(clippy::too_many_arguments)]
pub(super) fn rasterize_concrete_gradient_rgba(
    grad: &ConcreteGradient,
    w: u32,
    h: u32,
    clip_radii: ResolvedCorners,
    tw: f32,
    th: f32,
    anchor_x: f32,
    anchor_y: f32,
    stride_x: f32,
    stride_y: f32,
    repeat_x: bool,
    repeat_y: bool,
    blend_base: Option<(Color, BgBlendMode)>,
    opacity: f32,
) -> Vec<u8> {
    let wf = w as f32;
    let hf = h as f32;
    let has_radii = !clip_radii.is_zero();
    let radii_arr = clip_radii.to_array();
    let max_top_r = radii_arr[0].max(radii_arr[1]) + 1.5;
    let max_bot_r = radii_arr[2].max(radii_arr[3]) + 1.5;
    let max_left_r = radii_arr[0].max(radii_arr[3]) + 1.5;
    let max_right_r = radii_arr[1].max(radii_arr[2]) + 1.5;

    let space_gap_x = (stride_x - tw).max(0.0);
    let space_gap_y = (stride_y - th).max(0.0);
    let fast_x_no_wrap = space_gap_x <= 0.0 && anchor_x <= 0.5 && (wf - 0.5 - anchor_x) < tw;
    let fast_y_no_wrap = space_gap_y <= 0.0 && anchor_y <= 0.5 && (hf - 0.5 - anchor_y) < th;

    // Use exact per-pixel analytical stop evaluation for repeating or hard-stop gradients
    // (preserves razor-sharp edges on e.g. 4px repeating barcodes); use 256-entry LUT for smooth ones.
    let stops = grad.stops.as_slice();
    let has_hard_stop = stops
        .windows(2)
        .any(|pair| (pair[1].t - pair[0].t).abs() < 0.005);
    let use_lut = !grad.repeating && !has_hard_stop && stops.len() <= 16;
    let mut lut = [[0.0f32; 4]; 257];
    if use_lut {
        for (i, slot) in lut.iter_mut().enumerate() {
            *slot = eval_concrete_gradient_stops(grad, (i as f32) / 256.0);
        }
    }

    let mut out = vec![0u8; (w * h * 4) as usize];
    for py in 0..h {
        let y = py as f32 + 0.5;
        let ry = y - anchor_y;
        let near_y_corner = has_radii && (y < max_top_r || y > (hf - max_bot_r));

        let ty_opt = if fast_y_no_wrap {
            Some(ry)
        } else {
            sample_tile_axis(ry, th, stride_y, repeat_y)
        };

        let row_base = (py * w * 4) as usize;
        let Some(ty) = ty_opt else {
            if let Some((bc, _)) = blend_base {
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
            let rx = x - anchor_x;
            let tx_opt = if fast_x_no_wrap {
                Some(rx)
            } else {
                sample_tile_axis(rx, tw, stride_x, repeat_x)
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

            let t = eval_concrete_gradient_t(grad, tx, ty);
            let [gr, gg, gb, ga] = if use_lut {
                let clamped = t.clamp(0.0, 1.0);
                let scaled = clamped * 256.0;
                let idx = (scaled as usize).min(255);
                let frac = scaled - idx as f32;
                let c0 = lut[idx];
                let c1 = lut[idx + 1];
                [
                    c0[0] + (c1[0] - c0[0]) * frac,
                    c0[1] + (c1[1] - c0[1]) * frac,
                    c0[2] + (c1[2] - c0[2]) * frac,
                    c0[3] + (c1[3] - c0[3]) * frac,
                ]
            } else {
                eval_concrete_gradient_stops(grad, t)
            };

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

/// Prepared background layer (gradient or tiled/positioned raster image) ready for fast
/// per-pixel sampling in `clip_rect`-local coordinates (used by both the unified multi-layer
/// `background-blend-mode` / rounded-clipped image compositor and 2D `bg-clip-text`).
pub(super) enum PreparedBgSource {
    Gradient {
        grad: ConcreteGradient,
        tw: f32,
        th: f32,
        anchor_x: f32,
        anchor_y: f32,
        stride_x: f32,
        stride_y: f32,
        repeat_x: bool,
        repeat_y: bool,
    },
    Image {
        img: super::CachedUrlImage,
        tw: f32,
        th: f32,
        anchor_x: f32,
        anchor_y: f32,
        stride_x: f32,
        stride_y: f32,
        repeat_x: bool,
        repeat_y: bool,
    },
}

pub(super) struct PreparedBgLayer {
    pub(super) source: PreparedBgSource,
    pub(super) blend: BgBlendMode,
}

#[inline]
pub(super) fn sample_prepared_bg_layer(layer: &PreparedBgLayer, x: f32, y: f32) -> [f32; 4] {
    match &layer.source {
        PreparedBgSource::Gradient {
            grad,
            tw,
            th,
            anchor_x,
            anchor_y,
            stride_x,
            stride_y,
            repeat_x,
            repeat_y,
        } => {
            let rx = x - anchor_x;
            let ry = y - anchor_y;
            let tx_opt = sample_tile_axis(rx, *tw, *stride_x, *repeat_x);
            let ty_opt = sample_tile_axis(ry, *th, *stride_y, *repeat_y);
            let (Some(tx), Some(ty)) = (tx_opt, ty_opt) else {
                return [0.0; 4];
            };
            let t = eval_concrete_gradient_t(grad, tx, ty);
            eval_concrete_gradient_stops(grad, t)
        }
        PreparedBgSource::Image {
            img,
            tw,
            th,
            anchor_x,
            anchor_y,
            stride_x,
            stride_y,
            repeat_x,
            repeat_y,
        } => super::url_image::sample_cached_image_at(
            img, x, y, *tw, *th, *anchor_x, *anchor_y, *stride_x, *stride_y, *repeat_x, *repeat_y,
        ),
    }
}

/// Evaluates `bg_color` + all `layers` back-to-front at `clip_rect`-local point `(x, y)` using
/// exact W3C `background-blend-mode` compositing.
#[inline]
pub(super) fn eval_prepared_bg_stack_at(
    bg_color: Option<Color>,
    layers_back_to_front: &[PreparedBgLayer],
    x: f32,
    y: f32,
) -> [f32; 4] {
    let mut acc = match bg_color {
        Some(c) if c.a > 0.0 => [c.r, c.g, c.b, c.a],
        _ => [0.0; 4],
    };
    for layer in layers_back_to_front {
        let src = sample_prepared_bg_layer(layer, x, y);
        if src[3] <= 1e-6 {
            continue;
        }
        acc = crate::effects::blend_rgba(crate::effects::bg_to_mix_blend(layer.blend), acc, src);
    }
    acc
}

/// Rasterizes a full multi-layer background stack (`bg_color` + gradients + tiled/positioned
/// URL images + per-layer `background-blend-mode`) into ONE straight-RGBA8 buffer clipped
/// analytically to `clip_radii` SDF, guaranteeing zero tile bleed and identical rounded corners
/// across both `wgpu` and `tiny-skia`.
pub(super) fn rasterize_composited_bg_stack_rgba(
    w: u32,
    h: u32,
    clip_radii: iss_core::ResolvedEllipticalCorners,
    bg_color: Option<Color>,
    layers_back_to_front: &[PreparedBgLayer],
    opacity: f32,
) -> Vec<u8> {
    let wf = w as f32;
    let hf = h as f32;
    let clamped = clip_radii.clamp_for_size(wf, hf);
    let has_radii = !clamped.is_zero();
    let max_top_r = clamped.ry[0].max(clamped.ry[1]) + 1.5;
    let max_bot_r = clamped.ry[2].max(clamped.ry[3]) + 1.5;
    let max_left_r = clamped.rx[0].max(clamped.rx[3]) + 1.5;
    let max_right_r = clamped.rx[1].max(clamped.rx[2]) + 1.5;

    let mut out = vec![0u8; (w * h * 4) as usize];
    for py in 0..h {
        let y = py as f32 + 0.5;
        let near_y_corner = has_radii && (y < max_top_r || y > (hf - max_bot_r));
        let row_base = (py * w * 4) as usize;
        for px in 0..w {
            let x = px as f32 + 0.5;
            let cov = if near_y_corner && (x < max_left_r || x > (wf - max_right_r)) {
                crate::effects::shadows::smooth_elliptical_coverage(clamped, x, y, wf, hf)
            } else {
                1.0
            };
            if cov <= 0.0 {
                continue;
            }
            let acc = eval_prepared_bg_stack_at(bg_color, layers_back_to_front, x, y);
            let a = (acc[3] * cov * opacity).clamp(0.0, 1.0);
            if a <= 1e-6 {
                continue;
            }
            let off = row_base + (px * 4) as usize;
            out[off] = (acc[0].clamp(0.0, 1.0) * 255.0).round() as u8;
            out[off + 1] = (acc[1].clamp(0.0, 1.0) * 255.0).round() as u8;
            out[off + 2] = (acc[2].clamp(0.0, 1.0) * 255.0).round() as u8;
            out[off + 3] = (a * 255.0).round() as u8;
        }
    }
    out
}
