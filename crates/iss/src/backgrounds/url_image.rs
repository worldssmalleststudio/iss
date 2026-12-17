//! Local file & `data:image/png;base64,...` loader, bounded cache, and CSS `background-size` /
//! `background-position` / `background-repeat` painter for `bg-[url(...)]` (`#93`, `#97`).
//!
//! Strictly local-only: network URLs (`http://`, `https://`, `//`, `ftp://`) are never fetched.

use std::io::Cursor;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use iced::advanced::image as adv_image;
use iced::widget::image as widget_image;
use iced::{Color, Rectangle};

use iss_core::values::{ComputedBgLayer, ImageFormat, ResolvedImageSource};
use iss_core::{BgBlendMode, BgSize, BgSizeDim, ResolvedCorners};

use crate::decorators::corners_to_radius;

const MAX_URL_IMAGE_CACHE_ENTRIES: usize = 64;
const MAX_BLENDED_URL_CACHE_ENTRIES: usize = 64;
const MAX_TILES_PER_DRAW: usize = 256;

#[derive(Clone)]
pub(crate) struct CachedUrlImage {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) rgba: Arc<[u8]>,
    pub(crate) handle: widget_image::Handle,
}

type UrlImageCache = Mutex<Vec<(String, Option<CachedUrlImage>)>>;
type BlendedUrlKey = (adv_image::Id, [u8; 4], u8);
type BlendedUrlCache = Mutex<Vec<(BlendedUrlKey, widget_image::Handle)>>;

static URL_IMAGE_CACHE: OnceLock<UrlImageCache> = OnceLock::new();
static BLENDED_URL_CACHE: OnceLock<BlendedUrlCache> = OnceLock::new();
static URL_IMAGE_DECODE_COUNT: AtomicU64 = AtomicU64::new(0);

/// Returns total number of `bg-[url(...)]` decodes performed (for cache-hit verification in tests).
#[doc(hidden)]
pub fn _bg_url_decode_count() -> u64 {
    URL_IMAGE_DECODE_COUNT.load(Ordering::Relaxed)
}

