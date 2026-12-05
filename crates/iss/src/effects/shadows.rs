//! Outer box shadows, inset box shadows, inset rings, SDF helpers, and Gaussian blur.

use std::cell::RefCell;

use iced::advanced::image as adv_image;
use iced::advanced::renderer;
use iced::border::Border;
use iced::widget::image as widget_image;
use iced::{Background, Color, Rectangle, Shadow};

use iss_core::{ColdEffects, InsetShadowPreset, ShadowColor, ShadowPreset};

use crate::decorators::corners_to_radius;
use crate::to_iced_color;

pub(super) const MAX_EFFECTS_CACHE_ENTRIES: usize = 64;

// ============================================================================
// 2. Bounded LRU Gaussian Box Shadows (Outer + Inset) & Inset Rings
// ============================================================================

#[derive(Clone, Copy, PartialEq, Eq)]
struct ShadowCacheKey {
    pub(super) is_inset: bool,
    pub(super) w: u32,
    pub(super) h: u32,
    pub(super) scale_q: u32,
    pub(super) radii_q: [u32; 4],
    pub(super) spec_hash: u64,
}

struct CachedShadowEntry {
    pub(super) key: ShadowCacheKey,
    pub(super) handle: widget_image::Handle,
    pub(super) pad_left: f32,
    pub(super) pad_top: f32,
    pub(super) out_w: f32,
    pub(super) out_h: f32,
}

