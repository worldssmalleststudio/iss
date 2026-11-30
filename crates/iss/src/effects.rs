//! Modular Section 8 Effects engine for ISS (`#106..#119`):
//! - Exact CSS Compositing & Blending Level 1 pixel math (all 18 `mix-blend-*` and 16 `bg-blend-*` modes).
//! - Bounded LRU-cached separable 2D Gaussian outer drop shadows (`shadow-*`, colored shadows, `/alpha`,
//!   custom shadows) and inset box shadows (`inset-shadow-*`), plus inset rings (`inset-ring-*`, `ring-inset`).
//! - Exact CSS Masking Level 1 analytical mask evaluator (`mask-t/r/b/l/x/y-*`, `mask-linear-*`,
//!   `mask-radial*`, `mask-conic-*`, `mask-clip-*`, `mask-origin-*`, `mask-size-*`, `mask-position-*`,
//!   `mask-repeat-*`, `mask-mode-*`, `mask-composite-*`).
//! - 100% safe (zero-`unsafe`) offscreen subtree compositor via `Any::downcast_mut` + `std::mem::swap`
//!   for real group `opacity`, subtree `mask-*`, and `mix-blend-mode` + `isolate` backdrop compositing.
//! - Multi-layer Gaussian text-shadow helper for `ExtendedText` (`text-shadow-*`).

#[cfg(feature = "tiny-skia")]
use std::any::Any;
use std::cell::RefCell;
#[cfg(feature = "tiny-skia")]
use std::f32::consts::TAU;

use iced::advanced::image as adv_image;
use iced::advanced::renderer;
use iced::advanced::text as adv_text;
use iced::border::Border;
use iced::widget::image as widget_image;
use iced::{Background, Color, Padding, Point, Rectangle, Shadow};

use iss_core::{
    BgBlendMode, ColdEffects, InsetShadowPreset, MixBlendMode, ShadowColor, ShadowPreset,
    TextShadowPreset,
};
#[cfg(feature = "tiny-skia")]
use iss_core::{
    BgCoord, BgSize, BgSizeDim, IssColor, MaskClip, MaskComposite, MaskMode, MaskOrigin,
    MaskRepeat, RadialExtent, RadialShape,
};

use crate::decorators::corners_to_radius;
use crate::to_iced_color;

const MAX_EFFECTS_CACHE_ENTRIES: usize = 64;

// ============================================================================
// 1. Exact CSS Compositing & Blending Level 1 + Porter-Duff Plus Modes
// ============================================================================

#[inline]
fn blend_lum(c: [f32; 3]) -> f32 {
    0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
}

#[inline]
fn blend_clip_color(mut c: [f32; 3]) -> [f32; 3] {
    let l = blend_lum(c);
    let n = c[0].min(c[1]).min(c[2]);
    let x = c[0].max(c[1]).max(c[2]);
    if n < 0.0 {
        let denom = (l - n).max(1e-6);
        c[0] = l + ((c[0] - l) * l) / denom;
        c[1] = l + ((c[1] - l) * l) / denom;
        c[2] = l + ((c[2] - l) * l) / denom;
    }
    if x > 1.0 {
        let denom = (x - l).max(1e-6);
        c[0] = l + ((c[0] - l) * (1.0 - l)) / denom;
        c[1] = l + ((c[1] - l) * (1.0 - l)) / denom;
        c[2] = l + ((c[2] - l) * (1.0 - l)) / denom;
    }
    [
        c[0].clamp(0.0, 1.0),
        c[1].clamp(0.0, 1.0),
        c[2].clamp(0.0, 1.0),
    ]
}

#[inline]
fn blend_set_lum(c: [f32; 3], l: f32) -> [f32; 3] {
    let d = l - blend_lum(c);
    blend_clip_color([c[0] + d, c[1] + d, c[2] + d])
}

#[inline]
fn blend_sat(c: [f32; 3]) -> f32 {
    c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])
}

#[inline]
fn blend_set_sat(c: [f32; 3], s: f32) -> [f32; 3] {
    let mut idx = [0usize, 1, 2];
    if c[idx[0]] > c[idx[1]] {
        idx.swap(0, 1);
    }
    if c[idx[1]] > c[idx[2]] {
        idx.swap(1, 2);
    }
    if c[idx[0]] > c[idx[1]] {
        idx.swap(0, 1);
    }
    let min_i = idx[0];
    let mid_i = idx[1];
    let max_i = idx[2];
    let mut out = [0.0f32; 3];
    if c[max_i] > c[min_i] {
        out[mid_i] = ((c[mid_i] - c[min_i]) * s) / (c[max_i] - c[min_i]);
        out[max_i] = s;
        out[min_i] = 0.0;
    }
    out
}

#[inline]
fn blend_chan_hard_light(cb: f32, cs: f32) -> f32 {
    if cs <= 0.5 {
        cb * (2.0 * cs)
    } else {
        let s2 = 2.0 * cs - 1.0;
        cb + s2 - cb * s2
    }
}

#[inline]
fn blend_chan_soft_light(cb: f32, cs: f32) -> f32 {
    if cs <= 0.5 {
        cb - (1.0 - 2.0 * cs) * cb * (1.0 - cb)
    } else {
        let d = if cb <= 0.25 {
            ((16.0 * cb - 12.0) * cb + 4.0) * cb
        } else {
            cb.sqrt()
        };
        cb + (2.0 * cs - 1.0) * (d - cb)
    }
}

#[inline]
fn blend_chan_color_dodge(cb: f32, cs: f32) -> f32 {
    if cb <= 0.0 {
        0.0
    } else if cs >= 1.0 {
        1.0
    } else {
        (cb / (1.0 - cs)).min(1.0)
    }
}

#[inline]
fn blend_chan_color_burn(cb: f32, cs: f32) -> f32 {
    if cb >= 1.0 {
        1.0
    } else if cs <= 0.0 {
        0.0
    } else {
        1.0 - ((1.0 - cb) / cs).min(1.0)
    }
}

#[inline]
fn blend_rgb_core(mode: MixBlendMode, cb: [f32; 3], cs: [f32; 3]) -> [f32; 3] {
    match mode {
        MixBlendMode::Normal => cs,
        MixBlendMode::Multiply => [cb[0] * cs[0], cb[1] * cs[1], cb[2] * cs[2]],
        MixBlendMode::Screen => [
            cb[0] + cs[0] - cb[0] * cs[0],
            cb[1] + cs[1] - cb[1] * cs[1],
            cb[2] + cs[2] - cb[2] * cs[2],
        ],
        MixBlendMode::Overlay => [
            blend_chan_hard_light(cs[0], cb[0]),
            blend_chan_hard_light(cs[1], cb[1]),
            blend_chan_hard_light(cs[2], cb[2]),
        ],
        MixBlendMode::Darken => [cb[0].min(cs[0]), cb[1].min(cs[1]), cb[2].min(cs[2])],
        MixBlendMode::Lighten => [cb[0].max(cs[0]), cb[1].max(cs[1]), cb[2].max(cs[2])],
        MixBlendMode::ColorDodge => [
            blend_chan_color_dodge(cb[0], cs[0]),
            blend_chan_color_dodge(cb[1], cs[1]),
            blend_chan_color_dodge(cb[2], cs[2]),
        ],
        MixBlendMode::ColorBurn => [
            blend_chan_color_burn(cb[0], cs[0]),
            blend_chan_color_burn(cb[1], cs[1]),
            blend_chan_color_burn(cb[2], cs[2]),
        ],
        MixBlendMode::HardLight => [
            blend_chan_hard_light(cb[0], cs[0]),
            blend_chan_hard_light(cb[1], cs[1]),
            blend_chan_hard_light(cb[2], cs[2]),
        ],
        MixBlendMode::SoftLight => [
            blend_chan_soft_light(cb[0], cs[0]),
            blend_chan_soft_light(cb[1], cs[1]),
            blend_chan_soft_light(cb[2], cs[2]),
        ],
        MixBlendMode::Difference => [
            (cb[0] - cs[0]).abs(),
            (cb[1] - cs[1]).abs(),
            (cb[2] - cs[2]).abs(),
        ],
        MixBlendMode::Exclusion => [
            cb[0] + cs[0] - 2.0 * cb[0] * cs[0],
            cb[1] + cs[1] - 2.0 * cb[1] * cs[1],
            cb[2] + cs[2] - 2.0 * cb[2] * cs[2],
        ],
        MixBlendMode::Hue => blend_set_lum(blend_set_sat(cs, blend_sat(cb)), blend_lum(cb)),
        MixBlendMode::Saturation => blend_set_lum(blend_set_sat(cb, blend_sat(cs)), blend_lum(cb)),
        MixBlendMode::Color => blend_set_lum(cs, blend_lum(cb)),
        MixBlendMode::Luminosity => blend_set_lum(cb, blend_lum(cs)),
        MixBlendMode::PlusDarker | MixBlendMode::PlusLighter => cs,
    }
}

/// Converts [`BgBlendMode`] into the corresponding [`MixBlendMode`].
#[inline]
pub(crate) const fn bg_to_mix_blend(m: BgBlendMode) -> MixBlendMode {
    match m {
        BgBlendMode::Normal => MixBlendMode::Normal,
        BgBlendMode::Multiply => MixBlendMode::Multiply,
        BgBlendMode::Screen => MixBlendMode::Screen,
        BgBlendMode::Overlay => MixBlendMode::Overlay,
        BgBlendMode::Darken => MixBlendMode::Darken,
        BgBlendMode::Lighten => MixBlendMode::Lighten,
        BgBlendMode::ColorDodge => MixBlendMode::ColorDodge,
        BgBlendMode::ColorBurn => MixBlendMode::ColorBurn,
        BgBlendMode::HardLight => MixBlendMode::HardLight,
        BgBlendMode::SoftLight => MixBlendMode::SoftLight,
        BgBlendMode::Difference => MixBlendMode::Difference,
        BgBlendMode::Exclusion => MixBlendMode::Exclusion,
        BgBlendMode::Hue => MixBlendMode::Hue,
        BgBlendMode::Saturation => MixBlendMode::Saturation,
        BgBlendMode::Color => MixBlendMode::Color,
        BgBlendMode::Luminosity => MixBlendMode::Luminosity,
    }
}