/// Decodes PNG bytes (including `ColorType::Indexed` with PLTE/tRNS) into straight RGBA8.
fn decode_png_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    const MAX_PNG_DIM: u32 = 4096;
    const MAX_PNG_BYTES: usize = 64 * 1024 * 1024;
    let limits = png::Limits {
        bytes: MAX_PNG_BYTES,
    };
    let mut decoder = png::Decoder::new_with_limits(Cursor::new(bytes), limits);
    decoder.set_transformations(
        png::Transformations::EXPAND
            | png::Transformations::STRIP_16
            | png::Transformations::ALPHA,
    );
    let mut reader = decoder.read_info().ok()?;
    let header_info = reader.info();
    if header_info.width == 0
        || header_info.height == 0
        || header_info.width > MAX_PNG_DIM
        || header_info.height > MAX_PNG_DIM
    {
        return None;
    }
    let buf_size = reader.output_buffer_size();
    if buf_size == 0 || buf_size > MAX_PNG_BYTES {
        return None;
    }
    let mut buf = vec![0u8; buf_size];
    let info = reader.next_frame(&mut buf).ok()?;
    if info.width == 0
        || info.height == 0
        || info.width > MAX_PNG_DIM
        || info.height > MAX_PNG_DIM
    {
        return None;
    }
    let slice = &buf[..info.buffer_size()];
    let pixel_count = (info.width as usize).checked_mul(info.height as usize)?;
    let rgba_len = pixel_count.checked_mul(4)?;

    let rgba = match info.color_type {
        png::ColorType::Rgba => slice.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity(rgba_len);
            for px in slice.chunks_exact(3) {
                out.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity(rgba_len);
            for px in slice.chunks_exact(2) {
                out.extend_from_slice(&[px[0], px[0], px[0], px[1]]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity(rgba_len);
            for &g in slice {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        png::ColorType::Indexed => {
            let palette = reader.info().palette.as_deref()?;
            let trns = reader.info().trns.as_deref();
            let mut out = Vec::with_capacity(rgba_len);
            for &idx in slice {
                let i = usize::from(idx);
                let p = i.checked_mul(3)?;
                if p + 2 >= palette.len() {
                    return None;
                }
                let a = trns.and_then(|t| t.get(i).copied()).unwrap_or(255);
                out.extend_from_slice(&[palette[p], palette[p + 1], palette[p + 2], a]);
            }
            out
        }
    };

    if rgba.len() != rgba_len {
        return None;
    }
    Some((info.width, info.height, rgba))
}

/// Decodes JPEG bytes into straight RGBA8 using pure-Rust `zune-jpeg`.
fn decode_jpeg_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    const MAX_DIM: usize = 4096;
    let mut decoder = zune_jpeg::JpegDecoder::new(bytes);
    decoder.decode_headers().ok()?;
    let (w, h) = decoder.dimensions()?;
    if w == 0 || h == 0 || w > MAX_DIM || h > MAX_DIM {
        return None;
    }
    let opts = zune_jpeg::zune_core::options::DecoderOptions::default()
        .jpeg_set_out_colorspace(zune_jpeg::zune_core::colorspace::ColorSpace::RGBA);
    decoder.set_options(opts);
    let rgba = decoder.decode().ok()?;
    let expected = w.checked_mul(h)?.checked_mul(4)?;
    if rgba.len() != expected {
        return None;
    }
    Some((w as u32, h as u32, rgba))
}

/// Decodes WebP bytes into straight RGBA8 using pure-Rust `image-webp`.
fn decode_webp_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    const MAX_DIM: u32 = 4096;
    let mut decoder = image_webp::WebPDecoder::new(Cursor::new(bytes)).ok()?;
    let (w, h) = decoder.dimensions();
    if w == 0 || h == 0 || w > MAX_DIM || h > MAX_DIM {
        return None;
    }
    let has_alpha = decoder.has_alpha();
    let channels = if has_alpha { 4usize } else { 3usize };
    let buf_len = (w as usize).checked_mul(h as usize)?.checked_mul(channels)?;
    let mut raw = vec![0u8; buf_len];
    decoder.read_image(&mut raw).ok()?;
    if has_alpha {
        Some((w, h, raw))
    } else {
        let mut rgba = Vec::with_capacity((w as usize) * (h as usize) * 4);
        for px in raw.chunks_exact(3) {
            rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
        }
        Some((w, h, rgba))
    }
}

/// Decodes an image from raw bytes, sniffing magic headers first (`PNG`, `JPEG`, `WebP`, `SVG`)
/// and falling back to `hint`.
pub(crate) fn decode_image_bytes_rgba(
    bytes: &[u8],
    hint: Option<ImageFormat>,
) -> Option<(u32, u32, Vec<u8>)> {
    if bytes.len() >= 8 && &bytes[..8] == b"\x89PNG\r\n\x1a\n" {
        return decode_png_rgba(bytes);
    }
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return decode_jpeg_rgba(bytes);
    }
    if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return decode_webp_rgba(bytes);
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        let trimmed = text.trim_start();
        if trimmed.starts_with("<svg")
            || trimmed.starts_with("<SVG")
            || (trimmed.starts_with("<?xml") && trimmed.contains("<svg"))
        {
            #[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
            return crate::svg::rasterize_svg_xml_rgba(trimmed);
        }
    }
    match hint {
        Some(ImageFormat::Png) => decode_png_rgba(bytes),
        Some(ImageFormat::Jpeg) => decode_jpeg_rgba(bytes),
        Some(ImageFormat::Webp) => decode_webp_rgba(bytes),
        Some(ImageFormat::Svg) => {
            #[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
            {
                std::str::from_utf8(bytes)
                    .ok()
                    .and_then(crate::svg::rasterize_svg_xml_rgba)
            }
            #[cfg(not(any(feature = "tiny-skia", feature = "wgpu")))]
            {
                None
            }
        }
        None => decode_png_rgba(bytes)
            .or_else(|| decode_jpeg_rgba(bytes))
            .or_else(|| decode_webp_rgba(bytes)),
    }
}

