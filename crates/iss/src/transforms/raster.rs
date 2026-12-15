//! Bilinear/projective offscreen pixmap warping for 2D/3D transforms and CSS `zoom`.

use iced::advanced::image as adv_image;
use iced::widget::image as widget_image;
use iced::Rectangle;

use iss_core::{BackfaceVisibility, ComputedEffects};
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
use iss_core::TransformStyle;

use super::matrix::{
    compose_local_matrix, compose_screen_matrix, current_perspective, perspective_matrix, Mat4,
};
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
use super::matrix::{perspective_ctx_for_container, Mat3, PerspectiveGuard};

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

#[cfg(feature = "tiny-skia")]
const MAX_SKIA_WARP_CACHE_ENTRIES: usize = 32;

/// Bounded LRU entry caching a warped or zoomed `tiny-skia` subtree image handle across frames
/// so static/warm transformed cards avoid per-frame CPU rasterization and 4-tap RGSS warping.
#[cfg(feature = "tiny-skia")]
pub(crate) struct CachedSkiaWarpEntry {
    pub(crate) key: u64,
    pub(crate) handle: widget_image::Handle,
}

#[cfg(feature = "tiny-skia")]
#[inline]
fn lookup_skia_warp_cache(key: u64) -> Option<widget_image::Handle> {
    crate::frame_context::FrameContext::with(|ctx| {
        let mut cache = ctx.backend.skia.warp_cache.borrow_mut();
        let pos = cache.iter().position(|e| e.key == key)?;
        let last = cache.len() - 1;
        if pos != last {
            cache[pos..].rotate_left(1);
        }
        Some(cache[last].handle.clone())
    })
}

#[cfg(feature = "tiny-skia")]
#[inline]
fn insert_skia_warp_cache(key: u64, handle: widget_image::Handle) {
    crate::frame_context::FrameContext::with(|ctx| {
        let mut cache = ctx.backend.skia.warp_cache.borrow_mut();
        if let Some(pos) = cache.iter().position(|e| e.key == key) {
            cache.remove(pos);
        } else if cache.len() >= MAX_SKIA_WARP_CACHE_ENTRIES {
            cache.remove(0);
        }
        cache.push(CachedSkiaWarpEntry { key, handle });
    });
}