/// Composites un-premultiplied RGBA source `src` over backdrop `dst` using exact CSS Compositing & Blending 1.
#[inline]
pub(crate) fn blend_rgba(mode: MixBlendMode, dst: [f32; 4], src: [f32; 4]) -> [f32; 4] {
    let as_ = src[3].clamp(0.0, 1.0);
    let ab = dst[3].clamp(0.0, 1.0);
    if as_ <= 0.0 {
        return dst;
    }

    match mode {
        MixBlendMode::PlusLighter => {
            let ao = (as_ + ab).min(1.0);
            if ao <= 1e-6 {
                return [0.0; 4];
            }
            let r = (src[0] * as_ + dst[0] * ab).min(1.0) / ao;
            let g = (src[1] * as_ + dst[1] * ab).min(1.0) / ao;
            let b = (src[2] * as_ + dst[2] * ab).min(1.0) / ao;
            [r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0), ao]
        }
        MixBlendMode::PlusDarker => {
            let ao = (as_ + ab).min(1.0);
            if ao <= 1e-6 {
                return [0.0; 4];
            }
            let pr = (ao - ((as_ - src[0] * as_) + (ab - dst[0] * ab))).clamp(0.0, ao);
            let pg = (ao - ((as_ - src[1] * as_) + (ab - dst[1] * ab))).clamp(0.0, ao);
            let pb = (ao - ((as_ - src[2] * as_) + (ab - dst[2] * ab))).clamp(0.0, ao);
            [
                (pr / ao).clamp(0.0, 1.0),
                (pg / ao).clamp(0.0, 1.0),
                (pb / ao).clamp(0.0, 1.0),
                ao,
            ]
        }
        _ => {
            let ao = as_ + ab * (1.0 - as_);
            if ao <= 1e-6 {
                return [0.0; 4];
            }
            let cb = [dst[0], dst[1], dst[2]];
            let cs = [src[0], src[1], src[2]];
            let b = blend_rgb_core(mode, cb, cs);
            let cr = [
                (1.0 - ab) * cs[0] + ab * b[0],
                (1.0 - ab) * cs[1] + ab * b[1],
                (1.0 - ab) * cs[2] + ab * b[2],
            ];
            let inv_as = 1.0 - as_;
            let out_r = (as_ * cr[0] + ab * inv_as * cb[0]) / ao;
            let out_g = (as_ * cr[1] + ab * inv_as * cb[1]) / ao;
            let out_b = (as_ * cr[2] + ab * inv_as * cb[2]) / ao;
            [
                out_r.clamp(0.0, 1.0),
                out_g.clamp(0.0, 1.0),
                out_b.clamp(0.0, 1.0),
                ao.clamp(0.0, 1.0),
            ]
        }
    }
}

// ============================================================================
// 2. Bounded LRU Gaussian Box Shadows (Outer + Inset) & Inset Rings
// ============================================================================

#[derive(Clone, Copy, PartialEq, Eq)]
struct ShadowCacheKey {
    is_inset: bool,
    w: u32,
    h: u32,
    radii_q: [u32; 4],
    spec_hash: u64,
}

struct CachedShadowEntry {
    key: ShadowCacheKey,
    handle: widget_image::Handle,
    pad_left: f32,
    pad_top: f32,
    out_w: f32,
    out_h: f32,
}

thread_local! {
    static SHADOW_CACHE: RefCell<Vec<CachedShadowEntry>> = const { RefCell::new(Vec::new()) };
    #[cfg(feature = "tiny-skia")]
    static TEXT_SHADOW_CACHE: RefCell<Vec<CachedTextShadowEntry>> = const { RefCell::new(Vec::new()) };
    static EFFECTS_SCRATCH: RefCell<EffectsScratch> = RefCell::new(EffectsScratch::default());
}

#[cfg(feature = "tiny-skia")]
#[derive(Clone, Copy, PartialEq, Eq)]
struct TextShadowCacheKey {
    text_hash: u64,
    w_q: u32,
    h_q: u32,
    frac_x_q: u32,
    frac_y_q: u32,
    spec_hash: u64,
}

#[cfg(feature = "tiny-skia")]
struct CachedTextShadowEntry {
    key: TextShadowCacheKey,
    handle: widget_image::Handle,
    pad_left: f32,
    pad_top: f32,
    out_w: f32,
    out_h: f32,
}

#[derive(Default)]
struct EffectsScratch {
    kernel: Vec<f32>,
    blur_buf: Vec<f32>,
    blur_tmp: Vec<f32>,
    #[cfg(feature = "tiny-skia")]
    glyph_alpha: Vec<f32>,
    accum: Vec<[f32; 4]>,
    #[cfg(feature = "tiny-skia")]
    mask_field: Vec<f32>,
    #[cfg(feature = "tiny-skia")]
    pm_bytes: Vec<u8>,
    #[cfg(feature = "tiny-skia")]
    crop_bgra: Vec<u8>,
    #[cfg(feature = "tiny-skia")]
    backdrop_pool: Vec<Vec<u8>>,
    #[cfg(feature = "tiny-skia")]
    clip_mask_cache: Vec<tiny_skia::Mask>,
}

impl EffectsScratch {
    #[cfg(feature = "tiny-skia")]
    fn borrow_pixmap_bytes(&mut self, w: u32, h: u32) -> Option<&mut [u8]> {
        let len = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
        if self.pm_bytes.len() < len {
            self.pm_bytes.resize(len, 0);
        }
        let slice = &mut self.pm_bytes[..len];
        slice.fill(0);
        Some(slice)
    }

    #[cfg(feature = "tiny-skia")]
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

    #[cfg(feature = "tiny-skia")]
    fn recycle_clip_mask(&mut self, mask: tiny_skia::Mask) {
        if self.clip_mask_cache.len() >= 4 {
            self.clip_mask_cache.remove(0);
        }
        self.clip_mask_cache.push(mask);
    }

    #[cfg(feature = "tiny-skia")]
    fn acquire_backdrop_pixmap(&mut self, w: u32, h: u32) -> Option<tiny_skia::Pixmap> {
        let size = tiny_skia::IntSize::from_wh(w, h)?;
        let byte_len = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
        let mut buf = self.backdrop_pool.pop().unwrap_or_default();
        buf.clear();
        buf.resize(byte_len, 0);
        tiny_skia::Pixmap::from_vec(buf, size)
    }

    #[cfg(feature = "tiny-skia")]
    fn recycle_backdrop_pixmap(&mut self, pm: tiny_skia::Pixmap) {
        if self.backdrop_pool.len() < 4 {
            self.backdrop_pool.push(pm.take());
        }
    }
}

#[inline]
fn f32_q(v: f32) -> u32 {
    (v * 16.0).round().to_bits()
}

fn fnv1a_u64(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(0x1000_0000_01b3);
    }
}

#[inline]
pub(crate) fn rounded_rect_sdf(px: f32, py: f32, w: f32, h: f32, radii: [f32; 4]) -> f32 {
    let half_w = w * 0.5;
    let half_h = h * 0.5;
    let max_r = half_w.min(half_h).max(0.0);
    let qx = px - half_w;
    let qy = py - half_h;
    let r = if qx < 0.0 {
        if qy < 0.0 {
            radii[0]
        } else {
            radii[3]
        }
    } else if qy < 0.0 {
        radii[1]
    } else {
        radii[2]
    }
    .min(max_r)
    .max(0.0);

    let bx = half_w - r;
    let by = half_h - r;
    let dx = qx.abs() - bx;
    let dy = qy.abs() - by;
    let out_d = (dx.max(0.0) * dx.max(0.0) + dy.max(0.0) * dy.max(0.0)).sqrt();
    let in_d = dx.max(dy).min(0.0);
    out_d + in_d - r
}

/// CSS Backgrounds & Borders 3 spread corner radius adjustment (including cubic negative-spread rule).
#[inline]
fn adjust_radius_for_spread(r: f32, spread: f32) -> f32 {
    if r <= 0.0 {
        return 0.0;
    }
    if spread >= 0.0 {
        r + spread
    } else {
        let neg = -spread;
        let ratio = (r / neg).min(1.0);
        (r + spread * (1.0 - (1.0 - ratio).powi(3))).max(0.0)
    }
}

