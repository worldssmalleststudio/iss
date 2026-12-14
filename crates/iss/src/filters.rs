//! Modular Section 9 Filters & Backdrop Filters engine for ISS (`#120..#139`):
//! - Exact W3C Filter Effects Level 1 color matrix & transfer functions (`brightness`, `contrast`,
//!   `grayscale`, `hue-rotate`, `invert`, `saturate`, `sepia`, and `backdrop-opacity`).
//! - Exact separable 2D Gaussian blur on premultiplied RGBA (`filter: blur(R)` with `sigma = R`
//!   and `Zero` boundary; `backdrop-filter: blur(R)` with edge-clamp padding so borders never bleed).
//! - Real shape-following `drop-shadow` via separable Gaussian blur over the element's rendered
//!   alpha silhouette, tinted by color/alpha and composited behind the filtered element.
//! - Real frosted-glass `backdrop-filter` pipeline reading the flushed backdrop pixmap, applying
//!   the full W3C backdrop chain with edge-clamp padding, and clipping cleanly to rounded corners
//!   via analytical SDF anti-aliasing.
//! - 100% safe (zero-`unsafe`) reusing M10's offscreen `iced_tiny_skia::Renderer` swap and
//!   thread-local scratch buffers, with graceful fallback on non-`tiny-skia` (`wgpu`) renderers.

#[cfg(feature = "wgpu")]
use std::sync::Arc;

use iced::advanced::image as adv_image;
use iced::widget::image as widget_image;
use iced::{Color, Padding, Rectangle};

use iss_core::{ColdEffects, ColdFilters, ResolvedCorners};
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
use iss_core::{DropShadowPreset, ShadowColor};

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
use crate::to_iced_color;

#[cfg(feature = "tiny-skia")]
struct CachedFilterImage {
    key: u64,
    handle: widget_image::Handle,
}

#[cfg(feature = "tiny-skia")]
#[derive(Default)]
pub(crate) struct FiltersScratch {
    kernel: Vec<f32>,
    rgba_f32: Vec<[f32; 4]>,
    tmp_f32: Vec<[f32; 4]>,
    ds_buf: Vec<[f32; 4]>,
    alpha_buf: Vec<f32>,
    alpha_tmp: Vec<f32>,
    mask_field: Vec<f32>,
    image_cache: Vec<CachedFilterImage>,
}

#[cfg(feature = "tiny-skia")]
const MAX_FILTER_IMAGE_CACHE: usize = 16;

#[cfg(feature = "tiny-skia")]
#[inline]
fn fx_mix(h: u64, v: u64) -> u64 {
    h.rotate_left(5).bitxor_fx(v).wrapping_mul(0x517c_c1b7_2722_0a95)
}

#[cfg(feature = "tiny-skia")]
trait FxXor {
    fn bitxor_fx(self, rhs: u64) -> u64;
}

#[cfg(feature = "tiny-skia")]
impl FxXor for u64 {
    #[inline]
    fn bitxor_fx(self, rhs: u64) -> u64 {
        self ^ rhs
    }
}

#[cfg(feature = "tiny-skia")]
#[inline]
fn hash_bytes_u64(mut h: u64, bytes: &[u8]) -> u64 {
    let mut chunks = bytes.chunks_exact(8);
    for c in &mut chunks {
        let w = u64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]);
        h = fx_mix(h, w);
    }
    let rem = chunks.remainder();
    if !rem.is_empty() {
        let mut tail = [0u8; 8];
        tail[..rem.len()].copy_from_slice(rem);
        h = fx_mix(h, u64::from_le_bytes(tail));
    }
    h
}

#[cfg(feature = "tiny-skia")]
fn hash_bgra_rect(
    data: &[u8],
    stride_px: usize,
    x0: usize,
    y0: usize,
    w: usize,
    h: usize,
    mut seed: u64,
) -> u64 {
    let row_bytes = w * 4;
    for py in 0..h {
        let off = ((y0 + py) * stride_px + x0) * 4;
        seed = hash_bytes_u64(seed, &data[off..off + row_bytes]);
    }
    seed
}

#[cfg(feature = "tiny-skia")]
impl FiltersScratch {
    fn lookup_cached_image(&mut self, key: u64) -> Option<widget_image::Handle> {
        let pos = self.image_cache.iter().position(|e| e.key == key)?;
        let entry = self.image_cache.remove(pos);
        let handle = entry.handle.clone();
        self.image_cache.push(entry);
        Some(handle)
    }

    fn store_cached_image(&mut self, key: u64, handle: widget_image::Handle) {
        if let Some(pos) = self.image_cache.iter().position(|e| e.key == key) {
            self.image_cache.remove(pos);
        } else if self.image_cache.len() >= MAX_FILTER_IMAGE_CACHE {
            self.image_cache.remove(0);
        }
        self.image_cache.push(CachedFilterImage { key, handle });
    }
}

// ============================================================================
// 1. Separable 2D Gaussian Blur on Premultiplied RGBA
// ============================================================================

/// Exact `SkTileMode::kMirror` index reflection matching Chromium `viz::SkiaRenderer` `backdrop-filter`.
#[cfg(feature = "tiny-skia")]
#[inline]
fn mirror_index(idx: isize, len: isize) -> usize {
    if len <= 1 {
        return 0;
    }
    let period = len * 2;
    let m = idx.rem_euclid(period);
    if m >= len {
        (period - 1 - m) as usize
    } else {
        m as usize
    }
}

/// Separable 2D Gaussian blur on a 4-channel premultiplied `[r, g, b, a]` buffer.
/// Automatically downsamples by 2x/4x/8x for large sigmas (matching Skia's `SkBlurEngine`
/// pyramid decimation for 64x-512x speedup with sub-1/255 error) before running the exact
/// separable Gaussian pass and bilinearly upsampling back to `(w, h)`.
/// When `mirror_edge` is `true`, out-of-bounds samples mirror-reflect at the border (`SkTileMode::kMirror`,
/// matching Chromium's `backdrop-filter: blur(...)` to prevent edge darkening or neighbor bleed).
/// When `false`, out-of-bounds samples are `[0, 0, 0, 0]` (used by element `filter: blur(...)`).
#[cfg(feature = "tiny-skia")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn gaussian_blur_rgba_premul(
    buf: &mut [[f32; 4]],
    tmp: &mut Vec<[f32; 4]>,
    ds_buf: &mut Vec<[f32; 4]>,
    kernel: &mut Vec<f32>,
    w: usize,
    h: usize,
    sigma: f32,
    mirror_edge: bool,
) {
    if sigma < 0.15 || w == 0 || h == 0 {
        return;
    }
    let sched = crate::backend::blur_math::BlurSchedule::compute_region(w as u32, h as u32, sigma);
    let factor = sched.downscale as usize;

    if factor > 1 {
        let dw = sched.ds_width as usize;
        let dh = sched.ds_height as usize;
        let dn = dw * dh;
        ds_buf.clear();
        ds_buf.resize(dn, [0.0; 4]);

        // Box-average decimation into `ds_buf[dw * dh]`.
        for dy in 0..dh {
            let y0 = dy * factor;
            let y1 = (y0 + factor).min(h);
            for dx in 0..dw {
                let x0 = dx * factor;
                let x1 = (x0 + factor).min(w);
                let mut acc = [0.0f32; 4];
                let mut cnt = 0.0f32;
                for sy in y0..y1 {
                    let row = sy * w;
                    for sx in x0..x1 {
                        let s = buf[row + sx];
                        acc[0] += s[0];
                        acc[1] += s[1];
                        acc[2] += s[2];
                        acc[3] += s[3];
                        cnt += 1.0;
                    }
                }
                let inv = 1.0 / cnt;
                ds_buf[dy * dw + dx] = [acc[0] * inv, acc[1] * inv, acc[2] * inv, acc[3] * inv];
            }
        }

        // Exact box-filter variance-compensated residual sigma shared with `wgpu`.
        let sigma_ds = sched.sigma_ds;
        gaussian_blur_rgba_premul_full(ds_buf, tmp, kernel, dw, dh, sigma_ds, mirror_edge);

        // Bilinear upsample back into `buf[w * h]`.
        let inv_f = 1.0 / (factor as f32);
        let max_dx = (dw - 1) as isize;
        let max_dy = (dh - 1) as isize;
        for y in 0..h {
            let fy = (y as f32 + 0.5) * inv_f - 0.5;
            let iy0 = fy.floor() as isize;
            let ty = fy - iy0 as f32;
            let sy0 = iy0.clamp(0, max_dy) as usize;
            let sy1 = (iy0 + 1).clamp(0, max_dy) as usize;
            let r0 = sy0 * dw;
            let r1 = sy1 * dw;
            let dst_row = y * w;
            let ity = 1.0 - ty;
            for x in 0..w {
                let fx = (x as f32 + 0.5) * inv_f - 0.5;
                let ix0 = fx.floor() as isize;
                let tx = fx - ix0 as f32;
                let sx0 = ix0.clamp(0, max_dx) as usize;
                let sx1 = (ix0 + 1).clamp(0, max_dx) as usize;
                let itx = 1.0 - tx;

                let c00 = ds_buf[r0 + sx0];
                let c10 = ds_buf[r0 + sx1];
                let c01 = ds_buf[r1 + sx0];
                let c11 = ds_buf[r1 + sx1];

                let w00 = itx * ity;
                let w10 = tx * ity;
                let w01 = itx * ty;
                let w11 = tx * ty;
                buf[dst_row + x] = [
                    c00[0] * w00 + c10[0] * w10 + c01[0] * w01 + c11[0] * w11,
                    c00[1] * w00 + c10[1] * w10 + c01[1] * w01 + c11[1] * w11,
                    c00[2] * w00 + c10[2] * w10 + c01[2] * w01 + c11[2] * w11,
                    c00[3] * w00 + c10[3] * w10 + c01[3] * w01 + c11[3] * w11,
                ];
            }
        }
        return;
    }

    gaussian_blur_rgba_premul_full(buf, tmp, kernel, w, h, sigma, mirror_edge);
}

