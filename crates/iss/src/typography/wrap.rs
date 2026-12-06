//! Paragraph measurement, word/character wrapping, ellipsis truncation, and tracked/tabular spans.

use std::any::TypeId;
use std::cell::RefCell;
use std::collections::HashMap;

use iced::advanced::text::{self as adv_text, Paragraph};
use iced::alignment;
use iced::font::Font;
use iced::{Pixels, Size};

type DigitWidthCacheKey = (TypeId, Font, u32, u8, u32);
type MeasureWidthEntry = (&'static str, Font, u32, u8, u32, String, f32);

thread_local! {
    static MAX_DIGIT_WIDTH_CACHE: RefCell<Vec<(DigitWidthCacheKey, f32)>> =
        const { RefCell::new(Vec::new()) };
    static MEASURE_WIDTH_CACHE: RefCell<HashMap<u64, MeasureWidthEntry>> =
        RefCell::new(HashMap::new());
}

#[inline]
fn hash_measure_key(
    p_name: &'static str,
    font: Font,
    size_bits: u32,
    lh_tag: u8,
    lh_bits: u32,
    s: &str,
) -> u64 {
    use std::hash::{Hash, Hasher};
    struct Fnv(u64);
    impl Hasher for Fnv {
        #[inline]
        fn finish(&self) -> u64 {
            self.0
        }
        #[inline]
        fn write(&mut self, bytes: &[u8]) {
            for &b in bytes {
                self.0 ^= u64::from(b);
                self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
            }
        }
    }
    let mut h = Fnv(0xcbf2_9ce4_8422_2325);
    p_name.hash(&mut h);
    font.hash(&mut h);
    size_bits.hash(&mut h);
    lh_tag.hash(&mut h);
    lh_bits.hash(&mut h);
    s.hash(&mut h);
    h.finish()
}

use iss_core::TextAlign;

use super::extended::{PlacedSpan, SpanExtra};

/// Bundled line-wrapping and glyph-measurement parameters for [`wrap_paragraph`],
/// [`truncate_line_with_ellipsis`], and [`measure_str_width`].
#[derive(Debug, Clone, Copy)]
pub(super) struct WrapConfig {
    pub(super) allow_wrap: bool,
    pub(super) break_all: bool,
    pub(super) break_word: bool,
    pub(super) hyphens_manual: bool,
    pub(super) preserve_spaces: bool,
    pub(super) font: Font,
    pub(super) size: f32,
    pub(super) line_height: adv_text::LineHeight,
    pub(super) tracking_px: f32,
    pub(super) tabular_nums: bool,
    pub(super) max_digit_w: f32,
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
        align_x: adv_text::Alignment::Left,
        align_y: alignment::Vertical::Top,
        shaping: adv_text::Shaping::Auto,
        wrapping: adv_text::Wrapping::None,
    });
    let w = p.min_width();
    (w, p)
}

pub(super) fn measure_str_plain_width<P: Paragraph<Font = Font>>(
    s: &str,
    font: Font,
    size: f32,
    line_height: adv_text::LineHeight,
) -> f32 {
    if s.is_empty() {
        return 0.0;
    }
    let p_name = core::any::type_name::<P>();
    let size_bits = size.to_bits();
    let (lh_tag, lh_bits) = match line_height {
        adv_text::LineHeight::Relative(r) => (0u8, r.to_bits()),
        adv_text::LineHeight::Absolute(px) => (1u8, px.0.to_bits()),
    };
    let h = hash_measure_key(p_name, font, size_bits, lh_tag, lh_bits, s);
    if let Some(hit) = MEASURE_WIDTH_CACHE.with(|c| {
        let map = c.borrow();
        map.get(&h).and_then(|e| {
            if e.0 == p_name
                && e.1 == font
                && e.2 == size_bits
                && e.3 == lh_tag
                && e.4 == lh_bits
                && e.5 == s
            {
                Some(e.6)
            } else {
                None
            }
        })
    }) {
        return hit;
    }
    let (w, _) = measure_str_plain::<P>(s, font, size, line_height);
    MEASURE_WIDTH_CACHE.with(|c| {
        let mut map = c.borrow_mut();
        if map.len() >= 2048 {
            map.clear();
        }
        map.insert(h, (p_name, font, size_bits, lh_tag, lh_bits, s.to_owned(), w));
    });
    w
}

