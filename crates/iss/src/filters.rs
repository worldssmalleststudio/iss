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
#[cfg(any(test, feature = "tiny-skia"))]
use iced::Color;
use iced::{Padding, Rectangle};

use iss_core::values::MaskStack;
use iss_core::{ComputedStyle, ResolvedCorners};

#[cfg(feature = "tiny-skia")]
struct CachedFilterImage {
    key: u64,
    handle: widget_image::Handle,
    all_opaque: bool,
}

#[cfg(feature = "tiny-skia")]
#[derive(Default)]
pub(crate) struct FiltersScratch {
    kernel: Vec<f32>,
    rgba_f32: Vec<[f32; 4]>,
    tmp_f32: Vec<[f32; 4]>,
    ds_buf: Vec<[f32; 4]>,
    row_y: Vec<[f32; 4]>,
    row_y_q8: Vec<[i32; 3]>,
    x_map: Vec<(u32, u32, f32)>,
    x_map_q8: Vec<(u32, u32, i32)>,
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
    fn lookup_cached_image(&mut self, key: u64) -> Option<(widget_image::Handle, bool)> {
        let pos = self.image_cache.iter().position(|e| e.key == key)?;
        let entry = self.image_cache.remove(pos);
        let handle = entry.handle.clone();
        let all_opaque = entry.all_opaque;
        self.image_cache.push(entry);
        Some((handle, all_opaque))
    }

    fn store_cached_image(&mut self, key: u64, handle: widget_image::Handle, all_opaque: bool) {
        if let Some(pos) = self.image_cache.iter().position(|e| e.key == key) {
            self.image_cache.remove(pos);
        } else if self.image_cache.len() >= MAX_FILTER_IMAGE_CACHE {
            self.image_cache.remove(0);
        }
        self.image_cache.push(CachedFilterImage {
            key,
            handle,
            all_opaque,
        });
    }
}

// ============================================================================
// 1. Separable 2D Gaussian Blur on Premultiplied RGBA
// ============================================================================

/// Edge sampling mode for separable 2D Gaussian blur, unified with `GAUSSIAN_BLUR_WGSL`.
#[cfg(feature = "tiny-skia")]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum BlurEdgeMode {
    /// Out-of-bounds samples are transparent `[0, 0, 0, 0]` (used by element `filter: blur(...)`).
    Zero,
    /// Out-of-bounds samples clamp strictly to the nearest edge pixel (`SkTileMode::kClamp`,
    /// matching `wgpu` `edge_mode = 1` and Chromium `backdrop-filter: blur(...)`).
    Clamp,
}

/// Separable 2D Gaussian blur on a 4-channel premultiplied `[r, g, b, a]` buffer.
/// Automatically downsamples by 2x/4x/8x for large sigmas (matching Skia's `SkBlurEngine`
/// pyramid decimation for 64x-512x speedup with sub-1/255 error) before running the exact
/// separable Gaussian pass and bilinearly upsampling back to `(w, h)`.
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
    edge_mode: BlurEdgeMode,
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
        gaussian_blur_rgba_premul_full(ds_buf, tmp, kernel, dw, dh, sigma_ds, edge_mode);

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

    gaussian_blur_rgba_premul_full(buf, tmp, kernel, w, h, sigma, edge_mode);
}

