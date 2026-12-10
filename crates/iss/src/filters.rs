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

#[cfg(feature = "tiny-skia")]
use std::cell::RefCell;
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
struct FiltersScratch {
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

#[cfg(feature = "tiny-skia")]
thread_local! {
    static FILTERS_SCRATCH: RefCell<FiltersScratch> = RefCell::new(FiltersScratch::default());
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
    let factor = if sigma >= 20.0 && w >= 32 && h >= 32 {
        8usize
    } else if sigma >= 10.0 && w >= 16 && h >= 16 {
        4usize
    } else if sigma >= 4.0 && w >= 8 && h >= 8 {
        2usize
    } else {
        1usize
    };

    if factor > 1 {
        let dw = w.div_ceil(factor);
        let dh = h.div_ceil(factor);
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

        let sigma_ds = sigma / (factor as f32);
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

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
#[derive(Clone, Copy)]
pub(crate) struct ColorFilterParams {
    pub(crate) brightness: Option<f32>,
    pub(crate) contrast: Option<f32>,
    pub(crate) grayscale: Option<f32>,
    pub(crate) hue_rotate_deg: Option<f32>,
    pub(crate) invert: Option<f32>,
    pub(crate) opacity: Option<f32>,
    pub(crate) saturate: Option<f32>,
    pub(crate) sepia: Option<f32>,
}

#[cfg(feature = "tiny-skia")]
impl ColorFilterParams {
    fn hash_into(&self, mut h: u64) -> u64 {
        for opt in [
            self.brightness,
            self.contrast,
            self.grayscale,
            self.hue_rotate_deg,
            self.invert,
            self.opacity,
            self.saturate,
            self.sepia,
        ] {
            let bits = opt.map_or(u32::MAX, f32::to_bits);
            h = fx_mix(h, u64::from(bits));
        }
        h
    }
}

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

/// Packs the 7 W3C Filter Effects Level 1 color transfer stages (`brightness`, `contrast`,
/// `grayscale`, `hue-rotate`, `invert`, `saturate`, `sepia`) for exact per-stage `[0, 1]`
/// clamping in `COLOR_FILTER_WGSL` (matching `tiny-skia` and Chrome within <= 1/255).
#[cfg(feature = "wgpu")]
fn pack_staged_color_filter(params: ColorFilterParams) -> ([f32; 12], f32) {
    let br = params.brightness.unwrap_or(1.0);
    let co = params.contrast.unwrap_or(1.0);
    let g = params.grayscale.unwrap_or(0.0);
    let inv = params.invert.unwrap_or(0.0);
    let sat = params.saturate.unwrap_or(1.0);
    let sep = params.sepia.unwrap_or(0.0);
    let (has_hue, hc, hs) = match params.hue_rotate_deg.filter(|&d| {
        let rem = d.rem_euclid(360.0);
        rem > 1e-4 && (360.0 - rem) > 1e-4
    }) {
        Some(deg) => {
            let rad = deg.to_radians();
            (1.0, rad.cos(), rad.sin())
        }
        None => (0.0, 1.0, 0.0),
    };
    let packed = [
        br, co, g, inv, // row0
        sat, sep, hc, hs, // row1
        has_hue, 0.0, 0.0, 0.0, // row2
    ];
    let color_opacity = params.opacity.unwrap_or(1.0).clamp(0.0, 1.0);
    (packed, color_opacity)
}

/// Precompiled W3C Filter Effects Level 1 color pipeline: precomputes all trig, 3x3 matrices,
/// contrast intercepts, and invert slopes ONCE outside the pixel loop so each pixel runs
/// register-resident in a single unpremultiply pass with exact W3C per-primitive `[0, 1]` clamping.
#[cfg(feature = "tiny-skia")]
#[derive(Clone, Copy)]
struct ColorFilterPipeline {
    has_any: bool,
    brightness: Option<f32>,
    contrast: Option<(f32, f32)>,
    gray_m: Option<[f32; 9]>,
    hue_m: Option<[f32; 9]>,
    invert: Option<(f32, f32)>,
    opacity: Option<f32>,
    sat_m: Option<[f32; 9]>,
    sep_m: Option<[f32; 9]>,
}

#[cfg(feature = "tiny-skia")]
impl ColorFilterPipeline {
    #[inline]
    fn compile(params: ColorFilterParams) -> Self {
        let brightness = params.brightness.filter(|&v| (v - 1.0).abs() > 1e-4);
        let contrast = params
            .contrast
            .filter(|&v| (v - 1.0).abs() > 1e-4)
            .map(|co| (co, 0.5 * (1.0 - co)));
        let gray_m = params.grayscale.filter(|&v| v > 1e-4).map(grayscale_matrix);
        let hue_m = params
            .hue_rotate_deg
            .filter(|&d| {
                let m = d.rem_euclid(360.0);
                m > 1e-4 && (360.0 - m) > 1e-4
            })
            .map(hue_rotate_matrix);
        let invert = params
            .invert
            .filter(|&v| v > 1e-4)
            .map(|t| (t, 1.0 - 2.0 * t));
        let opacity = params.opacity.filter(|&v| v < 0.9999);
        let sat_m = params
            .saturate
            .filter(|&v| (v - 1.0).abs() > 1e-4)
            .map(saturate_matrix);
        let sep_m = params.sepia.filter(|&v| v > 1e-4).map(sepia_matrix);
        let has_any = brightness.is_some()
            || contrast.is_some()
            || gray_m.is_some()
            || hue_m.is_some()
            || invert.is_some()
            || opacity.is_some()
            || sat_m.is_some()
            || sep_m.is_some();
        Self {
            has_any,
            brightness,
            contrast,
            gray_m,
            hue_m,
            invert,
            opacity,
            sat_m,
            sep_m,
        }
    }

    #[inline(always)]
    fn apply_straight(&self, mut r: f32, mut g: f32, mut b: f32, mut a: f32) -> [f32; 4] {
        if !self.has_any {
            return [r, g, b, a];
        }
        if let Some(br) = self.brightness {
            r = (r * br).clamp(0.0, 1.0);
            g = (g * br).clamp(0.0, 1.0);
            b = (b * br).clamp(0.0, 1.0);
        }
        if let Some((co, inc)) = self.contrast {
            r = (r * co + inc).clamp(0.0, 1.0);
            g = (g * co + inc).clamp(0.0, 1.0);
            b = (b * co + inc).clamp(0.0, 1.0);
        }
        if let Some(m) = self.gray_m {
            (r, g, b) = mat3_mul(m, r, g, b);
        }
        if let Some(m) = self.hue_m {
            (r, g, b) = mat3_mul(m, r, g, b);
        }
        if let Some((t, k)) = self.invert {
            r = (t + r * k).clamp(0.0, 1.0);
            g = (t + g * k).clamp(0.0, 1.0);
            b = (t + b * k).clamp(0.0, 1.0);
        }
        if let Some(o) = self.opacity {
            a = (a * o).clamp(0.0, 1.0);
        }
        if let Some(m) = self.sat_m {
            (r, g, b) = mat3_mul(m, r, g, b);
        }
        if let Some(m) = self.sep_m {
            (r, g, b) = mat3_mul(m, r, g, b);
        }
        [r, g, b, a]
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

/// Unpremultiplies a premultiplied BGRA8 pixel directly into straight `[r, g, b, a]` in `[0, 1]`.
#[cfg(feature = "tiny-skia")]
#[inline(always)]
fn unpremul_bgra8(b: u8, g: u8, r: u8, a: u8) -> [f32; 4] {
    if a == 255 {
        [
            f32::from(r) * (1.0 / 255.0),
            f32::from(g) * (1.0 / 255.0),
            f32::from(b) * (1.0 / 255.0),
            1.0,
        ]
    } else {
        let af = f32::from(a) * (1.0 / 255.0);
        let inv_a = 1.0 / f32::from(a);
        [
            (f32::from(r) * inv_a).clamp(0.0, 1.0),
            (f32::from(g) * inv_a).clamp(0.0, 1.0),
            (f32::from(b) * inv_a).clamp(0.0, 1.0),
            af,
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

/// Renders a widget subtree into an offscreen surface, runs the full W3C Filter Effects Level 1
/// chain (`blur`, `brightness`, `contrast`, `grayscale`, `hue-rotate`, `invert`, `saturate`,
/// `sepia`, shape-following `drop-shadow`), optionally applies `mask-*` and `opacity`, and paints
/// the result in ONE draw call.
#[allow(dead_code, clippy::too_many_arguments)]
pub(crate) fn draw_subtree_with_filters<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    border_widths: [f32; 4],
    border_radius: ResolvedCorners,
    user_pad: Padding,
    current_color: Color,
    opacity: f32,
    effects: Option<&ColdEffects>,
    filters: &ColdFilters,
    viewport: &Rectangle,
    draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    draw_subtree_with_filters_with_pad(
        renderer,
        bounds,
        border_widths,
        border_radius,
        user_pad,
        current_color,
        opacity,
        effects,
        filters,
        viewport,
        0.0,
        draw_fn,
    )
}

/// Like [`draw_subtree_with_filters`], with an explicit `extra_outer_pad` (computed via
/// [`decorations_outer_bleed_pad`] or [`style_outer_bleed_pad`]) so outer `shadow-*` presets,
/// `ring-*`, and `outline-*` + `outline-offset-*` are never clipped by the offscreen capture rect.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_subtree_with_filters_with_pad<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    border_widths: [f32; 4],
    border_radius: ResolvedCorners,
    user_pad: Padding,
    current_color: Color,
    opacity: f32,
    effects: Option<&ColdEffects>,
    filters: &ColdFilters,
    viewport: &Rectangle,
    extra_outer_pad: f32,
    draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    #[cfg(feature = "wgpu")]
    if crate::gpu::is_wgpu_renderer(renderer) {
        let blur_sigma = filters.blur().unwrap_or(0.0).max(0.0);
        let ds_opt = resolve_drop_shadow(filters, current_color);
        let blur_pad = (blur_sigma * 3.0).ceil();
        let ds_pad = ds_opt
            .map(|d| (d.blur * 3.0).ceil() + d.dx.abs().max(d.dy.abs()).ceil() + 4.0)
            .unwrap_or(0.0);
        let pad = blur_pad
            .max(ds_pad)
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

        let color_params = ColorFilterParams {
            brightness: filters.brightness(),
            contrast: filters.contrast(),
            grayscale: filters.grayscale(),
            hue_rotate_deg: filters.hue_rotate(),
            invert: filters.invert(),
            opacity: None,
            saturate: filters.saturate(),
            sepia: filters.sepia(),
        };
        let (staged_params, color_opacity) = pack_staged_color_filter(color_params);
        let has_mask = effects.is_some_and(ColdEffects::has_active_mask);
        let mask_r8 = if has_mask {
            Some(crate::effects::cached_gpu_mask_r8(
                effects.expect("checked"),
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

        let gpu_ds = ds_opt.map(|ds| crate::gpu::GpuDropShadow {
            dx_phys: ds.dx * cap.scale,
            dy_phys: ds.dy * cap.scale,
            blur_sigma_phys: ds.blur * cap.scale,
            color_srgb: [ds.color.r, ds.color.g, ds.color.b, ds.color.a],
        });

        crate::gpu::draw_gpu_filter_chain_staged(
            renderer,
            capture_vp,
            cap.pixels,
            cap.phys_w,
            cap.phys_h,
            cap.is_srgb,
            None,
            [0.0, 0.0, 1.0, 1.0],
            blur_sigma * cap.scale,
            0,
            staged_params,
            gpu_ds,
            color_opacity,
            opacity,
            ResolvedCorners::ZERO,
            mask_r8,
        );
        return true;
    }

    #[cfg(feature = "tiny-skia")]
    {
        if crate::effects::downcast_skia_mut(renderer).is_none() {
            return false;
        }

        let blur_sigma = filters.blur().unwrap_or(0.0).max(0.0);
        let ds_opt = resolve_drop_shadow(filters, current_color);
        let blur_pad = (blur_sigma * 3.0).ceil();
        let ds_pad = ds_opt
            .map(|d| (d.blur * 3.0).ceil() + d.dx.abs().max(d.dy.abs()).ceil() + 4.0)
            .unwrap_or(0.0);
        let pad = blur_pad
            .max(ds_pad)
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
        let blur_sigma_phys = blur_sigma * scale;
        let ds_phys = ds_opt.map(|d| ResolvedDropShadow {
            dx: d.dx * scale,
            dy: d.dy * scale,
            blur: d.blur * scale,
            color: d.color,
        });

        let color_params = ColorFilterParams {
            brightness: filters.brightness(),
            contrast: filters.contrast(),
            grayscale: filters.grayscale(),
            hue_rotate_deg: filters.hue_rotate(),
            invert: filters.invert(),
            opacity: None,
            saturate: filters.saturate(),
            sepia: filters.sepia(),
        };
        let has_mask = effects.is_some_and(ColdEffects::has_active_mask);

        // Fast pre-rasterization layer-hash cache for blurred elements (e.g. `blur-3xl` orbs):
        // skips `offscreen.draw()`, pixmap zeroing, clip-mask clear, and blur completely in O(1)!
        let pre_cache_key = if blur_sigma_phys >= 0.15 && !has_mask && ds_phys.is_none() {
            crate::effects::hash_skia_layers(buf.layers()).map(|lh| {
                let mut h = 0xd6e8_feb8_6659_fd93u64;
                h = fx_mix(h, lh);
                h = fx_mix(h, u64::from(cap_w));
                h = fx_mix(h, u64::from(cap_h));
                h = fx_mix(h, u64::from(scale.to_bits()));
                h = fx_mix(h, u64::from(blur_sigma_phys.to_bits()));
                h = fx_mix(h, u64::from(opacity.to_bits()));
                color_params.hash_into(h)
            })
        } else {
            None
        };
        if let Some(key) = pre_cache_key {
            if let Some(hit) = FILTERS_SCRATCH.with(|sc| sc.borrow_mut().lookup_cached_image(key)) {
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
            FILTERS_SCRATCH.with(|sc_cell| {
                let mut sc = sc_cell.borrow_mut();

                // Fallback pixel-content LRU cache when layer contains text/gradients/custom primitives.
                let cache_key = if pre_cache_key.is_some() {
                    pre_cache_key
                } else if blur_sigma_phys >= 0.15 && !has_mask && ds_phys.is_none() {
                    let mut h = 0x9e37_79b9_7f4a_7c15u64;
                    h = fx_mix(h, u64::from(cap_w));
                    h = fx_mix(h, u64::from(cap_h));
                    h = fx_mix(h, u64::from(scale.to_bits()));
                    h = fx_mix(h, u64::from(blur_sigma_phys.to_bits()));
                    h = fx_mix(h, u64::from(opacity.to_bits()));
                    h = color_params.hash_into(h);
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

                let color_pipe = ColorFilterPipeline::compile(color_params);

                let mask_slice = if has_mask {
                    crate::effects::eval_mask_field(
                        effects.expect("checked"),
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
                    Some(&mask_field[..n])
                } else {
                    None
                };

                let mut out = vec![0u8; n * 4];

                if blur_sigma_phys < 0.15 && ds_phys.is_none() {
                    // Fused single-pass fast path: BGRA8 -> unpremul -> precompiled color matrix -> mask/opacity -> RGBA8
                    // (zero intermediate `[f32; 4]` buffer touch!).
                    for i in 0..n {
                        let base = i * 4;
                        let a_u8 = src[base + 3];
                        if a_u8 == 0 {
                            continue;
                        }
                        let [r0, g0, b0, a0] =
                            unpremul_bgra8(src[base], src[base + 1], src[base + 2], a_u8);
                        let px = color_pipe.apply_straight(r0, g0, b0, a0);
                        let m = mask_slice.map_or(1.0, |f| f[i]) * opacity;
                        let out_a = ((px[3] * m).clamp(0.0, 1.0) * 255.0).round() as u8;
                        if out_a == 0 {
                            continue;
                        }
                        out[base] = (px[0] * 255.0).round().clamp(0.0, 255.0) as u8;
                        out[base + 1] = (px[1] * 255.0).round().clamp(0.0, 255.0) as u8;
                        out[base + 2] = (px[2] * 255.0).round().clamp(0.0, 255.0) as u8;
                        out[base + 3] = out_a;
                    }
                } else {
                    rgba_f32.clear();
                    rgba_f32.resize(n, [0.0; 4]);

                    // Convert premultiplied BGRA -> premultiplied f32 RGBA.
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

                    // Step 1: Element Gaussian blur (premultiplied RGBA, Zero boundary).
                    if blur_sigma_phys >= 0.15 {
                        gaussian_blur_rgba_premul(
                            rgba_f32,
                            tmp_f32,
                            ds_buf,
                            kernel,
                            w,
                            h,
                            blur_sigma_phys,
                            false,
                        );
                    }

                    // Step 2: Fused un-premultiply + W3C Filter Effects 1 color pipeline in a single pass.
                    for px in rgba_f32.iter_mut() {
                        let [r0, g0, b0, a0] = unpremul_rgba(*px);
                        *px = if a0 <= 1e-6 {
                            [0.0; 4]
                        } else {
                            color_pipe.apply_straight(r0, g0, b0, a0)
                        };
                    }

                    // Step 3: Shape-following alpha-silhouette `drop-shadow(...)`.
                    if let Some(ds) = ds_phys {
                        apply_drop_shadow_to_rgba(rgba_f32, alpha_buf, alpha_tmp, kernel, w, h, ds);
                    }

                    // Step 4: Optional CSS `mask-*`, subtree `opacity`, and RGBA8 pack.
                    for i in 0..n {
                        let px = rgba_f32[i];
                        let m = mask_slice.map_or(1.0, |f| f[i]) * opacity;
                        let a = (px[3] * m).clamp(0.0, 1.0);
                        let out_a = (a * 255.0).round() as u8;
                        if out_a == 0 {
                            continue;
                        }
                        let base = i * 4;
                        out[base] = (px[0] * 255.0).round().clamp(0.0, 255.0) as u8;
                        out[base + 1] = (px[1] * 255.0).round().clamp(0.0, 255.0) as u8;
                        out[base + 2] = (px[2] * 255.0).round().clamp(0.0, 255.0) as u8;
                        out[base + 3] = out_a;
                    }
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
            current_color,
            opacity,
            effects,
            filters,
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

/// Captures the rendered backdrop behind `bounds`, runs the exact W3C Filter Effects Level 1
/// backdrop filter chain (with edge-clamp padding so `backdrop-blur` never bleeds dark borders),
/// applies `backdrop-opacity`, clips cleanly to `eff_radius` with analytical SDF anti-aliasing,
/// and paints the filtered backdrop onto `renderer` underneath the element's own surface.
pub(crate) fn draw_backdrop_filter<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    eff_radius: ResolvedCorners,
    filters: &ColdFilters,
    flush_before_read: bool,
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    #[cfg(feature = "wgpu")]
    if crate::gpu::is_wgpu_renderer(renderer) {
        let snap_opt = if crate::gpu::has_active_gpu_backdrop() {
            if flush_before_read {
                let is_full_replace = filters.backdrop_blur().unwrap_or(0.0) >= 0.15
                    && filters.backdrop_opacity().unwrap_or(1.0) >= 0.999;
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

        let blur_sigma = filters.backdrop_blur().unwrap_or(0.0).max(0.0);
        let sigma_phys = blur_sigma * snap.scale;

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

        // Match Blink/Skia `backdrop-filter: blur(...)` (`SkTileMode::kMirror` clipped to
        // the element's border box, identical to the CPU tiny-skia path below) so adjacent
        // sibling panels and outer background never bleed across the glass edge.
        let ex0 = bx0;
        let ey0 = by0;
        let ew = out_w;
        let eh = out_h;
        let crop_rect = [0.0, 0.0, 1.0, 1.0];
        let color_params = ColorFilterParams {
            brightness: filters.backdrop_brightness(),
            contrast: filters.backdrop_contrast(),
            grayscale: filters.backdrop_grayscale(),
            hue_rotate_deg: filters.backdrop_hue_rotate(),
            invert: filters.backdrop_invert(),
            opacity: filters.backdrop_opacity(),
            saturate: filters.backdrop_saturate(),
            sepia: filters.backdrop_sepia(),
        };
        let (staged_params, backdrop_opacity) = pack_staged_color_filter(color_params);
        let inv_scale = 1.0 / snap.scale;
        let dst_bounds = Rectangle {
            x: snap.origin_x + (bx0 as f32) * inv_scale,
            y: snap.origin_y + (by0 as f32) * inv_scale,
            width: (out_w as f32) * inv_scale,
            height: (out_h as f32) * inv_scale,
        };
        match snap.pixels {
            crate::gpu::GpuPixelSource::GpuTexture(tex) => {
                // Zero-copy GPU sub-rect blur/filter directly from the GPU backdrop texture!
                crate::gpu::draw_gpu_filter_chain_staged(
                    renderer,
                    dst_bounds,
                    tex,
                    snap.phys_w,
                    snap.phys_h,
                    snap.is_srgb,
                    Some([ex0, ey0, ew, eh]),
                    crop_rect,
                    sigma_phys,
                    2, // Mirror-edge reflection (`SkTileMode::kMirror`)
                    staged_params,
                    None,
                    backdrop_opacity,
                    1.0,
                    eff_radius,
                    None,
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
                crate::gpu::draw_gpu_filter_chain_staged(
                    renderer,
                    dst_bounds,
                    Arc::from(crop_rgba),
                    ew,
                    eh,
                    snap.is_srgb,
                    None,
                    crop_rect,
                    sigma_phys,
                    2, // Mirror-edge reflection (`SkTileMode::kMirror`)
                    staged_params,
                    None,
                    backdrop_opacity,
                    1.0,
                    eff_radius,
                    None,
                );
            }
        }
        return true;
    }

    #[cfg(feature = "tiny-skia")]
    {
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

        let blur_sigma = filters.backdrop_blur().unwrap_or(0.0).max(0.0);

        let process_backdrop = |data: &[u8], pm_w_u32: u32, pm_h_u32: u32, ox: i32, oy: i32, root_w: u32, root_h: u32, scale: f32| {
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
            // Snap element border box to physical pixels (`ToPixelSnappedRect`) so subpixel
            // `flex-1` boxes never bleed 50%-coverage backdrop strips into adjacent sibling gaps.
            let box_rect = crate::effects::PixelRect::from_f32_rounded_clamped(
                bounds.x * scale,
                bounds.y * scale,
                bounds.width * scale,
                bounds.height * scale,
                pm_w_u32,
                pm_h_u32,
            )?
            .intersect(root_rect)?;
            let bx0 = box_rect.x0() as isize;
            let by0 = box_rect.y0() as isize;
            let out_w = box_rect.width() as usize;
            let out_h = box_rect.height() as usize;
            let blur_sigma = blur_sigma * scale;
            let eff_radius = eff_radius.scale(scale);

            let color_params = ColorFilterParams {
                brightness: filters.backdrop_brightness(),
                contrast: filters.backdrop_contrast(),
                grayscale: filters.backdrop_grayscale(),
                hue_rotate_deg: filters.backdrop_hue_rotate(),
                invert: filters.backdrop_invert(),
                opacity: filters.backdrop_opacity(),
                saturate: filters.backdrop_saturate(),
                sepia: filters.backdrop_sepia(),
            };
            let color_pipe = ColorFilterPipeline::compile(color_params);
            let has_radius = !eff_radius.is_zero();
            let snap_w = out_w as f32;
            let snap_h = out_h as f32;
            let stride = pm_w_u32 as usize;

            let handle = FILTERS_SCRATCH.with(|sc_cell| {
                let mut sc = sc_cell.borrow_mut();

                // Content-addressed LRU cache for frosted-glass and color-filtered backdrops:
                // hovering controls inside a glass panel hits the cache in O(1) when underlying
                // backdrop pixels haven't changed (both blurred and blur=0 saturate/contrast paths).
                let eff_r_arr = eff_radius.to_array();
                let cache_key = {
                    let mut h = 0x517c_c1b7_2722_0a95u64;
                    h = fx_mix(h, out_w as u64);
                    h = fx_mix(h, out_h as u64);
                    h = fx_mix(h, u64::from(blur_sigma.to_bits()));
                    for r in eff_r_arr {
                        h = fx_mix(h, u64::from(r.to_bits()));
                    }
                    h = color_params.hash_into(h);
                    let key = if let Some(fk) = crate::effects::active_backdrop_flush_key() {
                        h = fx_mix(h, fk);
                        h = fx_mix(h, bx0 as u64);
                        fx_mix(h, by0 as u64)
                    } else {
                        hash_bgra_rect(data, stride, bx0 as usize, by0 as usize, out_w, out_h, h)
                    };
                    if let Some(hit) = sc.lookup_cached_image(key) {
                        return hit;
                    }
                    Some(key)
                };

                let mut out = vec![0u8; out_w * out_h * 4];
                let max_top = eff_r_arr[0].max(eff_r_arr[1]) + 2.0;
                let max_bot = eff_r_arr[2].max(eff_r_arr[3]) + 2.0;
                let max_left = eff_r_arr[0].max(eff_r_arr[3]) + 2.0;
                let max_right = eff_r_arr[1].max(eff_r_arr[2]) + 2.0;

                if blur_sigma < 0.15 {
                    // Ultra-fast integer fixed-point path when ONLY a single 3x3 saturate matrix is active
                    // (e.g. `backdrop-saturate-150` without blur): avoids 114K float conversions & branches.
                    let only_sat = color_pipe.sat_m.filter(|_| {
                        color_pipe.brightness.is_none()
                            && color_pipe.contrast.is_none()
                            && color_pipe.gray_m.is_none()
                            && color_pipe.hue_m.is_none()
                            && color_pipe.invert.is_none()
                            && color_pipe.opacity.is_none()
                            && color_pipe.sep_m.is_none()
                    });
                    if let Some(m) = only_sat {
                        let mi = [
                            (m[0] * 256.0).round() as i32,
                            (m[1] * 256.0).round() as i32,
                            (m[2] * 256.0).round() as i32,
                            (m[3] * 256.0).round() as i32,
                            (m[4] * 256.0).round() as i32,
                            (m[5] * 256.0).round() as i32,
                            (m[6] * 256.0).round() as i32,
                            (m[7] * 256.0).round() as i32,
                            (m[8] * 256.0).round() as i32,
                        ];
                        for py in 0..out_h {
                            let ly = py as f32 + 0.5;
                            let in_corner_y = has_radius && (ly < max_top || ly > (snap_h - max_bot));
                            let sy = (by0 as usize) + py;
                            let src_row = sy * stride + (bx0 as usize);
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
                                let sbase = (src_row + px) * 4;
                                let a_u8 = data[sbase + 3];
                                if a_u8 == 0 {
                                    continue;
                                }
                                let (r_i, g_i, b_i) = if a_u8 == 255 {
                                    (
                                        i32::from(data[sbase + 2]),
                                        i32::from(data[sbase + 1]),
                                        i32::from(data[sbase]),
                                    )
                                } else {
                                    let [r0, g0, b0, _] = unpremul_bgra8(
                                        data[sbase],
                                        data[sbase + 1],
                                        data[sbase + 2],
                                        a_u8,
                                    );
                                    (
                                        (r0 * 255.0).round() as i32,
                                        (g0 * 255.0).round() as i32,
                                        (b0 * 255.0).round() as i32,
                                    )
                                };
                                let or = ((mi[0] * r_i + mi[1] * g_i + mi[2] * b_i + 128) >> 8).clamp(0, 255) as u8;
                                let og = ((mi[3] * r_i + mi[4] * g_i + mi[5] * b_i + 128) >> 8).clamp(0, 255) as u8;
                                let ob = ((mi[6] * r_i + mi[7] * g_i + mi[8] * b_i + 128) >> 8).clamp(0, 255) as u8;
                                let out_a = if cov >= 0.999 {
                                    a_u8
                                } else {
                                    (f32::from(a_u8) * cov).round().clamp(0.0, 255.0) as u8
                                };
                                if out_a == 0 {
                                    continue;
                                }
                                let dbase = (dst_row + px) * 4;
                                out[dbase] = or;
                                out[dbase + 1] = og;
                                out[dbase + 2] = ob;
                                out[dbase + 3] = out_a;
                            }
                        }
                        let handle = widget_image::Handle::from_rgba(out_w as u32, out_h as u32, out);
                        if let Some(key) = cache_key {
                            sc.store_cached_image(key, handle.clone());
                        }
                        return handle;
                    }

                    // Fused single-pass fast path: read backdrop BGRA8 -> unpremul -> precompiled
                    // backdrop color matrix + opacity -> corner-only rounded SDF clip -> RGBA8.
                    const INV_255: f32 = 1.0 / 255.0;
                    for py in 0..out_h {
                        let ly = py as f32 + 0.5;
                        let in_corner_y = has_radius && (ly < max_top || ly > (snap_h - max_bot));
                        let sy = (by0 as usize) + py;
                        let src_row = sy * stride;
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
                            let sx = (bx0 as usize) + px;
                            let sbase = (src_row + sx) * 4;
                            let a_u8 = data[sbase + 3];
                            if a_u8 == 0 {
                                continue;
                            }
                            let [r0, g0, b0, a0] = if a_u8 == 255 {
                                [
                                    f32::from(data[sbase + 2]) * INV_255,
                                    f32::from(data[sbase + 1]) * INV_255,
                                    f32::from(data[sbase]) * INV_255,
                                    1.0,
                                ]
                            } else {
                                unpremul_bgra8(data[sbase], data[sbase + 1], data[sbase + 2], a_u8)
                            };
                            let c = color_pipe.apply_straight(r0, g0, b0, a0);
                            let out_a = (c[3] * cov * 255.0).round().clamp(0.0, 255.0) as u8;
                            if out_a == 0 {
                                continue;
                            }
                            let dbase = (dst_row + px) * 4;
                            out[dbase] = (c[0] * 255.0).round().clamp(0.0, 255.0) as u8;
                            out[dbase + 1] = (c[1] * 255.0).round().clamp(0.0, 255.0) as u8;
                            out[dbase + 2] = (c[2] * 255.0).round().clamp(0.0, 255.0) as u8;
                            out[dbase + 3] = out_a;
                        }
                    }
                    let handle = widget_image::Handle::from_rgba(out_w as u32, out_h as u32, out);
                    if let Some(key) = cache_key {
                        sc.store_cached_image(key, handle.clone());
                    }
                    return handle;
                }

                // Direct pyramid-decimated blurred backdrop fast path for large blur radii
                // (`backdrop-blur-md..3xl`): decimates BGRA8 straight into `ds_buf`, blurs & runs
                // color pipeline at 1/16..1/64 pixel count, and upsamples straight to RGBA8 with
                // zero full-res `rgba_f32` intermediate buffer!
                let ds_factor = if blur_sigma >= 20.0 && out_w >= 32 && out_h >= 32 {
                    8usize
                } else if blur_sigma >= 10.0 && out_w >= 16 && out_h >= 16 {
                    4usize
                } else {
                    1usize
                };
                if ds_factor > 1 {
                    let FiltersScratch {
                        ref mut tmp_f32,
                        ref mut ds_buf,
                        ref mut kernel,
                        ..
                    } = *sc;
                    let dw = out_w.div_ceil(ds_factor);
                    let dh = out_h.div_ceil(ds_factor);
                    let dn = dw * dh;
                    ds_buf.clear();
                    ds_buf.resize(dn, [0.0; 4]);
                    const INV_255: f32 = 1.0 / 255.0;
                    for dy in 0..dh {
                        let y0 = dy * ds_factor;
                        let y1 = (y0 + ds_factor).min(out_h);
                        for dx in 0..dw {
                            let x0 = dx * ds_factor;
                            let x1 = (x0 + ds_factor).min(out_w);
                            let mut acc = [0u32; 4];
                            let mut cnt = 0u32;
                            for sy_rel in y0..y1 {
                                let src_row = ((by0 as usize) + sy_rel) * stride + (bx0 as usize);
                                for sx_rel in x0..x1 {
                                    let b = (src_row + sx_rel) * 4;
                                    let a = u32::from(data[b + 3]);
                                    if a != 0 {
                                        acc[0] += u32::from(data[b + 2]);
                                        acc[1] += u32::from(data[b + 1]);
                                        acc[2] += u32::from(data[b]);
                                        acc[3] += a;
                                    }
                                    cnt += 1;
                                }
                            }
                            let inv = INV_255 / (cnt as f32);
                            ds_buf[dy * dw + dx] = [
                                (acc[0] as f32) * inv,
                                (acc[1] as f32) * inv,
                                (acc[2] as f32) * inv,
                                (acc[3] as f32) * inv,
                            ];
                        }
                    }
                    let sigma_ds = blur_sigma / (ds_factor as f32);
                    gaussian_blur_rgba_premul_full(ds_buf, tmp_f32, kernel, dw, dh, sigma_ds, true);
                    // Run color pipeline on tiny decimated buffer (16x-64x fewer pixels!),
                    // keeping premultiplied RGBA so bilinear upsampling never bleeds black halos.
                    for p in ds_buf.iter_mut() {
                        let [r0, g0, b0, a0] = unpremul_rgba(*p);
                        if a0 <= 1e-6 {
                            *p = [0.0; 4];
                        } else {
                            let c = color_pipe.apply_straight(r0, g0, b0, a0);
                            let ca = c[3];
                            *p = [c[0] * ca, c[1] * ca, c[2] * ca, ca];
                        }
                    }
                    let inv_f = 1.0 / (ds_factor as f32);
                    let max_dx = (dw - 1) as isize;
                    let max_dy = (dh - 1) as isize;
                    for py in 0..out_h {
                        let ly = py as f32 + 0.5;
                        let in_corner_y = has_radius && (ly < max_top || ly > (snap_h - max_bot));
                        let fy = (py as f32 + 0.5) * inv_f - 0.5;
                        let iy0 = fy.floor() as isize;
                        let ty = fy - iy0 as f32;
                        let ity = 1.0 - ty;
                        let sy0 = iy0.clamp(0, max_dy) as usize;
                        let sy1 = (iy0 + 1).clamp(0, max_dy) as usize;
                        let r0 = sy0 * dw;
                        let r1 = sy1 * dw;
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
                            let fx = (px as f32 + 0.5) * inv_f - 0.5;
                            let ix0 = fx.floor() as isize;
                            let tx = fx - ix0 as f32;
                            let itx = 1.0 - tx;
                            let sx0 = ix0.clamp(0, max_dx) as usize;
                            let sx1 = (ix0 + 1).clamp(0, max_dx) as usize;
                            let w00 = itx * ity;
                            let w10 = tx * ity;
                            let w01 = itx * ty;
                            let w11 = tx * ty;
                            let c00 = ds_buf[r0 + sx0];
                            let c10 = ds_buf[r0 + sx1];
                            let c01 = ds_buf[r1 + sx0];
                            let c11 = ds_buf[r1 + sx1];
                            let pa = c00[3] * w00 + c10[3] * w10 + c01[3] * w01 + c11[3] * w11;
                            let out_a = (pa * cov * 255.0).round().clamp(0.0, 255.0) as u8;
                            if out_a == 0 || pa <= 1e-6 {
                                continue;
                            }
                            let pr = c00[0] * w00 + c10[0] * w10 + c01[0] * w01 + c11[0] * w11;
                            let pg = c00[1] * w00 + c10[1] * w10 + c01[1] * w01 + c11[1] * w11;
                            let pb = c00[2] * w00 + c10[2] * w10 + c01[2] * w01 + c11[2] * w11;
                            let inv_a = 255.0 / pa;
                            let base = (dst_row + px) * 4;
                            out[base] = (pr * inv_a).round().clamp(0.0, 255.0) as u8;
                            out[base + 1] = (pg * inv_a).round().clamp(0.0, 255.0) as u8;
                            out[base + 2] = (pb * inv_a).round().clamp(0.0, 255.0) as u8;
                            out[base + 3] = out_a;
                        }
                    }
                    let handle = widget_image::Handle::from_rgba(out_w as u32, out_h as u32, out);
                    if let Some(key) = cache_key {
                        sc.store_cached_image(key, handle.clone());
                    }
                    return handle;
                }

                // Blurred backdrop path: capture border-box backdrop -> downsampled separable
                // Gaussian blur with `SkTileMode::kMirror` -> fused unpremul + color pipeline + corner-only SDF clip + pack.
                let rn = out_w * out_h;
                let FiltersScratch {
                    ref mut rgba_f32,
                    ref mut tmp_f32,
                    ref mut ds_buf,
                    ref mut kernel,
                    ..
                } = *sc;

                rgba_f32.clear();
                rgba_f32.resize(rn, [0.0; 4]);

                for py in 0..out_h {
                    let sy = (by0 as usize) + py;
                    let src_row = sy * stride;
                    let dst_row = py * out_w;
                    for px in 0..out_w {
                        let sx = (bx0 as usize) + px;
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

                gaussian_blur_rgba_premul(rgba_f32, tmp_f32, ds_buf, kernel, out_w, out_h, blur_sigma, true);

                for py in 0..out_h {
                    let ly = py as f32 + 0.5;
                    let in_corner_y = has_radius && (ly < max_top || ly > (snap_h - max_bot));
                    let row = py * out_w;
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
                        let [r0, g0, b0, a0] = unpremul_rgba(rgba_f32[row + px]);
                        if a0 <= 1e-6 {
                            continue;
                        }
                        let c = color_pipe.apply_straight(r0, g0, b0, a0);
                        let out_a = (c[3] * cov * 255.0).round().clamp(0.0, 255.0) as u8;
                        if out_a == 0 {
                            continue;
                        }
                        let base = (row + px) * 4;
                        out[base] = (c[0] * 255.0).round().clamp(0.0, 255.0) as u8;
                        out[base + 1] = (c[1] * 255.0).round().clamp(0.0, 255.0) as u8;
                        out[base + 2] = (c[2] * 255.0).round().clamp(0.0, 255.0) as u8;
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
            if active_in_tree && blur_sigma >= 0.15 {
                crate::effects::clear_active_backdrop_rounded(
                    bounds,
                    eff_radius,
                    filters.backdrop_opacity().unwrap_or(1.0),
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
        let _ = (renderer, bounds, eff_radius, filters, flush_before_read);
        false
    }
}

fn parse_filter_arg_px(raw: &str) -> Option<f32> {
    let t = raw.trim();
    if let Some(var_inner) = t.strip_prefix("var(").and_then(|s| s.strip_suffix(')')) {
        let (name, fb) = match var_inner.split_once(',') {
            Some((n, f)) => (n.trim(), Some(f.trim())),
            None => (var_inner.trim(), None),
        };
        let found = crate::theme_scope::with_active_theme_refs(|themes| {
            themes.iter().rev().find_map(|th| th.get_px(name))
        });
        return found.or_else(|| fb.and_then(parse_filter_arg_px));
    }
    if t == "0" {
        return Some(0.0);
    }
    if let Some(s) = t.strip_suffix("px") {
        let v: f32 = s.trim().parse().ok()?;
        return v.is_finite().then_some(v);
    }
    if let Some(s) = t.strip_suffix("rem") {
        let v: f32 = s.trim().parse().ok()?;
        return v.is_finite().then_some(v * 16.0);
    }
    None
}

fn parse_filter_arg_factor(raw: &str) -> Option<f32> {
    let t = raw.trim();
    if let Some(var_inner) = t.strip_prefix("var(").and_then(|s| s.strip_suffix(')')) {
        let (name, fb) = match var_inner.split_once(',') {
            Some((n, f)) => (n.trim(), Some(f.trim())),
            None => (var_inner.trim(), None),
        };
        let found = crate::theme_scope::with_active_theme_refs(|themes| {
            for th in themes.iter().rev() {
                if let Some(n) = th.get_number(name) {
                    return Some(n);
                }
                if let Some(s) = th.get(name).and_then(|v| v.as_str()) {
                    if let Some(f) = parse_filter_arg_factor(s) {
                        return Some(f);
                    }
                }
            }
            None
        });
        return found.or_else(|| fb.and_then(parse_filter_arg_factor));
    }
    if let Some(p) = t.strip_suffix('%') {
        let v: f32 = p.trim().parse().ok()?;
        return v.is_finite().then_some(v / 100.0);
    }
    let v: f32 = t.parse().ok()?;
    v.is_finite().then_some(v)
}

fn parse_filter_arg_deg(raw: &str) -> Option<f32> {
    let t = raw.trim();
    if t == "0" {
        return Some(0.0);
    }
    if let Some(s) = t.strip_suffix("deg") {
        let v: f32 = s.trim().parse().ok()?;
        return v.is_finite().then_some(v);
    }
    if let Some(s) = t.strip_suffix("turn") {
        let v: f32 = s.trim().parse().ok()?;
        return v.is_finite().then_some(v * 360.0);
    }
    if let Some(s) = t.strip_suffix("rad") {
        let v: f32 = s.trim().parse().ok()?;
        return v.is_finite().then_some(v.to_degrees());
    }
    None
}

fn apply_css_filter_list(raw: &str, out: &mut iss_core::ColdFilters, is_backdrop: bool) -> bool {
    let bytes = raw.as_bytes();
    let mut i = 0usize;
    let mut applied = false;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let fn_start = i;
        while i < bytes.len() && bytes[i] != b'(' && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let fn_name = raw[fn_start..i].trim();
        if i >= bytes.len() || bytes[i] != b'(' {
            i += 1;
            continue;
        }
        let arg_start = i + 1;
        let mut depth = 0i32;
        while i < bytes.len() {
            match bytes[i] {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => {}
            }
            i += 1;
        }
        if depth != 0 || i >= bytes.len() {
            break;
        }
        let arg = raw[arg_start..i].trim();
        i += 1;
        match fn_name.to_ascii_lowercase().as_str() {
            "blur" => {
                if let Some(px) = parse_filter_arg_px(arg) {
                    if is_backdrop {
                        out.set_backdrop_blur(px.max(0.0));
                    } else {
                        out.set_blur(px.max(0.0));
                    }
                    applied = true;
                }
            }
            "brightness" => {
                if let Some(f) = parse_filter_arg_factor(arg) {
                    if is_backdrop {
                        out.set_backdrop_brightness(f.max(0.0));
                    } else {
                        out.set_brightness(f.max(0.0));
                    }
                    applied = true;
                }
            }
            "contrast" => {
                if let Some(f) = parse_filter_arg_factor(arg) {
                    if is_backdrop {
                        out.set_backdrop_contrast(f.max(0.0));
                    } else {
                        out.set_contrast(f.max(0.0));
                    }
                    applied = true;
                }
            }
            "grayscale" => {
                if let Some(f) = parse_filter_arg_factor(arg) {
                    if is_backdrop {
                        out.set_backdrop_grayscale(f.clamp(0.0, 1.0));
                    } else {
                        out.set_grayscale(f.clamp(0.0, 1.0));
                    }
                    applied = true;
                }
            }
            "hue-rotate" => {
                if let Some(deg) = parse_filter_arg_deg(arg) {
                    if is_backdrop {
                        out.set_backdrop_hue_rotate(deg);
                    } else {
                        out.set_hue_rotate(deg);
                    }
                    applied = true;
                }
            }
            "invert" => {
                if let Some(f) = parse_filter_arg_factor(arg) {
                    if is_backdrop {
                        out.set_backdrop_invert(f.clamp(0.0, 1.0));
                    } else {
                        out.set_invert(f.clamp(0.0, 1.0));
                    }
                    applied = true;
                }
            }
            "saturate" => {
                if let Some(f) = parse_filter_arg_factor(arg) {
                    if is_backdrop {
                        out.set_backdrop_saturate(f.max(0.0));
                    } else {
                        out.set_saturate(f.max(0.0));
                    }
                    applied = true;
                }
            }
            "sepia" => {
                if let Some(f) = parse_filter_arg_factor(arg) {
                    if is_backdrop {
                        out.set_backdrop_sepia(f.clamp(0.0, 1.0));
                    } else {
                        out.set_sepia(f.clamp(0.0, 1.0));
                    }
                    applied = true;
                }
            }
            "opacity" if is_backdrop => {
                if let Some(f) = parse_filter_arg_factor(arg) {
                    out.set_backdrop_opacity(f.clamp(0.0, 1.0));
                    applied = true;
                }
            }
            _ => {}
        }
    }
    applied
}

/// Hydrates parsed arbitrary `filter-[...]` / `[filter:...]` and `backdrop-filter-[...]` /
/// `[backdrop-filter:...]` strings (`TextStrSlot::FilterCustom` / `BackdropFilterCustom`) into
/// structured [`iss_core::ColdFilters`] executed by both `wgpu` and `tiny-skia`.
pub(crate) fn hydrate_arbitrary_filters(
    style: &iss_core::StyleRef<'_>,
    base: Option<iss_core::ColdFilters>,
) -> Option<iss_core::ColdFilters> {
    let f_raw = style.filter_arbitrary();
    let bf_raw = style.backdrop_filter_arbitrary();
    if f_raw.is_none() && bf_raw.is_none() {
        return base;
    }
    let mut out = base.unwrap_or(iss_core::ColdFilters::EMPTY);
    let mut changed = false;
    if let Some(raw) = f_raw {
        changed |= apply_css_filter_list(raw, &mut out, false);
    }
    if let Some(raw) = bf_raw {
        changed |= apply_css_filter_list(raw, &mut out, true);
    }
    if changed || base.is_some() {
        Some(out)
    } else {
        None
    }
}
