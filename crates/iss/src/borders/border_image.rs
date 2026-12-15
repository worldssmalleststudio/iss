//! W3C CSS Backgrounds & Borders Level 3 Section 6 (`border-image-*`) 9-slice renderer.
//!
//! Renders typed `border-image-source` (linear, radial, conic, repeating gradients, and URL images)
//! with exact `border-image-slice`, `border-image-width`, `border-image-outset`, and
//! `border-image-repeat` (`stretch | repeat | round | space`) identically across `wgpu` and `tiny-skia`.

use iced::advanced::image as adv_image;
use iced::widget::image as widget_image;
use iced::Rectangle;

use iss_core::values::{
    BorderImageRepeatMode, BorderImageSliceDim, PaintImage, ResolvedBorderImage,
    ResolvedBorderImageOutsetDim, ResolvedBorderImageWidthDim,
};

use super::patterned::get_or_insert_border_raster;
use super::snap_rect;
use crate::effects::{f32_q, fnv1a_u64};

const MAX_RASTER_DIM: u32 = 4096;

#[inline]
fn resolve_slice_px(dim: BorderImageSliceDim, total: f32) -> f32 {
    let v = match dim {
        BorderImageSliceDim::Number(n) => n,
        BorderImageSliceDim::Percent(p) => total * (p * 0.01),
    };
    if v.is_finite() {
        v.clamp(0.0, total)
    } else {
        0.0
    }
}

#[inline]
fn map_repeat_coord(
    u: f32,
    dst_span: f32,
    src_start: f32,
    src_span: f32,
    tile_dst_len: f32,
    mode: BorderImageRepeatMode,
) -> Option<f32> {
    if dst_span <= 0.0 || src_span <= 0.0 {
        return None;
    }
    match mode {
        BorderImageRepeatMode::Stretch => {
            let frac = (u / dst_span).clamp(0.0, 1.0);
            Some(src_start + frac * src_span)
        }
        BorderImageRepeatMode::Repeat => {
            let tile = if tile_dst_len.is_finite() && tile_dst_len > 1e-3 {
                tile_dst_len
            } else {
                dst_span
            };
            // CSS Backgrounds & Borders L3 §6.5: center the tile pattern along the edge.
            let offset = u - (dst_span - tile) * 0.5;
            let frac = offset.rem_euclid(tile) / tile;
            Some(src_start + frac * src_span)
        }
        BorderImageRepeatMode::Round => {
            let tile = if tile_dst_len.is_finite() && tile_dst_len > 1e-3 {
                tile_dst_len
            } else {
                dst_span
            };
            let n = (dst_span / tile).round().max(1.0);
            let adj_tile = dst_span / n;
            let frac = u.rem_euclid(adj_tile) / adj_tile;
            Some(src_start + frac * src_span)
        }
        BorderImageRepeatMode::Space => {
            let tile = if tile_dst_len.is_finite() && tile_dst_len > 1e-3 {
                tile_dst_len
            } else {
                dst_span
            };
            let n = (dst_span / tile).floor();
            if n < 1.0 {
                let frac = (u / dst_span).clamp(0.0, 1.0);
                return Some(src_start + frac * src_span);
            }
            let gap = (dst_span - n * tile) / (n + 1.0);
            let stride = tile + gap;
            let shifted = u - gap;
            if shifted < 0.0 || shifted >= n * stride {
                return None;
            }
            let in_cell = shifted.rem_euclid(stride);
            if in_cell >= tile {
                return None;
            }
            Some(src_start + (in_cell / tile) * src_span)
        }
    }
}

