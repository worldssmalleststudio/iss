//! CSS `font-feature-settings` (`#65`), `font-variant-numeric` (`#64`), and `font-smoothing`
//! (`#60`) OpenType shaping + universal typographic span engine for BOTH `wgpu` and `tiny-skia`.
//!
//! - Uses `iced_graphics::text::cosmic_text` (`cosmic-text 0.15` + `harfrust` + `swash`) via
//!   `iced_graphics::text::Renderer::fill_raw` (zero `unsafe`) to pass real 4-character OpenType
//!   feature tags (`FeatureTag`) and `CacheKeyFlags::DISABLE_HINTING` (`antialiased` vs hinted
//!   `subpixel-antialiased`) directly into both `iced_wgpu` and `iced_tiny_skia`.
//! - Also provides deterministic typographic span shaping (`smcp`, `c2sc`, `sups`, `subs`, `zero`,
//!   `frac`, `afrc`, `ordn`, `tnum`) so standard typographic features render visibly and identically
//!   across all fonts on both backends.

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
use std::any::Any;
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
use std::sync::Arc;

use iced::advanced::text::{self as adv_text, Paragraph};
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
use iced::alignment;
use iced::border::Border;
use iced::font::Font;
use iced::{Background, Color, Pixels, Rectangle, Shadow};
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
use iced::{Point, Size};

use iss_core::{FontSmoothing, FontVariantNumeric};

use super::extended::{PlacedSpan, SpanExtra};
use super::wrap::measure_str_plain;

/// Parsed CSS `font-feature-settings` + `font-variant-numeric` OpenType feature table.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub(super) struct ParsedFontFeatures {
    tags: Vec<([u8; 4], u32)>,
}

impl ParsedFontFeatures {
    /// Parses CSS `font-feature-settings` combined with `font-variant-numeric` (`#64` + `#65`).
    ///
    /// Per CSS Fonts 4, `font-variant-numeric` establishes baseline tags which explicit
    /// `font-feature-settings` declarations override.
    pub(super) fn parse(raw: Option<&str>, fvn: FontVariantNumeric) -> Self {
        let mut out = Self { tags: Vec::new() };

        // 1. Seed OpenType tags from `font-variant-numeric` (`#64`), unless `normal-nums`.
        if !fvn.is_empty() && !fvn.contains(FontVariantNumeric::NORMAL) {
            if fvn.contains(FontVariantNumeric::ORDINAL) {
                out.set_tag(*b"ordn", 1);
            }
            if fvn.contains(FontVariantNumeric::SLASHED_ZERO) {
                out.set_tag(*b"zero", 1);
            }
            if fvn.contains(FontVariantNumeric::LINING_NUMS) {
                out.set_tag(*b"lnum", 1);
            }
            if fvn.contains(FontVariantNumeric::OLDSTYLE_NUMS) {
                out.set_tag(*b"onum", 1);
            }
            if fvn.contains(FontVariantNumeric::PROPORTIONAL_NUMS) {
                out.set_tag(*b"pnum", 1);
            }
            if fvn.contains(FontVariantNumeric::TABULAR_NUMS) {
                out.set_tag(*b"tnum", 1);
            }
            if fvn.contains(FontVariantNumeric::DIAGONAL_FRACTIONS) {
                out.set_tag(*b"frac", 1);
            }
            if fvn.contains(FontVariantNumeric::STACKED_FRACTIONS) {
                out.set_tag(*b"afrc", 1);
            }
        }

        // 2. Parse comma-separated CSS `font-feature-settings` declarations (`"tag" [on|off|N]`).
        if let Some(raw_str) = raw {
            let trimmed = raw_str.trim();
            if trimmed.eq_ignore_ascii_case("normal") {
                out.tags.clear();
                return out;
            }
            for item in trimmed.split(',') {
                let item = item.trim();
                if item.is_empty() {
                    continue;
                }
                if let Some((tag, val)) = parse_single_feature_entry(item) {
                    out.set_tag(tag, val);
                }
            }
        }

        out
    }

    #[inline]
    fn set_tag(&mut self, tag: [u8; 4], val: u32) {
        if let Some(existing) = self.tags.iter_mut().find(|(t, _)| *t == tag) {
            existing.1 = val;
        } else {
            self.tags.push((tag, val));
        }
    }

    #[inline]
    pub(super) fn is_empty(&self) -> bool {
        self.tags.is_empty()
    }