pub(super) fn measure_str_width<P: Paragraph<Font = Font>>(s: &str, cfg: &WrapConfig) -> f32 {
    if s.is_empty() {
        return 0.0;
    }
    if !cfg.tabular_nums && cfg.tracking_px.abs() < 1e-4 {
        return measure_str_plain_width::<P>(s, cfg.font, cfg.size, cfg.line_height);
    }
    if cfg.tabular_nums {
        let mut w = 0.0_f32;
        let mut char_count = 0usize;
        let mut run = String::new();
        for ch in s.chars() {
            char_count += 1;
            if ch.is_ascii_digit() {
                if !run.is_empty() {
                    w += measure_str_plain_width::<P>(&run, cfg.font, cfg.size, cfg.line_height);
                    run.clear();
                }
                w += cfg.max_digit_w;
            } else {
                run.push(ch);
            }
        }
        if !run.is_empty() {
            w += measure_str_plain_width::<P>(&run, cfg.font, cfg.size, cfg.line_height);
        }
        if cfg.tracking_px.abs() >= 1e-4 && char_count > 1 {
            w += cfg.tracking_px * ((char_count - 1) as f32);
        }
        return w.max(0.0);
    }
    let base_w = measure_str_plain_width::<P>(s, cfg.font, cfg.size, cfg.line_height);
    let n = s.chars().count();
    if n > 1 {
        (base_w + cfg.tracking_px * ((n - 1) as f32)).max(0.0)
    } else {
        base_w
    }
}