/// Separable 2D Gaussian blur on a single-channel `f32` mask buffer using reusable scratch vectors.
/// `edge_fill` is the boundary value outside `[0..w) x [0..h)` (`0.0` for outer shadows, `1.0` for inset shadows).
pub(crate) fn gaussian_blur_alpha(
    buf: &mut [f32],
    tmp: &mut Vec<f32>,
    kernel: &mut Vec<f32>,
    w: usize,
    h: usize,
    sigma: f32,
    edge_fill: f32,
) {
    if sigma < 0.15 || w == 0 || h == 0 {
        return;
    }
    let radius = (sigma * 3.0).ceil().min(96.0) as usize;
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
        tmp.resize(n, 0.0);
    }
    let tmp_slice = &mut tmp[..n];
    let r_isize = radius as isize;
    let w_isize = w as isize;
    let h_isize = h as isize;

    // Horizontal pass
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let mut acc = 0.0f32;
            let xi = x as isize;
            for (ki, &kv) in kernel.iter().enumerate() {
                let sx = xi + (ki as isize) - r_isize;
                let sample = if sx >= 0 && sx < w_isize {
                    buf[row + sx as usize]
                } else {
                    edge_fill
                };
                acc += sample * kv;
            }
            tmp_slice[row + x] = acc;
        }
    }

    // Vertical pass
    for y in 0..h {
        let yi = y as isize;
        let row = y * w;
        for x in 0..w {
            let mut acc = 0.0f32;
            for (ki, &kv) in kernel.iter().enumerate() {
                let sy = yi + (ki as isize) - r_isize;
                let sample = if sy >= 0 && sy < h_isize {
                    tmp_slice[(sy as usize) * w + x]
                } else {
                    edge_fill
                };
                acc += sample * kv;
            }
            buf[row + x] = acc;
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct ResolvedShadowLayer {
    pub(crate) dx: f32,
    pub(crate) dy: f32,
    pub(crate) blur: f32,
    pub(crate) spread: f32,
    pub(crate) color: Color,
}

#[inline]
fn resolve_shadow_layer_color(
    sc: Option<ShadowColor>,
    alpha_override: Option<f32>,
    default_alpha: f32,
    current_color: Color,
) -> Color {
    match sc {
        Some(ShadowColor::Color(c)) => {
            let mut out = to_iced_color(c);
            if let Some(a) = alpha_override {
                out.a = (out.a * a).clamp(0.0, 1.0);
            }
            out
        }
        Some(ShadowColor::Current) => {
            let mut out = current_color;
            if let Some(a) = alpha_override {
                out.a = (out.a * a).clamp(0.0, 1.0);
            }
            out
        }
        Some(ShadowColor::Inherit) => Color::from_rgba(0.0, 0.0, 0.0, alpha_override.unwrap_or(default_alpha)),
        None | Some(ShadowColor::Initial) => {
            Color::from_rgba(0.0, 0.0, 0.0, alpha_override.unwrap_or(default_alpha))
        }
    }
}

/// Returns `true` when outer box-shadow must be rendered via `effects.rs` (custom/colored/alpha/2xs/lg/xl/2xl)
/// instead of native Iced `Quad.shadow`.
#[inline]
pub(crate) fn needs_custom_outer_shadow(
    preset: Option<ShadowPreset>,
    effects: Option<&ColdEffects>,
) -> bool {
    let Some(sh) = preset else {
        return false;
    };
    if sh == ShadowPreset::None {
        return false;
    }
    if matches!(
        sh,
        ShadowPreset::TwoXs
            | ShadowPreset::Lg
            | ShadowPreset::Xl
            | ShadowPreset::TwoXl
            | ShadowPreset::Custom
    ) {
        return true;
    }
    if let Some(e) = effects {
        let has_color = matches!(
            e.shadow_color(),
            Some(ShadowColor::Color(_) | ShadowColor::Current | ShadowColor::Inherit)
        );
        if has_color || e.shadow_alpha().is_some() {
            return true;
        }
    }
    false
}

/// Resolves outer drop-shadow layers in CSS order (index 0 = topmost).
pub(crate) fn resolve_outer_shadow_layers(
    preset: ShadowPreset,
    effects: Option<&ColdEffects>,
    current_color: Color,
    opacity: f32,
) -> Vec<ResolvedShadowLayer> {
    let sc = effects.and_then(ColdEffects::shadow_color);
    let sa = effects.and_then(ColdEffects::shadow_alpha);
    let mut out = Vec::new();
    match preset {
        ShadowPreset::None => {}
        ShadowPreset::Custom => {
            if let Some(e) = effects {
                let cs = e.outer_shadow_custom;
                let mut col = match sc {
                    Some(ShadowColor::Color(c)) => to_iced_color(c),
                    Some(ShadowColor::Current) => current_color,
                    _ => to_iced_color(cs.color),
                };
                if let Some(a) = sa {
                    col.a *= a;
                }
                col.a = (col.a * opacity).clamp(0.0, 1.0);
                if col.a > 0.0 {
                    out.push(ResolvedShadowLayer {
                        dx: cs.dx(),
                        dy: cs.dy(),
                        blur: cs.blur(),
                        spread: cs.spread(),
                        color: col,
                    });
                }
            }
        }
        p => {
            for &(dx, dy, blur, spread, def_a) in p.layers() {
                let mut col = resolve_shadow_layer_color(sc, sa, def_a, current_color);
                col.a = (col.a * opacity).clamp(0.0, 1.0);
                if col.a > 0.0 {
                    out.push(ResolvedShadowLayer {
                        dx,
                        dy,
                        blur,
                        spread,
                        color: col,
                    });
                }
            }
        }
    }
    out
}

/// Resolves inset box-shadow layers in CSS order (index 0 = topmost).
pub(crate) fn resolve_inset_shadow_layers(
    effects: &ColdEffects,
    current_color: Color,
    opacity: f32,
) -> Vec<ResolvedShadowLayer> {
    let Some(preset) = effects.inset_shadow() else {
        return Vec::new();
    };
    let sc = effects.inset_shadow_color();
    let sa = effects.inset_shadow_alpha();
    let mut out = Vec::new();
    match preset {
        InsetShadowPreset::None => {}
        InsetShadowPreset::Custom => {
            let cs = effects.inset_shadow_custom;
            let mut col = match sc {
                Some(ShadowColor::Color(c)) => to_iced_color(c),
                Some(ShadowColor::Current) => current_color,
                _ => to_iced_color(cs.color),
            };
            if let Some(a) = sa {
                col.a *= a;
            }
            col.a = (col.a * opacity).clamp(0.0, 1.0);
            if col.a > 0.0 {
                out.push(ResolvedShadowLayer {
                    dx: cs.dx(),
                    dy: cs.dy(),
                    blur: cs.blur(),
                    spread: cs.spread(),
                    color: col,
                });
            }
        }
        p => {
            for &(dx, dy, blur, spread, def_a) in p.layers() {
                let mut col = resolve_shadow_layer_color(sc, sa, def_a, current_color);
                col.a = (col.a * opacity).clamp(0.0, 1.0);
                if col.a > 0.0 {
                    out.push(ResolvedShadowLayer {
                        dx,
                        dy,
                        blur,
                        spread,
                        color: col,
                    });
                }
            }
        }
    }
    out
}

fn hash_shadow_layers(layers: &[ResolvedShadowLayer]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for l in layers {
        fnv1a_u64(&mut h, &f32_q(l.dx).to_le_bytes());
        fnv1a_u64(&mut h, &f32_q(l.dy).to_le_bytes());
        fnv1a_u64(&mut h, &f32_q(l.blur).to_le_bytes());
        fnv1a_u64(&mut h, &f32_q(l.spread).to_le_bytes());
        fnv1a_u64(&mut h, &f32_q(l.color.r).to_le_bytes());
        fnv1a_u64(&mut h, &f32_q(l.color.g).to_le_bytes());
        fnv1a_u64(&mut h, &f32_q(l.color.b).to_le_bytes());
        fnv1a_u64(&mut h, &f32_q(l.color.a).to_le_bytes());
    }
    h
}

/// Draws multi-layer Gaussian outer drop shadows behind `bounds` (with border-box punch-out).
pub(crate) fn draw_outer_shadows<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    radii: [f32; 4],
    layers: &[ResolvedShadowLayer],
) where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle>,
{
    if layers.is_empty() || bounds.width <= 0.0 || bounds.height <= 0.0 {
        return;
    }
    let bw = bounds.width.round().max(1.0) as u32;
    let bh = bounds.height.round().max(1.0) as u32;
    let key = ShadowCacheKey {
        is_inset: false,
        w: bw,
        h: bh,
        radii_q: [
            f32_q(radii[0]),
            f32_q(radii[1]),
            f32_q(radii[2]),
            f32_q(radii[3]),
        ],
        spec_hash: hash_shadow_layers(layers),
    };

    let (handle, pad_left, pad_top, out_w, out_h) = SHADOW_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(pos) = cache.iter().position(|e| e.key == key) {
            let last = cache.len() - 1;
            if pos != last {
                cache[pos..].rotate_left(1);
            }
            let e = &cache[last];
            return (e.handle.clone(), e.pad_left, e.pad_top, e.out_w, e.out_h);
        }

        // Compute tight padding needed for all outer shadow layers.
        let mut pad_l = 0.0f32;
        let mut pad_r = 0.0f32;
        let mut pad_t = 0.0f32;
        let mut pad_b = 0.0f32;
        for l in layers {
            let blur_pad = (l.blur * 1.5).ceil() + 2.0;
            let sp = l.spread.max(0.0);
            pad_l = pad_l.max(blur_pad + sp - l.dx);
            pad_r = pad_r.max(blur_pad + sp + l.dx);
            pad_t = pad_t.max(blur_pad + sp - l.dy);
            pad_b = pad_b.max(blur_pad + sp + l.dy);
        }
        let pl = pad_l.ceil().clamp(0.0, 160.0);
        let pr = pad_r.ceil().clamp(0.0, 160.0);
        let pt = pad_t.ceil().clamp(0.0, 160.0);
        let pb = pad_b.ceil().clamp(0.0, 160.0);

        let cw = (bw as f32 + pl + pr).ceil().max(1.0) as usize;
        let ch = (bh as f32 + pt + pb).ceil().max(1.0) as usize;
        let n = cw * ch;

        let rgba = EFFECTS_SCRATCH.with(|sc_cell| {
            let mut sc = sc_cell.borrow_mut();
            sc.accum.clear();
            sc.accum.resize(n, [0.0f32; 4]);
            sc.blur_buf.clear();
            sc.blur_buf.resize(n, 0.0);

            // Composite layers back-to-front (CSS box-shadow lists front layer first).
            for l in layers.iter().rev() {
                let sw = (bw as f32 + 2.0 * l.spread).max(0.0);
                let sh = (bh as f32 + 2.0 * l.spread).max(0.0);
                if sw <= 0.0 || sh <= 0.0 {
                    continue;
                }
                let sr = [
                    adjust_radius_for_spread(radii[0], l.spread),
                    adjust_radius_for_spread(radii[1], l.spread),
                    adjust_radius_for_spread(radii[2], l.spread),
                    adjust_radius_for_spread(radii[3], l.spread),
                ];
                let ox = pl + l.dx - l.spread;
                let oy = pt + l.dy - l.spread;

                for y in 0..ch {
                    let py = (y as f32 + 0.5) - oy;
                    let row = y * cw;
                    for x in 0..cw {
                        let px = (x as f32 + 0.5) - ox;
                        let d = rounded_rect_sdf(px, py, sw, sh, sr);
                        sc.blur_buf[row + x] = (0.5 - d).clamp(0.0, 1.0);
                    }
                }
                let EffectsScratch {
                    ref mut blur_buf,
                    ref mut blur_tmp,
                    ref mut kernel,
                    ref mut accum,
                    ..
                } = *sc;
                gaussian_blur_alpha(&mut blur_buf[..n], blur_tmp, kernel, cw, ch, l.blur * 0.5, 0.0);

                for i in 0..n {
                    let sa = (blur_buf[i] * l.color.a).clamp(0.0, 1.0);
                    if sa <= 1e-6 {
                        continue;
                    }
                    let dst = accum[i];
                    let inv = 1.0 - sa;
                    accum[i] = [
                        l.color.r * sa + dst[0] * inv,
                        l.color.g * sa + dst[1] * inv,
                        l.color.b * sa + dst[2] * inv,
                        sa + dst[3] * inv,
                    ];
                }
            }

            // Punch out element border-box interior so outer shadow never tints translucent backgrounds.
            let mut rgba = vec![0u8; n * 4];
            let bwf = bw as f32;
            let bhf = bh as f32;
            for y in 0..ch {
                let py = (y as f32 + 0.5) - pt;
                let row = y * cw;
                for x in 0..cw {
                    let px = (x as f32 + 0.5) - pl;
                    let p = sc.accum[row + x];
                    if p[3] <= 1e-5 {
                        continue;
                    }
                    let box_d = rounded_rect_sdf(px, py, bwf, bhf, radii);
                    let outside = (box_d + 0.5).clamp(0.0, 1.0);
                    let out_a = (p[3] * outside).clamp(0.0, 1.0);
                    if out_a <= 1e-5 {
                        continue;
                    }
                    let idx = (row + x) * 4;
                    rgba[idx] = ((p[0] / p[3]) * 255.0).round().clamp(0.0, 255.0) as u8;
                    rgba[idx + 1] = ((p[1] / p[3]) * 255.0).round().clamp(0.0, 255.0) as u8;
                    rgba[idx + 2] = ((p[2] / p[3]) * 255.0).round().clamp(0.0, 255.0) as u8;
                    rgba[idx + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
                }
            }
            rgba
        });

        let handle = widget_image::Handle::from_rgba(cw as u32, ch as u32, rgba);
        let out_w = cw as f32;
        let out_h = ch as f32;
        if cache.len() >= MAX_EFFECTS_CACHE_ENTRIES {
            cache.remove(0);
        }
        cache.push(CachedShadowEntry {
            key,
            handle: handle.clone(),
            pad_left: pl,
            pad_top: pt,
            out_w,
            out_h,
        });
        (handle, pl, pt, out_w, out_h)
    });

    renderer.draw_image(
        adv_image::Image::new(handle)
            .filter_method(adv_image::FilterMethod::Nearest)
            .snap(true),
        Rectangle {
            x: bounds.x.round() - pad_left,
            y: bounds.y.round() - pad_top,
            width: out_w,
            height: out_h,
        },
    );
}

