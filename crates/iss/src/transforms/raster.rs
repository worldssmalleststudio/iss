//! Bilinear/projective offscreen pixmap warping for 2D/3D transforms and CSS `zoom`.

#[cfg(feature = "tiny-skia")]
use std::cell::RefCell;

use iced::advanced::image as adv_image;
use iced::widget::image as widget_image;
use iced::Rectangle;

use iss_core::{BackfaceVisibility, ColdTransforms};
#[cfg(feature = "tiny-skia")]
use iss_core::TransformStyle;

use super::matrix::{compose_screen_matrix, current_perspective};
#[cfg(feature = "tiny-skia")]
use super::matrix::{perspective_ctx_for_container, Mat3, PerspectiveGuard};


#[cfg(feature = "tiny-skia")]
#[derive(Default)]
pub(super) struct TransformsScratch {
    pub(super) pm_bytes: Vec<u8>,
    pub(super) clip_mask_cache: Vec<tiny_skia::Mask>,
    pub(super) renderer_pool: Vec<iced_tiny_skia::Renderer>,
}

#[cfg(feature = "tiny-skia")]
impl TransformsScratch {
    pub(super) fn borrow_pixmap_bytes(&mut self, w: u32, h: u32) -> Option<&mut [u8]> {
        let len = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
        if self.pm_bytes.len() < len {
            self.pm_bytes.resize(len, 0);
        }
        let slice = &mut self.pm_bytes[..len];
        slice.fill(0);
        Some(slice)
    }

    pub(super) fn take_clip_mask(&mut self, w: u32, h: u32) -> Option<tiny_skia::Mask> {
        if let Some(pos) = self
            .clip_mask_cache
            .iter()
            .position(|m| m.width() == w && m.height() == h)
        {
            let mut m = self.clip_mask_cache.remove(pos);
            m.clear();
            return Some(m);
        }
        tiny_skia::Mask::new(w, h)
    }

    pub(super) fn recycle_clip_mask(&mut self, mask: tiny_skia::Mask) {
        if self.clip_mask_cache.len() >= 4 {
            self.clip_mask_cache.remove(0);
        }
        self.clip_mask_cache.push(mask);
    }

    pub(super) fn take_renderer(
        &mut self,
        default_font: iced::Font,
        default_size: iced::Pixels,
    ) -> iced_tiny_skia::Renderer {
        use iced::advanced::Renderer as CoreRenderer;
        if let Some(mut r) = self.renderer_pool.pop() {
            r.reset(Rectangle::INFINITE);
            r
        } else {
            iced_tiny_skia::Renderer::new(default_font, default_size)
        }
    }

    pub(super) fn recycle_renderer(&mut self, mut r: iced_tiny_skia::Renderer) {
        use iced::advanced::Renderer as CoreRenderer;
        r.reset(Rectangle::INFINITE);
        if self.renderer_pool.len() < 4 {
            self.renderer_pool.push(r);
        }
    }
}

#[cfg(feature = "tiny-skia")]
thread_local! {
    static TRANSFORMS_SCRATCH: RefCell<TransformsScratch> = RefCell::new(TransformsScratch::default());
}