#[inline]
fn sample_rgba_bilinear(pixels: &[u8], w: u32, h: u32, x: f32, y: f32) -> [f32; 4] {
    if w == 0 || h == 0 {
        return [0.0; 4];
    }
    let wf = w as f32;
    let hf = h as f32;
    let cx = (x - 0.5).clamp(0.0, (wf - 1.0).max(0.0));
    let cy = (y - 0.5).clamp(0.0, (hf - 1.0).max(0.0));
    let x0 = cx.floor() as u32;
    let y0 = cy.floor() as u32;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let tx = cx - x0 as f32;
    let ty = cy - y0 as f32;
    let fetch = |ix: u32, iy: u32| -> [f32; 4] {
        let base = ((iy as usize) * (w as usize) + (ix as usize)) * 4;
        [
            f32::from(pixels[base]) / 255.0,
            f32::from(pixels[base + 1]) / 255.0,
            f32::from(pixels[base + 2]) / 255.0,
            f32::from(pixels[base + 3]) / 255.0,
        ]
    };
    let c00 = fetch(x0, y0);
    let c10 = fetch(x1, y0);
    let c01 = fetch(x0, y1);
    let c11 = fetch(x1, y1);
    let itx = 1.0 - tx;
    let ity = 1.0 - ty;
    let mut out = [0.0f32; 4];
    for ch in 0..4 {
        let top = c00[ch] * itx + c10[ch] * tx;
        let bot = c01[ch] * itx + c11[ch] * tx;
        out[ch] = top * ity + bot * ty;
    }
    out
}

