//! Extended text measurement, wrapping, line clamping, truncation, and span layout.

use std::borrow::Cow;

use iced::advanced::layout;
use iced::advanced::text::{self as adv_text, Paragraph};
use iced::alignment;
use iced::font::Font;
use iced::widget::text;
use iced::{Color, Length, Pixels, Size};

use iss_core::{
    ColdBackground, ColdEffects, DecorationColor, Hyphens, LetterSpacing, LineHeight,
    OverflowWrap, TextAlign, TextDecorationLine, TextDecorationStyle, TextDecorationThickness,
    TextOverflow, TextUnderlineOffset, TextWrap, WhiteSpace, WordBreak,
};

use crate::to_iced_color;
use super::decorations::draw_styled_line;
use super::resolve_horizontal_align;

#[derive(Debug, Clone)]
pub(super) struct ExtendedConfig<'a> {
    pub(super) content: Cow<'a, str>,
    pub(super) width: Length,
    pub(super) fast_width: Length,
    pub(super) height: Length,
    pub(super) font_size: Option<f32>,
    pub(super) line_height: Option<LineHeight>,
    pub(super) font: Option<Font>,
    pub(super) color: Option<Color>,
    pub(super) text_align: TextAlign,
    pub(super) white_space: WhiteSpace,
    pub(super) truncate: bool,
    pub(super) text_overflow: Option<TextOverflow>,
    pub(super) text_wrap: Option<TextWrap>,
    pub(super) word_break: Option<WordBreak>,
    pub(super) overflow_wrap: Option<OverflowWrap>,
    pub(super) hyphens: Option<Hyphens>,
    pub(super) letter_spacing: Option<LetterSpacing>,
    pub(super) tabular_nums: bool,
    pub(super) line_clamp: Option<u16>,
    pub(super) text_indent: f32,
    pub(super) decoration_line: TextDecorationLine,
    pub(super) decoration_color: Option<DecorationColor>,
    pub(super) decoration_style: TextDecorationStyle,
    pub(super) decoration_thickness: TextDecorationThickness,
    pub(super) underline_offset: TextUnderlineOffset,
    pub(super) clip_overflow: bool,
    pub(super) fast_wrapping: text::Wrapping,
    pub(super) bg_clip_gradient: Option<ColdBackground>,
    pub(super) text_shadow_effects: Option<Box<ColdEffects>>,
    pub(super) has_text_shadow_prop: bool,
    pub(super) opacity: f32,
}

pub(super) struct PlacedSpan<P: Paragraph> {
    pub(super) x_offset: f32,
    pub(super) para: P,
}

pub(super) struct MeasuredLine<P: Paragraph> {
    pub(super) width: f32,
    pub(super) indent: f32,
    pub(super) spans: Vec<PlacedSpan<P>>,
}

pub(super) struct ExtendedState<P: Paragraph> {
    pub(super) native_para: Option<P>,
    pub(super) lines: Vec<MeasuredLine<P>>,
    pub(super) total_size: Size,
    pub(super) line_h_px: f32,
    pub(super) font_sz_px: f32,
    pub(super) resolved_font: Font,
    pub(super) max_digit_w: f32,
    pub(super) cached_max_w: f32,
    pub(super) cached_inside_indent: f32,
    pub(super) cached_content_hash: u64,
}

impl<P: Paragraph> Default for ExtendedState<P> {
    fn default() -> Self {
        Self {
            native_para: None,
            lines: Vec::new(),
            total_size: Size::ZERO,
            line_h_px: 20.8,
            font_sz_px: 16.0,
            resolved_font: Font::DEFAULT,
            max_digit_w: 0.0,
            cached_max_w: -1.0,
            cached_inside_indent: -1.0,
            cached_content_hash: 0,
        }
    }
}

pub(super) fn quick_hash(s: &str, cfg: &ExtendedConfig<'_>) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100000001b3);
    }
    if let Some(sz) = cfg.font_size {
        h ^= u64::from(sz.to_bits());
        h = h.wrapping_mul(0x100000001b3);
    }
    if let Some(f) = cfg.font {
        h ^= (f.weight as u64) ^ ((f.style as u64) << 8);
        h = h.wrapping_mul(0x100000001b3);
    }
    h ^= u64::from(cfg.text_indent.to_bits());
    h
}