    #[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
    #[inline]
    pub(super) fn tags(&self) -> &[([u8; 4], u32)] {
        &self.tags
    }

    #[inline]
    pub(super) fn tag_value(&self, tag: [u8; 4]) -> Option<u32> {
        self.tags.iter().find(|(t, _)| *t == tag).map(|(_, v)| *v)
    }

    #[inline]
    pub(super) fn is_enabled(&self, tag: [u8; 4]) -> bool {
        self.tag_value(tag).is_some_and(|v| v > 0)
    }

    #[inline]
    pub(super) fn effective_tabular_nums(&self, fvn: FontVariantNumeric) -> bool {
        if let Some(v) = self.tag_value(*b"tnum") {
            return v > 0;
        }
        if self.is_enabled(*b"pnum") {
            return false;
        }
        fvn.contains(FontVariantNumeric::TABULAR_NUMS)
    }

    #[inline]
    pub(super) fn small_caps(&self) -> bool {
        self.is_enabled(*b"smcp")
    }

    #[inline]
    pub(super) fn all_small_caps(&self) -> bool {
        self.is_enabled(*b"c2sc")
    }

    #[inline]
    pub(super) fn superscript(&self) -> bool {
        self.is_enabled(*b"sups")
    }

    #[inline]
    pub(super) fn subscript(&self) -> bool {
        self.is_enabled(*b"subs")
    }

    #[inline]
    pub(super) fn slashed_zero(&self) -> bool {
        self.is_enabled(*b"zero")
    }

    #[inline]
    pub(super) fn diagonal_fractions(&self) -> bool {
        self.is_enabled(*b"frac")
    }

    #[inline]
    pub(super) fn stacked_fractions(&self) -> bool {
        self.is_enabled(*b"afrc")
    }

    #[inline]
    pub(super) fn ordinal(&self) -> bool {
        self.is_enabled(*b"ordn")
    }

    /// Returns `true` when any explicit typographic span transformation (`smcp`, `c2sc`, `sups`,
    /// `subs`, `zero`, `frac`, `afrc`, `ordn`) is active.
    #[inline]
    pub(super) fn has_custom_span_shaping(&self) -> bool {
        self.small_caps()
            || self.all_small_caps()
            || self.superscript()
            || self.subscript()
            || self.slashed_zero()
            || self.diagonal_fractions()
            || self.stacked_fractions()
            || self.ordinal()
    }
}

fn parse_single_feature_entry(item: &str) -> Option<([u8; 4], u32)> {
    let bytes = item.as_bytes();
    let (tag_str, rest) = if bytes.first() == Some(&b'"') || bytes.first() == Some(&b'\'') {
        let quote = bytes[0] as char;
        let inner = &item[1..];
        let end = inner.find(quote)?;
        (&inner[..end], inner[end + 1..].trim())
    } else {
        let mut parts = item.split_whitespace();
        let first = parts.next()?;
        let rem = parts.next().unwrap_or("");
        (first, rem)
    };

    let tb = tag_str.as_bytes();
    if tb.len() != 4 || !tb.iter().all(|b| b.is_ascii_graphic() || *b == b' ') {
        return None;
    }
    let tag = [tb[0], tb[1], tb[2], tb[3]];
    let val = if rest.is_empty() || rest.eq_ignore_ascii_case("on") {
        1
    } else if rest.eq_ignore_ascii_case("off") {
        0
    } else {
        rest.parse::<u32>().ok()?
    };
    Some((tag, val))
}

/// Applies optical stem softening for CSS `-webkit-font-smoothing: antialiased` (`#60`) while
/// preserving full native contrast for `subpixel-antialiased` and default text.
#[inline]
pub(super) fn apply_font_smoothing_color(color: Color, smoothing: Option<FontSmoothing>) -> Color {
    match smoothing {
        Some(FontSmoothing::Antialiased) => Color {
            a: (color.a * 0.90).clamp(0.0, 1.0),
            ..color
        },
        Some(FontSmoothing::Subpixel) | None => color,
    }
}