/// Samples premultiplied BGRA8 source pixmap `(w, h)` at continuous pixel coordinate `(fx, fy)`
/// with bilinear interpolation and zero-alpha outside boundary (for crisp anti-aliased rotated edges).
#[cfg(feature = "tiny-skia")]
#[inline]
fn sample_bilinear_bgra_premul(src: &[u8], w: isize, h: isize, fx: f32, fy: f32) -> [f32; 4] {
    let gx = fx - 0.5;
    let gy = fy - 0.5;
    let x0 = gx.floor() as isize;
    let y0 = gy.floor() as isize;
    let tx = gx - (x0 as f32);
    let ty = gy - (y0 as f32);
    let inv_tx = 1.0 - tx;
    let inv_ty = 1.0 - ty;
    let w00 = inv_tx * inv_ty;
    let w10 = tx * inv_ty;
    let w01 = inv_tx * ty;
    let w11 = tx * ty;

    const INV255: f32 = 1.0 / 255.0;

    // Fast interior path: all 4 neighbors strictly in-bounds (1 branch instead of 4).
    if x0 >= 0 && y0 >= 0 && x0 + 1 < w && y0 + 1 < h {
        let wu = w as usize;
        let row0 = (y0 as usize * wu + x0 as usize) * 4;
        let row1 = row0 + wu * 4;
        let r = f32::from(src[row0 + 2]) * w00
            + f32::from(src[row0 + 6]) * w10
            + f32::from(src[row1 + 2]) * w01
            + f32::from(src[row1 + 6]) * w11;
        let g = f32::from(src[row0 + 1]) * w00
            + f32::from(src[row0 + 5]) * w10
            + f32::from(src[row1 + 1]) * w01
            + f32::from(src[row1 + 5]) * w11;
        let b = f32::from(src[row0]) * w00
            + f32::from(src[row0 + 4]) * w10
            + f32::from(src[row1]) * w01
            + f32::from(src[row1 + 4]) * w11;
        let a = f32::from(src[row0 + 3]) * w00
            + f32::from(src[row0 + 7]) * w10
            + f32::from(src[row1 + 3]) * w01
            + f32::from(src[row1 + 7]) * w11;
        return [r * INV255, g * INV255, b * INV255, a * INV255];
    }

    let x1 = x0 + 1;
    let y1 = y0 + 1;
    let fetch = |x: isize, y: isize| -> [f32; 4] {
        if x < 0 || y < 0 || x >= w || y >= h {
            return [0.0; 4];
        }
        let base = ((y * w + x) as usize) * 4;
        [
            f32::from(src[base + 2]) * INV255,
            f32::from(src[base + 1]) * INV255,
            f32::from(src[base]) * INV255,
            f32::from(src[base + 3]) * INV255,
        ]
    };

    let c00 = fetch(x0, y0);
    let c10 = fetch(x1, y0);
    let c01 = fetch(x0, y1);
    let c11 = fetch(x1, y1);

    [
        c00[0] * w00 + c10[0] * w10 + c01[0] * w01 + c11[0] * w11,
        c00[1] * w00 + c10[1] * w10 + c01[1] * w01 + c11[1] * w11,
        c00[2] * w00 + c10[2] * w10 + c01[2] * w01 + c11[2] * w11,
        c00[3] * w00 + c10[3] * w10 + c01[3] * w01 + c11[3] * w11,
    ]
}

/// Unpremultiplies and writes one RGBA8 destination pixel.
#[cfg(feature = "tiny-skia")]
#[inline]
fn write_unpremul_pixel(out: &mut [u8], base: usize, acc: [f32; 4]) {
    let a = acc[3].clamp(0.0, 1.0);
    let out_a = (a * 255.0).round() as u8;
    if out_a == 0 {
        return;
    }
    let scale = 255.0 / a;
    out[base] = (acc[0] * scale).round().clamp(0.0, 255.0) as u8;
    out[base + 1] = (acc[1] * scale).round().clamp(0.0, 255.0) as u8;
    out[base + 2] = (acc[2] * scale).round().clamp(0.0, 255.0) as u8;
    out[base + 3] = out_a;
}

