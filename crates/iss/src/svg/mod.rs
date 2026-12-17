//! Section 14 SVG styling (`fill-*`, `stroke-*`, `stroke-<width>`) and [`IssSvg`] widget.

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
mod path;
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
mod raster;


#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
use std::sync::Arc;
#[cfg(feature = "wgpu")]
use std::sync::atomic::{AtomicU64, Ordering};

use iced::advanced::image as adv_image;
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::svg as adv_svg;
use iced::advanced::widget::tree::Tree;
use iced::advanced::Widget;
use iced::widget::{container, image as widget_image, scrollable, svg as widget_svg};
use iced::{Color, ContentFit, Element, Length, Rectangle, Size};
#[cfg(not(feature = "tiny-skia"))]
use iced::{border::Border, Background, Shadow};

use iss_core::{IssLength, SvgPaint};

use crate::layout_m5::IssHidden;
use crate::{to_iced_color, wrap_in_styled_container, IntoIss};
#[cfg(feature = "tiny-skia")]
use raster::{rasterize_svg_handle_skia_cached, rasterize_svg_scene_cached};
#[cfg(feature = "wgpu")]
use raster::{rasterize_parsed_svg_xml_rgba, rasterize_svg_scene_cropped_rgba};
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
pub(crate) use raster::{rasterize_svg_xml_rgba, SvgRasterScratch};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SvgLineCap {
    #[default]
    Butt,
    Round,
    Square,
}

/// SVG stroke line join style (`stroke-linejoin`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SvgLineJoin {
    #[default]
    Miter,
    Round,
    Bevel,
}

/// SVG fill winding rule (`fill-rule`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SvgFillRule {
    #[default]
    NonZero,
    EvenOdd,
}

/// A single geometric primitive or path command inside an [`SvgScene`].
#[derive(Debug, Clone, PartialEq)]
pub enum SvgShape {
    /// SVG `<path d="...">` command string supporting `M/m/L/l/H/h/V/v/C/c/S/s/Q/q/T/t/Z/z`.
    Path(String),
    /// SVG `<rect x y width height rx ry />`.
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        rx: f32,
        ry: f32,
    },
    /// SVG `<circle cx cy r />`.
    Circle { cx: f32, cy: f32, r: f32 },
    /// SVG `<ellipse cx cy rx ry />`.
    Ellipse { cx: f32, cy: f32, rx: f32, ry: f32 },
    /// SVG `<line x1 y1 x2 y2 />`.
    Line { x1: f32, y1: f32, x2: f32, y2: f32 },
    /// SVG `<polyline points="..." />` (open path).
    Polyline(Vec<(f32, f32)>),
    /// SVG `<polygon points="..." />` (closed path).
    Polygon(Vec<(f32, f32)>),
}

/// Vector SVG scene styled via Tailwind `fill-*`, `stroke-*`, and `stroke-<n>` utilities.
#[derive(Debug, Clone, PartialEq)]
pub struct SvgScene {
    pub view_box: (f32, f32, f32, f32),
    pub shapes: Vec<SvgShape>,
    pub line_cap: SvgLineCap,
    pub line_join: SvgLineJoin,
    pub fill_rule: SvgFillRule,
}

