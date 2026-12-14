//! CSS `font-feature-settings` (`#65`), `font-variant-numeric` (`#64`), and `font-smoothing`
//! (`#60`) typed OpenType feature table and fallback typographic span shaping.

use iced::advanced::text::{self as adv_text, Paragraph};
use iced::border::Border;
use iced::font::Font;
use iced::{Background, Color, Pixels, Rectangle, Shadow};

use iss_core::storage::SmallCopyCow;
use iss_core::values::FontFeatureTag;
use iss_core::{FontSmoothing, FontVariantNumeric};

use super::extended::{PlacedSpan, SpanExtra};
use super::wrap::measure_str_plain;

/// Parsed CSS `font-feature-settings` + `font-variant-numeric` OpenType feature table.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub(super) struct ParsedFontFeatures {
    tags: SmallCopyCow<FontFeatureTag, 4>,
}

impl ParsedFontFeatures {
    /// Parses CSS `font-feature-settings` combined with `font-variant-numeric` (`#64` + `#65`).
    ///
    /// Per CSS Fonts 4, `font-variant-numeric` establishes baseline tags which explicit
    /// `font-feature-settings` declarations override.
    pub(super) fn parse(raw: Option<&str>, fvn: FontVariantNumeric) -> Self {
        let mut tags: Vec<FontFeatureTag> = Vec::new();
        let mut set_tag = |tag: [u8; 4], value: u32| {
            if let Some(existing) = tags.iter_mut().find(|f| f.tag == tag) {
                existing.value = value;
            } else {
                tags.push(FontFeatureTag::new(tag, value));
            }
        };

        // 1. Seed OpenType tags from `font-variant-numeric` (`#64`), unless `normal-nums`.
        if !fvn.is_empty() && !fvn.contains(FontVariantNumeric::NORMAL) {
            if fvn.contains(FontVariantNumeric::ORDINAL) {
                set_tag(*b"ordn", 1);
            }
            if fvn.contains(FontVariantNumeric::SLASHED_ZERO) {
                set_tag(*b"zero", 1);
            }
            if fvn.contains(FontVariantNumeric::LINING_NUMS) {
                set_tag(*b"lnum", 1);
            }
            if fvn.contains(FontVariantNumeric::OLDSTYLE_NUMS) {
                set_tag(*b"onum", 1);
            }
            if fvn.contains(FontVariantNumeric::PROPORTIONAL_NUMS) {
                set_tag(*b"pnum", 1);
            }
            if fvn.contains(FontVariantNumeric::TABULAR_NUMS) {
                set_tag(*b"tnum", 1);
            }
            if fvn.contains(FontVariantNumeric::DIAGONAL_FRACTIONS) {
                set_tag(*b"frac", 1);
            }
            if fvn.contains(FontVariantNumeric::STACKED_FRACTIONS) {
                set_tag(*b"afrc", 1);
            }
        }

        // 2. Parse comma-separated CSS `font-feature-settings` declarations via typed `FontFeatureTag`.
        if let Some(raw_str) = raw {
            let trimmed = raw_str.trim();
            if trimmed.eq_ignore_ascii_case("normal") {
                return Self {
                    tags: SmallCopyCow::EMPTY,
                };
            }
            let parsed = FontFeatureTag::parse_css_list(trimmed);
            for feat in parsed.as_slice() {
                set_tag(feat.tag, feat.value);
            }
        }

        Self {
            tags: SmallCopyCow::from_vec(tags),
        }
    }

    #[inline]
    pub(super) fn is_empty(&self) -> bool {
        self.tags.is_empty()
    }

    #[inline]
    pub(super) fn tags(&self) -> &[FontFeatureTag] {
        self.tags.as_slice()
    }

    #[inline]
    pub(super) fn tag_value(&self, tag: [u8; 4]) -> Option<u32> {
        self.tags
            .as_slice()
            .iter()
            .find(|f| f.tag == tag)
            .map(|f| f.value)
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

    /// Returns `true` when any explicit typographic span transformation (`smcp`, `c2sc`, `afrc`,
    /// or software fallbacks on non-HarfBuzz backends) is active.
    ///
    /// On `wgpu` and `tiny-skia`, `tnum`, `zero` (`slashed-zero`), `frac` (`diagonal-fractions`),
    /// `ordn` (`ordinal`), `sups`, `subs`, `lnum`, `onum`, and `pnum` are shaped natively by
    /// `cosmic-text 0.15` + `harfrust` via OpenType GSUB/GPOS tables.
    #[inline]
    pub(super) fn has_custom_span_shaping(&self) -> bool {
        #[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
        {
            self.small_caps() || self.all_small_caps() || self.stacked_fractions()
        }
        #[cfg(not(any(feature = "wgpu", feature = "tiny-skia")))]
        {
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
                    #[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
                    raw_buf: None,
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
                    #[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
                    raw_buf: None,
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
                    #[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
                    raw_buf: None,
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