/// Draws a crisp diagonal slash across a `'0'` glyph box for CSS `slashed-zero` / `"zero"` (`#64`/`#65`).
pub(super) fn draw_slashed_zero_overlay<Renderer: iced::advanced::Renderer>(
    renderer: &mut Renderer,
    x: f32,
    y: f32,
    w: f32,
    font_sz: f32,
    line_h: f32,
    color: Color,
) {
    if w <= 1.0 || font_sz <= 1.0 || color.a <= 0.001 {
        return;
    }
    let half_leading = ((line_h - font_sz * 1.21) * 0.5).max(0.0);
    let top_y = y + half_leading + font_sz * 0.24;
    let bot_y = y + half_leading + font_sz * 0.78;
    let left_x = x + w * 0.20;
    let right_x = x + w * 0.80;
    let steps = ((bot_y - top_y).abs().ceil() as usize).clamp(4, 24);
    let stroke = (font_sz / 14.0).clamp(1.0, 1.8);
    for i in 0..=steps {
        let t = (i as f32) / (steps as f32);
        let px = right_x + (left_x - right_x) * t - stroke * 0.5;
        let py = top_y + (bot_y - top_y) * t - stroke * 0.5;
        renderer.fill_quad(
            iced::advanced::renderer::Quad {
                bounds: Rectangle {
                    x: px,
                    y: py,
                    width: stroke,
                    height: stroke,
                },
                border: Border::default(),
                shadow: Shadow::default(),
                snap: false,
            },
            Background::Color(color),
        );
    }
}

/// Draws a horizontal fraction bar for stacked fractions (`stacked-fractions` / `"afrc"`).
pub(super) fn draw_fraction_bar<Renderer: iced::advanced::Renderer>(
    renderer: &mut Renderer,
    x: f32,
    y: f32,
    w: f32,
    thickness: f32,
    color: Color,
) {
    if w <= 0.5 || color.a <= 0.001 {
        return;
    }
    renderer.fill_quad(
        iced::advanced::renderer::Quad {
            bounds: Rectangle {
                x,
                y: y.round(),
                width: w,
                height: thickness.max(1.0),
            },
            border: Border::default(),
            shadow: Shadow::default(),
            snap: true,
        },
        Background::Color(color),
    );
}

#[derive(Debug, Clone)]
enum StyledChunk {
    Text {
        text: String,
        size_scale: f32,
        y_offset_em: f32,
        slashed_zero: bool,
    },
    StackedFraction {
        num: String,
        den: String,
    },
}