#[cfg(feature = "tiny-skia")]
fn gaussian_blur_rgba_premul_full(
    buf: &mut [[f32; 4]],
    tmp: &mut Vec<[f32; 4]>,
    kernel: &mut Vec<f32>,
    w: usize,
    h: usize,
    sigma: f32,
    mirror_edge: bool,
) {
    if sigma < 0.15 || w == 0 || h == 0 {
        return;
    }
    let radius = (sigma * 3.0).ceil().min(192.0) as usize;
    if radius == 0 {
        return;
    }
    let klen = radius * 2 + 1;
    kernel.clear();
    kernel.resize(klen, 0.0);
    let inv_2s2 = 1.0 / (2.0 * sigma * sigma);
    let mut sum = 0.0f32;
    for (i, slot) in kernel.iter_mut().enumerate() {
        let d = (i as f32) - (radius as f32);
        let v = (-d * d * inv_2s2).exp();
        *slot = v;
        sum += v;
    }
    let inv_sum = 1.0 / sum;
    for v in kernel.iter_mut() {
        *v *= inv_sum;
    }

    let n = w * h;
    if tmp.len() < n {
        tmp.resize(n, [0.0; 4]);
    }
    let tmp_slice = &mut tmp[..n];
    let r_isize = radius as isize;
    let w_isize = w as isize;
    let h_isize = h as isize;

    // Horizontal pass (split branchless interior vs border strips to eliminate per-tap bounds/modulo).
    let interior_x_start = radius.min(w);
    let interior_x_end = w.saturating_sub(radius).max(interior_x_start);
    for y in 0..h {
        let row = y * w;
        // Left border strip
        for x in 0..interior_x_start {
            let mut acc = [0.0f32; 4];
            let xi = x as isize;
            if mirror_edge {
                for (ki, &kv) in kernel.iter().enumerate() {
                    let sx = mirror_index(xi + (ki as isize) - r_isize, w_isize);
                    let s = buf[row + sx];
                    acc[0] += s[0] * kv;
                    acc[1] += s[1] * kv;
                    acc[2] += s[2] * kv;
                    acc[3] += s[3] * kv;
                }
            } else {
                for (ki, &kv) in kernel.iter().enumerate() {
                    let sx = xi + (ki as isize) - r_isize;
                    if sx >= 0 && sx < w_isize {
                        let s = buf[row + sx as usize];
                        acc[0] += s[0] * kv;
                        acc[1] += s[1] * kv;
                        acc[2] += s[2] * kv;
                        acc[3] += s[3] * kv;
                    }
                }
            }
            tmp_slice[row + x] = acc;
        }
        // Branchless interior
        for x in interior_x_start..interior_x_end {
            let mut acc = [0.0f32; 4];
            let base = row + x - radius;
            for (ki, &kv) in kernel.iter().enumerate() {
                let s = buf[base + ki];
                acc[0] += s[0] * kv;
                acc[1] += s[1] * kv;
                acc[2] += s[2] * kv;
                acc[3] += s[3] * kv;
            }
            tmp_slice[row + x] = acc;
        }
        // Right border strip
        for x in interior_x_end..w {
            let mut acc = [0.0f32; 4];
            let xi = x as isize;
            if mirror_edge {
                for (ki, &kv) in kernel.iter().enumerate() {
                    let sx = mirror_index(xi + (ki as isize) - r_isize, w_isize);
                    let s = buf[row + sx];
                    acc[0] += s[0] * kv;
                    acc[1] += s[1] * kv;
                    acc[2] += s[2] * kv;
                    acc[3] += s[3] * kv;
                }
            } else {
                for (ki, &kv) in kernel.iter().enumerate() {
                    let sx = xi + (ki as isize) - r_isize;
                    if sx >= 0 && sx < w_isize {
                        let s = buf[row + sx as usize];
                        acc[0] += s[0] * kv;
                        acc[1] += s[1] * kv;
                        acc[2] += s[2] * kv;
                        acc[3] += s[3] * kv;
                    }
                }
            }
            tmp_slice[row + x] = acc;
        }
    }

    // Vertical pass (branchless interior vs top/bottom strips)
    let interior_y_start = radius.min(h);
    let interior_y_end = h.saturating_sub(radius).max(interior_y_start);
    for y in 0..h {
        let row = y * w;
        if y >= interior_y_start && y < interior_y_end {
            let base_y = y - radius;
            for x in 0..w {
                let mut acc = [0.0f32; 4];
                for (ki, &kv) in kernel.iter().enumerate() {
                    let s = tmp_slice[(base_y + ki) * w + x];
                    acc[0] += s[0] * kv;
                    acc[1] += s[1] * kv;
                    acc[2] += s[2] * kv;
                    acc[3] += s[3] * kv;
                }
                buf[row + x] = acc;
            }
        } else {
            let yi = y as isize;
            for x in 0..w {
                let mut acc = [0.0f32; 4];
                if mirror_edge {
                    for (ki, &kv) in kernel.iter().enumerate() {
                        let sy = mirror_index(yi + (ki as isize) - r_isize, h_isize);
                        let s = tmp_slice[sy * w + x];
                        acc[0] += s[0] * kv;
                        acc[1] += s[1] * kv;
                        acc[2] += s[2] * kv;
                        acc[3] += s[3] * kv;
                    }
                } else {
                    for (ki, &kv) in kernel.iter().enumerate() {
                        let sy = yi + (ki as isize) - r_isize;
                        if sy >= 0 && sy < h_isize {
                            let s = tmp_slice[(sy as usize) * w + x];
                            acc[0] += s[0] * kv;
                            acc[1] += s[1] * kv;
                            acc[2] += s[2] * kv;
                            acc[3] += s[3] * kv;
                        }
                    }
                }
                buf[row + x] = acc;
            }
        }
    }
}

// ============================================================================
// 2. Exact W3C Filter Effects Level 1 Color Matrix & Transfer Functions
// ============================================================================

#[cfg(feature = "tiny-skia")]
#[inline]
fn mat3_mul(m: [f32; 9], r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    (
        (m[0] * r + m[1] * g + m[2] * b).clamp(0.0, 1.0),
        (m[3] * r + m[4] * g + m[5] * b).clamp(0.0, 1.0),
        (m[6] * r + m[7] * g + m[8] * b).clamp(0.0, 1.0),
    )
}

#[cfg(feature = "tiny-skia")]
#[inline]
pub(crate) fn grayscale_matrix(amount: f32) -> [f32; 9] {
    let s = 1.0 - amount.clamp(0.0, 1.0);
    [
        0.2126 + 0.7874 * s,
        0.7152 - 0.7152 * s,
        0.0722 - 0.0722 * s,
        0.2126 - 0.2126 * s,
        0.7152 + 0.2848 * s,
        0.0722 - 0.0722 * s,
        0.2126 - 0.2126 * s,
        0.7152 - 0.7152 * s,
        0.0722 + 0.9278 * s,
    ]
}

#[cfg(feature = "tiny-skia")]
#[inline]
pub(crate) fn hue_rotate_matrix(deg: f32) -> [f32; 9] {
    let rad = deg.to_radians();
    let c = rad.cos();
    let s = rad.sin();
    [
        0.213 + 0.787 * c - 0.213 * s,
        0.715 - 0.715 * c - 0.715 * s,
        0.072 - 0.072 * c + 0.928 * s,
        0.213 - 0.213 * c + 0.143 * s,
        0.715 + 0.285 * c + 0.140 * s,
        0.072 - 0.072 * c - 0.283 * s,
        0.213 - 0.213 * c - 0.787 * s,
        0.715 - 0.715 * c + 0.715 * s,
        0.072 + 0.928 * c + 0.072 * s,
    ]
}

#[cfg(feature = "tiny-skia")]
#[inline]
pub(crate) fn saturate_matrix(amount: f32) -> [f32; 9] {
    let s = amount.max(0.0);
    [
        0.213 + 0.787 * s,
        0.715 - 0.715 * s,
        0.072 - 0.072 * s,
        0.213 - 0.213 * s,
        0.715 + 0.285 * s,
        0.072 - 0.072 * s,
        0.213 - 0.213 * s,
        0.715 - 0.715 * s,
        0.072 + 0.928 * s,
    ]
}

