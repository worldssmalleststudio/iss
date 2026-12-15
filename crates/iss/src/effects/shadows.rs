//! Outer box shadows, inset box shadows, inset rings, SDF helpers, and Gaussian blur.


use iced::advanced::image as adv_image;
use iced::advanced::renderer;
use iced::border::Border;
use iced::widget::image as widget_image;
use iced::{Background, Color, Rectangle, Shadow};

use iss_core::values::BoxShadowList;
use iss_core::ResolvedCorners;

use crate::decorators::corners_to_radius;
use crate::to_iced_color;

pub(super) const MAX_EFFECTS_CACHE_ENTRIES: usize = 64;
const MAX_SHADOW_CACHE_BYTES: usize = 16 * 1024 * 1024;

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
    pub(super) byte_size: usize,
}

pub(crate) struct ShadowCache {
    entries: Vec<CachedShadowEntry>,
    total_bytes: usize,
}

impl ShadowCache {
    pub(crate) const fn new() -> Self {
        Self {
            entries: Vec::new(),
            total_bytes: 0,
        }
    }

    fn get(&mut self, key: ShadowCacheKey) -> Option<(widget_image::Handle, f32, f32, f32, f32)> {
        let pos = self.entries.iter().position(|e| e.key == key)?;
        let last = self.entries.len() - 1;
        if pos != last {
            self.entries[pos..].rotate_left(1);
        }
        let e = &self.entries[last];
        Some((e.handle.clone(), e.pad_left, e.pad_top, e.out_w, e.out_h))
    }

    fn insert(&mut self, entry: CachedShadowEntry) {
        if entry.byte_size > MAX_SHADOW_CACHE_BYTES {
            return;
        }
        while !self.entries.is_empty()
            && (self.entries.len() >= MAX_EFFECTS_CACHE_ENTRIES
                || self.total_bytes.saturating_add(entry.byte_size) > MAX_SHADOW_CACHE_BYTES)
        {
            let evicted = self.entries.remove(0);
            self.total_bytes = self.total_bytes.saturating_sub(evicted.byte_size);
        }
        self.total_bytes = self.total_bytes.saturating_add(entry.byte_size);
        self.entries.push(entry);
    }
}

#[cfg(feature = "tiny-skia")]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct TextShadowCacheKey {
    pub(super) text_hash: u64,
    pub(super) w_q: u32,
    pub(super) h_q: u32,
    pub(super) scale_q: u32,
    pub(super) frac_x_q: u32,
    pub(super) frac_y_q: u32,
    pub(super) spec_hash: u64,
}

#[cfg(feature = "tiny-skia")]
pub(crate) struct CachedTextShadowEntry {
    pub(super) key: TextShadowCacheKey,
    pub(super) handle: widget_image::Handle,
    pub(super) pad_left: f32,
    pub(super) pad_top: f32,
    pub(super) out_w: f32,
    pub(super) out_h: f32,
}