/// Draws a CSS `border-image` around `bounds` if `border_image.source` is `Some(_)`.
/// Returns `true` when `border-image` handled the border (suppressing normal solid/dashed borders).
pub(crate) fn draw_border_image<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    border_widths: [f32; 4],
    border_image: &ResolvedBorderImage,
    opacity: f32,
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle>,
{
    let Some(ref source) = border_image.source else {
        return false;
    };
    if opacity <= 1e-4 {
        return true;
    }
    let snapped = snap_rect(bounds);
    if !snapped.width.is_finite()
        || !snapped.height.is_finite()
        || snapped.width <= 0.0
        || snapped.height <= 0.0
    {
        return true;
    }

    // 1. Border image area = border box expanded by `border-image-outset`.
    let outset_px: [f32; 4] = std::array::from_fn(|i| match border_image.outset.sides[i] {
        ResolvedBorderImageOutsetDim::Number(n) => (n * border_widths[i]).max(0.0),
        ResolvedBorderImageOutsetDim::Px(px) => px.max(0.0),
    });
    let area = Rectangle {
        x: snapped.x - outset_px[3],
        y: snapped.y - outset_px[0],
        width: (snapped.width + outset_px[3] + outset_px[1]).max(0.0),
        height: (snapped.height + outset_px[0] + outset_px[2]).max(0.0),
    };
    if area.width <= 0.0 || area.height <= 0.0 {
        return true;
    }

    // 2. Source dimensions (for CSS gradients: concrete object size == border image area).
    enum BorderImageSrcData {
        Gradient(iss_core::values::ConcreteGradient),
        Image(crate::backgrounds::CachedUrlImage),
    }
    let (src_data, src_log_w, src_log_h, is_gradient) = match source {
        PaintImage::Gradient(unit_grad) => {
            let scaled = crate::backgrounds::scale_unit_gradient(unit_grad, area.width, area.height);
            (BorderImageSrcData::Gradient(scaled), area.width, area.height, true)
        }
        PaintImage::Image(src) => {
            let Some(img) = crate::backgrounds::load_resolved_image_cached(src) else {
                return false;
            };
            let iw = img.width.max(1) as f32;
            let ih = img.height.max(1) as f32;
            (BorderImageSrcData::Image(img), iw, ih, false)
        }
    };

    // 3. Resolve slice offsets in source logical coordinates.
    let slice_log = [
        resolve_slice_px(border_image.slice.sides[0], src_log_h),
        resolve_slice_px(border_image.slice.sides[1], src_log_w),
        resolve_slice_px(border_image.slice.sides[2], src_log_h),
        resolve_slice_px(border_image.slice.sides[3], src_log_w),
    ];

    // 4. Resolve border-image-width in CSS px + W3C §6.3 overlap clamping.
    let mut bi_widths: [f32; 4] = std::array::from_fn(|i| match &border_image.width.sides[i] {
        ResolvedBorderImageWidthDim::Number(n) => (n * border_widths[i]).max(0.0),
        ResolvedBorderImageWidthDim::Length(l) => {
            let ref_dim = if i == 0 || i == 2 {
                area.height
            } else {
                area.width
            };
            l.resolve_px(ref_dim).max(0.0)
        }
        ResolvedBorderImageWidthDim::Auto => {
            if slice_log[i] > 0.0 {
                slice_log[i]
            } else {
                border_widths[i].max(0.0)
            }
        }
    });
    let mut f = 1.0f32;
    if bi_widths[3] + bi_widths[1] > area.width && (bi_widths[3] + bi_widths[1]) > 0.0 {
        f = f.min(area.width / (bi_widths[3] + bi_widths[1]));
    }
    if bi_widths[0] + bi_widths[2] > area.height && (bi_widths[0] + bi_widths[2]) > 0.0 {
        f = f.min(area.height / (bi_widths[0] + bi_widths[2]));
    }
    if f < 1.0 {
        let f = f.max(0.0);
        for w in &mut bi_widths {
            *w *= f;
        }
    }
    if !border_image.slice.fill && bi_widths.iter().all(|&w| w <= 0.0) {
        return true;
    }

    let s = crate::effects::current_render_scale().clamp(1.0, 3.0);
    let scale_q = (s * 64.0).round() as u32;
    let phys_w = (area.width * s).round().clamp(1.0, MAX_RASTER_DIM as f32) as u32;
    let phys_h = (area.height * s).round().clamp(1.0, MAX_RASTER_DIM as f32) as u32;

    let mut spec_hash: u64 = 0xcbf2_9ce4_8422_2325;
    fnv1a_u64(&mut spec_hash, b"BORDER_IMAGE_V1");
    match &src_data {
        BorderImageSrcData::Gradient(g) => {
            fnv1a_u64(&mut spec_hash, &[1]);
            fnv1a_u64(
                &mut spec_hash,
                &crate::backgrounds::hash_concrete_gradient(g).to_le_bytes(),
            );
        }
        BorderImageSrcData::Image(img) => {
            use std::hash::{Hash, Hasher};
            fnv1a_u64(&mut spec_hash, &[2]);
            fnv1a_u64(&mut spec_hash, &img.width.to_le_bytes());
            fnv1a_u64(&mut spec_hash, &img.height.to_le_bytes());
            let mut dh = std::collections::hash_map::DefaultHasher::new();
            img.handle.id().hash(&mut dh);
            fnv1a_u64(&mut spec_hash, &dh.finish().to_le_bytes());
        }
    }
    for v in slice_log {
        fnv1a_u64(&mut spec_hash, &f32_q(v).to_le_bytes());
    }
    for v in bi_widths {
        fnv1a_u64(&mut spec_hash, &f32_q(v).to_le_bytes());
    }
    fnv1a_u64(
        &mut spec_hash,
        &[
            u8::from(border_image.slice.fill),
            border_image.repeat.x as u8,
            border_image.repeat.y as u8,
        ],
    );
    fnv1a_u64(&mut spec_hash, &f32_q(opacity).to_le_bytes());

    let handle = get_or_insert_border_raster(phys_w, phys_h, scale_q, spec_hash, || {
        let byte_len = (phys_w as usize).checked_mul(phys_h as usize)?.checked_mul(4)?;
        let mut data = vec![0u8; byte_len];
        let wf = phys_w as f32;
        let hf = phys_h as f32;

        let [dt, dr, db, dl] = bi_widths.map(|v| v * s);
        let grad_phys = match &src_data {
            BorderImageSrcData::Gradient(g) => Some(crate::backgrounds::scale_concrete_gradient(g, s)),
            BorderImageSrcData::Image(_) => None,
        };
        let (src_w, src_h, st, sr, sb, sl) = if is_gradient {
            (
                wf,
                hf,
                (slice_log[0] * s).clamp(0.0, hf),
                (slice_log[1] * s).clamp(0.0, wf),
                (slice_log[2] * s).clamp(0.0, hf),
                (slice_log[3] * s).clamp(0.0, wf),
            )
        } else {
            (
                src_log_w,
                src_log_h,
                slice_log[0],
                slice_log[1],
                slice_log[2],
                slice_log[3],
            )
        };

        let mid_dst_w = (wf - dl - dr).max(0.0);
        let mid_dst_h = (hf - dt - db).max(0.0);
        let mid_src_w = (src_w - sl - sr).max(0.0);
        let mid_src_h = (src_h - st - sb).max(0.0);
        let rep_x = border_image.repeat.x;
        let rep_y = border_image.repeat.y;
        let fill = border_image.slice.fill;

        for py in 0..phys_h {
            let y = py as f32 + 0.5;
            let row_kind = if y < dt {
                0u8
            } else if y >= hf - db {
                2u8
            } else {
                1u8
            };
            for px in 0..phys_w {
                let x = px as f32 + 0.5;
                let col_kind = if x < dl {
                    0u8
                } else if x >= wf - dr {
                    2u8
                } else {
                    1u8
                };
                if row_kind == 1 && col_kind == 1 && !fill {
                    continue;
                }

                // Map destination (x, y) into source (sx, sy) per W3C 9-slice rules.
                let sx_opt = match col_kind {
                    0 => {
                        if dl > 0.0 && sl > 0.0 {
                            Some((x / dl) * sl)
                        } else {
                            None
                        }
                    }
                    2 => {
                        if dr > 0.0 && sr > 0.0 {
                            Some((src_w - sr) + ((x - (wf - dr)) / dr) * sr)
                        } else {
                            None
                        }
                    }
                    _ => {
                        let slice_h_for_tile = match row_kind {
                            0 => st,
                            2 => sb,
                            _ => mid_src_h,
                        };
                        let dst_h_for_tile = match row_kind {
                            0 => dt,
                            2 => db,
                            _ => mid_dst_h,
                        };
                        let tile_w = if slice_h_for_tile > 1e-3 {
                            mid_src_w * (dst_h_for_tile / slice_h_for_tile)
                        } else {
                            mid_dst_w
                        };
                        map_repeat_coord(x - dl, mid_dst_w, sl, mid_src_w, tile_w, rep_x)
                    }
                };
                let sy_opt = match row_kind {
                    0 => {
                        if dt > 0.0 && st > 0.0 {
                            Some((y / dt) * st)
                        } else {
                            None
                        }
                    }
                    2 => {
                        if db > 0.0 && sb > 0.0 {
                            Some((src_h - sb) + ((y - (hf - db)) / db) * sb)
                        } else {
                            None
                        }
                    }
                    _ => {
                        let slice_w_for_tile = match col_kind {
                            0 => sl,
                            2 => sr,
                            _ => mid_src_w,
                        };
                        let dst_w_for_tile = match col_kind {
                            0 => dl,
                            2 => dr,
                            _ => mid_dst_w,
                        };
                        let tile_h = if slice_w_for_tile > 1e-3 {
                            mid_src_h * (dst_w_for_tile / slice_w_for_tile)
                        } else {
                            mid_dst_h
                        };
                        map_repeat_coord(y - dt, mid_dst_h, st, mid_src_h, tile_h, rep_y)
                    }
                };
                let (Some(sx), Some(sy)) = (sx_opt, sy_opt) else {
                    continue;
                };

                let rgba_f = match (&src_data, &grad_phys) {
                    (BorderImageSrcData::Gradient(_), Some(gp)) => {
                        crate::backgrounds::eval_concrete_gradient_at(gp, sx, sy)
                    }
                    (BorderImageSrcData::Image(img), _) => {
                        sample_rgba_bilinear(&img.rgba, img.width, img.height, sx, sy)
                    }
                    _ => [0.0; 4],
                };
                let alpha = (rgba_f[3] * opacity).clamp(0.0, 1.0);
                if alpha > 0.001 {
                    let idx = ((py as usize) * (phys_w as usize) + (px as usize)) * 4;
                    data[idx] = (rgba_f[0].clamp(0.0, 1.0) * 255.0).round() as u8;
                    data[idx + 1] = (rgba_f[1].clamp(0.0, 1.0) * 255.0).round() as u8;
                    data[idx + 2] = (rgba_f[2].clamp(0.0, 1.0) * 255.0).round() as u8;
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
            area,
            area,
        );
    }
    true
}