#[cfg(feature = "tiny-skia")]
#[inline]
fn hash_warp_bytes(mut h: u64, bytes: &[u8]) -> u64 {
    let mut chunks = bytes.chunks_exact(8);
    for c in &mut chunks {
        h = (h.rotate_left(5) ^ u64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]))
            .wrapping_mul(0x517c_c1b7_2722_0a95);
    }
    let rem = chunks.remainder();
    if !rem.is_empty() {
        let mut tail = [0u8; 8];
        tail[..rem.len()].copy_from_slice(rem);
        h = (h.rotate_left(5) ^ u64::from_le_bytes(tail)).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
    h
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
            // 4-tap Rotated-Grid Supersampling (RGSS) matching `TRANSFORM_WARP_WGSL` on `wgpu`.
            let offsets = [
                (-0.375_f32, -0.125_f32),
                (0.125_f32, -0.375_f32),
                (-0.125_f32, 0.375_f32),
                (0.375_f32, 0.125_f32),
            ];
            let deltas: [(f32, f32); 4] = offsets.map(|(ox, oy)| {
                (a00 * ox + a01 * oy, a10 * ox + a11 * oy)
            });
            let sx0 = dst_x0 + 0.5;
            for py in 0..dh {
                let sy = dst_y0 + (py as f32) + 0.5;
                let mut fx = a00 * sx0 + a01 * sy + a02;
                let mut fy = a10 * sx0 + a11 * sy + a12;
                let row_off = py * dw;
                for px in 0..dw {
                    let mut acc = [0.0f32; 4];
                    for (dfx, dfy) in deltas {
                        let px_f = fx + dfx;
                        let py_f = fy + dfy;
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
        // 4-tap Rotated-Grid Supersampling (RGSS) matching `TRANSFORM_WARP_WGSL` on `wgpu`.
        let offsets = [
            (-0.375_f32, -0.125_f32),
            (0.125_f32, -0.375_f32),
            (-0.125_f32, 0.375_f32),
            (0.375_f32, 0.125_f32),
        ];
        let deltas: [(f32, f32, f32); 4] = offsets.map(|(ox, oy)| {
            (
                du_dx * ox + du_dy * oy,
                dv_dx * ox + dv_dy * oy,
                dw_dx * ox + dw_dy * oy,
            )
        });
        let sx0 = dst_x0 + 0.5;
        for py in 0..dh {
            let sy = dst_y0 + (py as f32) + 0.5;
            let mut u = du_dx * sx0 + du_dy * sy + u_c;
            let mut v = dv_dx * sx0 + dv_dy * sy + v_c;
            let mut w = dw_dx * sx0 + dw_dy * sy + w_c;
            let row_off = py * dw;
            for px in 0..dw {
                let mut acc = [0.0f32; 4];
                for (du, dv, dw_off) in deltas {
                    let su = u + du;
                    let sv = v + dv;
                    let sw = w + dw_off;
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

/// Active `transform-style: preserve-3d` 3D rendering context accumulating 4x4 model matrices
/// and projected leaf planes for single-projection, depth-sorted compositing without 2D flattening.
pub(crate) struct Scene3DFrame {
    pub(crate) perspective_mat: Mat4,
    pub(crate) model_stack: Vec<Mat4>,
    pub(crate) viewport: Rectangle,
    pub(crate) planes: Vec<CollectedPlane3D>,
}

pub(crate) struct CollectedPlane3D {
    pub(crate) z_depth: f32,
    pub(crate) dom_order: usize,
    #[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
    pub(crate) dst_bounds: Rectangle,
    #[cfg(feature = "wgpu")]
    pub(crate) opacity: f32,
    #[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
    pub(crate) payload: Plane3DPayload,
}

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
pub(crate) enum Plane3DPayload {
    #[cfg(feature = "wgpu")]
    Wgpu {
        pixels: crate::gpu::GpuPixelSource,
        phys_w: u32,
        phys_h: u32,
        is_srgb: bool,
        m_inv: [f32; 9],
    },
    #[cfg(feature = "tiny-skia")]
    Skia {
        rgba: Vec<u8>,
        dst_w: u32,
        dst_h: u32,
        render_scale: f32,
    },
}

#[inline]
pub(crate) fn has_active_scene_3d() -> bool {
    crate::frame_context::FrameContext::with(|fc| !fc.scene_3d_stack.borrow().is_empty())
}

#[inline]
pub(crate) fn active_scene_3d_matrices() -> Option<(Mat4, Mat4, Rectangle)> {
    crate::frame_context::FrameContext::with(|fc| {
        let stack = fc.scene_3d_stack.borrow();
        let top = stack.last()?;
        let model = *top.model_stack.last().unwrap_or(&Mat4::IDENTITY);
        Some((top.perspective_mat, model, top.viewport))
    })
}

/// RAII guard pushing a new root `Scene3DFrame` onto `FrameContext::scene_3d_stack`.
pub(crate) struct Scene3DRootGuard {
    active: bool,
}

impl Scene3DRootGuard {
    pub(crate) fn enter(
        eff: &ComputedEffects,
        bounds: Rectangle,
        viewport: Rectangle,
    ) -> (Self, Mat4, Mat4) {
        let persp_mat = current_perspective().map_or(Mat4::IDENTITY, perspective_matrix);
        let local_mat = compose_local_matrix(eff, bounds);
        let child_model = if let Some(own_p) = super::matrix::perspective_ctx_for_container(eff, bounds)
        {
            local_mat.mul(perspective_matrix(own_p))
        } else {
            local_mat
        };
        crate::frame_context::FrameContext::with(|fc| {
            fc.scene_3d_stack.borrow_mut().push(Scene3DFrame {
                perspective_mat: persp_mat,
                model_stack: vec![child_model],
                viewport,
                planes: Vec::new(),
            });
        });
        (Self { active: true }, persp_mat, local_mat)
    }

    pub(crate) fn finish(mut self) -> Option<Scene3DFrame> {
        self.active = false;
        crate::frame_context::FrameContext::with(|fc| fc.scene_3d_stack.borrow_mut().pop())
    }
}

impl Drop for Scene3DRootGuard {
    fn drop(&mut self) {
        if self.active {
            let _ = crate::frame_context::FrameContext::try_with(|fc| {
                let _ = fc.scene_3d_stack.borrow_mut().pop();
            });
        }
    }
}

/// RAII guard pushing a nested `preserve-3d` container's accumulated model matrix onto the active `Scene3DFrame`.
pub(crate) struct Scene3DModelGuard;

impl Scene3DModelGuard {
    pub(crate) fn push(child_model: Mat4) -> Self {
        crate::frame_context::FrameContext::with(|fc| {
            if let Some(top) = fc.scene_3d_stack.borrow_mut().last_mut() {
                top.model_stack.push(child_model);
            }
        });
        Self
    }
}

impl Drop for Scene3DModelGuard {
    fn drop(&mut self) {
        let _ = crate::frame_context::FrameContext::try_with(|fc| {
            if let Some(top) = fc.scene_3d_stack.borrow_mut().last_mut() {
                let _ = top.model_stack.pop();
            }
        });
    }
}

/// Temporarily suspends the active `Scene3DFrame` while capturing a flattened leaf plane so
/// descendants inside that leaf render into its 2D texture rather than pushing separate 3D planes.
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
struct Scene3DSuspendGuard {
    saved: Option<Scene3DFrame>,
}

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
impl Scene3DSuspendGuard {
    fn suspend() -> Self {
        let saved =
            crate::frame_context::FrameContext::with(|fc| fc.scene_3d_stack.borrow_mut().pop());
        Self { saved }
    }
}

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
impl Drop for Scene3DSuspendGuard {
    fn drop(&mut self) {
        if let Some(frame) = self.saved.take() {
            let _ = crate::frame_context::FrameContext::try_with(|fc| {
                fc.scene_3d_stack.borrow_mut().push(frame);
            });
        }
    }
}

/// Captures a single plane inside an active `Scene3DFrame` using its accumulated `full_mat = P * M_model`,
/// performing true composed backface culling and recording its camera-space Z depth for painter sorting.
#[allow(clippy::too_many_arguments)]
pub(crate) fn capture_and_push_plane_3d<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    full_mat: Mat4,
    model_mat: Mat4,
    backface_visibility: BackfaceVisibility,
    scene_viewport: &Rectangle,
    opacity: f32,
    capture_pad: f32,
    draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    let local_det3 = model_mat.linear_det3();
    let h = full_mat.planar_homography();
    let cx = bounds.x + bounds.width * 0.5;
    let cy = bounds.y + bounds.height * 0.5;

    if backface_visibility == BackfaceVisibility::Hidden && h.is_backface_at(cx, cy, local_det3) {
        return true;
    }

    let z_depth = model_mat.transform_point_z(cx, cy);
    let Some(h_inv) = h.inverse() else {
        return true;
    };

    #[cfg(not(any(feature = "wgpu", feature = "tiny-skia")))]
    {
        let _ = (
            renderer,
            scene_viewport,
            opacity,
            capture_pad,
            z_depth,
            h_inv,
            draw_fn,
        );
        return false;
    }

    #[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
    let plane_opt: Option<CollectedPlane3D> = {
        let _suspend = Scene3DSuspendGuard::suspend();
        let _p_guard = PerspectiveGuard::push(None);

        #[cfg(feature = "wgpu")]
        if crate::gpu::is_wgpu_renderer(renderer) {
            let pad = capture_pad.clamp(4.0, 128.0);
            let src_x0 = (bounds.x - pad).floor();
            let src_y0 = (bounds.y - pad).floor();
            let src_x1 = (bounds.x + bounds.width + pad).ceil();
            let src_y1 = (bounds.y + bounds.height + pad).ceil();
            let src_w = (src_x1 - src_x0).clamp(0.0, 2048.0);
            let src_h = (src_y1 - src_y0).clamp(0.0, 2048.0);
            if src_w < 1.0 || src_h < 1.0 {
                return true;
            }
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
            for (px_c, py_c) in corners {
                if let Some((px, py, pw)) = h.project(px_c, py_c) {
                    if pw > 1e-3 {
                        min_x = min_x.min(px);
                        min_y = min_y.min(py);
                        max_x = max_x.max(px);
                        max_y = max_y.max(py);
                    }
                }
            }
            if !min_x.is_finite()
                || !max_x.is_finite()
                || !min_y.is_finite()
                || !max_y.is_finite()
                || !scene_viewport.x.is_finite()
                || !scene_viewport.y.is_finite()
                || !scene_viewport.width.is_finite()
                || !scene_viewport.height.is_finite()
            {
                return true;
            }
            let vp_x0 = scene_viewport.x.floor();
            let vp_y0 = scene_viewport.y.floor();
            let vp_w =
                ((scene_viewport.x + scene_viewport.width).ceil() - vp_x0).clamp(0.0, 16_384.0)
                    as u32;
            let vp_h =
                ((scene_viewport.y + scene_viewport.height).ceil() - vp_y0).clamp(0.0, 16_384.0)
                    as u32;
            let Some(dst_rel) = crate::effects::PixelRect::from_extents_clamped(
                min_x - 1.0 - vp_x0,
                min_y - 1.0 - vp_y0,
                max_x + 1.0 - vp_x0,
                max_y + 1.0 - vp_y0,
                vp_w,
                vp_h,
            ) else {
                return true;
            };
            let dst_x0 = vp_x0 + dst_rel.x0() as f32;
            let dst_y0 = vp_y0 + dst_rel.y0() as f32;
            let dst_log_w = dst_rel.width() as f32;
            let dst_log_h = dst_rel.height() as f32;

            let render_scale = crate::effects::current_render_scale().clamp(1.0, 3.0);
            let ss = if render_scale < 1.5
                && (src_w * render_scale) <= 512.0
                && (src_h * render_scale) <= 512.0
            {
                2.0
            } else {
                1.0
            };
            let src_scale = (render_scale * ss).min(render_scale.max(2.0));
            let child_vp = Rectangle {
                x: src_x0,
                y: src_y0,
                width: src_w,
                height: src_h,
            };
            let Some(cap) = crate::gpu::GpuSubtreeCapture::capture_with_scale(
                renderer,
                src_x0,
                src_y0,
                src_w,
                src_h,
                src_scale,
                child_vp,
                draw_fn,
            ) else {
                return false;
            };
            let dst_uv_to_log = Mat3([
                dst_log_w, 0.0, dst_x0, //
                0.0, dst_log_h, dst_y0, //
                0.0, 0.0, 1.0,
            ]);
            let sx = cap.scale / (cap.phys_w as f32);
            let sy = cap.scale / (cap.phys_h as f32);
            let log_src_to_src_norm = Mat3([
                sx, 0.0, -src_x0 * sx, //
                0.0, sy, -src_y0 * sy, //
                0.0, 0.0, 1.0,
            ]);
            let m_inv = log_src_to_src_norm.mul(h_inv).mul(dst_uv_to_log);
            if !m_inv.0.iter().all(|v| v.is_finite()) {
                return true;
            }
            Some(CollectedPlane3D {
                z_depth,
                dom_order: 0,
                dst_bounds: Rectangle {
                    x: dst_x0,
                    y: dst_y0,
                    width: dst_log_w,
                    height: dst_log_h,
                },
                opacity: opacity.clamp(0.0, 1.0),
                payload: Plane3DPayload::Wgpu {
                    pixels: cap.pixels,
                    phys_w: cap.phys_w,
                    phys_h: cap.phys_h,
                    is_srgb: cap.is_srgb,
                    m_inv: m_inv.0,
                },
            })
        } else {
            #[cfg(feature = "tiny-skia")]
            {
                capture_plane_3d_skia(
                    renderer,
                    bounds,
                    h,
                    h_inv,
                    z_depth,
                    scene_viewport,
                    capture_pad,
                    draw_fn,
                )
            }
            #[cfg(not(feature = "tiny-skia"))]
            {
                let _ = (renderer, draw_fn);
                return false;
            }
        }

        #[cfg(all(not(feature = "wgpu"), feature = "tiny-skia"))]
        {
            let _ = opacity;
            capture_plane_3d_skia(
                renderer,
                bounds,
                h,
                h_inv,
                z_depth,
                scene_viewport,
                capture_pad,
                draw_fn,
            )
        }
    };

    #[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
    if let Some(mut plane) = plane_opt {
        crate::frame_context::FrameContext::with(|fc| {
            if let Some(top) = fc.scene_3d_stack.borrow_mut().last_mut() {
                plane.dom_order = top.planes.len();
                top.planes.push(plane);
            }
        });
        return true;
    }

    #[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
    false
}

#[cfg(feature = "tiny-skia")]
#[allow(clippy::too_many_arguments)]
fn capture_plane_3d_skia<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    h: Mat3,
    h_inv: Mat3,
    z_depth: f32,
    scene_viewport: &Rectangle,
    capture_pad: f32,
    draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
) -> Option<CollectedPlane3D>
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    crate::effects::downcast_skia_mut(renderer)?;

    let pad = capture_pad.clamp(4.0, 128.0);
    let src_x0 = (bounds.x - pad).floor();
    let src_y0 = (bounds.y - pad).floor();
    let src_x1 = (bounds.x + bounds.width + pad).ceil();
    let src_y1 = (bounds.y + bounds.height + pad).ceil();
    let src_w = (src_x1 - src_x0).clamp(0.0, 1024.0) as u32;
    let src_h = (src_y1 - src_y0).clamp(0.0, 1024.0) as u32;
    if src_w == 0 || src_h == 0 {
        return None;
    }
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
    for (px_c, py_c) in corners {
        if let Some((px, py, pw)) = h.project(px_c, py_c) {
            if pw > 1e-3 {
                min_x = min_x.min(px);
                min_y = min_y.min(py);
                max_x = max_x.max(px);
                max_y = max_y.max(py);
            }
        }
    }
    if !min_x.is_finite()
        || !max_x.is_finite()
        || !min_y.is_finite()
        || !max_y.is_finite()
        || !scene_viewport.x.is_finite()
        || !scene_viewport.y.is_finite()
        || !scene_viewport.width.is_finite()
        || !scene_viewport.height.is_finite()
    {
        return None;
    }
    let vp_x0 = scene_viewport.x.floor();
    let vp_y0 = scene_viewport.y.floor();
    let vp_w =
        ((scene_viewport.x + scene_viewport.width).ceil() - vp_x0).clamp(0.0, 16_384.0) as u32;
    let vp_h =
        ((scene_viewport.y + scene_viewport.height).ceil() - vp_y0).clamp(0.0, 16_384.0) as u32;
    let dst_rel = crate::effects::PixelRect::from_extents_clamped(
        min_x - 1.0 - vp_x0,
        min_y - 1.0 - vp_y0,
        max_x + 1.0 - vp_x0,
        max_y + 1.0 - vp_y0,
        vp_w,
        vp_h,
    )?;
    let dst_x0 = vp_x0 + dst_rel.x0() as f32;
    let dst_y0 = vp_y0 + dst_rel.y0() as f32;
    let dst_log_w = dst_rel.width() as f32;
    let dst_log_h = dst_rel.height() as f32;

    let render_scale = crate::effects::OffscreenBuffer::effective_scale();
    let dst_w = (dst_log_w * render_scale).ceil().clamp(0.0, 2048.0) as u32;
    let dst_h = (dst_log_h * render_scale).ceil().clamp(0.0, 2048.0) as u32;
    if dst_w == 0 || dst_h == 0 {
        return None;
    }
    let ss: u32 = if render_scale < 1.5
        && (src_w as f32 * render_scale) <= 512.0
        && (src_h as f32 * render_scale) <= 512.0
    {
        2
    } else {
        1
    };
    let src_scale = (render_scale * (ss as f32)).min(render_scale.max(2.0));
    let child_vp = Rectangle {
        x: src_x0,
        y: src_y0,
        width: src_w as f32,
        height: src_h as f32,
    };
    let mut buf = crate::effects::OffscreenBuffer::capture_with_scale(
        renderer,
        src_x0,
        src_y0,
        src_w as f32,
        src_h as f32,
        src_scale,
        child_vp,
        draw_fn,
    )?;
    let inv_rs = 1.0 / render_scale;
    let dst_pix_to_log = Mat3([
        inv_rs, 0.0, dst_x0, //
        0.0, inv_rs, dst_y0, //
        0.0, 0.0, 1.0,
    ]);
    let ss_f = buf.scale;
    let src_to_pix = Mat3([
        ss_f, 0.0, -src_x0 * ss_f, //
        0.0, ss_f, -src_y0 * ss_f, //
        0.0, 0.0, 1.0,
    ]);
    let h_pix = src_to_pix.mul(h_inv).mul(dst_pix_to_log);
    let cap_w = buf.phys_w;
    let cap_h = buf.phys_h;
    let rgba = buf.rasterize_bgra(|src| {
        warp_pixmap_into_rgba(src, cap_w, cap_h, 0.0, 0.0, dst_w, dst_h, ss, h_pix)
    })?;
    Some(CollectedPlane3D {
        z_depth,
        dom_order: 0,
        dst_bounds: Rectangle {
            x: dst_x0,
            y: dst_y0,
            width: dst_log_w,
            height: dst_log_h,
        },
        #[cfg(feature = "wgpu")]
        opacity: 1.0,
        payload: Plane3DPayload::Skia {
            rgba,
            dst_w,
            dst_h,
            render_scale,
        },
    })
}

/// Depth-sorts all collected planes of a finished `Scene3DFrame` back-to-front by camera-space Z
/// (breaking ties by DOM paint order) and blits each plane directly onto `renderer`.
pub(crate) fn blit_scene_3d_planes<Renderer>(renderer: &mut Renderer, mut frame: Scene3DFrame)
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    frame.planes.sort_by(|a, b| {
        a.z_depth
            .total_cmp(&b.z_depth)
            .then_with(|| a.dom_order.cmp(&b.dom_order))
    });

    #[cfg(not(any(feature = "wgpu", feature = "tiny-skia")))]
    let _ = renderer;

    #[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
    for plane in frame.planes {
        match plane.payload {
            #[cfg(feature = "wgpu")]
            Plane3DPayload::Wgpu {
                pixels,
                phys_w,
                phys_h,
                is_srgb,
                m_inv,
            } => {
                crate::gpu::draw_gpu_transform_warp(
                    renderer,
                    plane.dst_bounds,
                    pixels,
                    phys_w,
                    phys_h,
                    is_srgb,
                    true,
                    m_inv,
                    plane.opacity,
                );
            }
            #[cfg(feature = "tiny-skia")]
            Plane3DPayload::Skia {
                rgba,
                dst_w,
                dst_h,
                render_scale,
            } => {
                crate::effects::OffscreenBuffer::blit_rgba(
                    renderer,
                    plane.dst_bounds.x,
                    plane.dst_bounds.y,
                    dst_w,
                    dst_h,
                    render_scale,
                    rgba,
                );
            }
        }
    }
}

/// Captures an element subtree and renders it through its composed 2D/3D projective transform
/// matrix (with `backface-hidden` culling, `wgpu`-first single-pass GPU projective homography
/// shader, and `tiny-skia` fallback).
///
/// Returns `true` when handled (either culled or rendered); returns `false` only when neither
/// the `wgpu` nor `tiny-skia` renderer matches the live backend.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_subtree_with_transform<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    eff: &ComputedEffects,
    viewport: &Rectangle,
    opacity: f32,
    capture_pad: f32,
    draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    #[cfg(not(any(feature = "wgpu", feature = "tiny-skia")))]
    let _ = capture_pad;
    let parent_persp = current_perspective();
    let (m, local_det3) = compose_screen_matrix(eff, bounds, parent_persp);
    let h = m.planar_homography();

    // `backface-hidden` culling works on ALL backends (wgpu AND tiny-skia), matching Chromium
    // for both 3D flips (`rotate-y-180` -> hidden) and 2D mirror scales (`-scale-x-100` -> visible).
    if eff.backface_visibility == BackfaceVisibility::Hidden
        && h.is_backface_at(
            bounds.x + bounds.width * 0.5,
            bounds.y + bounds.height * 0.5,
            local_det3,
        )
    {
        return true;
    }

    // Pure 2D translation fast path (backend-agnostic: works on both `wgpu` and `tiny-skia`
    // with zero offscreen capture overhead, when opacity is not folded into the transform shader).
    if (opacity - 1.0).abs() <= 1e-4 {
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
            crate::effects::with_backdrop_tracked_translation(renderer, shift, |r| {
                draw_fn(r, &shifted_vp);
            });
            return true;
        }
    }

    #[cfg(feature = "wgpu")]
    if crate::gpu::is_wgpu_renderer(renderer) {
        let Some(h_inv) = h.inverse() else {
            return true;
        };

        let pad = capture_pad.clamp(4.0, 128.0);
        let src_x0 = (bounds.x - pad).floor();
        let src_y0 = (bounds.y - pad).floor();
        let src_x1 = (bounds.x + bounds.width + pad).ceil();
        let src_y1 = (bounds.y + bounds.height + pad).ceil();
        let src_w = (src_x1 - src_x0).clamp(0.0, 2048.0);
        let src_h = (src_y1 - src_y0).clamp(0.0, 2048.0);
        if src_w < 1.0 || src_h < 1.0 {
            return true;
        }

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
        if !min_x.is_finite()
            || !max_x.is_finite()
            || !min_y.is_finite()
            || !max_y.is_finite()
            || !viewport.x.is_finite()
            || !viewport.y.is_finite()
            || !viewport.width.is_finite()
            || !viewport.height.is_finite()
        {
            return true;
        }

        let vp_x0 = viewport.x.floor();
        let vp_y0 = viewport.y.floor();
        let vp_w = ((viewport.x + viewport.width).ceil() - vp_x0).clamp(0.0, 16_384.0) as u32;
        let vp_h = ((viewport.y + viewport.height).ceil() - vp_y0).clamp(0.0, 16_384.0) as u32;
        let Some(dst_rel) = crate::effects::PixelRect::from_extents_clamped(
            min_x - 1.0 - vp_x0,
            min_y - 1.0 - vp_y0,
            max_x + 1.0 - vp_x0,
            max_y + 1.0 - vp_y0,
            vp_w,
            vp_h,
        ) else {
            return true;
        };
        let dst_x0 = vp_x0 + dst_rel.x0() as f32;
        let dst_y0 = vp_y0 + dst_rel.y0() as f32;
        let dst_log_w = dst_rel.width() as f32;
        let dst_log_h = dst_rel.height() as f32;

        let render_scale = crate::effects::current_render_scale().clamp(1.0, 3.0);
        let ss = if render_scale < 1.5
            && (src_w * render_scale) <= 512.0
            && (src_h * render_scale) <= 512.0
        {
            2.0
        } else {
            1.0
        };
        let src_scale = (render_scale * ss).min(render_scale.max(2.0));
        let child_vp = Rectangle {
            x: src_x0,
            y: src_y0,
            width: src_w,
            height: src_h,
        };

        let child_persp = perspective_ctx_for_container(eff, bounds).or_else(|| {
            if eff.transform_style == TransformStyle::Preserve3d {
                parent_persp
            } else {
                None
            }
        });
        let _p_guard = PerspectiveGuard::push(child_persp);

        let Some(cap) = crate::gpu::GpuSubtreeCapture::capture_with_scale(
            renderer,
            src_x0,
            src_y0,
            src_w,
            src_h,
            src_scale,
            child_vp,
            draw_fn,
        ) else {
            return false;
        };

        // Pre-fold `M_inv = log_src_to_src_norm * h_inv * dst_uv_to_log` so the WGSL
        // fragment shader evaluates one 3x3 inverse projective homography per fragment.
        let dst_uv_to_log = Mat3([
            dst_log_w, 0.0, dst_x0, //
            0.0, dst_log_h, dst_y0, //
            0.0, 0.0, 1.0,
        ]);
        let sx = cap.scale / (cap.phys_w as f32);
        let sy = cap.scale / (cap.phys_h as f32);
        let log_src_to_src_norm = Mat3([
            sx, 0.0, -src_x0 * sx, //
            0.0, sy, -src_y0 * sy, //
            0.0, 0.0, 1.0,
        ]);
        let m_inv = log_src_to_src_norm.mul(h_inv).mul(dst_uv_to_log);
        if !m_inv.0.iter().all(|v| v.is_finite()) {
            return true;
        }

        let dst_bounds = Rectangle {
            x: dst_x0,
            y: dst_y0,
            width: dst_log_w,
            height: dst_log_h,
        };
        crate::gpu::draw_gpu_transform_warp(
            renderer,
            dst_bounds,
            cap.pixels,
            cap.phys_w,
            cap.phys_h,
            cap.is_srgb,
            true,
            m_inv.0,
            opacity.clamp(0.0, 1.0),
        );
        return true;
    }

    #[cfg(feature = "tiny-skia")]
    {
        if crate::effects::downcast_skia_mut(renderer).is_none() {
            return false;
        }

        let Some(h_inv) = h.inverse() else {
            return true;
        };

        // Source capture rect (dynamically expanded for outer shadows/rings/outlines/filters).
        let pad = capture_pad.clamp(4.0, 128.0);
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
        if !min_x.is_finite()
            || !max_x.is_finite()
            || !min_y.is_finite()
            || !max_y.is_finite()
            || !viewport.x.is_finite()
            || !viewport.y.is_finite()
            || !viewport.width.is_finite()
            || !viewport.height.is_finite()
        {
            return true;
        }

        let vp_x0 = viewport.x.floor();
        let vp_y0 = viewport.y.floor();
        let vp_w = ((viewport.x + viewport.width).ceil() - vp_x0).clamp(0.0, 16_384.0) as u32;
        let vp_h = ((viewport.y + viewport.height).ceil() - vp_y0).clamp(0.0, 16_384.0) as u32;
        let Some(dst_rel) = crate::effects::PixelRect::from_extents_clamped(
            min_x - 1.0 - vp_x0,
            min_y - 1.0 - vp_y0,
            max_x + 1.0 - vp_x0,
            max_y + 1.0 - vp_y0,
            vp_w,
            vp_h,
        ) else {
            return true;
        };
        let dst_x0 = vp_x0 + dst_rel.x0() as f32;
        let dst_y0 = vp_y0 + dst_rel.y0() as f32;
        let dst_log_w = dst_rel.width() as f32;
        let dst_log_h = dst_rel.height() as f32;

        // Render & warp at true physical HiDPI scale via unified `OffscreenBuffer` so rotated/
        // skewed/scaled elements (e.g. `rotate-45` Popover arrows) have zero 2x2 Nearest pixelation.
        let _ = viewport;
        let render_scale = crate::effects::OffscreenBuffer::effective_scale();
        let dst_w = (dst_log_w * render_scale).ceil().clamp(0.0, 2048.0) as u32;
        let dst_h = (dst_log_h * render_scale).ceil().clamp(0.0, 2048.0) as u32;
        if dst_w == 0 || dst_h == 0 {
            return true;
        }

        // 2x supersampling only on low-DPI (`< 1.5x`) small elements so HiDPI surfaces never
        // balloon to 4x (`src_scale <= render_scale.max(2.0)`).
        let ss: u32 = if render_scale < 1.5
            && (src_w as f32 * render_scale) <= 512.0
            && (src_h as f32 * render_scale) <= 512.0
        {
            2
        } else {
            1
        };
        let src_scale = (render_scale * (ss as f32)).min(render_scale.max(2.0));
        let child_vp = Rectangle {
            x: src_x0,
            y: src_y0,
            width: src_w as f32,
            height: src_h as f32,
        };

        // Propagate own perspective if this element ALSO sets `perspective-*` for its children;
        // otherwise flatten perspective unless `transform-3d`.
        let child_persp = perspective_ctx_for_container(eff, bounds).or_else(|| {
            if eff.transform_style == TransformStyle::Preserve3d {
                parent_persp
            } else {
                None
            }
        });
        let _p_guard = PerspectiveGuard::push(child_persp);

        let Some(mut buf) = crate::effects::OffscreenBuffer::capture_with_scale(
            renderer,
            src_x0,
            src_y0,
            src_w as f32,
            src_h as f32,
            src_scale,
            child_vp,
            draw_fn,
        ) else {
            return false;
        };

        // Pre-fold `S(buf.scale) * T(-src_x0, -src_y0) * h_inv * T(dst_x0, dst_y0) * S(1/render_scale)`
        // into ONE homography so destination scanlines step directly in physical pixels.
        let inv_rs = 1.0 / render_scale;
        let dst_pix_to_log = Mat3([
            inv_rs, 0.0, dst_x0, //
            0.0, inv_rs, dst_y0, //
            0.0, 0.0, 1.0,
        ]);
        let ss_f = buf.scale;
        let src_to_pix = Mat3([
            ss_f, 0.0, -src_x0 * ss_f, //
            0.0, ss_f, -src_y0 * ss_f, //
            0.0, 0.0, 1.0,
        ]);
        let h_pix = src_to_pix.mul(h_inv).mul(dst_pix_to_log);

        let cap_w = buf.phys_w;
        let cap_h = buf.phys_h;
        let mut warp_spec_hash: u64 = 0x5741_5250_534b_4941;
        crate::effects::fnv1a_u64(&mut warp_spec_hash, &dst_w.to_le_bytes());
        crate::effects::fnv1a_u64(&mut warp_spec_hash, &dst_h.to_le_bytes());
        crate::effects::fnv1a_u64(&mut warp_spec_hash, &ss.to_le_bytes());
        crate::effects::fnv1a_u64(&mut warp_spec_hash, &cap_w.to_le_bytes());
        crate::effects::fnv1a_u64(&mut warp_spec_hash, &cap_h.to_le_bytes());
        for v in h_pix.0 {
            crate::effects::fnv1a_u64(&mut warp_spec_hash, &v.to_bits().to_le_bytes());
        }

        // Tier-1 pre-rasterization LRU check: skips both CPU rasterization and 4-tap RGSS warp.
        let tier1_key = buf.layers_hash().map(|lh| {
            let mut k = warp_spec_hash ^ 0x1111_2222_3333_4444;
            crate::effects::fnv1a_u64(&mut k, &lh.to_le_bytes());
            k
        });
        let draw_w_log = (dst_w as f32) / render_scale;
        let draw_h_log = (dst_h as f32) / render_scale;
        if let Some(handle) = tier1_key.and_then(lookup_skia_warp_cache) {
            crate::effects::OffscreenBuffer::blit_handle(
                renderer,
                dst_x0,
                dst_y0,
                draw_w_log,
                draw_h_log,
                render_scale,
                handle,
            );
            return true;
        }

        // Tier-2 post-rasterization LRU check: skips 4-tap RGSS warp when captured pixmap matches.
        let handle = buf.rasterize_bgra(|src| {
            let mut tier2_key = warp_spec_hash ^ 0x5555_6666_7777_8888;
            tier2_key = hash_warp_bytes(tier2_key, src);
            if let Some(hit) = lookup_skia_warp_cache(tier2_key) {
                if let Some(t1) = tier1_key {
                    insert_skia_warp_cache(t1, hit.clone());
                }
                return hit;
            }
            let rgba = warp_pixmap_into_rgba(src, cap_w, cap_h, 0.0, 0.0, dst_w, dst_h, ss, h_pix);
            let h = widget_image::Handle::from_rgba(dst_w, dst_h, rgba);
            insert_skia_warp_cache(tier2_key, h.clone());
            if let Some(t1) = tier1_key {
                insert_skia_warp_cache(t1, h.clone());
            }
            h
        });

        if let Some(handle) = handle {
            crate::effects::OffscreenBuffer::blit_handle(
                renderer,
                dst_x0,
                dst_y0,
                draw_w_log,
                draw_h_log,
                render_scale,
                handle,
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
/// scale-factor rendering (`wgpu`-first offscreen capture + GPU blit, with `tiny-skia` fallback)
/// into the zoomed layout rectangle `(dst_x, dst_y, unzoomed_w * zoom, unzoomed_h * zoom)`.
pub(crate) fn draw_subtree_with_zoom<Renderer>(
    renderer: &mut Renderer,
    unzoomed_bounds: Rectangle,
    zoom: f32,
    viewport: &Rectangle,
    draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    if !zoom.is_finite()
        || zoom <= 1e-4
        || !unzoomed_bounds.x.is_finite()
        || !unzoomed_bounds.y.is_finite()
        || !unzoomed_bounds.width.is_finite()
        || !unzoomed_bounds.height.is_finite()
        || unzoomed_bounds.width <= 0.0
        || unzoomed_bounds.height <= 0.0
    {
        return true;
    }

    #[cfg(feature = "wgpu")]
    if crate::gpu::is_wgpu_renderer(renderer) {
        let render_scale = crate::effects::current_render_scale().clamp(1.0, 3.0);
        let draw_w = (unzoomed_bounds.width * zoom).round().clamp(0.0, 2048.0);
        let draw_h = (unzoomed_bounds.height * zoom).round().clamp(0.0, 2048.0);
        if draw_w < 1.0 || draw_h < 1.0 {
            return true;
        }
        let dst_bounds = Rectangle {
            x: unzoomed_bounds.x.round(),
            y: unzoomed_bounds.y.round(),
            width: draw_w,
            height: draw_h,
        };
        if dst_bounds.intersection(viewport).is_none() {
            return true;
        }

        let log_w = unzoomed_bounds.width.ceil().max(1.0);
        let log_h = unzoomed_bounds.height.ceil().max(1.0);
        let child_vp = Rectangle {
            x: unzoomed_bounds.x,
            y: unzoomed_bounds.y,
            width: log_w,
            height: log_h,
        };
        let total_scale = (zoom * render_scale).clamp(0.05, 4.0);
        let Some(cap) = crate::gpu::GpuSubtreeCapture::capture_with_scale(
            renderer,
            unzoomed_bounds.x,
            unzoomed_bounds.y,
            unzoomed_bounds.width,
            unzoomed_bounds.height,
            total_scale,
            child_vp,
            draw_fn,
        ) else {
            return false;
        };

        let u_max = ((unzoomed_bounds.width * cap.scale) / (cap.phys_w as f32)).clamp(0.0, 1.0);
        let v_max = ((unzoomed_bounds.height * cap.scale) / (cap.phys_h as f32)).clamp(0.0, 1.0);
        let inv_homography = [
            u_max, 0.0, 0.0, //
            0.0, v_max, 0.0, //
            0.0, 0.0, 1.0,
        ];
        crate::gpu::draw_gpu_transform_warp(
            renderer,
            dst_bounds,
            cap.pixels,
            cap.phys_w,
            cap.phys_h,
            cap.is_srgb,
            true,
            inv_homography,
            1.0,
        );
        return true;
    }

    #[cfg(not(feature = "wgpu"))]
    let _ = viewport;

    #[cfg(feature = "tiny-skia")]
    {
        if crate::effects::downcast_skia_mut(renderer).is_none() {
            return false;
        }
        let render_scale = crate::effects::OffscreenBuffer::effective_scale();
        let draw_w = (unzoomed_bounds.width * zoom).round().clamp(0.0, 2048.0);
        let draw_h = (unzoomed_bounds.height * zoom).round().clamp(0.0, 2048.0);
        if draw_w < 1.0 || draw_h < 1.0 {
            return true;
        }

        let log_w = unzoomed_bounds.width.ceil().max(1.0);
        let log_h = unzoomed_bounds.height.ceil().max(1.0);
        let child_vp = Rectangle {
            x: unzoomed_bounds.x,
            y: unzoomed_bounds.y,
            width: log_w,
            height: log_h,
        };
        let total_scale = (zoom * render_scale).clamp(0.05, 4.0);
        let Some(mut buf) = crate::effects::OffscreenBuffer::capture_with_scale(
            renderer,
            unzoomed_bounds.x,
            unzoomed_bounds.y,
            unzoomed_bounds.width,
            unzoomed_bounds.height,
            total_scale,
            child_vp,
            draw_fn,
        ) else {
            return false;
        };

        let phys_w = buf.phys_w;
        let phys_h = buf.phys_h;
        let mut zoom_spec_hash: u64 = 0x5a4f_4f4d_534b_4941;
        crate::effects::fnv1a_u64(&mut zoom_spec_hash, &phys_w.to_le_bytes());
        crate::effects::fnv1a_u64(&mut zoom_spec_hash, &phys_h.to_le_bytes());
        crate::effects::fnv1a_u64(&mut zoom_spec_hash, &total_scale.to_bits().to_le_bytes());

        let tier1_key = buf.layers_hash().map(|lh| {
            let mut k = zoom_spec_hash ^ 0x9999_aaaa_bbbb_cccc;
            crate::effects::fnv1a_u64(&mut k, &lh.to_le_bytes());
            k
        });
        if let Some(handle) = tier1_key.and_then(lookup_skia_warp_cache) {
            crate::effects::OffscreenBuffer::blit_handle(
                renderer,
                unzoomed_bounds.x.round(),
                unzoomed_bounds.y.round(),
                draw_w,
                draw_h,
                render_scale,
                handle,
            );
            return true;
        }

        let handle = buf.rasterize_bgra(|src| {
            let mut tier2_key = zoom_spec_hash ^ 0xdddd_eeee_ffff_0001;
            tier2_key = hash_warp_bytes(tier2_key, src);
            if let Some(hit) = lookup_skia_warp_cache(tier2_key) {
                if let Some(t1) = tier1_key {
                    insert_skia_warp_cache(t1, hit.clone());
                }
                return hit;
            }
            let byte_len = src.len();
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
            let h = widget_image::Handle::from_rgba(phys_w, phys_h, out);
            insert_skia_warp_cache(tier2_key, h.clone());
            if let Some(t1) = tier1_key {
                insert_skia_warp_cache(t1, h.clone());
            }
            h
        });

        if let Some(handle) = handle {
            crate::effects::OffscreenBuffer::blit_handle(
                renderer,
                unzoomed_bounds.x.round(),
                unzoomed_bounds.y.round(),
                draw_w,
                draw_h,
                render_scale,
                handle,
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

#[cfg(all(test, feature = "tiny-skia"))]
mod tests {
    use super::*;

    #[test]
    fn skia_warp_cache_hits_and_enforces_lru_cap() {
        let h0 = widget_image::Handle::from_rgba(1, 1, vec![255, 0, 0, 255]);
        let base_key = 0xDEAD_BEEF_0000_0000u64;
        insert_skia_warp_cache(base_key, h0.clone());
        let hit = lookup_skia_warp_cache(base_key).expect("expected warp cache hit");
        assert_eq!(hit.id(), h0.id());

        // Fill past SKIA_WARP_CACHE_MAX (32) and verify bounded size and oldest eviction.
        for i in 1..=40u64 {
            let h = widget_image::Handle::from_rgba(1, 1, vec![i as u8, 0, 0, 255]);
            insert_skia_warp_cache(base_key + i, h);
        }
        assert!(lookup_skia_warp_cache(base_key).is_none());
        assert!(lookup_skia_warp_cache(base_key + 40).is_some());
    }
}
