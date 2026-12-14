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

use iss_core::values::{decode_base64_bytes, ImageFormat, ResolvedImageSource};
use iss_core::{BgBlendMode, BgCoord, BgRepeat, BgSize, BgSizeDim, ColdBackground, ResolvedCorners};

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

/// Extracts the inner URI/path from CSS `url(...)`, trimming whitespace and matching quotes.
pub(crate) fn extract_url_spec(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    let inner = trimmed
        .strip_prefix("url(")
        .or_else(|| trimmed.strip_prefix("URL("))?
        .strip_suffix(')')?
        .trim();
    let unquoted = if (inner.starts_with('\'') && inner.ends_with('\'') && inner.len() >= 2)
        || (inner.starts_with('"') && inner.ends_with('"') && inner.len() >= 2)
    {
        &inner[1..inner.len() - 1]
    } else {
        inner
    };
    let clean = unquoted.trim();
    (!clean.is_empty()).then_some(clean)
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

fn decode_percent_str(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16)?;
            let lo = (bytes[i + 2] as char).to_digit(16)?;
            out.push(((hi << 4) | lo) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn load_url_image_uncached(spec: &str) -> Option<CachedUrlImage> {
    // Strictly local-only: never make network requests.
    let lower = spec.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("ftp://")
        || lower.starts_with("//")
    {
        return None;
    }

    let (bytes, hint) = if let Some(rest) = spec
        .strip_prefix("data:")
        .or_else(|| spec.strip_prefix("DATA:"))
    {
        let (meta, payload) = rest.split_once(',')?;
        let meta_lower = meta.to_ascii_lowercase();
        let is_base64 = meta_lower.contains(";base64");
        if meta_lower.starts_with("image/svg+xml") {
            let svg_bytes = if is_base64 {
                decode_base64_bytes(payload)?
            } else {
                decode_percent_str(payload)?.into_bytes()
            };
            (svg_bytes, Some(ImageFormat::Svg))
        } else {
            if !is_base64 {
                return None;
            }
            let fmt = if meta_lower.starts_with("image/png") {
                Some(ImageFormat::Png)
            } else if meta_lower.starts_with("image/jpeg") || meta_lower.starts_with("image/jpg") {
                Some(ImageFormat::Jpeg)
            } else if meta_lower.starts_with("image/webp") {
                Some(ImageFormat::Webp)
            } else {
                None
            };
            (decode_base64_bytes(payload)?, fmt)
        }
    } else {
        let path = spec.strip_prefix("file://").unwrap_or(spec);
        let path_lower = path.to_ascii_lowercase();
        let fmt = if path_lower.ends_with(".svg") {
            Some(ImageFormat::Svg)
        } else if path_lower.ends_with(".jpg") || path_lower.ends_with(".jpeg") {
            Some(ImageFormat::Jpeg)
        } else if path_lower.ends_with(".webp") {
            Some(ImageFormat::Webp)
        } else if path_lower.ends_with(".png") {
            Some(ImageFormat::Png)
        } else {
            None
        };
        (std::fs::read(path).ok()?, fmt)
    };

    let (width, height, rgba) = decode_image_bytes_rgba(&bytes, hint)?;
    URL_IMAGE_DECODE_COUNT.fetch_add(1, Ordering::Relaxed);
    let handle = widget_image::Handle::from_rgba(width, height, rgba.clone());
    Some(CachedUrlImage {
        width,
        height,
        rgba: Arc::from(rgba),
        handle,
    })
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
            let bytes = std::fs::read(path.as_str()).ok()?;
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
    if let Ok(mut cache) = mutex.lock() {
        if let Some(pos) = cache.iter().position(|(k, _)| *k == key) {
            let last = cache.len() - 1;
            if pos != last {
                cache[pos..].rotate_left(1);
            }
            return cache[last].1.clone();
        }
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

/// Looks up or decodes a `bg-[url(...)]` image using a bounded 64-entry LRU cache (zero disk I/O
/// or repeat PNG decoding during `draw()` after the first load).
pub(crate) fn load_url_image_cached(raw_bg_image: &str) -> Option<CachedUrlImage> {
    let spec = extract_url_spec(raw_bg_image)?;
    let mutex = URL_IMAGE_CACHE.get_or_init(|| Mutex::new(Vec::new()));
    let mut cache = mutex.lock().ok()?;
    if let Some(pos) = cache.iter().position(|(k, _)| k == spec) {
        let last = cache.len() - 1;
        if pos != last {
            cache[pos..].rotate_left(1);
        }
        return cache[last].1.clone();
    }
    drop(cache);

    let decoded = load_url_image_uncached(spec);
    let mut cache = mutex.lock().ok()?;
    if let Some(pos) = cache.iter().position(|(k, _)| k == spec) {
        return cache[pos].1.clone();
    }
    if cache.len() >= MAX_URL_IMAGE_CACHE_ENTRIES {
        cache.remove(0);
    }
    cache.push((spec.to_owned(), decoded.clone()));
    decoded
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

/// Renders a `bg-[url(...)]` image onto `renderer` honoring `bg-cover`, `bg-contain`, `bg-auto`,
/// `bg-size-[...]`, `bg-position` (`bg-center`, `bg-top`, ...), `bg-repeat`, `bg-clip`,
/// `bg-origin`, `border-radius`, and opacity on BOTH `wgpu` and `tiny-skia`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_url_background<Renderer>(
    renderer: &mut Renderer,
    raw_bg_image: &str,
    cold_bg: Option<&ColdBackground>,
    clip_rect: Rectangle,
    clip_radii: ResolvedCorners,
    origin_rect: Rectangle,
    blend_base: Option<(Color, BgBlendMode)>,
    opacity: f32,
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle>,
{
    let Some(img) = load_url_image_cached(raw_bg_image) else {
        return false;
    };
    draw_cached_image_layer(
        renderer,
        &img,
        cold_bg,
        clip_rect,
        clip_radii,
        origin_rect,
        blend_base,
        opacity,
    );
    true
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_cached_image_layer<Renderer>(
    renderer: &mut Renderer,
    img: &CachedUrlImage,
    cold_bg: Option<&ColdBackground>,
    clip_rect: Rectangle,
    clip_radii: ResolvedCorners,
    origin_rect: Rectangle,
    blend_base: Option<(Color, BgBlendMode)>,
    opacity: f32,
) where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle>,
{
    let draw_handle = match blend_base {
        Some((bc, bm)) if bm != BgBlendMode::Normal && bc.a > 0.0 => {
            blended_url_image_handle(&img, bc, bm)
        }
        _ => img.handle.clone(),
    };
    let ow = origin_rect.width.max(1.0);
    let oh = origin_rect.height.max(1.0);
    let (raw_tw, raw_th) = resolve_bg_image_tile_size(
        cold_bg.and_then(ColdBackground::size),
        img.width as f32,
        img.height as f32,
        ow,
        oh,
    );

    let repeat = cold_bg.and_then(|b| b.repeat).unwrap_or(BgRepeat::Repeat);
    let (tw, th, gap_x, gap_y) = match repeat {
        BgRepeat::Round => {
            let nx = (ow / raw_tw).round().max(1.0);
            let ny = (oh / raw_th).round().max(1.0);
            (ow / nx, oh / ny, 0.0, 0.0)
        }
        BgRepeat::Space => {
            let nx = (ow / raw_tw).floor();
            let ny = (oh / raw_th).floor();
            let gx = if nx >= 2.0 { (ow - nx * raw_tw) / (nx - 1.0) } else { 0.0 };
            let gy = if ny >= 2.0 { (oh - ny * raw_th) / (ny - 1.0) } else { 0.0 };
            (raw_tw, raw_th, gx, gy)
        }
        _ => (raw_tw, raw_th, 0.0, 0.0),
    };

    let pos_x = cold_bg
        .and_then(ColdBackground::position_x)
        .unwrap_or(BgCoord::Percent(0.0))
        .resolve_position(ow, tw);
    let pos_y = cold_bg
        .and_then(ColdBackground::position_y)
        .unwrap_or(BgCoord::Percent(0.0))
        .resolve_position(oh, th);
    let anchor_x = origin_rect.x + pos_x;
    let anchor_y = origin_rect.y + pos_y;
    let stride_x = (tw + gap_x).max(1.0);
    let stride_y = (th + gap_y).max(1.0);

    let repeat_x = matches!(
        repeat,
        BgRepeat::Repeat | BgRepeat::RepeatX | BgRepeat::Space | BgRepeat::Round
    );
    let repeat_y = matches!(
        repeat,
        BgRepeat::Repeat | BgRepeat::RepeatY | BgRepeat::Space | BgRepeat::Round
    );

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
    if let Some((bc, bm)) = blend_base {
        if bm != BgBlendMode::Normal && bc.a > 0.0 {
            let full_tile_cover = repeat_x && repeat_y && gap_x <= 0.0 && gap_y <= 0.0;
            if !full_tile_cover {
                use iced::advanced::renderer as adv_renderer;
                let cov_x0 = if repeat_x && gap_x <= 0.0 {
                    clip_rect.x
                } else {
                    anchor_x.max(clip_rect.x)
                };
                let cov_x1 = if repeat_x && gap_x <= 0.0 {
                    clip_rect.x + clip_rect.width
                } else {
                    (anchor_x + tw).min(clip_rect.x + clip_rect.width)
                };
                let cov_y0 = if repeat_y && gap_y <= 0.0 {
                    clip_rect.y
                } else {
                    anchor_y.max(clip_rect.y)
                };
                let cov_y1 = if repeat_y && gap_y <= 0.0 {
                    clip_rect.y + clip_rect.height
                } else {
                    (anchor_y + th).min(clip_rect.y + clip_rect.height)
                };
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
                if cov_x0 >= cov_x1 || cov_y0 >= cov_y1 {
                    renderer.fill_quad(quad, bg);
                } else {
                    let strips = [
                        // Top strip
                        Rectangle {
                            x: clip_rect.x,
                            y: clip_rect.y,
                            width: clip_rect.width,
                            height: (cov_y0 - clip_rect.y).max(0.0),
                        },
                        // Bottom strip
                        Rectangle {
                            x: clip_rect.x,
                            y: cov_y1,
                            width: clip_rect.width,
                            height: (clip_rect.y + clip_rect.height - cov_y1).max(0.0),
                        },
                        // Left strip (between cov_y0 and cov_y1)
                        Rectangle {
                            x: clip_rect.x,
                            y: cov_y0,
                            width: (cov_x0 - clip_rect.x).max(0.0),
                            height: (cov_y1 - cov_y0).max(0.0),
                        },
                        // Right strip (between cov_y0 and cov_y1)
                        Rectangle {
                            x: cov_x1,
                            y: cov_y0,
                            width: (clip_rect.x + clip_rect.width - cov_x1).max(0.0),
                            height: (cov_y1 - cov_y0).max(0.0),
                        },
                    ];
                    for s in strips {
                        if s.width > 0.0 && s.height > 0.0 {
                            renderer.with_layer(s, |r| {
                                r.fill_quad(quad, bg);
                            });
                        }
                    }
                }
            }
        }
    }
    let mut drawn = 0usize;
    'outer: for iy in iy_min..iy_max {
        let ty = anchor_y + (iy as f32) * stride_y;
        if ty + th <= clip_rect.y || ty >= clip_rect.y + clip_rect.height {
            continue;
        }
        for ix in ix_min..ix_max {
            let tx = anchor_x + (ix as f32) * stride_x;
            if tx + tw <= clip_rect.x || tx >= clip_rect.x + clip_rect.width {
                continue;
            }
            let tile_rect = Rectangle {
                x: tx,
                y: ty,
                width: tw,
                height: th,
            };
            renderer.draw_image(
                adv_image::Image {
                    handle: draw_handle.clone(),
                    filter_method: adv_image::FilterMethod::Linear,
                    rotation: iced::Radians(0.0),
                    border_radius: radius,
                    opacity: opacity.clamp(0.0, 1.0),
                    snap: false,
                },
                tile_rect,
                clip_rect,
            );
            drawn += 1;
            if drawn >= MAX_TILES_PER_DRAW {
                break 'outer;
            }
        }
    }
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