/// Draws multi-layer Gaussian inset box shadows strictly clipped to `inner_bounds` (padding box).
pub(crate) fn draw_inset_shadows<Renderer>(
    renderer: &mut Renderer,
    inner_bounds: Rectangle,
    inner_radii: [f32; 4],
    layers: &[ResolvedShadowLayer],
) where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle>,
{
    if layers.is_empty() || inner_bounds.width <= 0.0 || inner_bounds.height <= 0.0 {
        return;
    }
    let bw = inner_bounds.width.round().max(1.0) as u32;
    let bh = inner_bounds.height.round().max(1.0) as u32;
    let key = ShadowCacheKey {
        is_inset: true,
        w: bw,
        h: bh,
        radii_q: [
            f32_q(inner_radii[0]),
            f32_q(inner_radii[1]),
            f32_q(inner_radii[2]),
            f32_q(inner_radii[3]),
        ],
        spec_hash: hash_shadow_layers(layers),
    };

    let handle = SHADOW_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(pos) = cache.iter().position(|e| e.key == key) {
            let last = cache.len() - 1;
            if pos != last {
                cache[pos..].rotate_left(1);
            }
            return cache[last].handle.clone();
        }

        let cw = bw as usize;
        let ch = bh as usize;
        let bwf = bw as f32;
        let bhf = bh as f32;
        let n = cw * ch;

        let rgba = EFFECTS_SCRATCH.with(|sc_cell| {
            let mut sc = sc_cell.borrow_mut();
            sc.accum.clear();
            sc.accum.resize(n, [0.0f32; 4]);

            for l in layers.iter().rev() {
                let hw = (bwf - 2.0 * l.spread).max(0.0);
                let hh = (bhf - 2.0 * l.spread).max(0.0);
                let hr = [
                    adjust_radius_for_spread(inner_radii[0], -l.spread),
                    adjust_radius_for_spread(inner_radii[1], -l.spread),
                    adjust_radius_for_spread(inner_radii[2], -l.spread),
                    adjust_radius_for_spread(inner_radii[3], -l.spread),
                ];
                // Pad blur buffer so shifted inset holes (`dx`/`dy`) extending past the opposite edge
                // stay `0.0` (hole) instead of erroneously picking up `edge_fill = 1.0`.
                let pad = ((l.blur * 1.5).ceil() + l.dx.abs().ceil() + l.dy.abs().ceil() + 2.0)
                    .clamp(2.0, 96.0) as usize;
                let pw = cw + pad * 2;
                let ph = ch + pad * 2;
                let pn = pw * ph;
                let pad_f = pad as f32;
                let ox = l.dx + l.spread;
                let oy = l.dy + l.spread;

                sc.blur_buf.clear();
                sc.blur_buf.resize(pn, 0.0);
                for y in 0..ph {
                    let py = (y as f32 - pad_f + 0.5) - oy;
                    let row = y * pw;
                    for x in 0..pw {
                        let px = (x as f32 - pad_f + 0.5) - ox;
                        let hole_cov = if hw > 0.0 && hh > 0.0 {
                            let d = rounded_rect_sdf(px, py, hw, hh, hr);
                            (0.5 - d).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        sc.blur_buf[row + x] = 1.0 - hole_cov;
                    }
                }
                let EffectsScratch {
                    ref mut blur_buf,
                    ref mut blur_tmp,
                    ref mut kernel,
                    ref mut accum,
                    ..
                } = *sc;
                // Boundary outside padded buffer is solid shadow (`1.0`).
                gaussian_blur_alpha(&mut blur_buf[..pn], blur_tmp, kernel, pw, ph, l.blur * 0.5, 1.0);

                for y in 0..ch {
                    let dst_row = y * cw;
                    let src_row = (y + pad) * pw + pad;
                    for x in 0..cw {
                        let sa = (blur_buf[src_row + x] * l.color.a).clamp(0.0, 1.0);
                        if sa <= 1e-6 {
                            continue;
                        }
                        let dst = accum[dst_row + x];
                        let inv = 1.0 - sa;
                        accum[dst_row + x] = [
                            l.color.r * sa + dst[0] * inv,
                            l.color.g * sa + dst[1] * inv,
                            l.color.b * sa + dst[2] * inv,
                            sa + dst[3] * inv,
                        ];
                    }
                }
            }

            let mut rgba = vec![0u8; n * 4];
            for y in 0..ch {
                let py = y as f32 + 0.5;
                let row = y * cw;
                for x in 0..cw {
                    let px = x as f32 + 0.5;
                    let p = sc.accum[row + x];
                    if p[3] <= 1e-5 {
                        continue;
                    }
                    let clip_d = rounded_rect_sdf(px, py, bwf, bhf, inner_radii);
                    let inside = (0.5 - clip_d).clamp(0.0, 1.0);
                    let out_a = (p[3] * inside).clamp(0.0, 1.0);
                    if out_a <= 1e-5 {
                        continue;
                    }
                    let idx = (row + x) * 4;
                    rgba[idx] = ((p[0] / p[3]) * 255.0).round().clamp(0.0, 255.0) as u8;
                    rgba[idx + 1] = ((p[1] / p[3]) * 255.0).round().clamp(0.0, 255.0) as u8;
                    rgba[idx + 2] = ((p[2] / p[3]) * 255.0).round().clamp(0.0, 255.0) as u8;
                    rgba[idx + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
                }
            }
            rgba
        });

        let handle = widget_image::Handle::from_rgba(bw, bh, rgba);
        if cache.len() >= MAX_EFFECTS_CACHE_ENTRIES {
            cache.remove(0);
        }
        cache.push(CachedShadowEntry {
            key,
            handle: handle.clone(),
            pad_left: 0.0,
            pad_top: 0.0,
            out_w: bwf,
            out_h: bhf,
        });
        handle
    });

    renderer.draw_image(
        adv_image::Image::new(handle)
            .filter_method(adv_image::FilterMethod::Nearest)
            .snap(true),
        Rectangle {
            x: inner_bounds.x.round(),
            y: inner_bounds.y.round(),
            width: bw as f32,
            height: bh as f32,
        },
    );
}

/// Draws an inset ring (`inset-ring-*` or `ring-* ring-inset`) strictly inside `inner_bounds`.
pub(crate) fn draw_inset_ring<Renderer>(
    renderer: &mut Renderer,
    inner_bounds: Rectangle,
    inner_radii: [f32; 4],
    width: f32,
    color: Color,
) where
    Renderer: iced::advanced::Renderer,
{
    if width <= 0.0 || color.a <= 0.0 || inner_bounds.width <= 0.0 || inner_bounds.height <= 0.0 {
        return;
    }
    renderer.fill_quad(
        renderer::Quad {
            bounds: inner_bounds,
            border: Border {
                color,
                width,
                radius: corners_to_radius(inner_radii),
            },
            shadow: Shadow::default(),
        },
        Background::Color(Color::TRANSPARENT),
    );
}

// ============================================================================
// 3. Multi-Layer Text Shadow Helper (`#107`)
// ============================================================================