/// Loads and caches a typed [`ResolvedImageSource`] (PNG including indexed, JPEG, WebP, SVG).
pub(crate) fn load_resolved_image_cached(src: &ResolvedImageSource) -> Option<CachedUrlImage> {
    let cache_key = match src {
        ResolvedImageSource::LocalFile { path, .. } => format!("file:{}", path.as_str()),
        ResolvedImageSource::InlineSvg { data } => format!("svg:{}", data.as_str()),
        ResolvedImageSource::InlineBytes { bytes, format } => {
            let mut h: u64 = 0xcbf2_9ce4_8422_2325;
            crate::effects::fnv1a_u64(&mut h, bytes);
            format!("bytes:{format:?}:{}:{h:016x}", bytes.len())
        }
    };
    let mutex = URL_IMAGE_CACHE.get_or_init(|| Mutex::new(Vec::new()));
    let mut cache = mutex.lock().ok()?;
    if let Some(pos) = cache.iter().position(|(k, _)| k == &cache_key) {
        let last = cache.len() - 1;
        if pos != last {
            cache[pos..].rotate_left(1);
        }
        return cache[last].1.clone();
    }
    drop(cache);

    let decoded = match src {
        ResolvedImageSource::LocalFile { path, format } => {
            let bytes = match std::fs::read(path.as_str()) {
                Ok(b) => b,
                Err(e) => {
                    crate::frame_context::FrameContext::with(|ctx| {
                        ctx.report_asset_error(crate::frame_context::AssetError {
                            source: path.as_str().to_string(),
                            message: e.to_string(),
                        });
                    });
                    return None;
                }
            };
            decode_image_bytes_rgba(&bytes, Some(*format))
        }
        ResolvedImageSource::InlineBytes { bytes, format } => {
            decode_image_bytes_rgba(bytes, Some(*format))
        }
        ResolvedImageSource::InlineSvg { data } => {
            #[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
            {
                crate::svg::rasterize_svg_xml_rgba(data.as_str())
            }
            #[cfg(not(any(feature = "tiny-skia", feature = "wgpu")))]
            {
                let _ = data;
                None
            }
        }
    }
    .map(|(width, height, rgba)| {
        URL_IMAGE_DECODE_COUNT.fetch_add(1, Ordering::Relaxed);
        let handle = widget_image::Handle::from_rgba(width, height, rgba.clone());
        CachedUrlImage {
            width,
            height,
            rgba: Arc::from(rgba),
            handle,
        }
    });

    let mut cache = mutex.lock().ok()?;
    if let Some(pos) = cache.iter().position(|(k, _)| k == &cache_key) {
        return cache[pos].1.clone();
    }
    if cache.len() >= MAX_URL_IMAGE_CACHE_ENTRIES {
        cache.remove(0);
    }
    cache.push((cache_key, decoded.clone()));
    decoded
}

/// Returns a bounded LRU-cached handle with CSS `background-blend-mode` applied between
/// `bg_color` (backdrop) and `img` (source), working identically on `wgpu` and `tiny-skia`.
fn blended_url_image_handle(
    img: &CachedUrlImage,
    bg_color: Color,
    blend_mode: BgBlendMode,
) -> widget_image::Handle {
    let bc_u8 = [
        (bg_color.r * 255.0).round().clamp(0.0, 255.0) as u8,
        (bg_color.g * 255.0).round().clamp(0.0, 255.0) as u8,
        (bg_color.b * 255.0).round().clamp(0.0, 255.0) as u8,
        (bg_color.a * 255.0).round().clamp(0.0, 255.0) as u8,
    ];
    let key: BlendedUrlKey = (img.handle.id(), bc_u8, blend_mode as u8);
    let mutex = BLENDED_URL_CACHE.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(mut cache) = mutex.lock()
        && let Some(pos) = cache.iter().position(|(k, _)| *k == key) {
            let last = cache.len() - 1;
            if pos != last {
                cache[pos..].rotate_left(1);
            }
            return cache[last].1.clone();
        }

    let mix_mode = crate::effects::bg_to_mix_blend(blend_mode);
    let dst = [bg_color.r, bg_color.g, bg_color.b, bg_color.a];
    let mut out = vec![0u8; img.rgba.len()];
    for (src_px, dst_px) in img.rgba.chunks_exact(4).zip(out.chunks_exact_mut(4)) {
        if src_px[3] == 0 {
            dst_px.copy_from_slice(&bc_u8);
            continue;
        }
        let src = [
            f32::from(src_px[0]) * (1.0 / 255.0),
            f32::from(src_px[1]) * (1.0 / 255.0),
            f32::from(src_px[2]) * (1.0 / 255.0),
            f32::from(src_px[3]) * (1.0 / 255.0),
        ];
        let res = crate::effects::blend_rgba(mix_mode, dst, src);
        dst_px[0] = (res[0] * 255.0).round().clamp(0.0, 255.0) as u8;
        dst_px[1] = (res[1] * 255.0).round().clamp(0.0, 255.0) as u8;
        dst_px[2] = (res[2] * 255.0).round().clamp(0.0, 255.0) as u8;
        dst_px[3] = (res[3] * 255.0).round().clamp(0.0, 255.0) as u8;
    }

    let handle = widget_image::Handle::from_rgba(img.width, img.height, out);
    if let Ok(mut cache) = mutex.lock() {
        if cache.len() >= MAX_BLENDED_URL_CACHE_ENTRIES {
            cache.remove(0);
        }
        cache.push((key, handle.clone()));
    }
    handle
}