impl SvgScene {
    /// Creates a new SVG scene with `viewBox="0 0 width height"`.
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            view_box: (0.0, 0.0, width.max(1e-3), height.max(1e-3)),
            shapes: Vec::new(),
            line_cap: SvgLineCap::Butt,
            line_join: SvgLineJoin::Miter,
            fill_rule: SvgFillRule::NonZero,
        }
    }

    /// Creates a new SVG scene with an explicit `viewBox="min_x min_y width height"`.
    pub fn with_view_box(min_x: f32, min_y: f32, width: f32, height: f32) -> Self {
        Self {
            view_box: (min_x, min_y, width.max(1e-3), height.max(1e-3)),
            shapes: Vec::new(),
            line_cap: SvgLineCap::Butt,
            line_join: SvgLineJoin::Miter,
            fill_rule: SvgFillRule::NonZero,
        }
    }

    pub fn path(mut self, d: impl Into<String>) -> Self {
        self.shapes.push(SvgShape::Path(d.into()));
        self
    }

    pub fn rect(mut self, x: f32, y: f32, w: f32, h: f32) -> Self {
        self.shapes.push(SvgShape::Rect {
            x,
            y,
            w,
            h,
            rx: 0.0,
            ry: 0.0,
        });
        self
    }

    pub fn rounded_rect(mut self, x: f32, y: f32, w: f32, h: f32, rx: f32, ry: f32) -> Self {
        self.shapes.push(SvgShape::Rect { x, y, w, h, rx, ry });
        self
    }

    pub fn circle(mut self, cx: f32, cy: f32, r: f32) -> Self {
        self.shapes.push(SvgShape::Circle { cx, cy, r });
        self
    }

    pub fn ellipse(mut self, cx: f32, cy: f32, rx: f32, ry: f32) -> Self {
        self.shapes.push(SvgShape::Ellipse { cx, cy, rx, ry });
        self
    }

    pub fn line(mut self, x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
        self.shapes.push(SvgShape::Line { x1, y1, x2, y2 });
        self
    }

    pub fn polyline(mut self, points: impl Into<Vec<(f32, f32)>>) -> Self {
        self.shapes.push(SvgShape::Polyline(points.into()));
        self
    }

    pub fn polygon(mut self, points: impl Into<Vec<(f32, f32)>>) -> Self {
        self.shapes.push(SvgShape::Polygon(points.into()));
        self
    }

    pub fn line_cap(mut self, cap: SvgLineCap) -> Self {
        self.line_cap = cap;
        self
    }

    pub fn line_join(mut self, join: SvgLineJoin) -> Self {
        self.line_join = join;
        self
    }

    pub fn fill_rule(mut self, rule: SvgFillRule) -> Self {
        self.fill_rule = rule;
        self
    }

    /// Emits standard `<svg ...>...</svg>` inner shape markup for HTML parity or export.
    pub fn shapes_html(&self) -> String {
        let mut out = String::new();
        for shape in &self.shapes {
            match shape {
                SvgShape::Path(d) => out.push_str(&format!(r#"<path d="{d}" />"#)),
                SvgShape::Rect { x, y, w, h, rx, ry } => {
                    if *rx > 0.0 || *ry > 0.0 {
                        out.push_str(&format!(
                            r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{rx}" ry="{ry}" />"#
                        ));
                    } else {
                        out.push_str(&format!(
                            r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" />"#
                        ));
                    }
                }
                SvgShape::Circle { cx, cy, r } => {
                    out.push_str(&format!(r#"<circle cx="{cx}" cy="{cy}" r="{r}" />"#));
                }
                SvgShape::Ellipse { cx, cy, rx, ry } => {
                    out.push_str(&format!(
                        r#"<ellipse cx="{cx}" cy="{cy}" rx="{rx}" ry="{ry}" />"#
                    ));
                }
                SvgShape::Line { x1, y1, x2, y2 } => {
                    out.push_str(&format!(
                        r#"<line x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}" />"#
                    ));
                }
                SvgShape::Polyline(pts) => {
                    let s: Vec<String> = pts.iter().map(|(x, y)| format!("{x},{y}")).collect();
                    out.push_str(&format!(r#"<polyline points="{}" />"#, s.join(" ")));
                }
                SvgShape::Polygon(pts) => {
                    let s: Vec<String> = pts.iter().map(|(x, y)| format!("{x},{y}")).collect();
                    out.push_str(&format!(r#"<polygon points="{}" />"#, s.join(" ")));
                }
            }
        }
        out
    }
}

/// Resolved SVG paint mode stored inside [`IssSvg`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum ResolvedPaint {
    None,
    Current,
    Color(Color),
}

impl ResolvedPaint {
    fn from_style(paint: Option<SvgPaint>, default_black: bool, text_color: Option<Color>) -> Self {
        match paint {
            None => {
                if default_black {
                    Self::Color(Color::BLACK)
                } else {
                    Self::None
                }
            }
            Some(SvgPaint::None) => Self::None,
            Some(SvgPaint::Current) => match text_color {
                Some(c) => Self::Color(c),
                None => Self::Current,
            },
            Some(SvgPaint::Inherit) => match text_color {
                Some(c) => Self::Color(c),
                None if default_black => Self::Color(Color::BLACK),
                None => Self::None,
            },
            Some(SvgPaint::Color(c)) => Self::Color(to_iced_color(c)),
        }
    }

    #[inline]
    fn resolve(self, inherited_text: Color, inh_op: f32) -> Option<Color> {
        match self {
            Self::None => None,
            Self::Current => (inherited_text.a > 0.0).then_some(inherited_text),
            Self::Color(mut c) => {
                if inh_op < 0.999 {
                    c.a = (c.a * inh_op).clamp(0.0, 1.0);
                }
                (c.a > 0.0).then_some(c)
            }
        }
    }
}

/// Custom vector SVG widget rendering [`SvgScene`] with full simultaneous `fill`, `stroke`,
/// and `stroke-width` support, including dynamic `dark:*`/selector/`@theme` resolution and
/// inherited `renderer::Style::text_color` (`currentColor`).
pub struct IssSvg {
    pub(super) scene: SvgScene,
    #[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
    pub(super) scene_hash: u64,
    pub(super) width: Length,
    pub(super) height: Length,
    pub(super) fill: ResolvedPaint,
    pub(super) stroke: ResolvedPaint,
    pub(super) stroke_width: f32,
    pub(super) box_handles_opacity: bool,
    pub(super) dynamic_style: Option<Box<iss_core::IssStyle>>,
}

impl IssSvg {
    #[allow(clippy::too_many_arguments)]
    fn new(
        scene: SvgScene,
        width: Length,
        height: Length,
        fill: ResolvedPaint,
        stroke: ResolvedPaint,
        stroke_width: f32,
        box_handles_opacity: bool,
        dynamic_style: Option<Box<iss_core::IssStyle>>,
    ) -> Self {
        #[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
        let scene_hash = hash_svg_scene(&scene);
        Self {
            scene,
            #[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
            scene_hash,
            width,
            height,
            fill,
            stroke,
            stroke_width,
            box_handles_opacity,
            dynamic_style,
        }
    }
}

#[cfg(any(feature = "tiny-skia", all(feature = "wgpu", test)))]
pub(super) const MAX_SVG_CACHE_ENTRIES: usize = 64;

#[cfg(feature = "wgpu")]
const MAX_SVG_WGPU_IMAGE_CACHE_ENTRIES: usize = 512;
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
pub(super) const MAX_RASTER_DIM: u32 = 4096;

#[cfg(feature = "wgpu")]
const MIN_SVG_WGPU_IMAGE_CACHE_BYTES: usize = 16 * 1024 * 1024;
#[cfg(feature = "wgpu")]
const MAX_SVG_WGPU_IMAGE_CACHE_BYTES: usize = 64 * 1024 * 1024;

#[cfg(feature = "wgpu")]
#[inline]
fn svg_wgpu_cache_budget_bytes(dpr: f32) -> usize {
    let d = f64::from(dpr.clamp(1.0, 3.0));
    let scaled = ((MIN_SVG_WGPU_IMAGE_CACHE_BYTES as f64) * d * d).round() as usize;
    scaled.clamp(MIN_SVG_WGPU_IMAGE_CACHE_BYTES, MAX_SVG_WGPU_IMAGE_CACHE_BYTES)
}

#[cfg(feature = "wgpu")]
#[derive(Clone, Copy, PartialEq, Eq)]
struct SvgWgpuImageCacheKey {
    w_px: u32,
    h_px: u32,
    fill_rgba: Option<[u8; 4]>,
    stroke_rgba: Option<[u8; 4]>,
    stroke_width_bits: u32,
    scene_hash: u64,
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
#[derive(Clone)]
pub(crate) enum ParsedSvgHandleEntry {
    Pure(Arc<raster::ParsedSvgXml>),
    Fallback,
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
const MAX_PARSED_SVG_HANDLE_CACHE: usize = 128;

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
fn lookup_or_parse_svg_handle(handle: &widget_svg::Handle) -> ParsedSvgHandleEntry {
    let id = handle.id();
    crate::frame_context::FrameContext::with(|ctx| {
        let mut cache = ctx.parsed_svg_handle_cache.borrow_mut();
        if let Some(pos) = cache.iter().position(|(k, _)| *k == id) {
            let last = cache.len() - 1;
            if pos != last {
                cache[pos..].rotate_left(1);
            }
            return cache[last].1.clone();
        }
        drop(cache);

        let entry = match handle.data() {
            adv_svg::Data::Bytes(bytes) => {
                if bytes.starts_with(&[0x1f, 0x8b]) {
                    ParsedSvgHandleEntry::Fallback
                } else {
                    std::str::from_utf8(bytes)
                        .ok()
                        .and_then(raster::parse_svg_xml_pure)
                        .map(|p| ParsedSvgHandleEntry::Pure(Arc::new(p)))
                        .unwrap_or(ParsedSvgHandleEntry::Fallback)
                }
            }
            adv_svg::Data::Path(path) => {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    std::fs::read_to_string(path)
                        .ok()
                        .and_then(|s| raster::parse_svg_xml_pure(&s))
                        .map(|p| ParsedSvgHandleEntry::Pure(Arc::new(p)))
                        .unwrap_or(ParsedSvgHandleEntry::Fallback)
                }
                #[cfg(target_arch = "wasm32")]
                {
                    let _ = path;
                    ParsedSvgHandleEntry::Fallback
                }
            }
        };

        let mut cache = ctx.parsed_svg_handle_cache.borrow_mut();
        if cache.len() >= MAX_PARSED_SVG_HANDLE_CACHE {
            cache.remove(0);
        }
        cache.push((id, entry.clone()));
        entry
    })
}

#[cfg(feature = "wgpu")]
static NEXT_SVG_RASTER_CACHE_KEY: AtomicU64 = AtomicU64::new(1);

#[cfg(feature = "wgpu")]
#[inline]
fn next_svg_raster_cache_key() -> u64 {
    NEXT_SVG_RASTER_CACHE_KEY.fetch_add(1, Ordering::Relaxed)
}

#[cfg(feature = "wgpu")]
struct CachedSvgRgba {
    cache_key: u64,
    rgba: Arc<[u8]>,
    crop_x: u32,
    crop_y: u32,
    w_px: u32,
    h_px: u32,
}

#[cfg(feature = "wgpu")]
struct CachedSvgWgpuImageEntry {
    key: SvgWgpuImageCacheKey,
    cache_key: u64,
    rgba: Arc<[u8]>,
    crop_x: u32,
    crop_y: u32,
    w_px: u32,
    h_px: u32,
    byte_size: usize,
    last_used_frame: u64,
}

#[cfg(feature = "wgpu")]
pub(crate) struct SvgWgpuImageCache {
    entries: Vec<CachedSvgWgpuImageEntry>,
    total_bytes: usize,
    frame_index: u64,
    last_budget_bytes: usize,
}

#[cfg(feature = "wgpu")]
impl SvgWgpuImageCache {
    pub(crate) const fn new() -> Self {
        Self {
            entries: Vec::new(),
            total_bytes: 0,
            frame_index: 0,
            last_budget_bytes: MIN_SVG_WGPU_IMAGE_CACHE_BYTES,
        }
    }

    pub(crate) fn end_frame(&mut self) {
        self.frame_index = self.frame_index.wrapping_add(1);
        let prev_frame = self.frame_index.saturating_sub(1);
        while self.entries.len() > MAX_SVG_WGPU_IMAGE_CACHE_ENTRIES
            || self.total_bytes > self.last_budget_bytes
        {
            let Some(pos) = self
                .entries
                .iter()
                .position(|e| e.last_used_frame < prev_frame)
            else {
                break;
            };
            let evicted = self.entries.remove(pos);
            self.total_bytes = self.total_bytes.saturating_sub(evicted.byte_size);
        }
    }
}

#[cfg(all(test, feature = "wgpu"))]
#[derive(Clone, Copy, PartialEq, Eq)]
struct SvgWgpuCacheKey {
    fill_rgba: Option<[u8; 4]>,
    stroke_rgba: Option<[u8; 4]>,
    stroke_width_bits: u32,
    scene_hash: u64,
}

#[cfg(all(test, feature = "wgpu"))]
pub(crate) struct CachedSvgWgpuEntry {
    key: SvgWgpuCacheKey,
    handle: widget_svg::Handle,
}

/// Returns `(hits, misses)` for the thread-local `wgpu` SVG LRU cache.
#[cfg(feature = "wgpu")]
#[doc(hidden)]
pub fn _svg_wgpu_cache_stats() -> (u64, u64) {
    crate::frame_context::FrameContext::with(|ctx| {
        (
            ctx.backend.wgpu.svg_wgpu_cache_hits.get(),
            ctx.backend.wgpu.svg_wgpu_cache_misses.get(),
        )
    })
}

#[cfg(feature = "wgpu")]
#[allow(clippy::too_many_arguments)]
fn rasterize_svg_wgpu_cached(
    scene: &SvgScene,
    scene_hash: u64,
    w_px: u32,
    h_px: u32,
    dpr: f32,
    fill: Option<Color>,
    stroke: Option<Color>,
    stroke_width: f32,
) -> Option<CachedSvgRgba> {
    let (vx, vy, vw, vh) = scene.view_box;
    if !vx.is_finite()
        || !vy.is_finite()
        || !vw.is_finite()
        || !vh.is_finite()
        || vw <= 1e-6
        || vh <= 1e-6
        || w_px == 0
        || h_px == 0
    {
        return None;
    }
    let w_px = w_px.min(MAX_RASTER_DIM);
    let h_px = h_px.min(MAX_RASTER_DIM);
    let eff_sw = if stroke.is_some() && stroke_width > 0.0 {
        stroke_width
    } else {
        0.0
    };
    let key = SvgWgpuImageCacheKey {
        w_px,
        h_px,
        fill_rgba: fill.map(color_to_rgba8),
        stroke_rgba: stroke.filter(|_| eff_sw > 0.0).map(color_to_rgba8),
        stroke_width_bits: if eff_sw == 0.0 { 0 } else { eff_sw.to_bits() },
        scene_hash,
    };

    get_or_insert_svg_wgpu_rgba(key, dpr, || {
        let (ink, rgba) =
            rasterize_svg_scene_cropped_rgba(scene, w_px, h_px, fill, stroke, eff_sw)?;
        Some((ink.x0(), ink.y0(), ink.width(), ink.height(), rgba))
    })
}

#[cfg(feature = "wgpu")]
fn rasterize_svg_handle_wgpu_cached(
    parsed: &raster::ParsedSvgXml,
    handle_id: u64,
    w_px: u32,
    h_px: u32,
    dpr: f32,
    tint: Option<Color>,
) -> Option<CachedSvgRgba> {
    if w_px == 0 || h_px == 0 {
        return None;
    }
    let w_px = w_px.min(MAX_RASTER_DIM);
    let h_px = h_px.min(MAX_RASTER_DIM);
    let key = SvgWgpuImageCacheKey {
        w_px,
        h_px,
        fill_rgba: tint.map(color_to_rgba8),
        stroke_rgba: None,
        stroke_width_bits: u32::MAX,
        scene_hash: handle_id ^ 0x5A17_A9B3_12C4_8D3E,
    };
    get_or_insert_svg_wgpu_rgba(key, dpr, || {
        let rgba = rasterize_parsed_svg_xml_rgba(parsed, w_px, h_px, tint)?;
        Some((0, 0, w_px, h_px, rgba))
    })
}

#[cfg(feature = "wgpu")]
fn get_or_insert_svg_wgpu_rgba(
    key: SvgWgpuImageCacheKey,
    dpr: f32,
    raster_fn: impl FnOnce() -> Option<(u32, u32, u32, u32, Vec<u8>)>,
) -> Option<CachedSvgRgba> {
    let budget = svg_wgpu_cache_budget_bytes(dpr);
    crate::frame_context::FrameContext::with(|ctx| {
        let mut cache = ctx.backend.wgpu.svg_wgpu_image_cache.borrow_mut();
        cache.last_budget_bytes = budget;
        let cur_frame = cache.frame_index;
        if let Some(pos) = cache.entries.iter().position(|e| e.key == key) {
            let last = cache.entries.len() - 1;
            if pos != last {
                cache.entries[pos..].rotate_left(1);
            }
            cache.entries[last].last_used_frame = cur_frame;
            ctx.backend
                .wgpu
                .svg_wgpu_cache_hits
                .set(ctx.backend.wgpu.svg_wgpu_cache_hits.get() + 1);
            let e = &cache.entries[last];
            return Some(CachedSvgRgba {
                cache_key: e.cache_key,
                rgba: Arc::clone(&e.rgba),
                crop_x: e.crop_x,
                crop_y: e.crop_y,
                w_px: e.w_px,
                h_px: e.h_px,
            });
        }
        drop(cache);

        ctx.backend
            .wgpu
            .svg_wgpu_cache_misses
            .set(ctx.backend.wgpu.svg_wgpu_cache_misses.get() + 1);
        let (crop_x, crop_y, out_w, out_h, raw_rgba) = raster_fn()?;
        let rgba: Arc<[u8]> = Arc::from(raw_rgba);
        let byte_size = (out_w as usize)
            .saturating_mul(out_h as usize)
            .saturating_mul(4);
        let cache_key = if byte_size <= budget {
            let k = next_svg_raster_cache_key();
            let mut cache = ctx.backend.wgpu.svg_wgpu_image_cache.borrow_mut();
            let cur_frame = cache.frame_index;
            cache.last_budget_bytes = budget;
            // Current-frame eviction protection: never evict entries touched in `cur_frame`,
            // preventing intra-frame ping-pong thrashing when multiple SVGs share a frame.
            while !cache.entries.is_empty()
                && (cache.entries.len() >= MAX_SVG_WGPU_IMAGE_CACHE_ENTRIES
                    || cache.total_bytes.saturating_add(byte_size) > budget)
            {
                let Some(pos) = cache
                    .entries
                    .iter()
                    .position(|e| e.last_used_frame != cur_frame)
                else {
                    break;
                };
                let evicted = cache.entries.remove(pos);
                cache.total_bytes = cache.total_bytes.saturating_sub(evicted.byte_size);
            }
            cache.total_bytes = cache.total_bytes.saturating_add(byte_size);
            cache.entries.push(CachedSvgWgpuImageEntry {
                key,
                cache_key: k,
                rgba: Arc::clone(&rgba),
                crop_x,
                crop_y,
                w_px: out_w,
                h_px: out_h,
                byte_size,
                last_used_frame: cur_frame,
            });
            k
        } else {
            0
        };
        Some(CachedSvgRgba {
            cache_key,
            rgba,
            crop_x,
            crop_y,
            w_px: out_w,
            h_px: out_h,
        })
    })
}

#[cfg(all(test, feature = "wgpu"))]
fn format_svg_color_attrs(prefix: &str, color: Option<Color>, out: &mut String) {
    use std::fmt::Write as _;
    match color {
        None => {
            let _ = write!(out, r#" {prefix}="none""#);
        }
        Some(c) => {
            let [r, g, b, a] = color_to_rgba8(c);
            let _ = write!(out, r##" {prefix}="#{r:02x}{g:02x}{b:02x}""##);
            if a < 255 {
                let op = f32::from(a) / 255.0;
                let _ = write!(out, r#" {prefix}-opacity="{op:.4}""#);
            }
        }
    }
}

#[cfg(all(test, feature = "wgpu"))]
fn build_svg_wgpu_document(
    scene: &SvgScene,
    fill: Option<Color>,
    stroke: Option<Color>,
    stroke_width: f32,
) -> Vec<u8> {
    use std::fmt::Write as _;
    let (vx, vy, vw, vh) = scene.view_box;
    let line_cap = match scene.line_cap {
        SvgLineCap::Butt => "butt",
        SvgLineCap::Round => "round",
        SvgLineCap::Square => "square",
    };
    let line_join = match scene.line_join {
        SvgLineJoin::Miter => "miter",
        SvgLineJoin::Round => "round",
        SvgLineJoin::Bevel => "bevel",
    };
    let fill_rule = match scene.fill_rule {
        SvgFillRule::NonZero => "nonzero",
        SvgFillRule::EvenOdd => "evenodd",
    };
    let eff_stroke = stroke.filter(|_| stroke_width > 0.0);

    let mut doc = String::with_capacity(256);
    let _ = write!(
        doc,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{vw}" height="{vh}" viewBox="{vx} {vy} {vw} {vh}" stroke-linecap="{line_cap}" stroke-linejoin="{line_join}" fill-rule="{fill_rule}""#
    );
    format_svg_color_attrs("fill", fill, &mut doc);
    format_svg_color_attrs("stroke", eff_stroke, &mut doc);
    if eff_stroke.is_some() {
        let _ = write!(doc, r#" stroke-width="{stroke_width}""#);
    }
    doc.push('>');
    doc.push_str(&scene.shapes_html());
    doc.push_str("</svg>");
    doc.into_bytes()
}

#[cfg(all(test, feature = "wgpu"))]
fn build_svg_wgpu_handle_cached(
    scene: &SvgScene,
    scene_hash: u64,
    fill: Option<Color>,
    stroke: Option<Color>,
    stroke_width: f32,
) -> Option<widget_svg::Handle> {
    let (_, _, vw, vh) = scene.view_box;
    if vw <= 1e-6 || vh <= 1e-6 {
        return None;
    }
    let eff_sw = if stroke.is_some() && stroke_width > 0.0 {
        stroke_width
    } else {
        0.0
    };
    let key = SvgWgpuCacheKey {
        fill_rgba: fill.map(color_to_rgba8),
        stroke_rgba: stroke.filter(|_| eff_sw > 0.0).map(color_to_rgba8),
        stroke_width_bits: if eff_sw == 0.0 { 0 } else { eff_sw.to_bits() },
        scene_hash,
    };

    crate::frame_context::FrameContext::with(|ctx| {
        let mut cache = ctx.backend.wgpu.svg_wgpu_handle_cache.borrow_mut();
        if let Some(pos) = cache.iter().position(|e| e.key == key) {
            let last = cache.len() - 1;
            if pos != last {
                cache[pos..].rotate_left(1);
            }
            ctx.backend
                .wgpu
                .svg_wgpu_cache_hits
                .set(ctx.backend.wgpu.svg_wgpu_cache_hits.get() + 1);
            return Some(cache[last].handle.clone());
        }

        ctx.backend
            .wgpu
            .svg_wgpu_cache_misses
            .set(ctx.backend.wgpu.svg_wgpu_cache_misses.get() + 1);
        let bytes = build_svg_wgpu_document(scene, fill, stroke, eff_sw);
        let handle = widget_svg::Handle::from_memory(bytes);
        if cache.len() >= MAX_SVG_CACHE_ENTRIES {
            cache.remove(0);
        }
        cache.push(CachedSvgWgpuEntry {
            key,
            handle: handle.clone(),
        });
        Some(handle)
    })
}

#[cfg(feature = "tiny-skia")]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct SvgCacheKey {
    pub(super) w_px: u32,
    pub(super) h_px: u32,
    pub(super) fill_rgba: Option<[u8; 4]>,
    pub(super) stroke_rgba: Option<[u8; 4]>,
    pub(super) stroke_width_bits: u32,
    pub(super) scene_hash: u64,
}

#[cfg(feature = "tiny-skia")]
pub(crate) struct CachedSvgEntry {
    pub(super) key: SvgCacheKey,
    pub(super) handle: widget_image::Handle,
    pub(super) byte_size: usize,
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
#[inline]
fn fnv1a_bytes(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(0x1000_0000_01b3);
    }
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
#[inline]
fn fnv1a_f32(hash: &mut u64, v: f32) {
    // Normalize -0.0 to +0.0 for deterministic cache keys.
    let bits = if v == 0.0 { 0u32 } else { v.to_bits() };
    fnv1a_bytes(hash, &bits.to_le_bytes());
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
pub(super) fn hash_svg_scene(scene: &SvgScene) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    fnv1a_f32(&mut h, scene.view_box.0);
    fnv1a_f32(&mut h, scene.view_box.1);
    fnv1a_f32(&mut h, scene.view_box.2);
    fnv1a_f32(&mut h, scene.view_box.3);
    let flags_byte = ((scene.line_cap as u8) & 0x3)
        | (((scene.line_join as u8) & 0x3) << 2)
        | (((scene.fill_rule as u8) & 0x3) << 4);
    fnv1a_bytes(&mut h, &[flags_byte]);
    fnv1a_bytes(&mut h, &(scene.shapes.len() as u32).to_le_bytes());
    for shape in &scene.shapes {
        match shape {
            SvgShape::Path(d) => {
                fnv1a_bytes(&mut h, &[1]);
                fnv1a_bytes(&mut h, &(d.len() as u32).to_le_bytes());
                fnv1a_bytes(&mut h, d.as_bytes());
            }
            SvgShape::Rect { x, y, w, h: rh, rx, ry } => {
                fnv1a_bytes(&mut h, &[2]);
                fnv1a_f32(&mut h, *x);
                fnv1a_f32(&mut h, *y);
                fnv1a_f32(&mut h, *w);
                fnv1a_f32(&mut h, *rh);
                fnv1a_f32(&mut h, *rx);
                fnv1a_f32(&mut h, *ry);
            }
            SvgShape::Circle { cx, cy, r } => {
                fnv1a_bytes(&mut h, &[3]);
                fnv1a_f32(&mut h, *cx);
                fnv1a_f32(&mut h, *cy);
                fnv1a_f32(&mut h, *r);
            }
            SvgShape::Ellipse { cx, cy, rx, ry } => {
                fnv1a_bytes(&mut h, &[4]);
                fnv1a_f32(&mut h, *cx);
                fnv1a_f32(&mut h, *cy);
                fnv1a_f32(&mut h, *rx);
                fnv1a_f32(&mut h, *ry);
            }
            SvgShape::Line { x1, y1, x2, y2 } => {
                fnv1a_bytes(&mut h, &[5]);
                fnv1a_f32(&mut h, *x1);
                fnv1a_f32(&mut h, *y1);
                fnv1a_f32(&mut h, *x2);
                fnv1a_f32(&mut h, *y2);
            }
            SvgShape::Polyline(pts) => {
                fnv1a_bytes(&mut h, &[6]);
                fnv1a_bytes(&mut h, &(pts.len() as u32).to_le_bytes());
                for &(x, y) in pts {
                    fnv1a_f32(&mut h, x);
                    fnv1a_f32(&mut h, y);
                }
            }
            SvgShape::Polygon(pts) => {
                fnv1a_bytes(&mut h, &[7]);
                fnv1a_bytes(&mut h, &(pts.len() as u32).to_le_bytes());
                for &(x, y) in pts {
                    fnv1a_f32(&mut h, x);
                    fnv1a_f32(&mut h, y);
                }
            }
        }
    }
    h
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
#[inline]
pub(super) fn color_to_rgba8(c: Color) -> [u8; 4] {
    [
        (c.r * 255.0).round().clamp(0.0, 255.0) as u8,
        (c.g * 255.0).round().clamp(0.0, 255.0) as u8,
        (c.b * 255.0).round().clamp(0.0, 255.0) as u8,
        (c.a * 255.0).round().clamp(0.0, 255.0) as u8,
    ]
}


#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct IssSvgTreeState {
    #[cfg(feature = "wgpu")]
    pub(crate) visual_hash: u64,
    #[cfg(feature = "wgpu")]
    pub(crate) is_dynamic: bool,
    pub(crate) hovered: bool,
    pub(crate) pressed: bool,
}

#[cfg(feature = "wgpu")]
#[inline]
pub(crate) fn iss_svg_visual_hash(tree: &Tree) -> Option<u64> {
    if tree.tag == iced::advanced::widget::tree::Tag::of::<IssSvgTreeState>() {
        let st = tree.state.downcast_ref::<IssSvgTreeState>();
        let mut h = st.visual_hash;
        if st.is_dynamic {
            h ^= u64::from(crate::selector_ctx::current_effective_dark())
                | (u64::from(st.hovered) << 1)
                | (u64::from(st.pressed) << 2);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
            h ^= crate::theme_scope::current_theme_stack_hash();
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        Some(h)
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct IssSvgHandleState {
    hovered: bool,
    pressed: bool,
}

impl IssSvg {
    #[cfg(feature = "wgpu")]
    fn compute_visual_hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mix = |h: &mut u64, v: u64| {
            *h ^= v;
            *h = h.wrapping_mul(0x0000_0100_0000_01b3);
        };
        #[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
        mix(&mut h, self.scene_hash);
        let mix_paint = |h: &mut u64, p: ResolvedPaint| match p {
            ResolvedPaint::None => mix(h, 2),
            ResolvedPaint::Current => mix(h, 3),
            ResolvedPaint::Color(c) => {
                mix(h, 4);
                mix(h, u64::from(c.r.to_bits()));
                mix(h, u64::from(c.g.to_bits()));
                mix(h, u64::from(c.b.to_bits()));
                mix(h, u64::from(c.a.to_bits()));
            }
        };
        mix_paint(&mut h, self.fill);
        mix_paint(&mut h, self.stroke);
        mix(&mut h, u64::from(self.stroke_width.to_bits()));
        if self.dynamic_style.is_some() {
            mix(&mut h, 0x9e37_79b9_7f4a_7c15);
            let tc: u64 = match crate::theme_scope::current_theme_scope() {
                None => 0,
                Some(false) => 1,
                Some(true) => 2,
            };
            mix(&mut h, tc);
            mix(&mut h, u64::from(crate::selector_ctx::current_effective_dark()));
            mix(&mut h, crate::theme_scope::current_theme_stack_hash());
        }
        h
    }
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer> for IssSvg
where
    Renderer: iced::advanced::text::Renderer<Font = iced::font::Font>
        + adv_image::Renderer<Handle = widget_image::Handle>
        + 'static,
{
    fn tag(&self) -> iced::advanced::widget::tree::Tag {
        iced::advanced::widget::tree::Tag::of::<IssSvgTreeState>()
    }

    fn state(&self) -> iced::advanced::widget::tree::State {
        iced::advanced::widget::tree::State::new(IssSvgTreeState {
            #[cfg(feature = "wgpu")]
            visual_hash: self.compute_visual_hash(),
            #[cfg(feature = "wgpu")]
            is_dynamic: self.dynamic_style.is_some(),
            hovered: false,
            pressed: false,
        })
    }

    fn diff(&self, tree: &mut Tree) {
        #[cfg(feature = "wgpu")]
        {
            let st = tree.state.downcast_mut::<IssSvgTreeState>();
            st.visual_hash = self.compute_visual_hash();
            st.is_dynamic = self.dynamic_style.is_some();
        }
        #[cfg(not(feature = "wgpu"))]
        let _ = tree;
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        #[cfg(feature = "wgpu")]
        {
            let st = tree.state.downcast_mut::<IssSvgTreeState>();
            st.visual_hash = self.compute_visual_hash();
            st.is_dynamic = self.dynamic_style.is_some();
        }
        #[cfg(not(feature = "wgpu"))]
        let _ = tree;
        let intrinsic = Size::new(self.scene.view_box.2, self.scene.view_box.3);
        // Never stretch an explicitly sized (`Length::Fixed`) SVG upward to a parent's tight
        // minimum constraint (e.g. a `w-10 h-10` button or box): clamp only to `limits.max()`.
        let w = match self.width {
            Length::Fixed(px) => px.min(limits.max().width).max(0.0),
            other => limits.resolve(other, Length::Shrink, intrinsic).width,
        };
        let h = match self.height {
            Length::Fixed(px) => px.min(limits.max().height).max(0.0),
            other => limits.resolve(Length::Shrink, other, intrinsic).height,
        };
        layout::Node::new(Size::new(w, h))
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &iced::Event,
        layout: Layout<'_>,
        cursor: iced::mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn iced::advanced::Clipboard,
        shell: &mut iced::advanced::Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        if self.dynamic_style.is_none() {
            return;
        }
        let st = tree.state.downcast_mut::<IssSvgTreeState>();
        let hovered = cursor.is_over(layout.bounds());
        let mut pressed = st.pressed;
        match event {
            iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left))
                if hovered =>
            {
                pressed = true;
            }
            iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left))
            | iced::Event::Mouse(iced::mouse::Event::CursorLeft) => {
                pressed = false;
            }
            _ => {}
        }
        if st.hovered != hovered || st.pressed != pressed {
            st.hovered = hovered;
            st.pressed = pressed;
            shell.request_redraw();
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: iced::mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        if bounds.width < 0.5 || bounds.height < 0.5 {
            return;
        }
        let inh_op = crate::effects::current_inherited_fallback_opacity();
        let (fill, stroke, stroke_width) = if let Some(ref base) = self.dynamic_style {
            let st = tree.state.downcast_ref::<IssSvgTreeState>();
            let pe_suppressed = crate::interactivity::is_pointer_events_suppressed();
            let hovered = !pe_suppressed && (st.hovered || cursor.is_over(bounds));
            let mut self_f = iss_core::NodeStateFlags::ENABLED;
            if hovered {
                self_f = self_f.union(iss_core::NodeStateFlags::HOVER);
            }
            if !pe_suppressed && st.pressed {
                self_f = self_f.union(iss_core::NodeStateFlags::ACTIVE);
            }
            let (ctx, desc_ops, direct_ops) =
                crate::selector_ctx::snapshot_current_selector_env_with_theme(
                    self_f,
                    &[],
                    iss_core::NodeStateFlags::NONE,
                    &[],
                    false,
                    0,
                );
            let eff =
                crate::selector_ctx::resolve_cascaded_style(base, &ctx, &desc_ops, &direct_ops);
            let sref = eff.as_style_ref();
            if sref.is_hidden() {
                return;
            }
            let text_col = sref.text_color().map(to_iced_color);
            let own_op = if self.box_handles_opacity {
                1.0
            } else {
                sref.opacity().unwrap_or(1.0).clamp(0.0, 1.0)
            };
            let eff_op = (inh_op * own_op).clamp(0.0, 1.0);
            (
                ResolvedPaint::from_style(sref.svg_fill(), true, text_col)
                    .resolve(style.text_color, eff_op),
                ResolvedPaint::from_style(sref.svg_stroke(), false, text_col)
                    .resolve(style.text_color, eff_op),
                sref.svg_stroke_width().unwrap_or(1.0),
            )
        } else {
            (
                self.fill.resolve(style.text_color, inh_op),
                self.stroke.resolve(style.text_color, inh_op),
                self.stroke_width,
            )
        };

        if fill.is_none() && !(stroke.is_some() && stroke_width > 0.0) {
            return;
        }

        // Pure-Rust 4x4 SSAA + analytical stroke rasterization directly to ISS's synchronous
        // `IssGpuPrimitive::blit_rgba` pipeline + shared `GpuDeviceContext` SVG texture cache:
        // bypasses `iced_wgpu`'s 2 MiB async upload cutoff, sublayer-4 image ordering split,
        // and `usvg::fontdb::Database::load_system_fonts()` disk scan.
        #[cfg(feature = "wgpu")]
        if crate::backend::is_wgpu_renderer(renderer) {
            if !bounds.width.is_finite() || !bounds.height.is_finite() {
                return;
            }
            let dpr = crate::effects::current_render_scale().clamp(1.0, 3.0);
            let w_px = (bounds.width * dpr)
                .round()
                .clamp(1.0, MAX_RASTER_DIM as f32) as u32;
            let h_px = (bounds.height * dpr)
                .round()
                .clamp(1.0, MAX_RASTER_DIM as f32) as u32;
            if let Some(raster) = rasterize_svg_wgpu_cached(
                &self.scene,
                self.scene_hash,
                w_px,
                h_px,
                dpr,
                fill,
                stroke,
                stroke_width,
            ) {
                let base_x = (bounds.x * dpr).round();
                let base_y = (bounds.y * dpr).round();
                let draw_bounds = Rectangle {
                    x: (base_x + raster.crop_x as f32) / dpr,
                    y: (base_y + raster.crop_y as f32) / dpr,
                    width: (raster.w_px as f32) / dpr,
                    height: (raster.h_px as f32) / dpr,
                };
                if let Some(clip_bounds) = bounds.intersection(viewport) {
                    crate::frame_context::FrameContext::with(|ctx| {
                        let mut builder =
                            crate::paint_plan::PaintPlanBuilder::from_plan(ctx.take_paint_plan());
                        builder.draw_svg(crate::paint_plan::SvgPaintOp::RasterRgba {
                            cache_key: raster.cache_key,
                            rgba: raster.rgba,
                            width_px: raster.w_px,
                            height_px: raster.h_px,
                            bounds: draw_bounds,
                            clip_bounds,
                            opacity: 1.0,
                            linear_filter: true,
                        });
                        let plan = builder.finish();
                        crate::backend::execute_plan(renderer, &plan, ctx, |_slot, _r| {});
                        ctx.recycle_paint_plan(plan);
                    });
                }
            }
            return;
        }

        #[cfg(feature = "tiny-skia")]
        {
            let _ = viewport;
            if !bounds.width.is_finite() || !bounds.height.is_finite() {
                return;
            }
            let dpr = crate::effects::current_render_scale().clamp(1.0, 3.0);
            let w_px = (bounds.width * dpr)
                .round()
                .clamp(1.0, MAX_RASTER_DIM as f32) as u32;
            let h_px = (bounds.height * dpr)
                .round()
                .clamp(1.0, MAX_RASTER_DIM as f32) as u32;
            if let Some(handle) = rasterize_svg_scene_cached(
                &self.scene,
                self.scene_hash,
                w_px,
                h_px,
                fill,
                stroke,
                stroke_width,
            ) {
                let draw_bounds = Rectangle {
                    x: (bounds.x * dpr).round() / dpr,
                    y: (bounds.y * dpr).round() / dpr,
                    width: (w_px as f32) / dpr,
                    height: (h_px as f32) / dpr,
                };
                crate::frame_context::FrameContext::with(|ctx| {
                    let mut builder =
                        crate::paint_plan::PaintPlanBuilder::from_plan(ctx.take_paint_plan());
                    builder.draw_svg(crate::paint_plan::SvgPaintOp::RasterImage {
                        handle,
                        bounds: draw_bounds,
                        clip_bounds: draw_bounds,
                        opacity: 1.0,
                        linear_filter: dpr > 1.05,
                    });
                    let plan = builder.finish();
                    crate::backend::execute_plan(renderer, &plan, ctx, |_slot, _r| {});
                    ctx.recycle_paint_plan(plan);
                });
            }
        }

        #[cfg(not(feature = "tiny-skia"))]
        {
            let _ = viewport;
            // Graceful zero-warning fallback for non-`iced_wgpu` custom/mock renderers when
            // `tiny-skia` is disabled.
            let (vx, vy, vw, vh) = self.scene.view_box;
            let scale = (bounds.width / vw.max(1e-3)).min(bounds.height / vh.max(1e-3));
            let _ = (vx, vy);
            let bw = if stroke.is_some() {
                (stroke_width * scale).max(0.0)
            } else {
                0.0
            };
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: Border {
                        color: stroke.unwrap_or(Color::TRANSPARENT),
                        width: bw,
                        radius: 0.0.into(),
                    },
                    shadow: Shadow::default(),
                    snap: false,
                },
                Background::Color(fill.unwrap_or(Color::TRANSPARENT)),
            );
        }
    }
}

impl<'a, Message, Theme, Renderer> From<IssSvg> for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::text::Renderer<Font = iced::font::Font>
        + adv_image::Renderer<Handle = widget_image::Handle>
        + 'static,
{
    fn from(svg: IssSvg) -> Self {
        Element::new(svg)
    }
}

/// Renders a vector [`SvgScene`] styled with Tailwind CSS v4 `fill-*`, `stroke-*`, `stroke-<n>`,
/// sizing, spacing, transforms, effects, and accessibility (`sr-only` / `hidden`) classes.
pub fn svg_tw<'a, 's, Message, Theme, Renderer>(
    scene: SvgScene,
    classes: impl IntoIss<'s>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = iced::font::Font>
        + adv_image::Renderer<Handle = widget_image::Handle>
        + 'static,
{
    let style = classes.into_iss();
    if style.is_hidden() {
        return IssHidden::new().into();
    }

    let is_dynamic = style.has_unresolved_dark()
        || style.has_selector_features()
        || style.has_theme_tokens()
        || style.has_state_variants();
    let text_col = style.text_color().map(to_iced_color);
    let fill = ResolvedPaint::from_style(style.svg_fill(), true, text_col);
    let stroke = ResolvedPaint::from_style(style.svg_stroke(), false, text_col);
    let stroke_width = style.svg_stroke_width().unwrap_or(1.0);
    let dynamic_style = is_dynamic.then(|| Box::new(style.clone().into_owned()));

    let needs_box = style.has_padding()
        || style.has_margin()
        || style.bg().is_some()
        || style.has_border()
        || style.has_border_radius()
        || style.shadow().is_some()
        || style.opacity().is_some_and(|o| o < 0.999)
        || style.features().intersects(
            iss_core::FeatureFlags::HAS_TRANSFORMS
                | iss_core::FeatureFlags::HAS_FILTERS
                | iss_core::FeatureFlags::HAS_EFFECTS,
        )
        || style.position().is_some()
        || style.has_flex_grid_item_meta()
        || style.is_sr_only()
        || style.has_conditional_decls()
        || crate::widgets::style_has_active_animation(&style);

    let w = if needs_box && style.effective_width().is_some() {
        Length::Fill
    } else {
        match style.effective_width() {
            Some(IssLength::Px(px)) => Length::Fixed(px),
            Some(IssLength::Full) => Length::Fill,
            _ => Length::Fixed(scene.view_box.2),
        }
    };
    let h = if needs_box && style.effective_height().is_some() {
        Length::Fill
    } else {
        match style.effective_height() {
            Some(IssLength::Px(px)) => Length::Fixed(px),
            Some(IssLength::Full) => Length::Fill,
            _ => Length::Fixed(scene.view_box.3),
        }
    };

    let svg_elem: Element<'a, Message, Theme, Renderer> = IssSvg::new(
        scene,
        w,
        h,
        fill,
        stroke,
        stroke_width,
        needs_box,
        dynamic_style,
    )
    .into();

    if needs_box {
        wrap_in_styled_container(svg_elem, &style, None, None, false, false)
    } else {
        svg_elem
    }
}

/// Resolves the SVG handle tint mode (`fill-*` / `stroke-*` / `text-*` / `currentColor`).
#[inline]
fn resolve_svg_handle_tint(style: &iss_core::StyleRef<'_>) -> ResolvedPaint {
    let text_col = style.text_color().map(to_iced_color);
    match style.svg_fill() {
        Some(SvgPaint::Color(c)) => ResolvedPaint::Color(to_iced_color(c)),
        Some(SvgPaint::Current | SvgPaint::Inherit) => match text_col {
            Some(c) => ResolvedPaint::Color(c),
            None => ResolvedPaint::Current,
        },
        Some(SvgPaint::None) => ResolvedPaint::Color(Color::TRANSPARENT),
        None => match style.svg_stroke() {
            Some(SvgPaint::Color(c)) => ResolvedPaint::Color(to_iced_color(c)),
            Some(SvgPaint::Current | SvgPaint::Inherit) => match text_col {
                Some(c) => ResolvedPaint::Color(c),
                None => ResolvedPaint::Current,
            },
            _ => match text_col {
                Some(c) => ResolvedPaint::Color(c),
                None => ResolvedPaint::None,
            },
        },
    }
}

/// Lightweight SVG handle widget resolving `dark:*`/selector/`@theme` styles dynamically and
/// inheriting `renderer::Style::text_color` cleanly for `fill-current` / `stroke-current`.
struct IssSvgHandle {
    handle: widget_svg::Handle,
    width: Length,
    height: Length,
    opacity: f32,
    box_handles_opacity: bool,
    tint: ResolvedPaint,
    dynamic_style: Option<Box<iss_core::IssStyle>>,
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer> for IssSvgHandle
where
    Renderer: adv_svg::Renderer
        + adv_image::Renderer<Handle = widget_image::Handle>
        + 'static,
{
    fn tag(&self) -> iced::advanced::widget::tree::Tag {
        iced::advanced::widget::tree::Tag::of::<IssSvgHandleState>()
    }

    fn state(&self) -> iced::advanced::widget::tree::State {
        iced::advanced::widget::tree::State::new(IssSvgHandleState::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        #[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
        if let ParsedSvgHandleEntry::Pure(parsed) = lookup_or_parse_svg_handle(&self.handle) {
            let intrinsic = Size::new(parsed.intrinsic_w as f32, parsed.intrinsic_h as f32);
            let resolved = limits.resolve(self.width, self.height, intrinsic);
            return layout::Node::new(resolved);
        }
        let natural = renderer.measure_svg(&self.handle);
        let intrinsic = Size::new(natural.width as f32, natural.height as f32);
        let resolved = limits.resolve(self.width, self.height, intrinsic);
        layout::Node::new(resolved)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &iced::Event,
        layout: Layout<'_>,
        cursor: iced::mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn iced::advanced::Clipboard,
        shell: &mut iced::advanced::Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        if self.dynamic_style.is_none() {
            return;
        }
        let st = tree.state.downcast_mut::<IssSvgHandleState>();
        let hovered = cursor.is_over(layout.bounds());
        let mut pressed = st.pressed;
        match event {
            iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left))
                if hovered =>
            {
                pressed = true;
            }
            iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left))
            | iced::Event::Mouse(iced::mouse::Event::CursorLeft) => {
                pressed = false;
            }
            _ => {}
        }
        if st.hovered != hovered || st.pressed != pressed {
            st.hovered = hovered;
            st.pressed = pressed;
            shell.request_redraw();
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: iced::mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        if bounds.width <= 0.0 || bounds.height <= 0.0 {
            return;
        }
        let inh_op = crate::effects::current_inherited_fallback_opacity();
        let (color, opacity) = if let Some(ref base) = self.dynamic_style {
            let st = tree.state.downcast_ref::<IssSvgHandleState>();
            let pe_suppressed = crate::interactivity::is_pointer_events_suppressed();
            let hovered = !pe_suppressed && (st.hovered || cursor.is_over(bounds));
            let mut self_f = iss_core::NodeStateFlags::ENABLED;
            if hovered {
                self_f = self_f.union(iss_core::NodeStateFlags::HOVER);
            }
            if !pe_suppressed && st.pressed {
                self_f = self_f.union(iss_core::NodeStateFlags::ACTIVE);
            }
            let (ctx, desc_ops, direct_ops) =
                crate::selector_ctx::snapshot_current_selector_env_with_theme(
                    self_f,
                    &[],
                    iss_core::NodeStateFlags::NONE,
                    &[],
                    false,
                    0,
                );
            let eff =
                crate::selector_ctx::resolve_cascaded_style(base, &ctx, &desc_ops, &direct_ops);
            let sref = eff.as_style_ref();
            if sref.is_hidden() {
                return;
            }
            let base_op = if self.box_handles_opacity {
                1.0
            } else {
                sref.opacity().unwrap_or(1.0).clamp(0.0, 1.0)
            };
            let tint = resolve_svg_handle_tint(&sref);
            match tint {
                ResolvedPaint::None => (None, (base_op * inh_op).clamp(0.0, 1.0)),
                ResolvedPaint::Current => (Some(style.text_color), base_op),
                ResolvedPaint::Color(c) => (Some(c), (base_op * inh_op).clamp(0.0, 1.0)),
            }
        } else {
            match self.tint {
                ResolvedPaint::None => (None, (self.opacity * inh_op).clamp(0.0, 1.0)),
                ResolvedPaint::Current => (Some(style.text_color), self.opacity),
                ResolvedPaint::Color(c) => (Some(c), (self.opacity * inh_op).clamp(0.0, 1.0)),
            }
        };

        if opacity <= 0.0 {
            return;
        }

        #[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
        if let ParsedSvgHandleEntry::Pure(parsed) = lookup_or_parse_svg_handle(&self.handle) {
            let image_size = Size::new(parsed.intrinsic_w as f32, parsed.intrinsic_h as f32);
            let adjusted = ContentFit::Contain.fit(image_size, bounds.size());
            let draw_bounds = Rectangle {
                x: bounds.x + (bounds.width - adjusted.width) * 0.5,
                y: bounds.y + (bounds.height - adjusted.height) * 0.5,
                width: adjusted.width,
                height: adjusted.height,
            };
            let Some(clip_bounds) = bounds.intersection(viewport) else {
                return;
            };
            if !draw_bounds.width.is_finite()
                || !draw_bounds.height.is_finite()
                || draw_bounds.width <= 0.0
                || draw_bounds.height <= 0.0
            {
                return;
            }
            let dpr = crate::effects::current_render_scale().clamp(1.0, 3.0);
            let w_px = (draw_bounds.width * dpr)
                .round()
                .clamp(1.0, MAX_RASTER_DIM as f32) as u32;
            let h_px = (draw_bounds.height * dpr)
                .round()
                .clamp(1.0, MAX_RASTER_DIM as f32) as u32;

            #[cfg(feature = "wgpu")]
            if crate::backend::is_wgpu_renderer(renderer) {
                if let Some(raster) = rasterize_svg_handle_wgpu_cached(
                    &parsed,
                    self.handle.id(),
                    w_px,
                    h_px,
                    dpr,
                    color,
                ) {
                    crate::frame_context::FrameContext::with(|ctx| {
                        let mut builder =
                            crate::paint_plan::PaintPlanBuilder::from_plan(ctx.take_paint_plan());
                        builder.draw_svg(crate::paint_plan::SvgPaintOp::RasterRgba {
                            cache_key: raster.cache_key,
                            rgba: raster.rgba,
                            width_px: raster.w_px,
                            height_px: raster.h_px,
                            bounds: draw_bounds,
                            clip_bounds,
                            opacity,
                            linear_filter: true,
                        });
                        let plan = builder.finish();
                        crate::backend::execute_plan(renderer, &plan, ctx, |_slot, _r| {});
                        ctx.recycle_paint_plan(plan);
                    });
                }
                return;
            }

            #[cfg(feature = "tiny-skia")]
            if crate::backend::is_skia_renderer(renderer) {
                if let Some((cache_key, rgba)) = rasterize_svg_handle_skia_cached(
                    &parsed,
                    self.handle.id(),
                    w_px,
                    h_px,
                    color,
                ) {
                    crate::frame_context::FrameContext::with(|ctx| {
                        let mut builder =
                            crate::paint_plan::PaintPlanBuilder::from_plan(ctx.take_paint_plan());
                        builder.draw_svg(crate::paint_plan::SvgPaintOp::RasterRgba {
                            cache_key,
                            rgba,
                            width_px: w_px,
                            height_px: h_px,
                            bounds: draw_bounds,
                            clip_bounds,
                            opacity,
                            linear_filter: dpr > 1.05,
                        });
                        let plan = builder.finish();
                        crate::backend::execute_plan(renderer, &plan, ctx, |_slot, _r| {});
                        ctx.recycle_paint_plan(plan);
                    });
                }
                return;
            }
        }

        let natural = renderer.measure_svg(&self.handle);
        let image_size = Size::new(natural.width as f32, natural.height as f32);
        let adjusted = ContentFit::Contain.fit(image_size, bounds.size());
        let draw_bounds = Rectangle {
            x: bounds.x + (bounds.width - adjusted.width) * 0.5,
            y: bounds.y + (bounds.height - adjusted.height) * 0.5,
            width: adjusted.width,
            height: adjusted.height,
        };
        if let Some(clip) = bounds.intersection(viewport) {
            renderer.draw_svg(
                adv_svg::Svg {
                    handle: self.handle.clone(),
                    color,
                    rotation: iced::Radians(0.0),
                    opacity,
                },
                draw_bounds,
                clip,
            );
        }
    }
}

/// Wraps an Iced [`iced::widget::svg::Handle`] with Tailwind CSS v4 sizing, `fill-*` / `stroke-*`
/// / `text-*` color tinting (including `dark:*` scopes and inherited `currentColor`), opacity,
/// and container utilities.
pub fn svg_handle_tw<'a, 's, Message, Theme, Renderer>(
    handle: widget_svg::Handle,
    classes: impl IntoIss<'s>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: widget_svg::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as widget_svg::Catalog>::Class<'a>: From<widget_svg::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: adv_svg::Renderer
        + iced::advanced::text::Renderer<Font = iced::font::Font>
        + adv_image::Renderer<Handle = widget_image::Handle>
        + 'static,
{
    let style = classes.into_iss();
    if style.is_hidden() {
        return IssHidden::new().into();
    }

    let is_dynamic = style.has_unresolved_dark()
        || style.has_selector_features()
        || style.has_theme_tokens()
        || style.has_state_variants();
    let tint = resolve_svg_handle_tint(&style);
    let dynamic_style = is_dynamic.then(|| Box::new(style.clone().into_owned()));

    let w = match style.effective_width() {
        Some(IssLength::Px(px)) => Length::Fixed(px),
        Some(IssLength::Full) => Length::Fill,
        _ => Length::Shrink,
    };
    let h = match style.effective_height() {
        Some(IssLength::Px(px)) => Length::Fixed(px),
        Some(IssLength::Full) => Length::Fill,
        _ => Length::Shrink,
    };
    let needs_box = style.has_padding()
        || style.has_margin()
        || style.bg().is_some()
        || style.has_border()
        || style.has_border_radius()
        || style.shadow().is_some()
        || style.features().intersects(
            iss_core::FeatureFlags::HAS_TRANSFORMS
                | iss_core::FeatureFlags::HAS_FILTERS
                | iss_core::FeatureFlags::HAS_EFFECTS,
        )
        || style.position().is_some()
        || style.has_flex_grid_item_meta()
        || style.is_sr_only()
        || style.has_conditional_decls()
        || crate::widgets::style_has_active_animation(&style);
    let opacity = if needs_box {
        1.0
    } else {
        style.opacity().unwrap_or(1.0).clamp(0.0, 1.0)
    };

    let svg_elem: Element<'a, Message, Theme, Renderer> = Element::new(IssSvgHandle {
        handle,
        width: w,
        height: h,
        opacity,
        box_handles_opacity: needs_box,
        tint,
        dynamic_style,
    });

    if needs_box {
        wrap_in_styled_container(svg_elem, &style, None, None, false, false)
    } else {
        svg_elem
    }
}

#[cfg(all(test, feature = "tiny-skia"))]
mod tests {
    use super::path::{parse_svg_path_verbs, PathVerb};
    use super::raster::rasterize_svg_scene;
    use super::*;

    #[test]
    fn svg2_elliptical_arc_parsing_compact_flags_and_geometry() {
        // Compact Lucide/Heroicons flag grammar: `a1 1 0 011 1` -> large_arc=0, sweep=1, dx=1, dy=1
        let verbs = parse_svg_path_verbs("M10 10 a4 4 0 014 4 a4 4 0 0 1-4 4");
        assert!(matches!(verbs.first(), Some(PathVerb::MoveTo(10.0, 10.0))));
        let cubics: Vec<_> = verbs
            .iter()
            .filter(|v| matches!(v, PathVerb::CubicTo(..)))
            .collect();
        assert_eq!(cubics.len(), 2, "two 90-degree arcs should yield 2 cubics");
        assert!(matches!(
            cubics[0],
            PathVerb::CubicTo(_, _, _, _, x, y) if (x - 14.0).abs() < 1e-4 && (y - 14.0).abs() < 1e-4
        ));
        assert!(matches!(
            cubics[1],
            PathVerb::CubicTo(_, _, _, _, x, y) if (x - 10.0).abs() < 1e-4 && (y - 18.0).abs() < 1e-4
        ));

        // Large-arc semicircle (>180 deg) with rotation and out-of-range small radii auto-scaling
        let verbs_rot = parse_svg_path_verbs("M2 12 A5 3 30 1022 12");
        let rot_cubics: Vec<_> = verbs_rot
            .iter()
            .filter(|v| matches!(v, PathVerb::CubicTo(..)))
            .collect();
        assert!(rot_cubics.len() >= 2, "large-arc must split into >=2 cubic segments");
        assert!(matches!(
            rot_cubics.last(),
            Some(PathVerb::CubicTo(_, _, _, _, x, y)) if (x - 22.0).abs() < 1e-4 && (y - 12.0).abs() < 1e-4
        ));

        // Zero radius falls back to LineTo per W3C SVG 2 Appendix B.2.5
        let verbs_zero = parse_svg_path_verbs("M0 0 A0 5 0 0 1 10 10");
        assert!(matches!(verbs_zero.as_slice(), [PathVerb::MoveTo(0.0, 0.0), PathVerb::LineTo(10.0, 10.0)]));

        // Full Heroicons-style rounded checkmark/circle arc path rasterizes cleanly
        let scene = SvgScene::new(24.0, 24.0)
            .line_cap(SvgLineCap::Round)
            .line_join(SvgLineJoin::Round)
            .path("M21 12a9 9 0 11-18 0 9 9 0 0118 0z");
        let h = rasterize_svg_scene(&scene, 48, 48, None, Some(Color::WHITE), 2.0);
        assert!(h.is_some());
    }

    #[test]
    fn svg_lru_raster_cache_reuses_handle_zero_reparse() {
        let scene = SvgScene::new(24.0, 24.0)
            .path("M12 2a10 10 0 1010 10A10 10 0 0012 2z");
        let hash = hash_svg_scene(&scene);
        let h1 = rasterize_svg_scene_cached(
            &scene,
            hash,
            48,
            48,
            Some(Color::from_rgb(0.2, 0.6, 1.0)),
            Some(Color::WHITE),
            2.0,
        )
        .expect("rasterize 1");
        let h2 = rasterize_svg_scene_cached(
            &scene,
            hash,
            48,
            48,
            Some(Color::from_rgb(0.2, 0.6, 1.0)),
            Some(Color::WHITE),
            2.0,
        )
        .expect("rasterize 2");
        assert_eq!(h1.id(), h2.id(), "identical SVG key must hit bounded LRU cache");

        let h3 = rasterize_svg_scene_cached(
            &scene,
            hash,
            48,
            48,
            Some(Color::from_rgb(1.0, 0.2, 0.2)),
            Some(Color::WHITE),
            2.0,
        )
        .expect("rasterize 3");
        assert_ne!(h1.id(), h3.id(), "different fill color must produce distinct cached handle");
    }
}

#[cfg(all(test, feature = "wgpu"))]
mod wgpu_svg_tests {
    use super::*;

    #[test]
    fn svg_wgpu_lru_handle_cache_reuses_handle_and_differentiates_paint() {
        let scene = SvgScene::new(24.0, 24.0)
            .line_cap(SvgLineCap::Round)
            .line_join(SvgLineJoin::Round)
            .circle(12.0, 12.0, 9.0);
        let hash = hash_svg_scene(&scene);

        let h1 = build_svg_wgpu_handle_cached(
            &scene,
            hash,
            None,
            Some(Color::from_rgb(0.93, 0.27, 0.27)),
            2.0,
        )
        .expect("wgpu svg handle 1");
        let (hits_before, misses_before) = _svg_wgpu_cache_stats();
        let h2 = build_svg_wgpu_handle_cached(
            &scene,
            hash,
            None,
            Some(Color::from_rgb(0.93, 0.27, 0.27)),
            2.0,
        )
        .expect("wgpu svg handle 2");
        let (hits_after, misses_after) = _svg_wgpu_cache_stats();

        assert_eq!(h1.id(), h2.id(), "identical wgpu SVG key must reuse cached Handle");
        assert_eq!(hits_after, hits_before + 1);
        assert_eq!(misses_after, misses_before);

        let h_thick = build_svg_wgpu_handle_cached(
            &scene,
            hash,
            None,
            Some(Color::from_rgb(0.93, 0.27, 0.27)),
            4.0,
        )
        .expect("wgpu svg handle thick");
        assert_ne!(
            h1.id(),
            h_thick.id(),
            "different stroke-width must produce distinct cached Handle"
        );
    }
}
