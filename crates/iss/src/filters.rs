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

use iced::advanced::image as adv_image;
use iced::widget::image as widget_image;
use iced::{Color, Padding, Rectangle};

use iss_core::{ColdEffects, ColdFilters};
#[cfg(feature = "tiny-skia")]
use iss_core::{DropShadowPreset, ShadowColor};

#[cfg(feature = "tiny-skia")]
use crate::to_iced_color;

#[cfg(feature = "tiny-skia")]
#[derive(Default)]
struct FiltersScratch {
    kernel: Vec<f32>,
    rgba_f32: Vec<[f32; 4]>,
    tmp_f32: Vec<[f32; 4]>,
    alpha_buf: Vec<f32>,
    alpha_tmp: Vec<f32>,
    mask_field: Vec<f32>,
    #[cfg(feature = "tiny-skia")]
    pm_bytes: Vec<u8>,
    #[cfg(feature = "tiny-skia")]
    clip_mask_cache: Vec<tiny_skia::Mask>,
}

#[cfg(feature = "tiny-skia")]
impl FiltersScratch {
    fn borrow_pixmap_bytes(&mut self, w: u32, h: u32) -> Option<&mut [u8]> {
        let len = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
        if self.pm_bytes.len() < len {
            self.pm_bytes.resize(len, 0);
        }
        let slice = &mut self.pm_bytes[..len];
        slice.fill(0);
        Some(slice)
    }