#[cfg(feature = "tiny-skia")]
#[inline]
pub(crate) fn sepia_matrix(amount: f32) -> [f32; 9] {
    let s = 1.0 - amount.clamp(0.0, 1.0);
    [
        0.393 + 0.607 * s,
        0.769 - 0.769 * s,
        0.189 - 0.189 * s,
        0.349 - 0.349 * s,
        0.686 + 0.314 * s,
        0.168 - 0.168 * s,
        0.272 - 0.272 * s,
        0.534 - 0.534 * s,
        0.131 + 0.869 * s,
    ]
}

/// Precompiled ordered color filter op executed in exact authored order on CPU (`tiny-skia`)
/// with per-op W3C `[0, 1]` sRGB clamping matching `COLOR_FILTER_WGSL` within <= 1/255.
#[cfg(feature = "tiny-skia")]
#[derive(Clone, Copy)]
enum CompiledColorOp {
    Brightness(f32),
    Contrast(f32, f32),
    Mat3([f32; 9]),
    Invert(f32, f32),
    Opacity(f32),
}

#[cfg(feature = "tiny-skia")]
#[inline]
fn compile_cpu_color_ops(ops: &[iss_core::values::ColorFilterOp]) -> Vec<CompiledColorOp> {
    use iss_core::values::ColorFilterOp;
    let mut out = Vec::with_capacity(ops.len());
    for &op in ops {
        match op {
            ColorFilterOp::Brightness(v) => out.push(CompiledColorOp::Brightness(v.max(0.0))),
            ColorFilterOp::Contrast(v) => {
                let co = v.max(0.0);
                out.push(CompiledColorOp::Contrast(co, 0.5 * (1.0 - co)));
            }
            ColorFilterOp::Grayscale(v) => out.push(CompiledColorOp::Mat3(grayscale_matrix(v))),
            ColorFilterOp::HueRotateDeg(d) => {
                out.push(CompiledColorOp::Mat3(hue_rotate_matrix(d)));
            }
            ColorFilterOp::Invert(v) => {
                let t = v.clamp(0.0, 1.0);
                out.push(CompiledColorOp::Invert(t, 1.0 - 2.0 * t));
            }
            ColorFilterOp::Opacity(v) => out.push(CompiledColorOp::Opacity(v.clamp(0.0, 1.0))),
            ColorFilterOp::Saturate(v) => out.push(CompiledColorOp::Mat3(saturate_matrix(v))),
            ColorFilterOp::Sepia(v) => out.push(CompiledColorOp::Mat3(sepia_matrix(v))),
        }
    }
    out
}

#[cfg(feature = "tiny-skia")]
#[inline(always)]
fn apply_compiled_ops_straight(
    ops: &[CompiledColorOp],
    mut r: f32,
    mut g: f32,
    mut b: f32,
    mut a: f32,
) -> [f32; 4] {
    for &op in ops {
        match op {
            CompiledColorOp::Brightness(br) => {
                r = (r * br).clamp(0.0, 1.0);
                g = (g * br).clamp(0.0, 1.0);
                b = (b * br).clamp(0.0, 1.0);
            }
            CompiledColorOp::Contrast(co, inc) => {
                r = (r * co + inc).clamp(0.0, 1.0);
                g = (g * co + inc).clamp(0.0, 1.0);
                b = (b * co + inc).clamp(0.0, 1.0);
            }
            CompiledColorOp::Mat3(m) => {
                (r, g, b) = mat3_mul(m, r, g, b);
            }
            CompiledColorOp::Invert(t, k) => {
                r = (t + r * k).clamp(0.0, 1.0);
                g = (t + g * k).clamp(0.0, 1.0);
                b = (t + b * k).clamp(0.0, 1.0);
            }
            CompiledColorOp::Opacity(o) => {
                a = (a * o).clamp(0.0, 1.0);
            }
        }
    }
    [r, g, b, a]
}

#[cfg(feature = "tiny-skia")]
fn apply_color_sequence_premul(buf: &mut [[f32; 4]], ops: &[iss_core::values::ColorFilterOp]) {
    if ops.is_empty() {
        return;
    }
    let compiled = compile_cpu_color_ops(ops);
    for px in buf.iter_mut() {
        let [r0, g0, b0, a0] = unpremul_rgba(*px);
        if a0 <= 1e-6 {
            *px = [0.0; 4];
        } else {
            let c = apply_compiled_ops_straight(&compiled, r0, g0, b0, a0);
            let ca = c[3];
            *px = [c[0] * ca, c[1] * ca, c[2] * ca, ca];
        }
    }
}

#[cfg(feature = "tiny-skia")]
fn hash_filter_chain(chain: &iss_core::values::FilterChain, mut h: u64) -> u64 {
    use iss_core::values::FilterOp;
    for &op in chain.as_slice() {
        match op {
            FilterOp::Blur(v) => {
                h = fx_mix(h, 1);
                h = fx_mix(h, u64::from(v.to_bits()));
            }
            FilterOp::Brightness(v) => {
                h = fx_mix(h, 2);
                h = fx_mix(h, u64::from(v.to_bits()));
            }
            FilterOp::Contrast(v) => {
                h = fx_mix(h, 3);
                h = fx_mix(h, u64::from(v.to_bits()));
            }
            FilterOp::Grayscale(v) => {
                h = fx_mix(h, 4);
                h = fx_mix(h, u64::from(v.to_bits()));
            }
            FilterOp::HueRotateDeg(v) => {
                h = fx_mix(h, 5);
                h = fx_mix(h, u64::from(v.to_bits()));
            }
            FilterOp::Invert(v) => {
                h = fx_mix(h, 6);
                h = fx_mix(h, u64::from(v.to_bits()));
            }
            FilterOp::Opacity(v) => {
                h = fx_mix(h, 7);
                h = fx_mix(h, u64::from(v.to_bits()));
            }
            FilterOp::Saturate(v) => {
                h = fx_mix(h, 8);
                h = fx_mix(h, u64::from(v.to_bits()));
            }
            FilterOp::Sepia(v) => {
                h = fx_mix(h, 9);
                h = fx_mix(h, u64::from(v.to_bits()));
            }
            FilterOp::DropShadow(ds) => {
                h = fx_mix(h, 10);
                h = fx_mix(h, u64::from(ds.offset_x.to_bits()));
                h = fx_mix(h, u64::from(ds.offset_y.to_bits()));
                h = fx_mix(h, u64::from(ds.blur_sigma.to_bits()));
                h = fx_mix(
                    h,
                    u64::from(u32::from_le_bytes([
                        ds.color.r, ds.color.g, ds.color.b, ds.color.a,
                    ])),
                );
            }
        }
    }
    h
}

