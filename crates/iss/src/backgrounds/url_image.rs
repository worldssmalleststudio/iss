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

/// Pure-Rust RFC 4648 base64 decoder ignoring ASCII whitespace.
fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity((input.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;

    for &b in input.as_bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return None,
        };
        buf = (buf << 6) | u32::from(val);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    Some(out)
}

/// Decodes PNG bytes into straight RGBA8 `(width, height, rgba)`.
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
        png::ColorType::Indexed => return None,
    };

    if rgba.len() != rgba_len {
        return None;
    }
    Some((info.width, info.height, rgba))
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

    let bytes = if let Some(rest) = spec
        .strip_prefix("data:")
        .or_else(|| spec.strip_prefix("DATA:"))
    {
        let (meta, payload) = rest.split_once(',')?;
        let meta_lower = meta.to_ascii_lowercase();
        if !meta_lower.contains(";base64") {
            return None;
        }
        decode_base64(payload)?
    } else {
        let path = spec.strip_prefix("file://").unwrap_or(spec);
        std::fs::read(path).ok()?
    };

    let (width, height, rgba) = decode_png_rgba(&bytes)?;
    URL_IMAGE_DECODE_COUNT.fetch_add(1, Ordering::Relaxed);
    let handle = widget_image::Handle::from_rgba(width, height, rgba.clone());
    Some(CachedUrlImage {
        width,
        height,
        rgba: Arc::from(rgba),
        handle,
    })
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
    true
}