    fn take_clip_mask(&mut self, w: u32, h: u32) -> Option<tiny_skia::Mask> {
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

    fn recycle_clip_mask(&mut self, mask: tiny_skia::Mask) {
        if self.clip_mask_cache.len() >= 4 {
            self.clip_mask_cache.remove(0);
        }
        self.clip_mask_cache.push(mask);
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
/// When `mirror_edge` is `true`, out-of-bounds samples mirror-reflect at the border (`SkTileMode::kMirror`,
/// matching Chromium's `backdrop-filter: blur(...)` to prevent edge darkening or neighbor bleed).
/// When `false`, out-of-bounds samples are `[0, 0, 0, 0]` (used by element `filter: blur(...)`).
#[cfg(feature = "tiny-skia")]
pub(crate) fn gaussian_blur_rgba_premul(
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

#[cfg(feature = "tiny-skia")]
#[derive(Clone, Copy)]
struct ResolvedDropShadow {
    dx: f32,
    dy: f32,
    blur: f32,
    color: Color,
}

#[cfg(feature = "tiny-skia")]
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

/// Renders a widget subtree into an offscreen `iced_tiny_skia` surface, runs the full W3C Filter
/// Effects Level 1 chain (`blur`, `brightness`, `contrast`, `grayscale`, `hue-rotate`, `invert`,
/// `saturate`, `sepia`, shape-following `drop-shadow`), optionally applies `mask-*` and `opacity`,
/// and paints the result in ONE `draw_image` call.
///
/// Returns `true` on `tiny-skia`; returns `false` on non-`tiny-skia` (`wgpu`) so the caller falls
/// back gracefully with zero panics and preserved visible content.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_subtree_with_filters<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    border_widths: [f32; 4],
    border_radius: [f32; 4],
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
    #[cfg(feature = "tiny-skia")]
    {
        use iced::advanced::text::Renderer as TextRenderer;

        let (default_font, default_size) = {
            let Some(skia) = crate::effects::downcast_skia_mut(renderer) else {
                return false;
            };
            (skia.default_font(), skia.default_size())
        };

        let blur_sigma = filters.blur().unwrap_or(0.0).max(0.0);
        let ds_opt = resolve_drop_shadow(filters, current_color);
        let blur_pad = (blur_sigma * 3.0).ceil();
        let ds_pad = ds_opt
            .map(|d| (d.blur * 3.0).ceil() + d.dx.abs().max(d.dy.abs()).ceil() + 4.0)
            .unwrap_or(0.0);
        let pad = blur_pad.max(ds_pad).clamp(64.0, 220.0);

        let x0 = (bounds.x - pad).floor().max(viewport.x.floor());
        let y0 = (bounds.y - pad).floor().max(viewport.y.floor());
        let x1 = (bounds.x + bounds.width + pad)
            .ceil()
            .min((viewport.x + viewport.width).ceil());
        let y1 = (bounds.y + bounds.height + pad)
            .ceil()
            .min((viewport.y + viewport.height).ceil());
        let cap_w = (x1 - x0).max(0.0) as u32;
        let cap_h = (y1 - y0).max(0.0) as u32;
        if cap_w == 0 || cap_h == 0 {
            return true;
        }

        let mut offscreen = iced_tiny_skia::Renderer::new(default_font, default_size);
        {
            let skia = crate::effects::downcast_skia_mut(renderer).expect("checked tiny-skia");
            std::mem::swap(skia, &mut offscreen);
        }

        let local_vp = Rectangle {
            x: 0.0,
            y: 0.0,
            width: cap_w as f32,
            height: cap_h as f32,
        };
        let capture_vp = Rectangle {
            x: x0,
            y: y0,
            width: cap_w as f32,
            height: cap_h as f32,
        };
        renderer.with_transformation(iced::Transformation::translate(-x0, -y0), |r| {
            draw_fn(r, &capture_vp);
        });

        {
            let skia = crate::effects::downcast_skia_mut(renderer).expect("checked tiny-skia");
            std::mem::swap(skia, &mut offscreen);
        }

        let rgba = FILTERS_SCRATCH.with(|sc_cell| {
            let mut sc = sc_cell.borrow_mut();
            let mut clip_mask = sc.take_clip_mask(cap_w, cap_h)?;
            let byte_len = (cap_w as usize).checked_mul(cap_h as usize)?.checked_mul(4)?;
            let pm_slice = sc.borrow_pixmap_bytes(cap_w, cap_h)?;
            let mut pixmap = tiny_skia::PixmapMut::from_bytes(pm_slice, cap_w, cap_h)?;
            let vp = iced_graphics::Viewport::with_physical_size(
                iced::Size::new(cap_w, cap_h),
                1.0,
            );
            offscreen.draw(
                &mut pixmap,
                &mut clip_mask,
                &vp,
                &[local_vp],
                Color::TRANSPARENT,
                &[] as &[&str],
            );
            sc.recycle_clip_mask(clip_mask);

            let w = cap_w as usize;
            let h = cap_h as usize;
            let n = w * h;
            let FiltersScratch {
                ref pm_bytes,
                ref mut rgba_f32,
                ref mut tmp_f32,
                ref mut kernel,
                ref mut alpha_buf,
                ref mut alpha_tmp,
                ref mut mask_field,
                ..
            } = *sc;

            let color_pipe = ColorFilterPipeline::compile(ColorFilterParams {
                brightness: filters.brightness(),
                contrast: filters.contrast(),
                grayscale: filters.grayscale(),
                hue_rotate_deg: filters.hue_rotate(),
                invert: filters.invert(),
                opacity: None,
                saturate: filters.saturate(),
                sepia: filters.sepia(),
            });

            let has_mask = effects.is_some_and(ColdEffects::has_active_mask);
            let mask_slice = if has_mask {
                crate::effects::eval_mask_field_into(
                    effects.expect("checked"),
                    bounds,
                    border_widths,
                    border_radius,
                    user_pad,
                    x0,
                    y0,
                    w,
                    h,
                    mask_field,
                );
                Some(&mask_field[..n])
            } else {
                None
            };

            let src = &pm_bytes[..byte_len];
            let mut out = vec![0u8; n * 4];

            if blur_sigma < 0.15 && ds_opt.is_none() {
                // Fused single-pass fast path: BGRA8 -> unpremul -> precompiled color matrix -> mask/opacity -> RGBA8
                // (zero intermediate `[f32; 4]` buffer touch!).
                for i in 0..n {
                    let base = i * 4;
                    let a_u8 = src[base + 3];
                    if a_u8 == 0 {
                        continue;
                    }
                    let [r0, g0, b0, a0] = unpremul_bgra8(src[base], src[base + 1], src[base + 2], a_u8);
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
                if blur_sigma >= 0.15 {
                    gaussian_blur_rgba_premul(rgba_f32, tmp_f32, kernel, w, h, blur_sigma, false);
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
                if let Some(ds) = ds_opt {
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
            Some(out)
        });

        if let Some(rgba) = rgba {
            let handle = widget_image::Handle::from_rgba(cap_w, cap_h, rgba);
            renderer.draw_image(
                adv_image::Image::new(handle)
                    .filter_method(adv_image::FilterMethod::Nearest)
                    .snap(true),
                Rectangle {
                    x: x0,
                    y: y0,
                    width: cap_w as f32,
                    height: cap_h as f32,
                },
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
    eff_radius: [f32; 4],
    filters: &ColdFilters,
    flush_before_read: bool,
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    #[cfg(feature = "tiny-skia")]
    {
        if !crate::effects::has_active_backdrop()
            || crate::effects::downcast_skia_mut(renderer).is_none()
        {
            return false;
        }
        if flush_before_read {
            crate::effects::flush_active_backdrop(renderer);
        }

        let blur_sigma = filters.backdrop_blur().unwrap_or(0.0).max(0.0);

        let result = crate::effects::with_active_backdrop(|backdrop_pm, ox, oy, root_w, root_h| {
            let pm_w = backdrop_pm.width() as isize;
            let pm_h = backdrop_pm.height() as isize;

            let root_x0 = ox.max(0) as isize;
            let root_y0 = oy.max(0) as isize;
            let root_x1 = (root_x0 + root_w as isize).min(pm_w);
            let root_y1 = (root_y0 + root_h as isize).min(pm_h);

            // Snap element border box to Blink integer pixels (`ToPixelSnappedRect`) so subpixel
            // `flex-1` boxes never bleed 50%-coverage backdrop strips into adjacent sibling gaps.
            let bx0 = (bounds.x.round() as isize).clamp(root_x0, root_x1);
            let by0 = (bounds.y.round() as isize).clamp(root_y0, root_y1);
            let bx1 = ((bounds.x + bounds.width).round() as isize).clamp(bx0, root_x1);
            let by1 = ((bounds.y + bounds.height).round() as isize).clamp(by0, root_y1);

            let out_w = (bx1 - bx0) as usize;
            let out_h = (by1 - by0) as usize;
            if out_w == 0 || out_h == 0 {
                return None;
            }

            let color_pipe = ColorFilterPipeline::compile(ColorFilterParams {
                brightness: filters.backdrop_brightness(),
                contrast: filters.backdrop_contrast(),
                grayscale: filters.backdrop_grayscale(),
                hue_rotate_deg: filters.backdrop_hue_rotate(),
                invert: filters.backdrop_invert(),
                opacity: filters.backdrop_opacity(),
                saturate: filters.backdrop_saturate(),
                sepia: filters.backdrop_sepia(),
            });
            let has_radius = eff_radius.iter().any(|&r| r > 0.0);
            let snap_w = out_w as f32;
            let snap_h = out_h as f32;
            let data = backdrop_pm.data();
            let stride = backdrop_pm.width() as usize;

            let out_rgba = FILTERS_SCRATCH.with(|sc_cell| {
                let mut sc = sc_cell.borrow_mut();
                let mut out = vec![0u8; out_w * out_h * 4];

                if blur_sigma < 0.15 {
                    // Fused single-pass fast path: read backdrop BGRA8 -> unpremul -> precompiled
                    // backdrop color matrix + opacity -> rounded SDF clip -> RGBA8 (0 scratch buffer touches).
                    for py in 0..out_h {
                        let ly = py as f32 + 0.5;
                        let sy = (by0 as usize) + py;
                        let src_row = sy * stride;
                        let dst_row = py * out_w;
                        for px in 0..out_w {
                            let cov = if has_radius {
                                let d = crate::effects::rounded_rect_sdf(
                                    px as f32 + 0.5,
                                    ly,
                                    snap_w,
                                    snap_h,
                                    eff_radius,
                                );
                                (0.5 - d).clamp(0.0, 1.0)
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
                            let [r0, g0, b0, a0] =
                                unpremul_bgra8(data[sbase], data[sbase + 1], data[sbase + 2], a_u8);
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
                    return out;
                }

                // Blurred backdrop path: capture border-box backdrop -> separable Gaussian blur with
                // `SkTileMode::kMirror` -> fused unpremul + color pipeline + rounded SDF clip + pack.
                let rn = out_w * out_h;
                let FiltersScratch {
                    ref mut rgba_f32,
                    ref mut tmp_f32,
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

                gaussian_blur_rgba_premul(rgba_f32, tmp_f32, kernel, out_w, out_h, blur_sigma, true);

                for py in 0..out_h {
                    let ly = py as f32 + 0.5;
                    let row = py * out_w;
                    for px in 0..out_w {
                        let cov = if has_radius {
                            let d = crate::effects::rounded_rect_sdf(
                                px as f32 + 0.5,
                                ly,
                                snap_w,
                                snap_h,
                                eff_radius,
                            );
                            (0.5 - d).clamp(0.0, 1.0)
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
                out
            });

            Some((bx0 as f32, by0 as f32, out_w as u32, out_h as u32, out_rgba))
        })
        .flatten();

        if let Some((x, y, w, h, rgba)) = result {
            let handle = widget_image::Handle::from_rgba(w, h, rgba);
            renderer.draw_image(
                adv_image::Image::new(handle)
                    .filter_method(adv_image::FilterMethod::Nearest)
                    .snap(true),
                Rectangle {
                    x,
                    y,
                    width: w as f32,
                    height: h as f32,
                },
            );
            // Commit the filtered backdrop image to the backdrop buffer immediately so the element's
            // own translucent background quads and borders paint ON TOP of it (not underneath).
            if flush_before_read {
                crate::effects::flush_active_backdrop(renderer);
            }
        }
        true
    }
    #[cfg(not(feature = "tiny-skia"))]
    {
        let _ = (renderer, bounds, eff_radius, filters, flush_before_read);
        false
    }
}