/// Resolves `text-shadow-*` layers for `ExtendedText::draw`.
pub(crate) fn resolve_text_shadow_layers(
    effects: &ColdEffects,
    current_color: Color,
    opacity: f32,
) -> Vec<(f32, f32, f32, Color)> {
    let Some(preset) = effects.text_shadow() else {
        return Vec::new();
    };
    let sc = effects.text_shadow_color();
    let sa = effects.text_shadow_alpha();
    let mut out = Vec::new();
    match preset {
        TextShadowPreset::None => {}
        TextShadowPreset::Custom => {
            let cs = effects.text_shadow_custom;
            let mut col = match sc {
                Some(ShadowColor::Color(c)) => to_iced_color(c),
                Some(ShadowColor::Current) => current_color,
                _ => to_iced_color(cs.color),
            };
            if let Some(a) = sa {
                col.a *= a;
            }
            col.a = (col.a * opacity).clamp(0.0, 1.0);
            if col.a > 0.0 {
                out.push((cs.dx(), cs.dy(), cs.blur(), col));
            }
        }
        p => {
            for &(dx, dy, blur, def_a) in p.layers() {
                let mut col = resolve_shadow_layer_color(sc, sa, def_a, current_color);
                col.a = (col.a * opacity).clamp(0.0, 1.0);
                if col.a > 0.0 {
                    out.push((dx, dy, blur, col));
                }
            }
        }
    }
    out
}

#[cfg(feature = "tiny-skia")]
fn hash_text_shadow_layers(layers: &[(f32, f32, f32, Color)]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &(dx, dy, blur, color) in layers {
        fnv1a_u64(&mut h, &f32_q(dx).to_le_bytes());
        fnv1a_u64(&mut h, &f32_q(dy).to_le_bytes());
        fnv1a_u64(&mut h, &f32_q(blur).to_le_bytes());
        fnv1a_u64(&mut h, &f32_q(color.r).to_le_bytes());
        fnv1a_u64(&mut h, &f32_q(color.g).to_le_bytes());
        fnv1a_u64(&mut h, &f32_q(color.b).to_le_bytes());
        fnv1a_u64(&mut h, &f32_q(color.a).to_le_bytes());
    }
    h
}

/// Draws text-shadow layers behind a shaped `Paragraph`.
/// On `tiny-skia`, renders the paragraph ONCE into a reused scratch pixmap and runs exact separable
/// 2D Gaussian blur (`sigma = blur * 0.5`) per layer with a 64-entry LRU cache (0 allocs on cache hit).
/// On non-`tiny-skia` renderers (`wgpu`), degrades gracefully to a 5x5 alpha-calibrated Gaussian tap grid.
pub(crate) fn draw_paragraph_text_shadow<Renderer>(
    renderer: &mut Renderer,
    para: &Renderer::Paragraph,
    pos: Point,
    clip: Rectangle,
    text_hash: u64,
    layers: &[(f32, f32, f32, Color)],
) where
    Renderer: adv_text::Renderer + 'static,
    Renderer::Paragraph: 'static,
{
    if layers.is_empty() {
        return;
    }

    #[cfg(feature = "tiny-skia")]
    {
        use iced::advanced::text::Paragraph as _;
        use iced::advanced::text::Renderer as TextRenderer;

        let any_blurred = layers.iter().any(|&(_, _, blur, c)| c.a > 1e-4 && blur > 0.35);
        if any_blurred {
            if let (Some(skia), Some(skia_para)) = (
                downcast_skia_mut(renderer),
                (para as &dyn Any).downcast_ref::<iced_graphics::text::Paragraph>(),
            ) {
                let min_b = skia_para.min_bounds();
                if min_b.width > 0.0 && min_b.height > 0.0 {
                    let tl_x = match skia_para.horizontal_alignment() {
                        iced::alignment::Horizontal::Left => pos.x,
                        iced::alignment::Horizontal::Center => pos.x - min_b.width * 0.5,
                        iced::alignment::Horizontal::Right => pos.x - min_b.width,
                    };
                    let tl_y = match skia_para.vertical_alignment() {
                        iced::alignment::Vertical::Top => pos.y,
                        iced::alignment::Vertical::Center => pos.y - min_b.height * 0.5,
                        iced::alignment::Vertical::Bottom => pos.y - min_b.height,
                    };

                    let mut pad_l = 2.0f32;
                    let mut pad_r = 2.0f32;
                    let mut pad_t = 2.0f32;
                    let mut pad_b = 2.0f32;
                    for &(dx, dy, blur, c) in layers {
                        if c.a <= 1e-4 {
                            continue;
                        }
                        let bp = (blur * 1.5).ceil() + 2.0;
                        pad_l = pad_l.max(bp - dx);
                        pad_r = pad_r.max(bp + dx);
                        pad_t = pad_t.max(bp - dy);
                        pad_b = pad_b.max(bp + dy);
                    }
                    let pl = pad_l.ceil().clamp(2.0, 64.0);
                    let pr = pad_r.ceil().clamp(2.0, 64.0);
                    let pt = pad_t.ceil().clamp(2.0, 64.0);
                    let pb = pad_b.ceil().clamp(2.0, 64.0);

                    let ox = (tl_x - pl).floor();
                    let oy = (tl_y - pt).floor();
                    let rel_x = pos.x - ox;
                    let rel_y = pos.y - oy;
                    let frac_x = tl_x - tl_x.floor();
                    let frac_y = tl_y - tl_y.floor();

                    let key = TextShadowCacheKey {
                        text_hash,
                        w_q: f32_q(min_b.width),
                        h_q: f32_q(min_b.height),
                        frac_x_q: f32_q(frac_x),
                        frac_y_q: f32_q(frac_y),
                        spec_hash: hash_text_shadow_layers(layers),
                    };

                    let default_font = skia.default_font();
                    let default_size = skia.default_size();

                    let cached = TEXT_SHADOW_CACHE.with(|cache| {
                        let mut cache = cache.borrow_mut();
                        if let Some(pos_idx) = cache.iter().position(|e| e.key == key) {
                            let last = cache.len() - 1;
                            if pos_idx != last {
                                cache[pos_idx..].rotate_left(1);
                            }
                            let e = &cache[last];
                            return Some((e.handle.clone(), e.pad_left, e.pad_top, e.out_w, e.out_h));
                        }

                        let cw = (min_b.width + pl + pr + 2.0).ceil().clamp(1.0, 2048.0) as usize;
                        let ch = (min_b.height + pt + pb + 2.0).ceil().clamp(1.0, 1024.0) as usize;
                        let n = cw * ch;

                        // Render the shaped paragraph ONCE in solid white into reused scratch pixmap.
                        let mut tmp_renderer =
                            iced_tiny_skia::Renderer::new(default_font, default_size);
                        let local_clip = Rectangle {
                            x: 0.0,
                            y: 0.0,
                            width: cw as f32,
                            height: ch as f32,
                        };
                        tmp_renderer.fill_paragraph(
                            skia_para,
                            Point::new(rel_x, rel_y),
                            Color::WHITE,
                            local_clip,
                        );

                        let rgba = EFFECTS_SCRATCH.with(|sc_cell| {
                            let mut sc = sc_cell.borrow_mut();
                            let mut clip_mask = sc.take_clip_mask(cw as u32, ch as u32)?;
                            let Some(pm_slice) = sc.borrow_pixmap_bytes(cw as u32, ch as u32) else {
                                sc.recycle_clip_mask(clip_mask);
                                return None;
                            };
                            let Some(mut pm) =
                                tiny_skia::PixmapMut::from_bytes(pm_slice, cw as u32, ch as u32)
                            else {
                                sc.recycle_clip_mask(clip_mask);
                                return None;
                            };
                            let vp = iced_graphics::Viewport::with_physical_size(
                                iced::Size::new(cw as u32, ch as u32),
                                1.0,
                            );
                            tmp_renderer.draw(
                                &mut pm,
                                &mut clip_mask,
                                &vp,
                                &[local_clip],
                                Color::TRANSPARENT,
                                &[] as &[&str],
                            );
                            sc.recycle_clip_mask(clip_mask);

                            sc.glyph_alpha.clear();
                            sc.glyph_alpha.resize(n, 0.0);
                            for i in 0..n {
                                sc.glyph_alpha[i] = f32::from(sc.pm_bytes[i * 4 + 3]) / 255.0;
                            }
                            sc.accum.clear();
                            sc.accum.resize(n, [0.0f32; 4]);
                            sc.blur_buf.clear();
                            sc.blur_buf.resize(n, 0.0);

                            let EffectsScratch {
                                ref glyph_alpha,
                                ref mut blur_buf,
                                ref mut blur_tmp,
                                ref mut kernel,
                                ref mut accum,
                                ..
                            } = *sc;

                            for &(dx, dy, blur, color) in layers.iter().rev() {
                                if color.a <= 1e-4 {
                                    continue;
                                }
                                let idx_dx = dx.round() as isize;
                                let idx_dy = dy.round() as isize;
                                blur_buf[..n].fill(0.0);
                                for y in 0..ch {
                                    let sy = (y as isize) - idx_dy;
                                    if sy < 0 || sy >= (ch as isize) {
                                        continue;
                                    }
                                    let srow = (sy as usize) * cw;
                                    let drow = y * cw;
                                    for x in 0..cw {
                                        let sx = (x as isize) - idx_dx;
                                        if sx >= 0 && sx < (cw as isize) {
                                            blur_buf[drow + x] = glyph_alpha[srow + sx as usize];
                                        }
                                    }
                                }
                                if blur > 0.35 {
                                    gaussian_blur_alpha(
                                        &mut blur_buf[..n],
                                        blur_tmp,
                                        kernel,
                                        cw,
                                        ch,
                                        blur * 0.5,
                                        0.0,
                                    );
                                }
                                for i in 0..n {
                                    let sa = (blur_buf[i] * color.a).clamp(0.0, 1.0);
                                    if sa <= 1e-6 {
                                        continue;
                                    }
                                    let dst = accum[i];
                                    let inv = 1.0 - sa;
                                    accum[i] = [
                                        color.r * sa + dst[0] * inv,
                                        color.g * sa + dst[1] * inv,
                                        color.b * sa + dst[2] * inv,
                                        sa + dst[3] * inv,
                                    ];
                                }
                            }

                            let mut rgba = vec![0u8; n * 4];
                            for (i, &p) in accum.iter().enumerate().take(n) {
                                if p[3] <= 1e-5 {
                                    continue;
                                }
                                let idx = i * 4;
                                rgba[idx] = ((p[0] / p[3]) * 255.0).round().clamp(0.0, 255.0) as u8;
                                rgba[idx + 1] = ((p[1] / p[3]) * 255.0).round().clamp(0.0, 255.0) as u8;
                                rgba[idx + 2] = ((p[2] / p[3]) * 255.0).round().clamp(0.0, 255.0) as u8;
                                rgba[idx + 3] = (p[3] * 255.0).round().clamp(0.0, 255.0) as u8;
                            }
                            Some(rgba)
                        })?;

                        let handle = widget_image::Handle::from_rgba(cw as u32, ch as u32, rgba);
                        let out_w = cw as f32;
                        let out_h = ch as f32;
                        if cache.len() >= MAX_EFFECTS_CACHE_ENTRIES {
                            cache.remove(0);
                        }
                        cache.push(CachedTextShadowEntry {
                            key,
                            handle: handle.clone(),
                            pad_left: pl,
                            pad_top: pt,
                            out_w,
                            out_h,
                        });
                        Some((handle, pl, pt, out_w, out_h))
                    });

                    if let Some((handle, pad_left, pad_top, out_w, out_h)) = cached {
                        let draw_x = (tl_x - pad_left).floor();
                        let draw_y = (tl_y - pad_top).floor();
                        adv_image::Renderer::draw_image(
                            skia,
                            adv_image::Image::new(handle)
                                .filter_method(adv_image::FilterMethod::Nearest)
                                .snap(true),
                            Rectangle {
                                x: draw_x,
                                y: draw_y,
                                width: out_w,
                                height: out_h,
                            },
                        );
                        return;
                    }
                }
            }
        }
    }

    let _ = text_hash;
    // Direct draw for sharp (`blur <= 0.35`) layers or non-`tiny-skia` (`wgpu`) 5x5 Gaussian tap fallback.
    for &(dx, dy, blur, color) in layers.iter().rev() {
        if color.a <= 1e-4 {
            continue;
        }
        if blur <= 0.35 {
            renderer.fill_paragraph(para, Point::new(pos.x + dx, pos.y + dy), color, clip);
            continue;
        }

        // 5x5 separable Gaussian tap grid scaled by `sigma = blur * 0.5`.
        // Per-tap alpha `1 - (1 - a)^w` guarantees overlapping interior taps sum to exact `color.a`!
        let sigma = (blur * 0.5).clamp(0.4, 10.0);
        let step = (sigma * 0.72).max(0.5);
        const W1D: [f32; 5] = [0.061_36, 0.244_77, 0.387_74, 0.244_77, 0.061_36];
        let one_minus_a = (1.0 - color.a).clamp(1e-4, 1.0);
        for (iy, &wy) in W1D.iter().enumerate() {
            let oy = ((iy as f32) - 2.0) * step;
            for (ix, &wx) in W1D.iter().enumerate() {
                let ox = ((ix as f32) - 2.0) * step;
                let w = wx * wy;
                let tap_a = (1.0 - one_minus_a.powf(w)).clamp(0.0, 1.0);
                if tap_a <= 1e-4 {
                    continue;
                }
                renderer.fill_paragraph(
                    para,
                    Point::new(pos.x + dx + ox, pos.y + dy + oy),
                    Color { a: tap_a, ..color },
                    clip,
                );
            }
        }
    }
}