pub(super) fn measure_str_plain<P: Paragraph<Font = Font>>(
    s: &str,
    font: Font,
    size: f32,
    line_height: adv_text::LineHeight,
) -> (f32, P) {
    let p = P::with_text(adv_text::Text {
        content: s,
        bounds: Size::new(f32::INFINITY, f32::INFINITY),
        size: Pixels(size),
        line_height,
        font,
        horizontal_alignment: alignment::Horizontal::Left,
        vertical_alignment: alignment::Vertical::Top,
        shaping: adv_text::Shaping::Advanced,
        wrapping: adv_text::Wrapping::None,
    });
    let w = p.min_width();
    (w, p)
}

fn measure_str_width<P: Paragraph<Font = Font>>(
    s: &str,
    font: Font,
    size: f32,
    line_height: adv_text::LineHeight,
    tracking_px: f32,
    tabular_nums: bool,
    max_digit_w: f32,
) -> f32 {
    if s.is_empty() {
        return 0.0;
    }
    if !tabular_nums && tracking_px.abs() < 1e-4 {
        return measure_str_plain::<P>(s, font, size, line_height).0;
    }
    if tabular_nums {
        let mut w = 0.0_f32;
        let mut char_count = 0usize;
        let mut run = String::new();
        for ch in s.chars() {
            char_count += 1;
            if ch.is_ascii_digit() {
                if !run.is_empty() {
                    w += measure_str_plain::<P>(&run, font, size, line_height).0;
                    run.clear();
                }
                w += max_digit_w;
            } else {
                run.push(ch);
            }
        }
        if !run.is_empty() {
            w += measure_str_plain::<P>(&run, font, size, line_height).0;
        }
        if tracking_px.abs() >= 1e-4 && char_count > 1 {
            w += tracking_px * ((char_count - 1) as f32);
        }
        return w.max(0.0);
    }
    let base_w = measure_str_plain::<P>(s, font, size, line_height).0;
    let n = s.chars().count();
    if n > 1 {
        (base_w + tracking_px * ((n - 1) as f32)).max(0.0)
    } else {
        base_w
    }
}

fn compute_max_digit_width<P: Paragraph<Font = Font>>(
    font: Font,
    size: f32,
    line_height: adv_text::LineHeight,
) -> f32 {
    let mut max_w = 0.0_f32;
    let digits = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
    for d in digits {
        let (w, _) = measure_str_plain::<P>(d, font, size, line_height);
        if w > max_w {
            max_w = w;
        }
    }
    max_w
}

fn strip_soft_hyphens(s: &str) -> String {
    if s.contains('\u{00AD}') {
        s.replace('\u{00AD}', "")
    } else {
        s.to_owned()
    }
}