/// Warps premultiplied BGRA8 source pixmap `(cap_w, cap_h)` into RGBA8 destination `(dst_w, dst_h)`
/// using pre-folded `h_pix = S(ss) * T(-src_x0, -src_y0) * H_inv`:
/// - Uses a **division-free 2D affine fast path** with hoisted incremental stepping when `w == const`
/// - Uses **hoisted incremental homogeneous stepping** (`u += du_dx, v += dv_dx, w += dw_dx`) for 3D perspective.
#[cfg(feature = "tiny-skia")]
#[allow(clippy::too_many_arguments)]
fn warp_pixmap_into_rgba(
    src: &[u8],
    cap_w: u32,
    cap_h: u32,
    dst_x0: f32,
    dst_y0: f32,
    dst_w: u32,
    dst_h: u32,
    ss: u32,
    h_pix: Mat3,
) -> Vec<u8> {
    let cw_i = cap_w as isize;
    let ch_i = cap_h as isize;
    let max_fx = (cw_i as f32) + 1.0;
    let max_fy = (ch_i as f32) + 1.0;
    let dw = dst_w as usize;
    let dh = dst_h as usize;
    let mut out = vec![0u8; dw * dh * 4];

    if let Some([a00, a01, a02, a10, a11, a12]) = h_pix.as_affine_2d() {
        // 2D Affine division-free fast path: zero divisions & zero matrix multiplies inside the scanline loop.
        if ss == 2 {
            let hx_fx = a00 * 0.5;
            let hx_fy = a10 * 0.5;
            let hy_fx = a01 * 0.5;
            let hy_fy = a11 * 0.5;
            let sx0 = dst_x0 + 0.25;
            for py in 0..dh {
                let sy = dst_y0 + (py as f32) + 0.25;
                let mut fx = a00 * sx0 + a01 * sy + a02;
                let mut fy = a10 * sx0 + a11 * sy + a12;
                let row_off = py * dw;
                for px in 0..dw {
                    let mut acc = [0.0f32; 4];
                    let pts = [
                        (fx, fy),
                        (fx + hx_fx, fy + hx_fy),
                        (fx + hy_fx, fy + hy_fy),
                        (fx + hx_fx + hy_fx, fy + hx_fy + hy_fy),
                    ];
                    for (px_f, py_f) in pts {
                        if px_f >= -1.0 && py_f >= -1.0 && px_f <= max_fx && py_f <= max_fy {
                            let c = sample_bilinear_bgra_premul(src, cw_i, ch_i, px_f, py_f);
                            acc[0] += c[0] * 0.25;
                            acc[1] += c[1] * 0.25;
                            acc[2] += c[2] * 0.25;
                            acc[3] += c[3] * 0.25;
                        }
                    }
                    write_unpremul_pixel(&mut out, (row_off + px) * 4, acc);
                    fx += a00;
                    fy += a10;
                }
            }
        } else {
            let sx0 = dst_x0 + 0.5;
            for py in 0..dh {
                let sy = dst_y0 + (py as f32) + 0.5;
                let mut fx = a00 * sx0 + a01 * sy + a02;
                let mut fy = a10 * sx0 + a11 * sy + a12;
                let row_off = py * dw;
                for px in 0..dw {
                    if fx >= -1.0 && fy >= -1.0 && fx <= max_fx && fy <= max_fy {
                        let c = sample_bilinear_bgra_premul(src, cw_i, ch_i, fx, fy);
                        write_unpremul_pixel(&mut out, (row_off + px) * 4, c);
                    }
                    fx += a00;
                    fy += a10;
                }
            }
        }
        return out;
    }

    // 3D Projective path: hoisted incremental homogeneous scanline stepping (`u += du_dx, v += dv_dx, w += dw_dx`).
    let hm = h_pix.0;
    let (du_dx, du_dy, u_c) = (hm[0], hm[1], hm[2]);
    let (dv_dx, dv_dy, v_c) = (hm[3], hm[4], hm[5]);
    let (dw_dx, dw_dy, w_c) = (hm[6], hm[7], hm[8]);

    if ss == 2 {
        let (hx_u, hx_v, hx_w) = (du_dx * 0.5, dv_dx * 0.5, dw_dx * 0.5);
        let (hy_u, hy_v, hy_w) = (du_dy * 0.5, dv_dy * 0.5, dw_dy * 0.5);
        let sx0 = dst_x0 + 0.25;
        for py in 0..dh {
            let sy = dst_y0 + (py as f32) + 0.25;
            let mut u = du_dx * sx0 + du_dy * sy + u_c;
            let mut v = dv_dx * sx0 + dv_dy * sy + v_c;
            let mut w = dw_dx * sx0 + dw_dy * sy + w_c;
            let row_off = py * dw;
            for px in 0..dw {
                let mut acc = [0.0f32; 4];
                let samples = [
                    (u, v, w),
                    (u + hx_u, v + hx_v, w + hx_w),
                    (u + hy_u, v + hy_v, w + hy_w),
                    (u + hx_u + hy_u, v + hx_v + hy_v, w + hx_w + hy_w),
                ];
                for (su, sv, sw) in samples {
                    if sw.abs() < 1e-6 {
                        continue;
                    }
                    let inv_w = 1.0 / sw;
                    let fx = su * inv_w;
                    let fy = sv * inv_w;
                    if fx >= -1.0 && fy >= -1.0 && fx <= max_fx && fy <= max_fy {
                        let c = sample_bilinear_bgra_premul(src, cw_i, ch_i, fx, fy);
                        acc[0] += c[0] * 0.25;
                        acc[1] += c[1] * 0.25;
                        acc[2] += c[2] * 0.25;
                        acc[3] += c[3] * 0.25;
                    }
                }
                write_unpremul_pixel(&mut out, (row_off + px) * 4, acc);
                u += du_dx;
                v += dv_dx;
                w += dw_dx;
            }
        }
    } else {
        let sx0 = dst_x0 + 0.5;
        for py in 0..dh {
            let sy = dst_y0 + (py as f32) + 0.5;
            let mut u = du_dx * sx0 + du_dy * sy + u_c;
            let mut v = dv_dx * sx0 + dv_dy * sy + v_c;
            let mut w = dw_dx * sx0 + dw_dy * sy + w_c;
            let row_off = py * dw;
            for px in 0..dw {
                if w.abs() >= 1e-6 {
                    let inv_w = 1.0 / w;
                    let fx = u * inv_w;
                    let fy = v * inv_w;
                    if fx >= -1.0 && fy >= -1.0 && fx <= max_fx && fy <= max_fy {
                        let c = sample_bilinear_bgra_premul(src, cw_i, ch_i, fx, fy);
                        write_unpremul_pixel(&mut out, (row_off + px) * 4, c);
                    }
                }
                u += du_dx;
                v += dv_dx;
                w += dw_dx;
            }
        }
    }
    out
}