#[cfg(feature = "tiny-skia")]
fn gaussian_blur_rgba_premul_full(
    buf: &mut [[f32; 4]],
    tmp: &mut Vec<[f32; 4]>,
    kernel: &mut Vec<f32>,
    w: usize,
    h: usize,
    sigma: f32,
    edge_mode: BlurEdgeMode,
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
            match edge_mode {
                BlurEdgeMode::Clamp => {
                    for (ki, &kv) in kernel.iter().enumerate() {
                        let sx = (xi + (ki as isize) - r_isize).clamp(0, w_isize - 1) as usize;
                        let s = buf[row + sx];
                        acc[0] += s[0] * kv;
                        acc[1] += s[1] * kv;
                        acc[2] += s[2] * kv;
                        acc[3] += s[3] * kv;
                    }
                }
                BlurEdgeMode::Zero => {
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
            match edge_mode {
                BlurEdgeMode::Clamp => {
                    for (ki, &kv) in kernel.iter().enumerate() {
                        let sx = (xi + (ki as isize) - r_isize).clamp(0, w_isize - 1) as usize;
                        let s = buf[row + sx];
                        acc[0] += s[0] * kv;
                        acc[1] += s[1] * kv;
                        acc[2] += s[2] * kv;
                        acc[3] += s[3] * kv;
                    }
                }
                BlurEdgeMode::Zero => {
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
            }
            tmp_slice[row + x] = acc;
        }
    }

    // Vertical pass: row-major unit-stride contiguous accumulation (`ki` outer, `x` inner)
    // for L1 cache locality and SIMD auto-vectorization.
    let interior_y_start = radius.min(h);
    let interior_y_end = h.saturating_sub(radius).max(interior_y_start);
    for y in 0..h {
        let row = y * w;
        let dst_row = &mut buf[row..row + w];
        dst_row.fill([0.0; 4]);
        if y >= interior_y_start && y < interior_y_end {
            let base_y = y - radius;
            for (ki, &kv) in kernel.iter().enumerate() {
                let src_base = (base_y + ki) * w;
                let src_row = &tmp_slice[src_base..src_base + w];
                for (d, s) in dst_row.iter_mut().zip(src_row.iter()) {
                    d[0] += s[0] * kv;
                    d[1] += s[1] * kv;
                    d[2] += s[2] * kv;
                    d[3] += s[3] * kv;
                }
            }
        } else {
            let yi = y as isize;
            match edge_mode {
                BlurEdgeMode::Clamp => {
                    for (ki, &kv) in kernel.iter().enumerate() {
                        let sy = (yi + (ki as isize) - r_isize).clamp(0, h_isize - 1) as usize;
                        let src_base = sy * w;
                        let src_row = &tmp_slice[src_base..src_base + w];
                        for (d, s) in dst_row.iter_mut().zip(src_row.iter()) {
                            d[0] += s[0] * kv;
                            d[1] += s[1] * kv;
                            d[2] += s[2] * kv;
                            d[3] += s[3] * kv;
                        }
                    }
                }
                BlurEdgeMode::Zero => {
                    for (ki, &kv) in kernel.iter().enumerate() {
                        let sy = yi + (ki as isize) - r_isize;
                        if sy >= 0 && sy < h_isize {
                            let src_base = (sy as usize) * w;
                            let src_row = &tmp_slice[src_base..src_base + w];
                            for (d, s) in dst_row.iter_mut().zip(src_row.iter()) {
                                d[0] += s[0] * kv;
                                d[1] += s[1] * kv;
                                d[2] += s[2] * kv;
                                d[3] += s[3] * kv;
                            }
                        }
                    }
                }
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
    let s = if amount.is_finite() {
        amount.max(0.0)
    } else if amount.is_nan() {
        1.0
    } else if amount.is_sign_positive() {
        1e6
    } else {
        0.0
    };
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
/// Resolves an ordered [`iss_core::values::FilterChain`] from a [`iss_core::StyleRef`],
/// preserving exact authored order for arbitrary `[filter:...]` / `[backdrop-filter:...]`
/// declarations and canonical Tailwind v4 order for utility slots.
#[cfg(test)]
pub(crate) fn resolve_filter_chain(
    style: &iss_core::StyleRef<'_>,
    is_backdrop: bool,
    current_color: Color,
) -> iss_core::values::FilterChain {
    let (mut parent, eval_env) = crate::frame_context::current_live_compute_env(None);
    let cur = iss_core::IssColor::rgba(
        (current_color.r * 255.0).round().clamp(0.0, 255.0) as u8,
        (current_color.g * 255.0).round().clamp(0.0, 255.0) as u8,
        (current_color.b * 255.0).round().clamp(0.0, 255.0) as u8,
        (current_color.a * 255.0).round().clamp(0.0, 255.0) as u8,
    );
    let mut text = (*parent.text).clone();
    text.color = cur;
    parent.text = std::sync::Arc::new(text);
    let computed = style.as_spec().compute(&parent, &eval_env);
    let Some(eff) = computed.effects.as_deref() else {
        return iss_core::values::FilterChain::EMPTY;
    };
    if is_backdrop {
        eff.backdrop_filters.clone()
    } else {
        eff.filters.clone()
    }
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

#[cfg(feature = "tiny-skia")]
#[derive(Clone, Copy)]
struct ResolvedDropShadow {
    dx: f32,
    dy: f32,
    blur: f32,
    color: Color,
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

/// Computes the outer bleed capture padding (in logical pixels) from a resolved [`ComputedStyle`]
/// (outer box shadows, outer ring, outline, and text shadows).
#[inline]
pub(crate) fn decorations_outer_bleed_pad(
    computed: &ComputedStyle,
    shadow: iced::Shadow,
) -> f32 {
    let mut pad = 0.0f32;
    for s in computed.surface.box_shadows.as_slice() {
        if !s.inset && s.color.a > 0 {
            let ext = s.blur * 1.5
                + s.spread.max(0.0)
                + s.offset_x.abs().max(s.offset_y.abs())
                + 4.0;
            pad = pad.max(ext);
        }
    }
    if shadow.blur_radius > 0.0 || shadow.color.a > 0.0 {
        let ext =
            shadow.blur_radius * 1.5 + shadow.offset.x.abs().max(shadow.offset.y.abs()) + 4.0;
        pad = pad.max(ext);
    }
    if let Some(ring) = computed.surface.ring
        && ring.width_px > 0.0 && !ring.inset {
            pad = pad.max(ring.width_px + 4.0);
        }
    if let Some(out) = computed.surface.outline
        && out.width_px > 0.0 && out.style != iss_core::OutlineStyle::None {
            pad = pad.max(out.width_px + out.offset_px.max(0.0) + 4.0);
        }
    if let Some(reset) = computed.text.reset.as_deref() {
        for ts in reset.text_shadows.as_slice() {
            if ts.color.a > 0 {
                let ext = ts.blur * 1.5 + ts.offset_x.abs().max(ts.offset_y.abs()) + 2.0;
                pad = pad.max(ext);
            }
        }
    }
    pad.clamp(0.0, 220.0)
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
    mask: Option<&MaskStack>,
    clip_geom: Option<(Rectangle, &iss_core::values::ResolvedClipGeometry)>,
    chain: &iss_core::values::FilterChain,
    viewport: &Rectangle,
    extra_outer_pad: f32,
    flush_outer_backdrop: bool,
    draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    #[cfg(not(any(feature = "wgpu", feature = "tiny-skia")))]
    let _ = (clip_geom, flush_outer_backdrop);
    #[cfg(all(feature = "wgpu", not(feature = "tiny-skia")))]
    let _ = flush_outer_backdrop;
    #[cfg(feature = "wgpu")]
    if crate::gpu::is_wgpu_renderer(renderer) {
        let (max_blur, max_ds_pad, _) = filter_chain_extents(chain);
        let blur_pad = (max_blur * 3.0).ceil();
        let pad = blur_pad
            .max(max_ds_pad)
            .max(extra_outer_pad.max(0.0))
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

        let active_mask = mask.filter(|m| !m.is_empty());
        let active_clip = clip_geom.filter(|(_, g)| !g.is_none());
        let css_mask_r8 = if let Some(m) = active_mask {
            Some(crate::effects::cached_gpu_mask_r8(
                m,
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
            .max(extra_outer_pad.max(0.0))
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
        let Some(mut buf) = crate::effects::OffscreenBuffer::capture_opts(
            renderer,
            x0,
            y0,
            log_w,
            log_h,
            capture_vp,
            flush_outer_backdrop,
            draw_fn,
        ) else {
            return false;
        };

        let cap_w = buf.phys_w;
        let cap_h = buf.phys_h;
        let scale = buf.scale;
        let active_mask = mask.filter(|m| !m.is_empty());
        let has_mask = active_mask.is_some();
        let active_clip = clip_geom.filter(|(_, g)| !g.is_none());
        let has_clip = active_clip.is_some();
        let passes = iss_core::values::compile_filter_passes(chain.as_slice());

        let pre_cache_key = if max_blur >= 0.15 && !has_mask && !has_clip && max_ds_pad <= 0.0 {
            crate::effects::hash_skia_layers(buf.layers()).map(|lh| {
                let mut h = 0xd6e8_feb8_6659_fd93u64;
                h = fx_mix(h, lh);
                h = fx_mix(h, u64::from(cap_w));
                h = fx_mix(h, u64::from(cap_h));
                h = fx_mix(h, u64::from((scale * 64.0).round() as u32));
                h = fx_mix(h, u64::from(opacity.to_bits()));
                hash_filter_chain(chain, h)
            })
        } else {
            None
        };
        if let Some(key) = pre_cache_key
            && let Some((hit, _)) = crate::frame_context::FrameContext::with(|ctx| {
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

        let handle_opt = buf.rasterize_bgra(|src| {
            crate::frame_context::FrameContext::with(|ctx| {
                let mut sc = ctx.backend.skia.filters_scratch.borrow_mut();

                let cache_key = if pre_cache_key.is_some() {
                    pre_cache_key
                } else if max_blur >= 0.15 && !has_mask && !has_clip && max_ds_pad <= 0.0 {
                    let mut h = 0x9e37_79b9_7f4a_7c15u64;
                    h = fx_mix(h, u64::from(cap_w));
                    h = fx_mix(h, u64::from(cap_h));
                    h = fx_mix(h, u64::from((scale * 64.0).round() as u32));
                    h = fx_mix(h, u64::from(opacity.to_bits()));
                    h = hash_filter_chain(chain, h);
                    let key = hash_bytes_u64(h, src);
                    if let Some((hit, _)) = sc.lookup_cached_image(key) {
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
                    if let Some(m) = active_mask {
                        crate::effects::eval_mask_field(
                            m,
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
                                    BlurEdgeMode::Zero,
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
                    sc.store_cached_image(key, handle.clone(), false);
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
            mask,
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

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
#[inline]
fn expand_overlay_backdrop_bounds(bounds: Rectangle, max_blur_px: f32) -> Rectangle {
    if !max_blur_px.is_finite() || max_blur_px < 0.15 {
        return bounds;
    }
    let pad = (max_blur_px * 3.0).ceil();
    let x0 = (bounds.x - pad).max(0.0);
    let y0 = (bounds.y - pad).max(0.0);
    let mut x1 = (bounds.x + bounds.width + pad).max(x0 + 1.0);
    let mut y1 = (bounds.y + bounds.height + pad).max(y0 + 1.0);
    if let Some(vp) = crate::effects::current_overlay_viewport_size() {
        if vp.width.is_finite() && vp.width > 0.0 {
            x1 = x1.min(vp.width.max(bounds.x + bounds.width));
        }
        if vp.height.is_finite() && vp.height > 0.0 {
            y1 = y1.min(vp.height.max(bounds.y + bounds.height));
        }
    }
    Rectangle {
        x: x0,
        y: y0,
        width: (x1 - x0).max(1.0),
        height: (y1 - y0).max(1.0),
    }
}

/// Captures the rendered backdrop behind `bounds` expanded by `3 * sigma` clamped ONLY to the
/// backdrop-root surface (never pre-cropped at the element border box), applies an enclosing
/// parent rounded-clip (`parent_rounded_clip`) BEFORE executing `chain` so unclipped child pixels
/// outside a `rounded-* overflow-hidden` arc never bleed into blur, runs `chain` in exact
/// authored order via [`iss_core::values::compile_filter_passes`] and shared
/// [`crate::backend::blur_math::BlurSchedule`] in premultiplied sRGB on both `wgpu` and
/// `tiny-skia`, crops to `bounds`, and clips to `eff_radius` with analytical SDF anti-aliasing.
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_backdrop_filter_with_parent_clip<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    eff_radius: ResolvedCorners,
    chain: &iss_core::values::FilterChain,
    opacity: f32,
    flush_before_read: bool,
    parent_rounded_clip: Option<(Rectangle, ResolvedCorners)>,
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    let opacity = opacity.clamp(0.0, 1.0);
    if chain.is_empty() || opacity <= 1e-4 {
        return false;
    }

    #[cfg(not(any(feature = "wgpu", feature = "tiny-skia")))]
    let _ = parent_rounded_clip;
    #[cfg(feature = "wgpu")]
    if crate::gpu::is_wgpu_renderer(renderer) {
        let (max_blur_px, _, eff_backdrop_opacity) = filter_chain_extents(chain);
        let snap_opt = if crate::gpu::has_active_gpu_backdrop() {
            if flush_before_read {
                let is_full_replace =
                    max_blur_px >= 0.15 && eff_backdrop_opacity >= 0.999 && opacity >= 0.999;
                crate::gpu::flush_active_gpu_backdrop_for_cover(
                    renderer,
                    is_full_replace.then_some(bounds),
                );
            }
            crate::gpu::current_gpu_backdrop_snapshot()
        } else if crate::effects::is_in_overlay_draw() {
            crate::gpu::capture_or_reuse_overlay_gpu_backdrop(
                renderer,
                expand_overlay_backdrop_bounds(bounds, max_blur_px),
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
        // Pre-backdrop layer barrier: isolate `OrderedFilterChain` (sublayer 3 primitive) into
        // its own `iced_wgpu` layer strictly AFTER prior siblings so native `Image` (sublayer 4)
        // or `Text` (sublayer 5) drawn before this glass surface can never sort above the blur.
        let barrier_bounds = Rectangle {
            x: dst_bounds.x - 1.0,
            y: dst_bounds.y - 1.0,
            width: dst_bounds.width + 2.0,
            height: dst_bounds.height + 2.0,
        };
        match snap.pixels {
            crate::gpu::GpuPixelSource::GpuTexture(tex) => {
                renderer.with_layer(barrier_bounds, |r| {
                    crate::gpu::draw_gpu_ordered_filter_chain_clipped(
                        r,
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
                        opacity,
                        eff_radius,
                        None,
                        0,
                        [0.0; 4],
                        parent_pre_clip,
                    );
                });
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
                renderer.with_layer(barrier_bounds, |r| {
                    crate::gpu::draw_gpu_ordered_filter_chain_clipped(
                        r,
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
                        opacity,
                        eff_radius,
                        None,
                        0,
                        [0.0; 4],
                        parent_pre_clip,
                    );
                });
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
        let (max_blur_px, _, eff_backdrop_opacity) = filter_chain_extents(chain);
        if active_in_tree && flush_before_read {
            let blur_pad = (max_blur_px * 3.0).ceil() + 4.0;
            let query_rect = Rectangle {
                x: bounds.x - blur_pad,
                y: bounds.y - blur_pad,
                width: bounds.width + blur_pad * 2.0,
                height: bounds.height + blur_pad * 2.0,
            };
            crate::effects::flush_active_backdrop_if_intersects(renderer, query_rect);
        }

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

            let (handle, all_opaque_out) = crate::frame_context::FrameContext::with(|ctx| {
                let perf_t0 = crate::perf_trace::start();
                let mut sc = ctx.backend.skia.filters_scratch.borrow_mut();

                let eff_r_arr = eff_radius.to_array();
                let cache_key = {
                    let mut h = 0x517c_c1b7_2722_0a95u64;
                    h = fx_mix(h, out_w as u64);
                    h = fx_mix(h, out_h as u64);
                    h = fx_mix(h, ew as u64);
                    h = fx_mix(h, eh as u64);
                    h = fx_mix(h, u64::from((scale * 64.0).round() as u32));
                    h = fx_mix(h, u64::from(opacity.to_bits()));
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
                    if let Some((hit, hit_opaque)) = sc.lookup_cached_image(key) {
                        crate::perf_trace::rec_bd_filter(perf_t0, true);
                        return (hit, hit_opaque);
                    }
                    Some(key)
                };

                let has_parent_clip = parent_rounded_clip.is_some_and(|(pb, pr)| {
                    if pr.is_zero() {
                        return false;
                    }
                    let pr_arr = pr.scale(scale).to_array();
                    let px0 = pb.x * scale;
                    let py0 = pb.y * scale;
                    let px1 = (pb.x + pb.width) * scale;
                    let py1 = (pb.y + pb.height) * scale;
                    let cx0 = cap_x0 as f32;
                    let cy0 = cap_y0 as f32;
                    let cx1 = (cap_x0 + ew) as f32;
                    let cy1 = (cap_y0 + eh) as f32;
                    let inside = cx0 >= px0 - 0.5 && cy0 >= py0 - 0.5 && cx1 <= px1 + 0.5 && cy1 <= py1 + 0.5;
                    let clear_tl = cx0 >= px0 + pr_arr[0] || cy0 >= py0 + pr_arr[0];
                    let clear_tr = cx1 <= px1 - pr_arr[1] || cy0 >= py0 + pr_arr[1];
                    let clear_br = cx1 <= px1 - pr_arr[2] || cy1 <= py1 - pr_arr[2];
                    let clear_bl = cx0 >= px0 + pr_arr[3] || cy1 <= py1 - pr_arr[3];
                    !(inside && clear_tl && clear_tr && clear_br && clear_bl)
                });

                // Fast fused zero-intermediate path for `[Blur]` and `[Blur, ColorSequence]` when
                // `downscale > 1` and there is no parent rounded clip: decimates directly from
                // premul BGRA8 into `ds_buf` (skipping the multi-MB full-res `rgba_f32` buffer),
                // blurs `ds_buf`, and fuses 1D-separable row-buffered bilinear upsampling + inline
                // color ops + split-strip SDF corner AA directly into `out[out_w * out_h * 4]`.
                let fused_spec: Option<(f32, &[iss_core::values::ColorFilterOp])> =
                    if !has_parent_clip && sched.downscale > 1 {
                        match (passes.len(), passes.get(0), passes.get(1)) {
                            (1, Some(FilterPass::Blur { sigma_px }), None) => {
                                let sp = (*sigma_px * scale).max(0.0);
                                (sp >= 0.15).then_some((sp, &[]))
                            }
                            (
                                2,
                                Some(FilterPass::Blur { sigma_px }),
                                Some(FilterPass::ColorSequence(ops)),
                            ) => {
                                let sp = (*sigma_px * scale).max(0.0);
                                (sp >= 0.15).then_some((sp, ops.as_slice()))
                            }
                            _ => None,
                        }
                    } else {
                        None
                    };

                if let Some((sigma_phys, color_ops)) = fused_spec {
                    let bsched = crate::backend::blur_math::BlurSchedule::compute_region(
                        ew as u32,
                        eh as u32,
                        sigma_phys,
                    );
                    let factor = bsched.downscale as usize;
                    let dw = bsched.ds_width as usize;
                    let dh = bsched.ds_height as usize;

                    let FiltersScratch {
                        ref mut tmp_f32,
                        ref mut ds_buf,
                        ref mut row_y,
                        ref mut row_y_q8,
                        ref mut x_map,
                        ref mut x_map_q8,
                        ref mut kernel,
                        ..
                    } = *sc;

                    let tb = crate::perf_trace::start();
                    let dn = dw * dh;
                    ds_buf.clear();
                    ds_buf.resize(dn, [0.0; 4]);
                    let mut all_opaque = true;
                    // Strictly sequential row-major box decimation (hardware prefetcher friendly,
                    // zero cross-row stride jumping, constant inverse factor for full blocks).
                    let mut row_acc: Vec<[u32; 4]> = vec![[0; 4]; dw];
                    let full_dw = ew / factor;
                    for dy in 0..dh {
                        let y0 = dy * factor;
                        let y1 = (y0 + factor).min(eh);
                        let rows_in_band = (y1 - y0) as u32;
                        row_acc.fill([0; 4]);
                        for sy in y0..y1 {
                            let row_off = ((cap_y0 + sy) * stride + cap_x0) * 4;
                            let row_bytes = &data[row_off..row_off + ew * 4];
                            // Fast unrolled chunks for full `factor`-wide blocks
                            let full_bytes = &row_bytes[..full_dw * factor * 4];
                            for (dx, block) in full_bytes.chunks_exact(factor * 4).enumerate() {
                                let acc = &mut row_acc[dx];
                                for px in block.chunks_exact(4) {
                                    acc[0] += u32::from(px[2]);
                                    acc[1] += u32::from(px[1]);
                                    acc[2] += u32::from(px[0]);
                                    acc[3] += u32::from(px[3]);
                                }
                            }
                            if full_dw < dw {
                                let acc = &mut row_acc[full_dw];
                                for px in row_bytes[full_dw * factor * 4..].chunks_exact(4) {
                                    acc[0] += u32::from(px[2]);
                                    acc[1] += u32::from(px[1]);
                                    acc[2] += u32::from(px[0]);
                                    acc[3] += u32::from(px[3]);
                                }
                            }
                        }
                        let dy_row = dy * dw;
                        let full_cnt = rows_in_band * (factor as u32);
                        let full_inv = 1.0 / (255.0 * full_cnt as f32);
                        let full_opaque_sum = full_cnt * 255;
                        for dx in 0..full_dw {
                            let acc = row_acc[dx];
                            if acc[3] != full_opaque_sum {
                                all_opaque = false;
                            }
                            ds_buf[dy_row + dx] = [
                                acc[0] as f32 * full_inv,
                                acc[1] as f32 * full_inv,
                                acc[2] as f32 * full_inv,
                                acc[3] as f32 * full_inv,
                            ];
                        }
                        if full_dw < dw {
                            let tail_w = (ew - full_dw * factor) as u32;
                            let tail_cnt = rows_in_band * tail_w;
                            let tail_inv = 1.0 / (255.0 * tail_cnt as f32);
                            let acc = row_acc[full_dw];
                            if acc[3] != tail_cnt * 255 {
                                all_opaque = false;
                            }
                            ds_buf[dy_row + full_dw] = [
                                acc[0] as f32 * tail_inv,
                                acc[1] as f32 * tail_inv,
                                acc[2] as f32 * tail_inv,
                                acc[3] as f32 * tail_inv,
                            ];
                        }
                    }

                    gaussian_blur_rgba_premul_full(
                        ds_buf,
                        tmp_f32,
                        kernel,
                        dw,
                        dh,
                        bsched.sigma_ds,
                        BlurEdgeMode::Clamp,
                    );
                    crate::perf_trace::rec_bd_blur(tb);

                    let tsdf = crate::perf_trace::start();
                    let compiled_ops = compile_cpu_color_ops(color_ops);
                    let single_mat3 = match compiled_ops.as_slice() {
                        [CompiledColorOp::Mat3(m)] => Some(*m),
                        _ => None,
                    };
                    let no_color_ops = compiled_ops.is_empty();
                    let full_opacity = opacity >= 0.9999;

                    // Precompute horizontal bilinear interpolation map for `0..out_w` (both f32
                    // for corner/complex ops and Q8 fixed-point for zero-float-conv interior strips).
                    let inv_f = 1.0 / (factor as f32);
                    let max_dx = (dw - 1) as isize;
                    let max_dy = (dh - 1) as isize;
                    x_map.clear();
                    x_map.reserve(out_w);
                    x_map_q8.clear();
                    x_map_q8.reserve(out_w);
                    for px in 0..out_w {
                        let ex = (off_x + px).min(ew - 1);
                        let fx = (ex as f32 + 0.5) * inv_f - 0.5;
                        let ix0 = fx.floor() as isize;
                        let tx = fx - ix0 as f32;
                        let sx0 = ix0.clamp(0, max_dx) as u32;
                        let sx1 = (ix0 + 1).clamp(0, max_dx) as u32;
                        let tx_q = (tx * 256.0 + 0.5) as i32;
                        x_map.push((sx0, sx1, tx));
                        x_map_q8.push((sx0, sx1, tx_q.clamp(0, 256)));
                    }
                    row_y.clear();
                    row_y.resize(dw, [0.0; 4]);
                    let mat3_q8_safe = single_mat3
                        .is_none_or(|m| m.iter().all(|v| v.is_finite() && v.abs() <= 32.0));
                    let use_fast_q8 =
                        all_opaque && (no_color_ops || (single_mat3.is_some() && mat3_q8_safe));
                    let fast_out_a = (opacity * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
                    if use_fast_q8 {
                        row_y_q8.clear();
                        row_y_q8.resize(dw, [0; 3]);
                    }

                    let mut out = vec![0u8; out_w * out_h * 4];
                    let max_top = eff_r_arr[0].max(eff_r_arr[1]) + 2.0;
                    let max_bot = eff_r_arr[2].max(eff_r_arr[3]) + 2.0;
                    let max_left = eff_r_arr[0].max(eff_r_arr[3]) + 2.0;
                    let max_right = eff_r_arr[1].max(eff_r_arr[2]) + 2.0;
                    let left_px_end = if has_radius {
                        (max_left.ceil() as usize).min(out_w)
                    } else {
                        0
                    };
                    let right_px_start = if has_radius {
                        ((snap_w - max_right).floor().max(0.0) as usize)
                            .max(left_px_end)
                            .min(out_w)
                    } else {
                        out_w
                    };

                    #[inline(always)]
                    fn eval_and_pack(
                        p: [f32; 4],
                        all_opaque: bool,
                        no_color_ops: bool,
                        single_mat3: Option<[f32; 9]>,
                        compiled_ops: &[CompiledColorOp],
                        cov: f32,
                        opacity: f32,
                        dst: &mut [u8],
                    ) {
                        let (mut r, mut g, mut b, mut a) = if all_opaque {
                            (p[0], p[1], p[2], 1.0f32)
                        } else {
                            let [ur, ug, ub, ua] = unpremul_rgba(p);
                            if ua <= 1e-6 {
                                return;
                            }
                            (ur, ug, ub, ua)
                        };
                        if !no_color_ops {
                            if let Some(m) = single_mat3 {
                                (r, g, b) = mat3_mul(m, r, g, b);
                            } else {
                                let c = apply_compiled_ops_straight(compiled_ops, r, g, b, a);
                                r = c[0];
                                g = c[1];
                                b = c[2];
                                a = c[3];
                            }
                        }
                        let out_a = (a * cov * opacity * 255.0 + 0.5) as u32;
                        if out_a == 0 {
                            return;
                        }
                        dst[0] = (r.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                        dst[1] = (g.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                        dst[2] = (b.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                        dst[3] = out_a.min(255) as u8;
                    }

                    for py in 0..out_h {
                        let ey = (off_y + py).min(eh - 1);
                        let fy = (ey as f32 + 0.5) * inv_f - 0.5;
                        let iy0 = fy.floor() as isize;
                        let ty = fy - iy0 as f32;
                        let ity = 1.0 - ty;
                        let sy0 = iy0.clamp(0, max_dy) as usize;
                        let sy1 = (iy0 + 1).clamp(0, max_dy) as usize;
                        let r0 = &ds_buf[sy0 * dw..(sy0 + 1) * dw];
                        let r1 = &ds_buf[sy1 * dw..(sy1 + 1) * dw];
                        for dx in 0..dw {
                            let c0 = r0[dx];
                            let c1 = r1[dx];
                            let ry_r = c0[0] * ity + c1[0] * ty;
                            let ry_g = c0[1] * ity + c1[1] * ty;
                            let ry_b = c0[2] * ity + c1[2] * ty;
                            let ry_a = c0[3] * ity + c1[3] * ty;
                            row_y[dx] = [ry_r, ry_g, ry_b, ry_a];
                            if use_fast_q8 {
                                // Linearity of Mat3: M * lerp(c0, c1, t) == lerp(M*c0, M*c1, t).
                                // Hoisting the 3x3 matrix onto the narrow `dw` row eliminates 100%
                                // of per-pixel float math in the wide `out_w` upsample loop!
                                let (mr, mg, mb) = if let Some(m) = single_mat3 {
                                    (
                                        m[0] * ry_r + m[1] * ry_g + m[2] * ry_b,
                                        m[3] * ry_r + m[4] * ry_g + m[5] * ry_b,
                                        m[6] * ry_r + m[7] * ry_g + m[8] * ry_b,
                                    )
                                } else {
                                    (ry_r, ry_g, ry_b)
                                };
                                let clamp_q8 = |v: f32| -> i32 {
                                    if v.is_finite() {
                                        (v * 65280.0)
                                            .round()
                                            .clamp(-8_388_608.0, 8_388_607.0)
                                            as i32
                                    } else {
                                        0
                                    }
                                };
                                row_y_q8[dx] = [clamp_q8(mr), clamp_q8(mg), clamp_q8(mb)];
                            }
                        }

                        let ly = py as f32 + 0.5;
                        let in_corner_y = has_radius && (ly < max_top || ly > (snap_h - max_bot));
                        let dst_row_bytes = &mut out[py * out_w * 4..(py + 1) * out_w * 4];
                        let (mid_start, mid_end) = if in_corner_y {
                            (left_px_end, right_px_start)
                        } else {
                            (0, out_w)
                        };

                        // Left corner strip (if any)
                        for px in 0..mid_start {
                            let lx = px as f32 + 0.5;
                            let d = crate::effects::rounded_rect_sdf(
                                lx, ly, snap_w, snap_h, eff_radius,
                            );
                            let cov = (0.5 - d).clamp(0.0, 1.0);
                            if cov <= 1e-5 {
                                continue;
                            }
                            let (sx0, sx1, tx) = x_map[px];
                            let itx = 1.0 - tx;
                            let c0 = row_y[sx0 as usize];
                            let c1 = row_y[sx1 as usize];
                            let p = [
                                c0[0] * itx + c1[0] * tx,
                                c0[1] * itx + c1[1] * tx,
                                c0[2] * itx + c1[2] * tx,
                                c0[3] * itx + c1[3] * tx,
                            ];
                            eval_and_pack(
                                p,
                                all_opaque,
                                no_color_ops,
                                single_mat3,
                                &compiled_ops,
                                cov,
                                opacity,
                                &mut dst_row_bytes[px * 4..px * 4 + 4],
                            );
                        }

                        // Branchless interior strip (zero SDF, pure integer Q8 upsample with hoisted Mat3)
                        if use_fast_q8 {
                            let ry_q = row_y_q8.as_slice();
                            let xm_q = &x_map_q8[mid_start..mid_end];
                            let dst_mid = &mut dst_row_bytes[mid_start * 4..mid_end * 4];
                            for (dst, &(sx0, sx1, tx_q)) in dst_mid.chunks_exact_mut(4).zip(xm_q.iter()) {
                                let itx_q = i64::from(256 - tx_q);
                                let tx_q64 = i64::from(tx_q);
                                let c0 = ry_q[sx0 as usize];
                                let c1 = ry_q[sx1 as usize];
                                let r = (i64::from(c0[0]) * itx_q
                                    + i64::from(c1[0]) * tx_q64
                                    + 32768)
                                    >> 16;
                                let g = (i64::from(c0[1]) * itx_q
                                    + i64::from(c1[1]) * tx_q64
                                    + 32768)
                                    >> 16;
                                let b = (i64::from(c0[2]) * itx_q
                                    + i64::from(c1[2]) * tx_q64
                                    + 32768)
                                    >> 16;
                                dst[0] = r.clamp(0, 255) as u8;
                                dst[1] = g.clamp(0, 255) as u8;
                                dst[2] = b.clamp(0, 255) as u8;
                                dst[3] = fast_out_a;
                            }
                        } else if all_opaque && full_opacity {
                            for px in mid_start..mid_end {
                                let (sx0, sx1, tx) = x_map[px];
                                let itx = 1.0 - tx;
                                let c0 = row_y[sx0 as usize];
                                let c1 = row_y[sx1 as usize];
                                let p = [
                                    c0[0] * itx + c1[0] * tx,
                                    c0[1] * itx + c1[1] * tx,
                                    c0[2] * itx + c1[2] * tx,
                                    1.0,
                                ];
                                eval_and_pack(
                                    p,
                                    true,
                                    false,
                                    None,
                                    &compiled_ops,
                                    1.0,
                                    1.0,
                                    &mut dst_row_bytes[px * 4..px * 4 + 4],
                                );
                            }
                        } else {
                            for px in mid_start..mid_end {
                                let (sx0, sx1, tx) = x_map[px];
                                let itx = 1.0 - tx;
                                let c0 = row_y[sx0 as usize];
                                let c1 = row_y[sx1 as usize];
                                let p = [
                                    c0[0] * itx + c1[0] * tx,
                                    c0[1] * itx + c1[1] * tx,
                                    c0[2] * itx + c1[2] * tx,
                                    c0[3] * itx + c1[3] * tx,
                                ];
                                eval_and_pack(
                                    p,
                                    all_opaque,
                                    no_color_ops,
                                    single_mat3,
                                    &compiled_ops,
                                    1.0,
                                    opacity,
                                    &mut dst_row_bytes[px * 4..px * 4 + 4],
                                );
                            }
                        }

                        // Right corner strip (if any)
                        for px in mid_end..out_w {
                            let lx = px as f32 + 0.5;
                            let d = crate::effects::rounded_rect_sdf(
                                lx, ly, snap_w, snap_h, eff_radius,
                            );
                            let cov = (0.5 - d).clamp(0.0, 1.0);
                            if cov <= 1e-5 {
                                continue;
                            }
                            let (sx0, sx1, tx) = x_map[px];
                            let itx = 1.0 - tx;
                            let c0 = row_y[sx0 as usize];
                            let c1 = row_y[sx1 as usize];
                            let p = [
                                c0[0] * itx + c1[0] * tx,
                                c0[1] * itx + c1[1] * tx,
                                c0[2] * itx + c1[2] * tx,
                                c0[3] * itx + c1[3] * tx,
                            ];
                            eval_and_pack(
                                p,
                                all_opaque,
                                no_color_ops,
                                single_mat3,
                                &compiled_ops,
                                cov,
                                opacity,
                                &mut dst_row_bytes[px * 4..px * 4 + 4],
                            );
                        }
                    }

                    crate::perf_trace::rec_bd_sdf_out(tsdf);
                    let handle = widget_image::Handle::from_rgba(out_w as u32, out_h as u32, out);
                    let fully_opaque_result = all_opaque && eff_backdrop_opacity >= 0.999;
                    if let Some(key) = cache_key {
                        sc.store_cached_image(key, handle.clone(), fully_opaque_result);
                    }
                    crate::perf_trace::rec_bd_filter(perf_t0, false);
                    return (handle, fully_opaque_result);
                }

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
                let mut all_opaque = !has_parent_clip;
                for py in 0..eh {
                    let sy = cap_y0 + py;
                    let src_row = sy * stride;
                    let dst_row = py * ew;
                    for px in 0..ew {
                        let sx = cap_x0 + px;
                        let base = (src_row + sx) * 4;
                        let a = data[base + 3];
                        if a != 255 {
                            all_opaque = false;
                            if a == 0 {
                                continue;
                            }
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
                        let dst_row = py * ew;
                        if ly <= -0.5 || ly >= ph + 0.5 {
                            for p in &mut rgba_f32[dst_row..dst_row + ew] {
                                *p = [0.0; 4];
                            }
                            continue;
                        }
                        let y_safe = ly >= max_p_top && ly <= (ph - max_p_bot);
                        for px in 0..ew {
                            let lx = (cap_x0 as f32 + px as f32 + 0.5) - px0;
                            if lx <= -0.5 || lx >= pw + 0.5 {
                                rgba_f32[dst_row + px] = [0.0; 4];
                                continue;
                            }
                            if y_safe && lx >= max_p_left && lx <= (pw - max_p_right) {
                                continue;
                            }
                            let d = crate::effects::rounded_rect_sdf(lx, ly, pw, ph, pr_phys);
                            let cov = (0.5 - d).clamp(0.0, 1.0);
                            if cov < 0.999 {
                                let p = &mut rgba_f32[dst_row + px];
                                p[0] *= cov;
                                p[1] *= cov;
                                p[2] *= cov;
                                p[3] *= cov;
                            }
                        }
                    }
                }

                // Execute every FilterPass in exact authored order in premultiplied sRGB.
                for pass in passes.iter() {
                    match pass {
                        FilterPass::ColorSequence(ops) => {
                            let tc = crate::perf_trace::start();
                            apply_color_sequence_premul(rgba_f32, ops.as_slice());
                            crate::perf_trace::rec_bd_color(tc);
                        }
                        FilterPass::Blur { sigma_px } => {
                            let sigma_phys = (*sigma_px * scale).max(0.0);
                            if sigma_phys >= 0.15 {
                                let tb = crate::perf_trace::start();
                                gaussian_blur_rgba_premul(
                                    rgba_f32,
                                    tmp_f32,
                                    ds_buf,
                                    kernel,
                                    ew,
                                    eh,
                                    sigma_phys,
                                    BlurEdgeMode::Clamp,
                                );
                                crate::perf_trace::rec_bd_blur(tb);
                            }
                        }
                        FilterPass::DropShadow(_) => {}
                    }
                }

                let tsdf = crate::perf_trace::start();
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
                        let out_a = (a0 * cov * opacity * 255.0).round().clamp(0.0, 255.0) as u8;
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
                crate::perf_trace::rec_bd_sdf_out(tsdf);
                let handle = widget_image::Handle::from_rgba(out_w as u32, out_h as u32, out);
                let fully_opaque_result = all_opaque && eff_backdrop_opacity >= 0.999;
                if let Some(key) = cache_key {
                    sc.store_cached_image(key, handle.clone(), fully_opaque_result);
                }
                crate::perf_trace::rec_bd_filter(perf_t0, false);
                (handle, fully_opaque_result)
            });

            let inv_scale = 1.0 / scale;
            Some((
                (bx0 as f32) * inv_scale,
                (by0 as f32) * inv_scale,
                (out_w as f32) * inv_scale,
                (out_h as f32) * inv_scale,
                scale,
                handle,
                all_opaque_out,
            ))
        };

        let result = if active_in_tree {
            crate::effects::with_active_backdrop(process_backdrop).flatten()
        } else {
            crate::effects::with_overlay_skia_backdrop(
                renderer,
                expand_overlay_backdrop_bounds(bounds, max_blur_px),
                crate::effects::current_overlay_draw_bounds(),
                process_backdrop,
            )
            .flatten()
        };

        if let Some((x, y, draw_w, draw_h, snap_scale, handle, all_opaque)) = result {
            // Skip `clear_active_backdrop_rounded` when the blurred backdrop is 100% opaque
            // (`a == 255` everywhere inside the box): `SrcOver` completely replaces every interior
            // pixel and blends corners smoothly without mutating `top.cached_bgra` / `flush_key`!
            if active_in_tree
                && flush_before_read
                && max_blur_px >= 0.15
                && opacity >= 0.999
                && !all_opaque
            {
                let tclr = crate::perf_trace::start();
                crate::effects::clear_active_backdrop_rounded(
                    bounds,
                    eff_radius,
                    eff_backdrop_opacity,
                );
                crate::perf_trace::rec_bd_clear(tclr);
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