/// Wraps a single explicit paragraph (no `\n`) into visual lines obeying `max_w`, `first_indent`,
/// `word_break`, `overflow_wrap`, `hyphens`, `tracking`, and `tabular_nums`.
#[allow(clippy::too_many_arguments)]
fn wrap_paragraph<P: Paragraph<Font = Font>>(
    raw: &str,
    max_w: f32,
    first_indent: f32,
    allow_wrap: bool,
    break_all: bool,
    break_word: bool,
    hyphens_manual: bool,
    preserve_spaces: bool,
    font: Font,
    size: f32,
    line_height: adv_text::LineHeight,
    tracking_px: f32,
    tabular_nums: bool,
    max_digit_w: f32,
) -> Vec<(String, f32, f32)> {
    let measure = |s: &str| {
        measure_str_width::<P>(s, font, size, line_height, tracking_px, tabular_nums, max_digit_w)
    };

    if !allow_wrap || !max_w.is_finite() {
        let clean = strip_soft_hyphens(raw);
        let w = measure(&clean);
        return vec![(clean, w, first_indent)];
    }

    let mut out: Vec<(String, f32, f32)> = Vec::new();
    let mut cur_line = String::new();
    let mut line_idx = 0usize;

    let avail_for = |idx: usize| -> f32 {
        if idx == 0 {
            (max_w - first_indent).max(1.0)
        } else {
            max_w.max(1.0)
        }
    };

    if break_all {
        let clean = strip_soft_hyphens(raw);
        for ch in clean.chars() {
            let mut candidate = cur_line.clone();
            candidate.push(ch);
            let avail = avail_for(line_idx);
            if !cur_line.is_empty() && measure(&candidate) > avail + 0.25 {
                let w = measure(&cur_line);
                let ind = if line_idx == 0 { first_indent } else { 0.0 };
                out.push((std::mem::take(&mut cur_line), w, ind));
                line_idx += 1;
                if ch != ' ' || preserve_spaces {
                    cur_line.push(ch);
                }
            } else {
                cur_line.push(ch);
            }
        }
        let w = measure(&cur_line);
        let ind = if line_idx == 0 { first_indent } else { 0.0 };
        out.push((cur_line, w, ind));
        return out;
    }

    // Tokenize into alternating word and space tokens.
    let mut tokens: Vec<String> = Vec::new();
    let mut buf = String::new();
    let mut in_space = false;
    for ch in raw.chars() {
        let is_sp = ch == ' ';
        if buf.is_empty() {
            in_space = is_sp;
            buf.push(ch);
        } else if is_sp == in_space {
            buf.push(ch);
        } else {
            tokens.push(std::mem::take(&mut buf));
            in_space = is_sp;
            buf.push(ch);
        }
    }
    if !buf.is_empty() {
        tokens.push(buf);
    }
    if tokens.is_empty() {
        return vec![(String::new(), 0.0, first_indent)];
    }

    let mut i = 0usize;
    while i < tokens.len() {
        let tok = tokens[i].clone();
        i += 1;
        let is_sp = tok.starts_with(' ');
        if is_sp && cur_line.is_empty() && !preserve_spaces {
            continue;
        }
        let clean_tok = strip_soft_hyphens(&tok);
        let mut candidate = cur_line.clone();
        candidate.push_str(&clean_tok);
        let avail = avail_for(line_idx);

        if measure(&candidate) <= avail + 0.25 {
            cur_line = candidate;
            continue;
        }

        if is_sp {
            if !preserve_spaces {
                let trimmed = cur_line.trim_end_matches(' ').to_owned();
                let w = measure(&trimmed);
                let ind = if line_idx == 0 { first_indent } else { 0.0 };
                out.push((trimmed, w, ind));
                cur_line.clear();
                line_idx += 1;
                continue;
            }
            // In pre-wrap/break-spaces, flush and drop or keep spaces on next line.
            let w = measure(&cur_line);
            let ind = if line_idx == 0 { first_indent } else { 0.0 };
            out.push((std::mem::take(&mut cur_line), w, ind));
            line_idx += 1;
            continue;
        }

        // Try manual soft-hyphen breaking before pushing to next line!
        if hyphens_manual && tok.contains('\u{00AD}') {
            let parts: Vec<&str> = tok.split('\u{00AD}').collect();
            let mut best_k: Option<usize> = None;
            let mut prefix_clean = String::new();
            for (k, part) in parts.iter().enumerate() {
                if k + 1 == parts.len() {
                    break;
                }
                prefix_clean.push_str(part);
                let mut test = cur_line.clone();
                test.push_str(&prefix_clean);
                test.push('-');
                if measure(&test) <= avail + 0.25 {
                    best_k = Some(k);
                } else {
                    break;
                }
            }
            if let Some(k) = best_k {
                let mut left_str = cur_line.clone();
                for part in &parts[..=k] {
                    left_str.push_str(part);
                }
                left_str.push('-');
                let w = measure(&left_str);
                let ind = if line_idx == 0 { first_indent } else { 0.0 };
                out.push((left_str, w, ind));
                cur_line.clear();
                line_idx += 1;
                let remainder = parts[k + 1..].join("\u{00AD}");
                if !remainder.is_empty() {
                    tokens.insert(i, remainder);
                }
                continue;
            }
        }

        // Flush current line if non-empty, then retry token on fresh line.
        if !cur_line.is_empty() {
            let flushed = if preserve_spaces {
                std::mem::take(&mut cur_line)
            } else {
                let t = cur_line.trim_end_matches(' ').to_owned();
                cur_line.clear();
                t
            };
            let w = measure(&flushed);
            let ind = if line_idx == 0 { first_indent } else { 0.0 };
            out.push((flushed, w, ind));
            line_idx += 1;
            tokens.insert(i, tok);
            continue;
        }

        // Token itself is wider than an empty line.
        if break_word {
            let mut piece = String::new();
            for ch in clean_tok.chars() {
                let mut test = piece.clone();
                test.push(ch);
                let av = avail_for(line_idx);
                if !piece.is_empty() && measure(&test) > av + 0.25 {
                    let w = measure(&piece);
                    let ind = if line_idx == 0 { first_indent } else { 0.0 };
                    out.push((std::mem::take(&mut piece), w, ind));
                    line_idx += 1;
                }
                piece.push(ch);
            }
            cur_line = piece;
        } else {
            cur_line = clean_tok;
        }
    }

    if !cur_line.is_empty() || out.is_empty() {
        let flushed = if preserve_spaces {
            cur_line
        } else {
            cur_line.trim_end_matches(' ').to_owned()
        };
        let w = measure(&flushed);
        let ind = if line_idx == 0 { first_indent } else { 0.0 };
        out.push((flushed, w, ind));
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn truncate_line_with_ellipsis<P: Paragraph<Font = Font>>(
    line: &str,
    max_w: f32,
    font: Font,
    size: f32,
    line_height: adv_text::LineHeight,
    tracking_px: f32,
    tabular_nums: bool,
    max_digit_w: f32,
) -> (String, f32) {
    let ellipsis = "\u{2026}";
    let measure = |s: &str| {
        measure_str_width::<P>(s, font, size, line_height, tracking_px, tabular_nums, max_digit_w)
    };
    let ell_w = measure(ellipsis);
    if max_w <= ell_w {
        return (ellipsis.to_owned(), ell_w);
    }
    let chars: Vec<char> = line.chars().collect();
    let mut lo = 0usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let prefix: String = chars[..mid].iter().collect();
        let trimmed = prefix.trim_end();
        let mut cand = String::with_capacity(trimmed.len() + 3);
        cand.push_str(trimmed);
        cand.push_str(ellipsis);
        if measure(&cand) <= max_w + 0.25 {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let prefix: String = chars[..lo].iter().collect();
    let trimmed = prefix.trim_end();
    let mut final_s = String::with_capacity(trimmed.len() + 3);
    final_s.push_str(trimmed);
    final_s.push_str(ellipsis);
    let w = measure(&final_s);
    (final_s, w)
}

pub(super) struct ExtendedText<'a, Theme, Renderer>
where
    Theme: text::Catalog,
    Renderer: adv_text::Renderer<Font = Font>,
{
    pub(super) cfg: ExtendedConfig<'a>,
    pub(super) class: Theme::Class<'a>,
    pub(super) _marker: std::marker::PhantomData<Renderer>,
}

#[allow(clippy::too_many_arguments)]
fn push_tracked_spans<P: Paragraph<Font = Font>>(
    segment: &str,
    font: Font,
    font_sz: f32,
    iced_lh: adv_text::LineHeight,
    tracking_px: f32,
    cx: &mut f32,
    out: &mut Vec<PlacedSpan<P>>,
) {
    let mut prev_prefix_w = 0.0_f32;
    let mut byte_end = 0usize;
    let total_chars = segment.chars().count();
    for (idx, ch) in segment.chars().enumerate() {
        byte_end += ch.len_utf8();
        let (prefix_w, prefix_para) =
            measure_str_plain::<P>(&segment[..byte_end], font, font_sz, iced_lh);
        let adv = (prefix_w - prev_prefix_w).max(0.0);
        prev_prefix_w = prefix_w;

        let char_para = if idx == 0 {
            prefix_para
        } else {
            let mut buf = [0u8; 4];
            let cs = ch.encode_utf8(&mut buf);
            measure_str_plain::<P>(cs, font, font_sz, iced_lh).1
        };
        out.push(PlacedSpan {
            x_offset: *cx,
            para: char_para,
        });
        *cx += adv;
        if idx + 1 < total_chars {
            *cx += tracking_px;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn build_line_spans<P: Paragraph<Font = Font>>(
    line_text: &str,
    is_last_in_paragraph: bool,
    avail_w: f32,
    text_align: TextAlign,
    tabular_nums: bool,
    max_digit_w: f32,
    tracking_px: f32,
    per_char: bool,
    font: Font,
    font_sz: f32,
    iced_lh: adv_text::LineHeight,
) -> Vec<PlacedSpan<P>> {
    if line_text.is_empty() {
        return Vec::new();
    }

    // 1. Justified multi-word non-final line (each word pre-shaped once during layout)
    if text_align == TextAlign::Justify
        && !is_last_in_paragraph
        && tracking_px.abs() < 1e-4
        && !tabular_nums
        && !per_char
    {
        let words: Vec<&str> = line_text.split_whitespace().collect();
        if words.len() >= 2 {
            let mut shaped: Vec<(f32, P)> = Vec::with_capacity(words.len());
            let mut sum_w = 0.0_f32;
            for w_str in &words {
                let (ww, wp) = measure_str_plain::<P>(w_str, font, font_sz, iced_lh);
                sum_w += ww;
                shaped.push((ww, wp));
            }
            let gap = ((avail_w - sum_w) / ((words.len() - 1) as f32)).max(0.0);
            let mut spans = Vec::with_capacity(shaped.len());
            let mut cx = 0.0_f32;
            for (ww, wp) in shaped {
                spans.push(PlacedSpan {
                    x_offset: cx,
                    para: wp,
                });
                cx += ww + gap;
            }
            return spans;
        }
    }

    // 2. Fast single-paragraph line (decorations, clamp, transform, whitespace, indent, etc.)
    if !tabular_nums && tracking_px.abs() < 1e-4 && !per_char {
        let (_, p) = measure_str_plain::<P>(line_text, font, font_sz, iced_lh);
        return vec![PlacedSpan {
            x_offset: 0.0,
            para: p,
        }];
    }

    // 3. Tabular numerals (fixed-width digit cells + optional tracking, pre-shaped once)
    if tabular_nums {
        let mut spans: Vec<PlacedSpan<P>> = Vec::new();
        let mut cx = 0.0_f32;
        let mut run = String::new();
        let flush_run = |run: &mut String, cx: &mut f32, spans: &mut Vec<PlacedSpan<P>>| {
            if run.is_empty() {
                return;
            }
            if tracking_px.abs() < 1e-4 && !per_char {
                let (rw, rp) = measure_str_plain::<P>(run, font, font_sz, iced_lh);
                spans.push(PlacedSpan {
                    x_offset: *cx,
                    para: rp,
                });
                *cx += rw;
            } else {
                push_tracked_spans::<P>(run, font, font_sz, iced_lh, tracking_px, cx, spans);
            }
            run.clear();
        };

        let chars: Vec<char> = line_text.chars().collect();
        for (idx, &ch) in chars.iter().enumerate() {
            if ch.is_ascii_digit() {
                flush_run(&mut run, &mut cx, &mut spans);
                let mut buf = [0u8; 4];
                let ds = ch.encode_utf8(&mut buf);
                let (dw, dp) = measure_str_plain::<P>(ds, font, font_sz, iced_lh);
                let dx = ((max_digit_w - dw) * 0.5).max(0.0);
                spans.push(PlacedSpan {
                    x_offset: cx + dx,
                    para: dp,
                });
                cx += max_digit_w;
                if idx + 1 < chars.len() {
                    cx += tracking_px;
                }
            } else {
                run.push(ch);
            }
        }
        flush_run(&mut run, &mut cx, &mut spans);
        return spans;
    }

    // 4. Letter-spacing (tracking) per-grapheme pre-shaped spans preserving kerning advances
    let mut spans = Vec::with_capacity(line_text.chars().count());
    let mut cx = 0.0_f32;
    push_tracked_spans::<P>(line_text, font, font_sz, iced_lh, tracking_px, &mut cx, &mut spans);
    spans
}

impl<'a, Theme, Renderer> ExtendedText<'a, Theme, Renderer>
where
    Theme: text::Catalog,
    Renderer: adv_text::Renderer<Font = Font>,
{
    #[inline]
    pub(super) fn can_use_native_paragraph(&self, inside_indent: f32) -> bool {
        !self.cfg.decoration_line.has_any_line()
            && self.cfg.letter_spacing.is_none()
            && !self.cfg.tabular_nums
            && self.cfg.text_align != TextAlign::Justify
            && self.cfg.line_clamp.is_none()
            && !self.cfg.truncate
            && self.cfg.text_overflow.is_none()
            && self.cfg.text_indent == 0.0
            && inside_indent == 0.0
            && !matches!(self.cfg.text_wrap, Some(TextWrap::Balance | TextWrap::Pretty))
            && !matches!(self.cfg.hyphens, Some(Hyphens::Manual | Hyphens::Auto))
            && matches!(self.cfg.white_space, WhiteSpace::Normal | WhiteSpace::Nowrap)
            && !self.cfg.clip_overflow
            && self.cfg.bg_clip_gradient.is_none()
            && (!self.cfg.has_text_shadow_prop
                || self.cfg.font_size.is_some_and(|s| s >= 15.5))
    }

    pub(super) fn layout_lines(
        &self,
        state: &mut ExtendedState<Renderer::Paragraph>,
        renderer: &Renderer,
        limits: &layout::Limits,
        inside_indent: f32,
    ) -> layout::Node {
        if self.can_use_native_paragraph(inside_indent) {
            let eff_w = self.cfg.fast_width;
            let eff_h = self.cfg.height;
            let iced_lh = match (self.cfg.line_height, self.cfg.font_size) {
                (Some(LineHeight::Relative(r)), Some(sz)) => {
                    adv_text::LineHeight::Absolute(Pixels((sz * r).round()))
                }
                (Some(lh), _) => crate::to_iced_line_height(lh),
                (None, _) => adv_text::LineHeight::default(),
            };
            let h_align = resolve_horizontal_align(Some(self.cfg.text_align));
            let resolved_size = self.cfg.font_size.map(Pixels).unwrap_or_else(|| renderer.default_size());
            let resolved_font = self.cfg.font.unwrap_or_else(|| renderer.default_font());

            return layout::sized(limits, eff_w, eff_h, |inner_limits| {
                let bounds = inner_limits.max();
                let para = Renderer::Paragraph::with_text(adv_text::Text {
                    content: &self.cfg.content,
                    bounds,
                    size: resolved_size,
                    line_height: iced_lh,
                    font: resolved_font,
                    horizontal_alignment: h_align,
                    vertical_alignment: alignment::Vertical::Top,
                    shaping: adv_text::Shaping::Advanced,
                    wrapping: self.cfg.fast_wrapping,
                });
                let min_b = para.min_bounds();
                state.native_para = Some(para);
                state.lines.clear();
                state.total_size = min_b;
                min_b
            });
        }

        state.native_para = None;
        let limits = limits.width(self.cfg.width).height(self.cfg.height);
        let max_w = limits.max().width;

        let content_hash = quick_hash(&self.cfg.content, &self.cfg);
        if (state.cached_max_w - max_w).abs() < 0.05
            && (state.cached_inside_indent - inside_indent).abs() < 0.05
            && state.cached_content_hash == content_hash
        {
            let resolved = limits.resolve(self.cfg.width, self.cfg.height, state.total_size);
            return layout::Node::new(resolved);
        }

        let font_sz = self
            .cfg
            .font_size
            .unwrap_or_else(|| renderer.default_size().0);
        let resolved_font = self.cfg.font.unwrap_or_else(|| renderer.default_font());
        let line_h_px = match self.cfg.line_height {
            Some(LineHeight::Absolute(px)) => px,
            Some(LineHeight::Relative(r)) => (font_sz * r).round(),
            None => (font_sz * 1.3).round(),
        };
        let iced_lh = adv_text::LineHeight::Absolute(Pixels(line_h_px));
        let tracking_px = self
            .cfg
            .letter_spacing
            .map_or(0.0, |ls| ls.resolve_px(font_sz));
        let max_digit_w = if self.cfg.tabular_nums {
            compute_max_digit_width::<Renderer::Paragraph>(resolved_font, font_sz, iced_lh)
        } else {
            0.0
        };

        let first_indent = self.cfg.text_indent + inside_indent;
        let allow_wrap = !self.cfg.truncate
            && !matches!(self.cfg.white_space, WhiteSpace::Nowrap | WhiteSpace::Pre)
            && !matches!(self.cfg.text_wrap, Some(TextWrap::Nowrap));
        let break_all = matches!(self.cfg.word_break, Some(WordBreak::All));
        let break_word = matches!(
            self.cfg.overflow_wrap,
            Some(OverflowWrap::BreakWord | OverflowWrap::Anywhere)
        );
        let hyphens_manual = matches!(self.cfg.hyphens, Some(Hyphens::Manual | Hyphens::Auto));
        let preserve_spaces = matches!(
            self.cfg.white_space,
            WhiteSpace::Pre | WhiteSpace::PreWrap | WhiteSpace::BreakSpaces
        );

        let mut raw_lines: Vec<(String, f32, f32, bool)> = Vec::new();
        let paragraphs: Vec<&str> = self.cfg.content.split('\n').collect();
        for (p_idx, para_str) in paragraphs.iter().enumerate() {
            let p_indent = if p_idx == 0 { first_indent } else { 0.0 };
            let mut wrapped = wrap_paragraph::<Renderer::Paragraph>(
                para_str,
                max_w,
                p_indent,
                allow_wrap,
                break_all,
                break_word,
                hyphens_manual,
                preserve_spaces,
                resolved_font,
                font_sz,
                iced_lh,
                tracking_px,
                self.cfg.tabular_nums,
                max_digit_w,
            );
            // `text-wrap: balance`: binary-search narrower width preserving line count (2..=6 lines).
            if matches!(self.cfg.text_wrap, Some(TextWrap::Balance))
                && allow_wrap
                && max_w.is_finite()
                && (2..=6).contains(&wrapped.len())
            {
                let target_count = wrapped.len();
                let mut lo = max_w * 0.4;
                let mut hi = max_w;
                for _ in 0..8 {
                    let mid = (lo + hi) * 0.5;
                    let trial = wrap_paragraph::<Renderer::Paragraph>(
                        para_str,
                        mid,
                        p_indent,
                        allow_wrap,
                        break_all,
                        break_word,
                        hyphens_manual,
                        preserve_spaces,
                        resolved_font,
                        font_sz,
                        iced_lh,
                        tracking_px,
                        self.cfg.tabular_nums,
                        max_digit_w,
                    );
                    if trial.len() <= target_count {
                        wrapped = trial;
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
            }
            let last = wrapped.len().saturating_sub(1);
            for (l_idx, (txt, w, ind)) in wrapped.into_iter().enumerate() {
                raw_lines.push((txt, w, ind, l_idx == last));
            }
        }

        // Apply `line-clamp` (N lines + ellipsis if overflowed, matching Chromium `-webkit-line-clamp`).
        if let Some(clamp_n) = self.cfg.line_clamp {
            let n = clamp_n as usize;
            if raw_lines.len() > n && n > 0 {
                raw_lines.truncate(n);
                let last_idx = n - 1;
                let (ref mut last_txt, ref mut last_w, last_ind, _) = raw_lines[last_idx];
                let avail = if max_w.is_finite() {
                    (max_w - last_ind).max(1.0)
                } else {
                    *last_w
                };
                let mut with_ell = last_txt.trim_end().to_owned();
                with_ell.push('\u{2026}');
                let ell_w = measure_str_width::<Renderer::Paragraph>(
                    &with_ell,
                    resolved_font,
                    font_sz,
                    iced_lh,
                    tracking_px,
                    self.cfg.tabular_nums,
                    max_digit_w,
                );
                if ell_w <= avail + 0.25 {
                    *last_txt = with_ell;
                    *last_w = ell_w;
                } else {
                    let (trunc, tw) = truncate_line_with_ellipsis::<Renderer::Paragraph>(
                        last_txt,
                        avail,
                        resolved_font,
                        font_sz,
                        iced_lh,
                        tracking_px,
                        self.cfg.tabular_nums,
                        max_digit_w,
                    );
                    *last_txt = trunc;
                    *last_w = tw;
                }
                raw_lines[last_idx].3 = true;
            }
        }

        // Apply `truncate` or `text-ellipsis` on single-line nowrap overflow.
        let want_ellipsis =
            self.cfg.truncate || matches!(self.cfg.text_overflow, Some(TextOverflow::Ellipsis));
        if want_ellipsis && !allow_wrap && max_w.is_finite() {
            for (txt, w, ind, _) in &mut raw_lines {
                let avail = (max_w - *ind).max(1.0);
                if *w > avail + 0.25 {
                    let (trunc, tw) = truncate_line_with_ellipsis::<Renderer::Paragraph>(
                        txt,
                        avail,
                        resolved_font,
                        font_sz,
                        iced_lh,
                        tracking_px,
                        self.cfg.tabular_nums,
                        max_digit_w,
                    );
                    *txt = trunc;
                    *w = tw;
                }
            }
        }

        let mut max_line_w: f32 = 0.0;
        for (_, w, ind, _) in &raw_lines {
            max_line_w = max_line_w.max((*w + *ind).max(0.0));
        }

        let total_h = (raw_lines.len().max(1) as f32) * line_h_px;
        let final_w = if max_w.is_finite() && (self.cfg.clip_overflow || self.cfg.truncate) {
            max_line_w.min(max_w)
        } else {
            max_line_w
        };
        let resolved = limits.resolve(self.cfg.width, self.cfg.height, Size::new(final_w, total_h));

        let mut measured: Vec<MeasuredLine<Renderer::Paragraph>> =
            Vec::with_capacity(raw_lines.len());
        for (txt, w, ind, is_last) in raw_lines {
            let avail_w = (resolved.width - ind).max(0.0);
            let spans = build_line_spans::<Renderer::Paragraph>(
                &txt,
                is_last,
                avail_w,
                self.cfg.text_align,
                self.cfg.tabular_nums,
                max_digit_w,
                tracking_px,
                self.cfg.bg_clip_gradient.is_some(),
                resolved_font,
                font_sz,
                iced_lh,
            );
            measured.push(MeasuredLine {
                width: w,
                indent: ind,
                spans,
            });
        }

        state.lines = measured;
        state.total_size = Size::new(final_w, total_h);
        state.line_h_px = line_h_px;
        state.font_sz_px = font_sz;
        state.resolved_font = resolved_font;
        state.max_digit_w = max_digit_w;
        state.cached_max_w = max_w;
        state.cached_inside_indent = inside_indent;
        state.cached_content_hash = content_hash;
        layout::Node::new(resolved)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_decorations(
        &self,
        renderer: &mut Renderer,
        x: f32,
        line_y: f32,
        width: f32,
        font_sz: f32,
        line_h: f32,
        text_color: Color,
    ) {
        if !self.cfg.decoration_line.has_any_line() || width <= 0.0 {
            return;
        }
        let color = match self.cfg.decoration_color {
            Some(DecorationColor::Color(c)) => to_iced_color(c),
            _ => text_color,
        };
        if color.a <= 0.0 {
            return;
        }
        let thickness = match self.cfg.decoration_thickness {
            TextDecorationThickness::Px(px) => px,
            TextDecorationThickness::Auto | TextDecorationThickness::FromFont => {
                (font_sz / 14.0).clamp(1.0, 2.0).round()
            }
        };
        if thickness <= 0.0 {
            return;
        }

        let half_leading = ((line_h - font_sz * 1.21) * 0.5).max(0.0);
        let baseline_y = line_y + half_leading + font_sz * 0.835;

        let draw_stroke = |renderer: &mut Renderer, y: f32| {
            draw_styled_line(renderer, x, y, width, thickness, self.cfg.decoration_style, color);
        };

        if self.cfg.decoration_line.contains(TextDecorationLine::UNDERLINE) {
            let offset = match self.cfg.underline_offset {
                TextUnderlineOffset::Px(px) => px + 1.5,
                TextUnderlineOffset::Auto => 2.0,
            };
            draw_stroke(renderer, (baseline_y + offset).round());
        }
        if self.cfg.decoration_line.contains(TextDecorationLine::OVERLINE) {
            let oy = (line_y + half_leading - font_sz * 0.12 - (thickness - 1.0)).round();
            draw_stroke(renderer, oy);
        }
        if self.cfg.decoration_line.contains(TextDecorationLine::LINE_THROUGH) {
            let sy = (baseline_y - font_sz * 0.30).round();
            draw_stroke(renderer, sy);
        }
    }
}