/// Substitutes live `var(--name[, fallback])` references inside an arbitrary CSS string against
/// active `@theme` scopes.
fn substitute_active_theme_vars_str(raw: &str) -> String {
    if !raw.contains("var(") {
        return raw.to_owned();
    }
    let mut cur = raw.to_owned();
    for _ in 0..8 {
        let Some(pos) = cur.find("var(") else {
            break;
        };
        let after = &cur[pos + 4..];
        let mut depth = 1i32;
        let mut close_rel = None;
        for (idx, b) in after.bytes().enumerate() {
            match b {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        close_rel = Some(idx);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(end_rel) = close_rel else {
            break;
        };
        let inner = after[..end_rel].trim();
        let (name, fallback) = match inner.split_once(',') {
            Some((n, f)) => (n.trim(), Some(f.trim())),
            None => (inner, None),
        };
        let resolved = crate::theme_scope::with_active_theme_refs(|themes| {
            for th in themes.iter().rev() {
                if let Some(val) = th.get(name) {
                    if let Some(s) = val.as_str() {
                        return Some(s.to_owned());
                    }
                    if let Some(px) = th.get_px(name) {
                        return Some(format!("{px}px"));
                    }
                    if let Some(n) = th.get_number(name) {
                        return Some(format!("{n}"));
                    }
                }
            }
            None
        });
        let replacement = resolved.or_else(|| fallback.map(str::to_owned)).unwrap_or_default();
        let mut next = String::with_capacity(cur.len() + replacement.len());
        next.push_str(&cur[..pos]);
        next.push_str(&replacement);
        next.push_str(&after[end_rel + 1..]);
        cur = next;
    }
    cur
}

/// Converts structured Tailwind v4 utility slots in [`ColdFilters`] into an ordered [`FilterChain`].
pub(crate) fn filter_chain_from_cold_filters(
    filters: &ColdFilters,
    is_backdrop: bool,
    current_color: Color,
) -> iss_core::values::FilterChain {
    use iss_core::values::{DropShadowOp, FilterChain, FilterOp};
    let mut ops = Vec::new();
    if is_backdrop {
        if filters.backdrop_filter_none() {
            return FilterChain::EMPTY;
        }
        if let Some(b) = filters.backdrop_blur() {
            if b >= 0.05 {
                ops.push(FilterOp::Blur(b));
            }
        }
        if let Some(v) = filters.backdrop_brightness() {
            ops.push(FilterOp::Brightness(v));
        }
        if let Some(v) = filters.backdrop_contrast() {
            ops.push(FilterOp::Contrast(v));
        }
        if let Some(v) = filters.backdrop_grayscale() {
            ops.push(FilterOp::Grayscale(v));
        }
        if let Some(d) = filters.backdrop_hue_rotate() {
            ops.push(FilterOp::HueRotateDeg(d));
        }
        if let Some(v) = filters.backdrop_invert() {
            ops.push(FilterOp::Invert(v));
        }
        if let Some(v) = filters.backdrop_opacity() {
            ops.push(FilterOp::Opacity(v));
        }
        if let Some(v) = filters.backdrop_saturate() {
            ops.push(FilterOp::Saturate(v));
        }
        if let Some(v) = filters.backdrop_sepia() {
            ops.push(FilterOp::Sepia(v));
        }
    } else {
        if filters.filter_none() {
            return FilterChain::EMPTY;
        }
        if let Some(b) = filters.blur() {
            if b >= 0.05 {
                ops.push(FilterOp::Blur(b));
            }
        }
        if let Some(v) = filters.brightness() {
            ops.push(FilterOp::Brightness(v));
        }
        if let Some(v) = filters.contrast() {
            ops.push(FilterOp::Contrast(v));
        }
        if let Some(v) = filters.grayscale() {
            ops.push(FilterOp::Grayscale(v));
        }
        if let Some(d) = filters.hue_rotate() {
            ops.push(FilterOp::HueRotateDeg(d));
        }
        if let Some(v) = filters.invert() {
            ops.push(FilterOp::Invert(v));
        }
        if let Some(v) = filters.saturate() {
            ops.push(FilterOp::Saturate(v));
        }
        if let Some(v) = filters.sepia() {
            ops.push(FilterOp::Sepia(v));
        }
        if let Some(ds) = resolve_drop_shadow(filters, current_color) {
            ops.push(FilterOp::DropShadow(DropShadowOp {
                offset_x: ds.dx,
                offset_y: ds.dy,
                blur_sigma: ds.blur,
                color: iss_core::IssColor::rgba(
                    (ds.color.r * 255.0).round().clamp(0.0, 255.0) as u8,
                    (ds.color.g * 255.0).round().clamp(0.0, 255.0) as u8,
                    (ds.color.b * 255.0).round().clamp(0.0, 255.0) as u8,
                    (ds.color.a * 255.0).round().clamp(0.0, 255.0) as u8,
                ),
            }));
        }
    }
    FilterChain::from_vec(ops)
}

/// Resolves an ordered [`iss_core::values::FilterChain`] from a [`iss_core::StyleRef`],
/// preserving exact authored order for arbitrary `[filter:...]` / `[backdrop-filter:...]`
/// declarations and canonical Tailwind v4 order for utility slots.
pub(crate) fn resolve_filter_chain(
    style: &iss_core::StyleRef<'_>,
    is_backdrop: bool,
    current_color: Color,
) -> iss_core::values::FilterChain {
    let raw_opt = if is_backdrop {
        style.backdrop_filter_arbitrary()
    } else {
        style.filter_arbitrary()
    };
    if let Some(raw) = raw_opt {
        let subst = substitute_active_theme_vars_str(raw);
        if let Some(chain) = iss_core::values::filter::parse_css_filter_chain(&subst, is_backdrop) {
            return chain;
        }
    }
    style
        .cold_filters()
        .map(|f| filter_chain_from_cold_filters(f, is_backdrop, current_color))
        .unwrap_or(iss_core::values::FilterChain::EMPTY)
}

/// Unpremultiplies a premultiplied `[pr, pg, pb, a]` pixel into straight `[r, g, b, a]` in `[0, 1]`.
#[cfg(feature = "tiny-skia")]
#[inline(always)]
fn unpremul_rgba(px: [f32; 4]) -> [f32; 4] {
    let a = px[3];
    if a <= 1e-6 {
        [0.0; 4]
    } else if a < 0.9999 {
        let inv = 1.0 / a;
        [
            (px[0] * inv).clamp(0.0, 1.0),
            (px[1] * inv).clamp(0.0, 1.0),
            (px[2] * inv).clamp(0.0, 1.0),
            a,
        ]
    } else {
        [
            px[0].clamp(0.0, 1.0),
            px[1].clamp(0.0, 1.0),
            px[2].clamp(0.0, 1.0),
            1.0,
        ]
    }
}

// ============================================================================
// 3. Shape-Following Alpha-Silhouette Drop Shadow (`filter: drop-shadow(...)`)
// ============================================================================

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
#[derive(Clone, Copy)]
struct ResolvedDropShadow {
    dx: f32,
    dy: f32,
    blur: f32,
    color: Color,
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
fn resolve_drop_shadow(filters: &ColdFilters, current_color: Color) -> Option<ResolvedDropShadow> {
    let preset = filters.drop_shadow()?;
    if preset == DropShadowPreset::None {
        return None;
    }
    let sc = filters.drop_shadow_color();
    let sa = filters.drop_shadow_alpha();

    let (dx, dy, blur, color) = match preset {
        DropShadowPreset::None => return None,
        DropShadowPreset::Custom => {
            let cs = filters.drop_shadow_custom;
            let mut col = match sc {
                Some(ShadowColor::Color(c)) => to_iced_color(c),
                Some(ShadowColor::Current) => current_color,
                Some(ShadowColor::Inherit) | Some(ShadowColor::Initial) | None => {
                    to_iced_color(cs.color)
                }
            };
            if let Some(a) = sa {
                col.a = (col.a * a).clamp(0.0, 1.0);
            }
            (cs.dx(), cs.dy(), cs.blur(), col)
        }
        p => {
            let (dx, dy, blur, def_a) = p.layer()?;
            let mut col = match sc {
                Some(ShadowColor::Color(c)) => to_iced_color(c),
                Some(ShadowColor::Current) => current_color,
                Some(ShadowColor::Inherit) | Some(ShadowColor::Initial) | None => {
                    Color::from_rgba(0.0, 0.0, 0.0, def_a)
                }
            };
            if let Some(a) = sa {
                col.a = (col.a * a).clamp(0.0, 1.0);
            }
            (dx, dy, blur, col)
        }
    };
    if color.a <= 1e-5 {
        return None;
    }
    Some(ResolvedDropShadow { dx, dy, blur, color })
}

#[cfg(feature = "tiny-skia")]
fn apply_drop_shadow_to_rgba(
    pixels: &mut [[f32; 4]],
    alpha_buf: &mut Vec<f32>,
    alpha_tmp: &mut Vec<f32>,
    kernel: &mut Vec<f32>,
    w: usize,
    h: usize,
    ds: ResolvedDropShadow,
) {
    let n = w * h;
    alpha_buf.clear();
    alpha_buf.resize(n, 0.0);

    // Sample element alpha shifted by (dx, dy) using bilinear interpolation for subpixel offsets.
    let wi = w as isize;
    let hi = h as isize;
    for y in 0..h {
        let sy = (y as f32) - ds.dy;
        let y0 = sy.floor() as isize;
        let fy = sy - (y0 as f32);
        let row = y * w;
        for x in 0..w {
            let sx = (x as f32) - ds.dx;
            let x0 = sx.floor() as isize;
            let fx = sx - (x0 as f32);

            let sample = |ix: isize, iy: isize| -> f32 {
                if ix >= 0 && ix < wi && iy >= 0 && iy < hi {
                    pixels[(iy as usize) * w + (ix as usize)][3]
                } else {
                    0.0
                }
            };

            let a = if fx.abs() < 1e-4 && fy.abs() < 1e-4 {
                sample(x0, y0)
            } else {
                let a00 = sample(x0, y0);
                let a10 = sample(x0 + 1, y0);
                let a01 = sample(x0, y0 + 1);
                let a11 = sample(x0 + 1, y0 + 1);
                let top = a00 + (a10 - a00) * fx;
                let bot = a01 + (a11 - a01) * fx;
                top + (bot - top) * fy
            };
            alpha_buf[row + x] = a;
        }
    }

    // Chromium/Skia CSS `drop-shadow(dx dy blur color)` uses `stdDeviation = blur` (W3C Filter Effects 1).
    let sigma = ds.blur.max(0.0);
    if sigma >= 0.15 {
        crate::effects::gaussian_blur_alpha(alpha_buf, alpha_tmp, kernel, w, h, sigma, 0.0);
    }

    let sr = ds.color.r;
    let sg = ds.color.g;
    let sb = ds.color.b;
    let sa_mul = ds.color.a;

    // Composite original filtered element SourceOver the tinted alpha-silhouette shadow.
    for i in 0..n {
        let fg = pixels[i];
        let fa = fg[3].clamp(0.0, 1.0);
        let da = (alpha_buf[i] * sa_mul).clamp(0.0, 1.0);
        if da <= 1e-6 {
            continue;
        }
        let inv_fa = 1.0 - fa;
        let out_a = fa + da * inv_fa;
        if out_a <= 1e-6 {
            pixels[i] = [0.0; 4];
            continue;
        }
        let out_r = (fg[0] * fa + sr * da * inv_fa) / out_a;
        let out_g = (fg[1] * fa + sg * da * inv_fa) / out_a;
        let out_b = (fg[2] * fa + sb * da * inv_fa) / out_a;
        pixels[i] = [
            out_r.clamp(0.0, 1.0),
            out_g.clamp(0.0, 1.0),
            out_b.clamp(0.0, 1.0),
            out_a.clamp(0.0, 1.0),
        ];
    }
}

// ============================================================================
// 4. Offscreen Element Filter Compositor (`filter: ...` + optional `opacity`/`mask`)
// ============================================================================

/// Computes the outer bleed capture padding (in logical pixels) for all visual decorations
/// extending outside an element's border box: standard `shadow-sm..2xl` presets (`hot.flags`),
/// custom outer shadows & `text-shadow` (`cold_effects`), outer rings (`cold_layout` `ring-*`),
/// and outlines (`cold_border` `outline-*` + `outline-offset-*`).
///
/// Returns `0.0` when none of these outer decorations are present.
#[allow(dead_code)]
#[inline]
pub(crate) fn style_outer_bleed_pad(style: &iss_core::StyleRef<'_>) -> f32 {
    let effects = style.cold_effects();
    let ring_width = style.ring_width().unwrap_or(0.0);
    let ring_inset = effects.is_some_and(ColdEffects::ring_inset);
    let outline = style.outline_width().map(|ow| {
        (
            ow,
            style.outline_style().unwrap_or(iss_core::OutlineStyle::Solid),
            None,
            style.outline_offset().unwrap_or(0.0),
        )
    });
    decorations_outer_bleed_pad(
        style.shadow(),
        iced::Shadow::default(),
        ring_width,
        ring_inset,
        outline,
        effects,
    )
}

/// Computes the outer bleed capture padding (in logical pixels) from resolved box decorations
/// (matching `IssBoxConfig::transform_capture_pad()` without a forced `4.0` floor when no outer
/// decorations exist).
#[inline]
pub(crate) fn decorations_outer_bleed_pad(
    shadow_preset: Option<iss_core::ShadowPreset>,
    shadow: iced::Shadow,
    ring_width: f32,
    ring_inset: bool,
    outline: Option<(f32, iss_core::OutlineStyle, Option<Color>, f32)>,
    effects: Option<&ColdEffects>,
) -> f32 {
    let mut pad = 0.0f32;
    if let Some(sp) = shadow_preset {
        match sp {
            iss_core::ShadowPreset::None => {}
            iss_core::ShadowPreset::Custom => {
                if let Some(e) = effects {
                    let cs = e.outer_shadow_custom;
                    if cs.color.a > 0
                        && (cs.blur() > 0.0 || cs.spread() > 0.0 || cs.dx() != 0.0 || cs.dy() != 0.0)
                    {
                        let ext = cs.blur() * 1.5
                            + cs.spread().max(0.0)
                            + cs.dx().abs().max(cs.dy().abs())
                            + 4.0;
                        pad = pad.max(ext);
                    }
                }
            }
            p => {
                for &(dx, dy, blur, spread, _) in p.layers() {
                    let ext = blur * 1.5 + spread.max(0.0) + dx.abs().max(dy.abs()) + 4.0;
                    pad = pad.max(ext);
                }
            }
        }
    }
    if shadow.blur_radius > 0.0 || shadow.color.a > 0.0 {
        let ext = shadow.blur_radius * 1.5 + shadow.offset.x.abs().max(shadow.offset.y.abs()) + 4.0;
        pad = pad.max(ext);
    }
    if ring_width > 0.0 && !ring_inset {
        pad = pad.max(ring_width + 4.0);
    }
    if let Some((ow, ost, _, oo)) = outline {
        if ow > 0.0 && ost != iss_core::OutlineStyle::None {
            pad = pad.max(ow + oo.max(0.0) + 4.0);
        }
    }
    if let Some(e) = effects {
        let cs = e.outer_shadow_custom;
        if cs.color.a > 0
            && (cs.blur() > 0.0 || cs.spread() > 0.0 || cs.dx() != 0.0 || cs.dy() != 0.0)
        {
            let ext = cs.blur() * 1.5
                + cs.spread().max(0.0)
                + cs.dx().abs().max(cs.dy().abs())
                + 4.0;
            pad = pad.max(ext);
        } else if shadow_preset.is_none()
            && (e.shadow_color().is_some() || e.shadow_alpha().is_some())
        {
            pad = pad.max(64.0);
        }
        if let Some(ts) = e.text_shadow() {
            match ts {
                iss_core::TextShadowPreset::None => {}
                iss_core::TextShadowPreset::Custom => {
                    let tcs = e.text_shadow_custom;
                    let ext = tcs.blur() * 1.5 + tcs.dx().abs().max(tcs.dy().abs()) + 2.0;
                    pad = pad.max(ext);
                }
                p => {
                    for &(dx, dy, blur, _) in p.layers() {
                        let ext = blur * 1.5 + dx.abs().max(dy.abs()) + 2.0;
                        pad = pad.max(ext);
                    }
                }
            }
        }
        if ring_width <= 0.0 && !e.ring_inset() && e.ring_color_keyword().is_some() {
            pad = pad.max(16.0);
        }
    }
    pad.clamp(0.0, 220.0)
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
#[inline]
fn filter_effects_outer_pad(effects: Option<&ColdEffects>, extra_outer_pad: f32) -> f32 {
    let base = decorations_outer_bleed_pad(None, iced::Shadow::default(), 0.0, false, None, effects);
    base.max(extra_outer_pad.max(0.0)).clamp(0.0, 220.0)
}

/// Returns `(max_blur_px, max_ds_pad_px, effective_opacity_mul)` for a [`FilterChain`].
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
#[inline]
fn filter_chain_extents(chain: &iss_core::values::FilterChain) -> (f32, f32, f32) {
    use iss_core::values::FilterOp;
    let mut max_blur = 0.0f32;
    let mut max_ds = 0.0f32;
    let mut op_mul = 1.0f32;
    for &op in chain.as_slice() {
        match op {
            FilterOp::Blur(sigma) => {
                max_blur = max_blur.max(sigma.max(0.0));
            }
            FilterOp::DropShadow(ds) => {
                let pad = (ds.blur_sigma.max(0.0) * 3.0).ceil()
                    + ds.offset_x.abs().max(ds.offset_y.abs()).ceil()
                    + 4.0;
                max_ds = max_ds.max(pad);
            }
            FilterOp::Opacity(v) => {
                op_mul *= v.clamp(0.0, 1.0);
            }
            _ => {}
        }
    }
    (max_blur, max_ds, op_mul)
}

/// Renders a widget subtree into an offscreen surface, executes `chain` in exact authored order
/// (`ColorSequence`, `Blur`, `DropShadow`) via [`iss_core::values::compile_filter_passes`] on
/// BOTH `wgpu` and `tiny-skia`, applies optional `mask-*` and `opacity`, and composites onto
/// `renderer`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_subtree_with_filters_with_pad<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    border_widths: [f32; 4],
    border_radius: ResolvedCorners,
    user_pad: Padding,
    opacity: f32,
    effects: Option<&ColdEffects>,
    custom_mask_specs: Option<&[iss_core::values::PaintImageSpec<iss_core::storage::OwnedStorage>]>,
    clip_geom: Option<(Rectangle, &iss_core::values::ResolvedClipGeometry)>,
    chain: &iss_core::values::FilterChain,
    viewport: &Rectangle,
    extra_outer_pad: f32,
    draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    #[cfg(feature = "wgpu")]
    if crate::gpu::is_wgpu_renderer(renderer) {
        let (max_blur, max_ds_pad, _) = filter_chain_extents(chain);
        let blur_pad = (max_blur * 3.0).ceil();
        let pad = blur_pad
            .max(max_ds_pad)
            .max(filter_effects_outer_pad(effects, extra_outer_pad))
            .clamp(0.0, 220.0);

        let x0 = (bounds.x - pad).floor().max(viewport.x.floor());
        let y0 = (bounds.y - pad).floor().max(viewport.y.floor());
        let x1 = (bounds.x + bounds.width + pad)
            .ceil()
            .min((viewport.x + viewport.width).ceil());
        let y1 = (bounds.y + bounds.height + pad)
            .ceil()
            .min((viewport.y + viewport.height).ceil());
        let log_w = (x1 - x0).max(0.0);
        let log_h = (y1 - y0).max(0.0);
        if log_w < 1.0 || log_h < 1.0 {
            return true;
        }

        let capture_vp = Rectangle {
            x: x0,
            y: y0,
            width: log_w,
            height: log_h,
        };
        let scale = crate::gpu::GpuSubtreeCapture::effective_scale();
        let Some(cap) = crate::gpu::GpuSubtreeCapture::capture_with_scale(
            renderer,
            x0,
            y0,
            log_w,
            log_h,
            scale,
            capture_vp,
            draw_fn,
        ) else {
            return false;
        };

        let has_mask = effects.is_some_and(ColdEffects::has_active_mask)
            || custom_mask_specs.is_some_and(|s| !s.is_empty());
        let active_clip = clip_geom.filter(|(_, g)| !g.is_none());
        let css_mask_r8 = if has_mask {
            Some(crate::effects::cached_gpu_mask_r8(
                effects,
                custom_mask_specs,
                bounds,
                border_widths,
                border_radius,
                user_pad,
                x0,
                y0,
                cap.phys_w,
                cap.phys_h,
                cap.scale,
            ))
        } else {
            None
        };
        let (mask_r8, clip_sdf_kind, clip_sdf_params) = if let Some((ref_box, geom)) = active_clip {
            if let Some((sk, sp)) =
                crate::backend::clip_mask::analytical_wgpu_clip_sdf(geom, ref_box, x0, y0)
            {
                (css_mask_r8, sk, sp)
            } else {
                let clip_r8 = crate::backend::clip_mask::cached_gpu_clip_mask_r8(
                    geom, ref_box, x0, y0, cap.phys_w, cap.phys_h, cap.scale,
                );
                (
                    crate::backend::clip_mask::intersect_r8_masks(css_mask_r8, Some(clip_r8)),
                    0,
                    [0.0; 4],
                )
            }
        } else {
            (css_mask_r8, 0, [0.0; 4])
        };

        let passes = iss_core::values::compile_filter_passes(chain.as_slice());
        crate::gpu::draw_gpu_ordered_filter_chain(
            renderer,
            capture_vp,
            cap.pixels,
            cap.phys_w,
            cap.phys_h,
            cap.is_srgb,
            None,
            [0.0, 0.0, 1.0, 1.0],
            0, // zero edge outside element
            passes,
            cap.scale,
            opacity,
            ResolvedCorners::ZERO,
            mask_r8,
            clip_sdf_kind,
            clip_sdf_params,
        );
        return true;
    }

    #[cfg(feature = "tiny-skia")]
    {
        use iss_core::values::FilterPass;

        if crate::effects::downcast_skia_mut(renderer).is_none() {
            return false;
        }

        let (max_blur, max_ds_pad, _) = filter_chain_extents(chain);
        let blur_pad = (max_blur * 3.0).ceil();
        let pad = blur_pad
            .max(max_ds_pad)
            .max(filter_effects_outer_pad(effects, extra_outer_pad))
            .clamp(0.0, 220.0);

        let x0 = (bounds.x - pad).floor().max(viewport.x.floor());
        let y0 = (bounds.y - pad).floor().max(viewport.y.floor());
        let x1 = (bounds.x + bounds.width + pad)
            .ceil()
            .min((viewport.x + viewport.width).ceil());
        let y1 = (bounds.y + bounds.height + pad)
            .ceil()
            .min((viewport.y + viewport.height).ceil());
        let log_w = (x1 - x0).max(0.0);
        let log_h = (y1 - y0).max(0.0);
        if log_w < 1.0 || log_h < 1.0 {
            return true;
        }

        let capture_vp = Rectangle {
            x: x0,
            y: y0,
            width: log_w,
            height: log_h,
        };
        let Some(mut buf) = crate::effects::OffscreenBuffer::capture(
            renderer, x0, y0, log_w, log_h, capture_vp, draw_fn,
        ) else {
            return false;
        };

        let cap_w = buf.phys_w;
        let cap_h = buf.phys_h;
        let scale = buf.scale;
        let has_mask = effects.is_some_and(ColdEffects::has_active_mask)
            || custom_mask_specs.is_some_and(|s| !s.is_empty());
        let active_clip = clip_geom.filter(|(_, g)| !g.is_none());
        let has_clip = active_clip.is_some();
        let passes = iss_core::values::compile_filter_passes(chain.as_slice());

        let pre_cache_key = if max_blur >= 0.15 && !has_mask && !has_clip && max_ds_pad <= 0.0 {
            crate::effects::hash_skia_layers(buf.layers()).map(|lh| {
                let mut h = 0xd6e8_feb8_6659_fd93u64;
                h = fx_mix(h, lh);
                h = fx_mix(h, u64::from(cap_w));
                h = fx_mix(h, u64::from(cap_h));
                h = fx_mix(h, u64::from(scale.to_bits()));
                h = fx_mix(h, u64::from(opacity.to_bits()));
                hash_filter_chain(chain, h)
            })
        } else {
            None
        };
        if let Some(key) = pre_cache_key {
            if let Some(hit) = crate::frame_context::FrameContext::with(|ctx| {
                ctx.backend.skia.filters_scratch.borrow_mut().lookup_cached_image(key)
            }) {
                crate::effects::OffscreenBuffer::blit_handle(
                    renderer,
                    x0,
                    y0,
                    (cap_w as f32) / scale,
                    (cap_h as f32) / scale,
                    scale,
                    hit,
                );
                return true;
            }
        }

        let handle_opt = buf.rasterize_bgra(|src| {
            crate::frame_context::FrameContext::with(|ctx| {
                let mut sc = ctx.backend.skia.filters_scratch.borrow_mut();

                let cache_key = if pre_cache_key.is_some() {
                    pre_cache_key
                } else if max_blur >= 0.15 && !has_mask && !has_clip && max_ds_pad <= 0.0 {
                    let mut h = 0x9e37_79b9_7f4a_7c15u64;
                    h = fx_mix(h, u64::from(cap_w));
                    h = fx_mix(h, u64::from(cap_h));
                    h = fx_mix(h, u64::from(scale.to_bits()));
                    h = fx_mix(h, u64::from(opacity.to_bits()));
                    h = hash_filter_chain(chain, h);
                    let key = hash_bytes_u64(h, src);
                    if let Some(hit) = sc.lookup_cached_image(key) {
                        return hit;
                    }
                    Some(key)
                } else {
                    None
                };

                let w = cap_w as usize;
                let h = cap_h as usize;
                let n = w * h;
                let FiltersScratch {
                    ref mut rgba_f32,
                    ref mut tmp_f32,
                    ref mut ds_buf,
                    ref mut kernel,
                    ref mut alpha_buf,
                    ref mut alpha_tmp,
                    ref mut mask_field,
                    ..
                } = *sc;

                let mask_slice = if has_mask || has_clip {
                    if has_mask {
                        crate::effects::eval_mask_field(
                            effects,
                            custom_mask_specs,
                            bounds,
                            border_widths,
                            border_radius,
                            user_pad,
                            x0,
                            y0,
                            w,
                            h,
                            scale,
                            mask_field,
                        );
                    } else {
                        mask_field.clear();
                        mask_field.resize(n, 1.0);
                    }
                    if let Some((ref_box, geom)) = active_clip {
                        let mut clip_buf = Vec::new();
                        crate::backend::clip_mask::rasterize_clip_mask_f32(
                            geom, ref_box, x0, y0, w, h, scale, &mut clip_buf,
                        );
                        for (m, c) in mask_field.iter_mut().zip(clip_buf.iter()) {
                            *m *= *c;
                        }
                    }
                    Some(&mask_field[..n])
                } else {
                    None
                };

                rgba_f32.clear();
                rgba_f32.resize(n, [0.0; 4]);
                for (i, dst_px) in rgba_f32.iter_mut().enumerate().take(n) {
                    let base = i * 4;
                    let a = src[base + 3];
                    if a == 0 {
                        continue;
                    }
                    *dst_px = [
                        f32::from(src[base + 2]) * (1.0 / 255.0),
                        f32::from(src[base + 1]) * (1.0 / 255.0),
                        f32::from(src[base]) * (1.0 / 255.0),
                        f32::from(a) * (1.0 / 255.0),
                    ];
                }

                // Execute every FilterPass in exact authored order in premultiplied sRGB.
                for pass in passes.iter() {
                    match pass {
                        FilterPass::ColorSequence(ops) => {
                            apply_color_sequence_premul(rgba_f32, ops.as_slice());
                        }
                        FilterPass::Blur { sigma_px } => {
                            let sigma_phys = (*sigma_px * scale).max(0.0);
                            if sigma_phys >= 0.15 {
                                gaussian_blur_rgba_premul(
                                    rgba_f32,
                                    tmp_f32,
                                    ds_buf,
                                    kernel,
                                    w,
                                    h,
                                    sigma_phys,
                                    false,
                                );
                            }
                        }
                        FilterPass::DropShadow(ds) => {
                            // `apply_drop_shadow_to_rgba` expects straight RGBA in `rgba_f32`.
                            for px in rgba_f32.iter_mut() {
                                *px = unpremul_rgba(*px);
                            }
                            let resolved = ResolvedDropShadow {
                                dx: ds.offset_x * scale,
                                dy: ds.offset_y * scale,
                                blur: ds.blur_sigma * scale,
                                color: Color::from_rgba8(
                                    ds.color.r,
                                    ds.color.g,
                                    ds.color.b,
                                    f32::from(ds.color.a) / 255.0,
                                ),
                            };
                            apply_drop_shadow_to_rgba(
                                rgba_f32, alpha_buf, alpha_tmp, kernel, w, h, resolved,
                            );
                            for px in rgba_f32.iter_mut() {
                                let a = px[3];
                                *px = [px[0] * a, px[1] * a, px[2] * a, a];
                            }
                        }
                    }
                }

                let mut out = vec![0u8; n * 4];
                for i in 0..n {
                    let [r, g, b, a0] = unpremul_rgba(rgba_f32[i]);
                    if a0 <= 1e-6 {
                        continue;
                    }
                    let m = mask_slice.map_or(1.0, |f| f[i]) * opacity;
                    let a = (a0 * m).clamp(0.0, 1.0);
                    let out_a = (a * 255.0).round() as u8;
                    if out_a == 0 {
                        continue;
                    }
                    let base = i * 4;
                    out[base] = (r * 255.0).round().clamp(0.0, 255.0) as u8;
                    out[base + 1] = (g * 255.0).round().clamp(0.0, 255.0) as u8;
                    out[base + 2] = (b * 255.0).round().clamp(0.0, 255.0) as u8;
                    out[base + 3] = out_a;
                }

                let handle = widget_image::Handle::from_rgba(cap_w, cap_h, out);
                if let Some(key) = cache_key {
                    sc.store_cached_image(key, handle.clone());
                }
                handle
            })
        });

        if let Some(handle) = handle_opt {
            crate::effects::OffscreenBuffer::blit_handle(
                renderer,
                x0,
                y0,
                (cap_w as f32) / scale,
                (cap_h as f32) / scale,
                scale,
                handle,
            );
        }
        true
    }
    #[cfg(not(feature = "tiny-skia"))]
    {
        let _ = (
            renderer,
            bounds,
            border_widths,
            border_radius,
            user_pad,
            opacity,
            effects,
            chain,
            viewport,
            extra_outer_pad,
            draw_fn,
        );
        false
    }
}

// ============================================================================
// 5. Real Frosted-Glass Backdrop Filter Pipeline (`backdrop-filter: ...`)
// ============================================================================

/// Captures the rendered backdrop behind `bounds` expanded by `3 * sigma` clamped ONLY to the
/// backdrop-root surface (never pre-cropped at the element border box), runs `chain` in exact
/// authored order via [`iss_core::values::compile_filter_passes`] and shared
/// [`crate::backend::blur_math::BlurSchedule`] in premultiplied sRGB on both `wgpu` and
/// `tiny-skia`, crops to `bounds`, and clips to `eff_radius` with analytical SDF anti-aliasing.
pub(crate) fn draw_backdrop_filter<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    eff_radius: ResolvedCorners,
    chain: &iss_core::values::FilterChain,
    flush_before_read: bool,
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    let parent_rounded_clip = crate::effects::active_backdrop_rounded_clip();
    draw_backdrop_filter_with_parent_clip(
        renderer,
        bounds,
        eff_radius,
        chain,
        flush_before_read,
        parent_rounded_clip,
    )
}

/// Like [`draw_backdrop_filter`], explicitly applying an enclosing parent rounded-clip
/// (`parent_rounded_clip`) to the captured backdrop surface BEFORE executing `chain` so
/// unclipped child pixels outside a `rounded-* overflow-hidden` arc never bleed into blur.
pub(crate) fn draw_backdrop_filter_with_parent_clip<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    eff_radius: ResolvedCorners,
    chain: &iss_core::values::FilterChain,
    flush_before_read: bool,
    parent_rounded_clip: Option<(Rectangle, ResolvedCorners)>,
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    if chain.is_empty() {
        return false;
    }

    #[cfg(feature = "wgpu")]
    if crate::gpu::is_wgpu_renderer(renderer) {
        let (max_blur_px, _, eff_backdrop_opacity) = filter_chain_extents(chain);
        let snap_opt = if crate::gpu::has_active_gpu_backdrop() {
            if flush_before_read {
                let is_full_replace = max_blur_px >= 0.15 && eff_backdrop_opacity >= 0.999;
                crate::gpu::flush_active_gpu_backdrop_for_cover(
                    renderer,
                    is_full_replace.then_some(bounds),
                );
            }
            crate::gpu::current_gpu_backdrop_snapshot()
        } else if crate::effects::is_in_overlay_draw() {
            crate::gpu::capture_or_reuse_overlay_gpu_backdrop(
                renderer,
                bounds,
                crate::effects::current_overlay_draw_bounds(),
            )
        } else {
            None
        };
        let Some(snap) = snap_opt else {
            return false;
        };

        let Some(crop) = crate::effects::PixelRect::from_bounds_offset_scaled(
            bounds,
            snap.origin_x,
            snap.origin_y,
            snap.scale,
            snap.phys_w,
            snap.phys_h,
        ) else {
            return true;
        };
        let bx0 = crop.x0();
        let by0 = crop.y0();
        let out_w = crop.width();
        let out_h = crop.height();

        let sigma_phys = max_blur_px * snap.scale;
        let sched = crate::backend::blur_math::BlurSchedule::compute(
            [bx0, by0, out_w, out_h],
            [snap.phys_w, snap.phys_h],
            sigma_phys,
        );
        let [ex0, ey0, ew, eh] = sched.capture_rect;
        let crop_rect = sched.crop_uv;
        let passes = iss_core::values::compile_filter_passes(chain.as_slice());

        let inv_scale = 1.0 / snap.scale;
        let dst_bounds = Rectangle {
            x: snap.origin_x + (bx0 as f32) * inv_scale,
            y: snap.origin_y + (by0 as f32) * inv_scale,
            width: (out_w as f32) * inv_scale,
            height: (out_h as f32) * inv_scale,
        };
        let parent_pre_clip = parent_rounded_clip
            .or_else(|| {
                (!snap.clip_radii.is_zero()).then_some((
                    Rectangle {
                        x: snap.origin_x,
                        y: snap.origin_y,
                        width: snap.log_w,
                        height: snap.log_h,
                    },
                    snap.clip_radii,
                ))
            })
            .filter(|&(_, r)| !r.is_zero())
            .map(|(pb, pr)| {
                let p_off_x = (pb.x - snap.origin_x) * snap.scale - (ex0 as f32);
                let p_off_y = (pb.y - snap.origin_y) * snap.scale - (ey0 as f32);
                let p_w = pb.width * snap.scale;
                let p_h = pb.height * snap.scale;
                ([p_off_x, p_off_y, p_w, p_h], pr.scale(snap.scale).to_array())
            });
        match snap.pixels {
            crate::gpu::GpuPixelSource::GpuTexture(tex) => {
                crate::gpu::draw_gpu_ordered_filter_chain_clipped(
                    renderer,
                    dst_bounds,
                    tex,
                    snap.phys_w,
                    snap.phys_h,
                    snap.is_srgb,
                    Some([ex0, ey0, ew, eh]),
                    crop_rect,
                    1, // Clamp strictly at backdrop-root edges
                    passes,
                    snap.scale,
                    1.0,
                    eff_radius,
                    None,
                    0,
                    [0.0; 4],
                    parent_pre_clip,
                );
            }
            crate::gpu::GpuPixelSource::CpuRgba(rgba) => {
                let mut crop_rgba = vec![0u8; (ew as usize) * (eh as usize) * 4];
                let src_stride = (snap.phys_w as usize) * 4;
                let dst_stride = (ew as usize) * 4;
                for row in 0..(eh as usize) {
                    let src_off = ((ey0 as usize) + row) * src_stride + (ex0 as usize) * 4;
                    let dst_off = row * dst_stride;
                    if src_off + dst_stride <= rgba.len() {
                        crop_rgba[dst_off..dst_off + dst_stride]
                            .copy_from_slice(&rgba[src_off..src_off + dst_stride]);
                    }
                }
                crate::gpu::draw_gpu_ordered_filter_chain_clipped(
                    renderer,
                    dst_bounds,
                    Arc::from(crop_rgba),
                    ew,
                    eh,
                    snap.is_srgb,
                    None,
                    crop_rect,
                    1,
                    passes,
                    snap.scale,
                    1.0,
                    eff_radius,
                    None,
                    0,
                    [0.0; 4],
                    parent_pre_clip,
                );
            }
        }
        return true;
    }

    #[cfg(feature = "tiny-skia")]
    {
        use iss_core::values::FilterPass;

        let active_in_tree = crate::effects::has_active_backdrop();
        let active_overlay = !active_in_tree && crate::effects::is_in_overlay_draw();
        if (!active_in_tree && !active_overlay)
            || crate::effects::downcast_skia_mut(renderer).is_none()
        {
            return false;
        }
        if active_in_tree && flush_before_read {
            crate::effects::flush_active_backdrop(renderer);
        }

        let (max_blur_px, _, eff_backdrop_opacity) = filter_chain_extents(chain);
        let passes = iss_core::values::compile_filter_passes(chain.as_slice());

        let process_backdrop = |data: &[u8],
                                pm_w_u32: u32,
                                pm_h_u32: u32,
                                ox: i32,
                                oy: i32,
                                root_w: u32,
                                root_h: u32,
                                scale: f32| {
            let root_x0 = ox.max(0) as isize;
            let root_y0 = oy.max(0) as isize;
            let root_rect = crate::effects::PixelRect::from_signed_clamped(
                root_x0,
                root_y0,
                root_x0.saturating_add(root_w as isize),
                root_y0.saturating_add(root_h as isize),
                pm_w_u32,
                pm_h_u32,
            )?;
            let box_rect = crate::effects::PixelRect::from_f32_rounded_clamped(
                bounds.x * scale,
                bounds.y * scale,
                bounds.width * scale,
                bounds.height * scale,
                pm_w_u32,
                pm_h_u32,
            )?
            .intersect(root_rect)?;
            let bx0 = box_rect.x0();
            let by0 = box_rect.y0();
            let out_w = box_rect.width() as usize;
            let out_h = box_rect.height() as usize;

            let rel_bx = bx0.saturating_sub(root_rect.x0());
            let rel_by = by0.saturating_sub(root_rect.y0());
            let sched = crate::backend::blur_math::BlurSchedule::compute(
                [rel_bx, rel_by, box_rect.width(), box_rect.height()],
                [root_rect.width(), root_rect.height()],
                max_blur_px * scale,
            );
            let [rel_ex0, rel_ey0, ew_u32, eh_u32] = sched.capture_rect;
            let cap_x0 = (root_rect.x0() + rel_ex0) as usize;
            let cap_y0 = (root_rect.y0() + rel_ey0) as usize;
            let ew = ew_u32 as usize;
            let eh = eh_u32 as usize;
            let off_x = (bx0 as usize).saturating_sub(cap_x0);
            let off_y = (by0 as usize).saturating_sub(cap_y0);

            let eff_radius = eff_radius.scale(scale);
            let has_radius = !eff_radius.is_zero();
            let snap_w = out_w as f32;
            let snap_h = out_h as f32;
            let stride = pm_w_u32 as usize;

            let handle = crate::frame_context::FrameContext::with(|ctx| {
                let mut sc = ctx.backend.skia.filters_scratch.borrow_mut();

                let eff_r_arr = eff_radius.to_array();
                let cache_key = {
                    let mut h = 0x517c_c1b7_2722_0a95u64;
                    h = fx_mix(h, out_w as u64);
                    h = fx_mix(h, out_h as u64);
                    h = fx_mix(h, ew as u64);
                    h = fx_mix(h, eh as u64);
                    h = fx_mix(h, u64::from(scale.to_bits()));
                    for r in eff_r_arr {
                        h = fx_mix(h, u64::from(r.to_bits()));
                    }
                    if let Some((pb, pr)) = parent_rounded_clip {
                        for v in [pb.x, pb.y, pb.width, pb.height] {
                            h = fx_mix(h, u64::from(v.to_bits()));
                        }
                        for r in pr.to_array() {
                            h = fx_mix(h, u64::from(r.to_bits()));
                        }
                    }
                    h = hash_filter_chain(chain, h);
                    let key = if let Some(fk) = crate::effects::active_backdrop_flush_key() {
                        h = fx_mix(h, fk);
                        h = fx_mix(h, bx0 as u64);
                        fx_mix(h, by0 as u64)
                    } else {
                        hash_bgra_rect(data, stride, cap_x0, cap_y0, ew, eh, h)
                    };
                    if let Some(hit) = sc.lookup_cached_image(key) {
                        return hit;
                    }
                    Some(key)
                };

                let rn = ew * eh;
                let FiltersScratch {
                    ref mut rgba_f32,
                    ref mut tmp_f32,
                    ref mut ds_buf,
                    ref mut kernel,
                    ..
                } = *sc;

                rgba_f32.clear();
                rgba_f32.resize(rn, [0.0; 4]);
                for py in 0..eh {
                    let sy = cap_y0 + py;
                    let src_row = sy * stride;
                    let dst_row = py * ew;
                    for px in 0..ew {
                        let sx = cap_x0 + px;
                        let base = (src_row + sx) * 4;
                        let a = data[base + 3];
                        if a == 0 {
                            continue;
                        }
                        rgba_f32[dst_row + px] = [
                            f32::from(data[base + 2]) * (1.0 / 255.0),
                            f32::from(data[base + 1]) * (1.0 / 255.0),
                            f32::from(data[base]) * (1.0 / 255.0),
                            f32::from(a) * (1.0 / 255.0),
                        ];
                    }
                }

                // Apply enclosing parent rounded-clip BEFORE executing blur/filter passes so
                // unclipped child pixels outside a `rounded-* overflow-hidden` arc never bleed
                // into the Gaussian blur kernel (matches `wgpu` `sdf_kind == 3`).
                if let Some((pb, pr)) = parent_rounded_clip.filter(|&(_, r)| !r.is_zero()) {
                    let pr_phys = pr.scale(scale);
                    let pr_arr = pr_phys.to_array();
                    let max_p_top = pr_arr[0].max(pr_arr[1]) + 2.0;
                    let max_p_bot = pr_arr[2].max(pr_arr[3]) + 2.0;
                    let max_p_left = pr_arr[0].max(pr_arr[3]) + 2.0;
                    let max_p_right = pr_arr[1].max(pr_arr[2]) + 2.0;
                    let px0 = pb.x * scale;
                    let py0 = pb.y * scale;
                    let pw = pb.width * scale;
                    let ph = pb.height * scale;
                    for py in 0..eh {
                        let ly = (cap_y0 as f32 + py as f32 + 0.5) - py0;
                        if ly >= max_p_top && ly <= (ph - max_p_bot) {
                            continue;
                        }
                        let dst_row = py * ew;
                        for px in 0..ew {
                            let lx = (cap_x0 as f32 + px as f32 + 0.5) - px0;
                            if lx >= max_p_left && lx <= (pw - max_p_right) {
                                continue;
                            }
                            let d = crate::effects::rounded_rect_sdf(lx, ly, pw, ph, pr_phys);
                            let cov = (0.5 - d).clamp(0.0, 1.0);
                            if cov < 0.999 {
                                let p = &mut rgba_f32[dst_row + px];
                                p[0] *= cov;
                                p[1] *= cov;
                                p[2] *= cov;
                            }
                        }
                    }
                }

                // Execute every FilterPass in exact authored order in premultiplied sRGB.
                for pass in passes.iter() {
                    match pass {
                        FilterPass::ColorSequence(ops) => {
                            apply_color_sequence_premul(rgba_f32, ops.as_slice());
                        }
                        FilterPass::Blur { sigma_px } => {
                            let sigma_phys = (*sigma_px * scale).max(0.0);
                            if sigma_phys >= 0.15 {
                                gaussian_blur_rgba_premul(
                                    rgba_f32,
                                    tmp_f32,
                                    ds_buf,
                                    kernel,
                                    ew,
                                    eh,
                                    sigma_phys,
                                    true,
                                );
                            }
                        }
                        FilterPass::DropShadow(_) => {}
                    }
                }

                let mut out = vec![0u8; out_w * out_h * 4];
                let max_top = eff_r_arr[0].max(eff_r_arr[1]) + 2.0;
                let max_bot = eff_r_arr[2].max(eff_r_arr[3]) + 2.0;
                let max_left = eff_r_arr[0].max(eff_r_arr[3]) + 2.0;
                let max_right = eff_r_arr[1].max(eff_r_arr[2]) + 2.0;

                for py in 0..out_h {
                    let ly = py as f32 + 0.5;
                    let in_corner_y = has_radius && (ly < max_top || ly > (snap_h - max_bot));
                    let src_row = (off_y + py).min(eh.saturating_sub(1)) * ew;
                    let dst_row = py * out_w;
                    for px in 0..out_w {
                        let cov = if in_corner_y {
                            let lx = px as f32 + 0.5;
                            if lx < max_left || lx > (snap_w - max_right) {
                                let d = crate::effects::rounded_rect_sdf(
                                    lx,
                                    ly,
                                    snap_w,
                                    snap_h,
                                    eff_radius,
                                );
                                (0.5 - d).clamp(0.0, 1.0)
                            } else {
                                1.0
                            }
                        } else {
                            1.0
                        };
                        if cov <= 1e-5 {
                            continue;
                        }
                        let sx = (off_x + px).min(ew.saturating_sub(1));
                        let [r, g, b, a0] = unpremul_rgba(rgba_f32[src_row + sx]);
                        if a0 <= 1e-6 {
                            continue;
                        }
                        let out_a = (a0 * cov * 255.0).round().clamp(0.0, 255.0) as u8;
                        if out_a == 0 {
                            continue;
                        }
                        let base = (dst_row + px) * 4;
                        out[base] = (r * 255.0).round().clamp(0.0, 255.0) as u8;
                        out[base + 1] = (g * 255.0).round().clamp(0.0, 255.0) as u8;
                        out[base + 2] = (b * 255.0).round().clamp(0.0, 255.0) as u8;
                        out[base + 3] = out_a;
                    }
                }
                let handle = widget_image::Handle::from_rgba(out_w as u32, out_h as u32, out);
                if let Some(key) = cache_key {
                    sc.store_cached_image(key, handle.clone());
                }
                handle
            });

            let inv_scale = 1.0 / scale;
            Some((
                (bx0 as f32) * inv_scale,
                (by0 as f32) * inv_scale,
                (out_w as f32) * inv_scale,
                (out_h as f32) * inv_scale,
                scale,
                handle,
            ))
        };

        let result = if active_in_tree {
            crate::effects::with_active_backdrop(process_backdrop).flatten()
        } else {
            crate::effects::with_overlay_skia_backdrop(
                renderer,
                bounds,
                crate::effects::current_overlay_draw_bounds(),
                process_backdrop,
            )
            .flatten()
        };

        if let Some((x, y, draw_w, draw_h, snap_scale, handle)) = result {
            if active_in_tree && flush_before_read && max_blur_px >= 0.15 {
                crate::effects::clear_active_backdrop_rounded(
                    bounds,
                    eff_radius,
                    eff_backdrop_opacity,
                );
            }
            crate::effects::OffscreenBuffer::blit_handle(
                renderer,
                x,
                y,
                draw_w,
                draw_h,
                snap_scale,
                handle,
            );
        }
        true
    }
    #[cfg(not(feature = "tiny-skia"))]
    {
        let _ = (renderer, bounds, eff_radius, chain, flush_before_read);
        false
    }
}