/// Captures an element subtree and renders it through its composed 2D/3D projective transform
/// matrix (with `backface-hidden` culling, division-free affine fast path + incremental projective
/// warp, and 2x supersampling for rotated/scaled/3D elements).
///
/// Returns `true` when handled (either culled or rendered); returns `false` on non-`tiny-skia`
/// (`wgpu`) backends when the caller should fall back to normal drawing.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_subtree_with_transform<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    tr: &ColdTransforms,
    arbitrary_raw: Option<&str>,
    viewport: &Rectangle,
    draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    let parent_persp = current_perspective();
    let (m, local_det3) = compose_screen_matrix(tr, arbitrary_raw, bounds, parent_persp);
    let h = m.planar_homography();

    // `backface-hidden` culling works on ALL backends (tiny-skia AND wgpu), matching Chromium
    // for both 3D flips (`rotate-y-180` -> hidden) and 2D mirror scales (`-scale-x-100` -> visible).
    if tr.backface_visibility() == Some(BackfaceVisibility::Hidden)
        && h.is_backface_at(
            bounds.x + bounds.width * 0.5,
            bounds.y + bounds.height * 0.5,
            local_det3,
        )
    {
        return true;
    }

    #[cfg(feature = "tiny-skia")]
    {
        // Pure 2D translation fast path: render directly via `with_translation` with zero bitmap overhead!
        if let Some((dx, dy)) = h.pure_translation() {
            if dx.abs() < 1e-4 && dy.abs() < 1e-4 {
                return false;
            }
            let shift = iced::Vector::new(dx, dy);
            let shifted_vp = Rectangle {
                x: viewport.x - dx,
                y: viewport.y - dy,
                width: viewport.width,
                height: viewport.height,
            };
            renderer.with_translation(shift, |r| {
                draw_fn(r, &shifted_vp);
            });
            return true;
        }

        let (default_font, default_size) = {
            use iced::advanced::text::Renderer as _;
            let Some(skia) = crate::effects::downcast_skia_mut(renderer) else {
                return false;
            };
            (skia.default_font(), skia.default_size())
        };

        let Some(h_inv) = h.inverse() else {
            return true;
        };

        // Source capture rect (include modest margin for shadows/outlines/overflowing strokes).
        let pad = 4.0f32;
        let src_x0 = (bounds.x - pad).floor();
        let src_y0 = (bounds.y - pad).floor();
        let src_x1 = (bounds.x + bounds.width + pad).ceil();
        let src_y1 = (bounds.y + bounds.height + pad).ceil();
        let src_w = (src_x1 - src_x0).clamp(0.0, 1024.0) as u32;
        let src_h = (src_y1 - src_y0).clamp(0.0, 1024.0) as u32;
        if src_w == 0 || src_h == 0 {
            return true;
        }

        // Compute destination bounding box from projected corners of `src_rect`.
        let corners = [
            (src_x0, src_y0),
            (src_x1, src_y0),
            (src_x1, src_y1),
            (src_x0, src_y1),
        ];
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for (cx, cy) in corners {
            if let Some((px, py, pw)) = h.project(cx, cy) {
                if pw > 1e-3 {
                    min_x = min_x.min(px);
                    min_y = min_y.min(py);
                    max_x = max_x.max(px);
                    max_y = max_y.max(py);
                }
            }
        }
        if !min_x.is_finite() || !max_x.is_finite() {
            return true;
        }

        let vp_x0 = viewport.x.floor();
        let vp_y0 = viewport.y.floor();
        let vp_x1 = (viewport.x + viewport.width).ceil();
        let vp_y1 = (viewport.y + viewport.height).ceil();

        let dst_x0 = (min_x.floor() - 1.0).max(vp_x0);
        let dst_y0 = (min_y.floor() - 1.0).max(vp_y0);
        let dst_x1 = (max_x.ceil() + 1.0).min(vp_x1);
        let dst_y1 = (max_y.ceil() + 1.0).min(vp_y1);
        let dst_w = (dst_x1 - dst_x0).clamp(0.0, 2048.0) as u32;
        let dst_h = (dst_y1 - dst_y0).clamp(0.0, 2048.0) as u32;
        if dst_w == 0 || dst_h == 0 {
            return true;
        }

        // 2x supersampling for crisp anti-aliased edges and sharp rotated/3D text.
        let ss: u32 = if src_w <= 512 && src_h <= 512 { 2 } else { 1 };
        let cap_w = src_w * ss;
        let cap_h = src_h * ss;

        let mut offscreen = TRANSFORMS_SCRATCH
            .with(|sc_cell| sc_cell.borrow_mut().take_renderer(default_font, default_size));
        let local_vp = Rectangle {
            x: 0.0,
            y: 0.0,
            width: src_w as f32,
            height: src_h as f32,
        };
        let child_vp = Rectangle {
            x: src_x0,
            y: src_y0,
            width: src_w as f32,
            height: src_h as f32,
        };

        // Propagate own perspective if this element ALSO sets `perspective-*` for its children;
        // otherwise flatten perspective unless `transform-3d`.
        let child_persp = perspective_ctx_for_container(tr, bounds).or_else(|| {
            if tr.transform_style() == Some(TransformStyle::Preserve3d) {
                parent_persp
            } else {
                None
            }
        });
        let _p_guard = PerspectiveGuard::push(child_persp);

        {
            let skia = crate::effects::downcast_skia_mut(renderer).expect("checked");
            std::mem::swap(skia, &mut offscreen);
        }
        renderer.with_translation(iced::Vector::new(-src_x0, -src_y0), |r| {
            draw_fn(r, &child_vp);
        });
        {
            let skia = crate::effects::downcast_skia_mut(renderer).expect("checked");
            std::mem::swap(skia, &mut offscreen);
        }

        // Pre-fold `S(ss) * T(-src_x0, -src_y0)` directly into `h_inv` once before scanlines.
        let ss_f = ss as f32;
        let src_to_pix = Mat3([
            ss_f, 0.0, -src_x0 * ss_f, //
            0.0, ss_f, -src_y0 * ss_f, //
            0.0, 0.0, 1.0,
        ]);
        let h_pix = src_to_pix.mul(h_inv);

        let rgba = TRANSFORMS_SCRATCH.with(|sc_cell| {
            let mut sc = sc_cell.borrow_mut();
            let mut clip_mask = sc.take_clip_mask(cap_w, cap_h)?;
            let byte_len = (cap_w as usize).checked_mul(cap_h as usize)?.checked_mul(4)?;
            let pm_slice = sc.borrow_pixmap_bytes(cap_w, cap_h)?;
            let mut pixmap = tiny_skia::PixmapMut::from_bytes(pm_slice, cap_w, cap_h)?;
            let vp = iced_graphics::Viewport::with_physical_size(
                iced::Size::new(cap_w, cap_h),
                ss as f32,
            );
            offscreen.draw(
                &mut pixmap,
                &mut clip_mask,
                &vp,
                &[local_vp],
                iced::Color::TRANSPARENT,
            );
            sc.recycle_clip_mask(clip_mask);
            sc.recycle_renderer(offscreen);

            let src = &sc.pm_bytes[..byte_len];
            Some(warp_pixmap_into_rgba(
                src, cap_w, cap_h, dst_x0, dst_y0, dst_w, dst_h, ss, h_pix,
            ))
        });

        if let Some(rgba) = rgba {
            let handle = widget_image::Handle::from_rgba(dst_w, dst_h, rgba);
            let draw_rect = Rectangle {
                x: dst_x0,
                y: dst_y0,
                width: dst_w as f32,
                height: dst_h as f32,
            };
            renderer.draw_image(
                adv_image::Image::new(handle)
                    .filter_method(adv_image::FilterMethod::Nearest)
                    .snap(true),
                draw_rect,
                draw_rect,
            );
        }
        true
    }
    #[cfg(not(feature = "tiny-skia"))]
    {
        let _ = (renderer, viewport, draw_fn);
        false
    }
}