// ============================================================================
// 4. Exact CSS Masking Level 1 Analytical Mask Field (`#111..#119`)
// ============================================================================

#[cfg(feature = "tiny-skia")]
#[inline]
fn iss_color_f32(c: IssColor) -> [f32; 4] {
    [
        f32::from(c.r) / 255.0,
        f32::from(c.g) / 255.0,
        f32::from(c.b) / 255.0,
        f32::from(c.a) / 255.0,
    ]
}

#[cfg(feature = "tiny-skia")]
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

#[cfg(feature = "tiny-skia")]
#[inline]
fn composite_mask(op: MaskComposite, top: f32, bottom: f32) -> f32 {
    match op {
        MaskComposite::Add => (top + bottom * (1.0 - top)).clamp(0.0, 1.0),
        MaskComposite::Subtract => (top * (1.0 - bottom)).clamp(0.0, 1.0),
        MaskComposite::Intersect => (top * bottom).clamp(0.0, 1.0),
        MaskComposite::Exclude => (top * (1.0 - bottom) + bottom * (1.0 - top)).clamp(0.0, 1.0),
    }
}

#[cfg(feature = "tiny-skia")]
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
#[cfg(feature = "tiny-skia")]
#[allow(clippy::too_many_arguments)]
fn eval_mask_field(
    effects: &ColdEffects,
    bounds: Rectangle,
    border_widths: [f32; 4],
    border_radius: [f32; 4],
    user_pad: Padding,
    origin_x: f32,
    origin_y: f32,
    out_w: usize,
    out_h: usize,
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
    let pad_radii = [
        (border_radius[0] - bt.max(bl)).max(0.0),
        (border_radius[1] - bt.max(br)).max(0.0),
        (border_radius[2] - bb.max(br)).max(0.0),
        (border_radius[3] - bb.max(bl)).max(0.0),
    ];
    let content_radii = [
        (border_radius[0] - (bt + user_pad.top).max(bl + user_pad.left)).max(0.0),
        (border_radius[1] - (bt + user_pad.top).max(br + user_pad.right)).max(0.0),
        (border_radius[2] - (bb + user_pad.bottom).max(br + user_pad.right)).max(0.0),
        (border_radius[3] - (bb + user_pad.bottom).max(bl + user_pad.left)).max(0.0),
    ];

    let clip_mode = effects.mask_clip().unwrap_or(MaskClip::Border);
    let clip_box: Option<(Rectangle, [f32; 4])> = match clip_mode {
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

    let mode = effects.mask_mode().unwrap_or(MaskMode::MatchSource);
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

    for py in 0..out_h {
        let page_y = origin_y + (py as f32) + 0.5;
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
            let page_x = origin_x + (px as f32) + 0.5;

            let clip_cov = if let Some((cr, cr_radii)) = clip_box {
                if page_x < cr.x
                    || page_x > cr.x + cr.width
                    || page_y < cr.y
                    || page_y > cr.y + cr.height
                {
                    field[row + px] = 0.0;
                    continue;
                }
                if cr_radii.iter().any(|&r| r > 0.0) {
                    let d = rounded_rect_sdf(
                        page_x - cr.x,
                        page_y - cr.y,
                        cr.width,
                        cr.height,
                        cr_radii,
                    );
                    let cov = (0.5 - d).clamp(0.0, 1.0);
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

// ============================================================================
// 5. Safe Offscreen Subtree Compositor (Opacity, Mask, Mix-Blend-Mode)
// ============================================================================

#[cfg(feature = "tiny-skia")]
struct BackdropFrame {
    pixmap: tiny_skia::Pixmap,
    origin_x: i32,
    origin_y: i32,
    width: u32,
    height: u32,
    default_font: iced::Font,
    default_size: iced::Pixels,
}

#[cfg(feature = "tiny-skia")]
thread_local! {
    static BACKDROP_STACK: RefCell<Vec<BackdropFrame>> = const { RefCell::new(Vec::new()) };
}

/// Returns `true` if a `mix-blend-mode` backdrop capture group is currently active on this thread.
#[inline]
pub(crate) fn has_active_backdrop() -> bool {
    #[cfg(feature = "tiny-skia")]
    {
        BACKDROP_STACK.with(|s| !s.borrow().is_empty())
    }
    #[cfg(not(feature = "tiny-skia"))]
    {
        false
    }
}

/// Downcasts a generic Iced `&mut Renderer` to `&mut iced_tiny_skia::Renderer` using 100% safe `Any`.
#[cfg(feature = "tiny-skia")]
pub(crate) fn downcast_skia_mut<Renderer: 'static>(
    renderer: &mut Renderer,
) -> Option<&mut iced_tiny_skia::Renderer> {
    if std::any::TypeId::of::<Renderer>() == std::any::TypeId::of::<iced_tiny_skia::Renderer>() {
        return (renderer as &mut dyn Any).downcast_mut::<iced_tiny_skia::Renderer>();
    }
    #[cfg(feature = "wgpu")]
    if std::any::TypeId::of::<Renderer>() == std::any::TypeId::of::<iced::Renderer>() {
        if let Some(iced::Renderer::Secondary(skia)) =
            (renderer as &mut dyn Any).downcast_mut::<iced::Renderer>()
        {
            return Some(skia);
        }
    }
    None
}

/// Converts premultiplied BGRA bytes from `tiny_skia::Pixmap` to straight RGBA bytes.
#[cfg(feature = "tiny-skia")]
fn bgra_premul_to_rgba_straight(
    src: &[u8],
    mask: Option<&[f32]>,
    opacity: f32,
) -> Vec<u8> {
    let px_count = src.len() / 4;
    let mut out = vec![0u8; src.len()];
    for i in 0..px_count {
        let base = i * 4;
        let a = src[base + 3];
        if a == 0 {
            continue;
        }
        let m = mask.map_or(1.0, |f| f[i]) * opacity;
        if m <= 1e-5 {
            continue;
        }
        let (r, g, b) = if a == 255 {
            (src[base + 2], src[base + 1], src[base])
        } else {
            let af = f32::from(a) / 255.0;
            (
                (f32::from(src[base + 2]) / af).round().clamp(0.0, 255.0) as u8,
                (f32::from(src[base + 1]) / af).round().clamp(0.0, 255.0) as u8,
                (f32::from(src[base]) / af).round().clamp(0.0, 255.0) as u8,
            )
        };
        let out_a = ((f32::from(a) * m).round().clamp(0.0, 255.0)) as u8;
        if out_a == 0 {
            continue;
        }
        out[base] = r;
        out[base + 1] = g;
        out[base + 2] = b;
        out[base + 3] = out_a;
    }
    out
}

/// Composites `src_data` premul-BGRA bytes onto `dst` premul-BGRA pixmap using `mode` over `[x0..x1, y0..y1]`.
#[cfg(feature = "tiny-skia")]
#[allow(clippy::too_many_arguments)]
fn blend_pixmap_region(
    dst: &mut tiny_skia::Pixmap,
    src_data: &[u8],
    mode: MixBlendMode,
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
) {
    let w = dst.width() as usize;
    let dst_data = dst.data_mut();
    for y in y0..y1 {
        let row = y * w;
        for x in x0..x1 {
            let i = (row + x) * 4;
            let sa_u8 = src_data[i + 3];
            if sa_u8 == 0 {
                continue;
            }
            let sa = f32::from(sa_u8) / 255.0;
            let (sr, sg, sb) = if sa_u8 == 255 {
                (
                    f32::from(src_data[i + 2]) / 255.0,
                    f32::from(src_data[i + 1]) / 255.0,
                    f32::from(src_data[i]) / 255.0,
                )
            } else {
                let inv = 1.0 / f32::from(sa_u8);
                (
                    (f32::from(src_data[i + 2]) * inv).clamp(0.0, 1.0),
                    (f32::from(src_data[i + 1]) * inv).clamp(0.0, 1.0),
                    (f32::from(src_data[i]) * inv).clamp(0.0, 1.0),
                )
            };

            let da_u8 = dst_data[i + 3];
            let (dr, dg, db, da) = if da_u8 == 0 {
                (0.0, 0.0, 0.0, 0.0)
            } else if da_u8 == 255 {
                (
                    f32::from(dst_data[i + 2]) / 255.0,
                    f32::from(dst_data[i + 1]) / 255.0,
                    f32::from(dst_data[i]) / 255.0,
                    1.0,
                )
            } else {
                let inv = 1.0 / f32::from(da_u8);
                (
                    (f32::from(dst_data[i + 2]) * inv).clamp(0.0, 1.0),
                    (f32::from(dst_data[i + 1]) * inv).clamp(0.0, 1.0),
                    (f32::from(dst_data[i]) * inv).clamp(0.0, 1.0),
                    f32::from(da_u8) / 255.0,
                )
            };

            let out = blend_rgba(mode, [dr, dg, db, da], [sr, sg, sb, sa]);
            let oa = out[3];
            dst_data[i] = (out[2] * oa * 255.0).round().clamp(0.0, 255.0) as u8;
            dst_data[i + 1] = (out[1] * oa * 255.0).round().clamp(0.0, 255.0) as u8;
            dst_data[i + 2] = (out[0] * oa * 255.0).round().clamp(0.0, 255.0) as u8;
            dst_data[i + 3] = (oa * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// Renders an entire widget subtree into an offscreen surface, applies group `opacity` and/or CSS `mask-*`,
/// and draws the composited RGBA layer back onto `renderer` in ONE `draw_image` call.
///
/// Returns `true` if compositing succeeded via software offscreen rendering; `false` if the renderer
/// is not `tiny-skia` (caller falls back gracefully).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_subtree_with_opacity_and_mask<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    border_widths: [f32; 4],
    border_radius: [f32; 4],
    user_pad: Padding,
    opacity: f32,
    effects: Option<&ColdEffects>,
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
            let Some(skia) = downcast_skia_mut(renderer) else {
                return false;
            };
            (skia.default_font(), skia.default_size())
        };

        // Expand capture rect slightly if outer shadows or outlines/rings exist around `bounds`,
        // clamped to the active viewport.
        let pad = 64.0f32;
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

        // Swap in a fresh offscreen `iced_tiny_skia::Renderer` (100% safe, zero `unsafe`).
        let mut offscreen = iced_tiny_skia::Renderer::new(default_font, default_size);
        {
            let skia = downcast_skia_mut(renderer).expect("checked tiny-skia");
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

        // Swap parent renderer back before rasterizing `offscreen` using reused thread-local scratch.
        {
            let skia = downcast_skia_mut(renderer).expect("checked tiny-skia");
            std::mem::swap(skia, &mut offscreen);
        }

        let rgba = EFFECTS_SCRATCH.with(|sc_cell| {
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

            let has_mask = effects.is_some_and(ColdEffects::has_active_mask);
            let EffectsScratch {
                ref pm_bytes,
                ref mut mask_field,
                ..
            } = *sc;
            let mask_slice = if has_mask {
                eval_mask_field(
                    effects.expect("checked"),
                    bounds,
                    border_widths,
                    border_radius,
                    user_pad,
                    x0,
                    y0,
                    cap_w as usize,
                    cap_h as usize,
                    mask_field,
                );
                Some(&mask_field[..(cap_w as usize) * (cap_h as usize)])
            } else {
                None
            };
            Some(bgra_premul_to_rgba_straight(
                &pm_bytes[..byte_len],
                mask_slice,
                opacity,
            ))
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
            opacity,
            effects,
            viewport,
            draw_fn,
        );
        false
    }
}

/// Evaluates the combined mask field into `field` (shared with `filters.rs` when `filter` + `mask` combine).
#[cfg(feature = "tiny-skia")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn eval_mask_field_into(
    effects: &ColdEffects,
    bounds: Rectangle,
    border_widths: [f32; 4],
    border_radius: [f32; 4],
    user_pad: Padding,
    origin_x: f32,
    origin_y: f32,
    out_w: usize,
    out_h: usize,
    field: &mut Vec<f32>,
) {
    eval_mask_field(
        effects,
        bounds,
        border_widths,
        border_radius,
        user_pad,
        origin_x,
        origin_y,
        out_w,
        out_h,
        field,
    );
}

/// Flushes pending primitives in the active backdrop group renderer onto the top backdrop pixmap
/// (reusing thread-local scratch buffers), swaps in a fresh empty group renderer for subsequent
/// primitives, and returns `true` if a backdrop was flushed.
#[cfg(feature = "tiny-skia")]
pub(crate) fn flush_active_backdrop<Renderer: 'static>(renderer: &mut Renderer) -> bool {
    if !has_active_backdrop() || downcast_skia_mut(renderer).is_none() {
        return false;
    }
    let (full_w, full_h, default_font, default_size) = BACKDROP_STACK.with(|s| {
        let stack = s.borrow();
        let top = stack.last().expect("active backdrop");
        (
            top.pixmap.width(),
            top.pixmap.height(),
            top.default_font,
            top.default_size,
        )
    });

    let mut prior_skia = iced_tiny_skia::Renderer::new(default_font, default_size);
    {
        let skia = downcast_skia_mut(renderer).expect("checked tiny-skia");
        std::mem::swap(skia, &mut prior_skia);
    }

    EFFECTS_SCRATCH.with(|sc_cell| {
        let mut sc = sc_cell.borrow_mut();
        if let Some(mut clip_mask) = sc.take_clip_mask(full_w, full_h) {
            if let Some(byte_len) = (full_w as usize)
                .checked_mul(full_h as usize)
                .and_then(|n| n.checked_mul(4))
            {
                if let Some(pm_slice) = sc.borrow_pixmap_bytes(full_w, full_h) {
                    if let Some(mut prior_pm) =
                        tiny_skia::PixmapMut::from_bytes(pm_slice, full_w, full_h)
                    {
                        let vp = iced_graphics::Viewport::with_physical_size(
                            iced::Size::new(full_w, full_h),
                            1.0,
                        );
                        let damage = Rectangle {
                            x: 0.0,
                            y: 0.0,
                            width: full_w as f32,
                            height: full_h as f32,
                        };
                        prior_skia.draw(
                            &mut prior_pm,
                            &mut clip_mask,
                            &vp,
                            &[damage],
                            Color::TRANSPARENT,
                            &[] as &[&str],
                        );
                        BACKDROP_STACK.with(|s| {
                            let mut stack = s.borrow_mut();
                            let top = stack.last_mut().expect("active backdrop");
                            let x0 = top.origin_x.max(0) as usize;
                            let y0 = top.origin_y.max(0) as usize;
                            let x1 = (x0 + top.width as usize).min(full_w as usize);
                            let y1 = (y0 + top.height as usize).min(full_h as usize);
                            blend_pixmap_region(
                                &mut top.pixmap,
                                &sc.pm_bytes[..byte_len],
                                MixBlendMode::Normal,
                                x0,
                                y0,
                                x1,
                                y1,
                            );
                        });
                    }
                }
            }
            sc.recycle_clip_mask(clip_mask);
        }
    });
    true
}

/// Provides read-only access to the active backdrop pixmap and its root bounds `(origin_x, origin_y, width, height)`.
#[cfg(feature = "tiny-skia")]
pub(crate) fn with_active_backdrop<R>(
    f: impl FnOnce(&tiny_skia::Pixmap, i32, i32, u32, u32) -> R,
) -> Option<R> {
    BACKDROP_STACK.with(|s| {
        let stack = s.borrow();
        let top = stack.last()?;
        Some(f(
            &top.pixmap,
            top.origin_x,
            top.origin_y,
            top.width,
            top.height,
        ))
    })
}

/// Runs a `mix-blend-mode` / `backdrop-filter` capture group over `bounds` with optional rounded-rect clip.
pub(crate) fn run_backdrop_group_clipped<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    clip_radii: Option<[f32; 4]>,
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
            let Some(skia) = downcast_skia_mut(renderer) else {
                return false;
            };
            (skia.default_font(), skia.default_size())
        };

        let full_w = (bounds.x + bounds.width + 64.0)
            .ceil()
            .min((viewport.x + viewport.width).ceil())
            .max(1.0) as u32;
        let full_h = (bounds.y + bounds.height + 64.0)
            .ceil()
            .min((viewport.y + viewport.height).ceil())
            .max(1.0) as u32;

        let Some(backdrop) =
            EFFECTS_SCRATCH.with(|sc| sc.borrow_mut().acquire_backdrop_pixmap(full_w, full_h))
        else {
            return false;
        };

        let ox = bounds.x.round().max(0.0) as i32;
        let oy = bounds.y.round().max(0.0) as i32;
        let cw = ((bounds.x + bounds.width).round().min(full_w as f32) - (ox as f32)).max(1.0) as u32;
        let ch = ((bounds.y + bounds.height).round().min(full_h as f32) - (oy as f32)).max(1.0) as u32;

        BACKDROP_STACK.with(|s| {
            s.borrow_mut().push(BackdropFrame {
                pixmap: backdrop,
                origin_x: ox,
                origin_y: oy,
                width: cw,
                height: ch,
                default_font,
                default_size,
            });
        });

        let mut group_skia = iced_tiny_skia::Renderer::new(default_font, default_size);
        {
            let skia = downcast_skia_mut(renderer).expect("checked tiny-skia");
            std::mem::swap(skia, &mut group_skia);
        }

        draw_fn(renderer, viewport);

        {
            let skia = downcast_skia_mut(renderer).expect("checked tiny-skia");
            std::mem::swap(skia, &mut group_skia);
        }

        let mut frame = BACKDROP_STACK.with(|s| s.borrow_mut().pop().expect("balanced backdrop"));

        let x0 = frame.origin_x.max(0) as usize;
        let y0 = frame.origin_y.max(0) as usize;
        let x1 = (x0 + frame.width as usize).min(full_w as usize);
        let y1 = (y0 + frame.height as usize).min(full_h as usize);
        let out_w = x1.saturating_sub(x0);
        let out_h = y1.saturating_sub(y0);

        let rgba_opt = EFFECTS_SCRATCH.with(|sc_cell| {
            let mut sc = sc_cell.borrow_mut();

            if let Some(mut clip_mask) = sc.take_clip_mask(full_w, full_h) {
                if let Some(byte_len) = (full_w as usize)
                    .checked_mul(full_h as usize)
                    .and_then(|n| n.checked_mul(4))
                {
                    if let Some(pm_slice) = sc.borrow_pixmap_bytes(full_w, full_h) {
                        if let Some(mut tail_pm) =
                            tiny_skia::PixmapMut::from_bytes(pm_slice, full_w, full_h)
                        {
                            let vp = iced_graphics::Viewport::with_physical_size(
                                iced::Size::new(full_w, full_h),
                                1.0,
                            );
                            let damage = Rectangle {
                                x: 0.0,
                                y: 0.0,
                                width: full_w as f32,
                                height: full_h as f32,
                            };
                            group_skia.draw(
                                &mut tail_pm,
                                &mut clip_mask,
                                &vp,
                                &[damage],
                                Color::TRANSPARENT,
                                &[] as &[&str],
                            );
                            blend_pixmap_region(
                                &mut frame.pixmap,
                                &sc.pm_bytes[..byte_len],
                                MixBlendMode::Normal,
                                x0,
                                y0,
                                x1,
                                y1,
                            );
                        }
                    }
                }
                sc.recycle_clip_mask(clip_mask);
            }

            let rgba = if out_w > 0 && out_h > 0 {
                let src = frame.pixmap.data();
                let stride = full_w as usize;
                let crop_len = out_w * out_h * 4;
                if sc.crop_bgra.len() < crop_len {
                    sc.crop_bgra.resize(crop_len, 0);
                }
                for row_i in 0..out_h {
                    let s_off = ((y0 + row_i) * stride + x0) * 4;
                    let d_off = row_i * out_w * 4;
                    sc.crop_bgra[d_off..d_off + out_w * 4]
                        .copy_from_slice(&src[s_off..s_off + out_w * 4]);
                }
                let mut out = bgra_premul_to_rgba_straight(&sc.crop_bgra[..crop_len], None, 1.0);
                if let Some(radii) = clip_radii {
                    if radii.iter().any(|&r| r > 0.0) {
                        for py in 0..out_h {
                            let ly = (y0 as f32 + py as f32 + 0.5) - bounds.y;
                            for px in 0..out_w {
                                let lx = (x0 as f32 + px as f32 + 0.5) - bounds.x;
                                let d = rounded_rect_sdf(lx, ly, bounds.width, bounds.height, radii);
                                let cov = (0.5 - d).clamp(0.0, 1.0);
                                if cov < 0.999 {
                                    let idx = (py * out_w + px) * 4 + 3;
                                    let max_a = (cov * 255.0).round().clamp(0.0, 255.0) as u8;
                                    out[idx] = out[idx].min(max_a);
                                }
                            }
                        }
                    }
                }
                Some(out)
            } else {
                None
            };

            sc.recycle_backdrop_pixmap(frame.pixmap);
            rgba
        });

        if let Some(rgba) = rgba_opt {
            let handle = widget_image::Handle::from_rgba(out_w as u32, out_h as u32, rgba);
            renderer.draw_image(
                adv_image::Image::new(handle)
                    .filter_method(adv_image::FilterMethod::Nearest)
                    .snap(true),
                Rectangle {
                    x: x0 as f32,
                    y: y0 as f32,
                    width: out_w as f32,
                    height: out_h as f32,
                },
            );
        }
        true
    }
    #[cfg(not(feature = "tiny-skia"))]
    {
        let _ = (renderer, bounds, clip_radii, viewport, draw_fn);
        false
    }
}

/// Flushes pending primitives into the active backdrop, renders the blended element into an
/// isolated offscreen pixmap, and blends it onto the active backdrop with exact CSS `mix-blend-mode`.
pub(crate) fn draw_with_mix_blend<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    mode: MixBlendMode,
    viewport: &Rectangle,
    draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    #[cfg(feature = "tiny-skia")]
    {
        if !has_active_backdrop() || downcast_skia_mut(renderer).is_none() {
            return false;
        }

        let (full_w, full_h, default_font, default_size) = BACKDROP_STACK.with(|s| {
            let stack = s.borrow();
            let top = stack.last().expect("active backdrop");
            (
                top.pixmap.width(),
                top.pixmap.height(),
                top.default_font,
                top.default_size,
            )
        });

        // 1. Swap out current group renderer (holds siblings behind us) and swap in a fresh one for us.
        let mut prior_skia = iced_tiny_skia::Renderer::new(default_font, default_size);
        {
            let skia = downcast_skia_mut(renderer).expect("checked tiny-skia");
            std::mem::swap(skia, &mut prior_skia);
        }

        // Flush `prior_skia` onto the backdrop pixmap using `SourceOver` via reused scratch.
        EFFECTS_SCRATCH.with(|sc_cell| {
            let mut sc = sc_cell.borrow_mut();
            if let Some(mut clip_mask) = sc.take_clip_mask(full_w, full_h) {
                if let Some(byte_len) = (full_w as usize)
                    .checked_mul(full_h as usize)
                    .and_then(|n| n.checked_mul(4))
                {
                    if let Some(pm_slice) = sc.borrow_pixmap_bytes(full_w, full_h) {
                        if let Some(mut prior_pm) =
                            tiny_skia::PixmapMut::from_bytes(pm_slice, full_w, full_h)
                        {
                            let vp = iced_graphics::Viewport::with_physical_size(
                                iced::Size::new(full_w, full_h),
                                1.0,
                            );
                            let damage = Rectangle {
                                x: 0.0,
                                y: 0.0,
                                width: full_w as f32,
                                height: full_h as f32,
                            };
                            prior_skia.draw(
                                &mut prior_pm,
                                &mut clip_mask,
                                &vp,
                                &[damage],
                                Color::TRANSPARENT,
                                &[] as &[&str],
                            );
                            BACKDROP_STACK.with(|s| {
                                let mut stack = s.borrow_mut();
                                let top = stack.last_mut().expect("active backdrop");
                                let x0 = top.origin_x.max(0) as usize;
                                let y0 = top.origin_y.max(0) as usize;
                                let x1 = (x0 + top.width as usize).min(full_w as usize);
                                let y1 = (y0 + top.height as usize).min(full_h as usize);
                                blend_pixmap_region(
                                    &mut top.pixmap,
                                    &sc.pm_bytes[..byte_len],
                                    MixBlendMode::Normal,
                                    x0,
                                    y0,
                                    x1,
                                    y1,
                                );
                            });
                        }
                    }
                }
                sc.recycle_clip_mask(clip_mask);
            }
        });

        // 2. Render THIS blended element into the fresh `renderer` (which is now empty!).
        draw_fn(renderer, viewport);

        // 3. Swap out THIS element's renderer and swap in a fresh empty one for subsequent siblings.
        let mut elem_skia = iced_tiny_skia::Renderer::new(default_font, default_size);
        {
            let skia = downcast_skia_mut(renderer).expect("checked tiny-skia");
            std::mem::swap(skia, &mut elem_skia);
        }

        // 4. Rasterize `elem_skia` and blend over `backdrop` using exact `mode` via reused scratch!
        EFFECTS_SCRATCH.with(|sc_cell| {
            let mut sc = sc_cell.borrow_mut();
            if let Some(mut clip_mask) = sc.take_clip_mask(full_w, full_h) {
                if let Some(byte_len) = (full_w as usize)
                    .checked_mul(full_h as usize)
                    .and_then(|n| n.checked_mul(4))
                {
                    if let Some(pm_slice) = sc.borrow_pixmap_bytes(full_w, full_h) {
                        if let Some(mut elem_pm) =
                            tiny_skia::PixmapMut::from_bytes(pm_slice, full_w, full_h)
                        {
                            let vp = iced_graphics::Viewport::with_physical_size(
                                iced::Size::new(full_w, full_h),
                                1.0,
                            );
                            let damage = Rectangle {
                                x: 0.0,
                                y: 0.0,
                                width: full_w as f32,
                                height: full_h as f32,
                            };
                            elem_skia.draw(
                                &mut elem_pm,
                                &mut clip_mask,
                                &vp,
                                &[damage],
                                Color::TRANSPARENT,
                                &[] as &[&str],
                            );
                            let bx0 = (bounds.x - 64.0).floor().max(0.0) as usize;
                            let by0 = (bounds.y - 64.0).floor().max(0.0) as usize;
                            let bx1 = (bounds.x + bounds.width + 64.0)
                                .ceil()
                                .min(full_w as f32)
                                .max(0.0) as usize;
                            let by1 = (bounds.y + bounds.height + 64.0)
                                .ceil()
                                .min(full_h as f32)
                                .max(0.0) as usize;
                            BACKDROP_STACK.with(|s| {
                                let mut stack = s.borrow_mut();
                                let top = stack.last_mut().expect("active backdrop");
                                blend_pixmap_region(
                                    &mut top.pixmap,
                                    &sc.pm_bytes[..byte_len],
                                    mode,
                                    bx0,
                                    by0,
                                    bx1,
                                    by1,
                                );
                            });
                        }
                    }
                }
                sc.recycle_clip_mask(clip_mask);
            }
        });
        true
    }
    #[cfg(not(feature = "tiny-skia"))]
    {
        let _ = (renderer, bounds, mode, viewport, draw_fn);
        false
    }
}