pub(super) fn compute_max_digit_width<P: Paragraph<Font = Font> + 'static>(
    font: Font,
    size: f32,
    line_height: adv_text::LineHeight,
) -> f32 {
    let (lh_tag, lh_bits) = match line_height {
        adv_text::LineHeight::Relative(r) => (0u8, r.to_bits()),
        adv_text::LineHeight::Absolute(px) => (1u8, px.0.to_bits()),
    };
    let key = (TypeId::of::<P>(), font, size.to_bits(), lh_tag, lh_bits);
    if let Some(hit) = MAX_DIGIT_WIDTH_CACHE.with(|c| {
        c.borrow()
            .iter()
            .find(|(k, _)| *k == key)
            .map(|&(_, w)| w)
    }) {
        return hit;
    }
    let mut max_w = 0.0_f32;
    let digits = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
    for d in digits {
        let (w, _) = measure_str_plain::<P>(d, font, size, line_height);
        if w > max_w {
            max_w = w;
        }
    }
    MAX_DIGIT_WIDTH_CACHE.with(|c| {
        let mut cache = c.borrow_mut();
        if cache.len() >= 64 {
            cache.remove(0);
        }
        cache.push((key, max_w));
    });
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
pub(super) fn wrap_paragraph<P: Paragraph<Font = Font>>(
    raw: &str,
    max_w: f32,
    first_indent: f32,
    cfg: &WrapConfig,
) -> Vec<(String, f32, f32)> {
    let measure = |s: &str| measure_str_width::<P>(s, cfg);

    if !cfg.allow_wrap || !max_w.is_finite() {
        let clean = strip_soft_hyphens(raw);
        let w = measure(&clean);
        return vec![(clean, w, first_indent)];
    }

    // Single-line O(1) fast path: when the whole paragraph fits inside line 0, skip O(T^2)
    // token-prefix measurement completely!
    {
        let avail0 = (max_w - first_indent).max(1.0);
        let clean_all = strip_soft_hyphens(raw);
        let trimmed_all = if cfg.preserve_spaces {
            clean_all
        } else {
            clean_all.trim_end_matches(' ').to_owned()
        };
        let full_w = measure(&trimmed_all);
        if full_w <= avail0 + 0.25 {
            return vec![(trimmed_all, full_w, first_indent)];
        }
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

    if cfg.break_all {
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
                if ch != ' ' || cfg.preserve_spaces {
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
        if is_sp && cur_line.is_empty() && !cfg.preserve_spaces {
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
            if !cfg.preserve_spaces {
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
        if cfg.hyphens_manual && tok.contains('\u{00AD}') {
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
            let flushed = if cfg.preserve_spaces {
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
        if cfg.break_word {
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
        let flushed = if cfg.preserve_spaces {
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

pub(super) fn truncate_line_with_ellipsis<P: Paragraph<Font = Font>>(
    line: &str,
    max_w: f32,
    cfg: &WrapConfig,
) -> (String, f32) {
    let ellipsis = "\u{2026}";
    let measure = |s: &str| measure_str_width::<P>(s, cfg);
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

fn push_tracked_spans<P: Paragraph<Font = Font>>(
    segment: &str,
    cfg: &WrapConfig,
    cx: &mut f32,
    out: &mut Vec<PlacedSpan<P>>,
) {
    let mut prev_prefix_w = 0.0_f32;
    let mut byte_end = 0usize;
    let total_chars = segment.chars().count();
    for (idx, ch) in segment.chars().enumerate() {
        byte_end += ch.len_utf8();
        let (prefix_w, prefix_para) =
            measure_str_plain::<P>(&segment[..byte_end], cfg.font, cfg.size, cfg.line_height);
        let adv = (prefix_w - prev_prefix_w).max(0.0);
        prev_prefix_w = prefix_w;

        let char_para = if idx == 0 {
            prefix_para
        } else {
            let mut buf = [0u8; 4];
            let cs = ch.encode_utf8(&mut buf);
            measure_str_plain::<P>(cs, cfg.font, cfg.size, cfg.line_height).1
        };
        out.push(PlacedSpan {
            x_offset: *cx,
            y_offset: 0.0,
            para: char_para,
            color_override: None,
            bg_box: None,
            extra: SpanExtra::None,
        });
        *cx += adv;
        if idx + 1 < total_chars {
            *cx += cfg.tracking_px;
        }
    }
}

pub(super) fn build_line_spans<P: Paragraph<Font = Font>>(
    line_text: &str,
    is_last_in_paragraph: bool,
    avail_w: f32,
    text_align: TextAlign,
    per_char: bool,
    cfg: &WrapConfig,
) -> Vec<PlacedSpan<P>> {
    if line_text.is_empty() {
        return Vec::new();
    }

    // 1. Justified multi-word non-final line (each word pre-shaped once during layout)
    if text_align == TextAlign::Justify
        && !is_last_in_paragraph
        && cfg.tracking_px.abs() < 1e-4
        && !cfg.tabular_nums
        && !per_char
    {
        let words: Vec<&str> = line_text.split_whitespace().collect();
        if words.len() >= 2 {
            let mut shaped: Vec<(f32, P)> = Vec::with_capacity(words.len());
            let mut sum_w = 0.0_f32;
            for w_str in &words {
                let (ww, wp) = measure_str_plain::<P>(w_str, cfg.font, cfg.size, cfg.line_height);
                sum_w += ww;
                shaped.push((ww, wp));
            }
            let gap = ((avail_w - sum_w) / ((words.len() - 1) as f32)).max(0.0);
            let mut spans = Vec::with_capacity(shaped.len());
            let mut cx = 0.0_f32;
            for (ww, wp) in shaped {
                spans.push(PlacedSpan {
                    x_offset: cx,
                    y_offset: 0.0,
                    para: wp,
                    color_override: None,
                    bg_box: None,
                    extra: SpanExtra::None,
                });
                cx += ww + gap;
            }
            return spans;
        }
    }

    // 2. Fast single-paragraph line (decorations, clamp, transform, whitespace, indent, etc.)
    if !cfg.tabular_nums && cfg.tracking_px.abs() < 1e-4 && !per_char {
        let (_, p) = measure_str_plain::<P>(line_text, cfg.font, cfg.size, cfg.line_height);
        return vec![PlacedSpan {
            x_offset: 0.0,
            y_offset: 0.0,
            para: p,
            color_override: None,
            bg_box: None,
            extra: SpanExtra::None,
        }];
    }

    // 3. Tabular numerals (fixed-width digit cells + optional tracking, pre-shaped once)
    if cfg.tabular_nums {
        let mut spans: Vec<PlacedSpan<P>> = Vec::new();
        let mut cx = 0.0_f32;
        let mut run = String::new();
        let flush_run = |run: &mut String, cx: &mut f32, spans: &mut Vec<PlacedSpan<P>>| {
            if run.is_empty() {
                return;
            }
            if cfg.tracking_px.abs() < 1e-4 && !per_char {
                let (rw, rp) = measure_str_plain::<P>(run, cfg.font, cfg.size, cfg.line_height);
                spans.push(PlacedSpan {
                    x_offset: *cx,
                    y_offset: 0.0,
                    para: rp,
                    color_override: None,
                    bg_box: None,
                    extra: SpanExtra::None,
                });
                *cx += rw;
            } else {
                push_tracked_spans::<P>(run, cfg, cx, spans);
            }
            run.clear();
        };

        let chars: Vec<char> = line_text.chars().collect();
        for (idx, &ch) in chars.iter().enumerate() {
            if ch.is_ascii_digit() {
                flush_run(&mut run, &mut cx, &mut spans);
                let mut buf = [0u8; 4];
                let ds = ch.encode_utf8(&mut buf);
                let (dw, dp) = measure_str_plain::<P>(ds, cfg.font, cfg.size, cfg.line_height);
                let dx = ((cfg.max_digit_w - dw) * 0.5).max(0.0);
                spans.push(PlacedSpan {
                    x_offset: cx + dx,
                    y_offset: 0.0,
                    para: dp,
                    color_override: None,
                    bg_box: None,
                    extra: SpanExtra::None,
                });
                cx += cfg.max_digit_w;
                if idx + 1 < chars.len() {
                    cx += cfg.tracking_px;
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
    push_tracked_spans::<P>(line_text, cfg, &mut cx, &mut spans);
    spans
}