thread_local! {
    static SHADOW_CACHE: RefCell<Vec<CachedShadowEntry>> = const { RefCell::new(Vec::new()) };
    #[cfg(feature = "tiny-skia")]
    pub(super) static TEXT_SHADOW_CACHE: RefCell<Vec<CachedTextShadowEntry>> = const { RefCell::new(Vec::new()) };
    pub(super) static EFFECTS_SCRATCH: RefCell<EffectsScratch> = RefCell::new(EffectsScratch::default());
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct TextShadowCacheKey {
    pub(super) text_hash: u64,
    pub(super) w_q: u32,
    pub(super) h_q: u32,
    pub(super) frac_x_q: u32,
    pub(super) frac_y_q: u32,
    pub(super) spec_hash: u64,
}

#[cfg(feature = "tiny-skia")]
pub(super) struct CachedTextShadowEntry {
    pub(super) key: TextShadowCacheKey,
    pub(super) handle: widget_image::Handle,
    pub(super) pad_left: f32,
    pub(super) pad_top: f32,
    pub(super) out_w: f32,
    pub(super) out_h: f32,
}

#[derive(Default)]
pub(super) struct EffectsScratch {
    pub(super) kernel: Vec<f32>,
    pub(super) blur_buf: Vec<f32>,
    pub(super) blur_tmp: Vec<f32>,
    #[cfg(feature = "tiny-skia")]
    pub(super) glyph_alpha: Vec<f32>,
    pub(super) accum: Vec<[f32; 4]>,
    #[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
    pub(super) mask_field: Vec<f32>,
    #[cfg(feature = "tiny-skia")]
    pub(crate) pm_bytes: Vec<u8>,
    #[cfg(feature = "tiny-skia")]
    pub(super) backdrop_pool: Vec<Vec<u8>>,
    #[cfg(feature = "tiny-skia")]
    pub(super) clip_mask_cache: Vec<tiny_skia::Mask>,
}

impl EffectsScratch {
    #[cfg(feature = "tiny-skia")]
    pub(super) fn borrow_pixmap_bytes(&mut self, w: u32, h: u32) -> Option<&mut [u8]> {
        let len = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
        if self.pm_bytes.len() < len {
            self.pm_bytes.resize(len, 0);
        }
        let slice = &mut self.pm_bytes[..len];
        slice.fill(0);
        Some(slice)
    }

    #[cfg(feature = "tiny-skia")]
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

    #[cfg(feature = "tiny-skia")]
    pub(super) fn recycle_clip_mask(&mut self, mask: tiny_skia::Mask) {
        if self.clip_mask_cache.len() >= 4 {
            self.clip_mask_cache.remove(0);
        }
        self.clip_mask_cache.push(mask);
    }

    #[cfg(feature = "tiny-skia")]
    pub(super) fn acquire_backdrop_pixmap(&mut self, w: u32, h: u32) -> Option<tiny_skia::Pixmap> {
        let size = tiny_skia::IntSize::from_wh(w, h)?;
        let byte_len = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
        let mut buf = self.backdrop_pool.pop().unwrap_or_default();
        buf.clear();
        buf.resize(byte_len, 0);
        tiny_skia::Pixmap::from_vec(buf, size)
    }

    #[cfg(feature = "tiny-skia")]
    pub(super) fn recycle_backdrop_pixmap(&mut self, pm: tiny_skia::Pixmap) {
        if self.backdrop_pool.len() < 4 {
            self.backdrop_pool.push(pm.take());
        }
    }
}

#[cfg(feature = "tiny-skia")]
thread_local! {
    /// Pool of offscreen `iced_tiny_skia::Renderer` instances so their internal `swash` font
    /// glyph cache and `raster` image cache stay warm across frames instead of re-rasterizing
    /// every glyph from scratch on every hover/interaction.
    static OFFSCREEN_RENDERER_POOL: std::cell::RefCell<Vec<iced_tiny_skia::Renderer>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Acquires a cleared offscreen `iced_tiny_skia::Renderer` matching `(default_font, default_size)`
/// from the thread-local pool, or allocates a fresh one if none match.
#[cfg(feature = "tiny-skia")]
pub(crate) fn take_offscreen_renderer(
    default_font: iced::Font,
    default_size: iced::Pixels,
) -> iced_tiny_skia::Renderer {
    use iced::advanced::text::Renderer as TextRenderer;
    use iced::advanced::Renderer as CoreRenderer;

    OFFSCREEN_RENDERER_POOL.with(|pool| {
        let mut p = pool.borrow_mut();
        if let Some(pos) = p
            .iter()
            .position(|r| r.default_font() == default_font && r.default_size() == default_size)
        {
            let mut r = p.remove(pos);
            r.reset(Rectangle::INFINITE);
            return r;
        }
        iced_tiny_skia::Renderer::new(default_font, default_size)
    })
}

/// RAII guard for a pooled offscreen `iced_tiny_skia::Renderer`. Automatically clears and returns
/// the renderer to the thread-local pool on drop so its `swash` glyph cache and `raster` cache
/// stay warm across frames and early returns never leak.
#[cfg(feature = "tiny-skia")]
pub(crate) struct PooledRenderer(Option<iced_tiny_skia::Renderer>);

#[cfg(feature = "tiny-skia")]
impl PooledRenderer {
    pub(crate) fn acquire(default_font: iced::Font, default_size: iced::Pixels) -> Self {
        Self(Some(take_offscreen_renderer(default_font, default_size)))
    }
}

#[cfg(feature = "tiny-skia")]
impl std::ops::Deref for PooledRenderer {
    type Target = iced_tiny_skia::Renderer;
    fn deref(&self) -> &Self::Target {
        self.0.as_ref().expect("pooled renderer present")
    }
}

#[cfg(feature = "tiny-skia")]
impl std::ops::DerefMut for PooledRenderer {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.0.as_mut().expect("pooled renderer present")
    }
}

#[cfg(feature = "tiny-skia")]
impl Drop for PooledRenderer {
    fn drop(&mut self) {
        if let Some(r) = self.0.take() {
            recycle_offscreen_renderer(r);
        }
    }
}

/// Clears and returns an offscreen `iced_tiny_skia::Renderer` to the thread-local pool (max 6).
#[cfg(feature = "tiny-skia")]
pub(crate) fn recycle_offscreen_renderer(mut r: iced_tiny_skia::Renderer) {
    use iced::advanced::Renderer as CoreRenderer;

    r.reset(Rectangle::INFINITE);
    OFFSCREEN_RENDERER_POOL.with(|pool| {
        let mut p = pool.borrow_mut();
        if p.len() < 6 {
            p.push(r);
        }
    });
}

#[inline]
pub(crate) fn f32_q(v: f32) -> u32 {
    (v * 16.0).round().to_bits()
}

pub(crate) fn fnv1a_u64(hash: &mut u64, bytes: &[u8]) {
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
///
/// For large radii (`sigma >= 4.0`), uses box-decimated downsampling + small-kernel Gaussian blur +
/// bilinear upsampling (matching `filters::gaussian_blur_rgba_premul`), cutting `shadow-2xl` blur
/// cost by 20x-60x with visually indistinguishable soft falloff.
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

    // Only downsample when `(w, h)` divide cleanly by `factor` so decimation + bilinear
    // upsampling preserves exact left/right and top/bottom mirror symmetry.
    let factor = if sigma >= 20.0 && w >= 128 && h >= 128 && w.is_multiple_of(8) && h.is_multiple_of(8) {
        8usize
    } else if sigma >= 14.0 && w >= 64 && h >= 64 && w.is_multiple_of(4) && h.is_multiple_of(4) {
        4usize
    } else if sigma >= 8.0 && w >= 32 && h >= 32 && w.is_multiple_of(2) && h.is_multiple_of(2) {
        2usize
    } else {
        1usize
    };

    if factor > 1 {
        let dw = w.div_ceil(factor);
        let dh = h.div_ceil(factor);
        let dn = dw * dh;
        let mut ds_buf = vec![0.0f32; dn];

        for dy in 0..dh {
            let y0 = dy * factor;
            let y1 = (y0 + factor).min(h);
            for dx in 0..dw {
                let x0 = dx * factor;
                let x1 = (x0 + factor).min(w);
                let mut acc = 0.0f32;
                let mut cnt = 0.0f32;
                for sy in y0..y1 {
                    let row = sy * w;
                    for sx in x0..x1 {
                        acc += buf[row + sx];
                        cnt += 1.0;
                    }
                }
                ds_buf[dy * dw + dx] = acc / cnt;
            }
        }

        let sigma_ds = sigma / (factor as f32);
        gaussian_blur_alpha_full(&mut ds_buf, tmp, kernel, dw, dh, sigma_ds, edge_fill);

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
                let top = ds_buf[r0 + sx0] * itx + ds_buf[r0 + sx1] * tx;
                let bot = ds_buf[r1 + sx0] * itx + ds_buf[r1 + sx1] * tx;
                buf[dst_row + x] = top * ity + bot * ty;
            }
        }
        return;
    }

    gaussian_blur_alpha_full(buf, tmp, kernel, w, h, sigma, edge_fill);
}