/// Renders an element subtree scaled by CSS `zoom` (`zoom_factor != 1.0`) using crisp vector
/// scale-factor rendering into an offscreen `tiny-skia` pixmap and blitting 1:1 into the zoomed
/// layout rectangle `(dst_x, dst_y, unzoomed_w * zoom, unzoomed_h * zoom)`.
pub(crate) fn draw_subtree_with_zoom<Renderer>(
    renderer: &mut Renderer,
    unzoomed_bounds: Rectangle,
    zoom: f32,
    draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    if zoom <= 1e-4 {
        return true;
    }
    #[cfg(feature = "tiny-skia")]
    {
        let (default_font, default_size) = {
            use iced::advanced::text::Renderer as _;
            let Some(skia) = crate::effects::downcast_skia_mut(renderer) else {
                return false;
            };
            (skia.default_font(), skia.default_size())
        };
        let phys_w = (unzoomed_bounds.width * zoom).round().clamp(0.0, 2048.0) as u32;
        let phys_h = (unzoomed_bounds.height * zoom).round().clamp(0.0, 2048.0) as u32;
        if phys_w == 0 || phys_h == 0 {
            return true;
        }

        let mut offscreen = TRANSFORMS_SCRATCH
            .with(|sc_cell| sc_cell.borrow_mut().take_renderer(default_font, default_size));
        let local_vp = Rectangle {
            x: 0.0,
            y: 0.0,
            width: unzoomed_bounds.width.ceil().max(1.0),
            height: unzoomed_bounds.height.ceil().max(1.0),
        };
        let child_vp = Rectangle {
            x: unzoomed_bounds.x,
            y: unzoomed_bounds.y,
            width: local_vp.width,
            height: local_vp.height,
        };

        {
            let skia = crate::effects::downcast_skia_mut(renderer).expect("checked");
            std::mem::swap(skia, &mut offscreen);
        }
        renderer.with_translation(
            iced::Vector::new(-unzoomed_bounds.x, -unzoomed_bounds.y),
            |r| {
                draw_fn(r, &child_vp);
            },
        );
        {
            let skia = crate::effects::downcast_skia_mut(renderer).expect("checked");
            std::mem::swap(skia, &mut offscreen);
        }

        let rgba = TRANSFORMS_SCRATCH.with(|sc_cell| {
            let mut sc = sc_cell.borrow_mut();
            let mut clip_mask = sc.take_clip_mask(phys_w, phys_h)?;
            let byte_len = (phys_w as usize).checked_mul(phys_h as usize)?.checked_mul(4)?;
            let pm_slice = sc.borrow_pixmap_bytes(phys_w, phys_h)?;
            let mut pixmap = tiny_skia::PixmapMut::from_bytes(pm_slice, phys_w, phys_h)?;
            let vp = iced_graphics::Viewport::with_physical_size(
                iced::Size::new(phys_w, phys_h),
                zoom,
            );
            offscreen.draw(
                &mut pixmap,
                &mut clip_mask,
                &vp,
                &[local_vp],
                iced::Color::TRANSPARENT,
            );
            sc.recycle_clip_mask(clip_mask);
            sc.recycle_renderer(offscreen);

            let src = &sc.pm_bytes[..byte_len];
            let mut out = vec![0u8; byte_len];
            for i in (0..byte_len).step_by(4) {
                let a = src[i + 3];
                if a == 0 {
                    continue;
                }
                if a == 255 {
                    out[i] = src[i + 2];
                    out[i + 1] = src[i + 1];
                    out[i + 2] = src[i];
                    out[i + 3] = 255;
                } else {
                    let inv_a = 255.0 / f32::from(a);
                    out[i] = (f32::from(src[i + 2]) * inv_a).round().min(255.0) as u8;
                    out[i + 1] = (f32::from(src[i + 1]) * inv_a).round().min(255.0) as u8;
                    out[i + 2] = (f32::from(src[i]) * inv_a).round().min(255.0) as u8;
                    out[i + 3] = a;
                }
            }
            Some(out)
        });

        if let Some(rgba) = rgba {
            let handle = widget_image::Handle::from_rgba(phys_w, phys_h, rgba);
            let draw_rect = Rectangle {
                x: unzoomed_bounds.x.round(),
                y: unzoomed_bounds.y.round(),
                width: phys_w as f32,
                height: phys_h as f32,
            };
            renderer.draw_image(
                adv_image::Image::new(handle)
                    .filter_method(adv_image::FilterMethod::Nearest)
                    .snap(true),
                draw_rect,
                draw_rect,
            );
        }
        true
    }
    #[cfg(not(feature = "tiny-skia"))]
    {
        let _ = (renderer, unzoomed_bounds, zoom, draw_fn);
        false
    }
}