#[derive(Default)]
pub(crate) struct EffectsScratch {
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
    pub(crate) warp_dst_bytes: Vec<u8>,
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

/// Acquires a cleared offscreen `iced_tiny_skia::Renderer` matching `(default_font, default_size)`
/// from the thread-local pool, or allocates a fresh one if none match.
#[cfg(feature = "tiny-skia")]
pub(crate) fn take_offscreen_renderer(
    default_font: iced::Font,
    default_size: iced::Pixels,
) -> iced_tiny_skia::Renderer {
    use iced::advanced::text::Renderer as TextRenderer;
    use iced::advanced::Renderer as CoreRenderer;

    crate::frame_context::FrameContext::with(|ctx| {
        let mut p = ctx.backend.skia.offscreen_renderer_pool.borrow_mut();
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
    crate::frame_context::FrameContext::with(|ctx| {
        let mut p = ctx.backend.skia.offscreen_renderer_pool.borrow_mut();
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
pub(crate) fn rounded_rect_sdf(px: f32, py: f32, w: f32, h: f32, radii: ResolvedCorners) -> f32 {
    iss_core::ResolvedEllipticalCorners::from_circular(radii)
        .clamp_for_size(w, h)
        .sdf(px, py, w, h)
}

/// Evaluates silky-smooth 4-tap Rotated-Grid Supersampling (RGSS) analytic coverage along
/// elliptical or circular rounded-corner boundaries (`|d| < 1.25`), fast-skipping interior and
/// exterior pixels in a single SDF check.
#[inline]
pub(crate) fn smooth_elliptical_coverage(
    radii: iss_core::ResolvedEllipticalCorners,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) -> f32 {
    let d0 = radii.sdf(x, y, w, h);
    if d0 <= -1.25 {
        return 1.0;
    }
    if d0 >= 1.25 {
        return 0.0;
    }
    const TAPS: [(f32, f32); 4] = [
        (-0.375, -0.125),
        (0.125, -0.375),
        (0.375, 0.125),
        (-0.125, 0.375),
    ];
    let mut sum = 0.0_f32;
    for (ox, oy) in TAPS {
        let d = radii.sdf(x + ox, y + oy, w, h);
        // Each RGSS tap covers a 0.25px sub-band so integer-aligned straight edges stay exact
        // (1.0 inside / 0.0 outside with zero blur) while curved elliptical arcs get smooth 4x AA.
        sum += (0.5 - d * 4.0).clamp(0.0, 1.0);
    }
    sum * 0.25
}

/// CSS Backgrounds & Borders Level 3 §7.1.1 continuous cubic spread corner radius adjustment
/// for both positive (`r < spread`) and negative (`r < -spread`) spread distances.
#[inline]
pub(crate) fn adjust_radius_for_spread(r: f32, spread: f32) -> f32 {
    if r <= 0.0 || !r.is_finite() {
        return 0.0;
    }
    if !spread.is_finite() || spread == 0.0 {
        return r;
    }
    let abs_s = spread.abs();
    if r < abs_s {
        let ratio = r / abs_s;
        let cubic = 1.0 + (ratio - 1.0).powi(3);
        (r + spread * cubic).max(0.0)
    } else {
        (r + spread).max(0.0)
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

    // Share the unified `BlurSchedule` decimation thresholds (4/12/32) and box-filter
    // variance compensation with `wgpu` so both backends match identically.
    let sched = crate::backend::blur_math::BlurSchedule::compute_region(w as u32, h as u32, sigma);
    let factor = sched.downscale as usize;

    if factor > 1 {
        let pw = w.div_ceil(factor) * factor;
        let ph = h.div_ceil(factor) * factor;
        let pad_x = ((pw - w) / 2) as isize;
        let pad_y = ((ph - h) / 2) as isize;
        let dw = pw / factor;
        let dh = ph / factor;
        let dn = dw * dh;
        let mut ds_buf = vec![0.0f32; dn];
        let inv_area = 1.0 / ((factor * factor) as f32);
        let wi = w as isize;
        let hi = h as isize;
        let fi = factor as isize;

        for dy in 0..dh {
            let py0 = (dy * factor) as isize - pad_y;
            let py1 = py0 + fi;
            let y_inside = py0 >= 0 && py1 <= hi;
            let dst_row = dy * dw;
            for dx in 0..dw {
                let px0 = (dx * factor) as isize - pad_x;
                let px1 = px0 + fi;
                let mut acc = 0.0f32;
                if y_inside && px0 >= 0 && px1 <= wi {
                    let y0u = py0 as usize;
                    let x0u = px0 as usize;
                    for sy in y0u..(y0u + factor) {
                        let row = sy * w + x0u;
                        for &v in &buf[row..row + factor] {
                            acc += v;
                        }
                    }
                } else {
                    for sy in py0..py1 {
                        if sy >= 0 && sy < hi {
                            let row = (sy as usize) * w;
                            for sx in px0..px1 {
                                acc += if sx >= 0 && sx < wi {
                                    buf[row + sx as usize]
                                } else {
                                    edge_fill
                                };
                            }
                        } else {
                            acc += edge_fill * (factor as f32);
                        }
                    }
                }
                ds_buf[dst_row + dx] = acc * inv_area;
            }
        }

        let sigma_ds = sched.sigma_ds;
        gaussian_blur_alpha_full(&mut ds_buf, tmp, kernel, dw, dh, sigma_ds, edge_fill);

        let inv_f = 1.0 / (factor as f32);
        let max_dx = (dw - 1) as isize;
        let max_dy = (dh - 1) as isize;
        let pad_xf = pad_x as f32;
        let pad_yf = pad_y as f32;
        for y in 0..h {
            let fy = (y as f32 + pad_yf + 0.5) * inv_f - 0.5;
            let iy0 = fy.floor() as isize;
            let ty = fy - iy0 as f32;
            let sy0 = iy0.clamp(0, max_dy) as usize;
            let sy1 = (iy0 + 1).clamp(0, max_dy) as usize;
            let r0 = sy0 * dw;
            let r1 = sy1 * dw;
            let dst_row = y * w;
            let ity = 1.0 - ty;
            for x in 0..w {
                let fx = (x as f32 + pad_xf + 0.5) * inv_f - 0.5;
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

    // Horizontal pass: split branchless interior from left/right edge strips.
    let interior_x_start = radius.min(w);
    let interior_x_end = w.saturating_sub(radius).max(interior_x_start);
    for y in 0..h {
        let row = y * w;
        for x in 0..interior_x_start {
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
        for x in interior_x_start..interior_x_end {
            let base = row + x - radius;
            let mut acc = 0.0f32;
            for (&s, &kv) in buf[base..base + klen].iter().zip(kernel.iter()) {
                acc += s * kv;
            }
            tmp_slice[row + x] = acc;
        }
        for x in interior_x_end..w {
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

    // Vertical pass: split branchless interior rows from top/bottom edge rows, accumulating
    // unit-stride contiguous slices (`ki` outer, `x` inner) for cache locality & SIMD.
    let interior_y_start = radius.min(h);
    let interior_y_end = h.saturating_sub(radius).max(interior_y_start);
    for y in 0..h {
        let row = y * w;
        let dst_row = &mut buf[row..row + w];
        dst_row.fill(0.0);
        if y >= interior_y_start && y < interior_y_end {
            let base_y = y - radius;
            for (ki, &kv) in kernel.iter().enumerate() {
                let src_base = (base_y + ki) * w;
                let src_row = &tmp_slice[src_base..src_base + w];
                for (d, &s) in dst_row.iter_mut().zip(src_row.iter()) {
                    *d += s * kv;
                }
            }
        } else {
            let yi = y as isize;
            let mut edge_weight = 0.0f32;
            for (ki, &kv) in kernel.iter().enumerate() {
                let sy = yi + (ki as isize) - r_isize;
                if sy >= 0 && sy < h_isize {
                    let src_base = (sy as usize) * w;
                    let src_row = &tmp_slice[src_base..src_base + w];
                    for (d, &s) in dst_row.iter_mut().zip(src_row.iter()) {
                        *d += s * kv;
                    }
                } else {
                    edge_weight += kv;
                }
            }
            if edge_fill != 0.0 && edge_weight != 0.0 {
                let add = edge_fill * edge_weight;
                for d in dst_row.iter_mut() {
                    *d += add;
                }
            }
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

/// Returns `true` when `shadows` contains any non-inset outer box shadow.
#[inline]
pub(crate) fn needs_custom_outer_shadow(shadows: &BoxShadowList) -> bool {
    shadows.as_slice().iter().any(|s| !s.inset && s.color.a > 0)
}

/// Resolves outer drop-shadow layers in CSS order (index 0 = topmost).
pub(crate) fn resolve_outer_shadow_layers(
    shadows: &BoxShadowList,
    opacity: f32,
) -> Vec<ResolvedShadowLayer> {
    let mut out = Vec::with_capacity(shadows.len());
    for s in shadows.as_slice() {
        if s.inset {
            continue;
        }
        let mut col = to_iced_color(s.color);
        col.a = (col.a * opacity).clamp(0.0, 1.0);
        if col.a > 0.0 {
            out.push(ResolvedShadowLayer {
                dx: s.offset_x,
                dy: s.offset_y,
                blur: s.blur,
                spread: s.spread,
                color: col,
            });
        }
    }
    out
}

/// Resolves inset box-shadow layers in CSS order (index 0 = topmost).
pub(crate) fn resolve_inset_shadow_layers(
    shadows: &BoxShadowList,
    opacity: f32,
) -> Vec<ResolvedShadowLayer> {
    let mut out = Vec::with_capacity(shadows.len());
    for s in shadows.as_slice() {
        if !s.inset {
            continue;
        }
        let mut col = to_iced_color(s.color);
        col.a = (col.a * opacity).clamp(0.0, 1.0);
        if col.a > 0.0 {
            out.push(ResolvedShadowLayer {
                dx: s.offset_x,
                dy: s.offset_y,
                blur: s.blur,
                spread: s.spread,
                color: col,
            });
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

const MAX_RASTER_DIM: u32 = 4096;
/// Keep rasterized shadow RGBA buffers strictly below `iced_wgpu`'s `MAX_SYNC_SIZE = 2 MiB`
/// (`524,288` RGBA pixels) so large `@2x` `shadow-2xl` surfaces upload synchronously on frame 1
/// instead of being deferred to `iced_wgpu`'s async worker thread (where frame 1 draws nothing).
const MAX_SYNC_SHADOW_PIXELS: usize = 490_000;

fn compute_outer_shadow_pads(layers: &[ResolvedShadowLayer], scale: f32) -> (f32, f32, f32, f32) {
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
    (
        pad_l.ceil().clamp(0.0, max_pad),
        pad_r.ceil().clamp(0.0, max_pad),
        pad_t.ceil().clamp(0.0, max_pad),
        pad_b.ceil().clamp(0.0, max_pad),
    )
}

/// Draws multi-layer Gaussian outer drop shadows behind `bounds` at physical display scale
/// (`current_render_scale()`), eliminating `@2x` 1-phys-px bilinear punch-out seams while keeping
/// the element border-box interior strictly punched out for translucent backgrounds.
pub(crate) fn draw_outer_shadows<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    radii: iss_core::ResolvedEllipticalCorners,
    layers: &[ResolvedShadowLayer],
) where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle>,
{
    if layers.is_empty()
        || !bounds.width.is_finite()
        || !bounds.height.is_finite()
        || bounds.width <= 0.0
        || bounds.height <= 0.0
    {
        return;
    }
    let mut scale = super::compositor::current_render_scale().clamp(1.0, 3.0);
    {
        let (pl0, pr0, pt0, pb0) = compute_outer_shadow_pads(layers, scale);
        let cw0 = ((bounds.width * scale).round() + pl0 + pr0).ceil().max(1.0);
        let ch0 = ((bounds.height * scale).round() + pt0 + pb0).ceil().max(1.0);
        let pixels0 = cw0 * ch0;
        if pixels0 > MAX_SYNC_SHADOW_PIXELS as f32 {
            let factor = ((MAX_SYNC_SHADOW_PIXELS as f32) / pixels0).sqrt();
            scale = (scale * factor).clamp(0.5, scale);
        }
    }
    let scale_q = (scale * 64.0).round() as u32;
    let bw = (bounds.width * scale)
        .round()
        .clamp(1.0, MAX_RASTER_DIM as f32) as u32;
    let bh = (bounds.height * scale)
        .round()
        .clamp(1.0, MAX_RASTER_DIM as f32) as u32;
    let radii_phys = radii.scale(scale).clamp_for_size(bw as f32, bh as f32);
    let mut spec_hash = hash_shadow_layers(layers);
    for ry in radii_phys.ry {
        fnv1a_u64(&mut spec_hash, &f32_q(ry).to_le_bytes());
    }
    let key = ShadowCacheKey {
        is_inset: false,
        w: bw,
        h: bh,
        scale_q,
        radii_q: [
            f32_q(radii_phys.rx[0]),
            f32_q(radii_phys.rx[1]),
            f32_q(radii_phys.rx[2]),
            f32_q(radii_phys.rx[3]),
        ],
        spec_hash,
    };

    let Some((handle, pad_left, pad_top, out_w, out_h)) = crate::frame_context::FrameContext::with(|ctx| {
        let perf_t0 = crate::perf_trace::start();
        let mut cache = ctx.shadow_cache.borrow_mut();
        if let Some(hit) = cache.get(key) {
            crate::perf_trace::rec_shadow(perf_t0, true);
            return Some(hit);
        }

        // Compute tight physical-pixel padding needed for all outer shadow layers.
        let (pl, pr, pt, pb) = compute_outer_shadow_pads(layers, scale);

        let cw = (bw as f32 + pl + pr)
            .ceil()
            .clamp(1.0, MAX_RASTER_DIM as f32) as usize;
        let ch = (bh as f32 + pt + pb)
            .ceil()
            .clamp(1.0, MAX_RASTER_DIM as f32) as usize;
        let n = cw.checked_mul(ch)?;
        let rgba_len = n.checked_mul(4)?;

        let rgba = crate::frame_context::FrameContext::with(|ctx| {
            let mut sc = ctx.effects_scratch.borrow_mut();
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
                let sr = iss_core::ResolvedEllipticalCorners::from_xy(
                    [
                        adjust_radius_for_spread(radii_phys.rx[0], spread_p),
                        adjust_radius_for_spread(radii_phys.rx[1], spread_p),
                        adjust_radius_for_spread(radii_phys.rx[2], spread_p),
                        adjust_radius_for_spread(radii_phys.rx[3], spread_p),
                    ],
                    [
                        adjust_radius_for_spread(radii_phys.ry[0], spread_p),
                        adjust_radius_for_spread(radii_phys.ry[1], spread_p),
                        adjust_radius_for_spread(radii_phys.ry[2], spread_p),
                        adjust_radius_for_spread(radii_phys.ry[3], spread_p),
                    ],
                )
                .clamp_for_size(sw, sh);
                let ox = pl + dx_p - spread_p;
                let oy = pt + dy_p - spread_p;
                let sr_top = sr.ry[0].max(sr.ry[1]) + 1.5;
                let sr_bot = sr.ry[2].max(sr.ry[3]) + 1.5;
                let sr_left = sr.rx[0].max(sr.rx[3]) + 1.5;
                let sr_right = sr.rx[1].max(sr.rx[2]) + 1.5;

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
                        } else if blur_p <= 0.5 {
                            sc.blur_buf[row + x] = smooth_elliptical_coverage(sr, px, py, sw, sh);
                        } else {
                            let d = sr.sdf(px, py, sw, sh);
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
            let mut rgba = vec![0u8; rgba_len];
            let bwf = bw as f32;
            let bhf = bh as f32;
            let r_top = radii_phys.ry[0].max(radii_phys.ry[1]) + 1.5;
            let r_bot = radii_phys.ry[2].max(radii_phys.ry[3]) + 1.5;
            let r_left = radii_phys.rx[0].max(radii_phys.rx[3]) + 1.5;
            let r_right = radii_phys.rx[1].max(radii_phys.rx[2]) + 1.5;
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
                        let box_d = radii_phys.sdf(px, py, bwf, bhf);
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

        let byte_size = rgba.len();
        let handle = widget_image::Handle::from_rgba(cw as u32, ch as u32, rgba);
        let out_w = cw as f32;
        let out_h = ch as f32;
        cache.insert(CachedShadowEntry {
            key,
            handle: handle.clone(),
            pad_left: pl,
            pad_top: pt,
            out_w,
            out_h,
            byte_size,
        });
        crate::perf_trace::rec_shadow(perf_t0, false);
        Some((handle, pl, pt, out_w, out_h))
    }) else {
        return;
    };

    let inv_scale = 1.0 / scale;
    let draw_x = (bounds.x * scale).round() * inv_scale - pad_left * inv_scale;
    let draw_y = (bounds.y * scale).round() * inv_scale - pad_top * inv_scale;
    let draw_w = out_w * inv_scale;
    let draw_h = out_h * inv_scale;
    let cur_s = super::compositor::current_render_scale().clamp(1.0, 3.0);
    let exact_1to1 = (scale - cur_s).abs() < 1e-3
        && (draw_x * cur_s - (draw_x * cur_s).round()).abs() < 1e-2
        && (draw_y * cur_s - (draw_y * cur_s).round()).abs() < 1e-2;
    let (shadow_filter, snap) = if exact_1to1 {
        (adv_image::FilterMethod::Nearest, cur_s <= 1.05)
    } else {
        let aligned = (draw_x - draw_x.round()).abs() < 1e-4
            && (draw_y - draw_y.round()).abs() < 1e-4
            && (draw_w - draw_w.round()).abs() < 1e-4
            && (draw_h - draw_h.round()).abs() < 1e-4;
        if scale <= 1.05 && aligned {
            (adv_image::FilterMethod::Nearest, true)
        } else {
            (adv_image::FilterMethod::Linear, false)
        }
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
            .snap(snap),
        draw_rect,
        draw_rect,
    );
}

/// Draws multi-layer Gaussian inset box shadows strictly clipped to `inner_bounds` (padding box)
/// at physical display scale (`current_render_scale()`).
pub(crate) fn draw_inset_shadows<Renderer>(
    renderer: &mut Renderer,
    inner_bounds: Rectangle,
    inner_radii: iss_core::ResolvedEllipticalCorners,
    layers: &[ResolvedShadowLayer],
) where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle>,
{
    if layers.is_empty()
        || !inner_bounds.width.is_finite()
        || !inner_bounds.height.is_finite()
        || inner_bounds.width <= 0.0
        || inner_bounds.height <= 0.0
    {
        return;
    }
    let mut scale = super::compositor::current_render_scale().clamp(1.0, 3.0);
    {
        let pixels0 = (inner_bounds.width * scale).round().max(1.0)
            * (inner_bounds.height * scale).round().max(1.0);
        if pixels0 > MAX_SYNC_SHADOW_PIXELS as f32 {
            let factor = ((MAX_SYNC_SHADOW_PIXELS as f32) / pixels0).sqrt();
            scale = (scale * factor).clamp(0.5, scale);
        }
    }
    let scale_q = (scale * 64.0).round() as u32;
    let bw = (inner_bounds.width * scale)
        .round()
        .clamp(1.0, MAX_RASTER_DIM as f32) as u32;
    let bh = (inner_bounds.height * scale)
        .round()
        .clamp(1.0, MAX_RASTER_DIM as f32) as u32;
    let inner_radii_phys = inner_radii.scale(scale).clamp_for_size(bw as f32, bh as f32);
    let mut spec_hash = hash_shadow_layers(layers);
    for ry in inner_radii_phys.ry {
        fnv1a_u64(&mut spec_hash, &f32_q(ry).to_le_bytes());
    }
    let key = ShadowCacheKey {
        is_inset: true,
        w: bw,
        h: bh,
        scale_q,
        radii_q: [
            f32_q(inner_radii_phys.rx[0]),
            f32_q(inner_radii_phys.rx[1]),
            f32_q(inner_radii_phys.rx[2]),
            f32_q(inner_radii_phys.rx[3]),
        ],
        spec_hash,
    };

    let Some(handle) = crate::frame_context::FrameContext::with(|ctx| {
        let perf_t0 = crate::perf_trace::start();
        let mut cache = ctx.shadow_cache.borrow_mut();
        if let Some((h, _, _, _, _)) = cache.get(key) {
            crate::perf_trace::rec_shadow(perf_t0, true);
            return Some(h);
        }

        let cw = bw as usize;
        let ch = bh as usize;
        let bwf = bw as f32;
        let bhf = bh as f32;
        let n = cw.checked_mul(ch)?;
        let rgba_len = n.checked_mul(4)?;

        let rgba = crate::frame_context::FrameContext::with(|ctx| {
            let mut sc = ctx.effects_scratch.borrow_mut();
            sc.accum.clear();
            sc.accum.resize(n, [0.0f32; 4]);

            for l in layers.iter().rev() {
                let spread_p = l.spread * scale;
                let dx_p = l.dx * scale;
                let dy_p = l.dy * scale;
                let blur_p = l.blur * scale;
                let hw = (bwf - 2.0 * spread_p).max(0.0);
                let hh = (bhf - 2.0 * spread_p).max(0.0);
                let hr = iss_core::ResolvedEllipticalCorners::from_xy(
                    [
                        adjust_radius_for_spread(inner_radii_phys.rx[0], -spread_p),
                        adjust_radius_for_spread(inner_radii_phys.rx[1], -spread_p),
                        adjust_radius_for_spread(inner_radii_phys.rx[2], -spread_p),
                        adjust_radius_for_spread(inner_radii_phys.rx[3], -spread_p),
                    ],
                    [
                        adjust_radius_for_spread(inner_radii_phys.ry[0], -spread_p),
                        adjust_radius_for_spread(inner_radii_phys.ry[1], -spread_p),
                        adjust_radius_for_spread(inner_radii_phys.ry[2], -spread_p),
                        adjust_radius_for_spread(inner_radii_phys.ry[3], -spread_p),
                    ],
                )
                .clamp_for_size(hw, hh);
                let max_pad = (96.0 * scale).min(256.0);
                let pad = ((blur_p * 1.5).ceil()
                    + dx_p.abs().ceil()
                    + dy_p.abs().ceil()
                    + (2.0 * scale).ceil())
                .clamp(2.0, max_pad) as usize;
                let Some(pw) = cw.checked_add(pad.saturating_mul(2)) else {
                    continue;
                };
                let Some(ph) = ch.checked_add(pad.saturating_mul(2)) else {
                    continue;
                };
                let Some(pn) = pw.checked_mul(ph) else {
                    continue;
                };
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
                            let d = hr.sdf(px, py, hw, hh);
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

            let mut rgba = vec![0u8; rgba_len];
            for y in 0..ch {
                let py = y as f32 + 0.5;
                let row = y * cw;
                for x in 0..cw {
                    let px = x as f32 + 0.5;
                    let p = sc.accum[row + x];
                    if p[3] <= 1e-5 {
                        continue;
                    }
                    let clip_d = inner_radii_phys.sdf(px, py, bwf, bhf);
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

        let byte_size = rgba.len();
        let handle = widget_image::Handle::from_rgba(bw, bh, rgba);
        cache.insert(CachedShadowEntry {
            key,
            handle: handle.clone(),
            pad_left: 0.0,
            pad_top: 0.0,
            out_w: bwf,
            out_h: bhf,
            byte_size,
        });
        crate::perf_trace::rec_shadow(perf_t0, false);
        Some(handle)
    }) else {
        return;
    };

    let inv_scale = 1.0 / scale;
    let draw_x = (inner_bounds.x * scale).round() * inv_scale;
    let draw_y = (inner_bounds.y * scale).round() * inv_scale;
    let draw_w = (bw as f32) * inv_scale;
    let draw_h = (bh as f32) * inv_scale;
    let cur_s = super::compositor::current_render_scale().clamp(1.0, 3.0);
    let exact_1to1 = (scale - cur_s).abs() < 1e-3
        && (draw_x * cur_s - (draw_x * cur_s).round()).abs() < 1e-2
        && (draw_y * cur_s - (draw_y * cur_s).round()).abs() < 1e-2;
    let (shadow_filter, snap) = if exact_1to1 {
        (adv_image::FilterMethod::Nearest, cur_s <= 1.05)
    } else {
        let aligned = (draw_x - draw_x.round()).abs() < 1e-4
            && (draw_y - draw_y.round()).abs() < 1e-4
            && (draw_w - draw_w.round()).abs() < 1e-4
            && (draw_h - draw_h.round()).abs() < 1e-4;
        if scale <= 1.05 && aligned {
            (adv_image::FilterMethod::Nearest, true)
        } else {
            (adv_image::FilterMethod::Linear, false)
        }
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
            .snap(snap),
        draw_rect,
        draw_rect,
    );
}

/// Draws an inset ring (`inset-ring-*` or `ring-* ring-inset`) strictly inside `inner_bounds`.
pub(crate) fn draw_inset_ring<Renderer>(
    renderer: &mut Renderer,
    inner_bounds: Rectangle,
    inner_radii: ResolvedCorners,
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