/// Computes the CSS `background-size` tile dimensions `(tw, th)` for an image of intrinsic size
/// `(iw, ih)` inside an origin box of `(ow, oh)`.
#[inline]
pub(crate) fn resolve_bg_image_tile_size(
    size_mode: Option<BgSize>,
    iw: f32,
    ih: f32,
    ow: f32,
    oh: f32,
) -> (f32, f32) {
    let iw = iw.max(1.0);
    let ih = ih.max(1.0);
    let ow = ow.max(1.0);
    let oh = oh.max(1.0);
    match size_mode {
        Some(BgSize::Cover) => {
            let s = (ow / iw).max(oh / ih);
            ((iw * s).max(1.0), (ih * s).max(1.0))
        }
        Some(BgSize::Contain) => {
            let s = (ow / iw).min(oh / ih);
            ((iw * s).max(1.0), (ih * s).max(1.0))
        }
        None | Some(BgSize::Auto) => (iw, ih),
        Some(BgSize::Custom(dx, dy)) => {
            let rx = match dx {
                BgSizeDim::Auto => None,
                BgSizeDim::Px(px) => Some(px.max(1.0)),
                BgSizeDim::Percent(p) => Some((ow * (p / 100.0)).max(1.0)),
            };
            let ry = match dy {
                BgSizeDim::Auto => None,
                BgSizeDim::Px(px) => Some(px.max(1.0)),
                BgSizeDim::Percent(p) => Some((oh * (p / 100.0)).max(1.0)),
            };
            match (rx, ry) {
                (Some(w), Some(h)) => (w, h),
                (Some(w), None) => (w, (w * (ih / iw)).max(1.0)),
                (None, Some(h)) => ((h * (iw / ih)).max(1.0), h),
                (None, None) => (iw, ih),
            }
        }
    }
}

/// Computes tile geometry in `clip_rect`-local coordinates for a resolved [`CachedUrlImage`]
/// background layer using the shared CSS Backgrounds 3 tiling solver.
pub(super) fn resolve_image_tile_layout(
    img: &CachedUrlImage,
    layer: &ComputedBgLayer,
    origin_off_x: f32,
    origin_off_y: f32,
    origin_w: f32,
    origin_h: f32,
) -> crate::effects::tiling::TileGridLayout {
    let ow = origin_w.max(1.0);
    let oh = origin_h.max(1.0);
    let (raw_tw, raw_th) = resolve_bg_image_tile_size(
        Some(layer.size),
        img.width as f32,
        img.height as f32,
        ow,
        oh,
    );
    let (rep_x, rep_y) = crate::effects::tiling::bg_repeat_axes(layer.repeat);
    crate::effects::tiling::compute_tile_grid(
        origin_off_x,
        origin_off_y,
        ow,
        oh,
        raw_tw,
        raw_th,
        rep_x,
        rep_y,
        &layer.position,
    )
}