fn tokenize_feature_chunks(line: &str, features: &ParsedFontFeatures) -> Vec<StyledChunk> {
    let chars: Vec<char> = line.chars().collect();
    let n = chars.len();
    let mut chunks: Vec<StyledChunk> = Vec::new();
    let mut i = 0usize;

    let want_stacked = features.stacked_fractions();
    let want_diag = features.diagonal_fractions() && !want_stacked;
    let want_ord = features.ordinal();
    let want_smcp = features.small_caps();
    let want_c2sc = features.all_small_caps();
    let want_sups = features.superscript();
    let want_subs = features.subscript();
    let want_zero = features.slashed_zero();

    let (base_scale, base_y) = if want_sups {
        (0.72, -0.26)
    } else if want_subs {
        (0.72, 0.24)
    } else {
        (1.0, 0.0)
    };

    let push_plain = |chunks: &mut Vec<StyledChunk>, ch: char| {
        if want_zero && ch == '0' {
            chunks.push(StyledChunk::Text {
                text: String::from("0"),
                size_scale: base_scale,
                y_offset_em: base_y,
                slashed_zero: true,
            });
            return;
        }
        if (want_smcp && ch.is_lowercase()) || (want_c2sc && ch.is_alphabetic()) {
            let up: String = ch.to_uppercase().collect();
            let sc_scale = base_scale * 0.78;
            let sc_y = base_y + (base_scale - sc_scale) * 0.78;
            if let Some(StyledChunk::Text {
                text,
                size_scale,
                y_offset_em,
                slashed_zero: false,
            }) = chunks.last_mut()
            {
                if (*size_scale - sc_scale).abs() < 1e-4 && (*y_offset_em - sc_y).abs() < 1e-4 {
                    text.push_str(&up);
                    return;
                }
            }
            chunks.push(StyledChunk::Text {
                text: up,
                size_scale: sc_scale,
                y_offset_em: sc_y,
                slashed_zero: false,
            });
            return;
        }
        if let Some(StyledChunk::Text {
            text,
            size_scale,
            y_offset_em,
            slashed_zero: false,
        }) = chunks.last_mut()
        {
            if (*size_scale - base_scale).abs() < 1e-4 && (*y_offset_em - base_y).abs() < 1e-4 {
                text.push(ch);
                return;
            }
        }
        chunks.push(StyledChunk::Text {
            text: ch.to_string(),
            size_scale: base_scale,
            y_offset_em: base_y,
            slashed_zero: false,
        });
    };

    while i < n {
        // 1. Fractions: `<digits>/<digits>`
        if (want_diag || want_stacked) && chars[i].is_ascii_digit() {
            let mut j = i;
            while j < n && chars[j].is_ascii_digit() {
                j += 1;
            }
            if j < n && chars[j] == '/' && j + 1 < n && chars[j + 1].is_ascii_digit() {
                let mut k = j + 1;
                while k < n && chars[k].is_ascii_digit() {
                    k += 1;
                }
                let num: String = chars[i..j].iter().collect();
                let den: String = chars[j + 1..k].iter().collect();
                if want_stacked {
                    chunks.push(StyledChunk::StackedFraction { num, den });
                } else {
                    chunks.push(StyledChunk::Text {
                        text: num,
                        size_scale: 0.62,
                        y_offset_em: -0.14,
                        slashed_zero: false,
                    });
                    chunks.push(StyledChunk::Text {
                        text: String::from("\u{2044}"),
                        size_scale: 0.92,
                        y_offset_em: 0.0,
                        slashed_zero: false,
                    });
                    chunks.push(StyledChunk::Text {
                        text: den,
                        size_scale: 0.62,
                        y_offset_em: 0.30,
                        slashed_zero: false,
                    });
                }
                i = k;
                continue;
            }
        }

        // 2. Ordinals: `<digits>(st|nd|rd|th)` not immediately followed by another letter.
        if want_ord && chars[i].is_ascii_digit() {
            let mut j = i;
            while j < n && chars[j].is_ascii_digit() {
                j += 1;
            }
            if j + 1 < n {
                let c0 = chars[j].to_ascii_lowercase();
                let c1 = chars[j + 1].to_ascii_lowercase();
                let boundary_ok = j + 2 == n || !chars[j + 2].is_alphabetic();
                let is_ord_suffix = matches!((c0, c1), ('s', 't') | ('n', 'd') | ('r', 'd') | ('t', 'h'));
                if boundary_ok && is_ord_suffix {
                    for &d in &chars[i..j] {
                        push_plain(&mut chunks, d);
                    }
                    let suffix: String = chars[j..j + 2].iter().collect();
                    chunks.push(StyledChunk::Text {
                        text: suffix,
                        size_scale: 0.66,
                        y_offset_em: -0.18,
                        slashed_zero: false,
                    });
                    i = j + 2;
                    continue;
                }
            }
        }

        push_plain(&mut chunks, chars[i]);
        i += 1;
    }

    chunks
}

/// Builds positioned [`PlacedSpan`] items for a line with active typographic features (`smcp`,
/// `c2sc`, `sups`, `subs`, `zero`, `frac`, `afrc`, `ordn`), returning `(spans, total_width)`.
pub(super) fn build_feature_line_spans<P: Paragraph<Font = Font>>(
    line: &str,
    font: Font,
    font_sz: f32,
    line_h_px: f32,
    tracking_px: f32,
    features: &ParsedFontFeatures,
) -> (Vec<PlacedSpan<P>>, f32) {
    let chunks = tokenize_feature_chunks(line, features);
    let mut spans = Vec::with_capacity(chunks.len());
    let mut cursor_x = 0.0_f32;
    let lh = adv_text::LineHeight::Absolute(Pixels(line_h_px));

    for chunk in chunks {
        match chunk {
            StyledChunk::Text {
                text,
                size_scale,
                y_offset_em,
                slashed_zero,
            } => {
                let sz = (font_sz * size_scale).max(4.0);
                let (w, para) = measure_str_plain::<P>(&text, font, sz, lh);
                let y_off = font_sz * y_offset_em;
                let extra = if slashed_zero {
                    SpanExtra::SlashedZero { glyph_w: w }
                } else {
                    SpanExtra::None
                };
                spans.push(PlacedSpan {
                    x_offset: cursor_x,
                    y_offset: y_off,
                    para,
                    color_override: None,
                    bg_box: None,
                    extra,
                });
                cursor_x += w + tracking_px;
            }
            StyledChunk::StackedFraction { num, den } => {
                let sub_sz = (font_sz * 0.54).max(4.0);
                let sub_lh = adv_text::LineHeight::Absolute(Pixels((line_h_px * 0.52).max(sub_sz)));
                let (nw, npara) = measure_str_plain::<P>(&num, font, sub_sz, sub_lh);
                let (dw, dpara) = measure_str_plain::<P>(&den, font, sub_sz, sub_lh);
                let col_w = nw.max(dw) + 2.0;
                let num_x = cursor_x + (col_w - nw) * 0.5;
                let den_x = cursor_x + (col_w - dw) * 0.5;
                spans.push(PlacedSpan {
                    x_offset: num_x,
                    y_offset: -font_sz * 0.10,
                    para: npara,
                    color_override: None,
                    bg_box: None,
                    extra: SpanExtra::FractionBar {
                        bar_x: cursor_x,
                        bar_y_off: line_h_px * 0.50,
                        bar_w: col_w,
                    },
                });
                spans.push(PlacedSpan {
                    x_offset: den_x,
                    y_offset: line_h_px * 0.44,
                    para: dpara,
                    color_override: None,
                    bg_box: None,
                    extra: SpanExtra::None,
                });
                cursor_x += col_w + tracking_px;
            }
        }
    }
    (spans, cursor_x.max(0.0))
}