fn gaussian_blur_alpha_full(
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
pub(super) fn resolve_shadow_layer_color(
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

/// Returns `true` when outer box-shadow must be rendered via our multi-layer Gaussian
/// `draw_outer_shadows` + `SHADOW_CACHE` pipeline instead of native Iced `Quad.shadow`.
///
/// Routing every non-`None` outer shadow preset (`2xs`, `xs`, `sm`, `md`, `lg`, `xl`, `2xl`,
/// `custom`, and colored/alpha shadows) through physical-scale Gaussian blur guarantees exact
/// multi-layer spread, zero `0.5 * alpha` plateau, zero `-0.5px` X asymmetry, zero top halo on
/// positive-Y `shadow-md`, and zero `@2x` punch-out seams across both `tiny-skia` and `wgpu`.
#[inline]
pub(crate) fn needs_custom_outer_shadow(
    preset: Option<ShadowPreset>,
    _effects: Option<&ColdEffects>,
) -> bool {
    matches!(preset, Some(sh) if sh != ShadowPreset::None)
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

/// Draws multi-layer Gaussian outer drop shadows behind `bounds` at physical display scale
/// (`current_render_scale()`), eliminating `@2x` 1-phys-px bilinear punch-out seams while keeping
/// the element border-box interior strictly punched out for translucent backgrounds.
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
    let scale = super::compositor::current_render_scale().clamp(1.0, 3.0);
    let bw = (bounds.width * scale).round().max(1.0) as u32;
    let bh = (bounds.height * scale).round().max(1.0) as u32;
    let radii_phys = [
        radii[0] * scale,
        radii[1] * scale,
        radii[2] * scale,
        radii[3] * scale,
    ];
    let key = ShadowCacheKey {
        is_inset: false,
        w: bw,
        h: bh,
        scale_q: f32_q(scale),
        radii_q: [
            f32_q(radii_phys[0]),
            f32_q(radii_phys[1]),
            f32_q(radii_phys[2]),
            f32_q(radii_phys[3]),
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

        // Compute tight physical-pixel padding needed for all outer shadow layers.
        let mut pad_l = 0.0f32;
        let mut pad_r = 0.0f32;
        let mut pad_t = 0.0f32;
        let mut pad_b = 0.0f32;
        for l in layers {
            let blur_p = l.blur * scale;
            let spread_p = l.spread * scale;
            let dx_p = l.dx * scale;
            let dy_p = l.dy * scale;
            let blur_pad = (blur_p * 1.5).ceil() + (2.0 * scale).ceil();
            let eff = (blur_pad + spread_p).max(0.0);
            pad_l = pad_l.max(eff - dx_p);
            pad_r = pad_r.max(eff + dx_p);
            pad_t = pad_t.max(eff - dy_p);
            pad_b = pad_b.max(eff + dy_p);
        }
        let max_pad = (160.0 * scale).min(384.0);
        let pl = pad_l.ceil().clamp(0.0, max_pad);
        let pr = pad_r.ceil().clamp(0.0, max_pad);
        let pt = pad_t.ceil().clamp(0.0, max_pad);
        let pb = pad_b.ceil().clamp(0.0, max_pad);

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
                let spread_p = l.spread * scale;
                let dx_p = l.dx * scale;
                let dy_p = l.dy * scale;
                let blur_p = l.blur * scale;
                let sw = (bw as f32 + 2.0 * spread_p).max(0.0);
                let sh = (bh as f32 + 2.0 * spread_p).max(0.0);
                if sw <= 0.0 || sh <= 0.0 {
                    continue;
                }
                let sr = [
                    adjust_radius_for_spread(radii_phys[0], spread_p),
                    adjust_radius_for_spread(radii_phys[1], spread_p),
                    adjust_radius_for_spread(radii_phys[2], spread_p),
                    adjust_radius_for_spread(radii_phys[3], spread_p),
                ];
                let ox = pl + dx_p - spread_p;
                let oy = pt + dy_p - spread_p;
                let sr_top = sr[0].max(sr[1]) + 1.5;
                let sr_bot = sr[2].max(sr[3]) + 1.5;
                let sr_left = sr[0].max(sr[3]) + 1.5;
                let sr_right = sr[1].max(sr[2]) + 1.5;

                for y in 0..ch {
                    let py = (y as f32 + 0.5) - oy;
                    let row = y * cw;
                    if py <= -1.0 || py >= sh + 1.0 {
                        sc.blur_buf[row..row + cw].fill(0.0);
                        continue;
                    }
                    let y_in_flat = py >= sr_top && py <= (sh - sr_bot);
                    let y_in_body = py >= 1.0 && py <= (sh - 1.0);
                    for x in 0..cw {
                        let px = (x as f32 + 0.5) - ox;
                        if px <= -1.0 || px >= sw + 1.0 {
                            sc.blur_buf[row + x] = 0.0;
                        } else if (y_in_flat && px >= 1.0 && px <= (sw - 1.0))
                            || (y_in_body && px >= sr_left && px <= (sw - sr_right))
                        {
                            sc.blur_buf[row + x] = 1.0;
                        } else {
                            let d = rounded_rect_sdf(px, py, sw, sh, sr);
                            sc.blur_buf[row + x] = (0.5 - d).clamp(0.0, 1.0);
                        }
                    }
                }
                let EffectsScratch {
                    ref mut blur_buf,
                    ref mut blur_tmp,
                    ref mut kernel,
                    ref mut accum,
                    ..
                } = *sc;
                gaussian_blur_alpha(&mut blur_buf[..n], blur_tmp, kernel, cw, ch, blur_p * 0.5, 0.0);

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

            // Punch out element border-box interior at physical pixel resolution so outer shadow
            // never tints translucent backgrounds AND never leaves a 1-phys-px bilinear gap at @2x.
            let mut rgba = vec![0u8; n * 4];
            let bwf = bw as f32;
            let bhf = bh as f32;
            let r_top = radii_phys[0].max(radii_phys[1]) + 1.5;
            let r_bot = radii_phys[2].max(radii_phys[3]) + 1.5;
            let r_left = radii_phys[0].max(radii_phys[3]) + 1.5;
            let r_right = radii_phys[1].max(radii_phys[2]) + 1.5;
            for y in 0..ch {
                let py = (y as f32 + 0.5) - pt;
                let row = y * cw;
                let y_outside = py <= -1.0 || py >= bhf + 1.0;
                let y_in_flat = !y_outside && py >= r_top && py <= (bhf - r_bot);
                let y_in_body = !y_outside && py >= 1.0 && py <= (bhf - 1.0);
                for x in 0..cw {
                    let p = sc.accum[row + x];
                    if p[3] <= 1e-5 {
                        continue;
                    }
                    let px = (x as f32 + 0.5) - pl;
                    let outside = if y_outside || px <= -1.0 || px >= bwf + 1.0 {
                        1.0
                    } else if (y_in_flat && px >= 1.0 && px <= (bwf - 1.0))
                        || (y_in_body && px >= r_left && px <= (bwf - r_right))
                    {
                        continue;
                    } else {
                        let box_d = rounded_rect_sdf(px, py, bwf, bhf, radii_phys);
                        (box_d + 0.5).clamp(0.0, 1.0)
                    };
                    let out_a = (p[3] * outside).clamp(0.0, 1.0);
                    if out_a <= 1e-5 {
                        continue;
                    }
                    let inv_a = 255.0 / p[3];
                    let idx = (row + x) * 4;
                    rgba[idx] = (p[0] * inv_a).round().clamp(0.0, 255.0) as u8;
                    rgba[idx + 1] = (p[1] * inv_a).round().clamp(0.0, 255.0) as u8;
                    rgba[idx + 2] = (p[2] * inv_a).round().clamp(0.0, 255.0) as u8;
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

    let inv_scale = 1.0 / scale;
    let draw_x = (bounds.x * scale).round() * inv_scale - pad_left * inv_scale;
    let draw_y = (bounds.y * scale).round() * inv_scale - pad_top * inv_scale;
    let draw_w = out_w * inv_scale;
    let draw_h = out_h * inv_scale;
    let aligned = (draw_x - draw_x.round()).abs() < 1e-4
        && (draw_y - draw_y.round()).abs() < 1e-4
        && (draw_w - draw_w.round()).abs() < 1e-4
        && (draw_h - draw_h.round()).abs() < 1e-4;
    let shadow_filter = if scale > 1.05 || !aligned {
        adv_image::FilterMethod::Linear
    } else {
        adv_image::FilterMethod::Nearest
    };
    let draw_rect = Rectangle {
        x: draw_x,
        y: draw_y,
        width: draw_w,
        height: draw_h,
    };
    renderer.draw_image(
        adv_image::Image::new(handle)
            .filter_method(shadow_filter)
            .snap(scale <= 1.05 && aligned),
        draw_rect,
        draw_rect,
    );
}

/// Draws multi-layer Gaussian inset box shadows strictly clipped to `inner_bounds` (padding box)
/// at physical display scale (`current_render_scale()`).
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
    let scale = super::compositor::current_render_scale().clamp(1.0, 3.0);
    let bw = (inner_bounds.width * scale).round().max(1.0) as u32;
    let bh = (inner_bounds.height * scale).round().max(1.0) as u32;
    let inner_radii_phys = [
        inner_radii[0] * scale,
        inner_radii[1] * scale,
        inner_radii[2] * scale,
        inner_radii[3] * scale,
    ];
    let key = ShadowCacheKey {
        is_inset: true,
        w: bw,
        h: bh,
        scale_q: f32_q(scale),
        radii_q: [
            f32_q(inner_radii_phys[0]),
            f32_q(inner_radii_phys[1]),
            f32_q(inner_radii_phys[2]),
            f32_q(inner_radii_phys[3]),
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
                let spread_p = l.spread * scale;
                let dx_p = l.dx * scale;
                let dy_p = l.dy * scale;
                let blur_p = l.blur * scale;
                let hw = (bwf - 2.0 * spread_p).max(0.0);
                let hh = (bhf - 2.0 * spread_p).max(0.0);
                let hr = [
                    adjust_radius_for_spread(inner_radii_phys[0], -spread_p),
                    adjust_radius_for_spread(inner_radii_phys[1], -spread_p),
                    adjust_radius_for_spread(inner_radii_phys[2], -spread_p),
                    adjust_radius_for_spread(inner_radii_phys[3], -spread_p),
                ];
                let max_pad = (96.0 * scale).min(256.0);
                let pad = ((blur_p * 1.5).ceil()
                    + dx_p.abs().ceil()
                    + dy_p.abs().ceil()
                    + (2.0 * scale).ceil())
                .clamp(2.0, max_pad) as usize;
                let pw = cw + pad * 2;
                let ph = ch + pad * 2;
                let pn = pw * ph;
                let pad_f = pad as f32;
                let ox = dx_p + spread_p;
                let oy = dy_p + spread_p;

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
                gaussian_blur_alpha(&mut blur_buf[..pn], blur_tmp, kernel, pw, ph, blur_p * 0.5, 1.0);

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
                    let clip_d = rounded_rect_sdf(px, py, bwf, bhf, inner_radii_phys);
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

    let inv_scale = 1.0 / scale;
    let draw_x = (inner_bounds.x * scale).round() * inv_scale;
    let draw_y = (inner_bounds.y * scale).round() * inv_scale;
    let draw_w = (bw as f32) * inv_scale;
    let draw_h = (bh as f32) * inv_scale;
    let aligned = (draw_x - draw_x.round()).abs() < 1e-4
        && (draw_y - draw_y.round()).abs() < 1e-4
        && (draw_w - draw_w.round()).abs() < 1e-4
        && (draw_h - draw_h.round()).abs() < 1e-4;
    let shadow_filter = if scale > 1.05 || !aligned {
        adv_image::FilterMethod::Linear
    } else {
        adv_image::FilterMethod::Nearest
    };
    let draw_rect = Rectangle {
        x: draw_x,
        y: draw_y,
        width: draw_w,
        height: draw_h,
    };
    renderer.draw_image(
        adv_image::Image::new(handle)
            .filter_method(shadow_filter)
            .snap(scale <= 1.05 && aligned),
        draw_rect,
        draw_rect,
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
            snap: false,
        },
        Background::Color(Color::TRANSPARENT),
    );
}