/// Samples a tiled/positioned [`CachedUrlImage`] at `clip_rect`-local point `(px, py)` into
/// straight RGBA `[r, g, b, a]` in `0.0..=1.0`.
#[allow(clippy::too_many_arguments)]
pub(super) fn sample_cached_image_at(
    img: &CachedUrlImage,
    px: f32,
    py: f32,
    tw: f32,
    th: f32,
    anchor_x: f32,
    anchor_y: f32,
    stride_x: f32,
    stride_y: f32,
    repeat_x: bool,
    repeat_y: bool,
) -> [f32; 4] {
    if img.width == 0 || img.height == 0 || tw <= 0.0 || th <= 0.0 {
        return [0.0; 4];
    }
    let dx = px - anchor_x;
    let dy = py - anchor_y;
    let Some(lx) = crate::effects::tiling::sample_tile_axis(dx, tw, stride_x, repeat_x) else {
        return [0.0; 4];
    };
    let Some(ly) = crate::effects::tiling::sample_tile_axis(dy, th, stride_y, repeat_y) else {
        return [0.0; 4];
    };
    let iw = img.width as f32;
    let ih = img.height as f32;
    let u = ((lx / tw) * iw - 0.5).clamp(0.0, (iw - 1.0).max(0.0));
    let v = ((ly / th) * ih - 0.5).clamp(0.0, (ih - 1.0).max(0.0));
    let x0 = (u.floor() as u32).min(img.width - 1);
    let y0 = (v.floor() as u32).min(img.height - 1);
    let x1 = (x0 + 1).min(img.width - 1);
    let y1 = (y0 + 1).min(img.height - 1);
    let fx = (u - u.floor()).clamp(0.0, 1.0);
    let fy = (v - v.floor()).clamp(0.0, 1.0);

    let read_px = |x: u32, y: u32| -> [f32; 4] {
        let i = ((y * img.width + x) * 4) as usize;
        [
            f32::from(img.rgba[i]) / 255.0,
            f32::from(img.rgba[i + 1]) / 255.0,
            f32::from(img.rgba[i + 2]) / 255.0,
            f32::from(img.rgba[i + 3]) / 255.0,
        ]
    };
    let c00 = read_px(x0, y0);
    let c10 = read_px(x1, y0);
    let c01 = read_px(x0, y1);
    let c11 = read_px(x1, y1);
    let w00 = (1.0 - fx) * (1.0 - fy);
    let w10 = fx * (1.0 - fy);
    let w01 = (1.0 - fx) * fy;
    let w11 = fx * fy;
    // Premultiplied bilinear filtering avoids dark fringes around transparent pixels.
    let a = c00[3] * w00 + c10[3] * w10 + c01[3] * w01 + c11[3] * w11;
    if a <= 1e-6 {
        return [0.0; 4];
    }
    let pr = c00[0] * c00[3] * w00
        + c10[0] * c10[3] * w10
        + c01[0] * c01[3] * w01
        + c11[0] * c11[3] * w11;
    let pg = c00[1] * c00[3] * w00
        + c10[1] * c10[3] * w10
        + c01[1] * c01[3] * w01
        + c11[1] * c11[3] * w11;
    let pb = c00[2] * c00[3] * w00
        + c10[2] * c10[3] * w10
        + c01[2] * c01[3] * w01
        + c11[2] * c11[3] * w11;
    [
        (pr / a).clamp(0.0, 1.0),
        (pg / a).clamp(0.0, 1.0),
        (pb / a).clamp(0.0, 1.0),
        a.clamp(0.0, 1.0),
    ]
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_cached_image_layer<Renderer>(
    renderer: &mut Renderer,
    img: &CachedUrlImage,
    layer: &ComputedBgLayer,
    clip_rect: Rectangle,
    clip_radii: ResolvedCorners,
    origin_rect: Rectangle,
    blend_base: Option<(Color, BgBlendMode)>,
    opacity: f32,
) where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    let draw_handle = match blend_base {
        Some((bc, bm)) if bm != BgBlendMode::Normal && bc.a > 0.0 => {
            blended_url_image_handle(img, bc, bm)
        }
        _ => img.handle.clone(),
    };
    let grid = resolve_image_tile_layout(
        img,
        layer,
        origin_rect.x,
        origin_rect.y,
        origin_rect.width,
        origin_rect.height,
    );
    let tw = grid.tw;
    let th = grid.th;
    let anchor_x = grid.anchor_x;
    let anchor_y = grid.anchor_y;
    let stride_x = grid.stride_x;
    let stride_y = grid.stride_y;
    let repeat_x = grid.repeat_x;
    let repeat_y = grid.repeat_y;
    let gap_x = (stride_x - tw).max(0.0);
    let gap_y = (stride_y - th).max(0.0);

    let (ix_min, ix_max) = if repeat_x {
        let lo = ((clip_rect.x - anchor_x) / stride_x).floor() as i32;
        let hi = ((clip_rect.x + clip_rect.width - anchor_x) / stride_x).ceil() as i32;
        (lo, hi.max(lo + 1))
    } else {
        (0, 1)
    };
    let (iy_min, iy_max) = if repeat_y {
        let lo = ((clip_rect.y - anchor_y) / stride_y).floor() as i32;
        let hi = ((clip_rect.y + clip_rect.height - anchor_y) / stride_y).ceil() as i32;
        (lo, hi.max(lo + 1))
    } else {
        (0, 1)
    };

    let radius = corners_to_radius(clip_radii);
    // When `bg-blend-*` skipped the solid pre-fill quad (to prevent double-painting translucent
    // `bg-*`), fill any uncovered complement strips of `clip_rect` around non-tiling URL images
    // (`bg-no-repeat`, `bg-repeat-x`, `bg-repeat-y`, `bg-space`) so the solid `bg-*` still shows
    // outside the image tile without double-blending inside the tile.
    if let Some((bc, bm)) = blend_base
        && bm != BgBlendMode::Normal
        && bc.a > 0.0
    {
        let full_tile_cover = repeat_x && repeat_y && gap_x <= 0.0 && gap_y <= 0.0;
        if !full_tile_cover {
            use iced::advanced::renderer as adv_renderer;
            let quad = adv_renderer::Quad {
                bounds: clip_rect,
                border: iced::border::Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius,
                },
                shadow: iced::Shadow::default(),
                snap: false,
            };
            let bg = iced::Background::Color(bc);
            let clip_x0 = clip_rect.x;
            let clip_y0 = clip_rect.y;
            let clip_x1 = clip_rect.x + clip_rect.width;
            let clip_y1 = clip_rect.y + clip_rect.height;

            let mut fill_gap = |x0: f32, y0: f32, x1: f32, y1: f32| {
                let gx0 = x0.max(clip_x0);
                let gy0 = y0.max(clip_y0);
                let gx1 = x1.min(clip_x1);
                let gy1 = y1.min(clip_y1);
                if gx1 > gx0 && gy1 > gy0 {
                    let s = Rectangle {
                        x: gx0,
                        y: gy0,
                        width: gx1 - gx0,
                        height: gy1 - gy0,
                    };
                    renderer.with_layer(s, |r| {
                        r.fill_quad(quad, bg);
                    });
                }
            };

            // Paint strictly the complement of all visible tiles `(ix, iy)` inside `clip_rect`
            // (including inter-tile gaps for `bg-space`) so tiles `2..N` are never double-blended.
            let y_first = anchor_y + (iy_min as f32) * stride_y;
            fill_gap(clip_x0, clip_y0, clip_x1, y_first);

            let mut gap_ops = 0usize;
            for iy in iy_min..iy_max {
                if gap_ops >= MAX_TILES_PER_DRAW {
                    break;
                }
                let ty0 = anchor_y + (iy as f32) * stride_y;
                let ty1 = ty0 + th;
                let band_y0 = ty0.max(clip_y0);
                let band_y1 = ty1.min(clip_y1);
                if band_y1 > band_y0 && !(repeat_x && gap_x <= 0.0) {
                    let x_first = anchor_x + (ix_min as f32) * stride_x;
                    fill_gap(clip_x0, band_y0, x_first, band_y1);
                    for ix in ix_min..ix_max {
                        if gap_ops >= MAX_TILES_PER_DRAW {
                            break;
                        }
                        gap_ops += 1;
                        if ix + 1 < ix_max && gap_x > 0.0 {
                            let gx0 = anchor_x + (ix as f32) * stride_x + tw;
                            let gx1 = anchor_x + ((ix + 1) as f32) * stride_x;
                            fill_gap(gx0, band_y0, gx1, band_y1);
                        }
                    }
                    let x_last_end = anchor_x + ((ix_max - 1) as f32) * stride_x + tw;
                    fill_gap(x_last_end, band_y0, clip_x1, band_y1);
                } else {
                    gap_ops += 1;
                }
                if iy + 1 < iy_max && gap_y > 0.0 {
                    let next_ty0 = anchor_y + ((iy + 1) as f32) * stride_y;
                    fill_gap(clip_x0, ty1, clip_x1, next_ty0);
                }
            }

            let y_last_end = anchor_y + ((iy_max - 1) as f32) * stride_y + th;
            fill_gap(clip_x0, y_last_end, clip_x1, clip_y1);
        }
    }
    // Never rely on `iced_tiny_skia` / `iced_wgpu` unimplemented `Image::clip_bounds` or
    // `Image::border_radius`: always clip rectangularly via `with_layer(clip_rect)` and, when
    // `clip_radii` is non-zero, clip analytically via `draw_subtree_rounded_clip`.
    let draw_tiles = |r: &mut Renderer, vp: Rectangle| {
        r.with_layer(vp, |r_clip| {
            let mut drawn = 0usize;
            'outer: for iy in iy_min..iy_max {
                let ty = anchor_y + (iy as f32) * stride_y;
                if ty + th <= vp.y || ty >= vp.y + vp.height {
                    continue;
                }
                for ix in ix_min..ix_max {
                    let tx = anchor_x + (ix as f32) * stride_x;
                    if tx + tw <= vp.x || tx >= vp.x + vp.width {
                        continue;
                    }
                    let tile_rect = Rectangle {
                        x: tx,
                        y: ty,
                        width: tw,
                        height: th,
                    };
                    r_clip.draw_image(
                        adv_image::Image {
                            handle: draw_handle.clone(),
                            filter_method: adv_image::FilterMethod::Linear,
                            rotation: iced::Radians(0.0),
                            border_radius: iced::border::Radius::default(),
                            opacity: opacity.clamp(0.0, 1.0),
                            snap: false,
                        },
                        tile_rect,
                        vp,
                    );
                    drawn += 1;
                    if drawn >= MAX_TILES_PER_DRAW {
                        break 'outer;
                    }
                }
            }
        });
    };

    if !clip_radii.is_zero()
        && crate::effects::draw_subtree_rounded_clip(
            renderer,
            clip_rect,
            clip_radii,
            clip_rect,
            false,
            |r2, vp| draw_tiles(r2, *vp),
        )
    {
        return;
    }

    draw_tiles(renderer, clip_rect);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_indexed_png_with_palette_and_trns() {
        let mut buf = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut buf, 2, 1);
            enc.set_color(png::ColorType::Indexed);
            enc.set_depth(png::BitDepth::Eight);
            enc.set_palette(vec![255, 0, 0, 0, 255, 0]);
            enc.set_trns(vec![255, 128]);
            let mut writer = enc.write_header().expect("png header");
            writer.write_image_data(&[0, 1]).expect("png data");
        }
        let (w, h, rgba) = decode_image_bytes_rgba(&buf, Some(ImageFormat::Png))
            .expect("indexed png must decode");
        assert_eq!((w, h), (2, 1));
        assert_eq!(rgba, vec![255, 0, 0, 255, 0, 255, 0, 128]);
    }

    #[test]
    fn decodes_inline_svg_data_uri() {
        let svg = r##"<svg width="4" height="4" viewBox="0 0 4 4"><rect x="0" y="0" width="4" height="4" fill="#ff0000"/></svg>"##;
        let (w, h, rgba) = decode_image_bytes_rgba(svg.as_bytes(), Some(ImageFormat::Svg))
            .expect("inline svg must decode");
        assert_eq!((w, h), (4, 4));
        assert_eq!(&rgba[0..4], &[255, 0, 0, 255]);
    }
}