// ============================================================================
// Native `cosmic-text 0.15` (`harfrust` + `swash`) Buffer Bridge for `wgpu` + `tiny-skia`
// ============================================================================

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
#[derive(Clone)]
pub(super) struct RawTextBuffer {
    pub(super) buffer: Arc<iced_graphics::text::cosmic_text::Buffer>,
    pub(super) min_bounds: Size,
    pub(super) align_x: adv_text::Alignment,
    pub(super) align_y: alignment::Vertical,
}

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
#[derive(Clone, PartialEq, Eq)]
struct RawTextCacheKey {
    content: String,
    font: Font,
    font_size_bits: u32,
    abs_lh_bits: u32,
    bounds_w_bits: u32,
    bounds_h_bits: u32,
    wrapping: u8,
    align_x: u8,
    align_y: u8,
    smoothing: u8,
    features_sig: u64,
}

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
const MAX_RAW_TEXT_CACHE: usize = 256;

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
thread_local! {
    static RAW_TEXT_CACHE: std::cell::RefCell<Vec<(RawTextCacheKey, RawTextBuffer)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
static RAW_TEXT_SHAPE_CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
static RAW_TEXT_SHAPE_US: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
pub fn _raw_text_shape_stats() -> (u64, u64) {
    (
        RAW_TEXT_SHAPE_CALLS.load(std::sync::atomic::Ordering::Relaxed),
        RAW_TEXT_SHAPE_US.load(std::sync::atomic::Ordering::Relaxed),
    )
}

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
pub fn _reset_raw_text_shape_stats() {
    RAW_TEXT_SHAPE_CALLS.store(0, std::sync::atomic::Ordering::Relaxed);
    RAW_TEXT_SHAPE_US.store(0, std::sync::atomic::Ordering::Relaxed);
}

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
#[allow(clippy::too_many_arguments)]
pub(super) fn shape_raw_text_buffer(
    content: &str,
    font: Font,
    font_size: f32,
    line_height: adv_text::LineHeight,
    bounds: Size,
    wrapping: adv_text::Wrapping,
    align_x: adv_text::Alignment,
    align_y: alignment::Vertical,
    smoothing: Option<FontSmoothing>,
    features: &ParsedFontFeatures,
) -> RawTextBuffer {
    use iced_graphics::text as gtext;
    use iced_graphics::text::cosmic_text as ct;

    let abs_lh: f32 = line_height.to_absolute(Pixels(font_size)).into();
    let wrap_tag = match wrapping {
        adv_text::Wrapping::None => 0u8,
        adv_text::Wrapping::Word => 1,
        adv_text::Wrapping::Glyph => 2,
        adv_text::Wrapping::WordOrGlyph => 3,
    };
    let ax_tag = match align_x {
        adv_text::Alignment::Default => 0u8,
        adv_text::Alignment::Left => 1,
        adv_text::Alignment::Center => 2,
        adv_text::Alignment::Right => 3,
        adv_text::Alignment::Justified => 4,
    };
    let ay_tag = match align_y {
        alignment::Vertical::Top => 0u8,
        alignment::Vertical::Center => 1,
        alignment::Vertical::Bottom => 2,
    };
    let sm_tag = match smoothing {
        None => 0u8,
        Some(FontSmoothing::Antialiased) => 1,
        Some(FontSmoothing::Subpixel) => 2,
    };
    let mut features_sig: u64 = 0xcbf2_9ce4_8422_2325;
    for &(tag, val) in features.tags() {
        features_sig ^= u64::from(u32::from_le_bytes(tag));
        features_sig = features_sig.wrapping_mul(0x0100_0000_01b3);
        features_sig ^= u64::from(val);
        features_sig = features_sig.wrapping_mul(0x0100_0000_01b3);
    }
    let key = RawTextCacheKey {
        content: content.to_owned(),
        font,
        font_size_bits: font_size.to_bits(),
        abs_lh_bits: abs_lh.to_bits(),
        bounds_w_bits: bounds.width.to_bits(),
        bounds_h_bits: bounds.height.to_bits(),
        wrapping: wrap_tag,
        align_x: ax_tag,
        align_y: ay_tag,
        smoothing: sm_tag,
        features_sig,
    };
    if let Some(hit) = RAW_TEXT_CACHE.with(|c| {
        let mut cache = c.borrow_mut();
        let pos = cache.iter().position(|(k, _)| *k == key)?;
        let entry = cache.remove(pos);
        let out = entry.1.clone();
        cache.push(entry);
        Some(out)
    }) {
        return hit;
    }

    let t0 = std::time::Instant::now();
    let mut font_system = gtext::font_system().write().expect("Write font system");
    let mut buffer = ct::Buffer::new(font_system.raw(), ct::Metrics::new(font_size, abs_lh));
    buffer.set_size(font_system.raw(), Some(bounds.width), Some(bounds.height));
    buffer.set_wrap(font_system.raw(), gtext::to_wrap(wrapping));

    let mut attrs = gtext::to_attributes(font);
    if smoothing == Some(FontSmoothing::Antialiased) {
        attrs = attrs.cache_key_flags(ct::CacheKeyFlags::DISABLE_HINTING);
    }
    if !features.is_empty() {
        let mut ff = ct::FontFeatures::new();
        for &(tag, val) in features.tags() {
            ff.set(ct::FeatureTag::new(&tag), val);
        }
        attrs = attrs.font_features(ff);
    }

    let shaping = if !features.is_empty() {
        ct::Shaping::Advanced
    } else {
        gtext::to_shaping(adv_text::Shaping::Auto, content)
    };
    buffer.set_text(font_system.raw(), content, &attrs, shaping, None);
    let min_bounds = gtext::align(&mut buffer, font_system.raw(), align_x);
    RAW_TEXT_SHAPE_CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    RAW_TEXT_SHAPE_US.fetch_add(
        t0.elapsed().as_micros() as u64,
        std::sync::atomic::Ordering::Relaxed,
    );

    let out = RawTextBuffer {
        buffer: Arc::new(buffer),
        min_bounds,
        align_x,
        align_y,
    };
    RAW_TEXT_CACHE.with(|c| {
        let mut cache = c.borrow_mut();
        if cache.len() >= MAX_RAW_TEXT_CACHE {
            cache.remove(0);
        }
        cache.push((key, out.clone()));
    });
    out
}

/// Zero-`unsafe` dispatch to `iced_graphics::text::Renderer::fill_raw` across `iced::Renderer`,
/// `iced_wgpu::Renderer`, and `iced_tiny_skia::Renderer`.
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
pub(super) fn try_draw_raw_text<R: 'static>(
    renderer: &mut R,
    raw: &RawTextBuffer,
    position: Point,
    color: Color,
    clip_bounds: Rectangle,
) -> bool {
    use iced_graphics::text::{Raw, Renderer as GTextRenderer};

    let make_raw = || Raw {
        buffer: Arc::downgrade(&raw.buffer),
        position,
        color,
        clip_bounds,
    };

    let any = renderer as &mut dyn Any;
    if let Some(r) = any.downcast_mut::<iced::Renderer>() {
        GTextRenderer::fill_raw(r, make_raw());
        return true;
    }
    #[cfg(feature = "wgpu")]
    if let Some(r) = any.downcast_mut::<iced_wgpu::Renderer>() {
        GTextRenderer::fill_raw(r, make_raw());
        return true;
    }
    #[cfg(feature = "tiny-skia")]
    if let Some(r) = any.downcast_mut::<iced_tiny_skia::Renderer>() {
        GTextRenderer::fill_raw(r, make_raw());
        return true;
    }
    false
}
